//! Crime Syndicate — Companion Real-Time IPC Drop-in (`companion_wireup.rs`)
//!
//! Drop directly into `C:\Users\davic\mod-crime-syndicate\src\companion_wireup.rs`.
//!
//! Hard invariants preserved:
//! - `#![no_std]` + `alloc` only (zero extra crates, zero networking, zero Win32 imports)
//! - `ep=0`, `imports=0`, `tls=False` remain spotless
//! - Uses exact VIper ABI v2 file-drop signatures from `diversion_trainer.rs` / `playtest_missions.rs`:
//!     * `g.read_mod_file("cmd.json") -> Result<Vec<u8>, _>`
//!     * `g.write_mod_file("state.json", bytes) -> Result<_, _>`
//!     * `g.read_mod_file("companion_pairing.json") -> Result<Vec<u8>, _>` (lazy, Settings only)
//! - Silent execution: commands dispatch with `phone: Option<&mut PhoneSession> = None`
//!   so there is ZERO phone pull-out animation.

#![allow(dead_code)]

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::sync::atomic::{AtomicU64, Ordering};
use alloc::rc::Rc;

use viper::Game;

use crate::phone::build_phone_state_json;
use crate::ModState;

pub const FILE_STATE: &str = "state.json";
pub const FILE_CMD: &str = "cmd.json";
pub const FILE_PAIRING: &str = "companion_pairing.json";

/// Poll `cmd.json` every 200 ms.
pub const CMD_POLL_INTERVAL_MS: u64 = 200;
/// Flush `state.json` at most every 750 ms when its FNV-1a hash changes.
pub const STATE_DIRTY_INTERVAL_MS: u64 = 750;
/// Keepalive heartbeat flush every 3000 ms even when idle so the bridge
/// (`stale_ms = 5000`) never falsely marks GTA VI offline.
pub const STATE_HEARTBEAT_INTERVAL_MS: u64 = 3000;

static LAST_ACK_SEQ: AtomicU64 = AtomicU64::new(0);
static LAST_CMD_POLL_MS: AtomicU64 = AtomicU64::new(0);
static LAST_STATE_FLUSH_MS: AtomicU64 = AtomicU64::new(0);
static LAST_STATE_HASH: AtomicU64 = AtomicU64::new(0);
static LAST_ACK_OK: AtomicU64 = AtomicU64::new(1); // 1 = "ok", 0 = "error"

/// Call from `src/lib.rs:on_tick` right after `let now = g.now_ms();`.
///
/// `apply_msg` executes a flattened `PhoneAction` JSON string (e.g.
/// `{"action":"garage_call","idx":5}`) silently with `phone = None`
/// (NO pull-out animation).
pub(crate) fn tick_companion<F>(
    g: &Game<'_>,
    state: &Rc<RefCell<ModState>>,
    now_ms: u64,
    mut apply_msg: F,
) where
    F: FnMut(&str) -> bool,
{
    let mut acked_this_tick = false;

    // 1. Poll cmd.json (~200 ms)
    let last_poll = LAST_CMD_POLL_MS.load(Ordering::Relaxed);
    if now_ms.saturating_sub(last_poll) >= CMD_POLL_INTERVAL_MS {
        LAST_CMD_POLL_MS.store(now_ms, Ordering::Relaxed);
        if let Ok(bytes) = g.read_mod_file(FILE_CMD) {
            if let Ok(raw) = core::str::from_utf8(&bytes) {
                if let Some((seq, action_msg)) = parse_bridge_cmd(raw) {
                    let prev_seq = LAST_ACK_SEQ.load(Ordering::Relaxed);
                    if seq > prev_seq {
                        let ok = apply_msg(&action_msg);
                        LAST_ACK_SEQ.store(seq, Ordering::Relaxed);
                        LAST_ACK_OK.store(if ok { 1 } else { 0 }, Ordering::Relaxed);
                        acked_this_tick = true;
                    }
                }
            }
        }
    }

    // 2. Dirty-checked (FNV-1a) + 3000 ms keepalive flush of state.json
    let last_flush = LAST_STATE_FLUSH_MS.load(Ordering::Relaxed);
    let elapsed = now_ms.saturating_sub(last_flush);
    let due_dirty = acked_this_tick || elapsed >= STATE_DIRTY_INTERVAL_MS;
    let due_heartbeat = elapsed >= STATE_HEARTBEAT_INTERVAL_MS;

    if !due_dirty && !due_heartbeat {
        return;
    }

    let phone_json = {
        let st = state.borrow();
        build_phone_state_json(&st)
    };
    let hash = fnv1a_64(phone_json.as_bytes());
    let prev_hash = LAST_STATE_HASH.load(Ordering::Relaxed);

    if !acked_this_tick && !due_heartbeat && hash == prev_hash {
        return;
    }

    let last_ack_seq = LAST_ACK_SEQ.load(Ordering::Relaxed);
    let last_ack_status = if LAST_ACK_OK.load(Ordering::Relaxed) == 1 {
        "ok"
    } else {
        "error"
    };

    // Envelope matches `companion/src/state_watch.rs` and `companion-shim.js` byte-for-byte.
    // `phone_state` carries the exact `build_phone_state_json(st)` object so `phone_ui.html`
    // renders real game state via `window.viper.onmessage`.
    let envelope = format!(
        "{{\"schema\":1,\"ts_ms\":{},\"game_online\":true,\"last_ack_seq\":{},\"last_ack_status\":\"{}\",\"phone_state\":{}}}",
        now_ms,
        last_ack_seq,
        last_ack_status,
        phone_json
    );

    if g.write_mod_file(FILE_STATE, envelope.as_bytes()).is_ok() {
        LAST_STATE_HASH.store(hash, Ordering::Relaxed);
        LAST_STATE_FLUSH_MS.store(now_ms, Ordering::Relaxed);
    }
}

