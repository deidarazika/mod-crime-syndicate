//! v0.8.1: Robbery Masks & Balaclavas for Syndicate Heist Crew NPCs.
//!
//! Reads GTA VI 1.0.2.1's live `PIECES` clothing SwissTable (`0x0AB5_66C0`, verified via the exact
//! 5 `SITES` instruction signatures and `viper_rt::sys::query` readability checks from VIper's
//! `appearance_menu` catalog reader) to discover authentic `masks` (`0x7505_EF42`) and `bandanas`
//! (`0xB8F8_D0AE`) pieces — prioritizing balaclavas (`0xE22A_77DC`), facemasks (`0xAA25_D3FE`),
//! and bandanas (`0xB999_73F7`) — and equips them safely onto Prison Break strike soldiers,
//! Pilot Vega during the Prison Break, and the freed captive prisoner once armed.
//!
//! Gracefully skips any NPC model that declines outfit items (zero crashes, zero missing heads).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::appearance::{Item, Outfit};
use viper::{Game, Ped, ScriptHandle};
use viper_rt::command::{self as raw, Args};
use viper_rt::engine::{self, rd};
use viper_rt::layout::game as cmd;
use viper_rt::link::game_addr;
use viper_rt::sys;

/// Live GTA VI 1.0.2.1 clothing `PIECES` SwissTable RVA and instruction proof sites.
const PIECES_RVA: u32 = 0x0AB5_66C0;
const SITES: [(u32, [u8; 7]); 5] = [
    (0x011D_6061, [0x0f, 0xb7, 0x15, 0x98, 0x07, 0x98, 0x09]),
    (0x011D_606D, [0x4c, 0x8b, 0x05, 0x84, 0x07, 0x98, 0x09]),
    (0x041A_8CA2, [0x48, 0x8b, 0x0d, 0x67, 0x60, 0x85, 0x05]),
    (0x03E4_6589, [0x48, 0x8b, 0x35, 0x30, 0x01, 0xd1, 0x06]),
    (0x03E4_65F9, [0x48, 0x8b, 0x35, 0x30, 0x01, 0xd1, 0x06]),
];

const PIECE_SIZE: usize = 0x58;
const PARENT: usize = 0x04;
const VARIANT_COUNT: usize = 0x0C;
const VARIANTS: usize = 0x10;
const VARIANT_SIZE: usize = 0xB8;
const PIECE_KIND: usize = 0x18;
const PROPS: usize = 0x30;
const PROP_COUNT: usize = 0x38;

const PROP_DEFAULT: u32 = 0x1C65_C1AA;
const USUAL_VARIANT: u32 = 0x44E2_1C90;

/// Verified clothing piece kind hashes (`appearance_menu/src/kinds.rs`).
pub(crate) const KIND_MASKS: u32 = 0x7505_EF42;
pub(crate) const KIND_BANDANAS: u32 = 0xB8F8_D0AE;

/// Verified robbery-style tag word hashes (`appearance_menu/src/words.rs`).
pub(crate) const WORD_BALACLAVA: u32 = 0xE22A_77DC;
pub(crate) const WORD_FACEMASK: u32 = 0xAA25_D3FE;
pub(crate) const WORD_BANDANA: u32 = 0xB999_73F7;

/// Template parent pieces that never render on their own.
const TEMPLATES: [u32; 2] = [0x8D68_149D, 0xDC0F_0754];
/// Foreign inherited bandana variant that shouldn't be picked.
const FOREIGN_BANDANA_VARIANT: u32 = 0xE8CD_DF6B;

/// Byte-verified GTA VI 1.0.2.1 outfit unlock functions (`appearance_menu/src/fast.rs`)
/// so story-gated balaclavas & robbery masks can be added onto crew NPCs safely.
const HAS_STYLE: (u32, [u8; 16]) = (
    0x03E4_7940,
    [0x56, 0x53, 0x48, 0x83, 0xec, 0x28, 0x44, 0x89, 0xc6, 0x89, 0xcb, 0xe8, 0x60, 0xe6, 0x21, 0xfc],
);
const NEEDS: (u32, [u8; 16]) = (
    0x03E4_9960,
    [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x89, 0xd6, 0x89, 0xca, 0x44, 0x89, 0xc3, 0x44, 0x89],
);
const NEEDED_ID: usize = 8;
const ALLOW: (u32, [u8; 16]) = (
    0x0277_6A40,
    [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x05, 0x8e, 0x2a],
);
const ENTER: (u32, [u8; 16]) = (
    0x0000_4B40,
    [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x69, 0x1c, 0x48],
);
const LEAVE: (u32, [u8; 16]) = (
    0x04D9_DAB0,
    [0x48, 0x8b, 0x01, 0xff, 0x49, 0x10, 0x75, 0x2a, 0x49, 0xb8, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff],
);

