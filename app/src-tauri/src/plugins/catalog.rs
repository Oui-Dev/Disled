// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The catalog of plugins, github.com/Oui-Dev/Disled-plugins: plugins in
//! source form, which its maintainers review at every version, published
//! with an index that the catalog signs with a key of its own, not the
//! update key. The app reads the index when the user opens the catalog, and
//! every day while a plugin of the catalog is installed. A zip must have the
//! SHA-256 that the signed index gives. The usual approval follows, but for
//! an update that asks for nothing more.

use std::io::Cursor;

use anyhow::anyhow;
use disled_flash::signature::verify_signed;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use super::host::{Host, Plugin};
use super::manifest::{Manifest, Reason};
use super::view::{PluginSummary, PluginView};
use super::{Plugins, scan};
use crate::net;

/// Where the catalog publishes its index and its zip files.
const BASE_URL: &str = "https://oui-dev.github.io/Disled-plugins";
/// The page of a plugin in the catalog repository, before its id.
const SOURCE_URL: &str = "https://github.com/Oui-Dev/Disled-plugins/tree/main/plugins/";
/// The public half of the catalog key, which `tauri signer generate` wrote
/// in its `.pub` file (docs/releasing.md), minisign key 474E5F10EC4C34E3.
/// The private half signs the index in the publish workflow of the catalog.
const CATALOG_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDQ3NEU1RjEwRUM0QzM0RTMKUldUak5FenNFRjlPUndDbisrRFdldDRRdktHVTVxak4rcC9mV0hETEJlL2w3eGFMNGRnMWlmRngK";
const INDEX: &str = "index.json";
const MAX_INDEX: usize = 1024 * 1024;
/// A plugin of the catalog holds sources only.
const MAX_ZIP: usize = 10 * 1024 * 1024;
/// The version of the index that this app reads.
const SCHEMA: u64 = 1;

/// Its plugins read one by one: this app cannot read those of a later API.
#[derive(Deserialize)]
struct Index {
    schema: u64,
    plugins: Vec<Value>,
}

#[derive(Deserialize)]
struct Entry {
    manifest: Value,
    sha256: String,
}

/// A plugin of the index that this app reads and this system runs.
#[derive(Debug, Clone)]
pub struct Offer {
    pub(super) manifest: Manifest,
    /// Of its zip file.
    sha256: String,
}

impl Offer {
    /// It replaces an earlier version, or a plugin that cannot be read.
    pub(super) fn updates(&self, plugin: &Plugin) -> bool {
        match &plugin.manifest {
            Ok(installed) => installed.version < self.manifest.version,
            Err(_) => true,
        }
    }
}

/// Why the catalog, or a plugin of it, failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CatalogError {
    /// The network failed, with its error.
    Network { detail: String },
    /// The index is not signed with the catalog key.
    Signature,
    /// The index cannot be read, as one for a later app.
    Index,
    /// The last reading of the catalog has no such plugin.
    Missing,
    /// The zip is not the one of the index.
    Mismatch,
    /// The plugin of the zip cannot be read, or installed.
    Unreadable { reason: Reason },
}

fn network(error: anyhow::Error) -> CatalogError {
    CatalogError::Network {
        detail: format!("{error:#}"),
    }
}

/// Checks that `index` is the index of the catalog, signed with `key`:
/// `signature` is the content of `index.json.sig`.
fn verify(key: &str, index: &[u8], signature: &str) -> Result<(), CatalogError> {
    verify_signed(key, index, signature, &[&format!("file:{INDEX}")])
        .map_err(|_| CatalogError::Signature)
}

fn parse(index: &[u8]) -> Result<Vec<Offer>, CatalogError> {
    let index: Index = serde_json::from_slice(index).map_err(|_| CatalogError::Index)?;
    if index.schema != SCHEMA {
        return Err(CatalogError::Index);
    }
    let offers = index.plugins.into_iter().filter_map(|entry| {
        let entry: Entry = serde_json::from_value(entry).ok()?;
        let manifest = Manifest::parse(&entry.manifest.to_string()).ok()?;
        (!manifest.is_foreign()).then_some(Offer {
            manifest,
            sha256: entry.sha256,
        })
    });
    Ok(offers.collect())
}

