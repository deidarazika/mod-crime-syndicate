//! v0.3.15: pad presses latched between timer ticks.
//!
//! A mod's `every` timers run only 2 to 8 times a second (measured on the Mac headless game and on
//! test PCs), and the game's pad devices only hold what is down right now. A D-pad tap shorter than
//! the gap between two ticks fell between them and was lost; a double press gave it a second
//! chance, which is why "yes" and "ask" seemed to need two presses (deidara zika, 2026-12-12).
//! VIper's own prompt reader sees XInput pads only, so on a runtime whose pad XInput doesn't see
//! (a DualSense, a runtime's xinput stub) the timer was the only reader.
//!
//! A small thread reads the game's own pad devices every few milliseconds and remembers every
//! button that went down, and the F key (the enter key: a tap at a waiting gang vehicle was missed
//! the same way). Each reader takes only its own buttons with [`take`]. The thread only reads the
//! game's pad memory and key table (no game calls), and stops when the mod is unloaded.

use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU8, AtomicUsize, Ordering};

/// The F key's bit among the latched presses (a bit no XInput button uses).
pub(crate) const KEY_F: u16 = 0x0400;
/// v0.5.3: the Space key's bit for "Pull Over & Stop" while riding as a passenger.
pub(crate) const KEY_SPACE: u16 = 0x0800;
const VK_F: u8 = 0x46;
const VK_SPACE: u8 = 0x20;
const KEY_BITS: u16 = KEY_F | KEY_SPACE;

/// Buttons that went down since the last [`take`] (XInput-style bits).
static PRESSED: AtomicU16 = AtomicU16::new(0);
/// Buttons currently held on the game's pad device (updated every 8 ms).
static HELD_NOW: AtomicU16 = AtomicU16::new(0);
/// 0 = not started, 1 = running, 2 = unavailable (no thread API), 3 = stopped.
static STATE: AtomicU8 = AtomicU8::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
/// How many readings the thread made (for the log: proves it runs).
static READS: AtomicUsize = AtomicUsize::new(0);

const PERIOD_MS: u32 = 8;

/// Starts the reader thread once. Returns whether it runs.
pub(crate) fn start() -> bool {
    if STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return STATE.load(Ordering::Acquire) == 1;
    }
    let ok = spawn();
    if !ok {
        STATE.store(2, Ordering::Release);
    }
    viper::log!("crime-syndicate: pad latch thread {}", if ok { "started" } else { "unavailable: presses are read by the timers only" });
    ok
}

/// The presses of `mask` since the last take of them, or `None` when the thread isn't running.
pub(crate) fn take(mask: u16) -> Option<u16> {
    (STATE.load(Ordering::Acquire) == 1).then(|| PRESSED.fetch_and(!mask, Ordering::AcqRel) & mask)
}

/// Readings so far.
pub(crate) fn reads() -> usize {
    READS.load(Ordering::Relaxed)
}

/// Currently held controller buttons from the 8 ms reader (`0` if not running).
pub(crate) fn held_now() -> u16 {
    if STATE.load(Ordering::Acquire) == 1 {
        HELD_NOW.load(Ordering::Relaxed) & !KEY_BITS
    } else {
        0
    }
}

/// Stops the thread and waits for it (hot reload: the code must not run after the DLL goes).
pub(crate) fn stop() {
    if STATE.load(Ordering::Acquire) != 1 {
        return;
    }
    STOP.store(true, Ordering::Release);
    wait_for_thread();
    STATE.store(3, Ordering::Release);
}

/// Set by the thread while it runs (`stop` waits for it to clear).
static RUNNING: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn run(_: *mut core::ffi::c_void) -> u32 {
    let mut held: u16 = 0;
    while !STOP.load(Ordering::Acquire) {
        let mut now = viper_rt::pad::read_game_devices().map_or(0, |p| p.buttons) & !KEY_BITS;
        let kb = viper_rt::keys::read_game_keyboard();
        if kb.vk_down(VK_F) {
            now |= KEY_F;
        }
        if kb.vk_down(VK_SPACE) {
            now |= KEY_SPACE;
        }
        let down = now & !held;
        if down != 0 {
            PRESSED.fetch_or(down, Ordering::AcqRel);
        }
        HELD_NOW.store(now, Ordering::Relaxed);
        held = now;
        READS.fetch_add(1, Ordering::Relaxed);
        viper_rt::sys::sleep_ms(PERIOD_MS);
    }
    RUNNING.store(false, Ordering::Release);
    0
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn spawn() -> bool {
    RUNNING.store(true, Ordering::Release);
    // SAFETY: the thread touches only atomics and the game's static pad memory, and takes no arg;
    // it goes through the game's own CreateThread import (works under every runtime).
    let ok = unsafe { viper_rt::sys::spawn_thread(run, core::ptr::null_mut()) };
    if !ok {
        RUNNING.store(false, Ordering::Release);
    }
    ok
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn wait_for_thread() {
    for _ in 0..250 {
        if !RUNNING.load(Ordering::Acquire) {
            return;
        }
        viper_rt::sys::sleep_ms(2);
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
fn spawn() -> bool {
    false
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
fn wait_for_thread() {}

#[cfg(test)]
mod tests {
    #[test]
    fn take_is_none_without_the_thread() {
        // Not started on the host: the timers read the pad themselves.
        assert_eq!(super::take(0xFFFF), None);
    }
}
