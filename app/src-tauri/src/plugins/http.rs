// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The local server of the plugins with events, on 127.0.0.1:47831 only:
//! `POST /v1/<id>/state/<state>`, `/v1/<id>/clear` or `/v1/<id>/alert`, with
//! the JSON of the sender, in which the manifest finds the key of the event.
//! It answers at once, 204 with no body, since Claude Code would read a
//! JSON body as a decision, and the host handles the event afterwards. A
//! web page cannot reach it: the server wants its own host name, JSON, and no
//! `Origin`, which browsers always send, and it has no CORS.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, RawQuery, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use parking_lot::RwLock;
use serde_json::Value;
use tokio::sync::{mpsc, watch};

use super::manifest::{Manifest, Pointer, Refusal};
use super::process::Notification;
use super::states::DEFAULT_KEY;

pub(super) const PORT: u16 = 47831;
/// The events of Claude Code can carry a large tool output.
const MAX_BODY: usize = 8 * 1024 * 1024;
/// A taken port is tried again this often.
const RETRY: Duration = Duration::from_secs(30);

/// What the server knows of a plugin with events.
#[derive(Debug, Clone)]
pub struct Hook {
    pub manifest: Arc<Manifest>,
    /// A plugin turned off gets its events dropped without an error, so that
    /// Claude Code shows none.
    pub enabled: bool,
}

/// The approved plugins with events, which the host keeps up to date.
pub type Hooks = Arc<RwLock<HashMap<String, Hook>>>;

/// An event for the host: the plugin, and what it asks for.
pub type Event = (String, Notification);

/// A short text, never JSON, or no body at all.
type Answer = Result<StatusCode, (StatusCode, String)>;

#[derive(Clone)]
struct Server {
    hooks: Hooks,
    events: mpsc::Sender<Event>,
}

impl Server {
    fn send(&self, id: String, event: &Value, ask: impl FnOnce(String) -> Notification) -> Answer {
        let hook = self.hooks.read().get(&id).cloned();
        let Some(Hook { manifest, enabled }) = hook else {
            return Err((StatusCode::NOT_FOUND, format!("no plugin `{id}`")));
        };
        let pointers = manifest.events.as_ref().map(|events| &*events.key);
        let note = ask(key_of(event, pointers.unwrap_or_default()));
        manifest.allows(&note).map_err(|refusal| {
            let status = match refusal {
                Refusal::State(_) => StatusCode::NOT_FOUND,
                Refusal::Alert => StatusCode::FORBIDDEN,
            };
            (status, refusal.to_string())
        })?;
        if enabled {
            self.events
                .try_send((id, note))
                .map_err(|_| (StatusCode::SERVICE_UNAVAILABLE, "busy".into()))?;
        }
        Ok(StatusCode::NO_CONTENT)
    }
}

/// The values at the pointers, without those that the event lacks.
fn key_of(event: &Value, pointers: &[Pointer]) -> String {
    let parts: Vec<String> = pointers
        .iter()
        .filter_map(|pointer| match event.pointer(pointer)? {
            Value::String(text) if !text.is_empty() => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        DEFAULT_KEY.into()
    } else {
        parts.join("/")
    }
}

pub fn router(hooks: Hooks, events: mpsc::Sender<Event>) -> Router {
    Router::new()
        .route("/v1/{id}/state/{state}", post(state))
        .route("/v1/{id}/clear", post(clear))
        .route("/v1/{id}/alert", post(alert))
        .route("/v1/hooks/claude-code", post(former))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn(no_browser))
        .with_state(Server { hooks, events })
}

async fn no_browser(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let own = [format!("127.0.0.1:{PORT}"), format!("localhost:{PORT}")];
    let host = headers.get(header::HOST);
    if !host.is_some_and(|host| own.iter().any(|own| host == own.as_str())) {
        return (StatusCode::FORBIDDEN, "wrong host").into_response();
    }
    if headers.contains_key(header::ORIGIN) {
        return (StatusCode::FORBIDDEN, "no browser requests").into_response();
    }
    next.run(request).await
}

async fn state(
    State(server): State<Server>,
    Path((id, state)): Path<(String, String)>,
    RawQuery(query): RawQuery,
    Json(event): Json<Value>,
) -> Answer {
    let alert = match query.as_deref() {
        None => false,
        Some("alert") => true,
        Some(_) => return Err((StatusCode::BAD_REQUEST, "only ?alert may follow".into())),
    };
    server.send(id, &event, |key| Notification::State {
        state,
        key: Some(key),
        alert,
    })
}

async fn clear(
    State(server): State<Server>,
    Path(id): Path<String>,
    Json(event): Json<Value>,
) -> Answer {
    server.send(id, &event, |key| Notification::Clear { key: Some(key) })
}

async fn alert(
    State(server): State<Server>,
    Path(id): Path<String>,
    Json(event): Json<Value>,
) -> Answer {
    server.send(id, &event, |_| Notification::Alert)
}

/// The hooks that users pasted for API 2 must not fail until they remove them.
async fn former(_event: Bytes) -> StatusCode {
    StatusCode::NO_CONTENT
}

