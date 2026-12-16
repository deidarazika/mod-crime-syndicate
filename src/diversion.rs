//! v0.6.9: Crew Diversion / Police Distraction Operation (`Aircraft`, `Car`, `Boat`).
//!
//! When the player has 1–5 wanted stars and at least 3 available soldiers, they can deploy a
//! once-per-in-game-day visible diversion squad in an **Aircraft** (opposite helicopter type:
//! Tactical Heli if player is in a Sea Sparrow, or Sea Sparrow if player is in a normal heli /
//! car / boat / on foot), **Car** (armored SUV / muscle barricade), or **Boat** (Speeder 700 GT
//! gunboat).
//!
//! While the scene is live, our crew visibly engages nearby police choppers, patrol cars, and
//! boats with rifles and **RPG / bazooka** volleys, drawing police aggro onto themselves while
//! pinning the player's wanted search zone at the diversion scene (via GTA VI 1.0.2.1 IDA-verified
//! `Script_SetWantedFlag10` / `Wanted_SetSearchState(0)` / `PIN_WANTED_SEARCH_COORD` /
//! `Script_SetWantedIgnoreCrimes`) so the wanted area stays frozen there while the player escapes!
//! Not enough to clear 6-star federal heat (refuses cleanly without burning the daily charge).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::speech::{Mode, Priority};
use viper::{Blip, BlipType, Game, Model, Ped, Relationship, RelationshipGroup, Result, Seat, Vec3, Weapon};
use viper_rt::engine;
use viper_rt::hash::joaat;

use crate::{
    cs_notify, empire, gang_model_hash, is_ped_living, mix64, natives, save_store, specialists,
    sqrt_f32, talk, ModState, SoldierStatus,
};

/// Store key persisting the last in-game day index a Crew Diversion was launched (`-1` = never).
pub(crate) const STORE_DIVERSION: &str = "syndicate.diversion";

/// Number of available (idle) soldiers committed to run a Crew Diversion operation.
pub(crate) const DIVERSION_CREW_REQUIRED: usize = 3;

/// Maximum wanted level a Crew Diversion can handle (6-star federal heat is too massive!).
pub(crate) const DIVERSION_MAX_WANTED: u32 = 5;

/// How long the visible distraction scene stays active before the crew extracts (55 real seconds).
pub(crate) const DIVERSION_DURATION_MS: u64 = 55_000;

/// Distance from the pinned diversion scene + hold time after which the player cleanly loses 1–5 stars.
pub(crate) const DIVERSION_ESCAPE_DIST_M: f32 = 220.0;
pub(crate) const DIVERSION_ESCAPE_HOLD_MS: u64 = 18_000;

/// Rep awarded when a Crew Diversion operation completes.
pub(crate) const DIVERSION_REP_REWARD: u32 = 15;

/// GTA VI verified weapon hashes for the diversion gunners (Carbine Rifle + RPG Bazooka).
pub(crate) const WEAPON_CARBINE_HASH: u32 = 0x83BF_0278;
pub(crate) const WEAPON_RPG_HASH: u32 = 0xB1CA_77B1;
/// Game explosion kind for RPG / distraction flare impact (`EXP_TAG_ROCKET` = 4).
const EXPLOSION_ROCKET: u32 = 4;

/// Preferred models for each diversion vehicle mode (matched against the live GTA VI catalog).
/// v0.9.4: Prioritize 4-seat tactical helicopters (`Buzzard`, `Maverick`, `SuperVolito`) with real
/// rear side-door gunner seats (`Seat::Passenger(1)` & `Seat::Passenger(2)`) so side-door gunners
/// visibly lean out and fire machine guns & rockets at pursuing police choppers!
pub(crate) const DIVERSION_NORMAL_HELI_MODELS: &[&str] = &[
    "Buzzard",
    "Maverick",
    "SuperVolito",
    "Volatus",
    "Swift",
];
pub(crate) const DIVERSION_SEA_HELI_MODELS: &[&str] = &["Sea Sparrow", "Buzzard", "Maverick"];

/// v0.9.4: Pure helper returning the side-door gunner seats for a diversion helicopter.
/// On 4-seat tactical helis (`max_pass >= 3`), seats 2 gunners in the left & right rear side-door
/// seats (`Passenger(1)` & `Passenger(2)`) so they visibly lean/fire out the sides; falls back to
/// `[Passenger(0)]` on 2-seat helis (e.g. Sea Sparrow).
pub(crate) fn diversion_gunner_seats(max_pass: usize) -> Vec<Seat> {
    if max_pass >= 3 {
        alloc::vec![Seat::Passenger(1), Seat::Passenger(2)]
    } else if max_pass >= 1 {
        alloc::vec![Seat::Passenger(0)]
    } else {
        Vec::new()
    }
}

/// v0.9.4: Pure helper determining whether `pin_wanted_search_coord` should anchor the search zone
/// at the diversion firefight. Requires the player to have broken direct police LOS AND pulled at
/// least `140 m` clear of the diversion firefight — never prematurely wipes wanted stars while
/// hovering right beside the diversion chopper!
pub(crate) fn should_pin_diversion_search_zone(
    me_pos: Vec3,
    pin_pos: Vec3,
    has_police_los: bool,
) -> bool {
    !has_police_los && me_pos.distance(pin_pos) >= 140.0
}
pub(crate) const DIVERSION_CAR_MODELS: &[&str] = &[
    "Granger 3600LX",
    "Gauntlet Hellfire",
    "Dominator GT",
    "Baller",
    "Cavalcade",
    "Buffalo",
];
pub(crate) const DIVERSION_BOAT_MODELS: &[&str] = &[
    "Speeder 700 GT",
    "Speeder",
    "Jetmax",
    "Longfin",
    "Dinghy",
];
/// v0.8.1: Verified GTA VI 1.0.2.1 heavy semi cabs for the Twin Semi-Truck Highway Blockade!
pub(crate) const DIVERSION_SEMI_MODELS: &[&str] = &[
    "'81 Phantom Custom",
    "Phantom Custom",
    "Hauler",
    "Packer",
    "Biff",
];
/// v0.8.1: Clean getaway switch cars driven by Soldier #3 ahead of the Twin Semi-Truck Blockade!
pub(crate) const DIVERSION_SWITCH_CAR_MODELS: &[&str] = &[
    "Itali RSX",
    "Gauntlet Hellfire",
    "Comet S2",
    "Dominator GT",
    "Buffalo",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SemiBlockadeStage {
    /// Two semis cruising ahead along the road with a clear center lane gap waiting for Boss to pass.
    ApproachGap,
    /// Boss passed the gap: both semis slammed sideways across the road with handbrakes locked!
    BlockadeLocked,
    /// Boss swapped into the fresh getaway switch car ahead — old ride & semis hold the heat!
    BossSwitched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiversionMode {
    Aircraft,
    Car,
    Boat,
    /// v0.8.0: Permanent Standing Jet Crew P-996 LAZER supersonic diversion (unlocked once Viktor
    /// trains at least one soldier in jet flight during/after Operation Skyfall Part 1!).
    Jet,
    /// v0.8.1: Ultimate Land Diversion (unlocked once you own the Semi Truck in the Garage!):
    /// Two semis drive ahead in your direction leaving a clean pass gap, slam sideways into a
    /// solid two-truck blockade wall the instant you pass, while Soldier #3 waits ahead in a
    /// fresh clean getaway switch car!
    SemiBlockade,
}

impl DiversionMode {
    pub(crate) fn from_idx(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Aircraft),
            1 => Some(Self::Car),
            2 => Some(Self::Boat),
            3 => Some(Self::Jet),
            4 => Some(Self::SemiBlockade),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Aircraft => "Aircraft",
            Self::Car => "Car",
            Self::Boat => "Boat",
            Self::Jet => "Jet Crew (Lazer)",
            Self::SemiBlockade => "Semi Blockade",
        }
    }

    pub(crate) fn is_airborne(self) -> bool {
        matches!(self, Self::Aircraft | Self::Jet)
    }
}

/// Opposite-helicopter pairing for `DiversionMode::Aircraft`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiversionHeliKind {
    NormalTactical,
    SeaSparrow,
}

impl DiversionHeliKind {
    pub(crate) fn models(self) -> &'static [&'static str] {
        match self {
            Self::NormalTactical => DIVERSION_NORMAL_HELI_MODELS,
            Self::SeaSparrow => DIVERSION_SEA_HELI_MODELS,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::NormalTactical => "Tactical Chopper",
            Self::SeaSparrow => "Sea Sparrow",
        }
    }
}

/// Pure opposite-helicopter selector matching `@deidarazika`'s spec:
/// if the player is in a Sea Sparrow / sea heli, send a normal helicopter; otherwise send a Sea Sparrow!
pub(crate) fn choose_diversion_heli_kind(player_in_sea_heli: bool) -> DiversionHeliKind {
    if player_in_sea_heli {
        DiversionHeliKind::NormalTactical
    } else {
        DiversionHeliKind::SeaSparrow
    }
}

