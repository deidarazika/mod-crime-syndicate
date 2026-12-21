//! Game commands this mod calls by hash (GTA VI 1.0.2.1 command table). Argument layouts follow
//! the table: a handle or a vector takes two slots, every other value one. Each wrapper returns
//! `None` when the game has no handler for the hash, so callers can fall back.

use viper::commands::Args;
use viper::{Game, Ped, ScriptHandle, Vec3, Vehicle};

/// (ped, vehicle, vec3, speed, int, vehicle model, driving flags, stop range, straight-line
/// distance): drives along the road network, the way the game's own drivers follow the GPS.
const TASK_VEHICLE_DRIVE_TO_COORD: u64 = 0x9A62_8858_1D5D_55D0;
/// (driver, boat, target vehicle, target ped, vec3, mission, max speed, driving flags, reached
/// distance, boat flags).
const TASK_BOAT_MISSION: u64 = 0xED83_19C0_EA37_9FEC;
/// (pilot, heli, target vehicle, target ped, vec3, mission, max speed, radius, heading, min
/// height, slow-down distance, behaviour flags, vec3, vec3).
const TASK_HELI_MISSION: u64 = 0x785D_414B_252F_D61E;
/// (vehicle, bool, int, bool) -> bool: puts the vehicle on its wheels on the ground below.
const SET_VEHICLE_ON_GROUND_PROPERLY: u64 = 0xFE1F_80AD_8D9C_CCDA;
/// (vec3, vehicle) -> bool.
const IS_POINT_ON_ROAD: u64 = 0x03AC_94F6_EDA4_0B54;
/// (vec3, *vec3 out, *f32 heading out, int node type, f32, bool) -> bool.
const GET_CLOSEST_VEHICLE_NODE_WITH_HEADING: u64 = 0x34DB_CCAB_DC30_02B3;
/// (ped, bool).
const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: u64 = 0x9268_240B_6075_56B2;
/// (ped, bool).
const SET_PED_KEEP_TASK: u64 = 0xF043_FD10_68E2_C789;
/// (ped, f32 0..1).
const SET_DRIVER_ABILITY: u64 = 0xFBD0_3A3C_4E6A_0057;
/// (ped, f32 0..1).
const SET_DRIVER_AGGRESSIVENESS: u64 = 0x35EF_B1C3_58CE_09F7;
/// v0.7.0 (IDA 9.5 verified 1.0.2.1 `sub_144BE3390`): `(ped, f32 0..1)` -> `PedVehicleComponent+2844`
/// (`SET_DRIVER_RACING_MODIFIER`: high-speed racing line & cornering commitment).
const SET_DRIVER_RACING_MODIFIER: u64 = 0xF15B_4D68_212A_50A5;
/// (ped, int 0 poor .. 2 professional).
const SET_PED_COMBAT_ABILITY: u64 = 0xC94D_0257_389D_D3F2;
/// (ped, int 0 stationary, 1 defensive, 2 will advance, 3 suicidal).
const SET_PED_COMBAT_MOVEMENT: u64 = 0x6504_2FA8_B263_5EFF;
/// (ped, int 0..1000).
const SET_PED_SHOOT_RATE: u64 = 0x66F8_AD23_9EB2_5FDD;
/// (ped, ped target) -> bool.
const IS_PED_IN_COMBAT: u64 = 0x9959_D871_B7A6_0E03;
/// (ped) -> relationship group hash.
const GET_PED_RELATIONSHIP_GROUP_HASH: u64 = 0x9D26_A0FB_8242_2FB7;
/// (ped, group hash): the group the ped goes back to (a gang model's own gang otherwise).
const SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH: u64 = 0xAE78_6617_524C_0DF9;
/// (entity, bool): freezes or unfreezes entity position (used to anchor the owned yacht solidly).
const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
/// (entity, bool, bool): enables or disables entity collision (used for deck armory props).
const SET_ENTITY_COLLISION: u64 = 0xF6BA_C473_0990_7DF6;
/// (vehicle, int lock_state): 1 = unlocked, 2 = locked (prevents native driver/pilot carjacking!).
const SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
/// (ped, f32 seconds): sets max underwater breath time (used for Yacht Scuba Gear).
const SET_PED_MAX_TIME_UNDERWATER: u64 = 0xD726_1ADD_945B_D73A;
/// (ped, vec3, f32 radius, i32 ms, bool, bool, bool): plays nearest ambient scenario (leisure/deck).
const TASK_USE_NEAREST_SCENARIO_TO_COORD: u64 = 0x818F_D74C_6025_E4C2;
/// v0.6.2 (IDA 9.5 verified 1.0.2.1): `(ped) -> void`, starts `TaskParachute` when airborne.
const TASK_PARACHUTE: u64 = 0x6811_7E54_2D0E_3AC3;
/// v0.6.2 (IDA 9.5 verified 1.0.2.1): `(ped, bool) -> void`, starts `TaskT55` climb / fence vault.
const TASK_CLIMB: u64 = 0x677C_E296_6F2D_EA9E;
/// v0.7.1 (verified 1.0.2.1 `viper-layout`): `(ped, i32 ms) -> void`, crouches ped in cover/ambush.
const TASK_CROUCH: u64 = 0x6794_53DC_5EB4_A040;
/// v0.8.1 (verified 1.0.2.1 `viper-layout` RVA `0x044CA420`): `(ped, vehicle, i32 action, i32 ms)`.
/// Action `27` = brake + handbrake (clean full stop & hold); `6` = brake; `7`/`8` = swerve left/right!
const TASK_VEHICLE_TEMP_ACTION: u64 = 0x4CC6_1ED6_3BD6_2311;
/// v0.8.1 (IDA 9.5 verified 1.0.2.1 `sub_144BD8330` -> `sub_144BE1BE0`): `(ped, bool can_be_targetted)`.
/// Sets `PedConfigFlag 194` (`CantBeTargeted = !can_be_targetted`), preventing auto-aim lock-on onto allies.
const SET_PED_CAN_BE_TARGETTED: u64 = 0x16F5_45DA_2066_C11A;
/// v0.8.1 (IDA 9.5 verified 1.0.2.1 `sub_144BF3850` -> `sub_144C0C180`): `(ped, bool blocked)`.
/// Toggles `PedComponent71 + 1232` weapon-block bit 4, triggering GTA VI's native "blocked" crosshair dot
/// and preventing weapon firing while aimed at a friendly Syndicate NPC!
const SET_PED_FIRING_BLOCKED: u64 = 0xD7E6_EB2F_7F2A_BEB3;
/// v0.6.2 (verified 1.0.2.1 `game.rs:2860`): `(ped, u32 weapon, bool, i32 slot, bool instant, bool force, i32 mode)`.
const SET_CURRENT_PED_WEAPON: u64 = 0xAB68_83F3_5209_6D4D;
const WEAPON_UNARMED: u32 = 0xA271_9263;
/// v0.6.5 (IDA 9.5 verified 1.0.2.1): vehicle radio & exterior speaker natives for the Calder CB69.
const TURN_VEHICLE_RADIO_ON: u64 = 0x31B0_1D2D_A84E_FE7B;
const TURN_VEHICLE_RADIO_OFF: u64 = 0xE762_788D_9217_7600;
const IS_VEHICLE_RADIO_ON: u64 = 0x2D6C_7D8A_7350_6B74;
const SET_VEH_RADIO_STATION_HASH: u64 = 0x49A5_2CDA_1FAD_0F2E;
const GET_VEH_RADIO_STATION_HASH: u64 = 0x54A9_D57A_BE78_4094;
const SET_VEH_RADIO_LOUD: u64 = 0xF7A6_B2F1_8929_7C3E;
const SET_VEH_RADIO_ENABLED: u64 = 0x04D0_F85B_323D_4C0B;
/// v0.6.5 (IDA 9.5 verified 1.0.2.1): animation dictionary & scripted playback natives.
const DOES_ANIM_DICT_EXIST: u64 = 0xF280_EAF2_AC80_BB34;
const REQUEST_ANIM_DICT: u64 = 0xCDE0_6B4B_579D_5D52;
const HAS_ANIM_DICT_LOADED: u64 = 0xFF64_BF35_D800_9017;
const PLAY_ENTITY_SCRIPTED_ANIM: u64 = 0xB818_030E_885E_113A;
const STOP_ANIM_TASK: u64 = 0x295A_1C60_37DA_7504;
/// v0.6.9 (IDA 9.5 verified 1.0.2.1): `(ped, bool)` -> `Script_SetWantedFlag10` (`CWantedComp+0x10 bit 4`
/// + clears active police-sighting record in `sub_140D01D50` without clearing wanted stars!).
const SET_POLICE_IGNORE_PLAYER: u64 = 0xE34D_DDDE_B5DC_E9F9;
/// v0.6.9 (IDA 9.5 verified 1.0.2.1): `(ped) -> bool` reads `CWantedComp+0x10 bit 4`.
const GET_POLICE_IGNORE_PLAYER: u64 = 0x43D9_9B68_76AB_6B17;
/// v0.6.9 (IDA 9.5 verified 1.0.2.1): `(ped, bool)` -> `Script_SetWantedIgnoreCrimes` (`CWantedComp+0x14 bit 5`).
const SET_WANTED_IGNORE_CRIMES: u64 = 0xC6E0_04E4_798B_2EC7;
/// v0.6.9 (IDA 9.5 verified 1.0.2.1): `(ped) -> void` -> `Wanted_SetSearchState(wanted, 0)` (evading/searching).
#[allow(dead_code)]
const SET_WANTED_SEARCH_EVADING: u64 = 0x3CE0_E8AF_ED6E_86CE;
/// v0.6.9 (IDA 9.5 verified 1.0.2.1): `(ped, vec3, i32, i32, i32, u32, bool) -> i32` -> `sub_143EB66F0`
/// pins/updates the active wanted incident search zone coordinate to `vec3`.
const PIN_WANTED_SEARCH_COORD: u64 = 0x5B81_B076_8A34_0DF4;
/// v0.6.9 (verified 1.0.2.1): `MISC::SHOOT_SINGLE_BULLET_BETWEEN_COORDS_IGNORE_ENTITY` (16 slots) + fallback.
const SHOOT_BULLET_IGNORE_ENTITY: u64 = 0xF485_D074_1C58_8BD1;
const SHOOT_BULLET_BASIC: u64 = 0x389F_90D3_7989_AB34;
/// (ped, bool, -, bool immediately, bool secondary, bool).
const CLEAR_PED_TASKS_EX: u64 = 0x73B0_8EDD_443F_0130;
/// () -> bool.
const IS_SCREEN_FADED_OUT: u64 = 0x20D0_07B8_0AB8_D37F;
/// The game's screen fade is a timed preset system with no script command found for it yet
/// (searched 2026-12-10): 0 = none, so `fade_out` reports false and Skip the Trip moves at once.
const DO_SCREEN_FADE_OUT: u64 = 0;
const DO_SCREEN_FADE_IN: u64 = 0;