fn check_zip(zip: &[u8], offer: &Offer) -> Result<(), CatalogError> {
    if scan::hex(&Sha256::digest(zip)) == offer.sha256 {
        Ok(())
    } else {
        Err(CatalogError::Mismatch)
    }
}

/// Where the zip of a plugin is: the catalog names it by id and version.
fn zip_url(manifest: &Manifest) -> String {
    format!("{BASE_URL}/zips/{}-{}.zip", &*manifest.id, manifest.version)
}

/// The page of a plugin in the catalog repository, with its sources.
pub fn source_url(id: &str) -> String {
    format!("{SOURCE_URL}{id}")
}

impl Host {
    fn catalog(&self) -> Vec<PluginSummary> {
        self.offers
            .iter()
            .map(|offer| PluginSummary::of(&offer.manifest, self.language()))
            .collect()
    }

    /// A plugin that came from the catalog is installed.
    fn has_reviewed(&self) -> bool {
        let entry = |id| self.entries.get(id);
        self.plugins
            .keys()
            .filter_map(entry)
            .any(|entry| entry.reviewed.is_some())
    }
}

async fn fetch(app: &AppHandle) -> Result<Vec<Offer>, CatalogError> {
    let index = net::get_at_most(app, &format!("{BASE_URL}/{INDEX}"), MAX_INDEX)
        .await
        .map_err(network)?;
    let signature = net::get_at_most(app, &format!("{BASE_URL}/{INDEX}.sig"), net::MAX_SIGNATURE)
        .await
        .map_err(network)?;
    verify(CATALOG_KEY, &index, &String::from_utf8_lossy(&signature))?;
    parse(&index)
}

pub async fn read(app: &AppHandle) -> Result<Vec<PluginSummary>, CatalogError> {
    let offers = fetch(app).await?;
    let plugins = app.state::<Plugins>();
    let views = plugins.ask(|host, _| {
        host.offers = offers;
        host.rescan();
        host.catalog()
    });
    Ok(views.await)
}

/// Looks for updates, but reads nothing without a plugin of the catalog.
pub async fn check(app: &AppHandle) -> anyhow::Result<()> {
    let plugins = app.state::<Plugins>();
    if plugins.ask(|host, _| host.has_reviewed()).await {
        let offers = fetch(app)
            .await
            .map_err(|error| anyhow!("read the catalog of plugins: {error:?}"))?;
        plugins.ask(|host, _| host.offers = offers).await;
    }
    Ok(())
}

