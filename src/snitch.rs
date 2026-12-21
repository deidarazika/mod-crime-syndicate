//! v1.0.0-beta.38: Snitch saved pins (deidarazika's S81 "My Pins").
//!
//! The boss drops a pin where they stand, sets the GPS to a pin, deletes one, and exports them with
//! the other scouted locations (`syndicate_locations.txt`). Saved in `syndicate.pins`.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::{Game, Result, Vec3};

use crate::{context, cs_notify, save_store, ModState};

pub(crate) const STORE_PINS: &str = "syndicate.pins";
pub(crate) const MAX_PINS: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SavedPin {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
    pub(crate) label: String,
}

/// `x,y,z,label;x,y,z,label`
pub(crate) fn encode_pins(pins: &[SavedPin]) -> String {
    let parts: Vec<String> = pins
        .iter()
        .map(|p| {
            let label: String = p.label.chars().map(|c| if c == ';' || c == ',' { ' ' } else { c }).collect();
            format!("{:.1},{:.1},{:.1},{}", p.x, p.y, p.z, label)
        })
        .collect();
    parts.join(";")
}

pub(crate) fn decode_pins(raw: &str) -> Vec<SavedPin> {
    raw.split(';')
        .filter_map(|part| {
            let mut it = part.splitn(4, ',');
            let x = it.next()?.trim().parse::<f32>().ok()?;
            let y = it.next()?.trim().parse::<f32>().ok()?;
            let z = it.next()?.trim().parse::<f32>().ok()?;
            let label = String::from(it.next().unwrap_or("Pin"));
            Some(SavedPin { x, y, z, label })
        })
        .take(MAX_PINS)
        .collect()
}

/// "Pin N • near <closest known place>".
pub(crate) fn pin_label(n: usize, x: f32, y: f32) -> String {
    match context::sorted_gang_bases(Some((x, y))).first() {
        Some((_, base, d)) if *d < 1500 => format!("Pin {n} \u{2022} near {}", base.name),
        Some((_, base, _)) => format!("Pin {n} \u{2022} {}", base.region),
        None => format!("Pin {n}"),
    }
}

pub(crate) fn action_pin_here(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let Some(pos) = g.player().ok().and_then(|me| me.position().ok()) else {
        return Ok(());
    };
    let mut st = state.borrow_mut();
    if st.saved_pins.len() >= MAX_PINS {
        drop(st);
        return cs_notify(g, &format!("Snitch holds {MAX_PINS} pins. Delete one first."));
    }
    let n = st.saved_pins.len() + 1;
    let label = pin_label(n, pos.x, pos.y);
    st.saved_pins.push(SavedPin { x: pos.x, y: pos.y, z: pos.z, label: label.clone() });
    save_store(g, &st);
    drop(st);
    cs_notify(g, &format!("Pinned: {label}"))
}

pub(crate) fn action_pin_at(g: &Game<'_>, state: &RefCell<ModState>, x: f32, y: f32) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.saved_pins.len() >= MAX_PINS {
        drop(st);
        return cs_notify(g, &format!("Snitch holds {MAX_PINS} pins. Delete one first."));
    }
    let z = g.player().ok().and_then(|me| me.position().ok()).map_or(0.0, |p| p.z);
    let n = st.saved_pins.len() + 1;
    let label = pin_label(n, x, y);
    st.saved_pins.push(SavedPin { x, y, z, label: label.clone() });
    save_store(g, &st);
    drop(st);
    cs_notify(g, &format!("Pinned: {label}"))
}

pub(crate) fn action_pin_delete(g: &Game<'_>, state: &RefCell<ModState>, idx: usize) -> Result<()> {
    let mut st = state.borrow_mut();
    if idx < st.saved_pins.len() {
        st.saved_pins.remove(idx);
        save_store(g, &st);
    }
    Ok(())
}