/// The driving flags for a calm driver on the roads: stops for cars, peds and lights, keeps to
/// its lane and the road network. v0.3.15: also steers around stationary cars (0x8) and objects
/// (0x20) and changes lanes around obstructions (0x80000): cars arrived scratched.
pub(crate) const ROAD_DRIVING: u32 = 0x0010_4083 | 0x8 | 0x20 | 0x8_0000;
/// v0.3.18: highway/traffic recovery driving flags when a car has been standing on a road for two
/// consecutive checks: steers around vehicles (0x4 | 0x8 | 0x20 | 0x80000) without stalling on a
/// frozen light/phantom blocker (drops 0x80).
pub(crate) const ROAD_DRIVING_UNSTUCK: u32 = (ROAD_DRIVING & !0x80) | 0x4;
/// v1.0.0-beta.24: Standard GTA V / FiveM safe lane-obeying driving flags (`786603` = `0xC00AB`:
/// StopBeforeVehicles | StopBeforePeds | AvoidEmptyVehicles | AvoidObjects | StopAtTrafficLights |
/// UseBlinkers | AvoidVehicles — NEVER sets `0x200` wrong-way or `0x40000` oncoming-shortcut!).
pub(crate) const ROAD_DRIVING_SAFE: u32 = 786_603;

/// v1.0.0-beta.24: Safe pickup driving flags (`ROAD_DRIVING_SAFE`) so pickup SUVs stay in proper
/// traffic lanes, never drive against oncoming traffic, and never ram trucks!
pub(crate) const ROAD_DRIVING_PICKUP: u32 = ROAD_DRIVING_SAFE;
/// v0.5.2: direct off-road/short-cut recovery flags used by the wrong-way watchdog when a pickup
/// driver is still moving away from the player.
pub(crate) const ROAD_DRIVING_DIRECT: u32 = 0x0000_002F | 0x200 | 0x40_0000;
/// v0.7.0: brisk daily chauffeuring flags — avoids vehicles/objects, overtakes stalled traffic
/// (`0x80000`), takes shortest path (`0x40000`), allows wrong-way passing (`0x200`), does not
/// freeze at red lights (drops `0x80`).
pub(crate) const ROAD_DRIVING_FAST: u32 = (ROAD_DRIVING & !0x80) | 0x4 | 0x200 | 0x4_0000;
/// v1.0.0-beta.2: Sports / Hypercar / Race Car flags — crisp GTA V / FiveM wheelman overtaking
/// (`0x1 | 0x4 | 0x8 | 0x20 | 0x200 | 0x80000`): strips `0x400` (emergency reverse) so race-car
/// drivers NEVER back up in reverse when overtaking or approaching the boss!
pub(crate) const ROAD_DRIVING_RACE: u32 =
    0x0000_0001 | 0x0000_0004 | 0x0000_0008 | 0x0000_0020 | 0x0000_0200 | 0x0008_0000;
/// v0.8.0: Police Escape flags (`wanted > 0`) — keeps vehicle/empty-vehicle/object avoidance
/// (`0x4 | 0x8 | 0x20`), oncoming-lane overtaking (`0x200`), emergency reverse (`0x400`), and
/// aggressive traffic weaving (`0x80000`) while stripping pedestrian/light stops (`0x1 | 0x2 | 0x10
/// | 0x80`) and removing `0x40000` (TakeShortestPath) so the driver threads clean gaps instead of
/// smashing straight into cars when a clear lane is open!
pub(crate) const ROAD_DRIVING_ESCAPE: u32 =
    0x0000_0004 | 0x0000_0008 | 0x0000_0020 | 0x0000_0200 | 0x0000_0400 | 0x0008_0000;
/// v0.8.0: GTA V / RAGE `TASK_BOAT_MISSION` driving style (`AvoidVehicles | AvoidObjects |
/// AvoidEmptyVehicles | AvoidTrafficExtremely`, 786469) + `boatFlags = 7` (`BCF_StopAtEnd |
/// BCF_StopAtShore | BCF_AvoidShore`) so the Speedboat captain tracks GPS waypoints reliably!
pub(crate) const BOAT_DRIVING: u32 = 0x000C_0025;
/// The boat mission "go to the coordinate".
const BOAT_MISSION_GOTO: i32 = 4;
/// Boat behaviour flags: `BCF_StopAtEnd(1) | BCF_StopAtShore(2) | BCF_AvoidShore(4)`.
const BOAT_FLAGS_GOTO: i32 = 7;

fn call(g: &Game<'_>, hash: u64, a: &Args, results: u32) -> Option<viper::commands::Results> {
    if hash == 0 {
        return None;
    }
    // SAFETY: every caller builds `a` exactly as the command table lists the command's arguments.
    unsafe { g.call_by_hash(hash, a, results) }
}

/// The driver drives `v` to `at` along the roads (not cross-country). `None`: the game has no such
/// command.
pub(crate) fn drive_on_roads(g: &Game<'_>, drv: &Ped<'_>, v: &Vehicle<'_>, at: Vec3, speed: f32, stop: f32) -> Option<()> {
    let mut a = Args::new();
    a.handle(drv.handle().ok()?)
        .handle(v.handle().ok()?)
        .vec3(at)
        .f32(speed)
        .i32(1)
        .u64(v.model().ok()?.hash())
        .u32(ROAD_DRIVING)
        .f32(stop)
        .f32(10.0);
    call(g, TASK_VEHICLE_DRIVE_TO_COORD, &a, 0).map(|_| ())
}

/// As `drive_on_roads` with other driving flags (tests).
pub(crate) fn drive_on_roads_flags(g: &Game<'_>, drv: &Ped<'_>, v: &Vehicle<'_>, at: Vec3, speed: f32, stop: f32, flags: u32) -> Option<()> {
    let mut a = Args::new();
    a.handle(drv.handle().ok()?)
        .handle(v.handle().ok()?)
        .vec3(at)
        .f32(speed)
        .i32(1)
        .u64(v.model().ok()?.hash())
        .u32(flags)
        .f32(stop)
        .f32(10.0);
    call(g, TASK_VEHICLE_DRIVE_TO_COORD, &a, 0).map(|_| ())
}

/// The boat's driver steers it to `at` over the water (`TASK_BOAT_MISSION` with `BOAT_FLAGS_GOTO`).
pub(crate) fn boat_to(g: &Game<'_>, drv: &Ped<'_>, boat: &Vehicle<'_>, at: Vec3, speed: f32, reached: f32) -> Option<()> {
    let _ = boat.set_engine_on(true, true, false);
    let mut a = Args::new();
    a.handle(drv.handle().ok()?)
        .handle(boat.handle().ok()?)
        .handle(ScriptHandle::NONE)
        .handle(ScriptHandle::NONE)
        .vec3(at)
        .i32(BOAT_MISSION_GOTO)
        .f32(speed)
        .u32(BOAT_DRIVING)
        .f32(reached)
        .i32(BOAT_FLAGS_GOTO);
    call(g, TASK_BOAT_MISSION, &a, 0).map(|_| ())
}

/// Heli mission "go to the coordinate" (with `HELI_LAND_ON_ARRIVAL` the pilot lands there;
/// mission 19 flew off instead: headless test 2026-12-10).
const HELI_GOTO: i32 = 4;
/// Behaviour flag: land when the destination is reached.
const HELI_LAND_ON_ARRIVAL: i32 = 32;

/// The pilot flies the helicopter to `at` (and lands there with `HELI_LAND_ON_ARRIVAL`).
/// v0.3.18: `minHeightAboveTerrain = 0` (was 15, which kept the heli hovering/swaying ~15 m off
/// the ground instead of settling cleanly onto its skids).
pub(crate) fn heli_to(g: &Game<'_>, pilot: &Ped<'_>, heli: &Vehicle<'_>, at: Vec3, speed: f32) -> Option<()> {
    heli_to_heading(g, pilot, heli, at, speed, -1.0)
}

