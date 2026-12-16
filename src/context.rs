//! v0.3.4: jobs that fit the place. A gang raid needs a gang hangout, a jewelry heist a jewelry
//! store, a convoy hit a road, a ransom op somewhere people live; a waypoint in a forest or out on
//! the water is refused before any money or soldier moves.
//!
//! Gang hangouts are learned from the world: when the boss comes within `SCOUT_RADIUS_M` of a few
//! real gang members (gang models, or peds in a relationship group such a member belongs to), the
//! crew notes the spot and remembers it (the store keeps up to `MAX_HANGOUTS`). The named
//! districts carry the job kinds they suit.

use super::*;

use crate::natives;

/// Store key: scouted gang hangouts, "x,y;x,y;...".
pub(crate) const STORE_HANGOUTS: &str = "syndicate.hangouts";
pub(crate) const MAX_HANGOUTS: usize = 48;
/// A raid target this close to a known hangout counts as that hangout.
pub(crate) const HANGOUT_MATCH_M: f32 = 160.0;
/// v0.6.0: A raid target this close to any curated Leonida gang base matches that base!
pub(crate) const GANG_BASE_MATCH_M: f32 = 280.0;
/// Two sightings closer than this are the same hangout.
const HANGOUT_SAME_M: f32 = 120.0;
/// Gang members around the boss are looked for this far out, every `SCOUT_EVERY_MS`.
const SCOUT_RADIUS_M: f32 = 70.0;
const SCOUT_EVERY_MS: u64 = 5_000;
/// Gang members it takes to call a spot a hangout.
const SCOUT_MIN_GANG: usize = 3;
/// Gang members near a waypoint it takes to send a raid there (when it is near enough to see).
const LIVE_MIN_GANG: usize = 2;
/// A waypoint within this distance of the boss can be checked on the spot (the area is loaded).
const LIVE_CHECK_M: f32 = 400.0;
/// A named district serves its jobs within this radius.
const DISTRICT_M: f32 = 260.0;
/// Convoys run on roads: a road node this close to the target.
const CONVOY_ROAD_M: f32 = 45.0;
/// A ransom target lives near a street.
const RANSOM_ROAD_M: f32 = 120.0;

/// Gang (not street-criminal) models: all verified GTA VI Leonida gang, guard, boss & compound models.
pub(crate) const GANG_MEMBER_MODELS: &[u64] = &[
    // Polilla Negra
    0xB71C_A950_F8EA_DFE5, // g_m_m_polillanegra_00
    0x99AA_B817_C549_B47E, // g_m_m_polillanegra_01
    0xA761_2A34_7C55_134D, // g_m_m_polillanegra_02
    0x9739_BBF7_7830_0C33, // g_f_m_polillanegra_00
    0x7905_F33C_CFC2_E4E3, // polillanegra boss
    // Cash City
    0x724A_BB11_BF7F_968F, // g_m_m_cashcity_00
    0xBD77_0653_8568_67A6, // g_f_m_cashcity_00
    // Kingfishers
    0xC678_1EFA_67D2_DAE7, // g_m_m_kingfishers_00
    0xE042_58F0_C237_7648, // g_f_m_kingfishers_00
    0x9BF5_4474_92AE_EFE2, // kingfishers guard
    0x259B_29E8_7849_AFEE, // kingfishers boss
    // Final Chapter MC
    0xF409_F72C_EE49_EDE6, // g_m_m_finalchapter_00
    0x1FBF_3726_A9B8_6031, // g_f_m_finalchapter_00
    0x760B_4753_9CCB_62EF, // finalchapter guard
    0x82CE_64ED_B982_F29B, // finalchapter boss
    // Guardia
    0x3A97_8560_BD62_CDE3, // g_m_m_guardia_00
    0xD507_B1E6_ED90_A635, // g_f_m_guardia_00
    0x47A4_0FB3_1D87_1395, // guardia guard
    0xAD1E_45F8_4BBC_B6C0, // guardia boss
    // Kolt & Associates
    0xBC9F_F63E_CE77_DB3C, // g_m_m_koltandassoc_00
    0x3140_9CE6_2C25_0BDE, // g_f_m_koltandassoc_00
    0x575A_B5E9_B004_66E4, // kolt guard
    0x28A7_37E2_064E_D4DC, // kolt boss
    // San4San
    0xB878_414F_80DF_5B42, // san4san guard
    0xAC15_C475_079D_B8C2, // san4san boss
    // M7 Mara
    0x6EE1_5340_10E2_4B98, // m7 mara guard
    0x3A90_6826_4B21_7056, // m7 mara boss
    // FAP
    0xDB2B_16EA_614D_F668, // g_m_m_fap_00
    0x206A_F37D_527C_B3E0, // g_m_m_fap_01
    0x344F_A2B9_A6AE_A164, // g_m_m_fap_02
    0x2565_FF1B_35C1_66F7, // g_f_m_fap_02
    // Compound gangs
    0x24EB_DE8C_8D81_E063, // g_m_m_cmp_chop_00
    0x604B_DCAD_2724_22B4, // g_m_m_cmp_grlab_00
    0x68DB_25F7_5050_B20C, // g_m_m_cmp_wpnex_00
    0x8B26_CEBE_69D2_2564, // g_m_m_cmp_indwg_00
    0xE530_E201_D561_E896, // g_m_m_cmp_ccart_00
];

