//! v0.3.19: outside third-person helicopter passenger camera via GTA VI's own camera decision tree.
//!
//! When the player rides as a passenger in a vehicle, GTA VI's camera condition
//! `CamCond_IsPlayerPassengerInVehicle` (`game+0x2102740`) returns `true`, selecting the cramped
//! interior cabin passenger camera right above the ped's head. Inside that same condition, the
//! game checks bool property `0x57A93D1E` on the local player ped's property bag
//! (`Ped_GetPropertyBagComp` -> `comp + 0x40`, the same flag `TaskPlayerInVehicle_StateShuffle`
//! sets at `game+0x4ACC35C` and clears at `game+0x4ACC560`): when `0x57A93D1E == 1`, the condition
//! returns `false` and the game's own gameplay camera director smoothly uses the normal outside
//! third-person follow-vehicle/follow-heli camera (keeping native right-stick/mouse orbit,
//! collision, and first-person toggle intact).
//!
//! Every direct call checks the target function's prologue bytes once; on another game build
//! nothing is called.

use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use viper::Ped;
use viper_rt::link::game_addr;

struct Site {
    rva: u32,
    sig: &'static [u8],
}

/// `void* Ped_GetPropertyBagComp(u32 ecs_id)`.
const GET_BAG_COMP: Site = Site {
    rva: 0x04E6_EA40,
    sig: &[0x89, 0xc8, 0x25, 0x00, 0x00, 0x3e, 0x00, 0x3d, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3a, 0x81, 0xe1],
};
/// `void PropBag_SetBool(void* bag, u32 key, const u8* val, u16 flags)` (flags = `0x8000`).
const BAG_SET_BOOL: Site = Site {
    rva: 0x0026_4AC0,
    sig: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x68],
};
/// `bool PropBag_HasKey(void* bag, u32 key)`.
const BAG_HAS_KEY: Site = Site {
    rva: 0x0044_D3A0,
    sig: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28],
};
/// `void PropBag_RemoveKey(void* bag, u32 key)`.
const BAG_REMOVE_KEY: Site = Site {
    rva: 0x0021_91E0,
    sig: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28],
};

/// Ped ECS id field offset inside `CPed` (`+0x9C`).
const PED_ECS_ID: usize = 0x9C;
/// PropertyBag offset inside `PedPropertyBagComp` (`PropBagComp_Bag` = `comp + 0x40`).
const BAG_OFFSET: usize = 0x40;
/// Property key read by `CamCond_IsPlayerPassengerInVehicle` (`game+0x2102740`).
const PROP_USE_OUTSIDE_VEH_CAM: u32 = 0x57A9_3D1E;
const PROP_FLAGS: u16 = 0x8000;

/// Tracks whether Crime Syndicate currently holds `PROP_USE_OUTSIDE_VEH_CAM` active so we only
/// remove what we set (never interfering with the game's own seat-shuffle task).
static APPLIED: AtomicBool = AtomicBool::new(false);

fn sites_ok() -> bool {
    static OK: AtomicU8 = AtomicU8::new(0);
    match OK.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            // SAFETY: reads code bytes from the loaded game image.
            let ok = [&GET_BAG_COMP, &BAG_SET_BOOL, &BAG_HAS_KEY, &BAG_REMOVE_KEY]
                .iter()
                .all(|s| unsafe { core::slice::from_raw_parts(game_addr(s.rva) as *const u8, s.sig.len()) } == s.sig);
            if !ok {
                viper::log!("crime-syndicate: heli outside-cam property bag functions not found on this build");
            }
            OK.store(if ok { 1 } else { 2 }, Ordering::Relaxed);
            ok
        }
    }
}

fn ped_bag(p: &Ped<'_>) -> Option<usize> {
    if !sites_ok() || !p.is_alive() {
        return None;
    }
    // SAFETY: live ped pointer from the game pool; prologue checked for `GET_BAG_COMP`.
    unsafe {
        let ecs_id = core::ptr::read_volatile((p.address() + PED_ECS_ID) as *const u32);
        let get_comp: extern "C" fn(u32) -> usize = core::mem::transmute(game_addr(GET_BAG_COMP.rva));
        let comp = get_comp(ecs_id);
        (comp != 0).then_some(comp + BAG_OFFSET)
    }
}