/// Like [`heli_to`], with an explicit touchdown heading in degrees (`-1.0` = auto, `180.0` = South).
pub(crate) fn heli_to_heading(
    g: &Game<'_>,
    pilot: &Ped<'_>,
    heli: &Vehicle<'_>,
    at: Vec3,
    speed: f32,
    heading_deg: f32,
) -> Option<()> {
    let mission = HELI_GOTO;
    let mut a = Args::new();
    a.handle(pilot.handle().ok()?)
        .handle(heli.handle().ok()?)
        .handle(ScriptHandle::NONE)
        .handle(ScriptHandle::NONE)
        .vec3(at)
        .i32(mission)
        .f32(speed)
        .f32(4.0)
        .f32(heading_deg)
        .i32(0)
        .f32(-1.0)
        .i32(HELI_LAND_ON_ARRIVAL)
        .vec3(Vec3::new(0.0, 0.0, 0.0))
        .vec3(Vec3::new(0.0, 0.0, 0.0));
    call(g, TASK_HELI_MISSION, &a, 0).map(|_| ())
}

/// v0.3.15: the pilot flies to `at` and holds there (no landing): `at.z` is the height.
/// Uses the game's default terrain clearance (`-1`, ~15 m); for low vertical descent onto a pad
/// use [`heli_fly_alt`] with `min_height = 0`.
pub(crate) fn heli_fly(g: &Game<'_>, pilot: &Ped<'_>, heli: &Vehicle<'_>, at: Vec3, speed: f32) -> Option<()> {
    heli_fly_alt(g, pilot, heli, at, speed, -1)
}

/// v0.3.18: like [`heli_fly`], with an explicit `min_height` above terrain (`0` lets the pilot
/// descend smoothly below 15 m AGL toward a landing spot without hitting the 15 m floor).
pub(crate) fn heli_fly_alt(g: &Game<'_>, pilot: &Ped<'_>, heli: &Vehicle<'_>, at: Vec3, speed: f32, min_height: i32) -> Option<()> {
    let mut a = Args::new();
    a.handle(pilot.handle().ok()?)
        .handle(heli.handle().ok()?)
        .handle(ScriptHandle::NONE)
        .handle(ScriptHandle::NONE)
        .vec3(at)
        .i32(HELI_GOTO)
        .f32(speed)
        .f32(4.0)
        .f32(-1.0)
        .i32(min_height)
        .f32(-1.0)
        .i32(0)
        .vec3(Vec3::new(0.0, 0.0, 0.0))
        .vec3(Vec3::new(0.0, 0.0, 0.0));
    call(g, TASK_HELI_MISSION, &a, 0).map(|_| ())
}

/// v0.7.1: high-speed forward intercept flight order for the Aircraft Diversion helicopter
/// (wider arrival radius so the pilot never brakes or U-turns while pacing a moving police chopper).
pub(crate) fn heli_fly_intercept(g: &Game<'_>, pilot: &Ped<'_>, heli: &Vehicle<'_>, at: Vec3, speed: f32, min_height: i32) -> Option<()> {
    let mut a = Args::new();
    a.handle(pilot.handle().ok()?)
        .handle(heli.handle().ok()?)
        .handle(ScriptHandle::NONE)
        .handle(ScriptHandle::NONE)
        .vec3(at)
        .i32(HELI_GOTO)
        .f32(speed)
        .f32(14.0)
        .f32(-1.0)
        .i32(min_height)
        .f32(-1.0)
        .i32(0)
        .vec3(Vec3::new(0.0, 0.0, 0.0))
        .vec3(Vec3::new(0.0, 0.0, 0.0));
    call(g, TASK_HELI_MISSION, &a, 0).map(|_| ())
}

/// v0.3.17: opens an airborne ped's parachute (`Ped_SetDeployParachute(ped, 1, 100)`), moving its
/// movement root (`TaskT46`) into the canopy task (`TaskT68`). `None`: no such command.
const FORCE_PED_TO_OPEN_PARACHUTE: u64 = 0xF4B8_DDDE_E91B_D17F;
pub(crate) fn open_parachute(g: &Game<'_>, p: &Ped<'_>) -> Option<()> {
    let mut a = Args::new();
    a.handle(p.handle().ok()?);
    call(g, FORCE_PED_TO_OPEN_PARACHUTE, &a, 0).map(|_| ())
}

/// Sets the vehicle down on its wheels on the ground below it. `None`: no such command.
pub(crate) fn on_ground_properly(g: &Game<'_>, v: &Vehicle<'_>) -> Option<bool> {
    let mut a = Args::new();
    a.handle(v.handle().ok()?).bool(false).i32(0).bool(false);
    call(g, SET_VEHICLE_ON_GROUND_PROPERLY, &a, 1).map(|r| r.bool())
}

/// Whether `at` is on a road (`None`: the game has no answer).
pub(crate) fn on_road(g: &Game<'_>, at: Vec3) -> Option<bool> {
    let mut a = Args::new();
    a.vec3(at).handle(ScriptHandle::NONE);
    call(g, IS_POINT_ON_ROAD, &a, 1).map(|r| r.bool())
}

/// The road-network node closest to `at` (any road), with its heading.
pub(crate) fn road_node_near(g: &Game<'_>, at: Vec3) -> Option<(Vec3, f32)> {
    road_node_near_typed(g, at, 1)
}

pub(crate) fn road_node_near_typed(g: &Game<'_>, at: Vec3, node_type: i32) -> Option<(Vec3, f32)> {
    #[repr(C, align(16))]
    struct Out([f32; 4]);
    let mut pos = Out([0.0; 4]);
    let mut heading = 0f32;
    let mut a = Args::new();
    a.vec3(at)
        .ptr(&mut pos as *mut Out)
        .ptr(&mut heading as *mut f32)
        .i32(node_type)
        .f32(3.0)
        .bool(false);
    let ok = call(g, GET_CLOSEST_VEHICLE_NODE_WITH_HEADING, &a, 1)?.bool();
    let p = Vec3::new(pos.0[0], pos.0[1], pos.0[2]);
    (ok && p.is_finite() && (p.x != 0.0 || p.y != 0.0)).then_some((p, heading))
}

/// Calm and on task: the ped ignores what goes on around it (no fleeing, no "get out" at the boss)
/// and keeps the task it was given.
pub(crate) fn keep_calm(g: &Game<'_>, p: &Ped<'_>) {
    let Ok(h) = p.handle() else { return };
    let mut a = Args::new();
    a.handle(h).bool(true);
    let _ = call(g, SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &a, 0);
    let _ = call(g, SET_PED_KEEP_TASK, &a, 0);
}

/// Lets a calm ped react to the world again (when it is no longer driving the boss).
pub(crate) fn stop_calm(g: &Game<'_>, p: &Ped<'_>) {
    let Ok(h) = p.handle() else { return };
    let mut a = Args::new();
    a.handle(h).bool(false);
    let _ = call(g, SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &a, 0);
}

/// v0.5.7: cancels a seated driver/pilot's active script task WITHOUT ejecting them from their
/// vehicle! (`Ped::clear_tasks()` passes `immediately = true`, which invokes
/// `CLEAR_PED_TASKS_IMMEDIATELY` and ejects seated peds out of their vehicles.)
pub(crate) fn clear_tasks_in_seat(g: &Game<'_>, p: &Ped<'_>) -> Option<()> {
    let mut a = Args::new();
    a.handle(p.handle().ok()?)
        .bool(false)
        .u64(0)
        .bool(false)
        .bool(false)
        .bool(false);
    call(g, CLEAR_PED_TASKS_EX, &a, 0).map(|_| ())
}

/// A skilled driver with configurable ability, aggressiveness, and racing modifier (`0.0..=1.0`).
pub(crate) fn configure_driver(g: &Game<'_>, p: &Ped<'_>, ability: f32, aggressiveness: f32, racing_mod: f32) {
    let Ok(h) = p.handle() else { return };
    let mut a = Args::new();
    a.handle(h).f32(ability.clamp(0.0, 1.0));
    let _ = call(g, SET_DRIVER_ABILITY, &a, 0);
    let mut b = Args::new();
    b.handle(h).f32(aggressiveness.clamp(0.0, 1.0));
    let _ = call(g, SET_DRIVER_AGGRESSIVENESS, &b, 0);
    let mut c = Args::new();
    c.handle(h).f32(racing_mod.clamp(0.0, 1.0));
    let _ = call(g, SET_DRIVER_RACING_MODIFIER, &c, 0);
}

/// A skilled, confident syndicate driver (v0.7.0: upgraded from timid `aggressiveness=0.0`!).
pub(crate) fn good_driver(g: &Game<'_>, p: &Ped<'_>) {
    configure_driver(g, p, 1.0, 0.55, 0.45);
}

/// A soldier who fights like a professional: best combat ability, advances on the enemy, fires
/// often.
pub(crate) fn fighter(g: &Game<'_>, p: &Ped<'_>) {
    let Ok(h) = p.handle() else { return };
    let set = |hash: u64, v: i32| {
        let mut a = Args::new();
        a.handle(h).i32(v);
        let _ = call(g, hash, &a, 0);
    };
    set(SET_PED_COMBAT_ABILITY, 2);
    set(SET_PED_COMBAT_MOVEMENT, 2);
    set(SET_PED_SHOOT_RATE, 100);
}

/// Whether `p` is fighting `target` (`None`: anyone).
pub(crate) fn in_combat(g: &Game<'_>, p: &Ped<'_>, target: Option<&Ped<'_>>) -> bool {
    let Ok(h) = p.handle() else { return false };
    let t = target.and_then(|t| t.handle().ok()).unwrap_or(ScriptHandle::NONE);
    let mut a = Args::new();
    a.handle(h).handle(t);
    call(g, IS_PED_IN_COMBAT, &a, 1).is_some_and(|r| r.bool())
}

/// The relationship group hash of `p`.
pub(crate) fn group_of(g: &Game<'_>, p: &Ped<'_>) -> Option<u32> {
    let h = p.handle().ok()?;
    let mut a = Args::new();
    a.handle(h);
    call(g, GET_PED_RELATIONSHIP_GROUP_HASH, &a, 1).map(|r| r.u32())
}

