// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The downloads of the app that the updater does not make: the firmware
//! files of the releases and the catalog of plugins, from GitHub, which
//! wants a user agent. Only the user's requests and the daily checks reach the network.

use std::sync::OnceLock;
use std::time::Duration;

use anyhow::ensure;
use reqwest::{Client, Response};
use tauri::AppHandle;

/// Without them, a connection that stalls, as across a sleep, would hold a
/// check, and the automatic checks after it, for good. A read timeout
/// rather than a total one, so that a slow download still ends. The updater
/// takes them too.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// A signature of `tauri signer` is far smaller.
pub const MAX_SIGNATURE: usize = 4096;

/// Built at the first request, so that the app starts even without readable certificates.
static CLIENT: OnceLock<Client> = OnceLock::new();

fn client(app: &AppHandle) -> anyhow::Result<&'static Client> {
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    // reqwest is built without a TLS provider, `rustls-no-provider`, so this
    // installs ring, the one the updater uses, unless a provider is there.
    // rustls 0.23.48 deprecates ring for its lack of post-quantum key
    // exchange; Tauri and its updater install it all the same, and another
    // provider would put a second TLS library in the app.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = Client::builder()
        .user_agent(format!("Disled/{}", app.package_info().version))
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()?;
    Ok(CLIENT.get_or_init(|| client))
}

/// Asks for a file.
pub async fn fetch(app: &AppHandle, url: &str) -> anyhow::Result<Response> {
    Ok(client(app)?.get(url).send().await?.error_for_status()?)
}

/// Downloads a file of `max` bytes at most, and stops past them, whatever
/// the server says of its size.
pub async fn get_at_most(app: &AppHandle, url: &str, max: usize) -> anyhow::Result<Vec<u8>> {
    read_at_most(fetch(app, url).await?, max).await
}

/// The body of an answer, if it holds `max` bytes at most.
async fn read_at_most(mut response: Response, max: usize) -> anyhow::Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            body.len() + chunk.len() <= max,
            "{} is larger than {max} bytes",
            response.url()
        );
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(size: usize) -> Response {
        Response::from(axum::http::Response::new(vec![0u8; size]))
    }

    #[tokio::test]
    async fn a_body_past_its_limit_is_refused() {
        assert!(read_at_most(answer(11), 10).await.is_err());
        let whole = read_at_most(answer(11), 11).await.expect("the body");
        assert_eq!(whole, [0u8; 11]);
    }
}