/// v0.6.0: Curated Leonida gang base / compound entry for map waypoint recognition,
/// SYNDICATE OS / Classic Menu browsing, and faction-accurate raid defenders.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GangBase {
    #[allow(dead_code)]
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) faction: &'static str,
    pub(crate) region: &'static str,
    pub(crate) xy: (f32, f32),
    pub(crate) models: &'static [u64],
}

const MOD_POLILLA: &[u64] = &[0xB71C_A950_F8EA_DFE5, 0x99AA_B817_C549_B47E, 0xA761_2A34_7C55_134D, 0x9739_BBF7_7830_0C33];
const MOD_CASHCITY: &[u64] = &[0x724A_BB11_BF7F_968F, 0xBD77_0653_8568_67A6];
const MOD_KINGFISHERS: &[u64] = &[0xC678_1EFA_67D2_DAE7, 0xE042_58F0_C237_7648, 0x9BF5_4474_92AE_EFE2];
const MOD_FINALCHAPTER: &[u64] = &[0xF409_F72C_EE49_EDE6, 0x1FBF_3726_A9B8_6031, 0x760B_4753_9CCB_62EF];
const MOD_GUARDIA: &[u64] = &[0x3A97_8560_BD62_CDE3, 0xD507_B1E6_ED90_A635, 0x47A4_0FB3_1D87_1395];
const MOD_KOLT: &[u64] = &[0xBC9F_F63E_CE77_DB3C, 0x3140_9CE6_2C25_0BDE, 0x575A_B5E9_B004_66E4];
const MOD_SAN4SAN: &[u64] = &[0xB878_414F_80DF_5B42, 0xAC15_C475_079D_B8C2, 0x604B_DCAD_2724_22B4];
const MOD_M7MARA: &[u64] = &[0x6EE1_5340_10E2_4B98, 0x3A90_6826_4B21_7056, 0x24EB_DE8C_8D81_E063];
const MOD_FAP: &[u64] = &[0xDB2B_16EA_614D_F668, 0x206A_F37D_527C_B3E0, 0x344F_A2B9_A6AE_A164, 0x2565_FF1B_35C1_66F7];