/// Makes `group` the group `p` falls back to.
pub(crate) fn set_default_group(g: &Game<'_>, p: &Ped<'_>, group: u32) {
    let Ok(h) = p.handle() else { return };
    let mut a = Args::new();
    a.handle(h).u32(group);
    let _ = call(g, SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH, &a, 0);
}

/// Fades the screen to black over `ms`. `false`: the game has no fade command.
pub(crate) fn fade_out(g: &Game<'_>, ms: u32) -> bool {
    let mut a = Args::new();
    a.i32(ms as i32);
    call(g, DO_SCREEN_FADE_OUT, &a, 0).is_some()
}

/// Fades the screen back in over `ms`.
pub(crate) fn fade_in(g: &Game<'_>, ms: u32) -> bool {
    let mut a = Args::new();
    a.i32(ms as i32);
    call(g, DO_SCREEN_FADE_IN, &a, 0).is_some()
}

/// Whether the screen is fully faded out.
pub(crate) fn faded_out(g: &Game<'_>) -> bool {
    call(g, IS_SCREEN_FADED_OUT, &Args::new(), 1).is_some_and(|r| r.bool())
}

/// Freezes (`true`) or unfreezes (`false`) an entity in place.
pub(crate) fn freeze_entity(g: &Game<'_>, handle: ScriptHandle, frozen: bool) -> bool {
    let mut a = Args::new();
    a.handle(handle).bool(frozen);
    call(g, FREEZE_ENTITY_POSITION, &a, 0).is_some()
}

/// Enables or disables entity collision (keeps physics inactive when `false`).
pub(crate) fn set_entity_collision(g: &Game<'_>, handle: ScriptHandle, enabled: bool) -> bool {
    let mut a = Args::new();
    a.handle(handle).bool(enabled).bool(true);
    call(g, SET_ENTITY_COLLISION, &a, 0).is_some()
}

/// v0.5.6: sets a vehicle's door lock state (`1` = unlocked, `2` = locked) via the verified
/// `SET_VEHICLE_DOORS_LOCKED` native so GTA VI cannot yank a syndicate driver/pilot out of
/// `Seat::Driver` between mod ticks!
pub(crate) fn set_vehicle_doors_locked(g: &Game<'_>, v: &Vehicle<'_>, lock_state: i32) -> bool {
    let Ok(h) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).i32(lock_state);
    call(g, SET_VEHICLE_DOORS_LOCKED, &a, 0).is_some()
}

/// v0.6.0: sets a ped's maximum underwater breath duration (`1800.0` for Yacht Scuba Gear, `30.0` normal).
pub(crate) fn set_max_time_underwater(g: &Game<'_>, p: &Ped<'_>, secs: f32) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).f32(secs);
    call(g, SET_PED_MAX_TIME_UNDERWATER, &a, 0).is_some()
}

/// v0.6.0: starts the nearest ambient world scenario around `pos` (safe leisure/deck animation).
pub(crate) fn use_nearest_scenario(g: &Game<'_>, p: &Ped<'_>, pos: Vec3, radius: f32, ms: i32) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).vec3(pos).f32(radius).i32(ms).bool(true).bool(true).bool(false);
    call(g, TASK_USE_NEAREST_SCENARIO_TO_COORD, &a, 0).is_some()
}

/// v0.6.2: queues `TASK_PARACHUTE` (`0x6811_7E54_2D0E_3AC3`) on an airborne ped so followers who
/// jumped from a helicopter enter the game's parachute/canopy state machine cleanly.
pub(crate) fn task_parachute(g: &Game<'_>, p: &Ped<'_>) -> Option<()> {
    let h = p.handle().ok()?;
    let mut a = Args::new();
    a.handle(h);
    call(g, TASK_PARACHUTE, &a, 0).map(|_| ())
}

/// v0.6.2: queues `TASK_CLIMB` (`0x677C_E296_6F2D_EA9E`, `use_ladder = true`) so escort soldiers
/// climb/vault over fences and low walls to reach the player.
pub(crate) fn task_climb(g: &Game<'_>, p: &Ped<'_>) -> Option<()> {
    let h = p.handle().ok()?;
    let mut a = Args::new();
    a.handle(h).bool(true);
    call(g, TASK_CLIMB, &a, 0).map(|_| ())
}

/// v0.6.2: holsters a ped's held weapon by switching their right hand slot to `WEAPON_UNARMED`
/// (`0xA271_9263`, exact 7-arg GTA VI 1.0.2.1 `SET_CURRENT_PED_WEAPON` signature).
pub(crate) fn holster_weapon(g: &Game<'_>, p: &Ped<'_>) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h)
        .u32(WEAPON_UNARMED)
        .bool(false)
        .i32(0)
        .bool(true)
        .bool(true)
        .i32(0);
    call(g, SET_CURRENT_PED_WEAPON, &a, 0).is_some()
}

/// v0.9.3: Forces `weapon_hash` visibly into the ped's right hand (`SET_CURRENT_PED_WEAPON` with
/// `bForceInHand = true`, exact 7-arg GTA VI 1.0.2.1 signature) so breach crew visibly hold rifles!
pub(crate) fn force_weapon_in_hand(g: &Game<'_>, p: &Ped<'_>, weapon_hash: u32) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h)
        .u32(weapon_hash)
        .bool(true)
        .i32(0)
        .bool(true)
        .bool(true)
        .i32(0);
    call(g, SET_CURRENT_PED_WEAPON, &a, 0).is_some()
}

/// v0.6.5: turns a vehicle's radio on (`0x31B0_1D2D_A84E_FE7B`, IDA 9.5 verified 1.0.2.1).
pub(crate) fn turn_vehicle_radio_on(g: &Game<'_>, v: &Vehicle<'_>, immediate: bool) -> bool {
    let Ok(h) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(immediate);
    call(g, TURN_VEHICLE_RADIO_ON, &a, 1).is_some_and(|r| r.bool())
}

/// v0.6.5: turns a vehicle's radio off (`0xE762_788D_9217_7600`, IDA 9.5 verified 1.0.2.1).
pub(crate) fn turn_vehicle_radio_off(g: &Game<'_>, v: &Vehicle<'_>, immediate: bool) -> bool {
    let Ok(h) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(immediate);
    call(g, TURN_VEHICLE_RADIO_OFF, &a, 1).is_some_and(|r| r.bool())
}

/// v0.6.5: queries whether a vehicle's radio is currently active (`0x2D6C_7D8A_7350_6B74`).
pub(crate) fn is_vehicle_radio_on(g: &Game<'_>, v: &Vehicle<'_>) -> bool {
    let Ok(h) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(false);
    call(g, IS_VEHICLE_RADIO_ON, &a, 1).is_some_and(|r| r.bool())
}

/// v0.6.5: tunes a vehicle's radio directly to `station_hash` (`0x49A5_2CDA_1FAD_0F2E`).
pub(crate) fn set_veh_radio_station_hash(g: &Game<'_>, v: &Vehicle<'_>, station_hash: u32) -> bool {
    let Ok(h) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).u32(station_hash);
    call(g, SET_VEH_RADIO_STATION_HASH, &a, 1).is_some_and(|r| r.bool())
}

/// v0.6.5: reads back a vehicle's current radio station hash (`0x54A9_D57A_BE78_4094`).
pub(crate) fn get_veh_radio_station_hash(g: &Game<'_>, v: &Vehicle<'_>) -> u32 {
    let Ok(h) = v.handle() else { return 0 };
    let mut a = Args::new();
    a.handle(h);
    call(g, GET_VEH_RADIO_STATION_HASH, &a, 1).map_or(0, |r| r.u32())
}

/// v0.6.5: enables/disables loud exterior speakers on a vehicle (`0xF7A6_B2F1_8929_7C3E`, flag `0x11`).
pub(crate) fn set_veh_radio_loud(g: &Game<'_>, v: &Vehicle<'_>, loud: bool) -> bool {
    let Ok(h) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(loud);
    call(g, SET_VEH_RADIO_LOUD, &a, 0).is_some()
}

/// v0.6.5: enables/disables a vehicle's radio receiver (`0x04D0_F85B_323D_4C0B`, flag `0x18`).
pub(crate) fn set_veh_radio_enabled(g: &Game<'_>, v: &Vehicle<'_>, enabled: bool) -> bool {
    let Ok(h) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(enabled);
    call(g, SET_VEH_RADIO_ENABLED, &a, 0).is_some()
}

/// v0.6.5: whether GTA VI has an animation dictionary with JOAAT hash `dict`.
pub(crate) fn does_anim_dict_exist(g: &Game<'_>, dict: u32) -> bool {
    if dict == 0 {
        return false;
    }
    let mut a = Args::new();
    a.u32(dict);
    call(g, DOES_ANIM_DICT_EXIST, &a, 1).is_some_and(|r| r.bool())
}

/// v0.6.5: requests streaming of an animation dictionary by JOAAT hash.
pub(crate) fn request_anim_dict(g: &Game<'_>, dict: u32) -> bool {
    if dict == 0 {
        return false;
    }
    let mut a = Args::new();
    a.u32(dict);
    call(g, REQUEST_ANIM_DICT, &a, 0).is_some()
}

/// v0.6.5: whether an animation dictionary is streamed in and ready for playback.
pub(crate) fn has_anim_dict_loaded(g: &Game<'_>, dict: u32) -> bool {
    if dict == 0 {
        return false;
    }
    let mut a = Args::new();
    a.u32(dict);
    call(g, HAS_ANIM_DICT_LOADED, &a, 1).is_some_and(|r| r.bool())
}