fn unlock_supported() -> bool {
    let mut m = Mem::default();
    [HAS_STYLE, NEEDS, ALLOW, ENTER, LEAVE]
        .iter()
        .all(|(rva, want)| m.get::<[u8; 16]>(game_addr(*rva)) == Some(*want))
}

fn allow_story_style(i: Item) {
    if !unlock_supported() {
        return;
    }
    // SAFETY: All 5 function prologues verified against exact 16-byte GTA VI 1.0.2.1 signatures;
    // runs inside the script hook under the game's own recursive `OUTFIT_LOCK`.
    unsafe {
        let has_style: extern "C" fn(u32, u32, u32) -> bool = core::mem::transmute(game_addr(HAS_STYLE.0));
        if !has_style(0, i.hash, i.variant) {
            return;
        }
        let needs: extern "C" fn(u32, u32, u32) -> usize = core::mem::transmute(game_addr(NEEDS.0));
        let allow: extern "C" fn(u64) = core::mem::transmute(game_addr(ALLOW.0));
        let enter: extern "C" fn(usize) = core::mem::transmute(game_addr(ENTER.0));
        let leave: extern "C" fn(usize) = core::mem::transmute(game_addr(LEAVE.0));
        let lock = game_addr(cmd::OUTFIT_LOCK);
        enter(lock);
        let tag = needs(i.hash, i.variant, 0);
        let id = if tag == 0 {
            0
        } else {
            (tag as *const u8).add(NEEDED_ID).cast::<u64>().read_unaligned()
        };
        if id != 0 {
            allow(id);
        }
        leave(lock);
    }
}

fn fast_request_id(o: Outfit) -> [u64; 2] {
    let mut a = Args::new();
    a.u32(o.handle());
    // SAFETY: (u32 outfit) -> 12-byte request id in two slots.
    let r = unsafe { raw::call(&cmd::OUTFIT_REQUEST_ID, &a, 2) };
    [r.0[0], r.0[1] & 0xFFFF_FFFF]
}

fn fast_is_loaded(o: Outfit) -> bool {
    let id = fast_request_id(o);
    let mut a = Args::new();
    a.u64(id[0]).u64(id[1]);
    // SAFETY: (12-byte request id in two slots) -> bool.
    unsafe { raw::call(&cmd::OUTFIT_REQUEST_IS_LOADED, &a, 1) }.bool()
}

fn fast_apply(o: Outfit, ped: ScriptHandle) -> bool {
    let id = fast_request_id(o);
    let mut a = Args::new();
    a.handle(ped).u64(id[0]).u64(id[1]).bool(false);
    // SAFETY: (Handle ped, 12-byte request id in two slots, bool) -> bool.
    unsafe { raw::call(&cmd::PED_APPLY_OUTFIT_REQUEST, &a, 1) }.bool()
}

/// A discovered robbery mask candidate with priority tier (higher = better robbery look).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MaskCandidate {
    pub(crate) hash: u32,
    pub(crate) variant: u32,
    pub(crate) kind: u32,
    pub(crate) priority: u8,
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
                    Some(r) if r.readable() => {
                        self.lo = r.base;
                        self.hi = r.base.saturating_add(r.size);
                    }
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
}

/// Pure priority scorer for robbery masks (balaclava > facemask > mask > bandana > generic).
pub(crate) fn score_mask_candidate(kind: u32, words: &[u32]) -> u8 {
    if words.contains(&WORD_BALACLAVA) {
        100
    } else if words.contains(&WORD_FACEMASK) {
        90
    } else if kind == KIND_MASKS {
        80
    } else if words.contains(&WORD_BANDANA) {
        70
    } else if kind == KIND_BANDANAS {
        60
    } else {
        0
    }
}