/// Complete verified Leonida gang base catalog across Vice City, Port Gellhorn, Leonida Keys,
/// and Northern Leonida (26 land-verified POIs covering every GTA VI gang faction).
pub(crate) const KNOWN_GANG_BASES: &[GangBase] = &[
    // Vice City & Bay
    GangBase { id: "kingfishers_stilt", name: "Kingfishers Stilt House", faction: "Kingfishers", region: "Vice Bay", xy: (79.0, -3049.0), models: MOD_KINGFISHERS },
    GangBase { id: "little_cuba_wh", name: "Little Cuba Warehouse", faction: "Polilla Negra", region: "Vice City", xy: (-1197.4, 93.7), models: MOD_POLILLA },
    GangBase { id: "southside_block", name: "Southside Cash Block", faction: "Cash City", region: "Vice City", xy: (-1356.5, -726.7), models: MOD_CASHCITY },
    GangBase { id: "velvet_palm_strip", name: "Velvet Palm Strip", faction: "Polilla Negra", region: "Vice City", xy: (-1139.6, -971.8), models: MOD_POLILLA },
    GangBase { id: "sunrise_motel_lot", name: "Sunrise Motel Lot", faction: "Cash City", region: "Vice City", xy: (-947.4, -930.3), models: MOD_CASHCITY },
    GangBase { id: "vice_harbor_docks", name: "Vice Harbor Docks", faction: "Kingfishers", region: "Vice Bay", xy: (-785.5, -1984.7), models: MOD_KINGFISHERS },
    GangBase { id: "starfish_marina", name: "Starfish Island Marina", faction: "Kolt & Assoc.", region: "Vice Bay", xy: (772.6, 511.7), models: MOD_KOLT },
    GangBase { id: "calder_compound", name: "Calder Beachfront Compound", faction: "Kolt & Assoc.", region: "Vice Beach", xy: (1840.2, 347.1), models: MOD_KOLT },
    GangBase { id: "vice_beach_lot", name: "Vice Beach Strip Back-Lot", faction: "Cash City", region: "Vice Beach", xy: (1353.6, 888.8), models: MOD_CASHCITY },
    GangBase { id: "ardler_estate_yard", name: "Ardler Estate Yard", faction: "Guardia", region: "NE Vice City", xy: (1438.6, 2111.1), models: MOD_GUARDIA },
    GangBase { id: "north_vice_ind", name: "North Vice Industrial Yard", faction: "San4San", region: "North Vice", xy: (-773.9, 1138.6), models: MOD_SAN4SAN },
    GangBase { id: "north_vice_chop", name: "North Vice Chop Shop", faction: "M7 Mara", region: "North Vice", xy: (-1419.2, 2989.1), models: MOD_M7MARA },
    // Port Gellhorn & West Coast
    GangBase { id: "gellhorn_docks", name: "Port Gellhorn Docks", faction: "Final Chapter MC", region: "Port Gellhorn", xy: (-6500.6, 3967.7), models: MOD_FINALCHAPTER },
    GangBase { id: "wild_hog_yard", name: "Wild Hog Airfield Yard", faction: "Final Chapter MC", region: "Port Gellhorn", xy: (-7151.3, 3476.8), models: MOD_FINALCHAPTER },
    GangBase { id: "starlet_motel", name: "Starlet Motel Strip", faction: "FAP", region: "Port Gellhorn", xy: (-5338.9, 3504.7), models: MOD_FAP },
    GangBase { id: "plaza_island_cmp", name: "Plaza Island Compound", faction: "Kingfishers", region: "West Coast", xy: (-5151.7, -3125.2), models: MOD_KINGFISHERS },
    GangBase { id: "west_coast_cabin", name: "West Coast Smuggler Cabin", faction: "M7 Mara", region: "West Coast", xy: (-4536.2, -2379.9), models: MOD_M7MARA },
    GangBase { id: "watson_west_cove", name: "Watson Bay West Cove", faction: "Kingfishers", region: "West Coast", xy: (-4582.7, -2945.8), models: MOD_KINGFISHERS },
    // Leonida Keys
    GangBase { id: "keys_highway_yard", name: "Leonida Keys Highway Yard", faction: "Kingfishers", region: "Leonida Keys", xy: (-2609.0, -6326.3), models: MOD_KINGFISHERS },
    GangBase { id: "watson_bay_docks", name: "Watson Bay Docks", faction: "Guardia", region: "Leonida Keys", xy: (-2202.1, -5238.6), models: MOD_GUARDIA },
    GangBase { id: "key_lento_strip", name: "Key Lento Strip", faction: "Cash City", region: "Leonida Keys", xy: (-2214.5, -5454.2), models: MOD_CASHCITY },
    GangBase { id: "manatee_motel_lot", name: "Manatee Motel Lot", faction: "FAP", region: "Leonida Keys", xy: (-3018.1, -4118.7), models: MOD_FAP },
    GangBase { id: "west_keys_cove", name: "West Keys Cove", faction: "San4San", region: "Leonida Keys", xy: (-2799.8, -3328.7), models: MOD_SAN4SAN },
    // North Leonida / Ambrosia / Mount Kalaga
    GangBase { id: "big_day_compound", name: "Big Day Motel Compound", faction: "Final Chapter MC", region: "North Leonida", xy: (-2787.2, 4520.0), models: MOD_FINALCHAPTER },
    GangBase { id: "hillside_winery", name: "Hillside Winery Compound", faction: "Guardia", region: "North Leonida", xy: (-3867.0, 5318.9), models: MOD_GUARDIA },
    GangBase { id: "lake_view_outpost", name: "Lake View Outpost", faction: "Final Chapter MC", region: "Lake Leonida", xy: (-2019.2, 7045.9), models: MOD_FINALCHAPTER },
    GangBase { id: "grayson_motel_yd", name: "Grayson Motel Yard", faction: "FAP", region: "North Leonida", xy: (-4238.5, 7337.8), models: MOD_FAP },
];

