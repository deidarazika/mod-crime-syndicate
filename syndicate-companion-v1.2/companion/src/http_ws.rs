use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::{broadcast, RwLock};

use crate::cmd_writer::CmdWriter;
use crate::config::{find_phone_ui_path, BridgeConfig};
use crate::mp_hooks::MpHooks;
use crate::pairing::PairingManager;
use crate::state_watch::StateSnapshot;

// Embedded web assets so SyndicateCompanion.exe runs from ANY directory with zero flags.
const EMBED_SHIM_JS: &str = include_str!("../web/companion-shim.js");
const EMBED_MANIFEST: &str = include_str!("../web/manifest.webmanifest");
const EMBED_SW_JS: &str = include_str!("../web/sw.js");
const EMBED_PAIR_HTML: &str = include_str!("../web/pair.html");
const EMBED_ICON_192: &str = include_str!("../web/icon-192.svg");
const EMBED_ICON_512: &str = include_str!("../web/icon-512.svg");

const OFFLINE_LOCATION_ERROR: &str =
    "Error: couldn't track down your location. Are you in Leonida?";

#[derive(Clone)]
pub struct AppState {
    pub config: BridgeConfig,
    pub pairing: Arc<RwLock<PairingManager>>,
    pub cmd_writer: Arc<CmdWriter>,
    pub snapshot: Arc<RwLock<StateSnapshot>>,
    pub broadcast_tx: broadcast::Sender<String>,
    pub mp_hooks: Arc<MpHooks>,
}

#[derive(Deserialize)]
struct PairRequest {
    token: String,
    label: Option<String>,
}

#[derive(Deserialize)]
struct WsQuery {
    device_key: Option<String>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/pair", get(serve_pair_html))
        .route("/companion-shim.js", get(serve_shim_js))
        .route("/manifest.webmanifest", get(serve_manifest))
        .route("/sw.js", get(serve_sw_js))
        .route("/icon-192.svg", get(serve_icon_192))
        .route("/icon-512.svg", get(serve_icon_512))
        .route("/api/health", get(api_health))
        .route("/api/pairing", get(api_pairing))
        .route("/api/pair", post(api_pair))
        .route("/api/pair/rotate", post(api_pair_rotate))
        .route("/ws", get(ws_handler))
        .with_state(state)
}

fn is_loopback(addr: SocketAddr) -> bool {
    addr.ip().is_loopback()
}

fn is_world_only_action(action: &str) -> bool {
    let a = action.to_ascii_lowercase();
    if a.starts_with("launch_diversion") {
        return true;
    }
    matches!(
        a.as_str(),
        "garage_call"
            | "call_vehicle"
            | "call_backup"
            | "soldier_call"
            | "dismiss_backup"
            | "stand_down_crew"
            | "pin_here"
            | "pin_at"
            | "waypoint_at"
            | "set_waypoint"
            | "prop_wp"
            | "pull_over"
            | "trigger_diversion"
    )
}

async fn serve_index(State(state): State<AppState>) -> Response {
    let raw_html = load_phone_ui(&state.config);
    let injected = inject_companion_head(&raw_html);
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        injected,
    )
        .into_response()
}

fn load_phone_ui(config: &BridgeConfig) -> String {
    if let Some(path) = find_phone_ui_path(config) {
        if let Ok(content) = std::fs::read_to_string(&path) {
            return content;
        }
    }
    FALLBACK_PHONE_UI_HTML.to_string()
}

fn strip_existing_viewport_meta(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0;

    while let Some(rel_start) = lower[cursor..].find("<meta") {
        let start = cursor + rel_start;
        out.push_str(&html[cursor..start]);

        let Some(rel_end) = lower[start..].find('>') else {
            out.push_str(&html[start..]);
            return out;
        };
        let end = start + rel_end + 1;
        let tag_lower = &lower[start..end];

        if tag_lower.contains("name=\"viewport\"") || tag_lower.contains("name='viewport'") {
            cursor = end;
        } else {
            out.push_str(&html[start..end]);
            cursor = end;
        }
    }

    out.push_str(&html[cursor..]);
    out
}