/// Pure helper checking whether a vehicle display/model name is a Sea Sparrow / amphibious sea heli.
pub(crate) fn is_sea_heli_model_name(name: &str) -> bool {
    let lo = name.to_ascii_lowercase();
    lo.contains("seasparrow") || lo.contains("sea sparrow") || lo.contains("sea_sparrow")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiversionBlocked {
    AlreadyActive,
    NotWanted,
    TooHotSixStars,
    CooldownToday { hours_left: u32 },
    NotEnoughCrew { have: usize, need: usize },
}

impl DiversionBlocked {
    pub(crate) fn message(self) -> String {
        match self {
            Self::AlreadyActive => String::from("A Crew Diversion is already live!"),
            Self::NotWanted => String::from("You are not wanted right now — save your daily diversion for a chase."),
            Self::TooHotSixStars => String::from(
                "Federal heat above 5 stars is too massive for a distraction crew! (Works on 1–5 stars; daily charge preserved.)",
            ),
            Self::CooldownToday { hours_left } => format!(
                "Crew Diversion already used today — next diversion ready in ~{hours_left}h (in-game)."
            ),
            Self::NotEnoughCrew { have, need } => format!(
                "Need {need} Available soldiers for a Crew Diversion (have {have})."
            ),
        }
    }
}

/// Pure eligibility gate for Crew Diversion (once per in-game day, 1..=5 stars, >= 3 idle crew).
pub(crate) fn check_diversion_eligibility(
    active: bool,
    wanted: u32,
    clock_min: u64,
    last_used_day: Option<u64>,
    available_soldiers: usize,
) -> core::result::Result<(), DiversionBlocked> {
    if active {
        return Err(DiversionBlocked::AlreadyActive);
    }
    if wanted == 0 {
        return Err(DiversionBlocked::NotWanted);
    }
    if wanted > DIVERSION_MAX_WANTED {
        return Err(DiversionBlocked::TooHotSixStars);
    }
    let cur_day = clock_min / specialists::GAME_DAY_MIN;
    if last_used_day == Some(cur_day) {
        let min_into_day = clock_min % specialists::GAME_DAY_MIN;
        let rem_min = specialists::GAME_DAY_MIN.saturating_sub(min_into_day);
        let hours_left = ((rem_min + 59) / 60).max(1) as u32;
        return Err(DiversionBlocked::CooldownToday { hours_left });
    }
    if available_soldiers < DIVERSION_CREW_REQUIRED {
        return Err(DiversionBlocked::NotEnoughCrew {
            have: available_soldiers,
            need: DIVERSION_CREW_REQUIRED,
        });
    }
    Ok(())
}

/// Pure helper computing whether the player has escaped far enough from the pinned diversion zone
/// for long enough to shake their 1–5 star wanted level.
pub(crate) fn diversion_escape_cleared(
    player_pos: Vec3,
    pin_pos: Vec3,
    wanted: u32,
    escaped_since_ms: &mut Option<u64>,
    now_ms: u64,
) -> bool {
    if wanted == 0 || wanted > DIVERSION_MAX_WANTED {
        *escaped_since_ms = None;
        return false;
    }
    let dx = player_pos.x - pin_pos.x;
    let dy = player_pos.y - pin_pos.y;
    let dist_xy = sqrt_f32(dx * dx + dy * dy);
    if dist_xy >= DIVERSION_ESCAPE_DIST_M {
        let since = *escaped_since_ms.get_or_insert(now_ms);
        now_ms.saturating_sub(since) >= DIVERSION_ESCAPE_HOLD_MS
    } else {
        *escaped_since_ms = None;
        false
    }
}

/// Pure status summary for UI rendering (`SYNDICATE OS` + Classic Menu).
pub(crate) fn status_label(st: &ModState, wanted: u32, now_ms: u64) -> String {
    if let Some(ref d) = st.diversion {
        let rem_s = d.ends_ms.saturating_sub(now_ms) / 1_000;
        return format!("LIVE ({}, {}s left)", d.mode.label(), rem_s);
    }
    let cur_day = st.clock.minutes / specialists::GAME_DAY_MIN;
    if st.diversion_last_day == Some(cur_day) {
        let rem_min = specialists::GAME_DAY_MIN.saturating_sub(st.clock.minutes % specialists::GAME_DAY_MIN);
        let h = ((rem_min + 59) / 60).max(1);
        return format!("Used today ({h}h)");
    }
    if wanted > DIVERSION_MAX_WANTED {
        return String::from("6 Stars — Too Hot");
    }
    let avail = st.available_soldier_count();
    if avail < DIVERSION_CREW_REQUIRED {
        return format!("Need {DIVERSION_CREW_REQUIRED} crew ({avail})");
    }
    if wanted == 0 {
        return String::from("Ready (when wanted 1-5*)");
    }
    format!("READY ({wanted}* — 1/day)")
}

pub(crate) fn encode_diversion_day(last_day: Option<u64>) -> String {
    match last_day {
        Some(d) => format!("{d}"),
        None => String::from("-1"),
    }
}

pub(crate) fn decode_diversion_day(raw: &str) -> Option<u64> {
    let v = raw.trim().parse::<i64>().ok()?;
    if v >= 0 { Some(v as u64) } else { None }
}

/// Runtime state for a live visible Crew Diversion operation.
pub(crate) struct DiversionRuntime {
    pub(crate) mode: DiversionMode,
    pub(crate) veh_label: String,
    pub(crate) model: Model,
    pub(crate) ped_models: Vec<Model>,
    pub(crate) soldier_ids: Vec<u32>,
    pub(crate) soldier_names: Vec<String>,
    pub(crate) vehicle: Option<viper::ScriptHandle>,
    pub(crate) crew: Vec<viper::ScriptHandle>,
    /// v0.7.0: intended seat per spawned crew ped so the airborne grace watchdog can guarantee
    /// pilot & gunners stay seated inside the helicopter/boat/car after spawn settle.
    pub(crate) crew_seats: Vec<(viper::ScriptHandle, Seat)>,
    pub(crate) blip: Option<Blip>,
    pub(crate) spawn_pos: Vec3,
    pub(crate) spawn_heading: f32,
    /// Anchor coordinate where the player's wanted search zone is pinned while the scene runs.
    pub(crate) pin_pos: Vec3,
    pub(crate) started_ms: u64,
    pub(crate) spawned_ms: u64,
    pub(crate) settled_ms: u64,
    pub(crate) ends_ms: u64,
    pub(crate) spawned: bool,
    pub(crate) settled: bool,
    pub(crate) car_dismounted: bool,
    pub(crate) last_order_ms: u64,
    pub(crate) last_volley_ms: u64,
    pub(crate) last_rpg_ms: u64,
    pub(crate) last_aggro_ms: u64,
    pub(crate) escaped_since_ms: Option<u64>,
    pub(crate) wanted_pinned_applied: bool,
    pub(crate) rpg_shots_fired: u32,
    pub(crate) bullet_shots_fired: u32,
    pub(crate) cops_distracted: u32,
    // v0.8.1: Twin Semi-Truck Highway Blockade + Fresh Switch-Car fields (`DiversionMode::SemiBlockade`).
    pub(crate) semi_b_pos: Vec3,
    pub(crate) semi_b: Option<viper::ScriptHandle>,
    pub(crate) switch_model: Option<Model>,
    pub(crate) switch_pos: Vec3,
    pub(crate) switch_car: Option<viper::ScriptHandle>,
    pub(crate) switch_blip: Option<Blip>,
    pub(crate) semi_fwd: Vec3,
    pub(crate) semi_stage: SemiBlockadeStage,
    pub(crate) swerved_ms: u64,
}

/// v0.8.1: Pure spawn geometry for the Twin Semi-Truck Highway Blockade (`SemiBlockade`).
/// Places two semis `~180 m` ahead along `travel_hdg_rad` offset `±4.0 m` laterally (8.0 m clear
/// pass gap for the player!) and Soldier #3's clean getaway switch car `~330 m` ahead (`150 m` past
/// the blockade!). Returns `(semi_a_pos, semi_b_pos, switch_car_pos, fwd_unit)`.
pub(crate) fn semi_blockade_spawn_poses(me_pos: Vec3, travel_hdg_rad: f32) -> (Vec3, Vec3, Vec3, Vec3) {
    let (s, c) = crate::heist::sin_cos(travel_hdg_rad);
    let fwd = Vec3::new(-s, c, 0.0);
    let right = Vec3::new(c, s, 0.0);
    let semi_mid = Vec3::new(me_pos.x + fwd.x * 180.0, me_pos.y + fwd.y * 180.0, me_pos.z);
    let semi_a = Vec3::new(semi_mid.x - right.x * 4.0, semi_mid.y - right.y * 4.0, semi_mid.z);
    let semi_b = Vec3::new(semi_mid.x + right.x * 4.0, semi_mid.y + right.y * 4.0, semi_mid.z);
    let switch_p = Vec3::new(me_pos.x + fwd.x * 330.0, me_pos.y + fwd.y * 330.0, me_pos.z);
    (semi_a, semi_b, switch_p, fwd)
}

/// v0.8.1: Pure pass-through detector: returns `true` the instant the player crosses `>= 8 m`
/// past the midpoint of the two semis along `fwd_unit` so both rigs immediately swerve sideways!
pub(crate) fn has_player_passed_semis(player_pos: Vec3, semi_mid: Vec3, fwd_unit: Vec3) -> bool {
    let dx = player_pos.x - semi_mid.x;
    let dy = player_pos.y - semi_mid.y;
    (dx * fwd_unit.x + dy * fwd_unit.y) >= 8.0
}

/// v0.8.1: Pure sideways blockade headings (`±82°` across the highway lanes to seal the road!).
pub(crate) fn semi_blockade_swerve_headings(travel_hdg_rad: f32) -> (f32, f32) {
    const TURN_RAD: f32 = 1.431; // ~82 deg
    (travel_hdg_rad + TURN_RAD, travel_hdg_rad - TURN_RAD)
}

/// v0.8.1: If a Twin Semi-Truck Blockade diversion has a live getaway switch car waiting for the
/// boss (and the boss hasn't switched into it yet), returns `(switch_car_handle, switch_car_pos)`
/// so any chauffeured Syndicate driver overrides the normal waypoint and drives straight to it!
pub(crate) fn active_switch_car_target(g: &Game<'_>, st: &ModState) -> Option<(viper::ScriptHandle, Vec3)> {
    let d = st.diversion.as_ref()?;
    if d.mode != DiversionMode::SemiBlockade || d.semi_stage == SemiBlockadeStage::BossSwitched {
        return None;
    }
    let sh = d.switch_car?;
    let pos = g
        .vehicle_from_handle(sh)
        .and_then(|v| v.position().ok())
        .unwrap_or(d.switch_pos);
    Some((sh, pos))
}

/// Resolves a vehicle model from GTA VI's live catalog matching preferred names in priority order.
pub(crate) fn resolve_catalog_model(g: &Game<'_>, preferred: &[&str]) -> Option<(Model, String)> {
    let catalog = g.vehicle_models();
    for want in preferred {
        let wlo = want.to_ascii_lowercase();
        if let Some(vm) = catalog.iter().find(|vm| {
            let l = vm.label().to_ascii_lowercase();
            let n = vm.name.to_ascii_lowercase();
            l == wlo || n == wlo || l.contains(&wlo) || n.contains(&wlo)
        }) {
            return Some((vm.model, String::from(vm.label())));
        }
    }
    None
}

/// Detects whether the player is currently riding/flying a Sea Sparrow / amphibious sea helicopter.
fn player_is_in_sea_heli(g: &Game<'_>, st: &ModState) -> bool {
    let Ok(me) = g.player() else { return false };
    let Ok(Some(v)) = me.vehicle() else { return false };
    // Check tracked syndicate deliveries first (exact item match!).
    let addr = v.address();
    if st.deliveries.iter().any(|d| {
        empire::is_sea_heli_item(d.item)
            && d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|dv| dv.address() == addr)
    }) {
        return true;
    }
    if st.yacht_world.sea_heli.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|yv| yv.address() == addr) {
        return true;
    }
    // Check GTA VI live vehicle catalog label/name for this vehicle's model hash.
    if let Ok(m) = v.model() {
        let h = m.hash();
        if let Some(vm) = g.vehicle_models().iter().find(|vm| vm.model.hash() == h) {
            return is_sea_heli_model_name(&vm.label()) || is_sea_heli_model_name(&vm.name);
        }
    }
    false
}

/// Scans for the nearest living police helicopter (cop ped inside a flying helicopter) within `radius`.
/// Returns `(veh_handle, veh_pos, veh_vel, ped_handle)`.
fn find_nearest_police_chopper(
    g: &Game<'_>,
    center: Vec3,
    radius: f32,
) -> Option<(viper::ScriptHandle, Vec3, Vec3, viper::ScriptHandle)> {
    let cop_grp = joaat("COP");
    let army_grp = joaat("ARMY");
    let mut best: Option<(f32, viper::ScriptHandle, Vec3, Vec3, viper::ScriptHandle)> = None;
    for p in g.peds_near(center, radius) {
        if !is_ped_living(&p) {
            continue;
        }
        let is_cop = natives::group_of(g, &p).is_some_and(|grp| grp == cop_grp || grp == army_grp);
        if !is_cop {
            continue;
        }
        let Ok(Some(v)) = p.vehicle() else { continue };
        let Ok(vp) = v.position() else { continue };
        let gz = engine::ground_z(Vec3::new(vp.x, vp.y, vp.z + 5.0)).unwrap_or(0.0);
        // Airborne police vehicle (> 12 m AGL) -> police helicopter!
        if vp.z - gz < 12.0 {
            continue;
        }
        let d = vp.distance(center);
        if best.as_ref().is_none_or(|b| d < b.0) {
            if let (Ok(vh), Ok(ph)) = (v.handle(), p.handle()) {
                let vel = v.velocity().unwrap_or(Vec3::ZERO);
                best = Some((d, vh, vp, vel, ph));
            }
        }
    }
    best.map(|(_, vh, vp, vel, ph)| (vh, vp, vel, ph))
}

/// v0.8.0 / v0.8.1: Pure context-smart Quick Diversion selector — automatically matches the
/// player's current travel medium (Jet -> Jet Crew if trained else Aircraft; Aircraft -> Aircraft;
/// Boat/Swimming -> Boat; Land vehicle + owns Semi Truck -> SemiBlockade; Land/On-Foot -> Car)!
pub(crate) fn auto_diversion_mode(
    in_jet: bool,
    has_jet_crew: bool,
    in_aircraft: bool,
    on_water: bool,
    in_land_veh: bool,
    owns_semi_truck: bool,
) -> DiversionMode {
    if in_jet && has_jet_crew {
        DiversionMode::Jet
    } else if in_aircraft || in_jet {
        DiversionMode::Aircraft
    } else if on_water {
        DiversionMode::Boat
    } else if in_land_veh && owns_semi_truck {
        DiversionMode::SemiBlockade
    } else {
        DiversionMode::Car
    }
}

/// Detects the player's current context-smart diversion mode live from GTA VI world state.
pub(crate) fn detect_auto_diversion_mode(g: &Game<'_>, st: &ModState) -> DiversionMode {
    let Ok(me) = g.player() else { return DiversionMode::Car };
    let has_jet = crate::skyfall::has_jet_crew(st);
    let owns_semi = empire::owns_semi_truck(st);
    if let Ok(Some(v)) = me.vehicle() {
        if let Ok(m) = v.model() {
            if let Some(vm) = g.vehicle_models().iter().find(|vm| vm.model.hash() == m.hash()) {
                let lbl = vm.label().to_ascii_lowercase();
                let in_jet = crate::skyfall::is_base_fighter_name(&lbl);
                let in_air = in_jet
                    || lbl.contains("heli")
                    || lbl.contains("sparrow")
                    || lbl.contains("volito")
                    || lbl.contains("maverick")
                    || lbl.contains("buzzard")
                    || lbl.contains("swift")
                    || lbl.contains("nimbus")
                    || lbl.contains("shamal")
                    || lbl.contains("luxor")
                    || lbl.contains("dodo")
                    || lbl.contains("cuban")
                    || lbl.contains("mammatus")
                    || lbl.contains("plane")
                    || lbl.contains("jet");
                let in_boat = lbl.contains("speeder")
                    || lbl.contains("boat")
                    || lbl.contains("dinghy")
                    || lbl.contains("jetmax")
                    || lbl.contains("squalo")
                    || lbl.contains("seashark")
                    || lbl.contains("longfin")
                    || lbl.contains("marquis")
                    || lbl.contains("yacht")
                    || lbl.contains("tug");
                return auto_diversion_mode(in_jet, has_jet, in_air, in_boat, !in_air && !in_boat, owns_semi);
            }
        }
        return auto_diversion_mode(false, has_jet, false, false, true, owns_semi);
    }
    let on_water = me.position().ok().is_some_and(|p| {
        g.water_height(Vec3::new(p.x, p.y, p.z + 4.0))
            .ok()
            .flatten()
            .is_some_and(|wz| wz >= p.z - 0.6)
    });
    auto_diversion_mode(false, has_jet, false, on_water, false, owns_semi)
}

/// Launches the context-smart Quick Diversion matching the player's current vehicle/medium!
pub(crate) fn action_launch_auto_diversion(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mode = detect_auto_diversion_mode(g, &state.borrow());
    action_launch_diversion(g, state, mode)
}

/// Probes navigable open water near `origin` with maximum clearance away from docks, seawalls,
/// shorelines, and buildings! Scores each candidate by 5-point open-water depth (`center` + `±12 m`
/// cardinal checks) + unobstructed 20 m forward sightline along `travel_hdg_rad`.
fn find_diversion_water_spot(g: &Game<'_>, origin: Vec3, travel_hdg_rad: f32) -> Option<Vec3> {
    let (fs, fc) = crate::heist::sin_cos(travel_hdg_rad);
    let fwd = Vec3::new(-fs, fc, 0.0);
    let radii = [32.0f32, 52.0, 78.0, 110.0];
    let dirs: [(f32, f32); 12] = [
        (1.0, 0.0),
        (0.866, 0.5),
        (0.5, 0.866),
        (0.0, 1.0),
        (-0.5, 0.866),
        (-0.866, 0.5),
        (-1.0, 0.0),
        (-0.866, -0.5),
        (-0.5, -0.866),
        (0.0, -1.0),
        (0.5, -0.866),
        (0.866, -0.5),
    ];
    let is_deep = |x: f32, y: f32, z_hint: f32| -> Option<f32> {
        let wz = g.water_height(Vec3::new(x, y, z_hint + 10.0)).ok().flatten()?;
        let gz = engine::ground_z(Vec3::new(x, y, wz + 20.0)).unwrap_or(wz - 10.0);
        if wz - gz >= 1.5 || gz < wz - 0.8 {
            Some(wz)
        } else {
            None
        }
    };
    let mut best: Option<(i32, Vec3)> = None;
    let hits = viper::query::Hits::MAP | viper::query::Hits::OBJECTS;
    for &r in &radii {
        for &(dx, dy) in &dirs {
            let cx = origin.x + dx * r;
            let cy = origin.y + dy * r;
            let Some(wz) = is_deep(cx, cy, origin.z) else { continue };
            let mut score = 10i32;
            for &(ox, oy) in &[
                (12.0, 0.0),
                (-12.0, 0.0),
                (0.0, 12.0),
                (0.0, -12.0),
                (fwd.x * 18.0, fwd.y * 18.0),
            ] {
                if is_deep(cx + ox, cy + oy, origin.z).is_some() {
                    score += 4;
                } else {
                    score -= 6;
                }
            }
            let p_start = Vec3::new(cx, cy, wz + 1.4);
            let p_fwd = Vec3::new(cx + fwd.x * 20.0, cy + fwd.y * 20.0, wz + 1.4);
            if g.raycast(p_start, p_fwd, hits, None).ok().flatten().is_none() {
                score += 10;
            } else {
                score -= 15;
            }
            let align = dx * fwd.x + dy * fwd.y;
            if (-0.7..=0.5).contains(&align) {
                score += 4;
            }
            if r <= 60.0 {
                score += 3;
            }
            let pos = Vec3::new(cx, cy, wz + 0.6);
            if best.is_none_or(|(bs, _)| score > bs) {
                best = Some((score, pos));
            }
        }
    }
    best.filter(|(s, _)| *s >= 10).map(|(_, p)| p)
}