/// Verified 0x90-byte `PLAY_ENTITY_SCRIPTED_ANIM` argument block (`CTaskScriptedAnimation`).
#[repr(C, align(16))]
struct RawAnimArgs([u8; 0x90]);

impl RawAnimArgs {
    fn build(dict: u32, clip: u32, rate: f32, looping: bool) -> Self {
        let mut buf = [0u8; 0x90];
        let put_u32 = |b: &mut [u8], off: usize, v: u32| b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        let put_i32 = |b: &mut [u8], off: usize, v: i32| b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        let put_f32 = |b: &mut [u8], off: usize, v: f32| b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        let put_u64 = |b: &mut [u8], off: usize, v: u64| b[off..off + 8].copy_from_slice(&v.to_le_bytes());

        put_u32(&mut buf, 0x08, dict);
        put_u32(&mut buf, 0x0C, clip);
        put_f32(&mut buf, 0x10, 0.0);
        put_f32(&mut buf, 0x14, rate);
        put_f32(&mut buf, 0x18, 1.0);
        put_u32(&mut buf, 0x1C, 0);
        put_f32(&mut buf, 0x20, 4.0);
        put_f32(&mut buf, 0x24, -4.0);
        put_i32(&mut buf, 0x28, -1);
        put_u64(&mut buf, 0x2C, if looping { 1 } else { 0 });
        put_u32(&mut buf, 0x34, 0);
        put_f32(&mut buf, 0x50, 0.0);
        Self(buf)
    }
}

/// v0.6.5: plays a looping or one-shot scripted animation clip on a ped via `PLAY_ENTITY_SCRIPTED_ANIM`.
pub(crate) fn play_scripted_anim(g: &Game<'_>, p: &Ped<'_>, dict: u32, clip: u32, rate: f32, looping: bool) -> bool {
    if dict == 0 || clip == 0 {
        return false;
    }
    let Ok(h) = p.handle() else { return false };
    let args_buf = RawAnimArgs::build(dict, clip, rate, looping);
    let mut a = Args::new();
    a.handle(h).ptr(&args_buf as *const RawAnimArgs);
    call(g, PLAY_ENTITY_SCRIPTED_ANIM, &a, 0).is_some()
}

/// v0.6.5: stops a scripted animation task cleanly on a ped.
#[allow(dead_code)]
pub(crate) fn stop_anim_task(g: &Game<'_>, p: &Ped<'_>, dict: u32, clip: u32) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).u32(dict).u32(clip).f32(-4.0);
    call(g, STOP_ANIM_TASK, &a, 0).is_some()
}

/// v0.6.9: freezes/unfreezes police sighting updates for `p` without clearing wanted stars
/// (`Script_SetWantedFlag10`, IDA 9.5 verified 1.0.2.1).
pub(crate) fn set_police_ignore_player(g: &Game<'_>, p: &Ped<'_>, ignore: bool) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(ignore);
    call(g, SET_POLICE_IGNORE_PLAYER, &a, 0).is_some()
}

/// v0.6.9: reads back whether police-ignore flag (`CWantedComp+0x10 bit 4`) is active on `p`.
pub(crate) fn get_police_ignore_player(g: &Game<'_>, p: &Ped<'_>) -> Option<bool> {
    let h = p.handle().ok()?;
    let mut a = Args::new();
    a.handle(h);
    call(g, GET_POLICE_IGNORE_PLAYER, &a, 1).map(|r| r.bool())
}

/// v0.6.9: toggles `WANTED_IGNORE_CRIMES` so diversion gunfire/explosions don't raise player stars.
pub(crate) fn set_wanted_ignore_crimes(g: &Game<'_>, p: &Ped<'_>, ignore: bool) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(ignore);
    call(g, SET_WANTED_IGNORE_CRIMES, &a, 0).is_some()
}

/// v0.6.9: puts the player's wanted component into Searching/Evading (`searchState = 0`) so the
/// wanted zone stops locking onto the player while the diversion crew keeps police busy!
#[allow(dead_code)]
pub(crate) fn set_wanted_search_evading(g: &Game<'_>, p: &Ped<'_>) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h);
    call(g, SET_WANTED_SEARCH_EVADING, &a, 0).is_some()
}

/// v0.6.9: pins the player's active wanted search zone coordinate to `at` (`sub_143EB66F0`).
pub(crate) fn pin_wanted_search_coord(g: &Game<'_>, p: &Ped<'_>, at: Vec3) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h)
        .vec3(at)
        .i32(0)
        .i32(0)
        .i32(0)
        .u32(0)
        .bool(false);
    call(g, PIN_WANTED_SEARCH_COORD, &a, 1).is_some()
}

/// v0.6.9: fires a real visible projectile (assault rifle round or `WEAPON_RPG` rocket!) from
/// `from` toward `to`, ignoring `ignore_veh` so helicopter/car/boat gunners never hit their own ride.
pub(crate) fn shoot_projectile(
    g: &Game<'_>,
    from: Vec3,
    to: Vec3,
    damage: i32,
    weapon_hash: u32,
    owner: ScriptHandle,
    ignore_veh: ScriptHandle,
) -> bool {
    let mut a = Args::new();
    a.vec3(from)
        .vec3(to)
        .i32(damage)
        .bool(true)
        .u32(weapon_hash)
        .handle(owner)
        .bool(true)
        .f32(-1.0)
        .bool(false)
        .handle(ignore_veh)
        .handle(ScriptHandle::NONE);
    if call(g, SHOOT_BULLET_IGNORE_ENTITY, &a, 0).is_some() {
        return true;
    }
    let mut b = Args::new();
    b.vec3(from)
        .vec3(to)
        .i32(damage)
        .bool(true)
        .u32(weapon_hash)
        .handle(owner)
        .bool(true)
        .f32(-1.0)
        .bool(false);
    call(g, SHOOT_BULLET_BASIC, &b, 0).is_some()
}

/// v0.7.1: puts a ped into crouched stance for `duration_ms` (used by the Dirty Cop's hidden
/// ambush squad waiting behind cover along the rural back-road!).
pub(crate) fn task_crouch(g: &Game<'_>, p: &Ped<'_>, duration_ms: i32) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).i32(duration_ms);
    call(g, TASK_CROUCH, &a, 0).is_some()
}

/// v0.7.1: immediately raises federal 6-star heat (clearing any never-wanted patch, direct ECS
/// `CWantedComp` ignore flags, and script-command police/crime-ignore flags first, unlocking max
/// wanted level 6, and falling back to 5 stars if freeroam scripts clamp 6 so Sgt. Kovacs's
/// ambush or betrayal ALWAYS hits instantaneously!).
pub(crate) fn trigger_six_star_wanted(g: &Game<'_>, me: &viper::Player<'_>) {
    let _ = me.never_wanted(false);
    let _ = me.set_ignored_by_police(false);
    let _ = me.set_ignored_by_everyone(false);
    let _ = set_police_ignore_player(g, me, false);
    let _ = set_wanted_ignore_crimes(g, me, false);
    let _ = g.set_max_wanted_level(6);
    let _ = me.set_wanted_level(6);
    let after6 = me.wanted_level().unwrap_or(0);
    if after6 < 5 {
        let _ = g.set_max_wanted_level(6);
        let _ = me.set_wanted_level(5);
    }
    let final_w = me.wanted_level().unwrap_or(0);
    viper::log!(
        "crime-syndicate: trigger_six_star_wanted after6={after6} final={final_w} maxw={} ign={:?}",
        g.max_wanted_level(),
        me.ignored_by_police().ok()
    );
}

/// v0.8.1: issues `TASK_VEHICLE_TEMP_ACTION` (`0x4CC6_1ED6_3BD6_2311`, action `27` = handbrake stop,
/// `7`/`8` = swerve left/right, `6` = hard brake) on a vehicle driver.
pub(crate) fn vehicle_temp_action(
    g: &Game<'_>,
    drv: &Ped<'_>,
    v: &Vehicle<'_>,
    action: i32,
    duration_ms: i32,
) -> Option<()> {
    let mut a = Args::new();
    a.handle(drv.handle().ok()?)
        .handle(v.handle().ok()?)
        .i32(action)
        .i32(duration_ms);
    call(g, TASK_VEHICLE_TEMP_ACTION, &a, 0).map(|_| ())
}

/// v0.8.1: sets whether a ped can be targeted / auto-locked (`0x16F5_45DA_2066_C11A`, `PedConfigFlag 194`).
/// Pass `false` for all friendly Syndicate NPCs and `true` if Sgt. Kovacs turns hostile/betrays you!
pub(crate) fn set_ped_can_be_targetted(g: &Game<'_>, p: &Ped<'_>, can: bool) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(can);
    let ok = call(g, SET_PED_CAN_BE_TARGETTED, &a, 0).is_some();
    if !ok {
        let _ = p.set_config_flag(194, !can);
    }
    ok
}

/// v0.8.1: sets GTA VI's native weapon-firing block bit 4 (`0xD7E6_EB2F_7F2A_BEB3` -> `PedComponent71 + 1232`),
/// triggering the native "blocked" crosshair dot and stopping shots while aimed at a friendly Syndicate NPC.
pub(crate) fn set_ped_firing_blocked(g: &Game<'_>, p: &Ped<'_>, blocked: bool) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(blocked);
    call(g, SET_PED_FIRING_BLOCKED, &a, 0).is_some()
}

// v0.9.0: Verified GTA VI 1.0.2.1 aircraft flight-ceiling & altitude helpers (matching remove-flight-ceiling).
const GET_ENTITY_HEIGHT_ABOVE_GROUND: u64 = 0x5F70_9C16_F2C4_A451;
const ENABLE_STALL_WARNING_SOUNDS: u64 = 0x9808_304D_3EA6_F829;
const SET_VEHICLE_MAX_SPEED: u64 = 0xD264_EE6C_3356_2751;
const SET_ENTITY_MAX_SPEED: u64 = 0x9268_5101_D5F8_B3BF;
const SET_VEHICLE_ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
const SET_VEHICLE_UNDRIVEABLE: u64 = 0x8EC5_D56B_9177_B454;