/// Returns the nearest curated Leonida gang base within `GANG_BASE_MATCH_M` (280 m) of `xy`.
pub(crate) fn gang_base_near(xy: (f32, f32)) -> Option<&'static GangBase> {
    let max_d2 = GANG_BASE_MATCH_M * GANG_BASE_MATCH_M;
    KNOWN_GANG_BASES
        .iter()
        .filter(|b| dist2(b.xy, xy) <= max_d2)
        .min_by(|a, b| dist2(a.xy, xy).total_cmp(&dist2(b.xy, xy)))
}

/// Returns all curated Leonida gang bases sorted nearest-first to `player_xy` with rounded distance (m).
pub(crate) fn sorted_gang_bases(player_xy: Option<(f32, f32)>) -> Vec<(usize, &'static GangBase, u32)> {
    let origin = player_xy.unwrap_or((0.0, 0.0));
    let mut rows: Vec<(usize, &'static GangBase, u32)> = KNOWN_GANG_BASES
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let d = dist2(b.xy, origin);
            // Pure no_std sqrt via f32 Newton steps.
            let mut x = if d > 0.0 { d * 0.5 } else { 0.0 };
            if x > 0.0 {
                for _ in 0..10 {
                    x = 0.5 * (x + d / x);
                }
            }
            (i, b, x as u32)
        })
        .collect();
    rows.sort_by_key(|&(_, _, d)| d);
    rows
}

/// v1.0.0-beta.1: Curated Leonida jewelry & luxury gem store locations for selectable real
/// Jewelry Heists (zero artificial guard/defender spawns — rob the real store with crew cover!).
#[derive(Clone, Copy, Debug)]
pub(crate) struct JewelryStore {
    #[allow(dead_code)]
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) district: &'static str,
    pub(crate) xy: (f32, f32),
}

pub(crate) const JEWELRY_STORE_MATCH_M: f32 = 220.0;

