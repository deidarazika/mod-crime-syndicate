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

/// Gang (not street-criminal) models: the members of the game's gangs.
pub(crate) const GANG_MEMBER_MODELS: &[u64] = &[
    0x724A_BB11_BF7F_968F, // g_m_m_cashcity_00
    0xB71C_A950_F8EA_DFE5, // g_m_m_polillanegra_00
    0xC678_1EFA_67D2_DAE7, // g_m_m_kingfishers_00
    0x99AA_B817_C549_B47E, // g_m_m_polillanegra_01
    0xDB2B_16EA_614D_F668, // g_m_m_fap_00
    0xA761_2A34_7C55_134D, // g_m_m_polillanegra_02
    0xBD77_0653_8568_67A6, // g_f_m_cashcity_00
];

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
            MissionTarget::StarfishIsland => matches!(kind, JewelryHeist | VipRansomOp),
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
            if in_district || hangout_near(st, (x, y)).is_some() {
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
                "Your crew knows no gang hangout there. Get close to a real gang hangout first (your crew remembers it), mark it, then send them, or pick {}.",
                district_list(kind)
            ))
        }
        MissionKind::JewelryHeist => {
            if in_district {
                return Ok(());
            }
            Err(format!(
                "No jewelry store there. Your crew knows the jewelry stores at {}: pick one or mark it.",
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
}