pub(crate) fn enable_stall_warning_sounds(g: &Game<'_>, v: &Vehicle<'_>, on: bool) {
    let Ok(h) = v.handle() else { return };
    let mut a = Args::new();
    a.handle(h).bool(on);
    let _ = call(g, ENABLE_STALL_WARNING_SOUNDS, &a, 0);
}

pub(crate) fn set_vehicle_max_speed(g: &Game<'_>, v: &Vehicle<'_>, speed: f32) {
    let Ok(h) = v.handle() else { return };
    let mut a = Args::new();
    a.handle(h).f32(speed);
    let _ = call(g, SET_VEHICLE_MAX_SPEED, &a, 0);
    let mut b = Args::new();
    b.handle(h).f32(speed);
    let _ = call(g, SET_ENTITY_MAX_SPEED, &b, 0);
}

pub(crate) fn set_vehicle_engine_health(g: &Game<'_>, v: &Vehicle<'_>, health: f32) {
    let Ok(h) = v.handle() else { return };
    let mut a = Args::new();
    a.handle(h).f32(health);
    let _ = call(g, SET_VEHICLE_ENGINE_HEALTH, &a, 0);
}

pub(crate) fn set_vehicle_undriveable(g: &Game<'_>, v: &Vehicle<'_>, undriveable: bool) {
    let Ok(h) = v.handle() else { return };
    let mut a = Args::new();
    a.handle(h).bool(undriveable);
    let _ = call(g, SET_VEHICLE_UNDRIVEABLE, &a, 0);
}

pub(crate) fn vehicle_height_above_ground(g: &Game<'_>, v: &Vehicle<'_>) -> Option<f32> {
    let h = v.handle().ok()?;
    let mut a = Args::new();
    a.handle(h).bool(true);
    let r = call(g, GET_ENTITY_HEIGHT_ABOVE_GROUND, &a, 1)?;
    Some(r.f32())
}

// v1.0.0-beta.6: Verified GTA VI 1.0.2.1 real story character Criminal Profile / Temperament natives
// (from noburuboer/gta6-honor-editor & fartcannon420/karma-control).
const GET_CURRENT_PLAYER_ID: u64 = 0x726F_FB79_50D1_EB82;
const GET_STORY_CHARACTER_TEMPERAMENT_VALUE: u64 = 0xDBC5_FD94_E329_B1B7;
const SET_STORY_CHARACTER_TEMPERAMENT_VALUE: u64 = 0x4FA3_A918_D3A6_2600;
const GET_STORY_CHARACTER_TEMPERAMENT_CONDITION: u64 = 0x8E7E_5529_D775_CC9F;
const SET_STORY_CHARACTER_TEMPERAMENT_CONDITION: u64 = 0xB99B_A0E3_611E_FFBB;
const GET_STORY_CHARACTER_TEMPERAMENT_LEVEL: u64 = 0x6FD0_83FF_CF8D_1155;
const SET_CAN_ATTACK_FRIENDLY: u64 = 0xB3B1_CB34_9FF9_C75D;

/// v1.0.0-beta.7: Real-time alignment tone bucket for contextual NPC/driver/soldier speech bubbles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProfileTone {
    /// Professional (`score > -11.0`): respected, composed, tactical.
    Professional,
    /// Hardened / Violent (`-71.0 < score <= -11.0`): gritty street crew.
    Street,
    /// Psycho / Irredeemable (`score <= -71.0 || breaks >= 3`): feared, nervous drivers, unhinged crew.
    Psycho,
}

pub(crate) fn profile_tone_for(score: f32, breaks: i32) -> ProfileTone {
    if breaks >= 3 || score <= -71.0 {
        ProfileTone::Psycho
    } else if score <= -11.0 {
        ProfileTone::Street
    } else {
        ProfileTone::Professional
    }
}

/// Reads the player's real-time GTA VI Criminal Profile tone (falling back to Syndicate alignment).
pub(crate) fn read_profile_tone(g: &Game<'_>, fallback_alignment: i32) -> ProfileTone {
    if let Some((score, breaks, _)) = read_story_temperament(g) {
        profile_tone_for(score, breaks)
    } else if fallback_alignment >= 45 {
        ProfileTone::Psycho
    } else if fallback_alignment <= -12 {
        ProfileTone::Professional
    } else {
        ProfileTone::Street
    }
}

/// Pure GTA VI 1.0.2.1 criminal profile tier label from real temperament score (`-100..=4`) and
/// breaking points (`0..=3`, where `3` = Irredeemable).
pub(crate) fn temperament_tier_label(score: f32, breaks: i32) -> &'static str {
    if breaks >= 3 {
        "Irredeemable"
    } else if score <= -71.0 {
        "Psycho"
    } else if score <= -41.0 {
        "Violent"
    } else if score <= -11.0 {
        "Hardened"
    } else {
        "Professional"
    }
}

/// v1.0.0-beta.7: Safe Psycho floor so Crime Syndicate NEVER trips GTA VI's non-reversible
/// `Irredeemable` breaking-point condition (`breaks >= 3`).
pub(crate) const PSYCHO_SAFE_FLOOR: f32 = -95.0;

/// Pure helper computing the next real GTA VI temperament `(score, breaks)` after a Syndicate
/// alignment delta (`+delta` = more ruthless/psycho -> lowers GTA VI temperament score; `-delta` =
/// more professional/clean -> raises GTA VI temperament score).
///
/// **CRITICAL INVARIANT (`v1.0.0-beta.7`)**:
/// - Crime Syndicate NEVER modifies `breaks` (`SET_STORY_CHARACTER_TEMPERAMENT_CONDITION`) and
///   NEVER pushes the player into `Irredeemable`!
/// - If the player is ALREADY `Irredeemable` (`cur_breaks >= 3`) from their own gameplay, their
///   profile is left completely untouched.
/// - Negative nudges stop strictly at `PSYCHO_SAFE_FLOOR` (`-95.0`, inside `Psycho`).
/// Returns `(new_score, new_breaks, old_label, new_label, tier_changed)`.
pub(crate) fn compute_temperament_nudge(
    cur_score: f32,
    cur_breaks: i32,
    syndicate_delta: i32,
) -> (f32, i32, &'static str, &'static str, bool) {
    let clamped_breaks = cur_breaks.clamp(0, 3);
    let old_label = temperament_tier_label(cur_score, clamped_breaks);
    // Already Irredeemable from the player's own gameplay -> NEVER overwrite!
    if clamped_breaks >= 3 {
        return (cur_score.clamp(-100.0, 4.0), clamped_breaks, old_label, old_label, false);
    }
    let step = -(syndicate_delta as f32) * 0.65;
    let floor = cur_score.min(PSYCHO_SAFE_FLOOR);
    let new_score = (cur_score + step).clamp(floor, 4.0);
    let new_label = temperament_tier_label(new_score, clamped_breaks);
    let changed = old_label != new_label;
    (new_score, clamped_breaks, old_label, new_label, changed)
}

/// Reads the active story protagonist's real GTA VI criminal profile `(score, breaks, tier_label)`.
pub(crate) fn read_story_temperament(g: &Game<'_>) -> Option<(f32, i32, &'static str)> {
    let empty = Args::new();
    let char_id = call(g, GET_CURRENT_PLAYER_ID, &empty, 1)?.i32();
    let mut a = Args::new();
    a.i32(char_id);
    let score = call(g, GET_STORY_CHARACTER_TEMPERAMENT_VALUE, &a, 1)?.f32();
    if !score.is_finite() {
        return None;
    }
    let mut b = Args::new();
    b.i32(char_id);
    let breaks = call(g, GET_STORY_CHARACTER_TEMPERAMENT_CONDITION, &b, 1)
        .map(|r| r.i32().clamp(0, 3))
        .unwrap_or(0);
    let mut c = Args::new();
    c.i32(char_id);
    let _level = call(g, GET_STORY_CHARACTER_TEMPERAMENT_LEVEL, &c, 1);
    Some((score.clamp(-100.0, 4.0), breaks, temperament_tier_label(score, breaks)))
}

/// Nudges the active story protagonist's real GTA VI criminal profile gradually based on a
/// Syndicate action (`syndicate_delta > 0` = ruthless/ransom -> Psycho; `< 0` = clean -> Professional).
/// NEVER triggers `Irredeemable` and NEVER modifies `SET_STORY_CHARACTER_TEMPERAMENT_CONDITION`!
/// Returns `(new_score, new_breaks, new_label, tier_changed)`.
pub(crate) fn nudge_story_temperament(
    g: &Game<'_>,
    syndicate_delta: i32,
) -> Option<(f32, i32, &'static str, bool)> {
    let empty = Args::new();
    let char_id = call(g, GET_CURRENT_PLAYER_ID, &empty, 1)?.i32();
    let (cur_score, cur_breaks, _) = read_story_temperament(g)?;
    if syndicate_delta == 0 || cur_breaks >= 3 {
        return Some((cur_score, cur_breaks, temperament_tier_label(cur_score, cur_breaks), false));
    }
    let (new_score, new_breaks, _old_lbl, new_lbl, changed) =
        compute_temperament_nudge(cur_score, cur_breaks, syndicate_delta);
    if (new_score - cur_score).abs() > 1e-4 {
        let mut a = Args::new();
        a.i32(char_id).f32(new_score);
        let _ = call(g, SET_STORY_CHARACTER_TEMPERAMENT_VALUE, &a, 0);
    }
    let _ = SET_STORY_CHARACTER_TEMPERAMENT_CONDITION; // intentionally never written by mod!
    Some((new_score, new_breaks, new_lbl, changed))
}