pub(crate) fn action_waypoint_at(g: &Game<'_>, state: &RefCell<ModState>, x: f32, y: f32) -> Result<()> {
    let z = g.player().ok().and_then(|me| me.position().ok()).map_or(0.0, |p| p.z);
    let _ = g.set_waypoint(Vec3::new(x, y, z));
    state.borrow_mut().last_waypoint = Some((x, y));
    let near = context::sorted_gang_bases(Some((x, y))).first().map(|(_, b, d)| (b.name, *d));
    let msg = match near {
        Some((name, d)) if d < 1200 => format!("GPS set: near {name} ({:.0}, {:.0})", x, y),
        _ => format!("GPS set: ({:.0}, {:.0})", x, y),
    };
    cs_notify(g, &msg)
}

pub(crate) fn action_pin_waypoint(g: &Game<'_>, state: &RefCell<ModState>, idx: usize) -> Result<()> {
    let pin = state.borrow().saved_pins.get(idx).cloned();
    if let Some(p) = pin {
        let _ = g.set_waypoint(Vec3::new(p.x, p.y, p.z));
        state.borrow_mut().last_waypoint = Some((p.x, p.y));
        return cs_notify(g, &format!("GPS set: {}", p.label));
    }
    Ok(())
}

/// Lines appended to `syndicate_locations.txt`.
pub(crate) fn export_lines(pins: &[SavedPin]) -> String {
    let mut out = String::from("\n# Snitch saved pins\n");
    for p in pins {
        out.push_str(&format!("{:.2}, {:.2}, {:.2}  # {}\n", p.x, p.y, p.z, p.label));
    }
    out
}


/// Plain local CSV file persisting player-driven + nearby moving AI traffic road segments.
pub(crate) const ROAD_MAP_FILE: &str = "snitch_roads.csv";
/// Rolling backup file merged on startup so a mid-write crash can never lose roads.
pub(crate) const ROAD_MAP_BAK_FILE: &str = "snitch_roads.bak.csv";
/// Temporary staging file written and verified before committing `snitch_roads.csv`.
pub(crate) const ROAD_MAP_TMP_FILE: &str = "snitch_roads.csv.tmp";
/// Optional player-shared CSV file automatically merged & deduplicated on startup.
pub(crate) const ROAD_MAP_SHARED_FILE: &str = "snitch_roads_shared.csv";
pub(crate) const MAX_ROAD_SEGMENTS: usize = 3600;
const POSE_SAMPLE_INTERVAL_MS: u64 = 120;
const ROAD_SAMPLE_INTERVAL_MS: u64 = 500;
const ROAD_SAVE_INTERVAL_MS: u64 = 10_000;
const TRAFFIC_RADIUS_M: f32 = 420.0;
const TRAFFIC_MIN_SPEED_MS: f32 = 2.2;
const SEG_DEDUPE_CELL_M: i32 = 16;

#[derive(Clone, Debug, Default)]
pub(crate) struct RoadMap {
    pub(crate) segments: Vec<[i32; 4]>,
    pub(crate) live_pos: Option<(f32, f32)>,
    pub(crate) live_z: f32,
    pub(crate) live_heading: Option<f32>,
    pub(crate) player_segs: u32,
    pub(crate) npc_segs: u32,
    pub(crate) sample_ticks: u32,
    pub(crate) persisted_count: usize,
    pub(crate) last_save_status: String,
    last_player: Option<(f32, f32)>,
    last_player_dir: Option<(f32, f32)>,
    last_veh: Vec<(usize, (f32, f32), Option<(f32, f32)>)>,
    loaded: bool,
    load_attempts: u8,
    dirty: bool,
    last_pose_ms: u64,
    last_sample_ms: u64,
    last_save_ms: u64,
}

fn seg_key(s: [i32; 4]) -> [i32; 4] {
    let a = [s[0].div_euclid(SEG_DEDUPE_CELL_M), s[1].div_euclid(SEG_DEDUPE_CELL_M)];
    let b = [s[2].div_euclid(SEG_DEDUPE_CELL_M), s[3].div_euclid(SEG_DEDUPE_CELL_M)];
    if a <= b {
        [a[0], a[1], b[0], b[1]]
    } else {
        [b[0], b[1], a[0], a[1]]
    }
}

fn unit_dir(dx: f32, dy: f32) -> Option<(f32, f32)> {
    let d2 = dx * dx + dy * dy;
    if !d2.is_finite() || d2 < 0.25 {
        return None;
    }
    let inv = { let mut y = if d2 > 0.0 { f32::from_bits(0x5f3759df - (d2.to_bits() >> 1)) } else { 0.0 }; let h = 0.5 * d2; for _ in 0..4 { y *= 1.5 - h * y * y; } y };
    Some((dx * inv, dy * inv))
}