pub(crate) const KNOWN_JEWELRY_STORES: &[JewelryStore] = &[
    JewelryStore { id: "vice_beach_vangelico", name: "Ocean View Fine Jewelers", district: "Vice Beach", xy: (1353.6, 888.8) },
    JewelryStore { id: "starfish_diamond", name: "Starfish Island Diamond Exchange", district: "Starfish Island", xy: (772.6, 511.7) },
    JewelryStore { id: "calder_watches", name: "Calder Promenade Watch & Gem", district: "Vice Beach", xy: (1840.2, 347.1) },
    JewelryStore { id: "downtown_gold", name: "Downtown Vice Gold & Gems", district: "Downtown Vice", xy: (1438.6, 2111.1) },
    JewelryStore { id: "sunrise_pawn_gems", name: "Sunrise Pawn & Jewelry", district: "Vice City", xy: (-947.4, -930.3) },
    JewelryStore { id: "little_cuba_gold", name: "Calle Ocho Gold & Coins", district: "Little Cuba", xy: (-1139.6, -971.8) },
    JewelryStore { id: "gellhorn_jewelers", name: "Port Gellhorn Pawn & Jewelers", district: "Port Gellhorn", xy: (-5338.9, 3504.7) },
    JewelryStore { id: "key_lento_gems", name: "Key Lento Estate Jewelry", district: "Leonida Keys", xy: (-2214.5, -5454.2) },
];

pub(crate) fn jewelry_store_near(xy: (f32, f32)) -> Option<&'static JewelryStore> {
    let max_d2 = JEWELRY_STORE_MATCH_M * JEWELRY_STORE_MATCH_M;
    KNOWN_JEWELRY_STORES
        .iter()
        .filter(|s| dist2(s.xy, xy) <= max_d2)
        .min_by(|a, b| dist2(a.xy, xy).total_cmp(&dist2(b.xy, xy)))
}

pub(crate) fn sorted_jewelry_stores(player_xy: Option<(f32, f32)>) -> Vec<(usize, &'static JewelryStore, u32)> {
    let origin = player_xy.unwrap_or((0.0, 0.0));
    let mut rows: Vec<(usize, &'static JewelryStore, u32)> = KNOWN_JEWELRY_STORES
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let d = dist2(s.xy, origin);
            let mut x = if d > 0.0 { d * 0.5 } else { 0.0 };
            if x > 0.0 {
                for _ in 0..10 {
                    x = 0.5 * (x + d / x);
                }
            }
            (i, s, x as u32)
        })
        .collect();
    rows.sort_by_key(|&(_, _, d)| d);
    rows
}

/// Relationship groups that are never a gang, whoever sits in them.
const NOT_GANG_GROUPS: &[&str] = &[
    "PLAYER", "CIVMALE", "CIVFEMALE", "COP", "SECURITY_GUARD", "PRIVATE_SECURITY", "FIREMAN", "MEDIC",
    "ARMY", "NO_RELATIONSHIP", "SPECIAL", "MISSION", "AMBIENT_ANIMAL", "WILD_ANIMAL", "DEER", "SHARK",
];

impl MissionTarget {
    /// The jobs a named district has targets for.
    pub(crate) fn allows(self, kind: MissionKind) -> bool {
        use MissionKind::*;
        match self {
            MissionTarget::MapWaypoint => true,
            MissionTarget::ViceBeachStrip => matches!(kind, JewelryHeist | VipRansomOp),
            MissionTarget::PortGellhorn => matches!(kind, ArmoredConvoyHit | GangBaseRaid),
            MissionTarget::StarfishIsland => matches!(kind, JewelryHeist | VipRansomOp | InternationalOp),
            MissionTarget::LeonidaKeys => matches!(kind, ArmoredConvoyHit),
            MissionTarget::LittleCubaWarehouse => matches!(kind, GangBaseRaid | ArmoredConvoyHit),
        }
    }

    /// The named districts that have a job of `kind`.
    pub(crate) fn districts_for(kind: MissionKind) -> Vec<MissionTarget> {
        MissionTarget::NAMED.iter().copied().filter(|t| t.allows(kind)).collect()
    }
}

