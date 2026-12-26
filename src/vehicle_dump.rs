//! v1.0.0-beta.42 TestFright developer tool "Dump current vehicle" (deidarazika's paint-job
//! comparison): writes everything VIper can read about the vehicle the player is in to a
//! timestamped JSON file in the mod's folder, so a dump before and after a paint shop visit can be
//! compared field by field. Only real reads: what the game does not expose to mods yet is listed
//! under `not_readable`, never guessed.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write as _;

use viper::{Door, Game, Result, Vehicle, Wheel};
use viper_rt::sys;

use crate::{empire, ModState};

/// GTA V style appearance fields that GTA VI does not expose to mods (yet). Listed in every dump
/// so a reader knows they were not left out by accident.
const NOT_READABLE: &[&str] = &[
    "primary / secondary / pearlescent / wheel / interior / dashboard colour indices",
    "custom primary / secondary RGB (the one readable colour is tint_rgb)",
    "livery",
    "mod kit and numbered mod slots (GTA VI uses the customisation items below instead)",
    "extras",
    "tyre smoke colour",
    "window tint",
    "neon lights",
    "plate text and plate style",
];

const STAMP_FILE: &str = "vehicle_dump.stamp";

/// Days since 1970-01-01 -> (year, month, day) (proleptic Gregorian).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// A Windows FILETIME (100 ns since 1601-01-01 UTC) -> (y, mo, d, h, mi, s) in UTC.
pub(crate) fn filetime_utc(ft: u64) -> Option<(i64, u32, u32, u32, u32, u32)> {
    let secs = (ft / 10_000_000) as i64 - 11_644_473_600;
    if secs <= 0 {
        return None;
    }
    let (y, mo, d) = civil_from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400) as u32;
    Some((y, mo, d, t / 3_600, (t / 60) % 60, t % 60))
}