fn inject_companion_head(raw_html: &str) -> String {
    let html = strip_existing_viewport_meta(raw_html);
    let snippet = concat!(
        "\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover\">\n",
        "  <meta name=\"theme-color\" content=\"#0b0e14\">\n",
        "  <meta name=\"mobile-web-app-capable\" content=\"yes\">\n",
        "  <meta name=\"apple-mobile-web-app-capable\" content=\"yes\">\n",
        "  <meta name=\"apple-mobile-web-app-status-bar-style\" content=\"black-translucent\">\n",
        "  <link rel=\"manifest\" href=\"/manifest.webmanifest\">\n",
        "  <link rel=\"icon\" href=\"/icon-192.svg\" type=\"image/svg+xml\">\n",
        "  <style id=\"syndicate-companion-fullscreen\">\n",
        "    html, body {\n",
        "      margin: 0 !important; padding: 0 !important;\n",
        "      width: 100vw !important; height: 100dvh !important; min-height: 100dvh !important;\n",
        "      overflow: hidden !important; background: #0b0e14 !important;\n",
        "      overscroll-behavior: none !important; -webkit-tap-highlight-color: transparent;\n",
        "      -webkit-font-smoothing: antialiased; text-rendering: optimizeLegibility;\n",
        "    }\n",
        "    img, svg, canvas { image-rendering: high-quality; }\n",
        "    .phone-frame, .phone-bezel, .phone-shell, .device-frame, .phone-wrap, #phone-frame, #phone-shell {\n",
        "      width: 100vw !important; height: 100dvh !important;\n",
        "      max-width: none !important; max-height: none !important;\n",
        "      border: none !important; border-radius: 0 !important; box-shadow: none !important;\n",
        "      margin: 0 !important; transform: none !important; box-sizing: border-box !important;\n",
        "      padding-top: env(safe-area-inset-top) !important;\n",
        "      padding-right: env(safe-area-inset-right) !important;\n",
        "      padding-bottom: env(safe-area-inset-bottom) !important;\n",
        "      padding-left: env(safe-area-inset-left) !important;\n",
        "    }\n",
        "    .phone-notch, .dynamic-island, .bezel-notch, .preview-banner, .desktop-hint {\n",
        "      display: none !important;\n",
        "    }\n",
        "    [data-companion-hide], #syndicate-companion-pairing-row, .companion-pairing-row {\n",
        "      display: none !important;\n",
        "    }\n",
        "  </style>\n",
        "  <script>window.__SYNDICATE_COMPANION__ = true;</script>\n",
        "  <script src=\"/companion-shim.js?v=120\" defer></script>\n"
    );

    if let Some(idx) = html.find("</head>") {
        let mut out = String::with_capacity(html.len() + snippet.len());
        out.push_str(&html[..idx]);
        out.push_str(snippet);
        out.push_str(&html[idx..]);
        out
    } else if let Some(idx) = html.find("</body>") {
        let mut out = String::with_capacity(html.len() + snippet.len());
        out.push_str(&html[..idx]);
        out.push_str(snippet);
        out.push_str(&html[idx..]);
        out
    } else {
        format!("{snippet}\n{html}")
    }
}

async fn serve_pair_html(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(state): State<AppState>,
) -> Response {
    if !is_loopback(addr) {
        return (
            StatusCode::FORBIDDEN,
            Html("<h1>403 Forbidden</h1><p>Open /pair on the host PC (127.0.0.1).</p>"),
        )
            .into_response();
    }
    serve_asset(&state.config, "pair.html", EMBED_PAIR_HTML, "text/html; charset=utf-8", "no-store")
}

async fn serve_shim_js(State(state): State<AppState>) -> Response {
    serve_asset(
        &state.config,
        "companion-shim.js",
        EMBED_SHIM_JS,
        "application/javascript; charset=utf-8",
        "no-store",
    )
}

async fn serve_manifest(State(state): State<AppState>) -> Response {
    serve_asset(
        &state.config,
        "manifest.webmanifest",
        EMBED_MANIFEST,
        "application/manifest+json; charset=utf-8",
        "no-cache",
    )
}

async fn serve_sw_js(State(state): State<AppState>) -> Response {
    serve_asset(
        &state.config,
        "sw.js",
        EMBED_SW_JS,
        "application/javascript; charset=utf-8",
        "no-store",
    )
}

async fn serve_icon_192(State(state): State<AppState>) -> Response {
    serve_asset(&state.config, "icon-192.svg", EMBED_ICON_192, "image/svg+xml", "no-cache")
}

async fn serve_icon_512(State(state): State<AppState>) -> Response {
    serve_asset(&state.config, "icon-512.svg", EMBED_ICON_512, "image/svg+xml", "no-cache")
}