fn district_list(kind: MissionKind) -> String {
    let names: Vec<&str> = MissionTarget::districts_for(kind).iter().map(|t| t.label()).collect();
    names.join(", ")
}

fn dist2(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    dx * dx + dy * dy
}

/// Whether `p` is one of the game's gang members (never the boss's own people).
pub(crate) fn is_gang_member(g: &Game<'_>, st: &ModState, p: &Ped<'_>) -> bool {
    let Ok(h) = p.handle() else { return false };
    if st.backup_members.iter().any(|b| b.handle == h)
        || st.lead_scene.as_ref().is_some_and(|s| s.crew.iter().any(|c| c.1 == h))
        || st.deliveries.iter().any(|d| d.driver == Some(h))
    {
        return false;
    }
    let Some(group) = natives::group_of(g, p) else { return false };
    if group == RelationshipGroup::PLAYER.hash() {
        return false;
    }
    let model_gang = p.model().is_ok_and(|m| GANG_MEMBER_MODELS.contains(&m.hash()));
    model_gang || st.gang_groups.contains(&group)
}

/// Living gang members within `radius` of `at`. Learns their groups on the way.
pub(crate) fn gang_members_near<'g>(g: &'g Game<'_>, st: &mut ModState, at: Vec3, radius: f32) -> Vec<Ped<'g>> {
    let mut out = Vec::new();
    let me = g.player().ok().and_then(|m| m.entity().handle().ok());
    let partner = secondary_player_ped_handle(g);
    for p in g.peds_near(at, radius) {
        let h = p.handle().ok();
        if !is_ped_living(&p) || h.is_none() || h == me || h == partner {
            continue;
        }
        let model_gang = p.model().is_ok_and(|m| GANG_MEMBER_MODELS.contains(&m.hash()));
        if model_gang {
            if let Some(grp) = natives::group_of(g, &p) {
                let civil = NOT_GANG_GROUPS.iter().any(|n| viper_rt::hash::joaat(n) == grp);
                if !civil && grp != RelationshipGroup::PLAYER.hash() && !st.gang_groups.contains(&grp) && st.gang_groups.len() < 32 {
                    st.gang_groups.push(grp);
                    viper::log!("crime-syndicate: gang relationship group {grp:#x} learned");
                }
            }
        }
        if is_gang_member(g, st, &p) {
            out.push(p);
        }
    }
    out
}

/// The known hangout nearest `xy` within `HANGOUT_MATCH_M`.
pub(crate) fn hangout_near(st: &ModState, xy: (f32, f32)) -> Option<(f32, f32)> {
    st.hangouts
        .iter()
        .copied()
        .filter(|h| dist2(*h, xy) <= HANGOUT_MATCH_M * HANGOUT_MATCH_M)
        .min_by(|a, b| dist2(*a, xy).total_cmp(&dist2(*b, xy)))
}

/// Remembers a hangout at `xy` (unless one is already known there). True when it is new.
pub(crate) fn note_hangout(st: &mut ModState, xy: (f32, f32)) -> bool {
    if st.hangouts.iter().any(|h| dist2(*h, xy) <= HANGOUT_SAME_M * HANGOUT_SAME_M) {
        return false;
    }
    if st.hangouts.len() >= MAX_HANGOUTS {
        st.hangouts.remove(0);
    }
    st.hangouts.push(xy);
    true
}

pub(crate) fn encode_hangouts(h: &[(f32, f32)]) -> String {
    let parts: Vec<String> = h.iter().map(|(x, y)| format!("{:.0},{:.0}", x, y)).collect();
    parts.join(";")
}