/// Sets whether `p` is allowed to attack friendly/companion peds (`SET_CAN_ATTACK_FRIENDLY`).
/// v1.0.0-beta.19: `ENTITY::APPLY_FORCE_TO_ENTITY` (verified 1.0.2.1 `viper-layout/game.rs:2833`).
const APPLY_FORCE_TO_ENTITY: u64 = 0xCCC0_F63B_0EA1_70A2;

pub(crate) fn apply_force_to_vehicle(
    g: &Game<'_>,
    v: &Vehicle<'_>,
    force: Vec3,
    offset: Vec3,
    relative: bool,
) -> bool {
    if !force.is_finite() || !offset.is_finite() {
        return false;
    }
    let Ok(vh) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(vh)
        .u32(0) // Force::Force
        .vec3(force)
        .vec3(offset)
        .i32(0)
        .bool(relative)
        .bool(false)
        .bool(relative)
        .bool(false)
        .bool(true);
    call(g, APPLY_FORCE_TO_ENTITY, &a, 0).is_some()
}

/// v1.0.0-beta.19: `VEHICLE::CONTROL_LANDING_GEAR(veh, state)` — `1` = retract, `2` = deploy.
/// Safely returns `false` if hash is absent on a build.
const CONTROL_LANDING_GEAR: u64 = 0xCFC8_BE9A_5E1F_E575;
/// v1.0.0-beta.21: `VEHICLE::SET_HELI_BLADES_FULL_SPEED(veh)` — instant full rotor RPM on air spawns.
const SET_HELI_BLADES_FULL_SPEED: u64 = 0xA178_472E_BB8A_E60D;
/// v1.0.0-beta.21: `VEHICLE::SET_VEHICLE_FORWARD_SPEED(veh, speed)` — clean initial cruise speed.
const SET_VEHICLE_FORWARD_SPEED: u64 = 0xAB54_A438_726D_25D5;
/// v1.0.0-beta.22: `VEHICLE::SET_VEHICLE_HANDBRAKE(veh, toggle)` — release idle/parking brake during runway rolls.
const SET_VEHICLE_HANDBRAKE: u64 = 0x6847_8556_8EF2_6A22;
/// v1.0.0-beta.22: `CAM::GET_FOLLOW_VEHICLE_CAM_VIEW_MODE()` — `4` = First Person view.
const GET_FOLLOW_VEHICLE_CAM_VIEW_MODE: u64 = 0xA4FF_579A_C0E3_AAAE;
/// v1.0.0-beta.24: `VEHICLE::SET_VEHICLE_ALLOW_HOMING_MISSLE_LOCKON(veh, allow)` — enables jet
/// homing missile lock-on for mission target vehicles.
const SET_VEHICLE_ALLOW_HOMING_LOCKON: u64 = 0x407D_C5E9_7DB1_A4D3;
/// v1.0.0-beta.24: `PED::SET_PED_COMBAT_ATTRIBUTES(ped, attrIndex, enabled)`.
const SET_PED_COMBAT_ATTRIBUTES: u64 = 0x9F77_9473_0795_E019;
/// v1.0.0-beta.24: `PED::SET_PED_COMBAT_RANGE(ped, range)` (`2` = Far).
const SET_PED_COMBAT_RANGE: u64 = 0x3C60_6747_B23E_497B;
/// v1.0.0-beta.24: `PED::SET_PED_ACCURACY(ped, accuracy)` (`0..=100`).
const SET_PED_ACCURACY: u64 = 0x7AEF_B85C_1D49_DEB6;
/// v1.0.0-beta.24: `ENTITY::SET_ENTITY_AS_MISSION_ENTITY(ent, p1, p2)` — prevents ambient stream-out.
const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xAD73_8C30_85FE_7E11;
/// v1.0.0-beta.25: `PLAYER::SET_MAX_WANTED_LEVEL(max)` — suppresses VCIA restricted-zone stars cleanly.
const SET_MAX_WANTED_LEVEL: u64 = 0xAA5F_02DB_48D7_04B9;
/// v1.0.0-beta.25: `PED::SET_PED_SEEING_RANGE(ped, range)` — lets chopper gunners spot police at 350 m.
const SET_PED_SEEING_RANGE: u64 = 0xF29C_F591_C4BF_6CEE;
/// v1.0.0-beta.25: `TASK::TASK_PLANE_MISSION` — native GTA plane waypoint AI.
const TASK_PLANE_MISSION: u64 = 0x2370_3CD1_54E8_3B88;
/// v1.0.0-beta.25: `TASK::TASK_PLANE_LAND` — native GTA plane runway landing AI.
const TASK_PLANE_LAND: u64 = 0xBF19_721F_A34D_32C0;
/// v1.0.0-beta.25: `HUD::THEFEED_FLUSH_QUEUE` — clears queued feed notifications on op death/abort.
const THEFEED_FLUSH_QUEUE: u64 = 0xA8FD_B297_A8D2_5FBA;
/// v1.0.0-beta.27: `VEHICLE::SET_VEHICLE_DOORS_LOCKED_FOR_PLAYER(veh, player, toggle)`.
const SET_VEHICLE_DOORS_LOCKED_FOR_PLAYER: u64 = 0x517A_AF68_4BB5_0CD1;

/// v1.0.0-beta.23: Verified GTA VI `1.0.2.1` landing gear control via the game's real
/// `GetVehicleLandingGearComponent` (`0x140575280`) + `LandingGear_GetState` (`0x141841490`) +
/// `LandingGear_SetState` (`0x141841340`) — same prologue-verified path used by VIper Multiplayer!
/// `LandingGear_SetState` takes `3` to retract and `2` to deploy.
pub(crate) fn set_landing_gear_retracted(v: &Vehicle<'_>, retract: bool) -> bool {
    use core::sync::atomic::{AtomicU8, Ordering};
    use viper_rt::link::game_addr;
    const GET_LG_RVA: u32 = 0x0057_5280;
    const GET_LG_SIG: &[u8] = &[0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x23, 0x81, 0xE1];
    const GET_STATE_RVA: u32 = 0x0184_1490;
    const GET_STATE_SIG: &[u8] = &[0x31, 0xC0, 0x85, 0xC9, 0x74, 0x14, 0x83, 0xC2, 0xFB, 0x83, 0xFA, 0x08, 0x77, 0x0C, 0x89, 0xD0];
    const SET_STATE_RVA: u32 = 0x0184_1340;
    const SET_STATE_SIG: &[u8] = &[0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCE, 0x89, 0xD7];
    const ENT_ID_OFF: usize = 0x9C;
    static STATE: AtomicU8 = AtomicU8::new(0);
    let ok = match STATE.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            // SAFETY: checks fixed code bytes in loaded game image once.
            let m = unsafe {
                core::slice::from_raw_parts(game_addr(GET_LG_RVA) as *const u8, GET_LG_SIG.len()) == GET_LG_SIG
                    && core::slice::from_raw_parts(game_addr(GET_STATE_RVA) as *const u8, GET_STATE_SIG.len()) == GET_STATE_SIG
                    && core::slice::from_raw_parts(game_addr(SET_STATE_RVA) as *const u8, SET_STATE_SIG.len()) == SET_STATE_SIG
            };
            STATE.store(if m { 1 } else { 2 }, Ordering::Relaxed);
            m
        }
    };
    let veh = v.address();
    if !ok || veh < 0x1_0000 {
        return false;
    }
    // SAFETY: live vehicle pointer from game pool; prologues verified for all 3 functions.
    unsafe {
        let ecs_id = core::ptr::read_volatile((veh + ENT_ID_OFF) as *const u32);
        let get_lg: extern "C" fn(u32) -> usize = core::mem::transmute(game_addr(GET_LG_RVA));
        let lg = get_lg(ecs_id);
        if lg < 0x1_0000 {
            return false;
        }
        let get_st: extern "C" fn(u32, u32) -> u32 = core::mem::transmute(game_addr(GET_STATE_RVA));
        let cur = get_st(
            core::ptr::read_volatile((lg + 20) as *const u32),
            core::ptr::read_volatile((lg + 64) as *const u32),
        );
        let is_retracted = cur == 1 || cur == 3;
        if retract != is_retracted {
            let set_st: extern "C" fn(usize, i32) -> u8 = core::mem::transmute(game_addr(SET_STATE_RVA));
            let _ = set_st(lg, if retract { 3 } else { 2 });
        }
        true
    }
}

pub(crate) fn control_landing_gear(g: &Game<'_>, v: &Vehicle<'_>, state: i32) -> bool {
    // Call native `CONTROL_LANDING_GEAR` ONLY (no instant `LandingGear_SetState(3)` snap fallback!)
    // and log the result so we can verify animated retraction on 1.0.2.1.
    let ok = if let Ok(vh) = v.handle() {
        let mut a = Args::new();
        a.handle(vh).i32(state);
        call(g, CONTROL_LANDING_GEAR, &a, 0).is_some()
    } else {
        false
    };
    viper::log!("crime-syndicate skyfall: CONTROL_LANDING_GEAR(state={state}) -> {ok}");
    ok
}

pub(crate) fn set_heli_blades_full_speed(g: &Game<'_>, v: &Vehicle<'_>) -> bool {
    let Ok(vh) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(vh);
    call(g, SET_HELI_BLADES_FULL_SPEED, &a, 0).is_some()
}