/// Launches a visible Crew Diversion operation (`Aircraft`, `Car`, or `Boat`).
/// v0.7.1: Pure forward-aligned helicopter diversion spawn & launch-velocity helper (heading in
/// radians, RAGE convention: 0 = North +Y, forward = `(-sin(h), cos(h))`, right = `(cos(h), sin(h))`).
/// Spawns slightly ahead & abeam the player's flight path facing the EXACT same heading so it never
/// spawns backwards or gets left behind during high-speed airborne escapes!
pub(crate) fn diversion_heli_intercept_pose(
    me_pos: Vec3,
    flight_hdg_rad: f32,
    police_chopper_pos: Option<Vec3>,
) -> (Vec3, f32, Vec3) {
    let (s, c) = crate::heist::sin_cos(flight_hdg_rad);
    let fwd = Vec3::new(-s, c, 0.0);
    let right = Vec3::new(c, s, 0.0);
    // v0.9.4: Spawn visibly beside & slightly ahead of the player (`72 m` lateral right + `38 m`
    // forward, ~81 m total, always >= 65 m clearance) so the diversion gunship flies right into view
    // beside you instead of spawning far behind, while staying safely clear of rotor collision!
    let safe_fallback = Vec3::new(
        me_pos.x + right.x * 72.0 + fwd.x * 38.0,
        me_pos.y + right.y * 72.0 + fwd.y * 38.0,
        me_pos.z + 24.0,
    );
    if let Some(pol_pos) = police_chopper_pos {
        let mut sp = Vec3::new(
            pol_pos.x + right.x * 42.0 + fwd.x * 26.0,
            pol_pos.y + right.y * 42.0 + fwd.y * 26.0,
            (pol_pos.z + 12.0).max(me_pos.z + 20.0),
        );
        if sp.distance(me_pos) < 65.0 {
            sp = safe_fallback;
        }
        (sp, flight_hdg_rad, pol_pos)
    } else {
        (safe_fallback, flight_hdg_rad, Vec3::new(safe_fallback.x, safe_fallback.y, me_pos.z))
    }
}

/// v1.0.0-beta.2: Smooth heading turn step (radians, wrapped into `[-PI, PI]`) so Jet Diversion
/// P-996 LAZERs bank smoothly through turns instead of snapping 180° in a single frame!
pub(crate) fn smooth_jet_heading_step(cur_hdg: f32, target_hdg: f32, max_turn_rad: f32) -> f32 {
    let mut diff = target_hdg - cur_hdg;
    while diff > core::f32::consts::PI {
        diff -= core::f32::consts::TAU;
    }
    while diff < -core::f32::consts::PI {
        diff += core::f32::consts::TAU;
    }
    cur_hdg + diff.clamp(-max_turn_rad, max_turn_rad)
}

/// Forward launch velocity vector matching `spawn_hdg_rad` + upward lift so rotors catch at cruise speed!
pub(crate) fn diversion_heli_launch_velocity(spawn_hdg_rad: f32, forward_mps: f32) -> Vec3 {
    let (s, c) = crate::heist::sin_cos(spawn_hdg_rad);
    Vec3::new(-s * forward_mps, c * forward_mps, 2.5)
}

pub(crate) fn action_launch_diversion(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    mode: DiversionMode,
) -> Result<()> {
    let me = g.player()?;
    let me_pos = me.position()?;
    let me_hdg = me.heading().unwrap_or(0.0);
    let wanted = me.wanted_level().unwrap_or(0);
    let now = g.now_ms();

    // 1. Validate rules BEFORE burning daily charge or locking soldiers!
    {
        let st = state.borrow();
        if mode == DiversionMode::Jet && !crate::skyfall::has_jet_crew(&st) {
            drop(st);
            return cs_notify(
                g,
                "No Jet-Trained pilots yet! Have Viktor (Soviet Connection) train your soldiers in Operation Skyfall first.",
            );
        }
        if mode == DiversionMode::SemiBlockade && !empire::owns_semi_truck(&st) {
            drop(st);
            return cs_notify(
                g,
                "Buy the Heavy Semi Truck in your Syndicate Garage first to unlock Twin Semi-Truck Blockades!",
            );
        }
        if let Err(blocked) = check_diversion_eligibility(
            st.diversion.is_some(),
            wanted,
            st.clock.minutes,
            st.diversion_last_day,
            st.available_soldier_count(),
        ) {
            viper::log!(
                "crime-syndicate: diversion {:?} refused: {:?} (wanted={} max_w={} avail={} day={} last={:?})",
                mode,
                blocked,
                wanted,
                g.max_wanted_level(),
                st.available_soldier_count(),
                st.clock.minutes / specialists::GAME_DAY_MIN,
                st.diversion_last_day
            );
            drop(st);
            return cs_notify(g, &blocked.message());
        }
    }

    // 2. Pick vehicle model + verified spawn position BEFORE burning daily charge!
    let mut semi_b_pos = Vec3::ZERO;
    let mut switch_model: Option<Model> = None;
    let mut switch_pos = Vec3::ZERO;
    let mut semi_fwd = Vec3::new(0.0, 1.0, 0.0);
    let (model, veh_label, spawn_pos, spawn_heading, pin_pos) = match mode {
        DiversionMode::Aircraft => {
            // v0.9.4: Prefer 4-seat tactical gunships (`Buzzard`, `Maverick`, `SuperVolito`) with
            // real rear side-door gunner seats so 2 armed gunners lean out and fire MGs & rockets!
            let Some((m, lbl)) = resolve_catalog_model(g, DIVERSION_NORMAL_HELI_MODELS)
                .or_else(|| resolve_catalog_model(g, DIVERSION_SEA_HELI_MODELS))
            else {
                return cs_notify(g, "No diversion helicopter model available in catalog.");
            };
            let heli_kind = if is_sea_heli_model_name(&lbl) {
                DiversionHeliKind::SeaSparrow
            } else {
                DiversionHeliKind::NormalTactical
            };
            // v0.7.1: Use the player's actual vehicle/ped flight heading (in RADIANS!) and spawn
            // slightly ahead & abeam facing the EXACT same direction so the chopper intercepts
            // alongside pursuing police units instead of facing backwards and getting left behind!
            let flight_hdg = me
                .vehicle()
                .ok()
                .flatten()
                .and_then(|v| v.heading().ok())
                .unwrap_or(me_hdg);
            let pol_pos = find_nearest_police_chopper(g, me_pos, 260.0).map(|(_, p, _, _)| p);
            let (mut sp, hdg, pin) = diversion_heli_intercept_pose(me_pos, flight_hdg, pol_pos);
            let gz = engine::ground_z(Vec3::new(sp.x, sp.y, sp.z + 100.0)).unwrap_or(me_pos.z);
            sp.z = sp.z.max(gz + 42.0);
            (m, format!("{} ({})", heli_kind.label(), lbl), sp, hdg, pin)
        }
        DiversionMode::Car => {
            let Some((m, lbl)) = resolve_catalog_model(g, DIVERSION_CAR_MODELS) else {
                return cs_notify(g, "No diversion car model available in catalog.");
            };
            // v0.8.0: `heading()` is ALREADY in radians! Spawn 30 m directly BEHIND the player on
            // the SAME lane facing the SAME travel direction so the diversion car visibly roars up
            // behind you at pursuit speed and engages the pursuing police cruisers head-on!
            let travel_hdg = me
                .vehicle()
                .ok()
                .flatten()
                .and_then(|v| v.heading().ok())
                .unwrap_or(me_hdg);
            let (s, c) = crate::heist::sin_cos(travel_hdg);
            // Forward vector in RAGE world space is (-sin(h), cos(h)); behind is (+sin(h), -cos(h)).
            let cand = Vec3::new(me_pos.x + s * 30.0, me_pos.y - c * 30.0, me_pos.z);
            let sp = match natives::road_node_near(g, cand) {
                Some((n, _)) if n.distance(cand) <= 14.0 => n,
                _ => {
                    let gz = crate::resolve_ground_z(g, cand.x, cand.y, me_pos.z + 6.0);
                    Vec3::new(cand.x, cand.y, gz)
                }
            };
            (m, lbl, Vec3::new(sp.x, sp.y, sp.z + 0.45), travel_hdg, sp)
        }
        DiversionMode::Boat => {
            let travel_hdg = me
                .vehicle()
                .ok()
                .flatten()
                .and_then(|v| v.heading().ok())
                .unwrap_or(me_hdg);
            let Some(water_pos) = find_diversion_water_spot(g, me_pos, travel_hdg) else {
                return cs_notify(
                    g,
                    "No open water nearby for a Boat Diversion — switch to Car or Aircraft! (Daily charge preserved.)",
                );
            };
            let Some((m, lbl)) = resolve_catalog_model(g, DIVERSION_BOAT_MODELS) else {
                return cs_notify(g, "No diversion speedboat model available in catalog.");
            };
            (m, lbl, water_pos, travel_hdg, water_pos)
        }
        DiversionMode::Jet => {
            let Some((m, lbl)) = resolve_catalog_model(g, crate::heist::LAZER_MODELS) else {
                return cs_notify(g, "P-996 LAZER fighter model unavailable in catalog.");
            };
            let flight_hdg = me
                .vehicle()
                .ok()
                .flatten()
                .and_then(|v| v.heading().ok())
                .unwrap_or(me_hdg);
            let pol_pos = find_nearest_police_chopper(g, me_pos, 320.0).map(|(_, p, _, _)| p);
            let (mut sp, hdg, pin) = diversion_heli_intercept_pose(me_pos, flight_hdg, pol_pos);
            let gz = engine::ground_z(Vec3::new(sp.x, sp.y, sp.z.max(0.0) + 120.0))
                .or_else(|| engine::terrain_height(sp.x, sp.y))
                .unwrap_or(10.0)
                .max(0.0);
            sp.z = sp.z.max(gz + 68.0).max(68.0);
            (m, format!("Jet Crew ({lbl})"), sp, hdg, pin)
        }
        DiversionMode::SemiBlockade => {
            let Some((m, lbl)) = resolve_catalog_model(g, DIVERSION_SEMI_MODELS) else {
                return cs_notify(g, "Semi truck model unavailable in catalog.");
            };
            let sw = resolve_catalog_model(g, DIVERSION_SWITCH_CAR_MODELS)
                .or_else(|| resolve_catalog_model(g, DIVERSION_CAR_MODELS));
            switch_model = sw.as_ref().map(|(sm, _)| *sm);
            let travel_hdg = me
                .vehicle()
                .ok()
                .flatten()
                .and_then(|v| v.heading().ok())
                .unwrap_or(me_hdg);
            let (_raw_a, _raw_b, _raw_sw, init_fwd) = semi_blockade_spawn_poses(me_pos, travel_hdg);
            // Probe multiple distances ahead along the travel vector for a real DRY road node (`z >= 1.0`)
            // so Keys bridges / curved highways never drop the semis into water!
            let mut best_mid: Option<(Vec3, f32)> = None;
            for dist in [175.0_f32, 140.0, 105.0, 75.0, 45.0] {
                let probe = Vec3::new(
                    me_pos.x + init_fwd.x * dist,
                    me_pos.y + init_fwd.y * dist,
                    me_pos.z,
                );
                if let Some((n, h)) = natives::road_node_near(g, probe) {
                    if n.z >= 1.0 && n.distance(probe) <= 65.0 && n.distance(me_pos) >= 35.0 {
                        best_mid = Some((n, h));
                        break;
                    }
                }
            }
            let (mid_road, road_hdg) = best_mid.unwrap_or_else(|| {
                let fallback = Vec3::new(
                    me_pos.x + init_fwd.x * 75.0,
                    me_pos.y + init_fwd.y * 75.0,
                    me_pos.z,
                );
                let gz = crate::resolve_ground_z(g, fallback.x, fallback.y, me_pos.z + 10.0)
                    .max(me_pos.z.max(1.5));
                (Vec3::new(fallback.x, fallback.y, gz), travel_hdg)
            });
            let (rs, rc) = crate::heist::sin_cos(road_hdg);
            let use_hdg = if (-rs * init_fwd.x + rc * init_fwd.y) >= 0.0 {
                road_hdg
            } else {
                travel_hdg
            };
            let (us, uc) = crate::heist::sin_cos(use_hdg);
            semi_fwd = Vec3::new(-us, uc, 0.0);
            let right = Vec3::new(uc, us, 0.0);
            let sp_a_xy = Vec3::new(mid_road.x - right.x * 4.0, mid_road.y - right.y * 4.0, mid_road.z);
            let sp_b_xy = Vec3::new(mid_road.x + right.x * 4.0, mid_road.y + right.y * 4.0, mid_road.z);
            let gz_a = crate::resolve_ground_z(g, sp_a_xy.x, sp_a_xy.y, mid_road.z + 8.0);
            let gz_b = crate::resolve_ground_z(g, sp_b_xy.x, sp_b_xy.y, mid_road.z + 8.0);
            // Clamp to road deck elevation if a shoulder probe falls below a bridge/causeway.
            let za = if gz_a < mid_road.z - 2.5 { mid_road.z } else { gz_a };
            let zb = if gz_b < mid_road.z - 2.5 { mid_road.z } else { gz_b };
            let sp_a = Vec3::new(sp_a_xy.x, sp_a_xy.y, za + 0.5);
            semi_b_pos = Vec3::new(sp_b_xy.x, sp_b_xy.y, zb + 0.5);

            // Probe ahead of the blockade for a dry road node for the 3rd soldier's Switch Car!
            let mut best_sw: Option<Vec3> = None;
            for dist in [145.0_f32, 110.0, 80.0, 55.0] {
                let probe = Vec3::new(
                    mid_road.x + semi_fwd.x * dist,
                    mid_road.y + semi_fwd.y * dist,
                    mid_road.z,
                );
                if let Some((n, _)) = natives::road_node_near(g, probe) {
                    if n.z >= 1.0 && n.distance(probe) <= 70.0 && n.distance(mid_road) >= 35.0 {
                        best_sw = Some(n);
                        break;
                    }
                }
            }
            let sw_road = best_sw.unwrap_or_else(|| {
                let raw_sw = Vec3::new(
                    mid_road.x + semi_fwd.x * 90.0,
                    mid_road.y + semi_fwd.y * 90.0,
                    mid_road.z,
                );
                let gz = crate::resolve_ground_z(g, raw_sw.x, raw_sw.y, mid_road.z + 10.0);
                let z = if gz < mid_road.z - 2.5 { mid_road.z } else { gz };
                Vec3::new(raw_sw.x, raw_sw.y, z)
            });
            switch_pos = Vec3::new(sw_road.x, sw_road.y, sw_road.z + 0.5);
            (m, format!("2x {lbl} + Switch Car"), sp_a, use_hdg, mid_road)
        }
    };

    // 3. Commit 3 available soldiers + record daily cooldown + request models!
    let (soldier_ids, soldier_names, ped_models, msg) = {
        let mut st = state.borrow_mut();
        let mut idxs: Vec<usize> = st
            .soldiers
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.status, SoldierStatus::Available))
            .map(|(i, _)| i)
            .collect();
        // Best combat soldiers lead the diversion!
        idxs.sort_by(|&a, &b| {
            st.soldiers[b]
                .elite
                .cmp(&st.soldiers[a].elite)
                .then_with(|| st.soldiers[b].combat.cmp(&st.soldiers[a].combat))
        });
        let chosen: Vec<usize> = idxs.into_iter().take(DIVERSION_CREW_REQUIRED).collect();
        let return_at_min = st.clock.minutes + 15;
        let mut s_ids = Vec::with_capacity(chosen.len());
        let mut s_names = Vec::with_capacity(chosen.len());
        let mut p_models = Vec::with_capacity(chosen.len());
        for (slot, &i) in chosen.iter().enumerate() {
            let s = &mut st.soldiers[i];
            s.status = SoldierStatus::OnMission { return_at_min };
            s_ids.push(s.id);
            s_names.push(s.codename.clone());
            let mh = if s.model_hash != 0 {
                s.model_hash
            } else {
                gang_model_hash(mix64(now ^ ((s.id as u64) << 17) ^ (slot as u64)))
            };
            p_models.push(Model::from_hash(mh));
        }
        let cur_day = st.clock.minutes / specialists::GAME_DAY_MIN;
        st.diversion_last_day = Some(cur_day);

        let _ = g.request_model(model);
        if let Some(sm) = switch_model {
            let _ = g.request_model(sm);
        }
        for &pm in &p_models {
            let _ = g.request_model(pm);
        }

        let crew_list = s_names.join(", ");
        let log_line = format!(
            "[DIVERSION] {} ({}) deployed with {} — pinning {}* cops!",
            mode.label(),
            veh_label,
            crew_list,
            wanted
        );
        st.push_log(log_line);

        st.diversion = Some(DiversionRuntime {
            mode,
            veh_label: veh_label.clone(),
            model,
            ped_models: p_models.clone(),
            soldier_ids: s_ids.clone(),
            soldier_names: s_names.clone(),
            vehicle: None,
            crew: Vec::new(),
            crew_seats: Vec::new(),
            blip: None,
            spawn_pos,
            spawn_heading,
            pin_pos,
            started_ms: now,
            spawned_ms: 0,
            settled_ms: 0,
            ends_ms: now + DIVERSION_DURATION_MS,
            spawned: false,
            settled: false,
            car_dismounted: false,
            last_order_ms: 0,
            last_volley_ms: 0,
            last_rpg_ms: 0,
            last_aggro_ms: 0,
            escaped_since_ms: None,
            wanted_pinned_applied: false,
            rpg_shots_fired: 0,
            bullet_shots_fired: 0,
            cops_distracted: 0,
            semi_b_pos,
            semi_b: None,
            switch_model,
            switch_pos,
            switch_car: None,
            switch_blip: None,
            semi_fwd,
            semi_stage: SemiBlockadeStage::ApproachGap,
            swerved_ms: 0,
        });
        save_store(g, &st);
        (
            s_ids,
            s_names,
            p_models,
            format!(
                "Diversion live ({} — {veh_label}): {crew_list} moving in to pin the cops! Pull away now!",
                mode.label()
            ),
        )
    };
    let _ = (soldier_ids, soldier_names, ped_models);
    // Suppress diversion-crime wanted escalation & anchor search coord only while out of police LOS
    // (v0.8.0: NEVER clears wanted stars or turns on `police_ignore_player` — pure physical distraction!).
    pin_player_wanted_at(g, &me, me_pos, pin_pos);
    if let Some(ref mut d) = state.borrow_mut().diversion {
        d.wanted_pinned_applied = true;
    }
    cs_notify(g, &msg)
}

