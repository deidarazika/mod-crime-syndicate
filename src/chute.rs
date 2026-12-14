//! v0.3.17: parachutes for everyone aboard, the way the game gives them.
//!
//! The game gives a parachute through `Ped_GiveParachute` (CPed*, bool equip_pack, u32 tint,
//! u32 source; game+0xD30540, the path its own give command uses with source 8). That call adds the
//! ped's chute component, the "Parachute" item, and (with `equip_pack`) asks for the pack object
//! worn on the back. Given to the player, it also gives one to every member of the player's group
//! (a deferred closure over the group, game+0x2FE6940): that is how Lucia gets one when you do.
//!
//! When any ped with a pack leaves an airborne vehicle (`TASK_LEAVE_VEHICLE` with flag `0x10` so
//! `TaskExitVehicle` skips state 6 "wait for vehicle to stop"), the game's shared "ped left a
//! vehicle" step (`Ped_OnLeaveVehicle_Finish`, game+0x78DAA0) starts its skydive
//! (`Ped_StartSkydiveFromVehicle`, game+0x1B7BB80). NPCs never press a ripcord button on their
//! own, so `FORCE_PED_TO_OPEN_PARACHUTE` (`0xF4B8DDDEE91BD17F`, `Ped_SetDeployParachute(ped, 1,
//! 100)`) moves their movement root (`TaskT46`) into state 4 (`TaskT14_Parachute` -> `TaskT68`),
//! which deploys the canopy and glides them safely down. An inventory item alone (0.3.15) creates
//! no chute component/pack, so an NPC given only the item never skydives or opens a canopy. The
//! player's group never includes the crew (they follow by task), so each one aboard gets their own
//! call.
//!
//! Every call is behind a check of the function's first bytes; on another game build nothing is
//! called and the bail-out keeps the 0.3.15 drop-off.

use core::sync::atomic::{AtomicU8, Ordering};

use viper::Ped;
use viper_rt::link::game_addr;

struct Site {
    rva: u32,
    sig: &'static [u8],
}

/// `bool Ped_GiveParachute(CPed*, bool equip_pack, u32 tint, u32 source)`.
const GIVE: Site = Site { rva: 0x00D3_0540, sig: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xec, 0x58, 0x02, 0x00, 0x00, 0x48, 0x89, 0xcf] };
/// `CEntity* Ped_GetChutePack(u32 ecs id)`: the pack on the ped's back, or null.
const GET_PACK: Site = Site { rva: 0x050A_1750, sig: &[0x56, 0x48, 0x83, 0xec, 0x20, 0xba, 0xd3, 0x4d, 0xd8, 0xe7] };
/// `bool Ped_IsSkydiving(CPed*)`.
const IS_SKYDIVING: Site = Site { rva: 0x04EA_D890, sig: &[0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x85, 0xc9, 0x74, 0x3a, 0x8b, 0x89, 0x9c, 0x00, 0x00, 0x00] };
/// `i32 Ped_GetParachuteState(CPed*)`: -1 none, 0 free fall, 1.. canopy (deploying, open, landing).
const STATE: Site = Site { rva: 0x0214_5540, sig: &[0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x85, 0xc9, 0x74, 0x30, 0x48, 0x89, 0xce, 0x8b, 0x89, 0x9c, 0x00, 0x00, 0x00] };
/// The source the game's give command passes.
const GIVE_SOURCE: u32 = 8;
/// The ped's ECS id.
const PED_ECS_ID: usize = 0x9C;

/// Whether every site matches this game build (checked once).
fn sites_ok() -> bool {
    static OK: AtomicU8 = AtomicU8::new(0);
    match OK.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            // SAFETY: reads the game's code bytes.
            let ok = [&GIVE, &GET_PACK, &IS_SKYDIVING, &STATE]
                .iter()
                .all(|s| unsafe { core::slice::from_raw_parts(game_addr(s.rva) as *const u8, s.sig.len()) } == s.sig);
            if !ok {
                viper::log!("crime-syndicate: parachute functions not found in this game build: crew parachutes off");
            }
            OK.store(if ok { 1 } else { 2 }, Ordering::Relaxed);
            ok
        }
    }
}