/// The real time now (UTC), read from the last-write time of a file the mod writes for it (VIper
/// has no wall clock, and this needs no extra import).
fn utc_now(g: &Game<'_>) -> Option<(i64, u32, u32, u32, u32, u32)> {
    g.write_mod_file(STAMP_FILE, b"stamp").ok()?;
    let ft = g.mod_files("").ok()?.into_iter().find(|e| e.name.eq_ignore_ascii_case(STAMP_FILE))?.modified;
    let _ = g.delete_mod_file(STAMP_FILE);
    filetime_utc(ft)
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn num(v: f32) -> String {
    if v.is_finite() {
        format!("{v:.4}")
    } else {
        String::from("null")
    }
}

fn or_null<T>(r: Result<T>, f: impl FnOnce(T) -> String) -> String {
    r.map_or_else(|_| String::from("null"), f)
}

const WHEEL_NAMES: [&str; 6] = ["front_left", "front_right", "mid_left", "mid_right", "rear_left", "rear_right"];
const DOORS: [(Door, &str); 6] = [
    (Door::FrontLeft, "front_left"),
    (Door::FrontRight, "front_right"),
    (Door::RearLeft, "rear_left"),
    (Door::RearRight, "rear_right"),
    (Door::Hood, "hood"),
    (Door::Trunk, "trunk"),
];

/// Builds the dump JSON for `v`.
pub(crate) fn dump_json(g: &Game<'_>, st: &mut ModState, v: &Vehicle<'_>, utc: &str) -> String {
    let mut j = String::with_capacity(8 * 1024);
    j.push_str("{\n");
    let _ = writeln!(j, "  \"tool\": \"Crime Syndicate vehicle dump\",");
    let _ = writeln!(j, "  \"mod_version\": {},", esc(env!("CARGO_PKG_VERSION")));
    let _ = writeln!(j, "  \"dumped_utc\": {},", esc(utc));
    let d = g.date();
    let (h, m, s) = g.clock_time();
    let _ = writeln!(j, "  \"game_clock\": \"{:04}-{:02}-{:02} {:02}:{:02}:{:02}\",", d.year, d.month, d.day, h, m, s);

    // Model.
    let model = v.model().ok();
    let hash = model.map(|m| m.hash());
    let cat = hash.and_then(|h| g.vehicle_models().into_iter().find(|vm| vm.model.hash() == h));
    j.push_str("  \"model\": {");
    match hash {
        Some(h) => {
            let _ = write!(j, "\"hash\": \"{h:#018x}\"");
        }
        None => j.push_str("\"hash\": null"),
    }
    if let Some(vm) = &cat {
        let _ = write!(j, ", \"name\": {}, \"make\": {}, \"label\": {}", esc(&vm.name), esc(&vm.make), esc(&vm.label()));
    }
    j.push_str("},\n");

    // Which Syndicate garage vehicle this model is (if any), and the gang colour the mod paints.
    let mut garage: Vec<&str> = Vec::new();
    if let Some(h) = hash {
        for i in 0..empire::GARAGE.len() {
            if empire::garage_model(g, st, i).is_some_and(|(gm, _)| gm.hash() == h) {
                garage.push(empire::GARAGE[i].label);
            }
        }
    }
    let _ = writeln!(
        j,
        "  \"syndicate_garage_item\": [{}],",
        garage.iter().map(|l| esc(l)).collect::<Vec<_>>().join(", ")
    );
    let _ = writeln!(
        j,
        "  \"gang_colour_rgb\": {},",
        empire::gang_colour(st.colour).map_or(String::from("null"), |(r, gg, b)| format!("[{r}, {gg}, {b}]"))
    );

    // Paint and appearance.
    let _ = writeln!(j, "  \"tint_rgb\": {},", or_null(v.tint(), |(r, gg, b)| format!("[{r}, {gg}, {b}]")));
    let _ = writeln!(j, "  \"dirt\": {},", or_null(v.dirt(), num));

    let items = v.custom_items().unwrap_or_default();
    let mut slots: Vec<u32> = items.iter().map(|it| it.slot).collect();
    slots.sort_unstable();
    slots.dedup();
    let installed: Vec<_> = items.iter().filter(|it| it.installed).collect();
    let _ = writeln!(
        j,
        "  \"customisation_items\": {{\"allowed\": {}, \"installed\": {}, \"slots\": {},",
        items.len(),
        installed.len(),
        slots.len()
    );
    let _ = writeln!(
        j,
        "    \"installed_list\": [{}],",
        installed.iter().map(|it| format!("{{\"slot\": {}, \"hash\": \"{:#010x}\"}}", it.slot, it.hash)).collect::<Vec<_>>().join(", ")
    );
    j.push_str("    \"by_slot\": [\n");
    for (si, slot) in slots.iter().enumerate() {
        let list: Vec<String> = items
            .iter()
            .filter(|it| it.slot == *slot)
            .map(|it| format!("{{\"hash\": \"{:#010x}\", \"installed\": {}}}", it.hash, it.installed))
            .collect();
        let _ = write!(j, "      {{\"slot\": {}, \"items\": [{}]}}", slot, list.join(", "));
        j.push_str(if si + 1 < slots.len() { ",\n" } else { "\n" });
    }
    j.push_str("    ]\n  },\n");

    let parts = v.parts().unwrap_or_default();
    let _ = writeln!(
        j,
        "  \"part_flags\": [{}],",
        parts.iter().map(|p| format!("{{\"hash\": \"{:#010x}\", \"on\": {}}}", p.hash, p.on)).collect::<Vec<_>>().join(", ")
    );

    // Tyres, doors, body.
    let _ = write!(
        j,
        "  \"tyres\": {{\"can_burst\": {}, \"wheel_count\": {}",
        or_null(v.tyres_can_burst(), |b| format!("{b}")),
        or_null(v.wheel_count(), |n| format!("{n}"))
    );
    for (i, w) in Wheel::ALL.iter().enumerate() {
        let _ = write!(
            j,
            ", \"{}\": {{\"burst\": {}, \"on_rim\": {}}}",
            WHEEL_NAMES[i],
            or_null(v.is_tyre_burst(*w, false), |b| format!("{b}")),
            or_null(v.is_tyre_burst(*w, true), |b| format!("{b}"))
        );
    }
    j.push_str("},\n");
    let _ = write!(j, "  \"doors\": {{\"count\": {}", or_null(v.door_count(), |n| format!("{n}")));
    for (door, name) in DOORS {
        let _ = write!(j, ", \"{name}_open\": {}", or_null(v.door_open_ratio(door), num));
    }
    j.push_str("},\n");
    let _ = writeln!(j, "  \"passenger_seats\": {},", or_null(v.passenger_seats(), |n| format!("{n}")));
    let _ = writeln!(j, "  \"body_health\": {},", or_null(v.entity().health(), |(a, b)| format!("[{}, {}]", num(a), num(b))));
    let _ = writeln!(j, "  \"engine_on\": {},", or_null(v.is_engine_on(), |b| format!("{b}")));
    let _ = writeln!(j, "  \"power_percent\": {},", or_null(v.power_percent(), num));
    let _ = writeln!(j, "  \"invincible\": {},", or_null(v.is_invincible(), |b| format!("{b}")));
    let _ = writeln!(j, "  \"position\": {},", or_null(v.position(), |p| format!("[{}, {}, {}]", num(p.x), num(p.y), num(p.z))));
    let _ = writeln!(j, "  \"heading\": {},", or_null(v.heading(), num));

    let _ = writeln!(
        j,
        "  \"not_readable\": [{}]",
        NOT_READABLE.iter().map(|s| esc(s)).collect::<Vec<_>>().join(", ")
    );
    j.push_str("}\n");
    j
}

/// TestFright > Developer tools > Dump current vehicle.
pub(crate) fn action_dump_vehicle(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player().ok();
    let Some(v) = me.as_ref().and_then(|me| me.vehicle().ok().flatten()) else {
        state.borrow_mut().playtest.last_vehicle_dump = String::from("Get in a vehicle first.");
        return crate::cs_notify(g, "Vehicle dump: get in a vehicle first.");
    };
    let now = utc_now(g);
    let utc = now.map_or(String::from("unknown"), |(y, mo, d, h, mi, s)| {
        format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
    });
    let file = match now {
        Some((y, mo, d, h, mi, s)) => format!("vehicle_dump_{y:04}{mo:02}{d:02}_{h:02}{mi:02}{s:02}.json"),
        None => format!("vehicle_dump_{}.json", g.now_ms()),
    };
    let json = {
        let mut st = state.borrow_mut();
        dump_json(g, &mut st, &v, &utc)
    };
    viper::log!("crime-syndicate: vehicle dump {file}\n{json}");
    let msg = if g.write_mod_file(&file, json.as_bytes()).is_ok() {
        format!("Saved {file}")
    } else {
        format!("Could not save {file} (written to the mod log instead)")
    };
    state.borrow_mut().playtest.last_vehicle_dump = msg.clone();
    crate::cs_notify(g, &msg)
}


const MEM_DUMP_LEN: usize = 0x2000;
const SUB_PTR_OFFSETS: [usize; 6] = [0x10, 0x20, 0x28, 0x38, 0x80, 0xf0];
const SUB_PTR_DUMP_LEN: usize = 0x1000;

fn is_canonical_user_addr(addr: usize) -> bool {
    (0x1_0000..0x7FFF_FFFE_0000).contains(&addr)
}

/// Dev-tool helper: safely reads an 8-byte little-endian `u64` pointer from `addr` after
/// verifying the full 8-byte range lies within a single readable region via `viper_rt::sys::query`.
fn read_ptr_u64(addr: usize) -> Option<u64> {
    if !is_canonical_user_addr(addr) {
        return None;
    }
    let end = addr.checked_add(8)?;
    let r = sys::query(addr)?;
    if !r.readable() || end > r.base.saturating_add(r.size) {
        return None;
    }
    // SAFETY: `sys::query(addr)` confirmed `[addr, addr + 8)` lies within a single mapped,
    // readable region of the current process address space, and `addr` is a non-null canonical
    // user-space address. Reading `u8` has alignment 1 and no invalid bit patterns; we copy out
    // immediately via `from_le_bytes` without retaining any borrow.
    let bytes = unsafe { core::slice::from_raw_parts(addr as *const u8, 8) };
    let mut raw = [0u8; 8];
    raw.copy_from_slice(bytes);
    Some(u64::from_le_bytes(raw))
}

/// Dev-tool helper: reads up to `max_len` bytes starting at `base`, checking each memory region
/// with `viper_rt::sys::query` and stopping cleanly before any unreadable/unmapped boundary.
/// Generated `vehicle_mem_*.bin` dumps are raw game memory artifacts and must never be committed.
fn read_readable_prefix(base: usize, max_len: usize) -> Vec<u8> {
    if !is_canonical_user_addr(base) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(max_len);
    let mut cursor = base;
    while out.len() < max_len {
        let Some(r) = sys::query(cursor) else { break };
        if !r.readable() {
            break;
        }
        let region_end = r.base.saturating_add(r.size);
        if cursor >= region_end {
            break;
        }
        let avail = region_end - cursor;
        let take = avail.min(max_len - out.len());
        // SAFETY: `sys::query(cursor)` confirmed `[cursor, cursor + take)` lies within a single
        // mapped readable region. We copy immediately into our owned `Vec<u8>`.
        let slice = unsafe { core::slice::from_raw_parts(cursor as *const u8, take) };
        out.extend_from_slice(slice);
        cursor = match cursor.checked_add(take) {
            Some(c) => c,
            None => break,
        };
    }
    out
}

/// TestFright > Developer tools > Dump vehicle memory (dev tool for diffing Slot 0 and its 6
/// sub-object pointers `[+0x10, +0x20, +0x28, +0x38, +0x80, +0xf0]` before/after a single shop
/// paint). Saves `vehicle_mem_<stamp>.bin`, `vehicle_mem_<stamp>_ptr_<off>.bin`, and
/// `vehicle_mem_<stamp>_manifest.json`. Local `.bin` dumps are raw game memory and must never be
/// committed to Git.
pub(crate) fn action_dump_vehicle_mem(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player().ok();
    let Some(v) = me.as_ref().and_then(|me| me.vehicle().ok().flatten()) else {
        let msg = String::from("Get in a vehicle first.");
        state.borrow_mut().playtest.last_vehicle_dump = msg.clone();
        return crate::cs_notify(g, &msg);
    };
    let model_label = v
        .model()
        .ok()
        .map(|m| m.hash())
        .map_or_else(|| String::from("unknown"), |h| {
            g.vehicle_models()
                .into_iter()
                .find(|vm| vm.model.hash() == h)
                .map_or_else(|| format!("{h:#018x}"), |vm| vm.label())
        });
    let base = v.address();
    let bytes = read_readable_prefix(base, MEM_DUMP_LEN);
    if bytes.is_empty() {
        let msg = format!("Could not read vehicle memory @ {base:#x}");
        state.borrow_mut().playtest.last_vehicle_dump = msg.clone();
        return crate::cs_notify(g, &msg);
    }
    let stamp = match utc_now(g) {
        Some((y, mo, d, h, mi, sec)) => format!("{y:04}{mo:02}{d:02}_{h:02}{mi:02}{sec:02}"),
        None => format!("{}", g.now_ms()),
    };
    let slot0_file = format!("vehicle_mem_{stamp}.bin");
    let slot0_saved = g.write_mod_file(&slot0_file, &bytes).is_ok();

    let mut sub_entries = String::new();
    let mut sub_saved = 0usize;
    for (i, &off) in SUB_PTR_OFFSETS.iter().enumerate() {
        if i > 0 {
            sub_entries.push(',');
        }
        let slot_addr = base.checked_add(off);
        let Some(ptr) = slot_addr.and_then(read_ptr_u64) else {
            let _ = write!(
                sub_entries,
                "{{\"offset\":\"0x{off:x}\",\"ptr\":null,\"status\":\"slot_unreadable\",\"file\":null,\"bytes\":0}}"
            );
            continue;
        };
        if ptr == 0 {
            let _ = write!(
                sub_entries,
                "{{\"offset\":\"0x{off:x}\",\"ptr\":\"0x0\",\"status\":\"null\",\"file\":null,\"bytes\":0}}"
            );
            continue;
        }
        let target = ptr as usize;
        if !is_canonical_user_addr(target) {
            let _ = write!(
                sub_entries,
                "{{\"offset\":\"0x{off:x}\",\"ptr\":\"0x{ptr:x}\",\"status\":\"non_canonical\",\"file\":null,\"bytes\":0}}"
            );
            continue;
        }
        let sub_bytes = read_readable_prefix(target, SUB_PTR_DUMP_LEN);
        if sub_bytes.is_empty() {
            let _ = write!(
                sub_entries,
                "{{\"offset\":\"0x{off:x}\",\"ptr\":\"0x{ptr:x}\",\"status\":\"unreadable\",\"file\":null,\"bytes\":0}}"
            );
            continue;
        }
        let sub_file = format!("vehicle_mem_{stamp}_ptr_{off:02x}.bin");
        let ok = g.write_mod_file(&sub_file, &sub_bytes).is_ok();
        if ok {
            sub_saved += 1;
        }
        let status = if ok { "saved" } else { "save_failed" };
        let _ = write!(
            sub_entries,
            "{{\"offset\":\"0x{off:x}\",\"ptr\":\"0x{ptr:x}\",\"status\":\"{status}\",\"file\":{},\"bytes\":{}}}",
            esc(&sub_file),
            sub_bytes.len()
        );
    }

    let manifest_file = format!("vehicle_mem_{stamp}_manifest.json");
    let manifest = format!(
        "{{\"model\":{},\"base\":\"0x{base:x}\",\"slot0_file\":{},\"slot0_bytes\":{},\"slot0_saved\":{slot0_saved},\"sub_ptr_dump_len\":{SUB_PTR_DUMP_LEN},\"sub_pointers\":[{sub_entries}]}}\n",
        esc(&model_label),
        esc(&slot0_file),
        bytes.len()
    );
    let manifest_saved = g.write_mod_file(&manifest_file, manifest.as_bytes()).is_ok();

    viper::log!(
        "crime-syndicate: vehicle mem dump {slot0_file} saved={slot0_saved} model=\"{model_label}\" base={base:#x} bytes={} sub_saved={sub_saved}/{} manifest_saved={manifest_saved}",
        bytes.len(),
        SUB_PTR_OFFSETS.len()
    );
    let msg = if slot0_saved {
        format!(
            "Saved {slot0_file} ({} B) + {sub_saved}/{} sub-ptrs + {manifest_file}",
            bytes.len(),
            SUB_PTR_OFFSETS.len()
        )
    } else {
        format!("Could not save {slot0_file} ({} bytes @ {base:#x})", bytes.len())
    };
    state.borrow_mut().playtest.last_vehicle_dump = msg.clone();
    crate::cs_notify(g, &msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_converts_to_utc() {
        // 2026-12-19 14:32:05 UTC = unix 1797690725.
        let ft = (1_797_690_725u64 + 11_644_473_600) * 10_000_000;
        assert_eq!(filetime_utc(ft), Some((2026, 12, 19, 14, 32, 5)));
        // 2000-02-29 00:00:00 UTC = unix 951782400.
        let ft = (951_782_400u64 + 11_644_473_600) * 10_000_000;
        assert_eq!(filetime_utc(ft), Some((2000, 2, 29, 0, 0, 0)));
        assert_eq!(filetime_utc(0), None);
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(esc("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
        assert_eq!(num(f32::NAN), "null");
    }

    #[test]
    fn developer_tools_page_has_the_dump_button() {
        let html = include_str!("phone_ui.html");
        assert!(html.contains("data-act=\"dump_vehicle\">Dump current vehicle</button>"));
        assert!(html.contains("s.qa.lastVehDump"));
    }
}
