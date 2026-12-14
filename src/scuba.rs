//! v0.6.5: Real wearable GTA VI Scuba Gear (wetsuit/scuba outfit, diving tank, goggles/mask &
//! flippers) resolved directly from GTA VI 1.0.2.1's live clothing catalog (`PIECES` / `OUTFITS` /
//! `NAMES`), guarded by verified instruction byte signatures, and applied cleanly via
//! `viper::appearance::Outfit` with automatic prior-outfit save & restore.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::appearance::{Item, Outfit};
use viper::{DamageType, Game, Model, Ped};
use viper_rt::engine::rd;
use viper_rt::link::game_addr;
use viper_rt::sys;

use crate::natives;

/// GTA VI 1.0.2.1 verified catalog globals & instruction byte-guards (matching `appearance_menu`).
const NAMES: u32 = 0x099F_ED10;
const PIECES: u32 = 0x0AB5_66C0;
const OUTFITS: u32 = 0x0AB5_6730;
const SITES: [(u32, [u8; 7]); 5] = [
    (0x011D_6061, [0x0f, 0xb7, 0x15, 0x98, 0x07, 0x98, 0x09]),
    (0x011D_606D, [0x4c, 0x8b, 0x05, 0x84, 0x07, 0x98, 0x09]),
    (0x041A_8CA2, [0x48, 0x8b, 0x0d, 0x67, 0x60, 0x85, 0x05]),
    (0x03E4_6589, [0x48, 0x8b, 0x35, 0x30, 0x01, 0xd1, 0x06]),
    (0x03E4_65F9, [0x48, 0x8b, 0x35, 0x30, 0x01, 0xd1, 0x06]),
];

const PIECE_SIZE: usize = 0x58;
const OUTFIT_SIZE: usize = 0x50;
const PARENT: usize = 0x04;
const VARIANT_COUNT: usize = 0x0C;
const VARIANTS: usize = 0x10;
const VARIANT_SIZE: usize = 0xB8;
const PROPS: usize = 0x30;
const PROP_COUNT: usize = 0x38;
const PROP_DEFAULT: u32 = 0x1C65_C1AA;
const USUAL_VARIANT: u32 = 0x44E2_1C90;
const OUTFIT_COUNT: usize = 0x3C;
const OUTFIT_ITEMS: usize = 0x40;

/// Verified word/style hashes from GTA VI's clothing metadata.
const WORD_SCUBA: u32 = 0x0F64_5CFC;
const WORD_FLIPPERS: u32 = 0x721A_0637;
const WORD_GOGGLES: u32 = 0x7A4C_DFC3;
const WORD_TANK: u32 = 0x0404_4647;

/// Saved snapshot of what the player wore before equipping Scuba Gear, so toggling OFF restores it!
#[derive(Clone, Default)]
pub(crate) struct SavedPreScubaOutfit {
    pub(crate) model_hash: u64,
    pub(crate) items: Vec<Item>,
    pub(crate) equipped_scuba_items: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct ScubaCandidate {
    pub(crate) name: String,
    pub(crate) items: Vec<Item>,
    pub(crate) is_outfit: bool,
}

#[derive(Default)]
struct Mem {
    lo: usize,
    hi: usize,
}

impl Mem {
    fn ok(&mut self, at: usize, len: usize) -> bool {
        if !(0x1_0000..0x7FFF_FFFE_0000).contains(&at) {
            return false;
        }
        let end = at.saturating_add(len);
        let mut p = at;
        while p < end {
            if !(self.lo..self.hi).contains(&p) {
                match sys::query(p) {
                    Some(r) if r.readable() => (self.lo, self.hi) = (r.base, r.base + r.size),
                    _ => return false,
                }
            }
            if self.hi <= p {
                return false;
            }
            p = self.hi;
        }
        true
    }

    fn get<T: Copy>(&mut self, at: usize) -> Option<T> {
        self.ok(at, core::mem::size_of::<T>()).then(|| unsafe { rd(at) })
    }