/// v1.0.0-beta.11: Pure deterministic candidate picker that STRICTLY filters to full-face
/// balaclavas & facemasks (`priority >= 80`, excluding `KIND_BANDANAS` & `WORD_BANDANA` which sit
/// low around the chin/nose like bandanas!) whenever any full-face mask exists in `pool`.
pub(crate) fn pick_mask_candidates(pool: &[MaskCandidate], seed: u64, max_tries: usize) -> Vec<MaskCandidate> {
    if pool.is_empty() || max_tries == 0 {
        return Vec::new();
    }
    let full_face: Vec<MaskCandidate> = pool
        .iter()
        .copied()
        .filter(|c| c.priority >= 80 && c.kind != KIND_BANDANAS)
        .collect();
    let src: &[MaskCandidate] = if !full_face.is_empty() { &full_face } else { pool };
    let n = src.len();
    let start = (seed as usize) % n;
    let take = max_tries.min(n);
    let mut out = Vec::with_capacity(take);
    for k in 0..take {
        out.push(src[(start + k) % n]);
    }
    out
}

fn kind_of(m: &mut Mem, pieces: &BTreeMap<u32, usize>, rec: usize) -> u32 {
    let mut at = Some(rec);
    for _ in 0..8 {
        let Some(r) = at else { break };
        if let Some(k) = m.get::<u32>(r + PIECE_KIND) {
            if k != 0 {
                return k;
            }
        }
        at = m
            .get::<u32>(r + PARENT)
            .filter(|h| *h != 0)
            .and_then(|h| pieces.get(&h).copied());
    }
    0
}

fn piece_words(m: &mut Mem, pieces: &BTreeMap<u32, usize>, rec: usize, kind: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut at = Some(rec);
    for _ in 0..8 {
        let Some(r) = at else { break };
        if kind_of(m, pieces, r) != kind {
            break;
        }
        let props = m.get::<usize>(r + PROPS).unwrap_or(0);
        let n = m.get::<u16>(r + PROP_COUNT).unwrap_or(0) as usize;
        if props != 0 && n <= 64 {
            for i in 0..n {
                let q = props + i * 24;
                let vals = m.get::<usize>(q + 16).unwrap_or(0);
                let vc = m.get::<u32>(q + 12).unwrap_or(0).min(12) as usize;
                if vals != 0 {
                    for j in 0..vc {
                        if let Some(v) = m.get::<u32>(vals + 4 * j) {
                            if (v == WORD_BALACLAVA || v == WORD_FACEMASK || v == WORD_BANDANA) && !out.contains(&v) {
                                out.push(v);
                            }
                        }
                    }
                }
            }
        }
        at = m
            .get::<u32>(r + PARENT)
            .filter(|h| *h != 0)
            .and_then(|h| pieces.get(&h).copied());
    }
    out
}

fn default_variant(m: &mut Mem, pieces: &BTreeMap<u32, usize>, rec: usize, kind: u32) -> u32 {
    let mut all = Vec::new();
    let mut default = None;
    let mut at = Some(rec);
    for _ in 0..8 {
        let Some(r) = at else { break };
        if kind_of(m, pieces, r) == kind {
            let n = m.get::<u32>(r + VARIANT_COUNT).unwrap_or(0) as usize;
            let p = m.get::<usize>(r + VARIANTS).unwrap_or(0);
            if p != 0 && n <= 256 {
                for i in 0..n {
                    match m.get::<u32>(p + i * VARIANT_SIZE) {
                        Some(v) if v != 0 && !(kind == KIND_BANDANAS && v == FOREIGN_BANDANA_VARIANT) => {
                            if !all.contains(&v) {
                                all.push(v);
                            }
                        }
                        Some(_) => {}
                        None => break,
                    }
                }
            }
            let props = m.get::<usize>(r + PROPS).unwrap_or(0);
            let np = m.get::<u16>(r + PROP_COUNT).unwrap_or(0) as usize;
            if default.is_none() && props != 0 && np <= 64 {
                for i in 0..np {
                    let q = props + i * 24;
                    if m.get::<u32>(q) == Some(PROP_DEFAULT) && m.get::<u32>(q + 12).unwrap_or(0) != 0 {
                        default = m.get::<usize>(q + 16).and_then(|v| m.get::<u32>(v));
                    }
                }
            }
        }
        at = m
            .get::<u32>(r + PARENT)
            .filter(|h| *h != 0)
            .and_then(|h| pieces.get(&h).copied());
    }
    default
        .filter(|d| all.contains(d))
        .or_else(|| all.contains(&USUAL_VARIANT).then_some(USUAL_VARIANT))
        .or_else(|| all.first().copied())
        .unwrap_or(USUAL_VARIANT)
}