fn ecs(p: &Ped<'_>) -> u32 {
    // SAFETY: a live ped from the game's pool; the id sits in the entity header.
    unsafe { core::ptr::read_volatile((p.address() + PED_ECS_ID) as *const u32) }
}

/// Gives `p` a parachute with its pack through the game's own give. For the player this also
/// gives one to the player's group (Lucia). Returns false when the game build doesn't match.
pub(crate) fn give(p: &Ped<'_>) -> bool {
    if !sites_ok() || !p.is_alive() {
        return false;
    }
    if has_pack(p) {
        return true;
    }
    // SAFETY: prologue checked; a live CPed, on the game thread (mod timers run there).
    unsafe {
        let f: extern "C" fn(usize, u8, u32, u32) -> u8 = core::mem::transmute(game_addr(GIVE.rva));
        f(p.address(), 1, 0, GIVE_SOURCE);
    }
    true
}

/// Whether `p` wears the pack (the game creates it a moment after [`give`]). Only a ped with the
/// pack skydives when leaving an aircraft in flight.
pub(crate) fn has_pack(p: &Ped<'_>) -> bool {
    if !sites_ok() {
        return false;
    }
    // SAFETY: prologue checked; a live ped's ECS id.
    unsafe {
        let f: extern "C" fn(u32) -> usize = core::mem::transmute(game_addr(GET_PACK.rva));
        f(ecs(p)) != 0
    }
}

/// `(skydiving, parachute state)` of `p` for the log: state -1 none, 0 free fall, 1.. canopy.
pub(crate) fn state(p: &Ped<'_>) -> Option<(bool, i32)> {
    if !sites_ok() {
        return None;
    }
    // SAFETY: prologues checked; a live CPed, on the game thread.
    unsafe {
        let sky: extern "C" fn(usize) -> u8 = core::mem::transmute(game_addr(IS_SKYDIVING.rva));
        let st: extern "C" fn(usize) -> i64 = core::mem::transmute(game_addr(STATE.rva));
        Some((sky(p.address()) != 0, st(p.address()) as i32))
    }
}

/// Minimum height above terrain/water (m) to run airborne parachute deployment.
pub(crate) const AIRBORNE_MIN_AGL_M: f32 = 12.0;
/// Delay (ms) after becoming airborne before calling `TASK_PARACHUTE` (clears heli rotors).
pub(crate) const TASK_PARACHUTE_ROTOR_DELAY_MS: u64 = 600;
/// Throttle interval (ms) between `FORCE_PED_TO_OPEN_PARACHUTE` / `TASK_PARACHUTE` retries.
pub(crate) const CHUTE_RETRY_MS: u64 = 2_500;

/// Pure decision returned by [`decide_airborne_chute`] for an airborne follower/partner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AirborneChuteAction {
    /// No action needed (already under canopy `st >= 1`, too low, or throttled).
    None,
    /// Equip parachute component + pack via `Ped_GiveParachute`.
    GivePack,
    /// Ped is skydiving / free-falling (`st == 0`): deploy canopy via `FORCE_PED_TO_OPEN_PARACHUTE`.
    OpenParachute,
    /// Ped fell out without entering skydive (`!sky && st < 0`, `>= 600 ms` airborne): call `TASK_PARACHUTE`.
    TaskParachute,
}

/// Pure, unit-tested airborne parachute state machine shared by `tick_backup` and `follow_boss_out`.
pub(crate) fn decide_airborne_chute(
    agl: f32,
    has_pack: bool,
    chute_state: Option<(bool, i32)>,
    airborne_ms: u64,
    since_last_cmd_ms: Option<u64>,
) -> AirborneChuteAction {
    if agl <= AIRBORNE_MIN_AGL_M {
        return AirborneChuteAction::None;
    }
    let (sky, st) = chute_state.unwrap_or((false, -1));
    // Never interrupt an active deploying / open / landing TaskT68 canopy!
    if st >= 1 {
        return AirborneChuteAction::None;
    }
    if !has_pack {
        return AirborneChuteAction::GivePack;
    }
    if since_last_cmd_ms.is_some_and(|dt| dt < CHUTE_RETRY_MS) {
        return AirborneChuteAction::None;
    }
    if sky && st == 0 {
        return AirborneChuteAction::OpenParachute;
    }
    if !sky && st < 0 {
        if airborne_ms >= TASK_PARACHUTE_ROTOR_DELAY_MS {
            return AirborneChuteAction::TaskParachute;
        }
        return AirborneChuteAction::None;
    }
    if st == 0 {
        return AirborneChuteAction::OpenParachute;
    }
    AirborneChuteAction::None
}