    fn text(&mut self, at: usize) -> Option<String> {
        let mut s = String::new();
        for i in 0..96 {
            match self.get::<u8>(at + i)? {
                0 => return (!s.is_empty()).then_some(s),
                c @ 0x20..=0x7e => s.push(c as char),
                _ => return None,
            }
        }
        None
    }
}

fn name_hash(s: &str) -> u32 {
    let mut h = 0u32;
    for b in s.bytes() {
        let c = match b {
            b'A'..=b'Z' => b + 32,
            b'\\' => b'/',
            c => c,
        };
        h = h.wrapping_add(c as u32).wrapping_mul(0x401);
        h ^= h >> 6;
    }
    h = h.wrapping_mul(9);
    (h ^ (h >> 11)).wrapping_mul(0x8001)
}

fn read_table(m: &mut Mem, global: u32, size: usize) -> Option<BTreeMap<u32, usize>> {
    let t: usize = m.get(game_addr(global))?;
    if m.get::<u8>(t + 0x28)? != 1 {
        return None;
    }
    let records: usize = m.get(t + 0x10)?;
    let n = (m.get::<u32>(t + 0x18)? & 0x0FFF_FFFF) as usize;
    let groups: usize = m.get(t + 0x20)?;
    if !n.is_power_of_two() || n > 0x1_0000 {
        return None;
    }
    let mut out = BTreeMap::new();
    for g in 0..n {
        let base = groups + g * 0xD0;
        let ctrl: [u8; 16] = m.get(base)?;
        for (i, c) in ctrl.iter().enumerate() {
            if *c >= 0x80 {
                continue;
            }
            let [hash, index]: [u32; 2] = m.get(base + 0x10 + 12 * i)?;
            let rec = records + index as usize * size;
            if (index as usize) < n * 16 && m.get::<u32>(rec) == Some(hash) {
                out.insert(hash, rec);
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

fn default_variant(m: &mut Mem, pieces: &BTreeMap<u32, usize>, rec: usize) -> Option<u32> {
    let mut first = None;
    let mut pref = None;
    let mut has_usual = false;
    let mut at = Some(rec);
    for _ in 0..8 {
        let Some(r) = at else { break };
        let n = m.get::<u32>(r + VARIANT_COUNT).unwrap_or(0) as usize;
        let p = m.get::<usize>(r + VARIANTS).unwrap_or(0);
        if n <= 256 {
            for i in 0..n {
                if let Some(v) = m.get::<u32>(p + i * VARIANT_SIZE) {
                    if v != 0 {
                        if first.is_none() {
                            first = Some(v);
                        }
                        if v == USUAL_VARIANT {
                            has_usual = true;
                        }
                    }
                }
            }
        }
        let props = m.get::<usize>(r + PROPS).unwrap_or(0);
        let np = m.get::<u16>(r + PROP_COUNT).unwrap_or(0) as usize;
        if pref.is_none() && np <= 64 {
            for i in 0..np {
                let q = props + i * 24;
                if m.get::<u32>(q) == Some(PROP_DEFAULT) && m.get::<u32>(q + 12).unwrap_or(0) != 0 {
                    pref = m.get::<usize>(q + 16).and_then(|v| m.get::<u32>(v));
                }
            }
        }
        at = m.get::<u32>(r + PARENT).filter(|h| *h != 0).and_then(|h| pieces.get(&h).copied());
    }
    pref.filter(|&v| v != 0).or(if has_usual { Some(USUAL_VARIANT) } else { first })
}

fn piece_has_scuba_word(m: &mut Mem, pieces: &BTreeMap<u32, usize>, rec: usize) -> Option<&'static str> {
    let mut at = Some(rec);
    for _ in 0..6 {
        let Some(r) = at else { break };
        let props = m.get::<usize>(r + PROPS).unwrap_or(0);
        let np = m.get::<u16>(r + PROP_COUNT).unwrap_or(0) as usize;
        if np <= 64 {
            for i in 0..np {
                let q = props + i * 24;
                let values = m.get::<usize>(q + 16).unwrap_or(0);
                let cnt = m.get::<u32>(q + 12).unwrap_or(0).min(12) as usize;
                for j in 0..cnt {
                    match m.get::<u32>(values + 4 * j) {
                        Some(WORD_SCUBA) => return Some("scuba"),
                        Some(WORD_FLIPPERS) => return Some("flippers"),
                        Some(WORD_GOGGLES) => return Some("goggles"),
                        Some(WORD_TANK) => return Some("tank"),
                        _ => {}
                    }
                }
            }
        }
        at = m.get::<u32>(r + PARENT).filter(|h| *h != 0).and_then(|h| pieces.get(&h).copied());
    }
    None
}

/// Pure classifier for scuba outfit / clothing piece names (unit-tested!).
/// Returns priority score (`0` = not scuba gear; higher = better match for `is_female`).
pub(crate) fn scuba_name_score(name: &str, is_female: bool) -> u32 {
    let l = name.to_ascii_lowercase();
    let is_scuba = l.contains("scuba") || l.contains("wetsuit") || l.contains("diving") || l.contains("diver");
    let is_accessory = l.contains("flipper") || l.contains("snorkel") || l.contains("rebreather") || (l.contains("dive") && (l.contains("mask") || l.contains("tank") || l.contains("goggle")));
    if !is_scuba && !is_accessory {
        return 0;
    }
    // Avoid NPC-only / cutscene / prop-only noise if a better player match exists.
    let mut score = if is_scuba { 50u32 } else { 25u32 };
    if l.contains("scuba") {
        score += 30;
    }
    if l.contains("wetsuit") {
        score += 20;
    }
    if l.contains("tank") || l.contains("mask") || l.contains("flipper") || l.contains("goggle") {
        score += 15;
    }
    let female_tag = l.contains("lucia")
        || l.contains("_f_")
        || l.contains("_fr1_")
        || l.contains("_fr_")
        || l.starts_with("f_")
        || l.contains("female")
        || l.contains("player_f");
    let male_tag = l.contains("jason")
        || l.contains("_m_")
        || l.contains("_mr1_")
        || l.contains("_mr_")
        || l.starts_with("m_")
        || l.contains("male")
        || l.contains("player_m");
    if is_female {
        if female_tag {
            score += 40;
        } else if male_tag {
            return 0;
        }
    } else if male_tag {
        score += 40;
    } else if female_tag {
        return 0;
    }
    score
}

/// Scans GTA VI's live clothing catalog for real scuba outfits & pieces matching `is_female`.
pub(crate) fn discover_scuba_candidates(is_female: bool) -> Vec<ScubaCandidate> {
    let mut m = Mem::default();
    for (rva, want) in SITES {
        if m.get::<[u8; 7]>(game_addr(rva)) != Some(want) {
            return Vec::new();
        }
    }
    let Some(pieces) = read_table(&mut m, PIECES, PIECE_SIZE) else { return Vec::new() };
    let Some(outfits) = read_table(&mut m, OUTFITS, OUTFIT_SIZE) else { return Vec::new() };

    let mut wanted: BTreeMap<u32, Option<String>> = BTreeMap::new();
    for &h in pieces.keys() {
        wanted.insert(h, None);
    }
    for &h in outfits.keys() {
        wanted.insert(h, None);
    }
    if let Some(dict) = m.get::<usize>(game_addr(NAMES)) {
        let n = (m.get::<u32>(dict + 0x10).unwrap_or(0) & 0x0FFF_FFFF) as usize;
        let groups: usize = m.get(dict + 0x18).unwrap_or(0);
        if n.is_power_of_two() && n <= 0x10_0000 {
            for g in 0..n {
                let base = groups + g * 0x110;
                let Some(ctrl) = m.get::<[u8; 16]>(base) else { break };
                for (i, c) in ctrl.iter().enumerate() {
                    if *c >= 0x80 {
                        continue;
                    }
                    let slot = base + 0x10 + 16 * i;
                    let Some(hash) = m.get::<u32>(slot) else { continue };
                    let Some(w) = wanted.get_mut(&hash).filter(|w| w.is_none()) else { continue };
                    let Some(p) = m.get::<usize>(slot + 8) else { continue };
                    *w = m.text(p).filter(|s| name_hash(s) == hash);
                }
            }
        }
    }

    let mut ranked: Vec<(u32, ScubaCandidate)> = Vec::new();

    // 1. Check complete ready-made scuba outfits first!
    for (&hash, &rec) in &outfits {
        let name = wanted.get(&hash).and_then(|o| o.clone()).unwrap_or_default();
        let score = scuba_name_score(&name, is_female);
        if score == 0 {
            continue;
        }
        let count = m.get::<u32>(rec + OUTFIT_COUNT).unwrap_or(0) as usize;
        let p = m.get::<usize>(rec + OUTFIT_ITEMS).unwrap_or(0);
        if (1..=64).contains(&count) {
            let items: Vec<Item> = (0..count)
                .filter_map(|i| m.get::<[u32; 2]>(p + 8 * i))
                .map(|[h, v]| Item { hash: h, variant: v })
                .collect();
            if !items.is_empty() {
                ranked.push((
                    score + 100, // Prefer full ready-made scuba outfits over individual pieces
                    ScubaCandidate {
                        name,
                        items,
                        is_outfit: true,
                    },
                ));
            }
        }
    }

    // 2. Check individual scuba pieces (by name OR GTA VI metadata word tags: scuba/flippers/goggles/tank).
    for (&hash, &rec) in &pieces {
        let name = wanted.get(&hash).and_then(|o| o.clone()).unwrap_or_default();
        let mut score = scuba_name_score(&name, is_female);
        let word_tag = if score == 0 { piece_has_scuba_word(&mut m, &pieces, rec) } else { None };
        if let Some(tag) = word_tag {
            score = match tag {
                "scuba" => 45,
                "flippers" => 35,
                "goggles" => 25,
                "tank" => 20,
                _ => 10,
            };
        }
        if score == 0 {
            continue;
        }
        let Some(var) = default_variant(&mut m, &pieces, rec) else { continue };
        let label = if name.is_empty() {
            format!("piece_{hash:#010x}_{}", word_tag.unwrap_or("scuba"))
        } else {
            name
        };
        ranked.push((
            score,
            ScubaCandidate {
                name: label,
                items: alloc::vec![Item { hash, variant: var }],
                is_outfit: false,
            },
        ));
    }

    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    ranked.into_iter().map(|(_, c)| c).collect()
}

/// Equips real wearable GTA VI Scuba Gear onto the player (saving their prior outfit first!),
/// plus enables underwater air & drowning protection. Returns `(applied_items, outfit_desc)`.
pub(crate) fn equip_scuba_gear(
    g: &Game<'_>,
    me: &Ped<'_>,
    saved: &mut Option<SavedPreScubaOutfit>,
) -> (usize, String) {
    let _ = natives::set_max_time_underwater(g, me, 1800.0);
    let _ = me.set_proof(DamageType::DROWNING, true);

    let model_hash = me.model().ok().map_or(0, Model::hash);
    let is_female = me.model().ok() == Some(crate::LUCIA_MODEL);

    // Save current outfit once before dressing into scuba gear!
    let Ok(cur) = Outfit::of(g, me) else {
        viper::log!("crime-syndicate: scuba: Outfit::of failed; breathing/drowning protection active");
        return (0, String::from("air tank"));
    };
    let cur_items = cur.items(g);
    if saved.as_ref().is_none_or(|s| s.model_hash != model_hash || s.items.is_empty()) {
        *saved = Some(SavedPreScubaOutfit {
            model_hash,
            items: cur_items.clone(),
            equipped_scuba_items: 0,
        });
    }

    let cands = discover_scuba_candidates(is_female);
    viper::log!(
        "crime-syndicate: scuba catalog scan (female={is_female}): {} candidate(s), top={:?}",
        cands.len(),
        cands.iter().take(5).map(|c| (&c.name, c.is_outfit, c.items.len())).collect::<Vec<_>>()
    );

    let mut added = 0usize;
    let mut picked_label = String::new();

    // First try complete ready-made scuba outfits (if any exist for this character).
    for cand in cands.iter().filter(|c| c.is_outfit) {
        let mut ok_any = 0usize;
        for &it in &cand.items {
            if cur.add(g, it).is_ok() {
                ok_any += 1;
            }
        }
        if ok_any > 0 {
            added += ok_any;
            picked_label = cand.name.clone();
            break;
        }
    }

    // Also layer compatible individual scuba pieces (wetsuit, tank, flippers, mask/goggles) up to 6!
    if added == 0 {
        for cand in cands.iter().filter(|c| !c.is_outfit).take(32) {
            if added >= 6 {
                break;
            }
            for &it in &cand.items {
                if cur.add(g, it).is_ok() {
                    added += 1;
                    if picked_label.is_empty() {
                        picked_label = cand.name.clone();
                    }
                }
            }
        }
    }

    if added > 0 {
        if let Some(ref mut s) = saved {
            s.equipped_scuba_items = added;
        }
        let lbl_for_log = picked_label.clone();
        let res = cur.apply(g, me, move |_, r| {
            viper::log!("crime-syndicate: scuba outfit apply ({lbl_for_log}, {added} piece(s)) -> {r:?}");
            Ok(())
        });
        cur.release(g);
        if res.is_err() {
            viper::log!("crime-syndicate: scuba outfit apply start err: {res:?}");
        }
    } else {
        cur.release(g);
    }

    (added, picked_label)
}

/// Removes Scuba Gear, restoring the player's exact saved prior outfit and normal breath limits!
pub(crate) fn remove_scuba_gear(
    g: &Game<'_>,
    me: &Ped<'_>,
    saved: &mut Option<SavedPreScubaOutfit>,
) -> bool {
    let _ = natives::set_max_time_underwater(g, me, 30.0);
    let _ = me.set_proof(DamageType::DROWNING, false);

    let Some(prev) = saved.take() else {
        return false;
    };
    let model_hash = me.model().ok().map_or(0, Model::hash);
    if prev.items.is_empty() || (prev.model_hash != 0 && model_hash != 0 && prev.model_hash != model_hash) {
        return false;
    }
    let Ok(out) = Outfit::new(g) else { return false };
    let mut added = 0usize;
    for it in &prev.items {
        if out.add(g, *it).is_ok() {
            added += 1;
        }
    }
    if added == 0 {
        out.release(g);
        return false;
    }
    let res = out.apply(g, me, move |_, r| {
        viper::log!("crime-syndicate: scuba restore prior outfit ({added} piece(s)) -> {r:?}");
        Ok(())
    });
    out.release(g);
    res.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scuba_name_scoring_matches_character_gender() {
        let m_suit = scuba_name_score("OUTFIT_M_SCUBA_WETSUIT_01", false);
        let f_suit = scuba_name_score("OUTFIT_F_SCUBA_WETSUIT_01", false);
        assert!(m_suit > 0 && f_suit == 0, "Jason should take male scuba wetsuit and skip female");

        let m_mask = scuba_name_score("GARMENT_S01_MASKSDIVING_MR1_000_001", false);
        let f_mask = scuba_name_score("GARMENT_S01_MASKSDIVING_FR1_000_001", false);
        assert!(m_mask > 0 && f_mask == 0, "Jason should take _MR1_ diving mask and skip _FR1_");
        assert!(scuba_name_score("GARMENT_S01_MASKSDIVING_FR1_000_001", true) > 0);
        assert_eq!(scuba_name_score("GARMENT_S01_MASKSDIVING_MR1_000_001", true), 0);

        let f_for_lucia = scuba_name_score("OUTFIT_F_SCUBA_WETSUIT_01", true);
        let m_for_lucia = scuba_name_score("OUTFIT_M_SCUBA_WETSUIT_01", true);
        assert!(f_for_lucia > 0 && m_for_lucia == 0, "Lucia should take female scuba wetsuit and skip male");

        assert!(scuba_name_score("GARMENT_FLIPPERS_00", false) > 0);
        assert!(scuba_name_score("GARMENT_SCUBA_TANK_00", true) > 0);
        assert_eq!(scuba_name_score("GARMENT_JEANS_BLUE_01", false), 0);
        assert_eq!(scuba_name_score("GARMENT_TSHIRT_WHITE", true), 0);
    }
}
