//! Clod v1 minimal backend (replaces Snitch road-map recorder & CSV flushes).
//!
//! Preserves saved pins (`syndicate.pins`) and silent POI discovery (`syndicate.snitch_visited`)
//! for Clod's Fog of War (Public Knowledge vs. Discovered Intel), while removing all road-segment
//! recording, `g.vehicles()` sweeps, `RoadMap.segments`, and synchronous `snitch_roads.csv` disk I/O.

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
        return cs_notify(g, &format!("Clod remembers {MAX_PINS} pins max. Delete one first."));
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
        return cs_notify(g, &format!("Clod remembers {MAX_PINS} pins max. Delete one first."));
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
    let mut out = String::from("\n# Clod saved pins\n");
    for p in pins {
        out.push_str(&format!("{:.2}, {:.2}, {:.2}  # {}\n", p.x, p.y, p.z, p.label));
    }
    out
}

/// Minimal silent position & POI discovery state (no road segments, no CSV files).
#[derive(Clone, Debug, Default)]
pub(crate) struct RoadMap {
    last_sample_ms: u64,
}

const POI_SAMPLE_INTERVAL_MS: u64 = 1_000;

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

/// Lightweight silent player position + POI discovery tracker for Clod v1.
/// Zero `g.vehicles()` sweeps, zero road-segment scanning, zero CSV disk writes.
pub(crate) fn sample_position_and_pois(g: &Game<'_>, st: &mut ModState, now_ms: u64) {
    if now_ms.saturating_sub(st.road_map.last_sample_ms) < POI_SAMPLE_INTERVAL_MS {
        return;
    }
    st.road_map.last_sample_ms = now_ms;

    let Ok(me_ent) = g.player() else { return };
    let Ok(me_pos) = me_ent.position() else { return };
    let (px, py) = (me_pos.x, me_pos.y);
    if !px.is_finite() || !py.is_finite() {
        return;
    }
    st.last_player_pos = Some((px, py));
    if mark_visited_near(st, px, py) {
        save_store(g, st);
    }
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
    fn visited_round_trip_and_discovery() {
        let mut raw = encode_visited(&[0, 5, 80]);
        let dec = decode_visited(&raw);
        assert_eq!(dec, vec![0, 5, 80]);
        raw.push_str(",999,abc,5");
        assert_eq!(decode_visited(&raw), vec![0, 5, 80]);
    }
}