/// Installs a plugin of the last reading, in place of the one of that id.
pub async fn install(app: &AppHandle, id: String) -> Result<PluginView, CatalogError> {
    let plugins = app.state::<Plugins>();
    let offer = plugins.ask(move |host, _| {
        let mut offers = host.offers.iter();
        offers.find(|offer| *offer.manifest.id == *id).cloned()
    });
    let offer = offer.await.ok_or(CatalogError::Missing)?;
    let zip = net::get_at_most(app, &zip_url(&offer.manifest), MAX_ZIP)
        .await
        .map_err(network)?;
    check_zip(&zip, &offer)?;
    plugins
        .import(Cursor::new(zip), true)
        .await
        .map_err(|reason| CatalogError::Unreadable { reason })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::host::tests::{add, host, manifest};
    use disled_flash::signature::Refusal;
    use serde_json::json;

    // `tauri signer sign` of TEST_INDEX, saved as index.json then as
    // other.json, with a throwaway key.
    const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDY1OEYxRjYzQjE1Nzc5QTMKUldTamVWZXhZeCtQWmVNckZMY09Hd3ArU1JNNGxsMERxbmsxWWZVR001ZVo1cXUwaDBNaExXZ0UK";
    const TEST_INDEX: &[u8] = br#"{"schema":1,"plugins":[]}"#;
    const TEST_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTamVWZXhZeCtQWmVuSzNkMlV0enNqT2pFZHVweGw4RU1VaHREWG90bUZVRGdvaFZjam9vMmxBdklGcUNBT2JDNGozSlROa28yQ0Jjc3Vrdm5TY2Y0M1BUWDI2WW9uOVFFPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk1MTI2MzA5CWZpbGU6aW5kZXguanNvbgpLREVVS0QwalM1UmtacXZ0d0NibVJyK1JEVm52eTFaY2RIM09PbHNVTlExZlJXNmd4bEE5WEQxeTkrbnh2Z0k1c3BsTDVwY1pyQ2hPRzgxUDlTbWZCZz09Cg==";
    const OTHER_FILE_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTamVWZXhZeCtQWlFTd0w4c21WRkhITXd0eU1QRDRyZFpuTmJjUGJWckd0R09Mb3BPMTR2NXZza1pVQ3pDMk9KYTc0aU9LY0o0Wk40VGEwRFJudFAvdWpqVmo0aGZ5aGdNPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk1MTI2MzU3CWZpbGU6b3RoZXIuanNvbgpVbkorMEU1UWlBR0UyWDB6bEo1cDZHVUZGRFg1dytrVU81SkxCSFlGcG5Mc1hqUnhDUU00d2FZWEFpRk5nV2VwOXBNcytLVHpxUzQ4WjJYWWJ1bHBBZz09Cg==";

    /// An entry of the index, for a zip file that holds "zip".
    fn entry(version: &str, api: u64) -> Value {
        let mut manifest = manifest("timer", version);
        manifest["api"] = json!(api);
        json!({
            "manifest": manifest,
            "sha256": "4a70fe9aa6436e02c2dea340fbd1e352e4ef2d8ce6ca52ad25d4b95471fc8bf2"
        })
    }

    fn index(entries: &[Value]) -> Vec<u8> {
        json!({ "schema": 1, "plugins": entries })
            .to_string()
            .into_bytes()
    }

    #[test]
    fn only_the_index_signed_with_the_catalog_key_reads() {
        assert_eq!(verify(TEST_KEY, TEST_INDEX, TEST_SIGNATURE), Ok(()));
        // The catalog key reads, and refuses what the throwaway key signed.
        assert_eq!(
            verify_signed(CATALOG_KEY, TEST_INDEX, TEST_SIGNATURE, &[]),
            Err(Refusal::NotSigned)
        );
        // The same bytes, signed under another name.
        assert_eq!(
            verify(TEST_KEY, TEST_INDEX, OTHER_FILE_SIGNATURE),
            Err(CatalogError::Signature)
        );
    }

    #[test]
    fn an_index_keeps_the_plugins_that_this_app_reads() {
        let mut broken = entry("1.0.0", 3);
        broken["sha256"] = Value::Null;
        let mut foreign = entry("1.1.0", 3);
        let other = if cfg!(windows) { "linux" } else { "windows" };
        foreign["manifest"]["run"] = json!({ other: ["node"] });
        let entries = [entry("2.0.0", 4), broken, foreign, entry("1.2.0", 3)];
        let offers = parse(&index(&entries)).expect("index");
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].manifest.version.to_string(), "1.2.0");
        for later in [&br#"{"schema":2,"plugins":[]}"#[..], b"<html>"] {
            assert!(matches!(parse(later), Err(CatalogError::Index)));
        }
    }

    #[test]
    fn a_download_is_the_zip_of_the_index_or_nothing() {
        let offers = parse(&index(&[entry("1.2.0", 3)])).expect("index");
        assert_eq!(check_zip(b"zip", &offers[0]), Ok(()));
        assert_eq!(check_zip(b"zap", &offers[0]), Err(CatalogError::Mismatch));
    }

    #[test]
    fn an_older_or_unreadable_plugin_gets_an_update() {
        for (version, api, update) in [
            ("1.1.0", 3, Some("1.2.0")),
            ("1.2.0", 3, None),
            ("2.0.0", 3, None),
            // Installed by an app 3.x.
            ("2.0.0", 2, Some("1.2.0")),
        ] {
            let folder = tempfile::tempdir().expect("folder");
            let mut host = host(folder.path());
            add(&host, &entry(version, api)["manifest"]);
            host.rescan();
            host.offers = parse(&index(&[entry("1.2.0", 3)])).expect("index");
            let offered = host.views()[0].update.clone();
            assert_eq!(offered.as_deref(), update, "{version}, API {api}");
        }
    }
}