/// Serves until aborted. A port that another program holds, or that
/// Windows reserves, is tried again every 30 s; `taken` tells of it.
pub async fn serve(router: Router, taken: watch::Sender<bool>) {
    loop {
        match tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await {
            Ok(listener) => {
                taken.send_replace(false);
                let _ = axum::serve(listener, router.clone()).await;
            }
            Err(_) => {
                taken.send_replace(true);
            }
        }
        tokio::time::sleep(RETRY).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::HeaderName;
    use serde_json::json;
    use tower::ServiceExt;

    fn server(enabled: bool) -> (Router, mpsc::Receiver<Event>) {
        let manifest = json!({
            "api": 3, "id": "claude-code", "name": "Claude Code", "version": "1.0.0",
            "author": "test", "description": "A test plugin.", "capabilities": ["alert"],
            "states": [{ "id": "waiting", "label": "Waits", "color": "orange" }],
            "events": { "from": "Claude Code", "key": ["/session_id", "/agent_id"] }
        });
        let manifest = Arc::new(Manifest::parse(&manifest.to_string()).expect("manifest"));
        let hooks = HashMap::from([("claude-code".to_owned(), Hook { manifest, enabled })]);
        let (events, received) = mpsc::channel(8);
        (router(Arc::new(RwLock::new(hooks)), events), received)
    }

    fn event(path: &str, body: impl Into<Body>) -> Request {
        Request::post(path)
            .header(header::HOST, "127.0.0.1:47831")
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.into())
            .expect("request")
    }

    async fn send(router: &Router, request: Request) -> (StatusCode, String) {
        let response = router.clone().oneshot(request).await.expect("response");
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        (status, String::from_utf8(body.to_vec()).expect("text"))
    }

    #[tokio::test]
    async fn the_address_says_what_the_plugin_asks_for() {
        let (router, mut received) = server(true);
        let state = |key: &str, alert| Notification::State {
            state: "waiting".into(),
            key: Some(key.into()),
            alert,
        };
        let session = r#"{"session_id":"s1","hook_event_name":"Stop"}"#;
        let agent = r#"{"session_id":"s1","agent_id":7}"#;
        for (path, body, note) in [
            ("state/waiting", session, state("s1", false)),
            ("state/waiting?alert", agent, state("s1/7", true)),
            ("state/waiting", "{}", state("default", false)),
            (
                "clear",
                agent,
                Notification::Clear {
                    key: Some("s1/7".into()),
                },
            ),
            ("alert", session, Notification::Alert),
        ] {
            let request = event(&format!("/v1/claude-code/{path}"), body);
            let answer = send(&router, request).await;
            assert_eq!(answer, (StatusCode::NO_CONTENT, String::new()), "{path}");
            assert_eq!(received.try_recv(), Ok(("claude-code".into(), note)));
        }
    }

    #[tokio::test]
    async fn every_check_has_its_status() {
        const PATH: &str = "/v1/claude-code/state/waiting";
        let (router, mut received) = server(true);
        let with = |name: HeaderName, value: &'static str| {
            let mut request = event(PATH, "{}");
            request
                .headers_mut()
                .insert(name, value.parse().expect("header"));
            request
        };
        let mut get = event(PATH, "{}");
        *get.method_mut() = axum::http::Method::GET;
        for (request, status) in [
            (
                with(header::ORIGIN, "https://example.com"),
                StatusCode::FORBIDDEN,
            ),
            (
                with(header::HOST, "evil.example:47831"),
                StatusCode::FORBIDDEN,
            ),
            // What a page may send to another site without asking it first.
            (
                with(header::CONTENT_TYPE, "text/plain"),
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ),
            (get, StatusCode::METHOD_NOT_ALLOWED),
            (event(PATH, "not json"), StatusCode::BAD_REQUEST),
            (event("/v1/pomodoro/clear", "{}"), StatusCode::NOT_FOUND),
        ] {
            let asked = format!("{request:?}");
            assert_eq!(send(&router, request).await.0, status, "{asked}");
        }
        assert!(received.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_large_tool_output_passes_and_a_huge_body_does_not() {
        let (router, _received) = server(true);
        for (mebibytes, status) in [
            (3, StatusCode::NO_CONTENT),
            (9, StatusCode::PAYLOAD_TOO_LARGE),
        ] {
            let output = "a".repeat(mebibytes * 1024 * 1024);
            let body = format!(r#"{{"tool_response":"{output}"}}"#);
            let request = event("/v1/claude-code/clear", body);
            assert_eq!(send(&router, request).await.0, status);
        }
    }

    #[tokio::test]
    async fn a_plugin_turned_off_and_the_address_of_api_2_drop_events_silently() {
        for (enabled, path) in [
            (false, "/v1/claude-code/state/waiting"),
            (true, "/v1/hooks/claude-code"),
        ] {
            let (router, mut received) = server(enabled);
            let answer = send(&router, event(path, "{}")).await;
            assert_eq!(answer, (StatusCode::NO_CONTENT, String::new()), "{path}");
            assert!(received.try_recv().is_err(), "{path}");
        }
    }
}