/// Anchors the player's wanted search zone at `pin_pos` ONLY while the player has broken direct
/// police/helicopter line-of-sight AND pulled >= 140 m clear of the diversion firefight.
///
/// v0.9.4: NEVER calls `clear_wanted_level()`, `set_wanted_level()`, `set_police_ignore_player(true)`,
/// or blanket `set_wanted_ignore_crimes(true)` — the diversion chopper physically draws pursuing
/// police choppers & units off you so you escape naturally!
fn pin_player_wanted_at(g: &Game<'_>, me: &Ped<'_>, me_pos: Vec3, pin_pos: Vec3) {
    let has_los = crate::specialists::has_police_los(g, me, me_pos);
    if should_pin_diversion_search_zone(me_pos, pin_pos, has_los) {
        let _ = natives::pin_wanted_search_coord(g, me, pin_pos);
    }
}

/// Always restores normal police sighting & crime detection when the diversion ends or unloads.
fn restore_player_wanted_flags(g: &Game<'_>) {
    if let Ok(me) = g.player() {
        let _ = natives::set_police_ignore_player(g, &me, false);
        let _ = natives::set_wanted_ignore_crimes(g, &me, false);
    }
}

/// Equips a diversion gunner with Carbine Rifle and RPG Bazooka and sets aggressive combat attributes
/// against police while staying strictly companion/friendly to the player.
fn arm_diversion_soldier(g: &Game<'_>, p: &Ped<'_>, is_rpg_gunner: bool) {
    empire::make_friendly(g, p);
    natives::fighter(g, p);
    // Make sure this crew member's group hates COP & ARMY while remaining Companion with player!
    if let Some(grp) = natives::group_of(g, p) {
        let g_crew = RelationshipGroup::from_hash(grp);
        let cop = RelationshipGroup::from_hash(joaat("COP"));
        let army = RelationshipGroup::from_hash(joaat("ARMY"));
        let _ = g.set_relationship_both(g_crew, cop, Relationship::Hate);
        let _ = g.set_relationship_both(g_crew, army, Relationship::Hate);
    }
    let rifle = Weapon::from_hash(WEAPON_CARBINE_HASH);
    let _ = g.give_weapon(p, rifle, 400);
    if is_rpg_gunner {
        let rpg = Weapon::from_hash(WEAPON_RPG_HASH);
        let _ = g.give_weapon(p, rpg, 12);
        let _ = p.select_weapon(rpg);
    } else {
        let _ = p.select_weapon(rifle);
    }
}

/// v0.7.1: Pure forward-intercept target selector for an Aircraft Diversion helicopter.
/// Prevents the diversion chopper from EVER U-turning away or locking onto stale points behind
/// the pursuit:
/// 1. When a pursuing police helicopter `(tp, tp_vel)` is active, leads its flight path by 2.4 s
///    with a 24 m abeam offset on the side closer to `vp`, flying at `56 m/s` to pace & engage it.
/// 2. When no police chopper is in range yet and the player is moving (`>= 6 m/s` within 320 m),
///    flies FORWARD along the player's pursuit corridor (`54 m/s`) screening their flank/tail
///    instead of U-turning backwards toward distant ground cops!
/// 3. When stationary near a ground cop, flies a smooth forward gun-run pass ahead of `v_hdg`
///    (`42 m/s`); otherwise sweeps forward along `v_hdg` (`44 m/s`).
pub(crate) fn diversion_heli_pursuit_dest(
    vp: Vec3,
    v_hdg_rad: f32,
    me_pos: Vec3,
    me_vel: Vec3,
    police_heli: Option<(Vec3, Vec3)>,
    ground_cop: Option<Vec3>,
    gz_floor: f32,
) -> (Vec3, f32) {
    let (vs, vc) = crate::heist::sin_cos(v_hdg_rad);
    let v_fwd = Vec3::new(-vs, vc, 0.0);
    let v_right = Vec3::new(vc, vs, 0.0);

    if let Some((tp, tp_vel)) = police_heli {
        let lead = Vec3::new(tp.x + tp_vel.x * 2.4, tp.y + tp_vel.y * 2.4, tp.z);
        let spd_xy = sqrt_f32(tp_vel.x * tp_vel.x + tp_vel.y * tp_vel.y);
        let (rx, ry) = if spd_xy >= 2.0 {
            (tp_vel.y / spd_xy, -tp_vel.x / spd_xy)
        } else {
            (v_right.x, v_right.y)
        };
        let to_vp_x = vp.x - tp.x;
        let to_vp_y = vp.y - tp.y;
        let side = if to_vp_x * rx + to_vp_y * ry >= 0.0 { 1.0 } else { -1.0 };
        let alt = (tp.z + 3.0).max(gz_floor + 36.0);
        return (Vec3::new(lead.x + rx * side * 24.0, lead.y + ry * side * 24.0, alt), 56.0);
    }

    let me_spd_xy = sqrt_f32(me_vel.x * me_vel.x + me_vel.y * me_vel.y);
    if me_spd_xy >= 6.0 && vp.distance(me_pos) <= 320.0 {
        let fx = me_vel.x / me_spd_xy;
        let fy = me_vel.y / me_spd_xy;
        let rx = fy;
        let ry = -fx;
        let side = if (vp.x - me_pos.x) * rx + (vp.y - me_pos.y) * ry >= 0.0 { 1.0 } else { -1.0 };
        let alt = (me_pos.z + 8.0).max(gz_floor + 44.0).max(vp.z);
        return (
            Vec3::new(
                me_pos.x + fx * 90.0 + rx * side * 34.0,
                me_pos.y + fy * 90.0 + ry * side * 34.0,
                alt,
            ),
            54.0,
        );
    }

    if let Some(cp) = ground_cop {
        if cp.distance(vp) <= 180.0 {
            let alt = (gz_floor + 38.0).max(cp.z + 28.0);
            return (
                Vec3::new(cp.x + v_fwd.x * 28.0 + v_right.x * 28.0, cp.y + v_fwd.y * 28.0 + v_right.y * 28.0, alt),
                42.0,
            );
        }
    }

    let alt = (gz_floor + 44.0).max(vp.z);
    (Vec3::new(vp.x + v_fwd.x * 95.0, vp.y + v_fwd.y * 95.0, alt), 44.0)
}

/// v1.0.0-beta.15: Applies player-recorded `diversion_ai_profile.txt` combat telemetry overrides
/// (`preferred_standoff_m`, `preferred_alt_offset_m`, `preferred_speed_mps`, `orbit_side_bias`)
/// to an airborne diversion destination & speed (safe no-op when `params` is `None`).
pub(crate) fn apply_airborne_ai_profile(
    dest: Vec3,
    spd: f32,
    target_pos: Option<Vec3>,
    v_hdg_rad: f32,
    params: Option<crate::diversion_trainer::DiversionAiParams>,
) -> (Vec3, f32) {
    let Some(p) = params else { return (dest, spd) };
    let tuned_spd = p.preferred_speed_mps;
    let Some(tp) = target_pos else {
        return (dest, tuned_spd);
    };
    let (vs, vc) = crate::heist::sin_cos(v_hdg_rad);
    let right = Vec3::new(vc, vs, 0.0);
    let side = if p.orbit_side_bias >= 0.0 { 1.0 } else { -1.0 };
    let standoff = p.orbit_radius_m;
    let tuned_dest = Vec3::new(
        tp.x + right.x * side * standoff,
        tp.y + right.y * side * standoff,
        (tp.z + p.preferred_alt_offset_m).max(dest.z - 25.0),
    );
    (tuned_dest, tuned_spd)
}

/// Finds the best nearby police target `(ped_handle, target_pos, target_vel, is_chopper)`.
/// Searches around `player_pos` first for pursuing police helicopters (`360 m`), then ground cops near `origin`.
fn find_best_police_target(
    g: &Game<'_>,
    player_pos: Vec3,
    origin: Vec3,
    radius: f32,
) -> Option<(viper::ScriptHandle, Vec3, Vec3, bool)> {
    // Prefer an airborne police helicopter pursuing the player or near the diversion first!
    if let Some((_, pol_pos, pol_vel, pol_ped)) = find_nearest_police_chopper(g, player_pos, radius.max(360.0)) {
        return Some((pol_ped, pol_pos, pol_vel, true));
    }
    if let Some((_, pol_pos, pol_vel, pol_ped)) = find_nearest_police_chopper(g, origin, radius) {
        return Some((pol_ped, pol_pos, pol_vel, true));
    }
    let cop_grp = joaat("COP");
    let army_grp = joaat("ARMY");
    let mut best: Option<(f32, viper::ScriptHandle, Vec3)> = None;
    for p in g.peds_near(origin, radius) {
        if !is_ped_living(&p) {
            continue;
        }
        let is_cop = natives::group_of(g, &p).is_some_and(|grp| grp == cop_grp || grp == army_grp);
        if !is_cop {
            continue;
        }
        let Ok(pp) = p.position() else { continue };
        let d = pp.distance(origin);
        if best.as_ref().is_none_or(|b| d < b.0) {
            if let Ok(ph) = p.handle() {
                best = Some((d, ph, pp));
            }
        }
    }
    best.map(|(_, ph, pp)| (ph, pp, Vec3::ZERO, false))
}