pub(crate) fn set_vehicle_forward_speed(g: &Game<'_>, v: &Vehicle<'_>, speed_mps: f32) -> bool {
    if !speed_mps.is_finite() {
        return false;
    }
    let Ok(vh) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(vh).f32(speed_mps);
    call(g, SET_VEHICLE_FORWARD_SPEED, &a, 0).is_some()
}

pub(crate) fn set_vehicle_handbrake(g: &Game<'_>, v: &Vehicle<'_>, on: bool) -> bool {
    let Ok(vh) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(vh).bool(on);
    call(g, SET_VEHICLE_HANDBRAKE, &a, 0).is_some()
}

pub(crate) fn follow_vehicle_cam_view_mode(g: &Game<'_>) -> Option<i32> {
    let a = Args::new();
    call(g, GET_FOLLOW_VEHICLE_CAM_VIEW_MODE, &a, 1).map(|r| r.i32())
}

pub(crate) fn set_vehicle_allow_homing_lockon(g: &Game<'_>, v: &Vehicle<'_>, allow: bool) -> bool {
    let Ok(vh) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(vh).bool(allow);
    call(g, SET_VEHICLE_ALLOW_HOMING_LOCKON, &a, 0).is_some()
}

pub(crate) fn set_entity_as_mission_entity(g: &Game<'_>, h: ScriptHandle) -> bool {
    let mut a = Args::new();
    a.handle(h).bool(true).bool(true);
    call(g, SET_ENTITY_AS_MISSION_ENTITY, &a, 0).is_some()
}

/// Configures a seated vehicle combatant (gunner or enemy pilot/driver) so they stay inside their
/// vehicle (`BF_CanLeaveVehicle(3) = false`), use vehicle weapons/drivebys (`BF_CanUseVehicles(1)`,
/// `BF_CanDoDrivebys(2)`, `BF_UseVehicleAttack(52)`, `BF_UseVehicleAttackIfVehicleHasMountedGuns(53)`),
/// always fight (`BF_AlwaysFight(46)`), see targets up to `350 m`, and shoot accurately at long range!
pub(crate) fn configure_vehicle_gunner(g: &Game<'_>, p: &Ped<'_>, accuracy: i32) {
    fighter(g, p);
    let Ok(h) = p.handle() else { return };
    for &(attr, val) in &[
        (1i32, true),  // BF_CanUseVehicles
        (2, true),     // BF_CanDoDrivebys
        (3, false),    // BF_CanLeaveVehicle = false
        (46, true),    // BF_AlwaysFight
        (52, true),    // BF_UseVehicleAttack
        (53, true),    // BF_UseVehicleAttackIfVehicleHasMountedGuns
    ] {
        let mut a = Args::new();
        a.handle(h).i32(attr).bool(val);
        let _ = call(g, SET_PED_COMBAT_ATTRIBUTES, &a, 0);
    }
    let mut sr = Args::new();
    sr.handle(h).f32(350.0);
    let _ = call(g, SET_PED_SEEING_RANGE, &sr, 0);
    let mut r = Args::new();
    r.handle(h).i32(2); // Far combat range
    let _ = call(g, SET_PED_COMBAT_RANGE, &r, 0);
    let mut acc = Args::new();
    acc.handle(h).i32(accuracy.clamp(10, 100));
    let _ = call(g, SET_PED_ACCURACY, &acc, 0);
}

pub(crate) fn set_max_wanted_level(g: &Game<'_>, max_stars: i32) -> bool {
    let mut a = Args::new();
    a.i32(max_stars.clamp(0, 5));
    call(g, SET_MAX_WANTED_LEVEL, &a, 0).is_some()
}

pub(crate) fn flush_thefeed_queue(g: &Game<'_>) -> bool {
    let a = Args::new();
    call(g, THEFEED_FLUSH_QUEUE, &a, 0).is_some()
}

pub(crate) fn set_vehicle_doors_locked_for_player(g: &Game<'_>, v: &Vehicle<'_>, locked: bool) -> bool {
    let Ok(vh) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(vh).i32(0).bool(locked);
    call(g, SET_VEHICLE_DOORS_LOCKED_FOR_PLAYER, &a, 0).is_some()
}

/// Issues native `TASK_PLANE_MISSION` (mission mode `4` = GotoCoord) to fly an aircraft smoothly
/// toward an invisible 3D waypoint using RAGE's built-in pilot AI! Returns `false` if unavailable.
pub(crate) fn plane_mission_goto(
    g: &Game<'_>,
    pilot: &Ped<'_>,
    plane: &Vehicle<'_>,
    dest: Vec3,
    speed_mps: f32,
) -> bool {
    let (Ok(ph), Ok(vh)) = (pilot.handle(), plane.handle()) else { return false };
    let mut a = Args::new();
    a.handle(ph)
        .handle(vh)
        .handle(ScriptHandle::NONE)
        .handle(ScriptHandle::NONE)
        .vec3(dest)
        .i32(4) // Mission: GotoCoord
        .f32(speed_mps.clamp(25.0, 110.0))
        .f32(45.0) // target reached dist
        .f32(-1.0) // auto heading
        .f32(120.0) // max altitude over terrain (FLOAT in RAGE!)
        .f32(40.0) // min altitude over terrain (FLOAT in RAGE!)
        .bool(true); // precise
    call(g, TASK_PLANE_MISSION, &a, 0).is_some()
}

/// Issues native `TASK_PLANE_LAND` to land a plane naturally on a runway strip.
pub(crate) fn plane_land(
    g: &Game<'_>,
    pilot: &Ped<'_>,
    plane: &Vehicle<'_>,
    runway_start: Vec3,
    runway_end: Vec3,
) -> bool {
    let (Ok(ph), Ok(vh)) = (pilot.handle(), plane.handle()) else { return false };
    let mut a = Args::new();
    a.handle(ph).handle(vh).vec3(runway_start).vec3(runway_end);
    call(g, TASK_PLANE_LAND, &a, 0).is_some()
}

pub(crate) fn set_can_attack_friendly(g: &Game<'_>, p: &Ped<'_>, can: bool) -> bool {
    let Ok(h) = p.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(can).bool(false);
    call(g, SET_CAN_ATTACK_FRIENDLY, &a, 0).is_some()
}

/// Verified GTA VI 1.0.2.1 Part 2 native hashes (supplied by maintainer).
const ATTACH_ENTITY_TO_ENTITY: u64 = 0x54F8_6920_9464_42C7;
const DETACH_ENTITY: u64 = 0x4071_352C_9B32_1629;
const SET_VEHICLE_DOOR_OPEN: u64 = 0x5B98_DBED_AAF3_1C6D;

/// Verified projectile hashes kept stubbed at `0` until argument signatures are confirmed.
#[allow(dead_code)]
const REMOVE_ALL_PROJECTILES_OF_TYPE: u64 = 0; // 0x2E5EA8FE0EB8929E
#[allow(dead_code)]
const EXPLODE_PROJECTILES: u64 = 0; // 0x2A22DD533106013E

/// Attaches `entity` to `target` at local offset `offset` and rotation `rot` (**in radians**).
pub(crate) fn attach_entity_to_entity(
    g: &Game<'_>,
    entity: ScriptHandle,
    target: ScriptHandle,
    bone_index: i32,
    offset: Vec3,
    rot: Vec3,
) -> bool {
    let mut a = Args::new();
    a.handle(entity)
        .handle(target)
        .i32(bone_index)
        .vec3(offset)
        .vec3(rot)
        .bool(false) // p9
        .bool(false) // useSoftPinning
        .bool(false) // collision
        .bool(true)  // isPed
        .i32(2)      // rotationOrder
        .bool(true); // syncRot
    call(g, ATTACH_ENTITY_TO_ENTITY, &a, 0).is_some()
}

/// Detaches a previously attached entity cleanly (`dynamic = false, collision = false`).
pub(crate) fn detach_entity(g: &Game<'_>, entity: ScriptHandle) -> bool {
    let mut a = Args::new();
    a.handle(entity).bool(false).bool(false);
    call(g, DETACH_ENTITY, &a, 0).is_some()
}

/// Opens a vehicle door (`door_idx = 0` front-left / cabin door).
pub(crate) fn set_vehicle_door_open(
    g: &Game<'_>,
    v: &Vehicle<'_>,
    door_idx: i32,
    loose: bool,
    open_instantly: bool,
) -> bool {
    let Ok(vh) = v.handle() else { return false };
    let mut a = Args::new();
    a.handle(vh).i32(door_idx).bool(loose).bool(open_instantly);
    call(g, SET_VEHICLE_DOOR_OPEN, &a, 0).is_some()
}

/// Activates a scripted exterior cinematic camera using VIper's verified `create_camera` +
/// `render_cameras` API, aiming from `pos` toward `target_pos`.
pub(crate) fn create_exterior_cam(
    g: &Game<'_>,
    pos: Vec3,
    target_pos: Vec3,
    fov: f32,
) -> bool {
    let d = Vec3::new(target_pos.x - pos.x, target_pos.y - pos.y, target_pos.z - pos.z);
    let horiz = crate::sqrt_f32(d.x * d.x + d.y * d.y).max(0.001);
    let rot = viper_rt::math::Rotation {
        pitch: crate::empire::approx_atan2(d.z, horiz),
        roll: 0.0,
        yaw: crate::empire::approx_atan2(-d.x, d.y),
    };
    if let Ok(cam) = g.create_camera(pos, rot, fov) {
        let _ = g.render_cameras(&cam, 450);
        return true;
    }
    false
}

/// Restores normal gameplay camera smoothly via VIper's verified `stop_rendering_cameras` API.
pub(crate) fn restore_gameplay_cam(g: &Game<'_>) {
    let _ = g.stop_rendering_cameras(400);
}
