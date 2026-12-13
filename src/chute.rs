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