fn serve_asset(
    config: &BridgeConfig,
    name: &str,
    embedded: &'static str,
    content_type: &'static str,
    cache_control: &'static str,
) -> Response {
    if let Some(dir) = &config.web_dir {
        let path = dir.join(name);
        if let Ok(content) = std::fs::read_to_string(&path) {
            return (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, content_type),
                    (header::CACHE_CONTROL, cache_control),
                ],
                content,
            )
                .into_response();
        }
    }

    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, cache_control),
        ],
        embedded,
    )
        .into_response()
}

async fn api_health(State(state): State<AppState>) -> Json<Value> {
    let snap = state.snapshot.read().await;
    let paired = state.pairing.read().await.paired_count();
    let age_ms = snap
        .last_change
        .map(|t| Instant::now().saturating_duration_since(t).as_millis() as u64);

    Json(json!({
        "ok": true,
        "version": "1.2.0",
        "game_alive": snap.game_alive,
        "has_cached": snap.has_cached,
        "active_mod_dir": snap.active_mod_dir.to_string_lossy(),
        "last_state_age_ms": age_ms,
        "paired_devices": paired,
        "offline_queue_len": state.cmd_writer.offline_queue_len(),
        "mp_enabled": state.mp_hooks.is_enabled(),
        "mock": state.config.mock,
    }))
}

async fn api_pairing(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(state): State<AppState>,
) -> Response {
    if !is_loopback(addr) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "loopback_only" })),
        )
            .into_response();
    }

    let p = state.pairing.read().await;
    let payload = p.current();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "active": payload.active,
            "url": payload.url,
            "pair_url": payload.pair_url,
            "lan_ip": payload.lan_ip,
            "port": payload.port,
            "qr_svg": payload.qr_svg,
            "paired_devices": p.paired_count(),
            "updated_ms": payload.updated_ms,
        })),
    )
        .into_response()
}

async fn api_pair(State(state): State<AppState>, Json(req): Json<PairRequest>) -> Response {
    let mut pairing = state.pairing.write().await;
    match pairing.exchange_token(&req.token, req.label) {
        Ok(record) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "device_id": record.device_id,
                "device_key": record.device_key,
            })),
        )
            .into_response(),
        Err(msg) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "ok": false,
                "error": "invalid_token",
                "message": msg,
            })),
        )
            .into_response(),
    }
}

async fn api_pair_rotate(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(state): State<AppState>,
) -> Response {
    if !is_loopback(addr) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "loopback_only" })),
        )
            .into_response();
    }

    let mut pairing = state.pairing.write().await;
    match pairing.rotate() {
        Ok(payload) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "url": payload.url,
                "qr_svg": payload.qr_svg,
                "updated_ms": payload.updated_ms,
            })),
        )
            .into_response(),
        Err(msg) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": msg })),
        )
            .into_response(),
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<AppState>,
) -> Response {
    ws.on_upgrade(move |socket| handle_ws(socket, query.device_key, state))
}

