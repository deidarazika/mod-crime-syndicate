use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use tokio::sync::{broadcast, RwLock};

use crate::cmd_writer::{atomic_write_json, CmdWriter};
use crate::config::detect_best_mod_dir;

#[derive(Clone, Debug)]
pub struct StateSnapshot {
    pub value: Value,
    pub game_alive: bool,
    pub active_mod_dir: PathBuf,
    pub last_change: Option<Instant>,
    pub has_cached: bool,
}

pub struct StateWatcher {
    cache_path: PathBuf,
    auto_detect_mod_dir: bool,
    poll_interval: Duration,
    stale_after: Duration,
    snapshot: Arc<RwLock<StateSnapshot>>,
    cmd_writer: Arc<CmdWriter>,
    tx: broadcast::Sender<String>,
}

impl StateWatcher {
    pub fn new(
        initial_mod_dir: PathBuf,
        auto_detect_mod_dir: bool,
        poll_ms: u64,
        stale_ms: u64,
        cmd_writer: Arc<CmdWriter>,
    ) -> (Self, Arc<RwLock<StateSnapshot>>, broadcast::Sender<String>) {
        let cache_path = initial_mod_dir.join("cached_state.json");
        let cached_val = load_cached_state(&cache_path);
        let has_cached = cached_val.is_some();

        let snapshot = Arc::new(RwLock::new(StateSnapshot {
            value: cached_val.unwrap_or_else(|| Value::Object(Map::new())),
            game_alive: false,
            active_mod_dir: initial_mod_dir,
            last_change: None,
            has_cached,
        }));
        let (tx, _) = broadcast::channel(64);
        let watcher = Self {
            cache_path,
            auto_detect_mod_dir,
            poll_interval: Duration::from_millis(poll_ms),
            stale_after: Duration::from_millis(stale_ms),
            snapshot: snapshot.clone(),
            cmd_writer,
            tx: tx.clone(),
        };
        (watcher, snapshot, tx)
    }

    pub async fn run(self) {
        let mut ticker = tokio::time::interval(self.poll_interval);
        let mut last_modified = None;
        let mut last_len: Option<u64> = None;
        let mut rescan_counter: u64 = 0;

        loop {
            ticker.tick().await;
            rescan_counter = rescan_counter.wrapping_add(1);

            let current_dir = {
                let mut guard = self.snapshot.write().await;
                if self.auto_detect_mod_dir && !guard.game_alive && rescan_counter % 15 == 0 {
                    let best = detect_best_mod_dir();
                    if best != guard.active_mod_dir {
                        println!("[bridge] switched active mod dir -> {}", best.display());
                        guard.active_mod_dir = best;
                        last_modified = None;
                        last_len = None;
                    }
                }
                guard.active_mod_dir.clone()
            };

            let state_path = current_dir.join("state.json");
            let meta = fs::metadata(&state_path).ok();
            let mut parsed: Option<Value> = None;

            if let Some(m) = meta {
                let mtime = m.modified().ok();
                let len = Some(m.len());
                if mtime != last_modified || len != last_len {
                    if let Ok(raw) = fs::read_to_string(&state_path) {
                        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                            last_modified = mtime;
                            last_len = len;
                            parsed = Some(val);
                        }
                    }
                }
            }

            let now = Instant::now();
            let mut event_json: Option<String> = None;
            let mut came_online = false;

            {
                let mut guard = self.snapshot.write().await;

                if let Some(new_val) = parsed {
                    let was_alive = guard.game_alive;
                    let patch = json_merge_diff(&guard.value, &new_val);
                    guard.value = new_val.clone();
                    guard.game_alive = true;
                    guard.has_cached = true;
                    guard.last_change = Some(now);

                    let _ = atomic_write_json(&self.cache_path, &new_val);

                    if !was_alive {
                        came_online = true;
                    }

                    let patch_non_empty = patch
                        .as_object()
                        .map(|o| !o.is_empty())
                        .unwrap_or(true);

                    if patch_non_empty || !was_alive {
                        let msg = serde_json::json!({
                            "type": "state_diff",
                            "game_alive": true,
                            "has_cached": true,
                            "patch": patch,
                        });
                        event_json = Some(msg.to_string());
                    }
                } else if guard.game_alive {
                    if let Some(last) = guard.last_change {
                        let age = now.saturating_duration_since(last);
                        if age >= self.stale_after {
                            guard.game_alive = false;
                            let msg = serde_json::json!({
                                "type": "game_status",
                                "game_alive": false,
                                "has_cached": guard.has_cached,
                                "last_state_age_ms": age.as_millis() as u64,
                            });
                            event_json = Some(msg.to_string());
                        }
                    }
                }
            }

            // When GTA VI transitions offline -> online, flush queued offline empire command.
            if came_online || {
                let guard = self.snapshot.read().await;
                guard.game_alive
            } {
                if let Some(seq) = self.cmd_writer.flush_offline_queue_head(&current_dir) {
                    println!("[bridge] flushed queued offline cmd -> seq={seq}");
                }
            }

            if let Some(payload) = event_json {
                let _ = self.tx.send(payload);
            }
        }
    }
}

fn load_cached_state(path: &PathBuf) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    if val.is_object() {
        Some(val)
    } else {
        None
    }
}

/// Computes an RFC 7396 JSON Merge Patch transforming `old` into `new`.
pub fn json_merge_diff(old: &Value, new: &Value) -> Value {
    match (old, new) {
        (Value::Object(old_map), Value::Object(new_map)) => {
            let mut patch = Map::new();

            for (k, new_v) in new_map {
                match old_map.get(k) {
                    Some(old_v) if old_v == new_v => {}
                    Some(old_v) => {
                        patch.insert(k.clone(), json_merge_diff(old_v, new_v));
                    }
                    None => {
                        patch.insert(k.clone(), new_v.clone());
                    }
                }
            }

            for k in old_map.keys() {
                if !new_map.contains_key(k) {
                    patch.insert(k.clone(), Value::Null);
                }
            }

            Value::Object(patch)
        }
        _ => new.clone(),
    }
}