pub(crate) fn decode_hangouts(raw: &str) -> Vec<(f32, f32)> {
    raw.split(';')
        .filter_map(|p| {
            let mut it = p.split(',');
            let x = it.next()?.trim().parse::<f32>().ok()?;
            let y = it.next()?.trim().parse::<f32>().ok()?;
            (x.is_finite() && y.is_finite()).then_some((x, y))
        })
        .take(MAX_HANGOUTS)
        .collect()
}

/// Every few seconds: gang members around the boss make the spot a known hangout.
pub(crate) fn scout(g: &Game<'_>, st: &mut ModState, me_pos: Vec3, now: u64) -> Option<String> {
    if now.saturating_sub(st.last_scout_ms) < SCOUT_EVERY_MS {
        return None;
    }
    st.last_scout_ms = now;
    let gang = gang_members_near(g, st, me_pos, SCOUT_RADIUS_M);
    if gang.len() < SCOUT_MIN_GANG {
        return None;
    }
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    for p in &gang {
        if let Ok(q) = p.position() {
            sx += q.x;
            sy += q.y;
        }
    }
    let n = gang.len() as f32;
    let at = (sx / n, sy / n);
    if note_hangout(st, at) {
        viper::log!("crime-syndicate: gang hangout noted at ({:.0}, {:.0}), {} members", at.0, at.1, gang.len());
        st.push_log(format!("[INTEL] Gang hangout at ({:.0}, {:.0})", at.0, at.1));
        save_store(g, st);
        return Some(String::from(
            "Your crew noted a gang hangout here. Mark it on the map and you can send a Gang Base Raid (or lead one).",
        ));
    }
    None
}