fn count_csv_rows(raw: &str) -> usize {
    raw.lines()
        .filter(|line| {
            let t = line.trim();
            !t.is_empty() && !t.starts_with('#')
        })
        .count()
}

impl RoadMap {
    pub(crate) fn add_segment(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, min_m: f32, max_m: f32) -> bool {
        if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
            return false;
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        let d2 = dx * dx + dy * dy;
        if d2 < min_m * min_m || d2 > max_m * max_m {
            return false;
        }
        let seg = [x0 as i32, y0 as i32, x1 as i32, y1 as i32];
        let k = seg_key(seg);
        if self.segments.iter().any(|&ex| seg_key(ex) == k) {
            return false;
        }
        // Unbounded road storage: keep every deduplicated road segment permanently (no 3600 cap).
        self.segments.push(seg);
        self.dirty = true;
        true
    }

    pub(crate) fn add_segment_checked(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        min_m: f32,
        max_m: f32,
        prev_dir: Option<(f32, f32)>,
        is_npc: bool,
    ) -> (bool, Option<(f32, f32)>) {
        let cur_dir = unit_dir(x1 - x0, y1 - y0);
        if let (Some((px, py)), Some((cx, cy))) = (prev_dir, cur_dir) {
            // Reject sudden heading inversions (> ~105 deg snap) caused by teleports or recycled vehicle handles.
            if px * cx + py * cy < -0.25 {
                return (false, cur_dir);
            }
        }
        let added = self.add_segment(x0, y0, x1, y1, min_m, max_m);
        if added {
            if is_npc {
                self.npc_segs = self.npc_segs.saturating_add(1);
            } else {
                self.player_segs = self.player_segs.saturating_add(1);
            }
        }
        (added, cur_dir.or(prev_dir))
    }

    pub(crate) fn merge_csv(&mut self, raw: &str) -> usize {
        let mut added = 0usize;
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let mut it = t.split(',');
            let (Some(a), Some(b), Some(c), Some(d)) = (it.next(), it.next(), it.next(), it.next()) else {
                continue;
            };
            let (Ok(x0), Ok(y0), Ok(x1), Ok(y1)) = (
                a.trim().parse::<f32>(),
                b.trim().parse::<f32>(),
                c.trim().parse::<f32>(),
                d.trim().parse::<f32>(),
            ) else {
                continue;
            };
            if self.add_segment(x0, y0, x1, y1, 6.0, 400.0) {
                added += 1;
            }
        }
        added
    }

    pub(crate) fn encode_csv(&self) -> String {
        let mut out = String::from("# x0,y0,x1,y1 (Snitch discovered road segments, game metres)
");
        for [x0, y0, x1, y1] in &self.segments {
            out.push_str(&format!("{x0},{y0},{x1},{y1}\n"));
        }
        out
    }
}