/// Scans GTA VI's live `PIECES` table once for all robbery masks & bandanas, sorted best-first.
pub(crate) fn discover_live_masks() -> Vec<MaskCandidate> {
    let mut m = Mem::default();
    for (rva, want) in SITES {
        if m.get::<[u8; 7]>(game_addr(rva)) != Some(want) {
            return Vec::new();
        }
    }
    let Some(t) = m.get::<usize>(game_addr(PIECES_RVA)) else {
        return Vec::new();
    };
    if m.get::<u8>(t + 0x28) != Some(1) {
        return Vec::new();
    }
    let Some(records) = m.get::<usize>(t + 0x10) else {
        return Vec::new();
    };
    let n = match m.get::<u32>(t + 0x18) {
        Some(raw) => (raw & 0x0FFF_FFFF) as usize,
        None => return Vec::new(),
    };
    let Some(groups) = m.get::<usize>(t + 0x20) else {
        return Vec::new();
    };
    if !n.is_power_of_two() || n > 0x1_0000 {
        return Vec::new();
    }
    let mut pieces = BTreeMap::new();
    for g in 0..n {
        let base = groups + g * 0xD0;
        let Some(ctrl) = m.get::<[u8; 16]>(base) else { continue };
        for (i, &c) in ctrl.iter().enumerate() {
            if c >= 0x80 {
                continue;
            }
            let Some([hash, index]) = m.get::<[u32; 2]>(base + 0x10 + 12 * i) else { continue };
            let rec = records + index as usize * PIECE_SIZE;
            if (index as usize) < n * 16 && m.get::<u32>(rec) == Some(hash) {
                pieces.insert(hash, rec);
            }
        }
    }

    let mut out = Vec::new();
    for (&hash, &rec) in &pieces {
        if TEMPLATES.contains(&hash) {
            continue;
        }
        let kind = kind_of(&mut m, &pieces, rec);
        if kind != KIND_MASKS && kind != KIND_BANDANAS {
            continue;
        }
        let words = piece_words(&mut m, &pieces, rec, kind);
        let priority = score_mask_candidate(kind, &words);
        if priority == 0 {
            continue;
        }
        let variant = default_variant(&mut m, &pieces, rec, kind);
        out.push(MaskCandidate {
            hash,
            variant,
            kind,
            priority,
        });
    }
    out.sort_unstable_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.hash.cmp(&b.hash)));
    out
}

/// Cached live mask catalog populated lazily inside the game hook (zero disk/alloc spam).
struct MaskCache(RefCell<Vec<MaskCandidate>>);
// SAFETY: only touched on GTA VI's single script-hook thread.
unsafe impl Sync for MaskCache {}

static MASK_CACHE: MaskCache = MaskCache(RefCell::new(Vec::new()));

pub(crate) fn cached_masks() -> Vec<MaskCandidate> {
    let mut cache = MASK_CACHE.0.borrow_mut();
    if cache.is_empty() {
        *cache = discover_live_masks();
        if !cache.is_empty() {
            viper::log!(
                "crime-syndicate: discovered {} live GTA VI robbery mask/bandana pieces (top={:#010x})",
                cache.len(),
                cache[0].hash
            );
        }
    }
    cache.clone()
}

fn try_apply_mask_with_items(
    g: &Game<'_>,
    ped_h: ScriptHandle,
    existing: &[Item],
    seed: u64,
) -> bool {
    let pool = cached_masks();
    if pool.is_empty() || existing.is_empty() {
        return false;
    }
    // Prefer top-tier balaclavas/masks first, then fall back through the wider pool if declined.
    let top_end = pool
        .iter()
        .position(|c| c.priority < 80)
        .unwrap_or(pool.len())
        .max(1)
        .min(pool.len());
    let mut tries = pick_mask_candidates(&pool[..top_end], seed, 10);
    if top_end < pool.len() {
        tries.extend(pick_mask_candidates(&pool[top_end..], seed.wrapping_add(7), 6));
    }

    for cand in tries {
        let mask_item = Item {
            hash: cand.hash,
            variant: cand.variant,
        };
        allow_story_style(mask_item);
        let Ok(o) = Outfit::new(g) else { return false };
        let mut kept = 0usize;
        for &it in existing {
            allow_story_style(it);
            if o.add(g, it).is_ok() {
                kept += 1;
            }
        }
        if kept > 0 && o.add(g, mask_item).is_ok() && unsafe { engine::outfit_request(o.handle()) } {
            let hash = cand.hash;
            let variant = cand.variant;
            let prio = cand.priority;
            g.when(
                10_000,
                move |_| fast_is_loaded(o),
                move |g, loaded| {
                    if loaded && g.ped_from_handle(ped_h).is_some() {
                        let applied = fast_apply(o, ped_h);
                        viper::log!(
                            "crime-syndicate: equipped robbery mask {:#010x} (var {:#010x}, prio {}, applied={}) on ped_h={:?}",
                            hash,
                            variant,
                            prio,
                            applied,
                            ped_h
                        );
                    }
                    // Keep the outfit slot alive briefly while GTA VI swaps the ped's drawables.
                    g.after(3_000, move |g| {
                        o.release(g);
                        Ok(())
                    });
                    Ok(())
                },
            );
            return true;
        }
        o.release(g);
    }
    false
}