/// Runs one unified airborne parachute deploy step on `p` (`own_car.is_none() && agl > 12 m`).
/// Updates `*last_cmd_ms` whenever a deploy/task command is issued; returns the action taken.
pub(crate) fn step_airborne_parachute(
    g: &viper::Game<'_>,
    p: &Ped<'_>,
    agl: f32,
    airborne_since_ms: u64,
    last_cmd_ms: &mut Option<u64>,
    now: u64,
) -> AirborneChuteAction {
    let pack = has_pack(p);
    let st = state(p);
    let airborne_ms = now.saturating_sub(airborne_since_ms);
    let since_cmd = last_cmd_ms.map(|t| now.saturating_sub(t));
    let act = decide_airborne_chute(agl, pack, st, airborne_ms, since_cmd);
    match act {
        AirborneChuteAction::None => {}
        AirborneChuteAction::GivePack => {
            let ok = give(p);
            viper::log!(
                "crime-syndicate: chute: {:#x} airborne (agl {agl:.0} m) equipped pack -> {ok}",
                p.address()
            );
        }
        AirborneChuteAction::OpenParachute => {
            let r = crate::natives::open_parachute(g, p);
            *last_cmd_ms = Some(now);
            viper::log!(
                "crime-syndicate: chute: {:#x} open_parachute (agl {agl:.0} m, state {st:?}) -> {r:?}",
                p.address()
            );
        }
        AirborneChuteAction::TaskParachute => {
            let r = crate::natives::task_parachute(g, p);
            *last_cmd_ms = Some(now);
            viper::log!(
                "crime-syndicate: chute: {:#x} task_parachute (agl {agl:.0} m, airborne {airborne_ms} ms, state {st:?}) -> {r:?}",
                p.address()
            );
        }
    }
    act
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn airborne_chute_state_machine_never_interrupts_canopy_and_throttles_retries() {
        // Below 12 m AGL: never deploy.
        assert_eq!(decide_airborne_chute(10.0, false, Some((false, -1)), 2_000, None), AirborneChuteAction::None);
        // Active canopy (st >= 1): NEVER interrupt!
        assert_eq!(decide_airborne_chute(80.0, true, Some((true, 1)), 5_000, None), AirborneChuteAction::None);
        assert_eq!(decide_airborne_chute(40.0, true, Some((true, 2)), 5_000, None), AirborneChuteAction::None);
        // Missing pack while airborne: equip pack first.
        assert_eq!(decide_airborne_chute(50.0, false, Some((false, -1)), 200, None), AirborneChuteAction::GivePack);
        // Free-falling without skydive (!sky, st < 0): wait 600 ms rotor clearance, then TaskParachute.
        assert_eq!(decide_airborne_chute(50.0, true, Some((false, -1)), 400, None), AirborneChuteAction::None);
        assert_eq!(decide_airborne_chute(50.0, true, Some((false, -1)), 600, None), AirborneChuteAction::TaskParachute);
        // Throttled for 2.5 s after TaskParachute.
        assert_eq!(decide_airborne_chute(45.0, true, Some((false, -1)), 1_200, Some(1_000)), AirborneChuteAction::None);
        assert_eq!(decide_airborne_chute(45.0, true, Some((false, -1)), 3_200, Some(2_500)), AirborneChuteAction::TaskParachute);
        // Skydiving (sky, st == 0): OpenParachute immediately (if not throttled).
        assert_eq!(decide_airborne_chute(60.0, true, Some((true, 0)), 500, None), AirborneChuteAction::OpenParachute);
        assert_eq!(decide_airborne_chute(55.0, true, Some((true, 0)), 1_500, Some(1_000)), AirborneChuteAction::None);
        assert_eq!(decide_airborne_chute(55.0, true, Some((true, 0)), 3_000, Some(2_500)), AirborneChuteAction::OpenParachute);
    }
}