pub(crate) const STORE_SNITCH_VISITED: &str = "syndicate.snitch_visited";
pub(crate) const POI_DISCOVER_RADIUS_M: f32 = 95.0;
pub(crate) const SN_POI_XY: [(i32, i32); 81] = [
    (-2777, 4068),
    (-3023, 3966),
    (-2019, 3916),
    (-1201, 3728),
    (-4505, -4432),
    (-3479, -4494),
    (-3017, -4114),
    (-6556, 4334),
    (-6359, 4321),
    (-6864, 3958),
    (-6501, 3558),
    (-6388, 3216),
    (-4576, -2932),
    (-5356, -3132),
    (-2482, -3408),
    (-1384, 7131),
    (-1712, -1814),
    (-1692, -1956),
    (-1720, -2157),
    (-789, 1709),
    (-1001, 1489),
    (-1270, 1206),
    (-1340, 702),
    (-398, 1923),
    (-1541, 579),
    (-1134, 389),
    (-1422, 183),
    (-2349, 693),
    (-1071, 1259),
    (-1434, -1344),
    (-5337, -1176),
    (-4949, -2548),
    (-3382, 2816),
    (-2460, -5981),
    (-3890, 8591),
    (1811, 608),
    (-6336, 3281),
    (489, 1213),
    (119, 358),
    (-4717, 4152),
    (-2764, 4377),
    (-359, 1613),
    (-725, -169),
    (-771, -230),
    (-593, -299),
    (-2695, -6144),
    (1755, 1303),
    (1777, 1152),
    (1798, 516),
    (1401, 363),
    (1622, 237),
    (1691, 58),
    (1651, 32),
    (-1274, -1693),
    (-1319, -1802),
    (-1360, 809),
    (-940, -1086),
    (-961, -1241),
    (1510, 1827),
    (-1724, -502),
    (-5058, -3281),
    (-1224, 2903),
    (-6853, 228),
    (-311, 2308),
    (-690, -100),
    (-622, -169),
    (-3174, -6665),
    (1657, 1349),
    (1767, 665),
    (1564, 229),
    (-1211, -1713),
    (-301, 171),
    (-300, 94),
    (-918, -1043),
    (-2784, 759),
    (-2821, 720),
    (-335, 2263),
    (-287, 2227),
    (-203, 4067),
    (-132, 3972),
    (1958, 1346)
];

pub(crate) fn encode_visited(list: &[u16]) -> String {
    list.iter().map(|i| format!("{i}")).collect::<Vec<_>>().join(",")
}

pub(crate) fn decode_visited(raw: &str) -> Vec<u16> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        if let Ok(idx) = part.trim().parse::<u16>() {
            if (idx as usize) < SN_POI_XY.len() && !out.contains(&idx) {
                out.push(idx);
            }
        }
    }
    out
}

pub(crate) fn mark_visited_near(st: &mut ModState, px: f32, py: f32) -> bool {
    let r2 = POI_DISCOVER_RADIUS_M * POI_DISCOVER_RADIUS_M;
    let mut changed = false;
    for (i, &(x, y)) in SN_POI_XY.iter().enumerate() {
        let dx = px - x as f32;
        let dy = py - y as f32;
        if dx * dx + dy * dy <= r2 {
            let idx = i as u16;
            if !st.snitch_visited.contains(&idx) {
                st.snitch_visited.push(idx);
                changed = true;
            }
        }
    }
    changed
}

pub(crate) fn load_roads_if_needed(g: &Game<'_>, st: &mut ModState) {
    if st.road_map.loaded || st.road_map.load_attempts >= 5 {
        return;
    }
    st.road_map.load_attempts = st.road_map.load_attempts.saturating_add(1);
    let mut main_rows = 0usize;
    let mut loaded_any = false;
    let mut merged_total = 0usize;

    for (file, is_main) in [
        (ROAD_MAP_FILE, true),
        (ROAD_MAP_BAK_FILE, false),
        (ROAD_MAP_TMP_FILE, false),
        (ROAD_MAP_SHARED_FILE, false),
    ] {
        if let Ok(bytes) = g.read_mod_file(file) {
            loaded_any = true;
            if let Ok(txt) = core::str::from_utf8(&bytes) {
                let rows = count_csv_rows(txt);
                if is_main {
                    main_rows = rows;
                }
                let added = st.road_map.merge_csv(txt);
                merged_total = merged_total.saturating_add(added);
                if !is_main && added > 0 {
                    st.road_map.dirty = true;
                }
            }
        }
    }

    st.road_map.persisted_count = main_rows.max(st.road_map.persisted_count);
    if loaded_any || st.road_map.load_attempts >= 2 {
        st.road_map.loaded = true;
        st.road_map.dirty = st.road_map.segments.len() > main_rows;
        st.road_map.last_save_status = format!("loaded:{merged_total} disk:{main_rows}");
        viper::log!("snitch: roads init merged={merged_total} main_rows={main_rows} total={}", st.road_map.segments.len());
    } else {
        st.road_map.last_save_status = String::from("load_retry");
    }
}