/// Lazy reader for `companion_pairing.json`.
/// Call ONLY while Syndicate OS -> Settings -> Companion App is open.
pub(crate) fn read_pairing_lazy(g: &Game<'_>, settings_companion_open: bool) -> Option<String> {
    if !settings_companion_open {
        return None;
    }
    let bytes = g.read_mod_file(FILE_PAIRING).ok()?;
    String::from_utf8(bytes).ok()
}

/// Converts a bridge `cmd.json` object:
///   {"schema":1,"seq":43,"issued_ms":...,"source":"companion","silent":true,"action":"garage_call","payload":{"idx":5}}
/// into `(seq, msg_json)` where `msg_json` is a flat JSON object ready for `PhoneAction::parse(msg)`:
///   {"action":"garage_call","idx":5}
///
/// Also supports pre-wrapped `{"action":"garage_call","payload":{"action":"garage_call","idx":5}}`
/// and empty payload `{}`.
pub fn parse_bridge_cmd(raw: &str) -> Option<(u64, String)> {
    let schema = extract_u64(raw, "schema").unwrap_or(1);
    if schema != 1 {
        return None;
    }

    let seq = extract_u64(raw, "seq")?;
    let action = extract_str(raw, "action")?;

    if let Some(payload_obj) = extract_object(raw, "payload") {
        let inner = payload_obj
            .strip_prefix('{')?
            .strip_suffix('}')?
            .trim();

        // If payload already includes `"action":`, pass it straight through to PhoneAction::parse.
        if find_key_value_start(payload_obj, "action").is_some() {
            return Some((seq, String::from(payload_obj)));
        }

        if inner.is_empty() {
            return Some((seq, format!("{{\"action\":\"{}\"}}", action)));
        }

        // Flatten top-level `action` + `payload` fields into a single JSON object.
        let mut out = String::with_capacity(action.len() + inner.len() + 20);
        out.push_str("{\"action\":\"");
        out.push_str(action);
        out.push_str("\",");
        out.push_str(inner);
        out.push('}');
        return Some((seq, out));
    }

    Some((seq, format!("{{\"action\":\"{}\"}}", action)))
}

/// FNV-1a 64-bit content hash for zero-alloc dirty checking.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn find_key_value_start<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let bytes = json.as_bytes();
    let kbytes = key.as_bytes();
    let mut i = 0;

    while i + kbytes.len() + 2 < bytes.len() {
        if bytes[i] == b'"'
            && &bytes[i + 1..i + 1 + kbytes.len()] == kbytes
            && bytes[i + 1 + kbytes.len()] == b'"'
        {
            let mut j = i + 2 + kbytes.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                return Some(&json[j..]);
            }
        }
        i += 1;
    }
    None
}

fn extract_u64(json: &str, key: &str) -> Option<u64> {
    let tail = find_key_value_start(json, key)?;
    let mut val: u64 = 0;
    let mut saw_digit = false;
    for b in tail.bytes() {
        if b.is_ascii_digit() {
            saw_digit = true;
            val = val.checked_mul(10)?.checked_add((b - b'0') as u64)?;
        } else {
            break;
        }
    }
    if saw_digit { Some(val) } else { None }
}

fn extract_str<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let tail = find_key_value_start(json, key)?;
    let rest = tail.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

/// Extracts a balanced JSON object `{ ... }` value for `key`, respecting quoted strings & escapes.
fn extract_object<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let tail = find_key_value_start(json, key)?;
    if !tail.starts_with('{') {
        return None;
    }

    let bytes = tail.as_bytes();
    let mut depth: usize = 0;
    let mut in_str = false;
    let mut escaped = false;

    for (idx, &b) in bytes.iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }

        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&tail[..=idx]);
                }
            }
            _ => {}
        }
    }
    None
}
