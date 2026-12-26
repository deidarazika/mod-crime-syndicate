mod cmd_writer;
mod config;
mod http_ws;
mod pairing;
mod state_watch;

/// Clean bridge-only extension boundary for future opt-in async multiplayer.
pub mod mp_hooks {
    use serde_json::Value;

    #[allow(dead_code)]
    pub struct MpHooks {
        enabled: bool,
        debug_tainted: bool,
    }

    impl MpHooks {
        pub fn new(enabled: bool) -> Self {
            Self {
                enabled,
                debug_tainted: false,
            }
        }

        pub fn is_enabled(&self) -> bool {
            self.enabled
        }

        #[allow(dead_code)]
        pub fn is_debug_tainted(&self) -> bool {
            self.debug_tainted
        }

        pub fn inspect_command(&self, _action: &str, _payload: &Value) -> Result<(), &'static str> {
            Ok(())
        }
    }
}

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::RwLock;

use crate::cmd_writer::{atomic_write_json, now_ms, CmdWriter};
use crate::config::{find_phone_ui_path, BridgeConfig};
use crate::http_ws::{build_router, AppState};
use crate::mp_hooks::MpHooks;
use crate::pairing::PairingManager;
use crate::state_watch::StateWatcher;

fn open_browser_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

async fn run_mock_game_loop(mod_dir: PathBuf) {
    let cmd_path = mod_dir.join("cmd.json");
    let state_path = mod_dir.join("state.json");
    let mut ticker = tokio::time::interval(Duration::from_millis(800));
    let mut last_ack_seq: u64 = 0;
    let mut cash: u64 = 124_500;
    let mut rep: u64 = 3_120;
    let mut step: u64 = 0;

    loop {
        ticker.tick().await;
        step = step.wrapping_add(1);

        if let Ok(raw) = std::fs::read_to_string(&cmd_path) {
            if let Ok(cmd) = serde_json::from_str::<Value>(&raw) {
                let seq = cmd.get("seq").and_then(|v| v.as_u64()).unwrap_or(0);
                if seq > last_ack_seq {
                    last_ack_seq = seq;
                    rep = rep.saturating_add(10);
                    let action = cmd.get("action").and_then(|v| v.as_str()).unwrap_or("unknown");
                    println!("[mock] acked cmd seq={seq} action={action} (silent=true)");
                }
            }
        }

        if step % 3 == 0 {
            cash = cash.saturating_add(250);
        }

        let state = json!({
            "schema": 1,
            "ts_ms": now_ms(),
            "game_online": true,
            "last_ack_seq": last_ack_seq,
            "last_ack_status": "ok",
            "phone_state": {
                "cash": cash,
                "bank": 890000,
                "rep": rep,
                "rank": 4,
                "district": "Vice Beach",
                "mock": true
            }
        });

        let _ = atomic_write_json(&state_path, &state);
    }
}

#[tokio::main]
async fn main() {
    let config = match BridgeConfig::from_args_and_env() {
        Ok(cfg) => cfg,
        Err(msg) => {
            if msg.starts_with("Syndicate Companion v1.2") {
                println!("{msg}");
                return;
            }
            eprintln!("error: {msg}");
            std::process::exit(2);
        }
    };

    if let Err(err) = std::fs::create_dir_all(&config.mod_dir) {
        eprintln!(
            "error: failed to create mod data directory {}: {err}",
            config.mod_dir.display()
        );
        std::process::exit(1);
    }

    let pairing_mgr = match PairingManager::new(config.mod_dir.clone(), config.lan_ip, config.port) {
        Ok(m) => Arc::new(RwLock::new(m)),
        Err(err) => {
            eprintln!("error: failed to initialize pairing manager: {err}");
            std::process::exit(1);
        }
    };

    let cmd_writer = Arc::new(CmdWriter::new(&config.mod_dir));
    let mp_hooks = Arc::new(MpHooks::new(config.enable_mp));
    let (watcher, snapshot, broadcast_tx) = StateWatcher::new(
        config.mod_dir.clone(),
        !config.mod_dir_explicit,
        config.poll_ms,
        config.stale_ms,
        cmd_writer.clone(),
    );

    tokio::spawn(watcher.run());

    if config.mock {
        tokio::spawn(run_mock_game_loop(config.mod_dir.clone()));
    }

    let app_state = AppState {
        config: config.clone(),
        pairing: pairing_mgr.clone(),
        cmd_writer,
        snapshot,
        broadcast_tx,
        mp_hooks,
    };

    let router = build_router(app_state);
    let bind_addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = match TcpListener::bind(bind_addr).await {
        Ok(l) => l,
        Err(err) => {
            eprintln!("error: failed to bind {bind_addr}: {err}");
            std::process::exit(1);
        }
    };

    let pair_url;
    let paired_count;
    {
        let p = pairing_mgr.read().await;
        pair_url = p.current().pair_url.clone();
        paired_count = p.paired_count();
        let ui_label = find_phone_ui_path(&config)
            .map(|u| u.display().to_string())
            .unwrap_or_else(|| "built-in fallback".to_string());

        println!(
            "Syndicate Companion v1.2 listening on http://0.0.0.0:{}",
            config.port
        );
        println!("  Mod data dir : {}", config.mod_dir.display());
        println!("  Phone UI     : {ui_label}");
        println!("  LAN URL      : {}", p.current().url);
        println!("  PC Pair Page : {pair_url}");
        println!("  Paired       : {paired_count}");
        println!(
            "  Mock mode    : {}",
            if config.mock { "ENABLED" } else { "off" }
        );
    }

    if paired_count == 0 && !config.no_open {
        open_browser_url(&pair_url);
    }

    let shutdown = async {
        let _ = tokio::signal::ctrl_c().await;
        println!("\nShutting down Syndicate Companion v1.2…");
    };

    let result = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await;

    pairing_mgr.write().await.mark_inactive();

    if let Err(err) = result {
        eprintln!("server error: {err}");
        std::process::exit(1);
    }
}
