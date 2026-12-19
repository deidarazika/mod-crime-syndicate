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

pub(crate) fn action_pin_delete(g: &Game<'_>, state: &RefCell<ModState>, idx: usize) -> Result<()> {
    let mut st = state.borrow_mut();
    if idx < st.saved_pins.len() {
        st.saved_pins.remove(idx);
        save_store(g, &st);
    }
    Ok(())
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
}
