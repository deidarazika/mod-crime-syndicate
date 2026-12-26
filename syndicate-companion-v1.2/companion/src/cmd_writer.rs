use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompanionCommand {
    pub schema: u32,
    pub seq: u64,
    pub issued_ms: u64,
    pub source: String,
    pub silent: bool,
    pub device_id: String,
    pub action: String,
    pub payload: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OfflineQueuedCommand {
    pub schema: u32,
    pub issued_unix_ms: u64,
    pub device_id: String,
    pub action: String,
    pub payload: Value,
}

pub struct CmdWriter {
    default_dir: PathBuf,
    next_seq: AtomicU64,
}

impl CmdWriter {
    pub fn new(mod_dir: &Path) -> Self {
        let cmd_path = mod_dir.join("cmd.json");
        let state_path = mod_dir.join("state.json");
        let seed_cmd = read_u64_field(&cmd_path, "seq").unwrap_or(0);
        let seed_ack = read_u64_field(&state_path, "last_ack_seq").unwrap_or(0);
        let start = seed_cmd.max(seed_ack).saturating_add(1);

        Self {
            default_dir: mod_dir.to_path_buf(),
            next_seq: AtomicU64::new(start),
        }
    }

    pub fn write_command_to(
        &self,
        target_dir: &Path,
        device_id: &str,
        action: &str,
        payload: Value,
    ) -> Result<u64, String> {
        let action = action.trim();
        if action.is_empty() || action.len() > 64 {
            return Err("action must be 1..64 characters".to_string());
        }

        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst);
        let cmd = CompanionCommand {
            schema: 1,
            seq,
            issued_ms: now_ms(),
            source: "companion".to_string(),
            silent: true,
            device_id: device_id.to_string(),
            action: action.to_string(),
            payload,
        };

        atomic_write_json(&target_dir.join("cmd.json"), &cmd)?;
        Ok(seq)
    }

    /// Appends an allowed empire/economy command to `offline_queue.json` while GTA VI is closed.
    pub fn enqueue_offline(
        &self,
        device_id: &str,
        action: &str,
        payload: Value,
        issued_unix_ms: Option<u64>,
    ) -> Result<usize, String> {
        let path = self.default_dir.join("offline_queue.json");
        let mut queue = load_offline_queue(&path);
        queue.push(OfflineQueuedCommand {
            schema: 1,
            issued_unix_ms: issued_unix_ms.unwrap_or_else(now_ms),
            device_id: device_id.to_string(),
            action: action.trim().to_string(),
            payload,
        });
        atomic_write_json(&path, &queue)?;
        Ok(queue.len())
    }

    /// Flushes queued offline commands into `cmd.json` one by one when GTA VI comes back online.
    pub fn flush_offline_queue_head(&self, target_dir: &Path) -> Option<u64> {
        let path = self.default_dir.join("offline_queue.json");
        let mut queue = load_offline_queue(&path);
        if queue.is_empty() {
            return None;
        }
        let item = queue.remove(0);
        let seq = self
            .write_command_to(target_dir, &item.device_id, &item.action, item.payload)
            .ok()?;
        let _ = atomic_write_json(&path, &queue);
        Some(seq)
    }

    pub fn offline_queue_len(&self) -> usize {
        load_offline_queue(&self.default_dir.join("offline_queue.json")).len()
    }
}

fn load_offline_queue(path: &Path) -> Vec<OfflineQueuedCommand> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<OfflineQueuedCommand>>(&raw).unwrap_or_default()
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn read_u64_field(path: &Path, key: &str) -> Option<u64> {
    let raw = fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    val.get(key)?.as_u64()
}

/// Atomically writes JSON to `target` via sibling temp file + sync + rename.
/// Includes a short retry loop to survive transient Windows file-lock contention.
pub fn atomic_write_json<T: Serialize>(target: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create dir {}: {e}", parent.display()))?;
    }

    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| format!("failed to serialize JSON for {}: {e}", target.display()))?;

    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("payload.json");
    let tmp_path = target.with_file_name(format!(".{file_name}.tmp.{}.{}", std::process::id(), seq));

    {
        let mut f = File::create(&tmp_path)
            .map_err(|e| format!("failed to create temp file {}: {e}", tmp_path.display()))?;
        f.write_all(&bytes)
            .map_err(|e| format!("failed to write temp file {}: {e}", tmp_path.display()))?;
        f.sync_all()
            .map_err(|e| format!("failed to sync temp file {}: {e}", tmp_path.display()))?;
    }

    let mut last_err = None;
    for attempt in 0..8 {
        match fs::rename(&tmp_path, target) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(10 + attempt * 5));
            }
        }
    }

    let _ = fs::remove_file(&tmp_path);
    Err(format!(
        "failed to atomically replace {}: {}",
        target.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}