async fn handle_ws(socket: WebSocket, initial_key: Option<String>, state: AppState) {
    let (mut sender, mut receiver) = socket.split();

    let mut authed_device_id: Option<String> = None;
    if let Some(key) = initial_key {
        let pairing = state.pairing.read().await;
        if let Some(rec) = pairing.verify_device_key(&key) {
            authed_device_id = Some(rec.device_id.clone());
        }
    }

    if authed_device_id.is_none() {
        while let Some(Ok(msg)) = receiver.next().await {
            if let Message::Text(text) = msg {
                if let Ok(val) = serde_json::from_str::<Value>(&text) {
                    if val.get("type").and_then(|v| v.as_str()) == Some("auth") {
                        let key = val
                            .get("device_key")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let pairing = state.pairing.read().await;
                        if let Some(rec) = pairing.verify_device_key(key) {
                            authed_device_id = Some(rec.device_id.clone());
                            break;
                        } else {
                            let err = json!({
                                "type": "auth_error",
                                "message": "invalid device key"
                            });
                            let _ = sender.send(Message::Text(err.to_string())).await;
                            return;
                        }
                    }
                }
            } else if matches!(msg, Message::Close(_)) {
                return;
            }
        }
    }

    let Some(device_id) = authed_device_id else {
        return;
    };

    {
        let snap = state.snapshot.read().await;
        let auth_ok = json!({
            "type": "auth_ok",
            "device_id": device_id,
            "game_alive": snap.game_alive,
            "has_cached": snap.has_cached,
        });
        if sender.send(Message::Text(auth_ok.to_string())).await.is_err() {
            return;
        }
        let full = json!({
            "type": "state_full",
            "game_alive": snap.game_alive,
            "has_cached": snap.has_cached,
            "state": snap.value,
        });
        if sender.send(Message::Text(full.to_string())).await.is_err() {
            return;
        }
    }

    let mut rx = state.broadcast_tx.subscribe();

    loop {
        tokio::select! {
            bcast = rx.recv() => {
                match bcast {
                    Ok(json_str) => {
                        if sender.send(Message::Text(json_str)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let snap = state.snapshot.read().await;
                        let full = json!({
                            "type": "state_full",
                            "game_alive": snap.game_alive,
                            "has_cached": snap.has_cached,
                            "state": snap.value,
                        });
                        if sender.send(Message::Text(full.to_string())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let reply = handle_client_message(&state, &device_id, &text).await;
                        if let Some(reply_str) = reply {
                            if sender.send(Message::Text(reply_str)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Ping(data))) => {
                        let _ = sender.send(Message::Pong(data)).await;
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

async fn handle_client_message(state: &AppState, device_id: &str, text: &str) -> Option<String> {
    let val: Value = serde_json::from_str(text).ok()?;
    let msg_type = val.get("type").and_then(|v| v.as_str())?;

    match msg_type {
        "ping" => {
            let t = val.get("t").cloned().unwrap_or(Value::Null);
            Some(json!({ "type": "pong", "t": t }).to_string())
        }
        "cmd" => {
            let client_id = val.get("client_id").cloned().unwrap_or(Value::Null);
            let action = val.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let payload = val.get("payload").cloned().unwrap_or_else(|| json!({}));
            let issued_unix_ms = val.get("issued_unix_ms").and_then(|v| v.as_u64());

            if let Err(reason) = state.mp_hooks.inspect_command(action, &payload) {
                return Some(
                    json!({
                        "type": "cmd_error",
                        "client_id": client_id,
                        "code": "mp_rejected",
                        "message": reason,
                    })
                    .to_string(),
                );
            }

            let (game_alive, active_dir) = {
                let snap = state.snapshot.read().await;
                (snap.game_alive, snap.active_mod_dir.clone())
            };

            if !game_alive {
                if is_world_only_action(action) {
                    return Some(
                        json!({
                            "type": "cmd_error",
                            "client_id": client_id,
                            "code": "offline_world_action",
                            "message": OFFLINE_LOCATION_ERROR,
                        })
                        .to_string(),
                    );
                }

                return match state
                    .cmd_writer
                    .enqueue_offline(device_id, action, payload, issued_unix_ms)
                {
                    Ok(depth) => Some(
                        json!({
                            "type": "cmd_offline_queued",
                            "client_id": client_id,
                            "queue_len": depth,
                        })
                        .to_string(),
                    ),
                    Err(msg) => Some(
                        json!({
                            "type": "cmd_error",
                            "client_id": client_id,
                            "code": "offline_queue_failed",
                            "message": msg,
                        })
                        .to_string(),
                    ),
                };
            }

            match state
                .cmd_writer
                .write_command_to(&active_dir, device_id, action, payload)
            {
                Ok(seq) => Some(
                    json!({
                        "type": "cmd_queued",
                        "client_id": client_id,
                        "seq": seq,
                    })
                    .to_string(),
                ),
                Err(msg) => Some(
                    json!({
                        "type": "cmd_error",
                        "client_id": client_id,
                        "code": "write_failed",
                        "message": msg,
                    })
                    .to_string(),
                ),
            }
        }
        _ => None,
    }
}

const FALLBACK_PHONE_UI_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Syndicate Companion</title>
  <style>
    body { margin:0; font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif; background:#0b0e14; color:#e8edf7; padding:24px; }
    .card { background:#141821; border:1px solid #2b3344; border-radius:14px; padding:16px; }
    h1 { font-size:18px; margin:0 0 6px; letter-spacing:0.06em; text-transform:uppercase; }
    p { margin:0; color:#9aa6bc; font-size:14px; line-height:1.45; }
  </style>
</head>
<body>
  <div class="card">
    <h1>Syndicate OS</h1>
    <p><code>phone_ui.html</code> was not auto-detected. Place it beside <code>SyndicateCompanion.exe</code> or pass <code>--phone-ui &lt;path&gt;</code>.</p>
  </div>
</body>
</html>
"#;