/// Persists discovered road segments via temp-write + verify + rolling backup + zero-wipe guard.
/// Refuses to overwrite a non-empty `snitch_roads.csv` with 0 rows or fewer rows than already saved.
pub(crate) fn flush_roads(g: &Game<'_>, st: &mut ModState, now_ms: u64, force: bool) -> bool {
    if !st.road_map.dirty && !force {
        return false;
    }
    if !force && now_ms.saturating_sub(st.road_map.last_save_ms) < ROAD_SAVE_INTERVAL_MS {
        return false;
    }
    let cur_len = st.road_map.segments.len();
    if cur_len == 0 {
        st.road_map.last_save_status = String::from("skip_empty");
        st.road_map.dirty = false;
        return false;
    }
    // Check existing disk row count so a crash/empty tick can never shrink saved roads.
    let disk_rows = g
        .read_mod_file(ROAD_MAP_FILE)
        .ok()
        .and_then(|b| core::str::from_utf8(&b).ok().map(count_csv_rows))
        .unwrap_or(0);
    let floor = st.road_map.persisted_count.max(disk_rows);
    if cur_len < floor {
        st.road_map.last_save_status = format!("blocked_shrink:{cur_len}<{floor}");
        viper::log!("snitch: REFUSED shrinking save {cur_len} < {floor}");
        return false;
    }
    let csv = st.road_map.encode_csv();
    let bytes = csv.as_bytes();
    // 1. Stage to tmp file and verify length readback.
    if g.write_mod_file(ROAD_MAP_TMP_FILE, bytes).is_err() {
        st.road_map.last_save_status = String::from("err_tmp");
        return false;
    }
    let tmp_ok = g
        .read_mod_file(ROAD_MAP_TMP_FILE)
        .map(|b| b.len() == bytes.len())
        .unwrap_or(false);
    if !tmp_ok {
        st.road_map.last_save_status = String::from("err_verify");
        return false;
    }
    // 2. Write rolling backup before updating primary CSV.
    let _ = g.write_mod_file(ROAD_MAP_BAK_FILE, bytes);
    // 3. Commit primary CSV.
    if g.write_mod_file(ROAD_MAP_FILE, bytes).is_ok() {
        st.road_map.dirty = false;
        st.road_map.persisted_count = cur_len;
        st.road_map.last_save_ms = now_ms;
        st.road_map.last_save_status = format!("saved:{cur_len}");
        return true;
    }
    st.road_map.last_save_status = String::from("err_write");
    false
}