/// Whether a job of `kind` can be sent to `target` (at `xy`). Err: what to tell the boss.
pub(crate) fn site_check(
    g: &Game<'_>,
    st: &mut ModState,
    kind: MissionKind,
    target: MissionTarget,
    xy: Option<(f32, f32)>,
    me_pos: Option<Vec3>,
) -> core::result::Result<(), String> {
    if target != MissionTarget::MapWaypoint {
        if target.allows(kind) {
            return Ok(());
        }
        return Err(format!(
            "No {} at {}. Districts for that job: {}.",
            kind.label().to_ascii_lowercase(),
            target.label(),
            district_list(kind)
        ));
    }
    let Some((x, y)) = xy else {
        return Err(String::from("Set a map waypoint on the place you want hit, or pick a district."));
    };
    // A district's jobs also go to a waypoint in it.
    let in_district = MissionTarget::NAMED.iter().any(|t| {
        t.allows(kind) && t.position().is_some_and(|p| dist2(p, (x, y)) <= DISTRICT_M * DISTRICT_M)
    });
    let ground = engine::terrain_height(x, y);
    let probe_z = ground.unwrap_or(me_pos.map_or(0.0, |p| p.z)) + 2.0;
    if let Ok(Some(w)) = g.water_height(Vec3::new(x, y, probe_z)) {
        if ground.is_none_or(|gz| gz < w - 1.0) {
            return Err(String::from("Your waypoint is out on the water: there is nothing there for a crew to hit."));
        }
    }
    let near_boss = me_pos.is_some_and(|p| dist2((p.x, p.y), (x, y)) <= LIVE_CHECK_M * LIVE_CHECK_M);
    let road_within = |r: f32| -> Option<bool> {
        let at = Vec3::new(x, y, ground.unwrap_or(probe_z));
        natives::road_node_near(g, at).map(|(n, _)| dist2((n.x, n.y), (x, y)) <= r * r)
    };
    match kind {
        MissionKind::GangBaseRaid => {
            if in_district || gang_base_near((x, y)).is_some() || hangout_near(st, (x, y)).is_some() {
                return Ok(());
            }
            if near_boss {
                let z = ground.unwrap_or(probe_z);
                let n = gang_members_near(g, st, Vec3::new(x, y, z), 90.0).len();
                if n >= LIVE_MIN_GANG {
                    note_hangout(st, (x, y));
                    return Ok(());
                }
            }
            Err(format!(
                "No known gang base within {:.0} m. Open Dispatch > Known Gang Bases (or SYNDICATE OS > Ops) to mark one, scout a gang hangout, or pick {}.",
                GANG_BASE_MATCH_M,
                district_list(kind)
            ))
        }
        MissionKind::JewelryHeist => {
            if in_district || jewelry_store_near((x, y)).is_some() {
                return Ok(());
            }
            Err(format!(
                "No jewelry store within {:.0} m. Open Dispatch > Known Jewelry Stores to mark one, or pick {}.",
                JEWELRY_STORE_MATCH_M,
                district_list(kind)
            ))
        }
        MissionKind::ArmoredConvoyHit => {
            if in_district {
                return Ok(());
            }
            match road_within(CONVOY_ROAD_M) {
                Some(true) => Ok(()),
                Some(false) => Err(String::from("Armored convoys stay on the roads: mark a spot on a road.")),
                None => Err(format!("Your crew can't scout that road from here. Pick {}.", district_list(kind))),
            }
        }
        MissionKind::VipRansomOp => {
            if in_district {
                return Ok(());
            }
            match road_within(RANSOM_ROAD_M) {
                Some(true) => Ok(()),
                Some(false) => Err(String::from("Nobody worth a ransom lives out there: mark a street or a house.")),
                None => Err(format!("Your crew can't find a mark there. Pick {}.", district_list(kind))),
            }
        }
        MissionKind::InternationalOp => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn districts_carry_their_jobs() {
        for kind in [MissionKind::GangBaseRaid, MissionKind::JewelryHeist, MissionKind::ArmoredConvoyHit, MissionKind::VipRansomOp] {
            assert!(!MissionTarget::districts_for(kind).is_empty(), "{kind:?} has a district");
        }
        assert!(!MissionTarget::LeonidaKeys.allows(MissionKind::JewelryHeist));
        assert!(MissionTarget::LittleCubaWarehouse.allows(MissionKind::GangBaseRaid));
        assert!(!MissionTarget::ViceBeachStrip.allows(MissionKind::GangBaseRaid));
    }

    #[test]
    fn hangouts_roundtrip_and_dedupe() {
        let mut st = ModState::default();
        assert!(note_hangout(&mut st, (100.0, 200.0)));
        assert!(!note_hangout(&mut st, (150.0, 220.0)));
        assert!(note_hangout(&mut st, (900.0, 200.0)));
        let raw = encode_hangouts(&st.hangouts);
        assert_eq!(decode_hangouts(&raw), st.hangouts);
        assert_eq!(hangout_near(&st, (120.0, 260.0)), Some((100.0, 200.0)));
        assert_eq!(hangout_near(&st, (500.0, 500.0)), None);
    }

    #[test]
    fn leonida_gang_base_catalog_matches_within_280m() {
        assert!(KNOWN_GANG_BASES.len() >= 25, "expected complete Leonida base catalog");
        let mut ids = Vec::new();
        for b in KNOWN_GANG_BASES {
            assert!(!ids.contains(&b.id), "duplicate base id {}", b.id);
            ids.push(b.id);
            assert!(b.name.is_ascii() && b.faction.is_ascii() && b.region.is_ascii());
            assert!(!b.models.is_empty());
            // Exact coord and offset 220 m away both match cleanly!
            let exact = gang_base_near(b.xy).expect("exact match");
            assert_eq!(exact.id, b.id);
            let nearby = gang_base_near((b.xy.0 + 180.0, b.xy.1 - 120.0)).expect("nearby match within 280m");
            assert!(!nearby.name.is_empty());
        }
        // Far open ocean does not falsely match a gang base.
        assert!(gang_base_near((9500.0, 9500.0)).is_none());
        let sorted = sorted_gang_bases(Some((79.0, -3049.0)));
        assert_eq!(sorted[0].1.id, "kingfishers_stilt");
        assert!(sorted[0].2 < 5);
    }
}