/// Sets or clears GTA VI's native outside-vehicle-camera property (`0x57A93D1E`) on the player ped.
/// Returns `true` if the state changed.
pub(crate) fn set_outside_cam(p: &Ped<'_>, enable: bool) -> bool {
    if enable {
        let Some(bag) = ped_bag(p) else { return false };
        // SAFETY: prologues checked; runs on the game thread; matches `game+0x4ACC35C`.
        // v1.0.0-beta.2: Always re-write `1` when enabled so GTA VI's `TaskPlayerInVehicle_StateShuffle`
        // cannot silently flip the bool value to `0` while keeping the key present and reverting to interior cam!
        unsafe {
            let val: u8 = 1;
            let set_bool: extern "C" fn(usize, u32, *const u8, u16) = core::mem::transmute(game_addr(BAG_SET_BOOL.rva));
            set_bool(bag, PROP_USE_OUTSIDE_VEH_CAM, &val as *const u8, PROP_FLAGS);
        }
        let was = APPLIED.swap(true, Ordering::Relaxed);
        if !was {
            viper::log!("crime-syndicate: heli passenger camera -> native outside 3rd-person (prop 0x57A93D1E=1)");
        }
        !was
    } else {
        if !APPLIED.swap(false, Ordering::Relaxed) {
            return false;
        }
        let Some(bag) = ped_bag(p) else { return true };
        // SAFETY: prologues checked; runs on the game thread; matches `game+0x4ACC556`.
        unsafe {
            let has_key: extern "C" fn(usize, u32) -> u8 = core::mem::transmute(game_addr(BAG_HAS_KEY.rva));
            if has_key(bag, PROP_USE_OUTSIDE_VEH_CAM) != 0 {
                let remove_key: extern "C" fn(usize, u32) = core::mem::transmute(game_addr(BAG_REMOVE_KEY.rva));
                remove_key(bag, PROP_USE_OUTSIDE_VEH_CAM);
            }
        }
        viper::log!("crime-syndicate: heli passenger camera -> restored game default");
        true
    }
}

/// Whether the property is currently present on `p` (for diagnostics / headless verification).
pub(crate) fn is_set(p: &Ped<'_>) -> bool {
    let Some(bag) = ped_bag(p) else { return false };
    // SAFETY: prologue checked; runs on the game thread.
    unsafe {
        let has_key: extern "C" fn(usize, u32) -> u8 = core::mem::transmute(game_addr(BAG_HAS_KEY.rva));
        has_key(bag, PROP_USE_OUTSIDE_VEH_CAM) != 0
    }
}

/// Pure helper deciding whether the outside third-person passenger camera should be enabled right
/// now (unit-tested).
pub(crate) fn should_enable_outside_cam(setting_on: bool, in_gang_heli: bool, is_driver: bool, bailing_out: bool) -> bool {
    setting_on && in_gang_heli && !is_driver && !bailing_out
}

/// v1.0.0-beta.22: Detects whether the player is currently in First-Person vehicle camera
/// (`GET_FOLLOW_VEHICLE_CAM_VIEW_MODE() == 4`, or geometric fallback `cam_dist <= 1.05 m`).
pub(crate) fn is_first_person_view(view_mode: Option<i32>, cam_to_ped_dist_m: f32) -> bool {
    match view_mode {
        Some(vm) => vm == 4,
        None => cam_to_ped_dist_m <= 1.05,
    }
}

/// v1.0.0-beta.22: Automatically disables `PROP_USE_OUTSIDE_VEH_CAM (0x57A93D1E)` whenever the
/// player toggles into First-Person camera inside a passenger cabin so GTA VI's seat-shuffle flag
/// NEVER locks first-person head look (`INPUT_LOOK_LR`/`INPUT_LOOK_UD`)!
pub(crate) fn should_enable_outside_cam_for_view(
    setting_on: bool,
    in_gang_heli: bool,
    is_driver: bool,
    bailing_out: bool,
    is_first_person: bool,
) -> bool {
    !is_first_person && should_enable_outside_cam(setting_on, in_gang_heli, is_driver, bailing_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_cam_only_active_for_gang_heli_passenger_when_enabled() {
        assert!(should_enable_outside_cam(true, true, false, false));
        assert!(!should_enable_outside_cam(false, true, false, false));
        assert!(!should_enable_outside_cam(true, false, false, false));
        assert!(!should_enable_outside_cam(true, true, true, false));
        assert!(!should_enable_outside_cam(true, true, false, true));

        // v1.0.0-beta.22: First-person view disables PROP_USE_OUTSIDE_VEH_CAM so cabin free-look works!
        assert!(is_first_person_view(Some(4), 12.0));
        assert!(!is_first_person_view(Some(1), 0.7));
        assert!(is_first_person_view(None, 0.8));
        assert!(!is_first_person_view(None, 8.5));
        assert!(!should_enable_outside_cam_for_view(true, true, false, false, true));
        assert!(should_enable_outside_cam_for_view(true, true, false, false, false));
    }
}