/// Safely equips a robbery mask / balaclava / bandana onto `ped` if `enabled` is true.
/// If called on a freshly spawned ped whose base outfit hasn't finished streaming yet, waits up to
/// 2.5 s asynchronously via `g.when(...)` before layering the robbery mask over their outfit!
/// Gracefully skips any fixed non-modular NPC model (zero crashes, zero missing heads).
pub(crate) fn equip_robbery_mask(g: &Game<'_>, ped: &Ped<'_>, seed: u64, enabled: bool) -> bool {
    if !enabled {
        return false;
    }
    if cached_masks().is_empty() {
        return false;
    }
    let Ok(ped_h) = ped.entity().handle() else {
        return false;
    };
    let existing = Outfit::of(g, ped)
        .map(|o| {
            let items = o.items(g);
            o.release(g);
            items
        })
        .unwrap_or_default();
    if !existing.is_empty() {
        return try_apply_mask_with_items(g, ped_h, &existing, seed);
    }
    // Freshly spawned NPCs stream their base modular outfit over the first ~100–600 ms.
    // Wait up to 2.5 s for `Outfit::of` to populate, then layer the robbery mask cleanly!
    g.when(
        2_500,
        move |g| {
            let Some(p) = g.ped_from_handle(ped_h) else {
                return true;
            };
            Outfit::of(g, &p).is_ok_and(|o| {
                let ready = !o.items(g).is_empty();
                o.release(g);
                ready
            })
        },
        move |g, ready| {
            if !ready {
                return Ok(());
            }
            let Some(p) = g.ped_from_handle(ped_h) else {
                return Ok(());
            };
            let existing = Outfit::of(g, &p)
                .map(|o| {
                    let items = o.items(g);
                    o.release(g);
                    items
                })
                .unwrap_or_default();
            if !existing.is_empty() {
                let _ = try_apply_mask_with_items(g, ped_h, &existing, seed);
            }
            Ok(())
        },
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robbery_mask_priority_prefers_balaclava_and_facemask() {
        assert_eq!(score_mask_candidate(KIND_MASKS, &[WORD_BALACLAVA]), 100);
        assert_eq!(score_mask_candidate(KIND_MASKS, &[WORD_FACEMASK]), 90);
        assert_eq!(score_mask_candidate(KIND_MASKS, &[]), 80);
        assert_eq!(score_mask_candidate(KIND_BANDANAS, &[WORD_BANDANA]), 70);
        assert_eq!(score_mask_candidate(KIND_BANDANAS, &[]), 60);
        assert_eq!(score_mask_candidate(0x1234_5678, &[]), 0);
    }

    #[test]
    fn robbery_mask_picker_is_deterministic_and_bounded() {
        let pool = [
            MaskCandidate { hash: 1, variant: 10, kind: KIND_MASKS, priority: 100 },
            MaskCandidate { hash: 2, variant: 20, kind: KIND_MASKS, priority: 90 },
            MaskCandidate { hash: 3, variant: 30, kind: KIND_BANDANAS, priority: 70 },
        ];
        assert!(pick_mask_candidates(&[], 42, 4).is_empty());
        let a = pick_mask_candidates(&pool, 1, 2);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].hash, 2);
        assert_eq!(a[1].hash, 1);
        let b = pick_mask_candidates(&pool, 0, 10);
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].hash, 1);
        assert_eq!(b[1].hash, 2);
    }
}