/// Samples live player pose fast (for smooth 60 fps lerp) and records wide-radius player + moving
/// NPC vehicle road segments with speed, teleport, and heading-inversion noise filters.
pub(crate) fn sample_roads(g: &Game<'_>, st: &mut ModState, now_ms: u64) {
    load_roads_if_needed(g, st);
    if now_ms.saturating_sub(st.road_map.last_pose_ms) < POSE_SAMPLE_INTERVAL_MS {
        return;
    }
    st.road_map.last_pose_ms = now_ms;
    st.road_map.sample_ticks = st.road_map.sample_ticks.saturating_add(1);

    let Ok(me_ent) = g.player() else {
        st.road_map.last_save_status = String::from("err_player");
        return;
    };
    let Ok(me_pos) = me_ent.position() else {
        st.road_map.last_save_status = String::from("err_pos");
        return;
    };
    let (px, py, pz) = (me_pos.x, me_pos.y, me_pos.z);
    if !px.is_finite() || !py.is_finite() {
        return;
    }
    st.road_map.live_pos = Some((px, py));
    st.road_map.live_z = if pz.is_finite() { pz } else { 0.0 };
    st.road_map.live_heading = me_ent.heading().ok().filter(|h| h.is_finite());
    st.last_player_pos = Some((px, py));

    if st.road_map.sample_ticks % 20 == 1 {
        viper::log!("[CS-DIAG] snitch tick={} pos=({:.1},{:.1},{:.1}) p_segs={} npc_segs={} csv_rows={} save={} pois={}/81", st.road_map.sample_ticks, px, py, st.road_map.live_z, st.road_map.player_segs, st.road_map.npc_segs, st.road_map.segments.len(), st.road_map.last_save_status, st.snitch_visited.len());
    }
    if mark_visited_near(st, px, py) {
        save_store(g, st);
    }

    if now_ms.saturating_sub(st.road_map.last_sample_ms) < ROAD_SAMPLE_INTERVAL_MS {
        return;
    }
    st.road_map.last_sample_ms = now_ms;

    // 1. Player road recording (6 m min, 220 m max jump, heading-inversion guard).
    if let Some((lx, ly)) = st.road_map.last_player {
        let d2 = (px - lx) * (px - lx) + (py - ly) * (py - ly);
        if d2 > 220.0 * 220.0 {
            st.road_map.last_player = Some((px, py));
            st.road_map.last_player_dir = None;
        } else {
            let (added, ndir) = st.road_map.add_segment_checked(
                lx, ly, px, py, 6.0, 220.0, st.road_map.last_player_dir, false,
            );
            if added || d2 > 18.0 * 18.0 {
                st.road_map.last_player = Some((px, py));
                st.road_map.last_player_dir = ndir;
            }
        }
    } else {
        st.road_map.last_player = Some((px, py));
    }

    // 2. Wide-radius moving NPC traffic sweep (speed, jump, and heading-inversion rejection).
    let r2_max = TRAFFIC_RADIUS_M * TRAFFIC_RADIUS_M;
    let mut next_veh: Vec<(usize, (f32, f32), Option<(f32, f32)>)> = Vec::with_capacity(96);
    for v in g.vehicles() {
        let Ok(pos) = v.position() else { continue };
        if !pos.x.is_finite() || !pos.y.is_finite() {
            continue;
        }
        let dx = pos.x - px;
        let dy = pos.y - py;
        if dx * dx + dy * dy > r2_max {
            continue;
        }
        if v.speed().unwrap_or(0.0) < TRAFFIC_MIN_SPEED_MS {
            continue;
        }
        let addr = v.address();
        let prev = st.road_map.last_veh.iter().find(|(a, _, _)| *a == addr).map(|(_, p, d)| (*p, *d));
        if let Some(((lx, ly), pdir)) = prev {
            let d2 = (pos.x - lx) * (pos.x - lx) + (pos.y - ly) * (pos.y - ly);
            if d2 > 180.0 * 180.0 {
                next_veh.push((addr, (pos.x, pos.y), None));
            } else {
                let (added, ndir) = st.road_map.add_segment_checked(
                    lx, ly, pos.x, pos.y, 10.0, 180.0, pdir, true,
                );
                if added {
                    next_veh.push((addr, (pos.x, pos.y), ndir));
                } else {
                    next_veh.push((addr, (lx, ly), pdir));
                }
            }
        } else {
            next_veh.push((addr, (pos.x, pos.y), None));
        }
        if next_veh.len() >= 96 {
            break;
        }
    }
    st.road_map.last_veh = next_veh;

    let _ = flush_roads(g, st, now_ms, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_round_trip_and_cap() {
        let pins: Vec<SavedPin> = (0..25)
            .map(|i| SavedPin { x: i as f32 * 10.5, y: -3.25, z: 12.0, label: format!("Pin {i}; a,b") })
            .collect();
        let dec = decode_pins(&encode_pins(&pins));
        assert_eq!(dec.len(), MAX_PINS);
        assert_eq!(dec[3].x, 31.5);
        assert_eq!(dec[3].label, "Pin 3  a b");
        assert!(decode_pins("").is_empty());
        assert!(export_lines(&dec).contains("# Pin 1"));
    }

    #[test]
    fn road_map_csv_merges_and_dedupes() {
        let mut rm = RoadMap::default();
        assert!(rm.add_segment(0.0, 0.0, 50.0, 0.0, 18.0, 260.0));
        // Duplicate within 16 m cell is skipped.
        assert!(!rm.add_segment(2.0, 1.0, 51.0, 0.0, 18.0, 260.0));
        // Stationary jitter and huge teleport skipped.
        assert!(!rm.add_segment(50.0, 0.0, 55.0, 0.0, 18.0, 260.0));
        assert!(!rm.add_segment(50.0, 0.0, 900.0, 0.0, 18.0, 260.0));
        let csv = rm.encode_csv();
        let mut rm2 = RoadMap::default();
        assert_eq!(rm2.merge_csv(&csv), 1);
        assert_eq!(rm2.merge_csv("100,0,160,0
# comment
100,0,160,0
"), 1);
        assert_eq!(rm2.segments.len(), 2);
    }
}