/// Per-tick driver for an active Crew Diversion scene (call from the main 1 s timer + fast tick).
pub(crate) fn tick_diversion(g: &Game<'_>, st: &mut ModState, now: u64) {
    if st.diversion.is_none() {
        return;
    }
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let me_addr = me.address();
    let wanted = me.wanted_level().unwrap_or(0);

    // 1A. Stage 1 (Tick 0): spawn the vehicle once models are loaded and freeze Aircraft in mid-air
    // so GTA VI finishes constructing its ECS seat & engine components before we start the engine
    // or seat the crew (calling put_in_vehicle / set_engine_on on Tick 0 fails silently in RAGE9!).
    let needs_spawn = st.diversion.as_ref().is_some_and(|d| !d.spawned);
    if needs_spawn {
        let (model, ped_models, spawn_pos, spawn_hdg, mode, waited_ms) = {
            let d = st.diversion.as_ref().unwrap();
            (d.model, d.ped_models.clone(), d.spawn_pos, d.spawn_heading, d.mode, now.saturating_sub(d.started_ms))
        };
        let veh_ready = g.is_model_loaded(model).unwrap_or(false);
        let peds_ready = ped_models.iter().all(|&m| g.is_model_loaded(m).unwrap_or(false));
        if !veh_ready && waited_ms < 5_000 {
            let _ = g.request_model(model);
            for &pm in &ped_models {
                let _ = g.request_model(pm);
            }
            return;
        }
        if !peds_ready && waited_ms < 4_000 {
            for &pm in &ped_models {
                let _ = g.request_model(pm);
            }
            return;
        }
        if !veh_ready {
            let _ = g.request_model(model);
            return;
        }
        match g.spawn_vehicle(model, spawn_pos, spawn_hdg) {
            Ok(v) => {
                let vh = v.handle().ok();
                empire::register_owned_vehicle(st, vh);
                // Freeze mid-air aircraft during the 1-tick ECS setup window so it never drops
                // with uninitialized engines/rotors before Stage 2 starts the engine & seats the pilot!
                if mode.is_airborne() {
                    if let Some(h) = vh {
                        let _ = natives::freeze_entity(g, h, true);
                    }
                    let _ = v.set_velocity(Vec3::ZERO);
                }
                // v0.8.1: For Twin Semi-Truck Blockade, ALSO spawn Semi #2 & Soldier #3's Switch Car!
                let mut semi_b_h = None;
                let mut sw_h = None;
                if mode == DiversionMode::SemiBlockade {
                    let (sb_pos, sw_m, sw_pos) = {
                        let d = st.diversion.as_ref().unwrap();
                        (d.semi_b_pos, d.switch_model, d.switch_pos)
                    };
                    if let Ok(vb) = g.spawn_vehicle(model, sb_pos, spawn_hdg) {
                        semi_b_h = vb.handle().ok();
                        empire::register_owned_vehicle(st, semi_b_h);
                    }
                    if let Some(sm) = sw_m {
                        let use_sm = if g.is_model_loaded(sm).unwrap_or(false) { sm } else { model };
                        if let Ok(swv) = g.spawn_vehicle(use_sm, sw_pos, spawn_hdg) {
                            sw_h = swv.handle().ok();
                            empire::register_owned_vehicle(st, sw_h);
                        }
                    }
                }
                if let Some(ref mut d) = st.diversion {
                    d.vehicle = vh;
                    d.semi_b = semi_b_h;
                    d.switch_car = sw_h;
                    d.spawned = true;
                    d.settled = false;
                    d.spawned_ms = now;
                }
                viper::log!(
                    "crime-syndicate: diversion {:?} vehicle spawned at ({:.0}, {:.0}, {:.1}), settling 1 tick before engine & crew",
                    mode,
                    spawn_pos.x,
                    spawn_pos.y,
                    spawn_pos.z
                );
                return;
            }
            Err(_) => {
                if waited_ms >= 8_000 {
                    finish_diversion(g, st, now, false, "Diversion vehicle failed to stream — crew stood down.");
                }
                return;
            }
        }
    }

    // 1B. Stage 2 (Tick 1, >= 250 ms after vehicle spawn): repair, paint, start engine immediately,
    // spawn & verify crew seated inside cabin, issue initial flight/drive task BEFORE unfreezing!
    let needs_settle = st.diversion.as_ref().is_some_and(|d| d.spawned && !d.settled);
    if needs_settle {
        let (veh_h, ped_models, spawn_hdg, mode, pin_pos, since_spawn_ms) = {
            let d = st.diversion.as_ref().unwrap();
            (
                d.vehicle,
                d.ped_models.clone(),
                d.spawn_heading,
                d.mode,
                d.pin_pos,
                now.saturating_sub(d.spawned_ms),
            )
        };
        if since_spawn_ms < 250 {
            return;
        }
        let Some(v) = veh_h.and_then(|h| g.vehicle_from_handle(h)) else {
            finish_diversion(g, st, now, false, "Diversion vehicle lost during setup — crew stood down.");
            return;
        };
        let v_pos = v.position().unwrap_or(me_pos);
        let _ = v.repair();
        empire::apply_owned_tracker_strip_quiet(g, &v);
        let _ = v.set_engine_on(true, true, false);
        empire::paint(st, &v);

        // Sea Sparrow is a 2-seat cockpit chopper (pilot + 1 gunner: Seat::Driver + Seat::Passenger(0)).
        // Some GTA VI aircraft report extra/non-cabin indices from GET_VEHICLE_MAX_PASSENGERS, so we
        // cap Sea Sparrow to 1 passenger AND verify `is_seat_free(s)` + post-seat membership so ZERO
        // peds can ever spawn outside an airborne helicopter!
        let veh_label_now = st.diversion.as_ref().map_or("", |d| d.veh_label.as_str());
        let is_sea_sparrow = is_sea_heli_model_name(veh_label_now);
        let raw_pass = (v.passenger_seats().unwrap_or(1) as usize).max(1);
        let max_pass = if mode == DiversionMode::Jet {
            0
        } else if is_sea_sparrow {
            1
        } else {
            raw_pass.min(3)
        };
        let mut crew_handles = Vec::new();
        let mut crew_seats = Vec::new();
        if mode == DiversionMode::SemiBlockade {
            // v0.8.1: Seat Soldier #0 in Semi #1 Driver, Soldier #1 in Semi #2 Driver,
            // Soldier #2 in Switch Car Passenger(0) (leaving Seat::Driver WIDE OPEN for Boss!).
            let (semi_b_h, sw_h, semi_fwd_v) = {
                let d = st.diversion.as_ref().unwrap();
                (d.semi_b, d.switch_car, d.semi_fwd)
            };
            let semi_b_opt = semi_b_h.and_then(|h| g.vehicle_from_handle(h));
            let sw_opt = sw_h.and_then(|h| g.vehicle_from_handle(h));
            if let Some(ref vb) = semi_b_opt {
                let _ = vb.repair();
                empire::apply_owned_tracker_strip_quiet(g, vb);
                let _ = vb.set_engine_on(true, true, false);
                empire::paint(st, vb);
            }
            if let Some(ref swv) = sw_opt {
                let _ = swv.repair();
                empire::apply_owned_tracker_strip_quiet(g, swv);
                let _ = natives::set_vehicle_doors_locked(g, swv, 1);
                let _ = swv.set_engine_on(true, true, false);
                empire::paint(st, swv);
            }
            for (i, &pm) in ped_models.iter().enumerate() {
                let use_pm = if g.is_model_loaded(pm).unwrap_or(false) {
                    pm
                } else if let Some(&loaded) = ped_models.iter().find(|&&m| g.is_model_loaded(m).unwrap_or(false)) {
                    loaded
                } else {
                    continue;
                };
                let (tgt_veh, tgt_seat): (Option<&viper::Vehicle<'_>>, Seat) = match i {
                    0 => (Some(&v), Seat::Driver),
                    1 => (semi_b_opt.as_ref(), Seat::Driver),
                    _ => (sw_opt.as_ref(), Seat::Passenger(0)),
                };
                let base_p = tgt_veh.and_then(|tv| tv.position().ok()).unwrap_or(v_pos);
                if let Ok(p) = g.spawn_ped(use_pm, base_p + Vec3::new(0.8, 0.4, 0.2), spawn_hdg) {
                    if let Some(tv) = tgt_veh {
                        let _ = p.put_in_vehicle(tv, tgt_seat);
                    }
                    arm_diversion_soldier(g, &p, i >= 2);
                    natives::keep_calm(g, &p);
                    natives::configure_driver(g, &p, 1.0, 0.85, 0.95);
                    empire::protect_driver_from_jack(&p, true);
                    if let Ok(ph) = p.handle() {
                        crew_handles.push(ph);
                        crew_seats.push((ph, tgt_seat));
                    }
                }
            }
            // Launch both semis cruising forward along the highway at ~21 m/s with a clean center gap!
            let cruise_spd = 21.0f32;
            let cruise_vel = Vec3::new(semi_fwd_v.x * cruise_spd, semi_fwd_v.y * cruise_spd, 0.0);
            let _ = v.set_heading(spawn_hdg);
            let _ = v.set_velocity(cruise_vel);
            if let Some(drv_a) = crew_handles.first().and_then(|&h| g.ped_from_handle(h)) {
                let ahead_a = Vec3::new(v_pos.x + semi_fwd_v.x * 260.0, v_pos.y + semi_fwd_v.y * 260.0, v_pos.z);
                let _ = natives::drive_on_roads_flags(g, &drv_a, &v, ahead_a, 24.0, 10.0, natives::ROAD_DRIVING_FAST);
            }
            if let Some(ref vb) = semi_b_opt {
                let vb_pos = vb.position().unwrap_or(v_pos);
                let _ = vb.set_heading(spawn_hdg);
                let _ = vb.set_velocity(cruise_vel);
                if let Some(drv_b) = crew_handles.get(1).and_then(|&h| g.ped_from_handle(h)) {
                    let ahead_b = Vec3::new(vb_pos.x + semi_fwd_v.x * 260.0, vb_pos.y + semi_fwd_v.y * 260.0, vb_pos.z);
                    let _ = natives::drive_on_roads_flags(g, &drv_b, vb, ahead_b, 24.0, 10.0, natives::ROAD_DRIVING_FAST);
                }
            }
            if let Some(ref swv) = sw_opt {
                if let Ok(sb) = g.add_blip_on_vehicle(BlipType::CAR, swv) {
                    let _ = g.set_blip_style(sb, BlipType::GREEN, true);
                    let _ = g.set_blip_name(sb, "Switch Car (Getaway)");
                    if let Some(ref mut d) = st.diversion {
                        d.switch_blip = Some(sb);
                    }
                }
            }
        } else {
        let gunner_seats = if mode == DiversionMode::Aircraft {
            diversion_gunner_seats(max_pass)
        } else {
            Vec::new()
        };
        for (i, &pm) in ped_models.iter().enumerate() {
            let use_pm = if g.is_model_loaded(pm).unwrap_or(false) {
                pm
            } else if let Some(&loaded) = ped_models.iter().find(|&&m| g.is_model_loaded(m).unwrap_or(false)) {
                loaded
            } else {
                continue;
            };
            let seat = if i == 0 {
                Some(Seat::Driver)
            } else if mode == DiversionMode::Aircraft {
                gunner_seats.get(i - 1).copied()
            } else if i - 1 < max_pass {
                Some(Seat::Passenger((i - 1) as u8))
            } else {
                None
            };
            // For airborne aircraft, never spawn extra peds outside the cockpit/cabin!
            if mode.is_airborne() {
                let Some(s) = seat else { continue; };
                if !v.is_seat_free(s).unwrap_or(i <= 2) {
                    continue;
                }
            }
            let off = Vec3::new(v_pos.x + (i as f32) * 0.6, v_pos.y + 0.6, v_pos.z);
            if let Ok(p) = g.spawn_ped(use_pm, off, spawn_hdg) {
                let mut seated_ok = true;
                if let Some(s) = seat {
                    let _ = p.put_in_vehicle(&v, s);
                    if p.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
                        let _ = p.put_in_vehicle(&v, s);
                    }
                    seated_ok = p.vehicle().ok().flatten().map(|x| x.address()) == Some(v.address());
                }
                if mode.is_airborne() && !seated_ok {
                    // Never leave an unseated ped dangling in mid-air outside an aircraft!
                    let _ = p.delete();
                    continue;
                }
                arm_diversion_soldier(g, &p, i >= 2);
                if i == 0 {
                    natives::keep_calm(g, &p);
                    natives::configure_driver(g, &p, 1.0, 1.0, 1.0);
                    empire::protect_driver_from_jack(&p, true);
                } else if mode.is_airborne() {
                    // v0.9.4: Real GTA V / FiveM helicopter side-door gunner setup!
                    // Enable `BF_CanUseVehicles (1)`, `BF_CanDoDrivebys (2)`, `BF_AlwaysFight (46)`,
                    // and disable `BF_CanLeaveVehicle (3)` so side-door gunners lean out and fire
                    // machine guns & rockets at police choppers without ever bailing out mid-air!
                    let _ = p.set_combat_attribute(1, true);
                    let _ = p.set_combat_attribute(2, true);
                    let _ = p.set_combat_attribute(3, false);
                    let _ = p.set_combat_attribute(5, true);
                    let _ = p.set_combat_attribute(46, true);
                    let _ = p.set_accuracy(75);
                    let w_hash = if i >= 2 { WEAPON_RPG_HASH } else { WEAPON_CARBINE_HASH };
                    let _ = natives::force_weapon_in_hand(g, &p, w_hash);
                    empire::protect_driver_from_jack(&p, true);
                }
                if let Ok(ph) = p.handle() {
                    crew_handles.push(ph);
                    if let Some(s) = seat {
                        crew_seats.push((ph, s));
                    }
                }
            }
        }
        }
        viper::log!(
            "crime-syndicate: diversion {:?} settled crew={} seats={} max_pass={}",
            mode,
            crew_handles.len(),
            crew_seats.len(),
            max_pass
        );

        // Issue active flight task BEFORE unfreezing an airborne aircraft, then unfreeze with
        // engine forced ON AND forward velocity aligned with `spawn_hdg` so it immediately keeps up!
        if mode.is_airborne() {
            let _ = v.set_engine_on(true, true, false);
            let launch_spd = if mode == DiversionMode::Jet { 68.0 } else { 24.0 };
            let launch_vel = diversion_heli_launch_velocity(spawn_hdg, launch_spd);
            if mode == DiversionMode::Aircraft {
                if let Some(&pilot_h) = crew_handles.first() {
                    if let Some(pilot) = g.ped_from_handle(pilot_h) {
                        let gz = engine::ground_z(Vec3::new(pin_pos.x, pin_pos.y, v_pos.z + 80.0))
                            .unwrap_or(v_pos.z - 40.0);
                        let (s, c) = crate::heist::sin_cos(spawn_hdg);
                        let init_air = Vec3::new(
                            v_pos.x - s * 110.0,
                            v_pos.y + c * 110.0,
                            (gz + 44.0).max(v_pos.z),
                        );
                        let _ = natives::heli_fly_intercept(g, &pilot, &v, init_air, 54.0, 22);
                    }
                }
            }
            if let Some(h) = veh_h {
                let _ = natives::freeze_entity(g, h, false);
            }
            let _ = v.set_engine_on(true, true, false);
            let _ = v.set_velocity(launch_vel);
        } else if mode == DiversionMode::Car {
            // v0.8.0: Launch diversion car down the SAME lane in the SAME travel direction at
            // pursuit speed so it visibly charges up behind the player and intercepts police cars!
            let (s, c) = crate::heist::sin_cos(spawn_hdg);
            let p_spd = me
                .vehicle()
                .ok()
                .flatten()
                .and_then(|pv| pv.velocity().ok())
                .map_or(0.0, |vv| sqrt_f32(vv.x * vv.x + vv.y * vv.y));
            let boost = (p_spd + 6.0).clamp(18.0, 42.0);
            let _ = v.set_heading(spawn_hdg);
            let _ = v.set_engine_on(true, true, false);
            let _ = v.set_velocity(Vec3::new(-s * boost, c * boost, 0.0));
            if let Some(&drv_h) = crew_handles.first() {
                if let Some(drv) = g.ped_from_handle(drv_h) {
                    natives::configure_driver(g, &drv, 1.0, 0.72, 0.95);
                    let drive_pt = Vec3::new(me_pos.x - s * 40.0, me_pos.y + c * 40.0, me_pos.z);
                    let _ = natives::drive_on_roads_flags(
                        g,
                        &drv,
                        &v,
                        drive_pt,
                        48.0,
                        8.0,
                        natives::ROAD_DRIVING_ESCAPE,
                    );
                }
            }
        } else if mode == DiversionMode::Boat {
            let (s, c) = crate::heist::sin_cos(spawn_hdg);
            let p_spd = me
                .vehicle()
                .ok()
                .flatten()
                .and_then(|pv| pv.velocity().ok())
                .map_or(0.0, |vv| sqrt_f32(vv.x * vv.x + vv.y * vv.y));
            let boost = (p_spd + 5.0).clamp(14.0, 28.0);
            let _ = v.set_heading(spawn_hdg);
            let _ = v.set_engine_on(true, true, false);
            let _ = v.set_velocity(Vec3::new(-s * boost, c * boost, 0.0));
            if let Some(&drv_h) = crew_handles.first() {
                if let Some(drv) = g.ped_from_handle(drv_h) {
                    let ahead = Vec3::new(v_pos.x - s * 80.0, v_pos.y + c * 80.0, v_pos.z);
                    let _ = natives::boat_to(g, &drv, &v, ahead, 28.0, 12.0);
                }
            }
        }

        let blip_kind = match mode {
            DiversionMode::Aircraft | DiversionMode::Jet => BlipType::OBJECTIVE,
            DiversionMode::Car | DiversionMode::SemiBlockade => BlipType::CAR,
            DiversionMode::Boat => BlipType::FRIENDLY,
        };
        let blip = g.add_blip_on_vehicle(blip_kind, &v).ok();
        if let Some(b) = blip {
            let _ = g.set_blip_style(b, BlipType::YELLOW, true);
            let _ = g.set_blip_name(b, "Crew Diversion");
        }
        if let Some(ref mut d) = st.diversion {
            d.crew = crew_handles;
            d.crew_seats = crew_seats;
            d.blip = blip;
            d.settled = true;
            d.settled_ms = now;
            d.last_order_ms = now;
        }
        // Let the lead soldier shout a radio/speech line!
        if st.speech {
            if let Some((first_h, first_name)) = st
                .diversion
                .as_ref()
                .and_then(|d| Some((*d.crew.first()?, d.soldier_names.first()?.clone())))
            {
                if let Some(p) = g.ped_from_handle(first_h) {
                    let line = match mode {
                        DiversionMode::Aircraft => "We're on the police chopper — get clear, boss!",
                        DiversionMode::Car => "Cutting off the cruisers now — floor it, boss!",
                        DiversionMode::Boat => "Drawing the harbor patrol onto us — go!",
                        DiversionMode::Jet => "Jet Crew on station — going supersonic across their radar, boss!",
                        DiversionMode::SemiBlockade => "Two semis rolling ahead with a gap for you, boss — pass us and we'll seal the highway! Fresh switch car up ahead!",
                    };
                    let on = st.speech;
                    talk::say_role(
                        g,
                        &mut st.talk,
                        on,
                        &p,
                        &first_name,
                        line,
                        talk::SpeakerRole::Crew,
                        Priority::High,
                        Mode::Auto,
                    );
                }
            }
        }
    }

    // 1C. Airborne Watchdog: while an Aircraft diversion is live, keep engine running and ensure
    // every living cabin crew member stays strapped inside the helicopter (never bailing out of a
    // 2-seat Sea Sparrow mid-air!), plus cushion initial 5 s rotor spool-up so it can NEVER plummet!
    {
        let (is_air, veh_h, settled_ms, seats) = {
            let d = st.diversion.as_ref().unwrap();
            (d.mode.is_airborne() && d.settled, d.vehicle, d.settled_ms, d.crew_seats.clone())
        };
        if is_air {
            if let Some(v) = veh_h.and_then(|h| g.vehicle_from_handle(h)) {
                let since_settle = now.saturating_sub(settled_ms);
                let _ = v.set_engine_on(true, true, false);
                for &(ph, seat) in &seats {
                    if let Some(p) = g.ped_from_handle(ph) {
                        if is_ped_living(&p)
                            && p.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address())
                        {
                            natives::keep_calm(g, &p);
                            let _ = p.put_in_vehicle(&v, seat);
                        }
                    }
                }
                if since_settle <= 5_000 {
                    if let Ok(vp) = v.position() {
                        let gz = engine::ground_z(Vec3::new(vp.x, vp.y, vp.z + 60.0)).unwrap_or(vp.z - 40.0);
                        let vel = v.velocity().unwrap_or(Vec3::ZERO);
                        if vp.z - gz < 22.0 || vel.z < -3.0 {
                            let _ = v.set_velocity(Vec3::new(vel.x, vel.y, vel.z.max(2.5)));
                            let _ = v.repair();
                        }
                    }
                }
            }
        }
    }

    // 2. Keep wanted search zone pinned at diversion scene & check natural escape / timeout!
    let (mode, veh_h, crew_hs, mut pin_pos, ends_ms, last_order_ms, last_volley_ms, last_rpg_ms, last_aggro_ms, car_dismounted) = {
        let d = st.diversion.as_ref().unwrap();
        (
            d.mode,
            d.vehicle,
            d.crew.clone(),
            d.pin_pos,
            d.ends_ms,
            d.last_order_ms,
            d.last_volley_ms,
            d.last_rpg_ms,
            d.last_aggro_ms,
            d.car_dismounted,
        )
    };

    // Update pin_pos to the live diversion vehicle's position (never the escaping player!).
    let veh_opt = veh_h.and_then(|h| g.vehicle_from_handle(h));
    if let Some(ref v) = veh_opt {
        if let Ok(vp) = v.position() {
            pin_pos = vp;
            if let Some(ref mut d) = st.diversion {
                d.pin_pos = vp;
            }
        }
    }

    // If wanted somehow escalates to 6 stars mid-diversion, the military response overwhelms it!
    if wanted > DIVERSION_MAX_WANTED {
        finish_diversion(
            g,
            st,
            now,
            false,
            "Six-star heat overwhelmed the diversion crew — they had to pull out!",
        );
        return;
    }

    // Continuously anchor search zone at the diversion firefight ONLY when police have no LOS on player.
    // v0.8.0: NEVER calls `clear_wanted_level()` or `set_police_ignore_player(true)` — player must
    // physically break away while the diversion chopper/crew engages pursuing police units!
    if wanted > 0 && wanted <= DIVERSION_MAX_WANTED {
        pin_player_wanted_at(g, &me, me_pos, pin_pos);
        if let Some(ref mut d) = st.diversion {
            d.wanted_pinned_applied = true;
        }
    }

    // Track whether the player pulled far away from the decoy firefight (informational only;
    // GTA VI's own native evasion drops wanted stars once the player breaks out of police sight!).
    let _pulled_away = {
        let d = st.diversion.as_mut().unwrap();
        diversion_escape_cleared(me_pos, pin_pos, wanted, &mut d.escaped_since_ms, now)
    };
    let settled_base_ms = st
        .diversion
        .as_ref()
        .map_or(now, |d| if d.settled_ms > 0 { d.settled_ms } else { d.started_ms });
    if wanted == 0 && now.saturating_sub(settled_base_ms) >= 6_000 {
        finish_diversion(
            g,
            st,
            now,
            true,
            "Heat cleared naturally — diversion squad is pulling out!",
        );
        return;
    }

    // Check living crew count and duration timeout.
    let living_crew: Vec<viper::ScriptHandle> = crew_hs
        .iter()
        .copied()
        .filter(|&h| g.ped_from_handle(h).is_some_and(|p| is_ped_living(&p)))
        .collect();
    if living_crew.is_empty() && now.saturating_sub(st.diversion.as_ref().unwrap().started_ms) >= 4_000 {
        finish_diversion(g, st, now, false, "Diversion crew went down — police are resuming pursuit!");
        return;
    }
    if now >= ends_ms {
        finish_diversion(
            g,
            st,
            now,
            true,
            "Diversion complete — crew drew the heat and extracted cleanly!",
        );
        return;
    }

    // Friendly-fire safety guard: never allow any diversion soldier to target the player!
    for &ch in &living_crew {
        if let Some(p) = g.ped_from_handle(ch) {
            if natives::in_combat(g, &p, Some(&me)) {
                let _ = natives::clear_tasks_in_seat(g, &p);
            }
        }
    }

    // 3. Drive/fly/steer the diversion vehicle visibly into action!
    let target = find_best_police_target(g, me_pos, pin_pos, 260.0);
    let order_cadence_ms = if mode == DiversionMode::SemiBlockade
        && st
            .diversion
            .as_ref()
            .is_some_and(|d| d.semi_stage == SemiBlockadeStage::ApproachGap)
    {
        250
    } else if mode.is_airborne() {
        1_000
    } else {
        2_500
    };
    if let (Some(ref v), Some(pilot_h)) = (&veh_opt, living_crew.first().copied()) {
        if now.saturating_sub(last_order_ms) >= order_cadence_ms {
            if let Some(pilot) = g.ped_from_handle(pilot_h) {
                let vp = v.position().unwrap_or(pin_pos);
                match mode {
                    DiversionMode::Aircraft => {
                        let v_hdg = v.heading().unwrap_or_else(|_| {
                            st.diversion.as_ref().map_or(0.0, |d| d.spawn_heading)
                        });
                        let me_vel = me
                            .vehicle()
                            .ok()
                            .flatten()
                            .and_then(|mv| mv.velocity().ok())
                            .or_else(|| me.velocity().ok())
                            .unwrap_or(Vec3::ZERO);
                        let pol_heli = target.and_then(|(_, tp, tvel, is_heli)| is_heli.then_some((tp, tvel)));
                        let gnd_cop = target.and_then(|(_, tp, _, is_heli)| (!is_heli).then_some(tp));
                        let probe_xy = pol_heli.map_or(me_pos, |(tp, _)| tp);
                        let gz = engine::ground_z(Vec3::new(probe_xy.x, probe_xy.y, probe_xy.z + 90.0))
                            .unwrap_or(vp.z - 40.0);
                        let (base_dest, base_spd) = diversion_heli_pursuit_dest(
                            vp, v_hdg, me_pos, me_vel, pol_heli, gnd_cop, gz,
                        );
                        let (dest, spd) = apply_airborne_ai_profile(
                            base_dest,
                            base_spd,
                            target.map(|(_, tp, _, _)| tp),
                            v_hdg,
                            st.diversion_ai.chopper,
                        );
                        let _ = natives::heli_fly_intercept(g, &pilot, v, dest, spd, 20);
                    }
                    DiversionMode::Car => {
                        let car_ai = st.diversion_ai.car;
                        let engage_dist = car_ai.map_or(38.0, |p| p.preferred_standoff_m.clamp(16.0, 55.0));
                        let drive_spd = car_ai.map_or(36.0, |p| p.preferred_speed_mps);
                        let elapsed = now.saturating_sub(st.diversion.as_ref().unwrap().started_ms);
                        let near_cop = target.is_some_and(|(_, tp, _, _)| tp.distance(vp) <= engage_dist);
                        if !car_dismounted && (near_cop || elapsed >= 7_000) {
                            // Screech into a roadside firefight: gunners jump out and engage cops!
                            let _ = v.set_velocity(Vec3::ZERO);
                            for &gh in living_crew.iter().skip(1) {
                                if let Some(gp) = g.ped_from_handle(gh) {
                                    let _ = gp.leave_vehicle(v);
                                    if let Some((cop_h, _, _, _)) = target {
                                        if let Some(cop) = g.ped_from_handle(cop_h) {
                                            let _ = gp.fight(&cop);
                                        }
                                    }
                                }
                            }
                            if let Some(ref mut d) = st.diversion {
                                d.car_dismounted = true;
                            }
                        } else if !car_dismounted {
                            let dest = target.map_or(pin_pos, |(_, tp, _, _)| tp);
                            let _ = natives::drive_on_roads_flags(
                                g,
                                &pilot,
                                v,
                                dest,
                                drive_spd,
                                12.0,
                                natives::ROAD_DRIVING_ESCAPE,
                            );
                        }
                    }
                    DiversionMode::Boat => {
                        let boat_ai = st.diversion_ai.boat;
                        let orbit_dir = boat_ai.map_or(1.0, |p| if p.orbit_side_bias < 0.0 { -1.0 } else { 1.0 });
                        let orbit_r = boat_ai.map_or(35.0, |p| p.orbit_radius_m);
                        let boat_spd = boat_ai.map_or(22.0, |p| p.preferred_speed_mps);
                        let (sn, cs) = crate::heist::sin_cos(((now / 3_000) as f32) * orbit_dir);
                        let base = target.map_or(pin_pos, |(_, tp, _, _)| tp);
                        let dest = Vec3::new(base.x + cs * orbit_r, base.y + sn * orbit_r, pin_pos.z);
                        let _ = natives::boat_to(g, &pilot, v, dest, boat_spd, 12.0);
                    }
                    DiversionMode::Jet => {
                        // v0.8.0 / v1.0.0-beta.15: Jet Crew P-996 LAZER flies high-speed passes
                        // tuned by `diversion_ai_profile.txt` when recorded!
                        let jet_ai = st.diversion_ai.jet;
                        let v_hdg = v.heading().unwrap_or_else(|_| {
                            st.diversion.as_ref().map_or(0.0, |d| d.spawn_heading)
                        });
                        let me_vel = me
                            .vehicle()
                            .ok()
                            .flatten()
                            .and_then(|mv| mv.velocity().ok())
                            .or_else(|| me.velocity().ok())
                            .unwrap_or(Vec3::ZERO);
                        let pol_heli = target.and_then(|(_, tp, tvel, is_heli)| is_heli.then_some((tp, tvel)));
                        let gnd_cop = target.and_then(|(_, tp, _, is_heli)| (!is_heli).then_some(tp));
                        let probe_xy = pol_heli.map_or(me_pos, |(tp, _)| tp);
                        let gz = engine::ground_z(Vec3::new(probe_xy.x, probe_xy.y, probe_xy.z + 120.0))
                            .unwrap_or(vp.z - 60.0);
                        let (base_dest, _) = diversion_heli_pursuit_dest(
                            vp, v_hdg, me_pos, me_vel, pol_heli, gnd_cop, gz + 25.0,
                        );
                        let (dest, jet_spd) = apply_airborne_ai_profile(
                            base_dest,
                            72.0,
                            target.map(|(_, tp, _, _)| tp),
                            v_hdg,
                            jet_ai,
                        );
                        let dz = (dest.z - vp.z).clamp(-12.0, 14.0);
                        let target_hdg = crate::heading_toward(vp, dest);
                        let max_turn = jet_ai.map_or(0.35, |p| p.evade_break_rate.clamp(0.25, 0.75));
                        let new_hdg = smooth_jet_heading_step(v_hdg, target_hdg, max_turn);
                        let (sn, cs) = crate::heist::sin_cos(new_hdg);
                        let _ = v.set_heading(new_hdg);
                        let _ = v.set_engine_on(true, true, false);
                        let _ = v.set_velocity(Vec3::new(-sn * jet_spd, cs * jet_spd, dz * 0.5));
                    }
                    DiversionMode::SemiBlockade => {
                        // v0.8.1: Check pass-through -> slam BOTH semis sideways across the highway
                        // to form a solid physical two-truck wall blocking pursuing cruisers!
                        let (semi_stage, semi_b_h, semi_fwd, base_hdg, sw_h) = {
                            let d = st.diversion.as_ref().unwrap();
                            (d.semi_stage, d.semi_b, d.semi_fwd, d.spawn_heading, d.switch_car)
                        };
                        let semi_b_opt = semi_b_h.and_then(|h| g.vehicle_from_handle(h));
                        let semi_mid = if let Some(ref vb) = semi_b_opt {
                            let bp = vb.position().unwrap_or(vp);
                            Vec3::new((vp.x + bp.x) * 0.5, (vp.y + bp.y) * 0.5, (vp.z + bp.z) * 0.5)
                        } else {
                            vp
                        };
                        match semi_stage {
                            SemiBlockadeStage::ApproachGap => {
                                let passed = has_player_passed_semis(me_pos, semi_mid, semi_fwd);
                                if passed {
                                    let (ha, hb) = semi_blockade_swerve_headings(base_hdg);
                                    let _ = natives::clear_tasks_in_seat(g, &pilot);
                                    let _ = v.set_heading(ha);
                                    let _ = natives::vehicle_temp_action(g, &pilot, v, 27, 4_000);
                                    let _ = v.set_velocity(Vec3::ZERO);
                                    if let Some(ref vb) = semi_b_opt {
                                        let _ = vb.set_heading(hb);
                                        if let Some(&drv_b_h) = living_crew.get(1) {
                                            if let Some(drv_b) = g.ped_from_handle(drv_b_h) {
                                                let _ = natives::clear_tasks_in_seat(g, &drv_b);
                                                let _ = natives::vehicle_temp_action(g, &drv_b, vb, 27, 4_000);
                                            }
                                        }
                                        let _ = vb.set_velocity(Vec3::ZERO);
                                    }
                                    if let Some(ref mut d) = st.diversion {
                                        d.semi_stage = SemiBlockadeStage::BlockadeLocked;
                                        d.swerved_ms = now;
                                        d.pin_pos = semi_mid;
                                    }
                                    let _ = cs_notify(
                                        g,
                                        "Semis slammed sideways — highway sealed! Pull up to your green-blipped Switch Car ahead!",
                                    );
                                    viper::log!(
                                        "crime-syndicate: SemiBlockade swerved sideways at ({:.0}, {:.0}) sealing road behind boss",
                                        semi_mid.x,
                                        semi_mid.y
                                    );
                                } else {
                                    // Keep both semis cruising ahead with a clean center pass gap!
                                    let ahead = Vec3::new(vp.x + semi_fwd.x * 220.0, vp.y + semi_fwd.y * 220.0, vp.z);
                                    let _ = natives::drive_on_roads_flags(g, &pilot, v, ahead, 22.0, 10.0, natives::ROAD_DRIVING_FAST);
                                    if let Some(ref vb) = semi_b_opt {
                                        if let Some(&drv_b_h) = living_crew.get(1) {
                                            if let Some(drv_b) = g.ped_from_handle(drv_b_h) {
                                                let bp = vb.position().unwrap_or(vp);
                                                let ahead_b = Vec3::new(bp.x + semi_fwd.x * 220.0, bp.y + semi_fwd.y * 220.0, bp.z);
                                                let _ = natives::drive_on_roads_flags(g, &drv_b, vb, ahead_b, 22.0, 10.0, natives::ROAD_DRIVING_FAST);
                                            }
                                        }
                                    }
                                }
                            }
                            SemiBlockadeStage::BlockadeLocked | SemiBlockadeStage::BossSwitched => {
                                // Keep both semis planted sideways as a solid roadblock!
                                let _ = natives::vehicle_temp_action(g, &pilot, v, 27, 2_500);
                                if v.speed().unwrap_or(0.0) > 1.2 {
                                    let _ = v.set_velocity(Vec3::ZERO);
                                }
                                if let Some(ref vb) = semi_b_opt {
                                    if let Some(&drv_b_h) = living_crew.get(1) {
                                        if let Some(drv_b) = g.ped_from_handle(drv_b_h) {
                                            let _ = natives::vehicle_temp_action(g, &drv_b, vb, 27, 2_500);
                                        }
                                    }
                                    if vb.speed().unwrap_or(0.0) > 1.2 {
                                        let _ = vb.set_velocity(Vec3::ZERO);
                                    }
                                }
                                // Detect when Boss hops into the fresh getaway Switch Car!
                                if semi_stage == SemiBlockadeStage::BlockadeLocked {
                                    if let Some(swv) = sw_h.and_then(|h| g.vehicle_from_handle(h)) {
                                        let boss_in_sw = me
                                            .vehicle()
                                            .ok()
                                            .flatten()
                                            .is_some_and(|mv| mv.address() == swv.address());
                                        if boss_in_sw {
                                            if let Some(ref mut d) = st.diversion {
                                                d.semi_stage = SemiBlockadeStage::BossSwitched;
                                                if let Some(sb) = d.switch_blip.take() {
                                                    let _ = g.remove_blip(sb);
                                                }
                                            }
                                            let _ = cs_notify(
                                                g,
                                                "Clean switch car secured! Your semi blockade is holding the cops back — shake the search zone!",
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(ref mut d) = st.diversion {
                d.last_order_ms = now;
            }
        }
    }

    // 4. Visible Side-Door Gunner Fire & RPG / Homing Rocket Volleys from our crew at police units!
    let ignore_vh = veh_h.unwrap_or(viper::ScriptHandle::NONE);
    let gunners: Vec<viper::ScriptHandle> = if living_crew.len() > 1 {
        living_crew[1..].to_vec()
    } else {
        living_crew.clone()
    };
    let mut fired_volley_this_tick = false;
    let mut fired_rpg_this_tick = false;
    for (gidx, &gh) in gunners.iter().enumerate() {
        if let Some(gunner) = g.ped_from_handle(gh) {
            if let Ok(gp) = gunner.position() {
                let aim_to = if let Some((cop_h, tp, _, _)) = target {
                    if let Some(cop) = g.ped_from_handle(cop_h) {
                        // v0.9.4: Actively task helicopter side-door gunners to lean out & fire!
                        let _ = gunner.fight(&cop);
                        let _ = gunner.shoot_at_coord(tp, Some(2_000), 0xC6EE_6B4C, true);
                    }
                    tp
                } else {
                    // Dramatic diversion fire outward from the scene to draw attention even before patrol arrives!
                    let (sn, cs) = crate::heist::sin_cos(((now / 1_200) as f32) * 1.4 + (gidx as f32));
                    let out = Vec3::new(gp.x + cs * 45.0, gp.y + sn * 45.0, (gp.z - 6.0).max(2.0));
                    let _ = gunner.shoot_at_coord(out, Some(1_500), 0xC6EE_6B4C, true);
                    out
                };
                // Offset muzzle out the left/right side door & toward target so we never clip rotors/hull.
                let dir = Vec3::new(aim_to.x - gp.x, aim_to.y - gp.y, aim_to.z - gp.z);
                let len = sqrt_f32(dir.x * dir.x + dir.y * dir.y + dir.z * dir.z).max(1.0);
                let side_sign = if gidx % 2 == 0 { 1.0f32 } else { -1.0f32 };
                let from = Vec3::new(
                    gp.x + (dir.x / len) * 3.8 + (-dir.y / len) * side_sign * 1.6,
                    gp.y + (dir.y / len) * 3.8 + (dir.x / len) * side_sign * 1.6,
                    gp.z + (dir.z / len) * 3.8 + 0.3,
                );

                // Side-door rifle/MG burst every 0.95 s!
                if !fired_volley_this_tick && now.saturating_sub(last_volley_ms) >= 950 {
                    if natives::shoot_projectile(g, from, aim_to, 32, WEAPON_CARBINE_HASH, gh, ignore_vh) {
                        fired_volley_this_tick = true;
                        if let Some(ref mut d) = st.diversion {
                            d.last_volley_ms = now;
                            d.bullet_shots_fired = d.bullet_shots_fired.saturating_add(1);
                        }
                    }
                }
                // RPG / Rocket volley every 4.8 s (safely clear of the player > 28 m)!
                if !fired_rpg_this_tick && now.saturating_sub(last_rpg_ms) >= 4_800 && aim_to.distance(me_pos) >= 28.0 {
                    let fired = natives::shoot_projectile(g, from, aim_to, 185, WEAPON_RPG_HASH, gh, ignore_vh);
                    // Also fire a dramatic distraction blast near a police target if outside 35 m of player.
                    if target.is_some() && aim_to.distance(me_pos) >= 35.0 && aim_to.distance(gp) >= 18.0 {
                        let _ = g.add_explosion(aim_to, EXPLOSION_ROCKET, 0.75, true, false, 0.35);
                    }
                    if fired {
                        fired_rpg_this_tick = true;
                        if let Some(ref mut d) = st.diversion {
                            d.last_rpg_ms = now;
                            d.rpg_shots_fired = d.rpg_shots_fired.saturating_add(1);
                        }
                    }
                }
            }
        }
    }

    // 5. Redirect nearby police units & police helicopters onto our diversion crew (away from player)!
    if now.saturating_sub(last_aggro_ms) >= 2_500 {
        let cop_grp = joaat("COP");
        let army_grp = joaat("ARMY");
        let bait_ped = living_crew.first().and_then(|&h| g.ped_from_handle(h));
        let mut redirected = 0u32;
        if let Some(ref bait) = bait_ped {
            for p in g.peds_near(pin_pos, 190.0) {
                if p.address() == me_addr || !is_ped_living(&p) {
                    continue;
                }
                let is_cop = natives::group_of(g, &p).is_some_and(|grp| grp == cop_grp || grp == army_grp);
                if !is_cop {
                    continue;
                }
                // If this cop is flying a police helicopter, steer them right onto our diversion scene!
                if let Ok(Some(cv)) = p.vehicle() {
                    if let Ok(Some(drv)) = cv.driver() {
                        if drv.address() == p.address() {
                            let cp = cv.position().unwrap_or(pin_pos);
                            let gz = engine::ground_z(Vec3::new(cp.x, cp.y, cp.z + 5.0)).unwrap_or(0.0);
                            if cp.z - gz >= 10.0 {
                                let hover = Vec3::new(pin_pos.x, pin_pos.y, (pin_pos.z + 18.0).max(gz + 35.0));
                                let _ = natives::heli_fly_alt(g, &p, &cv, hover, 28.0, 18);
                                redirected += 1;
                                continue;
                            }
                        }
                    }
                }
                let _ = p.fight(bait);
                redirected += 1;
            }
        }
        if let Some(ref mut d) = st.diversion {
            d.last_aggro_ms = now;
            d.cops_distracted = d.cops_distracted.max(redirected);
        }
    }
}

/// Finishes an active diversion, restores wanted flags, releases soldiers back to Available,
/// increments syndicate operation stats & rep, and lets the crew extract cleanly!
pub(crate) fn finish_diversion(
    g: &Game<'_>,
    st: &mut ModState,
    now: u64,
    succeeded: bool,
    banner: &str,
) {
    restore_player_wanted_flags(g);
    let Some(d) = st.diversion.take() else { return };
    if let Some(b) = d.blip {
        let _ = g.remove_blip(b);
    }
    if let Some(sb) = d.switch_blip {
        let _ = g.remove_blip(sb);
    }
    if let Some(vh) = d.vehicle {
        let _ = natives::freeze_entity(g, vh, false);
    }
    // Extract crew & hand off vehicle cleanly (friendly-fire guard stays active for 120 s!).
    if let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) {
        if d.mode == DiversionMode::Aircraft {
            if let Some(pilot) = d.crew.first().and_then(|&h| g.ped_from_handle(h)) {
                if let Ok(vp) = v.position() {
                    let away = Vec3::new(vp.x + 600.0, vp.y + 600.0, vp.z + 140.0);
                    let _ = natives::heli_fly_alt(g, &pilot, &v, away, 42.0, 80);
                }
            }
        } else if d.mode == DiversionMode::Jet {
            let hdg = v.heading().unwrap_or(d.spawn_heading);
            let (s, c) = crate::heist::sin_cos(hdg);
            let _ = v.set_velocity(Vec3::new(-s * 75.0, c * 75.0, 14.0));
        }
    }
    for ch in &d.crew {
        st.recent_friendly_peds.push((*ch, now + 120_000));
    }
    // Release committed soldiers back to Available & credit the Operation!
    for sid in &d.soldier_ids {
        if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == *sid) {
            if matches!(s.status, SoldierStatus::OnMission { .. }) {
                s.status = SoldierStatus::Available;
            }
            if succeeded {
                s.missions_done = s.missions_done.saturating_add(1);
            }
        }
    }
    st.total_ops = st.total_ops.saturating_add(1);
    if succeeded {
        st.successful_ops = st.successful_ops.saturating_add(1);
        st.rep = st.rep.saturating_add(DIVERSION_REP_REWARD);
    }
    st.push_log(format!(
        "[DIVERSION] {} {} ({}, {} RPG / {} shots, {} cops drawn){}",
        d.mode.label(),
        if succeeded { "COMPLETE" } else { "ENDED" },
        d.veh_label,
        d.rpg_shots_fired,
        d.bullet_shots_fired,
        d.cops_distracted,
        if succeeded { format!(" +{DIVERSION_REP_REWARD} Rep") } else { String::new() }
    ));
    save_store(g, st);
    let _ = cs_notify(g, banner);
}

/// Unload / shutdown cleanup: guarantees police-ignore flags & blip are ALWAYS restored!
pub(crate) fn cleanup_diversion(g: &Game<'_>, st: &mut ModState) {
    restore_player_wanted_flags(g);
    if let Some(d) = st.diversion.take() {
        if let Some(vh) = d.vehicle {
            let _ = natives::freeze_entity(g, vh, false);
        }
        if let Some(b) = d.blip {
            let _ = g.remove_blip(b);
        }
        if let Some(sb) = d.switch_blip {
            let _ = g.remove_blip(sb);
        }
        for sid in &d.soldier_ids {
            if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == *sid) {
                if matches!(s.status, SoldierStatus::OnMission { .. }) {
                    s.status = SoldierStatus::Available;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eligibility_enforces_once_per_day_six_star_cap_and_three_soldiers() {
        let day5 = 5 * specialists::GAME_DAY_MIN + 360; // Day 5, 06:00

        // Not wanted -> refused
        assert_eq!(
            check_diversion_eligibility(false, 0, day5, None, 5),
            Err(DiversionBlocked::NotWanted)
        );
        // 6 stars -> refused (too massive!)
        assert_eq!(
            check_diversion_eligibility(false, 6, day5, None, 10),
            Err(DiversionBlocked::TooHotSixStars)
        );
        // 1..=5 stars with >= 3 crew -> allowed!
        for w in 1..=5 {
            assert_eq!(check_diversion_eligibility(false, w, day5, None, 3), Ok(()));
        }
        // Fewer than 3 idle soldiers -> refused
        assert_eq!(
            check_diversion_eligibility(false, 3, day5, None, 2),
            Err(DiversionBlocked::NotEnoughCrew { have: 2, need: 3 })
        );
        // Already used on Day 5 -> refused until Day 6 (~18h left)
        assert_eq!(
            check_diversion_eligibility(false, 2, day5, Some(5), 6),
            Err(DiversionBlocked::CooldownToday { hours_left: 18 })
        );
        // Next in-game day (Day 6) -> allowed again!
        assert_eq!(
            check_diversion_eligibility(false, 2, 6 * specialists::GAME_DAY_MIN, Some(5), 6),
            Ok(())
        );
        // Already active -> refused
        assert_eq!(
            check_diversion_eligibility(true, 2, day5, None, 6),
            Err(DiversionBlocked::AlreadyActive)
        );
    }

    #[test]
    fn opposite_helicopter_pairing_and_sea_heli_detection() {
        // Riding Sea Sparrow -> crew brings Normal Tactical Helicopter
        assert_eq!(choose_diversion_heli_kind(true), DiversionHeliKind::NormalTactical);
        assert!(DIVERSION_NORMAL_HELI_MODELS.contains(&"SuperVolito"));
        // Riding normal heli / car / boat / on foot -> crew brings Sea Sparrow
        assert_eq!(choose_diversion_heli_kind(false), DiversionHeliKind::SeaSparrow);
        assert_eq!(DIVERSION_SEA_HELI_MODELS[0], "Sea Sparrow");

        assert!(is_sea_heli_model_name("Sea Sparrow"));
        assert!(is_sea_heli_model_name("seasparrow"));
        assert!(!is_sea_heli_model_name("SuperVolito"));
        assert!(!is_sea_heli_model_name("Maverick"));
    }

    #[test]
    fn escape_zone_pinning_clears_after_holding_outside_radius() {
        let pin = Vec3::new(100.0, 200.0, 10.0);
        let mut since = None;
        // Close to pinned scene -> never clears
        assert!(!diversion_escape_cleared(Vec3::new(150.0, 220.0, 10.0), pin, 3, &mut since, 1_000));
        assert_eq!(since, None);
        // Pull > 220 m away -> starts escape timer
        assert!(!diversion_escape_cleared(Vec3::new(400.0, 200.0, 50.0), pin, 3, &mut since, 5_000));
        assert_eq!(since, Some(5_000));
        // Still holding at 17 s -> not cleared yet
        assert!(!diversion_escape_cleared(Vec3::new(450.0, 200.0, 50.0), pin, 3, &mut since, 22_000));
        // Held 18 s outside pinned search zone -> CLEARED!
        assert!(diversion_escape_cleared(Vec3::new(500.0, 200.0, 50.0), pin, 3, &mut since, 23_000));
        // 6 stars NEVER clears via diversion!
        let mut since6 = None;
        assert!(!diversion_escape_cleared(Vec3::new(900.0, 900.0, 50.0), pin, 6, &mut since6, 50_000));
    }

    #[test]
    fn diversion_day_encode_decode_roundtrip() {
        assert_eq!(encode_diversion_day(None), "-1");
        assert_eq!(decode_diversion_day("-1"), None);
        assert_eq!(encode_diversion_day(Some(0)), "0");
        assert_eq!(decode_diversion_day("0"), Some(0));
        assert_eq!(encode_diversion_day(Some(42)), "42");
        assert_eq!(decode_diversion_day("42"), Some(42));
    }

    #[test]
    fn diversion_heli_intercept_aligns_heading_and_forward_velocity() {
        // Heading 0 rad = North (+Y): forward is (0, +1), right is (+1, 0).
        let me = Vec3::new(100.0, 200.0, 30.0);
        let (sp, hdg, _) = diversion_heli_intercept_pose(me, 0.0, None);
        assert!((hdg - 0.0).abs() < 1e-4, "must face same flight heading");
        assert!(sp.y > me.y + 20.0, "must spawn ahead of player along +Y, got {}", sp.y);
        assert!(sp.x > me.x + 20.0, "must spawn abeam starboard along +X, got {}", sp.x);
        let vel = diversion_heli_launch_velocity(0.0, 24.0);
        assert!(vel.y > 20.0 && vel.z > 0.0, "launch velocity must carry forward + lift: {vel:?}");

        // Heading +PI/2 = West (-X): forward is (-1, 0).
        let (sp_w, hdg_w, _) = diversion_heli_intercept_pose(me, core::f32::consts::FRAC_PI_2, None);
        assert!((hdg_w - core::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!(sp_w.x < me.x - 20.0, "must spawn ahead along -X when heading West");
        let vel_w = diversion_heli_launch_velocity(core::f32::consts::FRAC_PI_2, 24.0);
        assert!(vel_w.x < -20.0 && vel_w.z > 0.0);
    }

    #[test]
    fn diversion_heli_pursuit_leads_moving_police_chopper_and_never_uturns() {
        let me = Vec3::new(100.0, 200.0, 50.0);
        let me_vel = Vec3::new(0.0, 32.0, 0.0); // Flying North (+Y) at 32 m/s
        let vp = Vec3::new(135.0, 225.0, 54.0);

        // Case 1: Pursuing police chopper flying North at 35 m/s -> must lead AHEAD (+Y) at 56 m/s!
        let pol_pos = Vec3::new(90.0, 185.0, 52.0);
        let pol_vel = Vec3::new(0.0, 35.0, 0.0);
        let (dest1, spd1) = diversion_heli_pursuit_dest(vp, 0.0, me, me_vel, Some((pol_pos, pol_vel)), None, 5.0);
        assert!(dest1.y > pol_pos.y + 70.0, "must lead moving police chopper ahead, got {}", dest1.y);
        assert!(spd1 >= 55.0, "must fly fast enough to pace police chopper: {spd1}");

        // Case 2: No police chopper yet, distant ground cop BEHIND player -> MUST fly forward along
        // player's North pursuit corridor, NEVER U-turning back south!
        let gnd_behind = Vec3::new(100.0, 20.0, 5.0);
        let (dest2, spd2) = diversion_heli_pursuit_dest(vp, 0.0, me, me_vel, None, Some(gnd_behind), 5.0);
        assert!(dest2.y > me.y + 70.0, "must NOT U-turn south toward behind ground cop, got {}", dest2.y);
        assert!(spd2 >= 50.0);
    }

    #[test]
    fn context_smart_auto_diversion_matches_vehicle_medium() {
        assert_eq!(auto_diversion_mode(false, false, false, false, false, false), DiversionMode::Car);
        assert_eq!(auto_diversion_mode(false, false, false, false, false, true), DiversionMode::Car);
        assert_eq!(auto_diversion_mode(false, false, false, false, true, false), DiversionMode::Car);
        // v0.8.1: Driving a land vehicle while owning the Semi Truck upgrades Auto land diversion!
        assert_eq!(auto_diversion_mode(false, false, false, false, true, true), DiversionMode::SemiBlockade);
        assert_eq!(auto_diversion_mode(false, false, false, true, false, true), DiversionMode::Boat);
        assert_eq!(auto_diversion_mode(false, false, true, false, false, true), DiversionMode::Aircraft);
        assert_eq!(auto_diversion_mode(true, false, true, false, false, true), DiversionMode::Aircraft);
        assert_eq!(auto_diversion_mode(true, true, true, false, false, true), DiversionMode::Jet);
    }

    #[test]
    fn semi_blockade_spawn_pass_through_and_swerve_geometry() {
        // Driving North (+Y, heading 0 rad): semis spawn ~180 m ahead with 8 m lateral gap; switch car ~330 m ahead!
        let me = Vec3::new(100.0, 200.0, 12.0);
        let (sa, sb, sw, fwd) = semi_blockade_spawn_poses(me, 0.0);
        assert!((sa.y - 380.0).abs() < 1.0 && (sb.y - 380.0).abs() < 1.0);
        assert!((sb.x - sa.x - 8.0).abs() < 0.2, "must leave ~8 m clean pass gap between semis");
        assert!((sw.y - 530.0).abs() < 1.0, "switch car must wait ~150 m past the semis");
        let mid = Vec3::new((sa.x + sb.x) * 0.5, (sa.y + sb.y) * 0.5, sa.z);
        // Approaching behind or right beside -> NOT passed yet
        assert!(!has_player_passed_semis(Vec3::new(100.0, 370.0, 12.0), mid, fwd));
        assert!(!has_player_passed_semis(Vec3::new(100.0, 385.0, 12.0), mid, fwd));
        // Cleared >= 8 m past midpoint -> TRIGGER SIDEWAYS SWERVE BLOCKADE!
        assert!(has_player_passed_semis(Vec3::new(100.0, 390.0, 12.0), mid, fwd));
        let (ha, hb) = semi_blockade_swerve_headings(0.0);
        assert!(ha > 1.3 && hb < -1.3, "both semis must angle ~±82° sideways across the highway");
        assert_eq!(DiversionMode::from_idx(4), Some(DiversionMode::SemiBlockade));
    }
}
