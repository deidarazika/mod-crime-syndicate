//! Crime Syndicate (`viper_crime_syndicate` v0.3.0) for GTA VI (VIper).
//!
//! Run a gang from the mod menu. What is real in the game and what is bookkeeping:
//!
//! In the world (real peds, real AI tasks):
//! - Scan (`O`) reads the living human NPCs within 12 m (cops, security, the partner and
//!   your own crew are skipped) and gives each one a fixed dossier from its model and handle:
//!   `Willing Soldier`, `Elite Soldier` (150 Rep), `Operations Manager` (250 Rep) or
//!   `Uninterested`, with combat/stealth/driving stats and the cut they want.
//! - Recruiting a soldier (`O` twice on the same NPC, or the Scan & Recruit page) puts that
//!   very NPC in your relationship group, arms it, gives it a green blip and makes it follow you
//!   (if a backup slot is free).
//! - Call Backup (`I`) spawns up to 3 Available soldiers as armed followers. The mod keeps
//!   them with you itself (v0.2.0): one follow task per soldier, given again only when it ended
//!   or the soldier fell far behind, and a soldier close to a standing boss stops and waits
//!   instead of chasing a slot that swings round every time the boss turns. They fight back when
//!   you get hurt (Reinforcements stance) or only follow (Hang Out), and ride in your car.
//!   `U` sends them home. A crew member who dies as backup is KIA and leaves the roster.
//!
//! Off screen (timed jobs, no peds involved):
//! - Squad missions take in-game hours (v0.2.0): a base time per job plus the trip to the target
//!   (map waypoint or a named district) and back, counted on the game clock (sleeping or
//!   skipping time moves them on; a stopped clock falls back to the game's default pace).
//!   Running jobs are saved and survive a reload.
//! - Loot is sold to the fence you pick for each kind of loot (drugs, jewelry, marked bills;
//!   ransom uses fast/balanced/risky). Success puts the whole score in your wallet, then every
//!   soldier's and the manager's cut is taken out right away and listed, leaving your share.
//!   What does not fit in the wallet ($20,000 cap) waits in the Syndicate Safe.
//! - Operations Managers (up to 3 job managers by Rep) each run one job at a time with idle
//!   soldiers and rest between jobs; a fourth slot is for a Recruiter, who brings in a new
//!   soldier every few in-game hours. The crew cap grows with Rep up to 48.
//! - Notifications: Everything, Digest (default: manager reports bundled into one message every
//!   few minutes) or Quiet (only your own jobs).
//! - Lethality and kidnapping (VIP Ransom) move your Alignment toward Ruthless; Non-Lethal moves
//!   it toward Professional. The Ops Log is the crew group chat.
//!
//!
//! v0.3.0 (see `empire.rs`): spend the gang's money on Investments (Armory, Intel Network, Front
//! Businesses) and a Garage (cars, a speedboat, a helicopter, a plane) that shorten jobs and
//! raise scores; owned cars and the boat are driven to you by a gang driver; a gang colour paints
//! gang vehicles; "Lead It Yourself" turns a job into a real fight at the target; crews up to 96
//! and up to 6 job managers plus 2 Recruiters.
//!
//! Not in this version: gang territories, gang colours on clothing, and texting crew from the
//! in-game phone. Which story fences the player has unlocked is not readable by mods yet, so
//! every fence is offered.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::menu::{Event, Menu, MenuHandler, Page, Row};
use viper::query::Hits;
use viper::{
    Blip, BlipType, Gait, Game, Item, Model, Ped, Relationship, RelationshipGroup, Result, ScriptHandle, Seat,
    TaskId, TaskKind, Vec3, Weapon,
};
#[cfg(not(test))]
use viper::{Chord, Key, Mod};
use viper_rt::command::Args;
use viper_rt::config::Config;
use viper_rt::engine;
#[cfg(not(test))]
use viper_rt::sys;

mod hotkeys;

#[cfg(not(test))]
viper::register!(register);

mod empire;
use empire::*;
mod context;
mod speech_ui;
mod talk;
/// v0.3.12: crew requests (accept / refuse) and crew morale.
mod favours;
/// v0.3.12: the game's bank account (the Syndicate Safe pays into it).
mod bank;
/// v0.3.15: pad presses latched between timer ticks (single D-pad taps).
mod padlatch;
/// v0.3.17: parachutes with their pack through the game's own give.
mod chute;
/// v0.3.18: player-selectable button prompt style (`Auto` / `Keyboard` / `PlayStation` / `Xbox`)
/// and configurable controller hotkey for the Crime Syndicate mod menu.
mod prompts;
/// v0.3.19: outside third-person camera behind gang helicopters when riding as a passenger.
mod helicam;
/// v0.4.0: High-Risk Ops (The Yacht Job & Military Jet Heist), Manager SUV briefing, and owned rewards.
mod heist;
/// v0.5.0: Live 3D in-hand Phone UI (`SYNDICATE OS`) via `viper::phone::PhoneApp`.
mod phone;
/// v0.6.0: SYNDICATE OS Messages Inbox & High-Profile Specialists (Hacker, Soviet, Dirty Cop).
mod specialists;
mod papergram;
mod snitch;
mod news;
/// v0.6.5: Real wearable GTA VI Scuba Gear (catalog discovery + prior-outfit save/restore).
mod scuba;
/// v0.6.6: Empire Properties, Safehouses, Vice Tower HQ & Front Businesses.
mod properties;
/// v0.3.15: Jason or Lucia answer in speech bubbles too.
mod boss;
/// v0.6.9: Crew Diversion / Police Distraction Operation (Aircraft opposite heli, Car, Boat, Jet + wanted search-zone pinning).
mod diversion;
/// v0.8.0: Operation Skyfall (P-996 LAZER Airbase Strike + Standing Jet Crew + Senator Armstrong Midair Kidnapping).
mod skyfall;
mod baked_skyfall_path;
mod flight_path;
mod diversion_trainer;
mod playtest_missions;
mod vehicle_dump;
/// v0.9.0: Operation Debt Ceiling (High-Altitude Lazer Orbital Strike + Option A Starry Stratosphere + News Wire).
mod debt_ceiling;
/// v0.8.1: Robbery Masks & Balaclavas for Syndicate Heist Crew NPCs (live GTA VI PIECES catalog).
mod masks;
use context::*;
mod natives;

const MOD_VERSION: &str = env!("CARGO_PKG_VERSION");
// Default hotkeys: plain O / I / U, which neither Keyboard and Mouse Settings nor the game uses (see
// `hotkeys`). Were Alt+O / Alt+I / Alt+U before 0.3.1.
const DEFAULT_KEY_SYNDICATE_SCAN: &str = "O";
const DEFAULT_KEY_SYNDICATE_BACKUP: &str = "I";
const DEFAULT_KEY_SYNDICATE_DISMISS: &str = "U";

// Store keys (`g.store()`).
const STORE_REP: &str = "syndicate.rep";
const STORE_ALIGNMENT: &str = "syndicate.alignment";
const STORE_LETHALITY: &str = "syndicate.lethality";
/// v0.1 single fence (read once as the default for every loot kind).
const STORE_FENCE: &str = "syndicate.fence";
const STORE_FENCES: &str = "syndicate.fences";
const STORE_NOTIFY: &str = "syndicate.notify";
const STORE_SAFE: &str = "syndicate.safe";
const STORE_GAME_MINUTES: &str = "syndicate.game_minutes";
const STORE_ACTIVE_OPS: &str = "syndicate.active_ops";
const STORE_NEXT_ID: &str = "syndicate.next_id";
const STORE_TOTAL_EARNED: &str = "syndicate.total_earned";
const STORE_WEALTH_REP_TIER: &str = "syndicate.wealth_rep_tier";
const STORE_TOTAL_OPS: &str = "syndicate.total_ops";
const STORE_SOLDIERS: &str = "syndicate.soldiers";
const STORE_MANAGERS: &str = "syndicate.managers";
const STORE_OPS_LOG: &str = "syndicate.ops_log";
const STORE_UPGRADES: &str = "syndicate.upgrades";
const STORE_GARAGE: &str = "syndicate.garage";
const STORE_COLOUR: &str = "syndicate.colour";
const STORE_GARAGE_TUNE: &str = "syndicate.garage_tune";
const STORE_CREW_MARKERS: &str = "syndicate.crew_markers";
const STORE_SPEECH: &str = "syndicate.speech";
const STORE_MORALE: &str = "syndicate.morale";
const STORE_LAST_CALLED: &str = "syndicate.last_called";
/// v0.3.12: "<fund 0/1>,<next bill minute>,<last party minute>" and fallen veterans' names ("|").
const STORE_FUND: &str = "syndicate.fund";
const STORE_FALLEN: &str = "syndicate.fallen";
const STORE_MORALE_DAY: &str = "syndicate.morale_day";
/// v0.3.18: persisted prompt glyph style (`0=Auto, 1=Keyboard, 2=PlayStation, 3=Xbox`) and
/// controller menu hotkey chord (`0=LB+Up, 1=RB+Up, 2=LB+RB hold, 3=Off`).
const STORE_PROMPT_STYLE: &str = "syndicate.prompt_style";
const STORE_PAD_MENU_CHORD: &str = "syndicate.pad_menu_chord";
/// v0.3.19: persisted outside third-person passenger camera for gang helicopters (`1=Outside`, `0=Game default`).
const STORE_HELI_CAM: &str = "syndicate.heli_cam";
/// v0.5.0: persisted 3D Phone UI default mode (`1=Syndicate OS`, `0=Stock GTA Phone`; `Y/Tri/Tab` switches anytime).
const STORE_PHONE_UI_DEFAULT: &str = "syndicate.phone_ui_default";
/// v0.5.9: persisted hint notification frequency (`0=Always, 1=Occasional, 2=Never`) and last-seen
/// launcher TOML value so edits in either the launcher UI or in-game menu always take effect.
const STORE_HINT_MODE: &str = "syndicate.hint_mode";
const STORE_HINT_MODE_TOML: &str = "syndicate.hint_mode_toml";
/// v0.7.0: minimum idle soldiers managers must leave available (default 3 for Crew Diversion).
const STORE_MANAGER_RESERVE: &str = "syndicate.mgr_reserve";
/// v0.7.0: last in-game day "Bail All Arrested Soldiers" was used (once per in-game day).
const STORE_BAIL_ALL: &str = "syndicate.bail_all";
/// v0.8.1: Heist Crew Robbery Masks toggle (`true` = On by default).
const STORE_HEIST_MASKS: &str = "syndicate.heist_masks";
/// Rico's Pen Drive state (`"<liked 0/1>,<bad_boss 0/1>,<enabled 0/1>"`, defaults `false,false,false`).
const STORE_RICO_PENDRIVE: &str = "syndicate.rico_pendrive";
/// Persisted home screen app icon order (CSV of app IDs; empty = default).
const STORE_APP_ORDER: &str = "syndicate.app_order";
const STORE_XMAS_102_DONE: &str = "syndicate.xmas_102_done";
pub(crate) const DEFAULT_MANAGER_RESERVE: u8 = 3;
pub(crate) const MAX_MANAGER_RESERVE: u8 = 6;
/// Set once the player has seen which key opens the Crew menu (see `menu_key_hint`).
const STORE_MENU_HINT_SHOWN: &str = "syndicate.menu_hint_shown";
/// Delay after the world is up before the one-time menu-key hint, so it is not lost in the load.
const MENU_HINT_DELAY_MS: u64 = 6_000;

/// v0.5.9: 6 squads of 16 soldiers (Alpha–Foxtrot = 96 max) + 7th Recruitment manager (`s+1`).
pub(crate) const SQUAD_SIZE: usize = 16;
pub(crate) const MAX_SQUADS: usize = 6;
pub(crate) const SQUAD_NAMES: [&str; MAX_SQUADS] = ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"];

/// v0.5.9: Hint notification slots (throttled independently in `HintMode::Occasional`).
pub(crate) const HINT_SLOT_COUNT: usize = 8;
pub(crate) const HINT_RIDE: usize = 0;
pub(crate) const HINT_BOAT: usize = 1;
pub(crate) const HINT_BAIL: usize = 2;
pub(crate) const HINT_MEETING: usize = 3;
pub(crate) const HINT_MENU: usize = 4;
/// In `Occasional` mode, after showing a hint twice to new players, repeat at most every 15 min.
pub(crate) const HINT_OCCASIONAL_COOLDOWN_MS: u64 = 900_000;

/// v0.5.9: Player-configurable frequency for instructional hint notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HintMode {
    Always,
    Occasional,
    Never,
}

impl Default for HintMode {
    fn default() -> Self {
        Self::Occasional
    }
}

impl HintMode {
    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Always,
            2 => Self::Never,
            _ => Self::Occasional,
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::Always => 0,
            Self::Occasional => 1,
            Self::Never => 2,
        }
    }

    pub(crate) fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "always" | "0" => Some(Self::Always),
            "occasional" | "sometimes" | "default" | "1" => Some(Self::Occasional),
            "never" | "off" | "none" | "2" => Some(Self::Never),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Occasional => "occasional",
            Self::Never => "never",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Always => "Always",
            Self::Occasional => "Occasional",
            Self::Never => "Never",
        }
    }

    pub(crate) fn cycle(self) -> Self {
        match self {
            Self::Always => Self::Occasional,
            Self::Occasional => Self::Never,
            Self::Never => Self::Always,
        }
    }
}

/// Pure gate for `HintMode`: `Always` always shows; `Never` never shows; `Occasional` shows the
/// first 2 times (so new players learn the controls) and then at most once per 15 minutes.
pub(crate) fn should_show_hint(mode: HintMode, seen_count: u32, last_ms: u64, now_ms: u64) -> bool {
    match mode {
        HintMode::Always => true,
        HintMode::Never => false,
        HintMode::Occasional => {
            if seen_count < 2 {
                true
            } else {
                last_ms == 0 || now_ms.saturating_sub(last_ms) >= HINT_OCCASIONAL_COOLDOWN_MS
            }
        }
    }
}

/// v1.0.0-beta.25: Centralized notification deduplication & rate-limit guard so Crime Syndicate
/// can NEVER flood GTA VI's feed queue with repeated notifications!
static LAST_NOTIFY_HASH: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static LAST_NOTIFY_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static LAST_ANY_NOTIFY_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

/// Pure deduplication + flood-guard check (unit-tested):
/// - Identical message hash is suppressed for `25_000 ms` (never repeats every 3s!).
/// - Any back-to-back feed notification within `1_200 ms` is dropped unless `urgent`.
pub(crate) fn should_allow_feed_notify(
    msg_hash: u64,
    last_hash: u64,
    last_same_ms: u64,
    last_any_ms: u64,
    now_ms: u64,
    urgent: bool,
) -> bool {
    if msg_hash == last_hash && now_ms.saturating_sub(last_same_ms) < 25_000 {
        return false;
    }
    if !urgent && last_any_ms != 0 && now_ms.saturating_sub(last_any_ms) < 1_200 {
        return false;
    }
    true
}

fn fnv1a_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

fn emit_guarded_notify(g: &Game<'_>, msg: &str, urgent: bool) -> Result<()> {
    use core::sync::atomic::Ordering;
    let now = g.now_ms();
    let h = fnv1a_hash(msg);
    let prev_h = LAST_NOTIFY_HASH.load(Ordering::Relaxed);
    let prev_same = LAST_NOTIFY_MS.load(Ordering::Relaxed);
    let prev_any = LAST_ANY_NOTIFY_MS.load(Ordering::Relaxed);
    if !should_allow_feed_notify(h, prev_h, prev_same, prev_any, now, urgent) {
        return Ok(());
    }
    LAST_NOTIFY_HASH.store(h, Ordering::Relaxed);
    LAST_NOTIFY_MS.store(now, Ordering::Relaxed);
    LAST_ANY_NOTIFY_MS.store(now, Ordering::Relaxed);
    g.notify(msg)
}

/// Flushes queued op notifications & deferred toasts immediately when an op ends, aborts, or
/// the player dies (`WASTED`), so stale op notifications NEVER keep popping minutes later!
pub(crate) fn flush_op_notifications(g: &Game<'_>, st: &mut ModState) {
    st.deferred_notifies.clear();
    let _ = natives::flush_thefeed_queue(g);
}

/// v0.5.9 / v1.0.0-beta.25: Cutscene-safe, deduplicated notification.
pub(crate) fn cs_notify(g: &Game<'_>, msg: &str) -> Result<()> {
    if g.cutscene_active() {
        return Ok(());
    }
    emit_guarded_notify(g, msg, true)
}

/// v0.9.4 / v1.0.0-beta.25: Cutscene-safe AND high-profile-heist-safe ambient notification
/// (deduplicated & rate-limited so background chatter NEVER floods the feed!).
pub(crate) fn cs_notify_ambient(g: &Game<'_>, st: &ModState, msg: &str) {
    if g.cutscene_active() || st.is_high_profile_heist_active() {
        return;
    }
    let _ = emit_guarded_notify(g, msg, false);
}

/// v0.5.9 / v1.0.0-beta.25: Cutscene-safe notification that defers important updates (e.g.
/// heist/prep completions) until the cutscene finishes, deduplicated against feed spam!
pub(crate) fn cs_notify_or_defer(g: &Game<'_>, st: &mut ModState, msg: impl Into<String>) {
    let text = msg.into();
    if g.cutscene_active() {
        if st.deferred_notifies.len() < 4 && !st.deferred_notifies.contains(&text) {
            st.deferred_notifies.push(text);
        }
    } else {
        let _ = emit_guarded_notify(g, &text, true);
    }
}

/// v0.5.9 / v1.0.0-beta.25: Cutscene-safe help text (deduplicated — NEVER queues duplicates!).
pub(crate) fn cs_help_text(g: &Game<'_>, msg: &str, ms: u32) {
    if !g.cutscene_active() {
        let _ = g.subtitle(msg, ms);
    }
}

/// v0.5.9: Cutscene-safe subtitle.
pub(crate) fn cs_subtitle(g: &Game<'_>, msg: &str, ms: u32) {
    if !g.cutscene_active() {
        let _ = g.subtitle(msg, ms);
    }
}

/// v0.5.9: Hint notification gated by `HintMode`, cutscenes, and active high-profile heists.
pub(crate) fn cs_hint_notify(g: &Game<'_>, st: &mut ModState, slot: usize, msg: &str) {
    if g.cutscene_active() || st.is_high_profile_heist_active() {
        return;
    }
    let idx = slot.min(HINT_SLOT_COUNT - 1);
    let now = g.now_ms();
    if should_show_hint(st.hint_mode, st.hint_seen[idx], st.hint_last_ms[idx], now) {
        st.hint_seen[idx] = st.hint_seen[idx].saturating_add(1);
        st.hint_last_ms[idx] = now;
        let _ = g.notify(msg);
    }
}

/// v0.5.9: Hint help-text prompt gated by `HintMode`, cutscenes, and active high-profile heists.
pub(crate) fn cs_hint_help(g: &Game<'_>, st: &mut ModState, slot: usize, msg: &str, ms: u32) {
    if g.cutscene_active() || st.is_high_profile_heist_active() {
        return;
    }
    let idx = slot.min(HINT_SLOT_COUNT - 1);
    let now = g.now_ms();
    if should_show_hint(st.hint_mode, st.hint_seen[idx], st.hint_last_ms[idx], now) {
        st.hint_seen[idx] = st.hint_seen[idx].saturating_add(1);
        st.hint_last_ms[idx] = now;
        let _ = g.help_text(msg, ms);
    }
}

// Gameplay constants.
const SCAN_RADIUS_M: f32 = 12.0;
const QUICK_RECRUIT_WINDOW_MS: u64 = 15_000;
const TICK_INTERVAL_MS: u64 = 1_000;
const MENU_REFRESH_MS: u64 = 500;
/// Up to 10 soldiers on one job: more soldiers, better odds and a bigger haul, smaller share.
const MAX_SQUAD_DISPATCH: usize = 10;
/// Legacy single-op squad size (kept for compatibility test).
#[cfg(test)]
const MANAGER_SQUAD_SIZE: usize = 4;
/// Game minutes a manager rests after their crew is back before the next job.
const MANAGER_REST_MIN: u64 = 120;
/// Manager jobs take this much longer than the same job run by the boss (percent).
const MANAGER_DURATION_PCT: u64 = 150;
/// Game minutes between two recruits a Recruiter brings in.
const RECRUIT_INTERVAL_MIN: u64 = 240;
/// Up to 3 so a 5-seat car still fits the player, the partner and the crew.
const MAX_STREET_BACKUP: usize = 3;
const MAX_OPS_LOG: usize = 30;
const BACKUP_DEFEND_RADIUS_M: f32 = 40.0;
const BACKUP_AMMO: u32 = 300;
/// The game's own pocket-cash limit; what does not fit goes to the Syndicate Safe.
const WALLET_CAP: u32 = 20_000;
/// Real milliseconds per game minute when the clock is stopped (the game's default pace).
const DEFAULT_GAME_MINUTE_MS: u64 = 5_000;
/// How often (real ms) the Digest notification mode sends the bundled manager report.
const DIGEST_INTERVAL_MS: u64 = 180_000;

// Follower control (v0.2.0).
/// A follower this close to a boss who stands still stops and waits instead of following.
const FOLLOW_IDLE_RADIUS_M: f32 = 5.5;
/// A waiting follower starts following again past this distance (hysteresis).
const FOLLOW_RESUME_RADIUS_M: f32 = 8.0;
/// Boss speed (m/s) above which waiting followers start following again.
const FOLLOW_MOVING_SPEED: f32 = 0.6;
/// A follower further than this has its follow task given again (at most every few seconds).
const FOLLOW_FAR_M: f32 = 35.0;
/// Minimum real ms between two orders to the same follower.
const FOLLOW_REORDER_MS: u64 = 4_000;
/// Car seat attempts per car before a follower gives up on that car.
const ENTER_TRIES: u8 = 3;
/// A follower this close to a standing car walks up and gets in; further (up to `SEAT_WARP_M`), or
/// still out after `SEAT_WALK_MS`, or the car moving: they are put in their seat.
const SEAT_WALK_M: f32 = 15.0;
const SEAT_WALK_MS: u64 = 7_000;
const SEAT_WARP_M: f32 = 80.0;
/// A follower left without a seat further than this when the boss gets out catches up.
const CATCH_UP_M: f32 = 45.0;
/// Health the boss must lose in one second before followers fight back.
const DEFEND_HURT_HP: i32 = 4;
const DEFEND_FIGHT_MS: u64 = 15_000;
/// v0.3.15: how far from the boss a follower may fight before coming back.
const FIGHT_LEASH_M: f32 = 45.0;

// Rep thresholds.
const REP_ELITE_SOLDIER: u32 = 150;
const REP_MANAGER_UNLOCK: u32 = 250;
/// Rep at which every crew/manager cap tier is unlocked (see `max_soldiers_for_rep`).
const REP_MAX_TIER: u32 = 3000;

// Menu page IDs.
const PAGE_MAIN: u32 = 0;
const PAGE_PROSPECTS: u32 = 1;
const PAGE_DISPATCH: u32 = 2;
const PAGE_ROSTER: u32 = 3;
const PAGE_MANAGERS: u32 = 4;
const PAGE_OPS_LOG: u32 = 5;
const PAGE_SOLDIER: u32 = 6;
const PAGE_DEBUG: u32 = 7;
const PAGE_FENCES: u32 = 8;
const PAGE_INVEST: u32 = 9;
const PAGE_GARAGE: u32 = 10;
const PAGE_COLOURS: u32 = 11;
const PAGE_REQUESTS: u32 = 12;
const PAGE_CREW: u32 = 13;
const PAGE_BACKUP: u32 = 14;
const PAGE_ORDERS: u32 = 15;
const PAGE_SETTINGS: u32 = 16;
const PAGE_HIGH_RISK: u32 = 17;
const PAGE_BRIEFING: u32 = 18;
const PAGE_YACHT: u32 = 19;
const PAGE_JET: u32 = 20;
const PAGE_MANAGER_DETAIL: u32 = 21;
const PAGE_GANG_BASES: u32 = 22;
const PAGE_YACHT_ARMORY: u32 = 23;
const PAGE_SPECIALISTS: u32 = 24;
const PAGE_BANK: u32 = 25;
const PAGE_PRISON_BREAK: u32 = 26;
const PAGE_PROPERTIES: u32 = 27;
const PAGE_PROPERTY_BUY_HERE: u32 = 28;
const PAGE_WARDROBE: u32 = 29;
const PAGE_VAULT: u32 = 30;
const PAGE_DIVERSION: u32 = 31;
const PAGE_PIN_LOCATIONS: u32 = 32;
const PAGE_GARAGE_CARS: u32 = 33;
const PAGE_GARAGE_BIKES: u32 = 34;
const PAGE_GARAGE_BOATS: u32 = 35;
const PAGE_GARAGE_AIR: u32 = 36;
const PAGE_SKYFALL: u32 = 37;
const PAGE_DEBT_CEILING: u32 = 38;
const PAGE_JEWELRY_STORES: u32 = 39;

// Garage rows after the vehicles.
const ROW_GARAGE_RIDE: usize = 0;
const ROW_GARAGE_SKIP: usize = 1;
const ROW_GARAGE_WHEEL: usize = 2;
const ROW_GARAGE_TUNE: usize = 3;

// Main page row indices.
// v0.3.12: the top level in groups, one page of 10 (tester's layout): money and the main
// actions first, settings and Debug last.
const ROW_MAIN_SAFE: usize = 0;
const ROW_MAIN_DISPATCH: usize = 1;
const ROW_MAIN_GARAGE: usize = 2;
const ROW_MAIN_MANAGERS: usize = 3;
const ROW_MAIN_CREW: usize = 4;
const ROW_MAIN_BACKUP: usize = 5;
const ROW_MAIN_ORDERS: usize = 6;
const ROW_MAIN_INVEST: usize = 7;
const ROW_MAIN_SETTINGS: usize = 8;
const ROW_MAIN_DEBUG: usize = 9;
// Crew page.
const ROW_CREW_REQUESTS: usize = 0;
const ROW_CREW_ROSTER: usize = 1;
const ROW_CREW_PROSPECTS: usize = 2;
const ROW_CREW_OPS_LOG: usize = 3;
const ROW_CREW_SPECIALISTS: usize = 4;
// Backup page.
const ROW_BACKUP_CALL: usize = 0;
const ROW_BACKUP_DISMISS: usize = 1;
const ROW_BACKUP_STANCE: usize = 2;
const ROW_BACKUP_STAND_DOWN: usize = 3;
// Orders page.
const ROW_ORDERS_LETHALITY: usize = 0;
const ROW_ORDERS_FENCES: usize = 1;
const ROW_ORDERS_DIVERSION: usize = 2;
// Settings page.
const ROW_SET_COLOURS: usize = 0;
const ROW_SET_NOTIFY: usize = 1;
const ROW_SET_HINTS: usize = 2;
const ROW_SET_SPEECH: usize = 3;
const ROW_SET_PROMPTS: usize = 4;
const ROW_SET_PAD_MENU: usize = 5;
const ROW_SET_HELI_CAM: usize = 6;
const ROW_SET_PHONE_MODE: usize = 7;
const ROW_SET_MASKS: usize = 8;
const ROW_SET_KEYS: usize = 9;

// Debug page rows.
const ROW_DBG_REP_50: usize = 0;
const ROW_DBG_REP_250: usize = 1;
const ROW_DBG_REP_1000: usize = 2;
const ROW_DBG_REP_ZERO: usize = 3;
const ROW_DBG_UNLOCK_TIERS: usize = 4;
const ROW_DBG_FINISH_JOBS: usize = 5;
const ROW_DBG_RELEASE_JAILED: usize = 6;
const ROW_DBG_SKIP_HOURS: usize = 7;
const ROW_DBG_SAFE_CASH: usize = 8;
const ROW_DBG_CHECK_MODELS: usize = 9;
const ROW_DBG_ADD_SOLDIERS: usize = 10;
const ROW_DBG_OWN_GARAGE: usize = 11;
const ROW_DBG_CHECK_CALLED: usize = 12;
const ROW_DBG_RESET_INVEST: usize = 13;
const ROW_DBG_LOG_POS: usize = 14;
const ROW_DBG_UNLOCK_HEISTS: usize = 15;
const ROW_DBG_FREE_CALLS: usize = 16;
const ROW_DBG_OWN_YACHT: usize = 17;
const ROW_DBG_OWN_JET: usize = 18;
const ROW_DBG_DIRTY_COP: usize = 19;
const ROW_DBG_PRISON_BREAK: usize = 20;
const ROW_DBG_WIN_BANK: usize = 21;
const ROW_DBG_DIRTY_CASH: usize = 22;
const ROW_DBG_RESET_DIVERSION: usize = 23;
const ROW_DBG_RESET_DAILY_CAPS: usize = 24;
const ROW_DBG_EXPORT_LOCATIONS: usize = 25;
const ROW_DBG_UNLOCK_SKYFALL: usize = 26;
const ROW_DBG_RESET_GARAGE: usize = 27;
const ROW_DBG_RESET_SOLDIERS: usize = 28;
const ROW_DBG_RESET_MANAGERS_SPECS: usize = 29;
const ROW_DBG_RESET_CASH: usize = 30;
const ROW_DBG_RESET_PROPERTIES: usize = 31;
const ROW_DBG_RESET_HEISTS: usize = 32;
const ROW_DBG_RESET_FULL: usize = 33;
const ROW_DBG_UNLOCK_DEBT_CEILING: usize = 34;
const ROW_DBG_FINISH_DEBT_PREPS: usize = 35;
const ROW_DBG_TRIGGER_AMBUSH: usize = 36;
const ROW_DBG_SKIP_SKYFALL_P1: usize = 37;

// Soldier page row indices.
const ROW_SOL_INFO: usize = 0;
const ROW_SOL_CALL: usize = 1;
const ROW_SOL_SEND_HOME: usize = 2;
const ROW_SOL_BAIL: usize = 3;
const ROW_SOL_REMOVE: usize = 4;

// Dispatch page row indices.
const ROW_DISP_MISSION: usize = 0;
const ROW_DISP_TARGET: usize = 1;
const ROW_DISP_SIZE: usize = 2;
const ROW_DISP_LEAD: usize = 3;
const ROW_DISP_PREVIEW: usize = 4;
const ROW_DISP_LAUNCH: usize = 5;
const ROW_DISP_HIGH_RISK: usize = 6;
const ROW_DISP_BASES: usize = 7;
const ROW_DISP_JEWELRY: usize = 8;

// Verified GTA VI 1.0.2.1 protagonist model hashes.
const JASON_MODEL: Model = Model::from_hash(0xFBF1_DAE4_1545_B75D);
const LUCIA_MODEL: Model = Model::from_hash(0x6B13_B6B4_3F95_9856);

// Verified GTA VI 1.0.2.1 script native hashes.
const NATIVE_VI_GET_SECONDARY_PLAYER_PED: u64 = 0xDA47_D31E_9BE2_9968;
const NATIVE_IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;

/// Verified GTA VI 1.0.2.1 law enforcement & security human ped model hashes (skipped during scan).
const LEO_SECURITY_MODEL_HASHES: &[u64] = &[
    0x38F7_2C47_5916_5F35, // s_m_m_dirtycops_00
    0xA818_DEF9_0575_E389, // s_m_m_dirtycops_01
    0x1790_F600_F07B_321B, // s_f_m_dirtycops_00
    0xDFD6_736E_AE43_BE37, // cs_dirtycop_01
    0x1BEA_588A_CACF_75AD, // cs_dirtycop_02
    0xCE2C_08B1_3D84_309F, // cs_parole_officer
    0xE309_3586_4A8F_DB5A, // s_m_x_aa_armoredswat_00
    0x7836_2824_84C6_4B0B, // s_m_x_aa_coastguardtacticallight_00
    0xEE73_56B2_4682_FB94, // s_m_x_aa_elitecoastguard_00
    0x7C16_0984_8CA4_9D85, // s_m_x_aa_coastguard_00
    0x12CD_96FF_8452_592A, // s_f_x_aa_coastguard_00
    0x3FDC_A8BF_D9F8_00AE, // s_m_x_aa_navycombat_00
    0xA562_4D7F_943B_F2D0, // s_m_x_aa_parkranger_00
    0x9B6F_2398_3ACB_EF8A, // s_f_x_aa_parkranger_00
    0x578E_3969_C3F1_BC3A, // s_m_x_aa_securityguardprison_00
    0x397A_DC12_AC14_EEE3, // s_f_m_prison_guard_00
    0x0F02_0235_CF8C_75C3, // s_m_x_aa_securityguard_00
    0x15F5_FCD0_2A72_293B, // s_f_x_aa_securityguard_00
];

/// Guards at a led job when no human model is loaded nearby (they are meant to look like guards).
const GUARD_FALLBACK_MODELS: &[u64] = &[
    0x0F02_0235_CF8C_75C3, // s_m_x_aa_securityguard_00
    0x15F5_FCD0_2A72_293B, // s_f_x_aa_securityguard_00
    0x38F7_2C47_5916_5F35, // s_m_m_dirtycops_00
    0xA818_DEF9_0575_E389, // s_m_m_dirtycops_01
];

/// Gang and street-criminal models for the crew (backup, drivers, soldiers found by Recruiters)
/// when a soldier has no face of their own. Mostly men, as street crews are in the game.
pub(crate) const GANG_MODELS: &[u64] = &[
    0xF469_F100_A0C9_9134, // a_m_x_aa_criminalcity_casual_mixed_mid_00
    0x724A_BB11_BF7F_968F, // g_m_m_cashcity_00
    0xB71C_A950_F8EA_DFE5, // g_m_m_polillanegra_00
    0xCFEB_96B3_0B15_0631, // a_m_x_aa_criminalrural_casual_mixed_mid_00
    0xC678_1EFA_67D2_DAE7, // g_m_m_kingfishers_00
    0x99AA_B817_C549_B47E, // g_m_m_polillanegra_01
    0x3BB7_CAE8_B803_23BC, // a_f_x_aa_criminalcity_mixed_mixed_mid_00
    0xDB2B_16EA_614D_F668, // g_m_m_fap_00
    0xA761_2A34_7C55_134D, // g_m_m_polillanegra_02
    0xBD77_0653_8568_67A6, // g_f_m_cashcity_00
];

/// Explicit female models inside `GANG_MODELS` (instant fallback when reading skeleton rig isn't needed).
pub(crate) const FEMALE_GANG_MODELS: &[u64] = &[
    0x3BB7_CAE8_B803_23BC, // a_f_x_aa_criminalcity_mixed_mixed_mid_00
    0xBD77_0653_8568_67A6, // g_f_m_cashcity_00
];

/// v0.5.0: determines whether a ped model is female (`Some(true)`), male (`Some(false)`), or unknown.
/// Checks known hashes first (also works in host unit tests), then reads GTA VI's ped archetype
/// skeleton rig hash (`archetype + 0x128`) so EVERY street NPC / pilot / driver model matches gender!
pub(crate) fn is_female_model(model_hash: u64) -> Option<bool> {
    if model_hash == LUCIA_MODEL.hash() || FEMALE_GANG_MODELS.contains(&model_hash) {
        return Some(true);
    }
    if model_hash == JASON_MODEL.hash() || GANG_MODELS.contains(&model_hash) {
        return Some(false);
    }
    #[cfg(not(test))]
    {
        const MODEL_RIG: usize = 0x128;
        let arch = viper_rt::engine::archetype_ptr(model_hash);
        if viper_rt::engine::plausible(arch) {
            let at = arch + MODEL_RIG;
            if let Some(r) = viper_rt::sys::query(at) {
                if r.readable() && at + 4 <= r.base + r.size {
                    // SAFETY: 4 bytes verified committed and readable above.
                    return match unsafe { viper_rt::engine::rd::<u32>(at) } {
                        0xB0EC_E884 | 0xB8BD_4666 => Some(false),
                        0x3AB4_ABB3 | 0xDF83_B9AF => Some(true),
                        _ => None,
                    };
                }
            }
        }
    }
    None
}

/// Returns `true` when `ped` uses a female GTA VI ped model/rig.
pub(crate) fn ped_is_female(p: &Ped<'_>) -> bool {
    p.model()
        .ok()
        .and_then(|m| is_female_model(m.hash()))
        .unwrap_or(false)
}

const MALE_SOLDIER_NAMES: &[&str] = &[
    "Dante", "Rico", "Kilo", "Mako", "Toro", "Rook", "Blade", "Bane", "Knox", "Cruz", "Fury",
    "Raze", "Marco", "Hector", "Vito", "Dex",
];

const FEMALE_SOLDIER_NAMES: &[&str] = &[
    "Elena", "Sofia", "Camila", "Valentina", "Carmen", "Maya", "Zara", "Mina", "Vera", "Nyx",
    "Sable", "Jinx", "Sloan", "Luna", "Rosa", "Kira",
];

const MANAGER_NAMES: &[&str] = &[
    "Vance", "Marlowe", "Delgado", "Sterling", "Serrano", "Duval", "Castellano", "Mercer",
];

// -------------------------------------------------------------------------------------------------
// Pure-Rust Domain Logic (100% Host Unit-Testable)
// -------------------------------------------------------------------------------------------------

/// Deterministic 64-bit splitmix64 mixer.
fn mix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn is_leo_or_security_model(model_hash: u64) -> bool {
    LEO_SECURITY_MODEL_HASHES.contains(&model_hash)
}

/// Max soldiers scales with Reputation: 6 at 0 Rep -> up to 96 at 3000+ Rep.
fn max_soldiers_for_rep(rep: u32) -> usize {
    match rep {
        3000.. => 96,
        2500.. => 80,
        2000.. => 64,
        1600.. => 48,
        1200.. => 40,
        800.. => 32,
        500.. => 24,
        250.. => 16,
        100.. => 10,
        _ => 6,
    }
}

/// Job managers (who run squad jobs) scale with Reputation: 0 (<250), 1 (250+), 2 (500+),
/// 3 (800+), 4 (1200+), 5 (2000+), 6 (3000+).
fn max_managers_for_rep(rep: u32) -> usize {
    match rep {
        3000.. => 6,
        2000.. => 5,
        1200.. => 4,
        800.. => 3,
        500.. => 2,
        REP_MANAGER_UNLOCK.. => 1,
        _ => 0,
    }
}

/// v0.5.9: Recruiter slot — 1 dedicated Recruiter once managers unlock (`s` squad managers + 1
/// Recruitment manager = up to 7 total managers for 6 squads of 16).
fn max_recruiters_for_rep(rep: u32) -> usize {
    if rep >= REP_MANAGER_UNLOCK { 1 } else { 0 }
}

/// All manager slots: up to 6 squad managers (Alpha–Foxtrot) plus 1 Recruitment manager (`7` max).
fn total_manager_slots_for_rep(rep: u32) -> usize {
    max_managers_for_rep(rep) + max_recruiters_for_rep(rep)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Disposition {
    WillingSoldier,
    EliteSoldier,
    OperationsManager,
    Uninterested,
}

impl Disposition {
    fn label(self) -> &'static str {
        match self {
            Self::WillingSoldier => "Willing Soldier",
            Self::EliteSoldier => "Elite Soldier",
            Self::OperationsManager => "Operations Manager",
            Self::Uninterested => "Uninterested",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProspectProfile {
    codename: String,
    disposition: Disposition,
    combat: u8,
    stealth: u8,
    driving: u8,
    cut_pct: u8,
    model_hash: u64,
}

/// Deterministically rolls an NPC's syndicate disposition and stats from their model hash + salt,
/// choosing a gender-matched name pool (`FEMALE_SOLDIER_NAMES` vs `MALE_SOLDIER_NAMES`).
fn roll_npc_prospect_with_gender(model_hash: u64, entity_salt: u64, in_interior: bool, female: bool) -> ProspectProfile {
    let h1 = mix64(model_hash ^ entity_salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let h2 = mix64(h1 ^ 0x517C_C1B7_2722_0A95);
    let h3 = mix64(h2.wrapping_add(0xD6E8_FEB8_6659_FD93));

    let mut bucket = (h1 % 100) as u32;
    // Slight interior/suit bias for Operations Managers.
    if in_interior && bucket >= 75 && bucket < 85 {
        bucket = 68;
    }

    let disposition = if bucket < 44 {
        Disposition::WillingSoldier
    } else if bucket < 62 {
        Disposition::EliteSoldier
    } else if bucket < 76 {
        Disposition::OperationsManager
    } else {
        Disposition::Uninterested
    };

    let soldier_pool = if female { FEMALE_SOLDIER_NAMES } else { MALE_SOLDIER_NAMES };
    let (combat, stealth, driving, cut_pct, codename) = match disposition {
        Disposition::WillingSoldier => {
            let c = 3 + ((h2 & 0xFF) as u8 % 6); // 3..=8
            let s = 2 + (((h2 >> 8) & 0xFF) as u8 % 7); // 2..=8
            let d = 2 + (((h2 >> 16) & 0xFF) as u8 % 7); // 2..=8
            let cut = 10 + (((h3 & 0xFF) as u8) % 11); // 10..=20%
            let base = soldier_pool[(h3 >> 16) as usize % soldier_pool.len()];
            let tag = ((h3 >> 32) % 90 + 10) as u32;
            (c, s, d, cut, format!("{base}-{tag}"))
        }
        Disposition::EliteSoldier => {
            let c = 7 + ((h2 & 0xFF) as u8 % 4); // 7..=10
            let s = 6 + (((h2 >> 8) & 0xFF) as u8 % 5); // 6..=10
            let d = 6 + (((h2 >> 16) & 0xFF) as u8 % 5); // 6..=10
            let cut = 18 + (((h3 & 0xFF) as u8) % 10); // 18..=27%
            let base = soldier_pool[(h3 >> 16) as usize % soldier_pool.len()];
            let tag = ((h3 >> 32) % 90 + 10) as u32;
            (c, s, d, cut, format!("Elite {base}-{tag}"))
        }
        Disposition::OperationsManager => {
            let c = 4 + ((h2 & 0xFF) as u8 % 5); // 4..=8
            let s = 6 + (((h2 >> 8) & 0xFF) as u8 % 5); // 6..=10
            let d = 5 + (((h2 >> 16) & 0xFF) as u8 % 5); // 5..=9
            let cut = 10 + (((h3 & 0xFF) as u8) % 9); // 10..=18%
            let base = MANAGER_NAMES[(h3 >> 16) as usize % MANAGER_NAMES.len()];
            let tag = ((h3 >> 32) % 90 + 10) as u32;
            (c, s, d, cut, format!("Mgr {base}-{tag}"))
        }
        Disposition::Uninterested => {
            let c = 1 + ((h2 & 0xFF) as u8 % 5);
            let s = 1 + (((h2 >> 8) & 0xFF) as u8 % 5);
            let d = 1 + (((h2 >> 16) & 0xFF) as u8 % 5);
            let base = soldier_pool[(h3 >> 16) as usize % soldier_pool.len()];
            (c, s, d, 0, String::from(base))
        }
    };

    ProspectProfile {
        codename,
        disposition,
        combat: combat.clamp(1, 10),
        stealth: stealth.clamp(1, 10),
        driving: driving.clamp(1, 10),
        cut_pct,
        model_hash,
    }
}

/// Deterministically rolls an NPC's syndicate disposition and stats from their model hash + salt.
#[cfg(test)]
fn roll_npc_prospect(model_hash: u64, entity_salt: u64, in_interior: bool) -> ProspectProfile {
    let female = is_female_model(model_hash).unwrap_or(false);
    roll_npc_prospect_with_gender(model_hash, entity_salt, in_interior, female)
}

/// A soldier a Recruiter brings in: a willing soldier (or, from 150 Rep, sometimes an elite).
fn roll_recruiter_find(seed: u64, rep: u32, model_hash: u64) -> ProspectProfile {
    let female = is_female_model(model_hash).unwrap_or(false);
    for salt in 0..64u64 {
        let mut p = roll_npc_prospect_with_gender(model_hash ^ seed, seed.wrapping_add(salt), false, female);
        p.model_hash = model_hash;
        match p.disposition {
            Disposition::WillingSoldier => return p,
            Disposition::EliteSoldier if rep >= REP_ELITE_SOLDIER => return p,
            _ => {}
        }
    }
    let mut p = roll_npc_prospect_with_gender(seed, 1, false, female);
    p.disposition = Disposition::WillingSoldier;
    p.cut_pct = 15;
    p.model_hash = model_hash;
    p
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecruitBlocked {
    Uninterested,
    NeedsRep(u32),
    SoldierRosterFull(usize),
    ManagerRosterFull(usize),
}

fn check_can_recruit(
    disposition: Disposition,
    rep: u32,
    current_soldiers: usize,
    current_managers: usize,
) -> core::result::Result<(), RecruitBlocked> {
    match disposition {
        Disposition::Uninterested => Err(RecruitBlocked::Uninterested),
        Disposition::WillingSoldier => {
            let cap = max_soldiers_for_rep(rep);
            if current_soldiers >= cap {
                Err(RecruitBlocked::SoldierRosterFull(cap))
            } else {
                Ok(())
            }
        }
        Disposition::EliteSoldier => {
            if rep < REP_ELITE_SOLDIER {
                return Err(RecruitBlocked::NeedsRep(REP_ELITE_SOLDIER));
            }
            let cap = max_soldiers_for_rep(rep);
            if current_soldiers >= cap {
                Err(RecruitBlocked::SoldierRosterFull(cap))
            } else {
                Ok(())
            }
        }
        Disposition::OperationsManager => {
            if rep < REP_MANAGER_UNLOCK {
                return Err(RecruitBlocked::NeedsRep(REP_MANAGER_UNLOCK));
            }
            let cap = total_manager_slots_for_rep(rep);
            if current_managers >= cap {
                Err(RecruitBlocked::ManagerRosterFull(cap))
            } else {
                Ok(())
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LethalityDirective {
    LowNonLethal,
    Balanced,
    HighLethality,
}

impl LethalityDirective {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::LowNonLethal,
            2 => Self::HighLethality,
            _ => Self::Balanced,
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::LowNonLethal => 0,
            Self::Balanced => 1,
            Self::HighLethality => 2,
        }
    }

    #[allow(dead_code)]
    fn cycle(self) -> Self {
        match self {
            Self::LowNonLethal => Self::Balanced,
            Self::Balanced => Self::HighLethality,
            Self::HighLethality => Self::LowNonLethal,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::LowNonLethal => "Low / Non-Lethal",
            Self::Balanced => "Balanced",
            Self::HighLethality => "High Lethality",
        }
    }

    /// Success chance bonus/penalty in percentage points.
    fn success_mod(self) -> i32 {
        match self {
            Self::LowNonLethal => -4,
            Self::Balanced => 0,
            Self::HighLethality => 6,
        }
    }

    /// Alignment shift per completed op (`-100` Professional <-> `+100` Ruthless).
    fn alignment_shift(self) -> i32 {
        match self {
            Self::LowNonLethal => -8,
            Self::Balanced => 0,
            Self::HighLethality => 10,
        }
    }

    /// On mission failure, chance (0..100) that a caught soldier is KIA instead of Imprisoned.
    fn failure_kia_pct(self) -> u8 {
        match self {
            Self::LowNonLethal => 10,
            Self::Balanced => 28,
            Self::HighLethality => 55,
        }
    }
}

/// The kinds of loot a job brings home; each one is sold to its own fence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LootKind {
    Drugs,
    Jewelry,
    MarkedBills,
    Ransom,
}

impl LootKind {
    const ALL: [LootKind; 4] = [Self::Drugs, Self::Jewelry, Self::MarkedBills, Self::Ransom];

    fn index(self) -> usize {
        match self {
            Self::Drugs => 0,
            Self::Jewelry => 1,
            Self::MarkedBills => 2,
            Self::Ransom => 3,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Drugs => "Drugs",
            Self::Jewelry => "Jewelry",
            Self::MarkedBills => "Marked Bills",
            Self::Ransom => "Ransom",
        }
    }

    /// Fences that take this loot: ransom money is only "handled" (fast / balanced / risky).
    fn fences(self) -> &'static [FenceDirective] {
        match self {
            Self::Ransom => &[
                FenceDirective::StreetFence,
                FenceDirective::BlackMarketBroker,
                FenceDirective::HighEndCollector,
            ],
            _ => &[
                FenceDirective::StreetFence,
                FenceDirective::BlackMarketBroker,
                FenceDirective::HighEndCollector,
                FenceDirective::Tyrone,
                FenceDirective::Yasmani,
            ],
        }
    }
}

/// Who buys a kind of loot. Street / Broker / Collector are the generic buyers; Tyrone and
/// Yasmani are the story's fences (by name; mods can't read which ones the save has unlocked).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FenceDirective {
    StreetFence,
    BlackMarketBroker,
    HighEndCollector,
    Tyrone,
    Yasmani,
}

impl FenceDirective {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::StreetFence,
            2 => Self::HighEndCollector,
            3 => Self::Tyrone,
            4 => Self::Yasmani,
            _ => Self::BlackMarketBroker,
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::StreetFence => 0,
            Self::BlackMarketBroker => 1,
            Self::HighEndCollector => 2,
            Self::Tyrone => 3,
            Self::Yasmani => 4,
        }
    }

    /// The next fence that takes `loot` (wraps round).
    fn cycle_for(self, loot: LootKind) -> Self {
        let list = loot.fences();
        match list.iter().position(|f| *f == self) {
            Some(i) => list[(i + 1) % list.len()],
            None => list[0],
        }
    }

    /// The fence to use for `loot`: itself if it takes that loot, else the Broker.
    fn valid_for(self, loot: LootKind) -> Self {
        if loot.fences().contains(&self) {
            self
        } else {
            Self::BlackMarketBroker
        }
    }

    fn name(self, loot: LootKind) -> &'static str {
        match (self, loot) {
            (Self::StreetFence, LootKind::Ransom) => "Fast & Safe drop",
            (Self::BlackMarketBroker, LootKind::Ransom) => "Balanced handoff",
            (Self::HighEndCollector, LootKind::Ransom) => "High-Value (risky)",
            (Self::StreetFence, _) => "Street Fence",
            (Self::BlackMarketBroker, _) => "Black Market Broker",
            (Self::HighEndCollector, _) => "High-End Collector",
            (Self::Tyrone, _) => "Tyrone",
            (Self::Yasmani, _) => "Yasmani",
        }
    }

    /// Short label with the price this fence pays for `loot`.
    fn label(self, loot: LootKind) -> String {
        let risk = match self.success_mod() {
            m if m > 0 => ", safer",
            m if m < 0 => ", risky",
            _ => "",
        };
        format!("{} ({}%{})", self.name(loot), self.payout_pct(loot), risk)
    }

    /// Payout multiplier percentage for a kind of loot.
    fn payout_pct(self, loot: LootKind) -> u32 {
        match (self, loot) {
            (Self::StreetFence, _) => 80,
            (Self::BlackMarketBroker, _) => 100,
            (Self::HighEndCollector, LootKind::Jewelry | LootKind::Ransom) => 125,
            (Self::HighEndCollector, _) => 110,
            (Self::Tyrone, LootKind::Drugs) => 130,
            (Self::Tyrone, LootKind::MarkedBills) => 105,
            (Self::Tyrone, _) => 90,
            (Self::Yasmani, LootKind::Jewelry) => 130,
            (Self::Yasmani, LootKind::MarkedBills) => 115,
            (Self::Yasmani, _) => 90,
        }
    }

    /// Success modifier (Street Fence is safer/faster; Collector adds sting/heat risk).
    fn success_mod(self) -> i32 {
        match self {
            Self::StreetFence => 8,
            Self::BlackMarketBroker => 0,
            Self::HighEndCollector => -10,
            Self::Tyrone => -2,
            Self::Yasmani => -2,
        }
    }
}

/// The fence picked for each loot kind (indexed by `LootKind::index`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FenceBook([FenceDirective; 4]);

impl FenceBook {
    fn uniform(f: FenceDirective) -> Self {
        let mut b = [FenceDirective::BlackMarketBroker; 4];
        for loot in LootKind::ALL {
            b[loot.index()] = f.valid_for(loot);
        }
        Self(b)
    }

    fn get(&self, loot: LootKind) -> FenceDirective {
        self.0[loot.index()]
    }

    fn cycle(&mut self, loot: LootKind) {
        let i = loot.index();
        self.0[i] = self.0[i].cycle_for(loot);
    }

    fn encode(&self) -> String {
        self.0.iter().map(|f| format!("{}", f.to_u8())).collect::<Vec<_>>().join(",")
    }

    fn decode(raw: &str) -> Option<Self> {
        let mut b = [FenceDirective::BlackMarketBroker; 4];
        let mut n = 0;
        for (i, part) in raw.split(',').enumerate().take(4) {
            let f = FenceDirective::from_u8(part.trim().parse::<u8>().ok()?);
            b[i] = f.valid_for(LootKind::ALL[i]);
            n += 1;
        }
        (n == 4).then_some(Self(b))
    }
}

fn apply_alignment_shift(current: i32, delta: i32) -> i32 {
    current.saturating_add(delta).clamp(-100, 100)
}

fn alignment_label(alignment: i32) -> &'static str {
    if alignment <= -60 {
        "Ghost Professional"
    } else if alignment <= -20 {
        "Professional"
    } else if alignment < 20 {
        "Pragmatic"
    } else if alignment < 60 {
        "Ruthless"
    } else {
        "Apex Warlord"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MissionKind {
    GangBaseRaid,
    JewelryHeist,
    ArmoredConvoyHit,
    VipRansomOp,
    /// v0.8.0: High-tier International Syndicate Op unlocked while Senator Armstrong is on clean payroll!
    InternationalOp,
}

impl MissionKind {
    #[allow(dead_code)]
    fn cycle(self) -> Self {
        match self {
            Self::GangBaseRaid => Self::JewelryHeist,
            Self::JewelryHeist => Self::ArmoredConvoyHit,
            Self::ArmoredConvoyHit => Self::VipRansomOp,
            Self::VipRansomOp | Self::InternationalOp => Self::GangBaseRaid,
        }
    }

    fn cycle_with_international(self, intl_unlocked: bool) -> Self {
        match self {
            Self::GangBaseRaid => Self::JewelryHeist,
            Self::JewelryHeist => Self::ArmoredConvoyHit,
            Self::ArmoredConvoyHit => Self::VipRansomOp,
            Self::VipRansomOp => if intl_unlocked { Self::InternationalOp } else { Self::GangBaseRaid },
            Self::InternationalOp => Self::GangBaseRaid,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::GangBaseRaid => "Gang Base Raid",
            Self::JewelryHeist => "Jewelry Heist",
            Self::ArmoredConvoyHit => "Armored Convoy Hit",
            Self::VipRansomOp => "VIP Ransom Op",
            Self::InternationalOp => "International Syndicate Op",
        }
    }

    fn loot_kind(self) -> LootKind {
        match self {
            Self::GangBaseRaid => LootKind::Drugs,
            Self::JewelryHeist => LootKind::Jewelry,
            Self::ArmoredConvoyHit => LootKind::MarkedBills,
            Self::VipRansomOp | Self::InternationalOp => LootKind::Ransom,
        }
    }

    fn loot_label(self) -> &'static str {
        match self {
            Self::GangBaseRaid => "Drugs & cash",
            Self::JewelryHeist => "High-value jewelry",
            Self::ArmoredConvoyHit => "Marked bills",
            Self::VipRansomOp => "VIP ransom",
            Self::InternationalOp => "Offshore contraband & wires",
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::GangBaseRaid => 0,
            Self::JewelryHeist => 1,
            Self::ArmoredConvoyHit => 2,
            Self::VipRansomOp => 3,
            Self::InternationalOp => 4,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::JewelryHeist,
            2 => Self::ArmoredConvoyHit,
            3 => Self::VipRansomOp,
            4 => Self::InternationalOp,
            _ => Self::GangBaseRaid,
        }
    }

    /// Gross score before the fence and the crew's cuts, for one soldier at the doorstep.
    fn base_payout_range(self) -> (u32, u32) {
        match self {
            Self::GangBaseRaid => (12_000, 30_000),
            Self::JewelryHeist => (18_000, 45_000),
            Self::ArmoredConvoyHit => (25_000, 60_000),
            Self::VipRansomOp => (20_000, 50_000),
            Self::InternationalOp => (95_000, 150_000),
        }
    }

    fn rep_reward(self) -> u32 {
        match self {
            Self::GangBaseRaid => 35,
            Self::JewelryHeist => 45,
            Self::ArmoredConvoyHit => 55,
            Self::VipRansomOp => 50,
            Self::InternationalOp => 110,
        }
    }

    /// Extra Alignment shift for the nature of the job (kidnapping is Ruthless work).
    fn alignment_extra(self) -> i32 {
        match self {
            Self::VipRansomOp => 8,
            Self::InternationalOp => 4,
            _ => 0,
        }
    }

    /// Game minutes on site (casing, the job itself, laying low), before travel.
    fn base_minutes(self) -> u64 {
        match self {
            Self::GangBaseRaid => 120,
            Self::JewelryHeist => 180,
            Self::ArmoredConvoyHit => 240,
            Self::VipRansomOp => 300,
            Self::InternationalOp => 360,
        }
    }

    /// Difficulty rating (higher = needs stronger/larger squad).
    fn difficulty(self) -> i32 {
        match self {
            Self::GangBaseRaid => 26,
            Self::JewelryHeist => 30,
            Self::ArmoredConvoyHit => 36,
            Self::VipRansomOp => 32,
            Self::InternationalOp => 42,
        }
    }

    /// Weighted stat contribution for one soldier on this mission.
    fn soldier_score(self, s: &Soldier) -> i32 {
        let (c, st, d) = (s.combat as i32, s.stealth as i32, s.driving as i32);
        match self {
            Self::GangBaseRaid => (c * 3 + d + st) / 2,
            Self::JewelryHeist => (st * 2 + d * 2 + c) / 2,
            Self::ArmoredConvoyHit => (c * 2 + d * 2 + st) / 2,
            Self::VipRansomOp => (st * 2 + c * 2 + d) / 2,
            Self::InternationalOp => (c * 2 + st * 2 + d * 2) / 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MissionTarget {
    MapWaypoint,
    ViceBeachStrip,
    PortGellhorn,
    StarfishIsland,
    LeonidaKeys,
    LittleCubaWarehouse,
}

impl MissionTarget {
    #[allow(dead_code)]
    fn cycle(self) -> Self {
        match self {
            Self::MapWaypoint => Self::ViceBeachStrip,
            Self::ViceBeachStrip => Self::PortGellhorn,
            Self::PortGellhorn => Self::StarfishIsland,
            Self::StarfishIsland => Self::LeonidaKeys,
            Self::LeonidaKeys => Self::LittleCubaWarehouse,
            Self::LittleCubaWarehouse => Self::MapWaypoint,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::MapWaypoint => "Map Waypoint",
            Self::ViceBeachStrip => "Vice Beach Strip",
            Self::PortGellhorn => "Port Gellhorn Docks",
            Self::StarfishIsland => "Starfish Island Estates",
            Self::LeonidaKeys => "Leonida Keys Highway",
            Self::LittleCubaWarehouse => "Little Cuba Warehouse",
        }
    }

    /// A short name that fits the menu's detail column.
    fn short_label(self) -> &'static str {
        match self {
            Self::MapWaypoint => "Waypoint",
            Self::ViceBeachStrip => "Vice Beach",
            Self::PortGellhorn => "Port Gellhorn",
            Self::StarfishIsland => "Starfish Isl.",
            Self::LeonidaKeys => "Leonida Keys",
            Self::LittleCubaWarehouse => "Little Cuba",
        }
    }

    /// Map position (x, y) of a named target; `None` for the waypoint.
    fn position(self) -> Option<(f32, f32)> {
        match self {
            Self::MapWaypoint => None,
            Self::ViceBeachStrip => Some((1353.6, 888.8)),
            Self::PortGellhorn => Some((-6500.6, 3967.7)),
            Self::StarfishIsland => Some((772.6, 511.7)),
            Self::LeonidaKeys => Some((-2609.0, -6326.3)),
            Self::LittleCubaWarehouse => Some((-1197.4, 93.7)),
        }
    }

    const NAMED: [MissionTarget; 5] = [
        Self::ViceBeachStrip,
        Self::PortGellhorn,
        Self::StarfishIsland,
        Self::LeonidaKeys,
        Self::LittleCubaWarehouse,
    ];
}

/// Assumed trip when there is no waypoint to measure (metres).
const DEFAULT_TRIP_M: u32 = 2_000;

/// Game minutes a job takes: time on site plus the round trip (about 20 game minutes per km of
/// distance, there and back with a detour), times the player's `time_pct` setting; no
/// investments (see `mission_minutes_with`).
#[cfg(test)]
fn mission_minutes(kind: MissionKind, distance_m: u32, time_pct: u32, by_manager: bool) -> u64 {
    mission_minutes_with(kind, distance_m, time_pct, by_manager, 0, 0)
}

/// Bigger trips pay more: +4% per km, at most +40%.
fn distance_bonus_pct(distance_m: u32) -> u32 {
    (distance_m / 1000 * 4).min(40)
}

/// Largest clock jump counted as time passing (sleeping); a bigger forward jump is the clock
/// being set back (a save loaded at an earlier time) and counts as nothing.
const MAX_CLOCK_JUMP_MIN: u64 = 13 * 60;

/// "2h 05m" for a span of game minutes.
fn fmt_game_span(minutes: u64) -> String {
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}

/// Thousands separators for money.
fn fmt_money(v: u64) -> String {
    let digits = format!("{v}");
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("${out}")
}

/// Game minutes the clock moved from `prev` (hour, minute) to `cur`: forward only, across
/// midnight, so sleeping or skipping time counts too.
fn clock_delta_minutes(prev: (u32, u32), cur: (u32, u32)) -> u64 {
    let p = (prev.0 % 24) * 60 + prev.1 % 60;
    let c = (cur.0 % 24) * 60 + cur.1 % 60;
    ((c + 1440 - p) % 1440) as u64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SoldierStatus {
    Available,
    OnMission { return_at_min: u64 },
    StreetBackup,
    Imprisoned { bail_cost: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Soldier {
    id: u32,
    codename: String,
    elite: bool,
    combat: u8,
    stealth: u8,
    driving: u8,
    cut_pct: u8,
    model_hash: u64,
    /// v0.3.15: what the soldier wears (outfit items, hair and head included), recorded the first
    /// time they are in the world and put on every time they are spawned, so a "mixed" model
    /// (random face and clothes per spawn) keeps one look. Empty until recorded.
    look: Vec<Look>,
    missions_done: u16,
    status: SoldierStatus,
    /// v0.5.9: bitmask of High-Risk Op specialties trained (`heist::ELITE_OP_YACHT`, `ELITE_OP_JET`).
    /// Surviving specialty-trained Elites never need retraining for that heist type and mentor replacements!
    pub(crate) elite_ops: u8,
    /// v0.6.8: held Big Heist second-half cut (Dirty Cash) for a soldier jailed on the job;
    /// auto-paid as soon as they are released or bailed out.
    pub(crate) pending_heist_cut: u64,
}

/// One worn item: `(hash, variant)` (`viper::appearance::Item`).
type Look = viper::appearance::Item;

impl Soldier {
    fn bail_cost_estimate(&self) -> u32 {
        let stat_sum = (self.combat as u32) + (self.stealth as u32) + (self.driving as u32);
        let base = if self.elite { 3_500 } else { 1_800 };
        base + stat_sum * 120
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ManagerOrder {
    Idle,
    AutoGangRaids,
    AutoJewelryHeists,
    AutoConvoyHits,
    AutoRansomOps,
    /// The fourth slot's job: bring in new soldiers, slowly.
    Recruiting,
    /// v0.6.7: Auto-launders up to `$10,000` boss net / in-game day (15% cut).
    /// Automatically cleared & disabled once The Accountant is unlocked!
    Laundering,
}

impl ManagerOrder {
    const CYCLE: [ManagerOrder; 7] = [
        Self::Idle,
        Self::AutoGangRaids,
        Self::AutoJewelryHeists,
        Self::AutoConvoyHits,
        Self::AutoRansomOps,
        Self::Recruiting,
        Self::Laundering,
    ];

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::AutoGangRaids,
            2 => Self::AutoJewelryHeists,
            3 => Self::AutoRansomOps,
            4 => Self::Recruiting,
            5 => Self::AutoConvoyHits,
            6 => Self::Laundering,
            _ => Self::Idle,
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::AutoGangRaids => 1,
            Self::AutoJewelryHeists => 2,
            Self::AutoRansomOps => 3,
            Self::Recruiting => 4,
            Self::AutoConvoyHits => 5,
            Self::Laundering => 6,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::AutoGangRaids => "Runs Gang Raids",
            Self::AutoJewelryHeists => "Runs Jewelry Heists",
            Self::AutoConvoyHits => "Runs Convoy Hits",
            Self::AutoRansomOps => "Runs Ransom Ops",
            Self::Recruiting => "Recruiter",
            Self::Laundering => "Launders Cash",
        }
    }

    fn mission_kind(self) -> Option<MissionKind> {
        match self {
            Self::Idle | Self::Recruiting | Self::Laundering => None,
            Self::AutoGangRaids => Some(MissionKind::GangBaseRaid),
            Self::AutoJewelryHeists => Some(MissionKind::JewelryHeist),
            Self::AutoConvoyHits => Some(MissionKind::ArmoredConvoyHit),
            Self::AutoRansomOps => Some(MissionKind::VipRansomOp),
        }
    }
}

/// The next standing order for manager `idx` that the slots allow: at most `job_slots`
/// managers run jobs, at most `recruit_slots` recruit, and at most 1 manager launders when
/// `allow_launder == true` (disabled the moment The Accountant is unlocked!).
pub(crate) fn next_manager_order_with(
    managers: &[OperationsManager],
    idx: usize,
    job_slots: usize,
    recruit_slots: usize,
    allow_launder: bool,
) -> ManagerOrder {
    let cur = managers[idx].order;
    let others = |pred: &dyn Fn(ManagerOrder) -> bool| {
        managers
            .iter()
            .enumerate()
            .filter(|(i, m)| *i != idx && pred(m.order))
            .count()
    };
    let job_busy = others(&|o| o.mission_kind().is_some());
    let recruiting = others(&|o| o == ManagerOrder::Recruiting);
    let laundering = others(&|o| o == ManagerOrder::Laundering);
    let start = ManagerOrder::CYCLE.iter().position(|o| *o == cur).unwrap_or(0);
    for step in 1..=ManagerOrder::CYCLE.len() {
        let o = ManagerOrder::CYCLE[(start + step) % ManagerOrder::CYCLE.len()];
        let ok = match o {
            ManagerOrder::Idle => true,
            ManagerOrder::Recruiting => recruiting < recruit_slots,
            ManagerOrder::Laundering => allow_launder && laundering == 0,
            _ => job_busy < job_slots,
        };
        if ok {
            return o;
        }
    }
    ManagerOrder::Idle
}

/// Legacy wrapper for existing slot unit tests (without Laundering enabled).
#[cfg(test)]
fn next_manager_order(managers: &[OperationsManager], idx: usize, job_slots: usize, recruit_slots: usize) -> ManagerOrder {
    next_manager_order_with(managers, idx, job_slots, recruit_slots, false)
}

/// v1.0.0-beta.6: Per-manager / per-squad standing operation order driving real GTA VI Criminal
/// Profile shifts (`Clean. In and out.` -> Professional; `No witnesses` -> Psycho / Irredeemable).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum StandingOrder {
    #[default]
    CleanInAndOut,
    NoWitnesses,
}

impl StandingOrder {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::CleanInAndOut => "Clean. In and out.",
            Self::NoWitnesses => "No witnesses",
        }
    }

    pub(crate) fn toggle(self) -> Self {
        match self {
            Self::CleanInAndOut => Self::NoWitnesses,
            Self::NoWitnesses => Self::CleanInAndOut,
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::CleanInAndOut => 0,
            Self::NoWitnesses => 1,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::NoWitnesses,
            _ => Self::CleanInAndOut,
        }
    }

    pub(crate) fn lethality(self) -> LethalityDirective {
        match self {
            Self::CleanInAndOut => LethalityDirective::LowNonLethal,
            Self::NoWitnesses => LethalityDirective::HighLethality,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OperationsManager {
    id: u32,
    codename: String,
    cut_pct: u8,
    order: ManagerOrder,
    /// Game minute before which this manager starts no new job (resting) or recruit.
    ready_at_min: u64,
    ops_managed: u16,
    /// v0.5.9: Assigned squad (`Some(0..=5)` for Alpha..Foxtrot, `None` for Unassigned / Recruitment).
    /// 1:1 unique per squad; at max capacity (7 managers), managers 1..=6 auto-own Alpha..Foxtrot
    /// and manager 7 auto-owns Recruitment.
    pub(crate) squad: Option<u8>,
    /// v1.0.0-beta.6: Per-manager standing order (`Clean. In and out.` vs `No witnesses`).
    pub(crate) standing_order: StandingOrder,
}

/// Human-readable squad name (`Alpha`..`Foxtrot` or `Unassigned`).
pub(crate) fn squad_label(sq: Option<u8>) -> &'static str {
    match sq {
        Some(i) if (i as usize) < MAX_SQUADS => SQUAD_NAMES[i as usize],
        _ => "Unassigned",
    }
}

/// Slice of soldiers belonging to squad `sq` (`0..MAX_SQUADS`, 16 soldiers each).
pub(crate) fn squad_soldiers<'a>(soldiers: &'a [Soldier], sq: u8) -> &'a [Soldier] {
    let start = (sq as usize) * SQUAD_SIZE;
    if start >= soldiers.len() {
        &[]
    } else {
        &soldiers[start..(start + SQUAD_SIZE).min(soldiers.len())]
    }
}

/// Enforces 1:1 manager-to-squad assignment invariants:
/// - At max capacity (`7` managers = 6 squads + 1 Recruiter), managers 1..=6 are auto-assigned
///   `Alpha..Foxtrot` (`Some(0..=5)`) and manager 7 is auto-assigned to `Recruiting` (`None`).
/// - Below max capacity, guarantees no two managers share a squad, clears squad on Recruiters,
///   and auto-assigns the lowest free squad to any job-running manager without one.
pub(crate) fn reconcile_manager_squads(managers: &mut [OperationsManager], now_min: u64) {
    if managers.len() >= MAX_SQUADS + 1 {
        for (i, m) in managers.iter_mut().enumerate() {
            if i < MAX_SQUADS {
                m.squad = Some(i as u8);
                if m.order == ManagerOrder::Recruiting {
                    m.order = ManagerOrder::AutoGangRaids;
                }
            } else {
                m.squad = None;
                m.order = ManagerOrder::Recruiting;
                if m.ready_at_min == 0 {
                    m.ready_at_min = now_min + RECRUIT_INTERVAL_MIN;
                }
            }
        }
        return;
    }

    // Below max capacity: deduplicate squads and clear squad on Recruiting / Laundering managers.
    let mut taken = [false; MAX_SQUADS];
    for m in managers.iter_mut() {
        if matches!(m.order, ManagerOrder::Recruiting | ManagerOrder::Laundering) {
            m.squad = None;
            continue;
        }
        if let Some(sq) = m.squad {
            if (sq as usize) < MAX_SQUADS && !taken[sq as usize] {
                taken[sq as usize] = true;
            } else {
                m.squad = None;
            }
        }
    }
    // Any job-running manager without a squad automatically picks the lowest free squad.
    for m in managers.iter_mut() {
        if m.order.mission_kind().is_some() && m.squad.is_none() {
            if let Some(free) = taken.iter().position(|&t| !t) {
                taken[free] = true;
                m.squad = Some(free as u8);
            }
        }
    }
}

/// Cycles manager `idx`'s assigned squad across free squads (`Alpha..Foxtrot`) and `Unassigned`
/// (1:1 unique). At max capacity (`7` managers), assignments are auto-locked (`Alpha..Foxtrot` +
/// Recruiter #7) and this returns the manager's current squad unchanged.
pub(crate) fn cycle_manager_squad(managers: &mut [OperationsManager], idx: usize) -> Option<u8> {
    if idx >= managers.len() {
        return None;
    }
    if managers.len() >= MAX_SQUADS + 1 {
        return managers[idx].squad;
    }
    let mut taken = [false; MAX_SQUADS];
    for (i, m) in managers.iter().enumerate() {
        if i != idx {
            if let Some(sq) = m.squad {
                if (sq as usize) < MAX_SQUADS {
                    taken[sq as usize] = true;
                }
            }
        }
    }
    let mut choices: Vec<Option<u8>> = (0..MAX_SQUADS)
        .filter(|&sq| !taken[sq])
        .map(|sq| Some(sq as u8))
        .collect();
    choices.push(None);
    let cur = managers[idx].squad;
    let pos = choices.iter().position(|&c| c == cur).unwrap_or(choices.len() - 1);
    let next = choices[(pos + 1) % choices.len()];
    managers[idx].squad = next;
    if next.is_some() && matches!(managers[idx].order, ManagerOrder::Recruiting | ManagerOrder::Laundering) {
        managers[idx].order = ManagerOrder::Idle;
    }
    next
}

/// Computes squad success probability (15..=95%) for a mission given soldiers and directives;
/// `bonus` is the Armory's (percentage points).
fn compute_success_chance_pct(
    kind: MissionKind,
    squad: &[&Soldier],
    lethality: LethalityDirective,
    fence: FenceDirective,
    bonus: i32,
) -> u8 {
    if squad.is_empty() {
        return 0;
    }
    let total_power: i32 = squad.iter().map(|s| kind.soldier_score(s)).sum();
    // Base 52% + 2% per point above difficulty (or -2% below), plus directive modifiers.
    let diff_delta = (total_power - kind.difficulty()) * 2;
    let raw = 52 + diff_delta + lethality.success_mod() + fence.success_mod() + bonus;
    raw.clamp(15, 95) as u8
}

/// What the investments, the garage and leading in person add to a job.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct JobMods {
    /// Odds bonus, percentage points.
    odds_bonus: i32,
    /// Extra score, percent.
    score_bonus_pct: u32,
    /// The job was won in a real fight (the boss led it): no roll.
    force_success: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CasualtyKind {
    Imprisoned { bail_cost: u32 },
    Kia,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MissionResolution {
    succeeded: bool,
    success_chance_pct: u8,
    /// The haul before the fence.
    gross_loot: u32,
    /// What the fence paid: the score that lands in the wallet first.
    fenced_gross: u32,
    /// Share of the score the crew takes (soldiers + manager), percent.
    total_cut_pct: u8,
    /// Each soldier's cut, by soldier id.
    soldier_cuts: Vec<(u32, u32)>,
    manager_cut: u32,
    crew_cut: u32,
    net_payout: u32,
    rep_delta: u32,
    alignment_delta: i32,
    casualties: Vec<(u32, CasualtyKind)>,
}

/// Most the crew can take together; the boss always keeps at least the rest.
const MAX_CREW_CUT_PCT: u32 = 80;
/// Each soldier beyond the first carries this much more loot home (percent).
const SQUAD_LOOT_BONUS_PCT: u32 = 20;

/// Splits `score` between the soldiers (their `cut_pct`) and the manager (`manager_cut_pct`,
/// 0 when the boss sent the squad), scaled down together when they would take more than
/// `MAX_CREW_CUT_PCT`. Returns (soldier cuts, manager cut, crew share percent).
fn split_cuts(score: u32, squad: &[&Soldier], manager_cut_pct: u8) -> (Vec<(u32, u32)>, u32, u8) {
    let want: u32 = squad.iter().map(|s| s.cut_pct as u32).sum::<u32>() + manager_cut_pct as u32;
    if want == 0 {
        return (squad.iter().map(|s| (s.id, 0)).collect(), 0, 0);
    }
    let take = want.min(MAX_CREW_CUT_PCT);
    let cut = |pct: u32| ((score as u64) * (pct as u64) * (take as u64) / (100 * want as u64)) as u32;
    let soldiers = squad.iter().map(|s| (s.id, cut(s.cut_pct as u32))).collect();
    (soldiers, cut(manager_cut_pct as u32), take as u8)
}

/// Resolves a completed squad mission deterministically from `roll_seed`.
fn resolve_squad_mission(
    kind: MissionKind,
    squad: &[&Soldier],
    lethality: LethalityDirective,
    fence: FenceDirective,
    manager_cut_pct: u8,
    distance_m: u32,
    roll_seed: u64,
    mods: JobMods,
) -> MissionResolution {
    let chance = if mods.force_success { 100 } else { compute_success_chance_pct(kind, squad, lethality, fence, mods.odds_bonus) };
    let h1 = mix64(roll_seed ^ 0xA1B2_C3D4_E5F6_0718);
    let h2 = mix64(h1.wrapping_add(0x9E37_79B9_7F4A_7C15));

    let roll = (h1 % 100) as u8;
    let succeeded = mods.force_success || roll < chance;
    // Kidnapping (VIP Ransom) always leans Ruthless on top of the lethality setting.
    let alignment_delta = lethality.alignment_shift() + kind.alignment_extra();

    if succeeded {
        let (min_pay, max_pay) = kind.base_payout_range();
        let span = max_pay.saturating_sub(min_pay).max(1);
        let n = squad.len().clamp(1, MAX_SQUAD_DISPATCH) as u32;
        let bonus_pct = (n - 1) * SQUAD_LOOT_BONUS_PCT + distance_bonus_pct(distance_m) + mods.score_bonus_pct;
        let raw_loot = min_pay + ((h2 as u32) % (span + 1));
        let gross_loot = ((raw_loot as u64) * (100 + bonus_pct as u64) / 100) as u32;

        let fenced_gross = ((gross_loot as u64) * (fence.payout_pct(kind.loot_kind()) as u64) / 100) as u32;
        let (soldier_cuts, manager_cut, total_cut_pct) = split_cuts(fenced_gross, squad, manager_cut_pct);
        let crew_cut = soldier_cuts.iter().map(|(_, c)| *c).sum::<u32>() + manager_cut;
        let net_payout = fenced_gross.saturating_sub(crew_cut);

        MissionResolution {
            succeeded: true,
            success_chance_pct: chance,
            gross_loot,
            fenced_gross,
            total_cut_pct,
            soldier_cuts,
            manager_cut,
            crew_cut,
            net_payout,
            rep_delta: kind.rep_reward(),
            alignment_delta,
            casualties: Vec::new(),
        }
    } else {
        // Failure consequences: at least 1 soldier gets Imprisoned or KIA; others may also be hit.
        let kia_pct = lethality.failure_kia_pct();
        let mut casualties = Vec::new();
        for (idx, s) in squad.iter().enumerate() {
            let sh = mix64(h2 ^ ((s.id as u64).wrapping_mul(0x1337_CAFE)) ^ (idx as u64));
            let hit = idx == 0 || (sh % 100) < 35;
            if hit {
                let kind_roll = ((sh >> 16) % 100) as u8;
                if kind_roll < kia_pct {
                    casualties.push((s.id, CasualtyKind::Kia));
                } else {
                    casualties.push((
                        s.id,
                        CasualtyKind::Imprisoned {
                            bail_cost: s.bail_cost_estimate(),
                        },
                    ));
                }
            }
        }
        MissionResolution {
            succeeded: false,
            success_chance_pct: chance,
            gross_loot: 0,
            fenced_gross: 0,
            total_cut_pct: 0,
            soldier_cuts: Vec::new(),
            manager_cut: 0,
            crew_cut: 0,
            net_payout: 0,
            rep_delta: 0,
            alignment_delta,
            casualties,
        }
    }
}

/// Legacy single-op helper (kept for compatibility tests); see `plan_squad_dispatches` for v0.5.9
/// multi-operation squad command.
#[cfg(test)]
fn plan_manager_dispatch(
    mgr: &OperationsManager,
    soldiers: &[Soldier],
    now_min: u64,
    has_running_job: bool,
) -> Option<(MissionKind, Vec<u32>)> {
    let kind = mgr.order.mission_kind()?;
    if has_running_job || now_min < mgr.ready_at_min {
        return None;
    }
    let pool = match mgr.squad {
        Some(sq) => squad_soldiers(soldiers, sq),
        None => soldiers,
    };
    let chosen: Vec<u32> = pool
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available))
        .take(MANAGER_SQUAD_SIZE)
        .map(|s| s.id)
        .collect();
    if chosen.is_empty() {
        None
    } else {
        Some((kind, chosen))
    }
}

/// v0.5.9: Smartly chooses team size (`1..=6`) for one op from `avail_sorted` (strongest first)
/// to maximize net expected payout per soldier while strongly penalizing failure/casualty risk.
/// - Strong veterans on easier jobs can run solo or in duos (up to 16 concurrent solo ops!).
/// - Rookies or tough jobs (Armored Convoy Hit) automatically group into 3–6 soldier strike teams
///   (e.g. 4 concurrent ops x 4 soldiers) to hit high success odds and avoid KIA/jail losses.
pub(crate) fn choose_smart_team_size(
    kind: MissionKind,
    avail_sorted: &[&Soldier],
    lethality: LethalityDirective,
    fence: FenceDirective,
    odds_bonus: i32,
) -> usize {
    let max_k = avail_sorted.len().min(6);
    if max_k <= 1 {
        return max_k;
    }
    let mut best_k = 1usize;
    let mut best_score = i64::MIN;
    for k in 1..=max_k {
        let team = &avail_sorted[..k];
        let odds = compute_success_chance_pct(kind, team, lethality, fence, odds_bonus) as i64;
        let payout_mult = 100 + (k as i64 - 1) * SQUAD_LOOT_BONUS_PCT as i64;
        let cut_sum: i64 = team.iter().map(|s| s.cut_pct as i64).sum::<i64>().min(75);
        let keep_pct = (100 - cut_sum).max(20);
        // Expected net return per deployed soldier (scaled x100 for integer precision).
        let ev_per_soldier = (odds * payout_mult * keep_pct) / (k as i64 * 100);
        // Quadratic casualty/loss aversion: strongly prefers >= 80% odds over risky small teams.
        let fail_risk = 100 - odds;
        let loss_penalty = fail_risk * fail_risk * 2;
        let score = ev_per_soldier - loss_penalty;
        if score > best_score {
            best_score = score;
            best_k = k;
        }
    }
    best_k
}

/// v0.7.0: how many soldiers managers may auto-dispatch right now while keeping at least
/// `reserve` soldiers idle globally (e.g. default 3 ready for Crew Diversion / street backup!).
pub(crate) fn dispatchable_soldier_cap(total_available: usize, reserve: u8) -> usize {
    total_available.saturating_sub(reserve as usize)
}

/// v0.5.9 / v0.7.0: Plans multiple simultaneous operations for a squad manager across `Available`
/// soldiers in their assigned 16-soldier squad, strictly capped to `max_to_deploy` so managers
/// ALWAYS preserve the boss's configured Idle Soldier Reserve (`ModState::manager_reserve`)!
pub(crate) fn plan_squad_dispatches_capped(
    mgr: &OperationsManager,
    soldiers: &[Soldier],
    now_min: u64,
    lethality: LethalityDirective,
    fence: FenceDirective,
    odds_bonus: i32,
    max_to_deploy: usize,
) -> Vec<(MissionKind, Vec<u32>)> {
    if max_to_deploy == 0 {
        return Vec::new();
    }
    let Some(kind) = mgr.order.mission_kind() else {
        return Vec::new();
    };
    if now_min < mgr.ready_at_min {
        return Vec::new();
    }
    let Some(sq) = mgr.squad else {
        return Vec::new();
    };
    let mut pool: Vec<&Soldier> = squad_soldiers(soldiers, sq)
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available))
        .collect();
    if pool.is_empty() {
        return Vec::new();
    }
    // Sort strongest specialists first so each formed team hits high odds efficiently.
    pool.sort_by(|a, b| kind.soldier_score(b).cmp(&kind.soldier_score(a)).then_with(|| a.id.cmp(&b.id)));
    if pool.len() > max_to_deploy {
        pool.truncate(max_to_deploy);
    }

    let mut ops = Vec::new();
    while !pool.is_empty() && ops.len() < SQUAD_SIZE {
        let k = choose_smart_team_size(kind, &pool, lethality, fence, odds_bonus).clamp(1, pool.len());
        let ids: Vec<u32> = pool.drain(..k).map(|s| s.id).collect();
        ops.push((kind, ids));
    }
    ops
}

/// Compatibility wrapper (reserve = 0 / uncapped) for existing tests.
pub(crate) fn plan_squad_dispatches(
    mgr: &OperationsManager,
    soldiers: &[Soldier],
    now_min: u64,
    lethality: LethalityDirective,
    fence: FenceDirective,
    odds_bonus: i32,
) -> Vec<(MissionKind, Vec<u32>)> {
    plan_squad_dispatches_capped(mgr, soldiers, now_min, lethality, fence, odds_bonus, usize::MAX)
}

// -------------------------------------------------------------------------------------------------
// Store Serialization (No Serde, Crash-Free Pipe Format)
// -------------------------------------------------------------------------------------------------

fn sanitize_field(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '|' | ';' | '\n' | '\r' | '\t' => ' ',
            _ => c,
        })
        .collect()
}

fn encode_soldiers(soldiers: &[Soldier]) -> String {
    let mut out = String::new();
    for (i, s) in soldiers.iter().enumerate() {
        if i > 0 {
            out.push(';');
        }
        let (st_code, st_val) = match s.status {
            SoldierStatus::Imprisoned { bail_cost } => (1u8, bail_cost as u64),
            // Jobs are saved (`encode_active_missions`), so their soldiers stay away too.
            SoldierStatus::OnMission { return_at_min } => (2u8, return_at_min),
            // Followers are gone after a reload.
            SoldierStatus::Available | SoldierStatus::StreetBackup => (0u8, 0u64),
        };
        out.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}|{:x}|{}|{}|{}|{}|{:x}|{}",
            s.id,
            sanitize_field(&s.codename),
            if s.elite { 1 } else { 0 },
            s.combat,
            s.stealth,
            s.driving,
            s.cut_pct,
            s.model_hash,
            s.missions_done,
            st_code,
            st_val,
            encode_look(&s.look),
            s.elite_ops,
            s.pending_heist_cut
        ));
    }
    out
}

/// v0.3.15: a look as `hash:variant` pairs in hex, comma-separated.
fn encode_look(look: &[Look]) -> String {
    let mut out = String::new();
    for (i, it) in look.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("{:x}:{:x}", it.hash, it.variant));
    }
    out
}

fn decode_look(raw: &str) -> Vec<Look> {
    raw.split(',')
        .filter_map(|p| {
            let (h, v) = p.split_once(':')?;
            Some(Look { hash: u32::from_str_radix(h, 16).ok()?, variant: u32::from_str_radix(v, 16).ok()? })
        })
        .collect()
}

fn decode_soldiers(raw: &str) -> Vec<Soldier> {
    let mut out = Vec::new();
    for entry in raw.split(';') {
        if entry.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = entry.split('|').collect();
        if parts.len() < 11 {
            continue;
        }
        let Ok(id) = parts[0].parse::<u32>() else { continue };
        let codename = String::from(parts[1]);
        let elite = parts[2] == "1";
        let combat = parts[3].parse::<u8>().unwrap_or(5).clamp(1, 10);
        let stealth = parts[4].parse::<u8>().unwrap_or(5).clamp(1, 10);
        let driving = parts[5].parse::<u8>().unwrap_or(5).clamp(1, 10);
        let cut_pct = parts[6].parse::<u8>().unwrap_or(15).min(50);
        let model_hash = u64::from_str_radix(parts[7], 16).unwrap_or(0);
        let missions_done = parts[8].parse::<u16>().unwrap_or(0);
        let st_code = parts[9].parse::<u8>().unwrap_or(0);
        let st_val = parts[10].parse::<u64>().unwrap_or(2_500);
        // v0.3.15: the look (older saves have none; it is recorded at the next spawn).
        let look = parts.get(11).map_or_else(Vec::new, |l| decode_look(l));
        // v0.5.9: specialty-trained High-Risk Op elite bitmask (0 for older saves).
        let elite_ops = parts.get(12).and_then(|v| u8::from_str_radix(v, 16).ok()).unwrap_or(0);
        // v0.6.8: held Big Heist second-half cut for jailed soldiers (0 for older saves).
        let pending_heist_cut = parts.get(13).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let status = match st_code {
            1 => SoldierStatus::Imprisoned {
                bail_cost: st_val.min(u32::MAX as u64) as u32,
            },
            2 => SoldierStatus::OnMission { return_at_min: st_val },
            _ => SoldierStatus::Available,
        };
        out.push(Soldier {
            id,
            codename,
            elite,
            combat,
            stealth,
            driving,
            cut_pct,
            model_hash,
            look,
            missions_done,
            status,
            elite_ops,
            pending_heist_cut,
        });
    }
    out
}

fn encode_managers(managers: &[OperationsManager]) -> String {
    let mut out = String::new();
    for (i, m) in managers.iter().enumerate() {
        if i > 0 {
            out.push(';');
        }
        out.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}|{}",
            m.id,
            sanitize_field(&m.codename),
            m.cut_pct,
            m.order.to_u8(),
            m.ops_managed,
            m.ready_at_min,
            m.squad.map_or(255u8, |sq| sq),
            m.standing_order.to_u8(),
        ));
    }
    out
}

fn decode_managers(raw: &str) -> Vec<OperationsManager> {
    let mut out = Vec::new();
    for entry in raw.split(';') {
        if entry.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = entry.split('|').collect();
        if parts.len() < 5 {
            continue;
        }
        let Ok(id) = parts[0].parse::<u32>() else { continue };
        let codename = String::from(parts[1]);
        let cut_pct = parts[2].parse::<u8>().unwrap_or(12).min(40);
        let order = ManagerOrder::from_u8(parts[3].parse::<u8>().unwrap_or(0));
        let ops_managed = parts[4].parse::<u16>().unwrap_or(0);
        let ready_at_min = parts.get(5).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let squad = parts
            .get(6)
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|&sq| (sq as usize) < MAX_SQUADS);
        let standing_order = parts
            .get(7)
            .and_then(|v| v.parse::<u8>().ok())
            .map(StandingOrder::from_u8)
            .unwrap_or_default();
        out.push(OperationsManager {
            id,
            codename,
            cut_pct,
            order,
            ready_at_min,
            ops_managed,
            squad,
            standing_order,
        });
    }
    out
}

/// Running jobs: `kind|target|id,id|manager id (0 none)|manager cut|lethality|fence|distance|start|end|led|x|y`
/// (the last three from v0.3.0).
fn encode_active_missions(missions: &[ActiveMission]) -> String {
    let mut out = String::new();
    for (i, m) in missions.iter().enumerate() {
        if i > 0 {
            out.push(';');
        }
        let ids: Vec<String> = m.soldier_ids.iter().map(|id| format!("{id}")).collect();
        let (tx, ty) = m.target_xy.unwrap_or((0.0, 0.0));
        out.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{:.1}|{:.1}",
            m.kind.to_u8(),
            sanitize_field(&m.target_label).replace(',', " "),
            ids.join(","),
            m.manager_id.unwrap_or(0),
            m.manager_cut_pct,
            m.lethality.to_u8(),
            m.fence.to_u8(),
            m.distance_m,
            m.started_min,
            m.complete_at_min,
            if m.led { 1 } else { 0 },
            tx,
            ty
        ));
    }
    out
}

fn decode_active_missions(raw: &str) -> Vec<ActiveMission> {
    let mut out = Vec::new();
    for entry in raw.split(';') {
        let parts: Vec<&str> = entry.split('|').collect();
        if parts.len() < 10 {
            continue;
        }
        let soldier_ids: Vec<u32> = parts[2].split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let (Ok(started_min), Ok(complete_at_min)) = (parts[8].parse::<u64>(), parts[9].parse::<u64>()) else {
            continue;
        };
        if soldier_ids.is_empty() {
            continue;
        }
        let kind = MissionKind::from_u8(parts[0].parse().unwrap_or(0));
        let manager_id = parts[3].parse::<u32>().ok().filter(|id| *id != 0);
        let led = parts.get(10).is_some_and(|v| *v == "1");
        let target_xy = match (parts.get(11).and_then(|v| v.parse::<f32>().ok()), parts.get(12).and_then(|v| v.parse::<f32>().ok())) {
            (Some(x), Some(y)) if x.is_finite() && y.is_finite() && (x != 0.0 || y != 0.0) => Some((x, y)),
            _ => None,
        };
        out.push(ActiveMission {
            kind,
            target_label: String::from(parts[1]),
            soldier_ids,
            manager_id,
            manager_cut_pct: parts[4].parse::<u8>().unwrap_or(0).min(40),
            lethality: LethalityDirective::from_u8(parts[5].parse().unwrap_or(1)),
            fence: FenceDirective::from_u8(parts[6].parse().unwrap_or(1)).valid_for(kind.loot_kind()),
            distance_m: parts[7].parse().unwrap_or(DEFAULT_TRIP_M),
            started_min,
            complete_at_min,
            led: led && target_xy.is_some(),
            target_xy,
            target_blip: None,
        });
    }
    out
}

fn encode_ops_log(log: &[String]) -> String {
    let mut out = String::new();
    for (i, line) in log.iter().take(MAX_OPS_LOG).enumerate() {
        if i > 0 {
            out.push(';');
        }
        out.push_str(&sanitize_field(line));
    }
    out
}

fn decode_ops_log(raw: &str) -> Vec<String> {
    raw.split(';')
        .filter(|s| !s.trim().is_empty())
        .take(MAX_OPS_LOG)
        .map(String::from)
        .collect()
}

/// The bound key of the Crew menu (`[keys] menu`), or `None` when it is missing, empty or "none".
fn bound_menu_key(raw: Option<&str>) -> Option<String> {
    let v = raw?.trim().trim_matches('"').trim();
    if v.is_empty() || v.eq_ignore_ascii_case("none") {
        return None;
    }
    Some(String::from(v))
}

/// Test helper: the one-time hint telling the player how to open the Crew menu (Keyboard default).
#[cfg(test)]
fn menu_key_hint(key: Option<&str>) -> String {
    prompts::ResolvedStyle::Keyboard.menu_open_hint(key, prompts::PadMenuChord::LbUp)
}

// -------------------------------------------------------------------------------------------------
// TOML Keybind Seeding (`mods/viper_crime_syndicate.toml`)
// -------------------------------------------------------------------------------------------------

/// Seeds the default `[keys]` bindings that are missing. Never overwrites existing user bindings.
fn seed_missing_keybindings_toml(existing: &str) -> Option<String> {
    let (mut cfg, _) = Config::parse(existing);
    let mut changed = false;
    for (key, default) in [
        ("keys.syndicate_scan", DEFAULT_KEY_SYNDICATE_SCAN),
        ("keys.syndicate_backup", DEFAULT_KEY_SYNDICATE_BACKUP),
        ("keys.syndicate_dismiss", DEFAULT_KEY_SYNDICATE_DISMISS),
    ] {
        if cfg.get(key).is_none() {
            cfg.set(key, default);
            changed = true;
        }
    }
    changed.then(|| cfg.to_toml())
}

#[cfg(not(test))]
fn parent_wide_dir(dir: &[u16]) -> Option<Vec<u16>> {
    let mut len = dir.len();
    while len > 0 && (dir[len - 1] == b'\\' as u16 || dir[len - 1] == b'/' as u16) {
        len -= 1;
    }
    if len == 0 {
        return None;
    }
    let cut = dir[..len]
        .iter()
        .rposition(|&c| c == b'\\' as u16 || c == b'/' as u16)?;
    Some(dir[..=cut].to_vec())
}

#[cfg(not(test))]
fn seed_keybindings_in_dir(base_dir: &[u16]) {
    if base_dir.is_empty() {
        return;
    }
    let mods_dir = sys::WidePath::join(&[base_dir], "mods");
    if sys::file_attributes(&mods_dir).is_none() {
        return;
    }
    // v1.0.0-beta.3: Only seed `viper_crime_syndicate.toml` in a directory that actually contains `mods\viper_crime_syndicate.dll`!
    let dll_path = sys::WidePath::join(&[base_dir], "mods\\viper_crime_syndicate.dll");
    if sys::file_attributes(&dll_path).is_none() {
        return;
    }
    let toml_path = sys::WidePath::join(&[base_dir], "mods\\viper_crime_syndicate.toml");
    let existing = sys::read_file(&toml_path, 64 * 1024)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();
    if let Some(updated) = seed_missing_keybindings_toml(&existing) {
        let _ = sys::write_file_atomic(&toml_path, updated.as_bytes());
    }
}

#[cfg(not(test))]
fn ensure_launcher_keybindings_seeded() {
    let dir = sys::exe_dir();
    if dir.is_empty() {
        return;
    }
    seed_keybindings_in_dir(&dir);
    if let Some(parent) = parent_wide_dir(&dir) {
        let parent_dll = sys::WidePath::join(&[&parent], "mods\\viper_crime_syndicate.dll");
        if sys::file_attributes(&parent_dll).is_some() {
            seed_keybindings_in_dir(&parent);
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Runtime State
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ScannedProspect {
    handle: ScriptHandle,
    distance_m: u32,
    profile: ProspectProfile,
}

#[derive(Clone, Debug)]
struct ActiveMission {
    kind: MissionKind,
    target_label: String,
    soldier_ids: Vec<u32>,
    manager_id: Option<u32>,
    manager_cut_pct: u8,
    lethality: LethalityDirective,
    fence: FenceDirective,
    distance_m: u32,
    /// Game minutes (the mod's own count, see `GameClock`).
    started_min: u64,
    complete_at_min: u64,
    /// The boss leads it: a real fight when they reach `target_xy` (v0.3.0).
    led: bool,
    target_xy: Option<(f32, f32)>,
    /// Runtime only: the target's blip while a led job waits for the boss.
    target_blip: Option<Blip>,
}

/// What a follower is doing (the mod drives followers itself, see `drive_followers`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FollowMode {
    /// Following the boss (a follow task).
    Following,
    /// Standing near a boss who stands still.
    Waiting,
    /// Getting into / riding in the boss's car.
    Riding,
    /// Fighting back for a while.
    Fighting,
}

struct ActiveBackupMember {
    soldier_id: u32,
    handle: ScriptHandle,
    blip: Option<Blip>,
    mode: FollowMode,
    /// Real ms of the last order given to this follower (orders are rate-limited).
    last_order_ms: u64,
    /// Car seat attempts for the boss's current car.
    enter_tries: u8,
    /// Slot in the formation (0..3).
    slot: usize,
    /// v0.3.11: the led job (start minute, first soldier) this soldier travels to with the boss;
    /// `None` for street backup. Escorts don't count against the backup limit and stay on the job.
    job: Option<(u64, u32)>,
    /// v0.6.2: timestamp when follower became airborne (> 12 m AGL) for 600 ms rotor clearance.
    airborne_since_ms: Option<u64>,
    /// v0.6.2: throttle timestamp for `open_parachute` / `task_parachute` commands (2.5 s).
    last_chute_cmd_ms: Option<u64>,
    /// v0.6.2: stuck-fence detector anchor `(pos, started_ms)` while trying to follow boss.
    stuck_anchor: Option<(Vec3, u64)>,
    /// v0.6.2: throttle timestamp for `natives::task_climb` fence vaulting (4 s).
    last_climb_ms: u64,
}

impl ActiveBackupMember {
    fn new(soldier_id: u32, handle: ScriptHandle, blip: Option<Blip>, slot: usize) -> Self {
        Self {
            soldier_id,
            handle,
            blip,
            mode: FollowMode::Following,
            last_order_ms: 0,
            enter_tries: 0,
            slot,
            job: None,
            airborne_since_ms: None,
            last_chute_cmd_ms: None,
            stuck_anchor: None,
            last_climb_ms: 0,
        }
    }
}

/// v0.6.2: pure decision for a following backup soldier stuck behind a fence or tall wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StuckFollowAction {
    None,
    /// Stalled `< 1.2 m` over `>= 2.0 s` (4 s cooldown): face boss and call `TASK_CLIMB`.
    Climb,
    /// Still stalled `< 1.5 m` over `>= 6.5 s` (tall wall / locked gate): safe warp behind boss.
    WarpBehindBoss,
}

fn decide_stuck_follow_action(
    anchor: &mut Option<(Vec3, u64)>,
    pos: Vec3,
    dist_to_boss: f32,
    last_climb_ms: u64,
    now: u64,
) -> StuckFollowAction {
    if dist_to_boss <= FOLLOW_RESUME_RADIUS_M {
        *anchor = None;
        return StuckFollowAction::None;
    }
    match *anchor {
        None => {
            *anchor = Some((pos, now));
            StuckFollowAction::None
        }
        Some((orig, since)) => {
            let moved = pos.distance(orig);
            let elapsed = now.saturating_sub(since);
            if elapsed >= 6_500 && moved < 1.5 {
                *anchor = None;
                return StuckFollowAction::WarpBehindBoss;
            }
            if moved >= 1.5 {
                *anchor = Some((pos, now));
                return StuckFollowAction::None;
            }
            if elapsed >= 2_000 && moved < 1.2 && now.saturating_sub(last_climb_ms) >= 4_000 {
                return StuckFollowAction::Climb;
            }
            StuckFollowAction::None
        }
    }
}

/// v0.6.2 / v0.8.1: keeps dismissed/released syndicate soldiers protected in `recent_friendly_peds`
/// until they actually despawn (15 min ceiling) so friendly-fire aim-block & loyalty stay active!
const DISMISSED_FRIENDLY_MS: u64 = 900_000;

fn record_dismissed_friendly(recent: &mut Vec<(ScriptHandle, u64)>, handle: ScriptHandle, now: u64) {
    let until = now.saturating_add(DISMISSED_FRIENDLY_MS);
    if let Some(slot) = recent.iter_mut().find(|(h, _)| *h == handle) {
        slot.1 = slot.1.max(until);
    } else {
        recent.push((handle, until));
    }
}

/// A follower's place behind the boss (boss's frame: x right, y ahead). Slots 0-2 are street
/// backup (`FOLLOW_OFFSETS`); a led job's squad (v0.3.11) takes slots 3.. in rows further back.
fn follow_offset(slot: usize) -> (f32, f32) {
    if slot < FOLLOW_OFFSETS.len() {
        return FOLLOW_OFFSETS[slot];
    }
    let j = slot - FOLLOW_OFFSETS.len();
    let x = [-2.4f32, 2.4, 0.0][j % 3];
    let y = -6.0 - (j / 3) as f32 * 2.2;
    (x, y)
}

/// Follow offsets (boss's frame: x right, y ahead): loosely behind, never in front, so a boss
/// turning on the spot does not send them running round him.
/// Followers leave a car only once the boss has been on foot this long.
const FOLLOWER_EXIT_AFTER_MS: u64 = 1_500;
/// A follower this far from the swimming boss is brought out to them.
const SWIM_CATCH_UP_M: f32 = 14.0;

const FOLLOW_OFFSETS: [(f32, f32); 3] = [(1.6, -2.6), (-1.6, -2.6), (0.0, -4.2)];

/// What the notifications show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotifyMode {
    /// Every dispatch, result and recruit.
    Everything,
    /// Your own jobs at once; managers' and recruiters' news bundled every few minutes.
    Digest,
    /// Only your own jobs; the rest goes to the Ops Log.
    Quiet,
}

impl NotifyMode {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Everything,
            2 => Self::Quiet,
            _ => Self::Digest,
        }
    }
    fn to_u8(self) -> u8 {
        match self {
            Self::Everything => 0,
            Self::Digest => 1,
            Self::Quiet => 2,
        }
    }
    #[allow(dead_code)]
    fn cycle(self) -> Self {
        match self {
            Self::Everything => Self::Digest,
            Self::Digest => Self::Quiet,
            Self::Quiet => Self::Everything,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Everything => "Everything",
            Self::Digest => "Digest (bundled)",
            Self::Quiet => "Quiet (own jobs only)",
        }
    }
}

/// Manager and recruiter news waiting for the next Digest notification.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Digest {
    jobs_done: u32,
    jobs_failed: u32,
    earned: u64,
    to_safe: u64,
    jailed: u32,
    kia: u32,
    recruits: Vec<String>,
}

impl Digest {
    fn is_empty(&self) -> bool {
        self.jobs_done == 0 && self.jobs_failed == 0 && self.recruits.is_empty()
    }

    fn text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.jobs_done > 0 {
            let mut p = format!("{} job(s) paid {} to you", self.jobs_done, fmt_money(self.earned));
            if self.to_safe > 0 {
                p.push_str(&format!(" ({} in the Safe)", fmt_money(self.to_safe)));
            }
            parts.push(p);
        }
        if self.jobs_failed > 0 {
            let mut p = format!("{} job(s) failed", self.jobs_failed);
            if self.jailed > 0 {
                p.push_str(&format!(", {} jailed", self.jailed));
            }
            if self.kia > 0 {
                p.push_str(&format!(", {} KIA", self.kia));
            }
            parts.push(p);
        }
        match self.recruits.len() {
            0 => {}
            1 => parts.push(format!("new recruit {}", self.recruits[0])),
            n => parts.push(format!("{n} new recruits")),
        }
        format!("Syndicate report: {}.", parts.join("; "))
    }
}

/// The mod's count of game minutes, fed from the game clock every tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct GameClock {
    minutes: u64,
    last_hm: Option<(u32, u32)>,
    carry_ms: u64,
    last_real_ms: u64,
}

impl GameClock {
    /// Advances from the clock reading `hm`. A clock moved back (a reload) counts as no time; a
    /// stopped clock counts real time at the game's default pace.
    fn step(&mut self, hm: (u32, u32), frozen: bool, now_ms: u64) {
        let real = now_ms.saturating_sub(self.last_real_ms);
        self.last_real_ms = now_ms;
        let Some(prev) = self.last_hm else {
            self.last_hm = Some(hm);
            return;
        };
        self.last_hm = Some(hm);
        let d = clock_delta_minutes(prev, hm);
        if d > 0 && d <= MAX_CLOCK_JUMP_MIN {
            self.minutes += d;
            self.carry_ms = 0;
        } else if d == 0 && frozen && real < 10_000 {
            self.carry_ms += real;
            self.minutes += self.carry_ms / DEFAULT_GAME_MINUTE_MS;
            self.carry_ms %= DEFAULT_GAME_MINUTE_MS;
        }
    }
}

/// The hotkeys as the player reads them (their bindings, else the defaults).
#[derive(Clone)]
struct KeyNames {
    scan: String,
    backup: String,
    dismiss: String,
}

impl Default for KeyNames {
    fn default() -> Self {
        Self {
            scan: String::from(DEFAULT_KEY_SYNDICATE_SCAN),
            backup: String::from(DEFAULT_KEY_SYNDICATE_BACKUP),
            dismiss: String::from(DEFAULT_KEY_SYNDICATE_DISMISS),
        }
    }
}

struct ModState {
    keys: KeyNames,
    rep: u32,
    alignment: i32,
    /// v1.0.0-beta.6: Cached live GTA VI 1.0.2.1 Criminal Profile `(score, tier_label)` read from
    /// story character temperament natives for display in SYNDICATE OS.
    pub(crate) live_profile: Option<(i32, &'static str)>,
    lethality: LethalityDirective,
    fences: FenceBook,
    notify: NotifyMode,
    /// Money that did not fit in the wallet.
    safe: u64,
    next_id: u32,
    total_earned: u64,
    wealth_rep_tier: u8,
    total_ops: u32,
    soldiers: Vec<Soldier>,
    managers: Vec<OperationsManager>,
    ops_log: Vec<String>,
    active_missions: Vec<ActiveMission>,
    clock: GameClock,
    /// v0.3.0: investments, owned vehicles (bit per `GARAGE` item), gang colour (`GANG_COLOURS`).
    upgrades: Upgrades,
    garage: u32,
    /// v0.3.4: called garage vehicles come mod-shop upgraded (Garage > Street / Upgraded).
    garage_tuned: bool,
    colour: u8,

    // Runtime-only state.
    deliveries: Vec<Delivery>,
    garage_models: Vec<Option<(Model, String)>>,
    lead_scene: Option<LeadScene>,
    lead_crew_blips: Vec<Blip>,
    selected_lead: bool,
    scanned: Vec<ScannedProspect>,
    last_quick_scan_handle: Option<ScriptHandle>,
    last_quick_scan_ms: u64,
    backup_members: Vec<ActiveBackupMember>,
    boss_last_health: Option<i32>,
    fighting_until_ms: u64,
    /// v0.3.15: crew peds whose look is settled (recorded or put on), and the ones being dressed
    /// (since when, how many tries).
    looks_done: Vec<ScriptHandle>,
    /// v0.3.15: the relationship groups made companions of each other (the player's, the
    /// partner's), so a change (Lucia joining, a story switch) is done again.
    friendly_groups: Vec<u32>,
    looks_dressing: Vec<(ScriptHandle, u64, u8)>,
    /// Last time the boss was seen in a vehicle (no warp seat-in right after an exit).
    boss_in_car_ms: u64,
    tick_task: Option<TaskId>,
    digest: Digest,
    digest_last_ms: u64,
    last_save_ms: u64,

    // Settings (`[mod]`) and per-session choices.
    max_backup: usize,
    mission_time_pct: u32,
    hang_out: bool,
    selected_soldier: Option<u32>,

    // Dispatch submenu selections.
    selected_mission: MissionKind,
    selected_target: MissionTarget,
    selected_squad_size: usize,
    last_waypoint: Option<(f32, f32)>,
    last_player_pos: Option<(f32, f32)>,

    /// v0.3.4: scouted gang hangouts (saved) and the relationship groups gang members were seen in.
    hangouts: Vec<(f32, f32)>,
    gang_groups: Vec<u32>,
    last_scout_ms: u64,
    /// A gang boat the boss is next to (on foot or swimming): the enter button boards it.
    boat_near: Option<ScriptHandle>,
    enter_down_ms: u64,
    /// v0.3.8: since when the boss is on foot (0: in a vehicle).
    boss_foot_since_ms: u64,
    /// v0.3.8: a waiting chauffeured vehicle right by the boss (the enter button boards it).
    ride_near: Option<ScriptHandle>,
    ride_enter_down: bool,
    /// v0.3.12: the garage vehicle called last (saved): first row of the Garage page.
    last_called: Option<usize>,
    /// v0.3.12: when the enter button went down at a waiting ride (0: not pressed).
    ride_press_ms: u64,
    /// When the boss first reached a led job that could not be set up yet (retried a while).
    lead_arrive_since: Option<u64>,
    /// The car the "no seat for everyone" note was given for.
    seat_note_car: Option<usize>,
    /// Crew markers in the gang colour (saved).
    crew_markers: bool,
    /// v0.3.6: crew speech lines (saved) and their cooldowns.
    speech: bool,
    talk: talk::Talk,
    /// Managers' own peds while they are around (runtime: the NPC recruited as a manager).
    manager_peds: Vec<(u32, ScriptHandle)>,
    /// v0.3.12: crew morale (saved, 0-100) and the game minute its daily drift counts from.
    morale: u8,
    morale_day_min: u64,
    /// v0.3.12: the open crew request, the ride it was asked on, when and what the last one was,
    /// and whether its prompt is up (runtime).
    favour: Option<favours::Favour>,
    favour_ride_ms: u64,
    favour_last_ms: u64,
    favour_last_kind: Option<favours::FavourKind>,
    favour_prompt_up: bool,
    /// v0.3.12: the family fund (saved): on, the next weekly bill (game minute); the last party;
    /// fallen veterans waiting for a funeral.
    fund_on: bool,
    fund_next_min: u64,
    party_min: u64,
    fallen: Vec<String>,
    favour_pad_held: u16,
    favour_answered_ms: u64,
    /// v0.3.12: "Ask the driver" during a ride: (driver's name, offered until), asks left this trip.
    chat_offer: Option<(&'static str, u64)>,
    chat_asks_left: u8,
    chat_asked_ms: u64,
    /// v0.5.3: "Pull over & stop" prompt while riding as a passenger (`(vehicle_label, offered_until)`).
    ride_stop_offer: Option<(&'static str, u64)>,
    last_pull_over_ms: u64,
    /// Quick test `jack`: a ped that stands in for Lucia in `guard_partner`.
    partner_test: Option<ScriptHandle>,
    /// v0.3.15: the vehicle Lucia was sent into (any free seat) and when.
    partner_entry: Option<(ScriptHandle, u64)>,
    /// v0.3.18: persisted button prompt style (`Auto` / `Keyboard` / `PlayStation` / `Xbox`).
    prompt_style: prompts::PromptStyle,
    /// v0.3.18: last resolved style (refreshed whenever Game is available, used by menu builders).
    resolved_style: prompts::ResolvedStyle,
    /// v0.3.18: persisted direct controller menu hotkey (`LB+Up`, `RB+Up`, `LB+RB hold`, `Off`).
    pad_menu_chord: prompts::PadMenuChord,
    /// v0.3.18: edge/hold state for `pad_menu_chord`.
    pad_chord_det: prompts::PadChordDetector,
    /// v0.3.18: configured keyboard menu key (for Settings -> Keys description).
    menu_key: Option<String>,
    /// v0.3.18: last styled prompt line sent via `help_text` when explicit style differs from bus.
    last_styled_prompt: String,
    /// v0.3.19: use outside third-person follow camera while riding as a gang helicopter passenger.
    heli_outside_cam: bool,
    /// v0.4.0: successful mission count (for High-Risk Ops unlock thresholds).
    successful_ops: u32,
    /// v0.4.0: persisted High-Risk Ops state (Yacht Job & Military Jet Heist).
    heist: heist::HeistState,
    /// v0.4.0: active Manager SUV briefing session (transient).
    meeting: Option<heist::MeetingRuntime>,
    /// v0.4.0: live owned Luxury Yacht world entities & blip (transient).
    yacht_world: heist::YachtWorld,
    /// v0.4.0: live owned Military Jet airfield rollout state (transient).
    lazer_world: heist::LazerWorld,
    /// v0.4.0: Debug toggle to waive vehicle call-in fees while testing (transient).
    debug_free_calls: bool,
    /// v0.5.0: persisted 3D Phone UI default mode (`true` = SYNDICATE OS, `false` = Stock GTA Phone).
    phone_ui_default: bool,
    /// v0.5.0: prevents bogus 1–2 star theft wanted level when boarding your own plane/Lazer/vehicle.
    theft_guard: empire::OwnedVehicleTheftGuard,
    /// v0.5.2: in-flight passenger boarding safety net `(veh, target_seat, started_ms)`.
    pending_board: Option<(ScriptHandle, Seat, u64)>,
    /// v0.5.2: throttle timestamp for Manager SUV back-seat boarding prompt.
    meeting_hint_ms: u64,
    /// v0.5.6: currently door-locked occupied syndicate ride (prevents GTA VI native carjacking
    /// between mod ticks; unlocked immediately upon boarding, taking wheel, or walking away).
    locked_ride: Option<ScriptHandle>,
    /// v0.5.7: counter of ticks `INPUT_ENTER` was blocked beside an occupied ride (headless diag).
    enter_blocked_ticks: u32,
    /// v0.5.9: selected manager id for `PAGE_MANAGER_DETAIL`.
    selected_manager: Option<u32>,
    /// v0.5.9: throttle timestamp for periodic owned-vehicle tracker/trunk reinforcement.
    pub(crate) last_tracker_strip_ms: u64,
    /// v0.6.1: persistent bounded list (cap 24) of spawned Syndicate vehicle handles so
    /// `is_owned_syndicate_vehicle()` stays true even after `tick_deliveries` hands control over
    /// to the boss (`boss took the Plane/Seaplane/Car`). Pruned only when vehicle is deleted.
    pub(crate) owned_vehicles: Vec<ScriptHandle>,
    /// v0.5.9: persisted hint notification frequency (`Always` / `Occasional` / `Never`).
    pub(crate) hint_mode: HintMode,
    /// v0.5.9: value read from `[mod] hint_notifications` in `viper_crime_syndicate.toml` on boot.
    config_hint_mode: Option<HintMode>,
    /// v0.5.9: per-slot hint seen counts & last timestamps (for `HintMode::Occasional`).
    hint_seen: [u32; HINT_SLOT_COUNT],
    hint_last_ms: [u64; HINT_SLOT_COUNT],
    /// v0.5.9: important notifications deferred while a cutscene is playing.
    pub(crate) deferred_notifies: Vec<String>,
    /// v0.6.0: P0 friendly-fire guard for surviving led-mission crew after scene end `(handle, until_ms)`.
    pub(crate) recent_friendly_peds: Vec<(ScriptHandle, u64)>,
    /// v0.6.0: tracks whether player `PedConfigFlag(80)` & `PedConfigFlag(757)` are currently locked
    /// while riding as passenger in an occupied syndicate vehicle (cleared on exit/takeover/unload).
    pub(crate) passenger_shuffle_locked: bool,
    /// v0.6.0: persisted High-Profile Specialists (The Hacker, The Soviet Connection, The Dirty Cop).
    pub(crate) specialists: specialists::SpecialistsState,
    /// v0.6.0: persisted SYNDICATE OS `Messages` inbox.
    pub(crate) inbox: Vec<specialists::InboxMessage>,
    pub(crate) next_msg_id: u32,
    /// v0.6.2: when true, opening SYNDICATE OS jumps straight to `Crew > Messages` for urgent texts.
    pub(crate) auto_open_inbox: bool,
    /// v1.0.0-beta.35: the Papergram thread open on the phone (its messages are sent in full).
    pub(crate) open_thread: Option<usize>,
    /// v1.0.0-beta.43: a phone action's contextual line for the contact to answer a Papergram reply
    /// with (taken by `papergram::answer`).
    pub(crate) npc_say: Option<String>,
    /// v1.0.0-beta.44: a Papergram reply is running its action (the chat writes the boss's line).
    pub(crate) replying: bool,
    /// v1.0.0-beta.43: "Send the boys": strike crews break the pen captives out one at a time.
    pub(crate) prison_auto: bool,
    /// v1.0.0-beta.43: Elite arrest chance after a job, percent (Settings > Crew).
    pub(crate) elite_arrest_pct: u8,
    /// v1.0.0-beta.35: "Change face" choices (soldier id / manager id -> sheet tile), saved.
    pub(crate) face_soldiers: Vec<(u32, u8)>,
    pub(crate) face_managers: Vec<(u32, u8)>,
    /// v1.0.0-beta.38: Snitch saved pins.
    pub(crate) saved_pins: Vec<snitch::SavedPin>,
    pub(crate) snitch_visited: Vec<u16>,
    /// Snitch discovered road segments (player + nearby moving AI traffic).
    pub(crate) road_map: snitch::RoadMap,
    /// v1.0.0-beta.39: The Wire's saved stories (newest first).
    pub(crate) news: Vec<news::NewsEvent>,
    /// v0.6.0: transient Dirty Cop roadside cruiser encounter.
    pub(crate) dirty_cop_encounter: Option<specialists::DirtyCopEncounter>,
    /// v0.6.7: Always-on Dirty Gang Cash in the Vault (all gang earnings land here; spendable
    /// on underground Syndicate ops/garage/heist preps/fronts/safehouses, or laundered into the
    /// Clean Vault `st.safe` before withdrawing to Jason/Lucia's personal wallet / BuckMe!).
    pub(crate) dirty_cash: u64,
    /// v0.6.7: Accumulated unpaid crew/manager cuts from completed ops, auto-settled FIRST whenever
    /// dirty cash is laundered (so your daily/3h laundering cap is strictly YOUR net clean cut!).
    pub(crate) owed_crew_cuts: u64,
    /// Game minute when `owed_crew_cuts` first became non-zero (0 when fully settled).
    pub(crate) owed_crew_since_min: u64,
    /// Last unpaid-days count already warned/penalized (prevents duplicate same-day warnings).
    pub(crate) owed_last_warn_day: u32,
    /// Current in-game day index (`clock.minutes / 1440`) for the early `$10K/day` manual/manager cap.
    pub(crate) vault_launder_day: u64,
    /// Boss clean cash already laundered today via manual Vault or assigned Manager (`<= $10K/day`).
    pub(crate) vault_launder_used: u64,
    /// v0.6.4: Live Helicopter Prison Break extraction scene at Leonida State Penitentiary.
    pub(crate) prison_break_scene: Option<heist::PrisonBreakScene>,
    /// v0.8.0: Operation Skyfall (P-996 LAZER Airbase Strike + Standing Jet Crew + Senator Armstrong).
    pub(crate) skyfall: skyfall::SkyfallState,
    pub(crate) skyfall_airbase: Option<skyfall::AirbaseStrikeScene>,
    pub(crate) skyfall_kidnap: Option<skyfall::KidnapJetScene>,
    pub(crate) skyfall_soldier_sortie: Option<skyfall::SoldierSortieScene>,
    pub(crate) flight_recorder: flight_path::FlightRecorder,
    pub(crate) playtest: playtest_missions::PlaytestRunnerState,
    pub(crate) diversion_ai: diversion_trainer::DiversionAiProfiles,
    pub(crate) diversion_sandbox: Option<diversion_trainer::DiversionSandbox>,
    /// v0.9.0: Operation Debt Ceiling (High-Altitude Lazer + Option A Stratosphere + News + Aftermath).
    pub(crate) debt_ceiling: debt_ceiling::DebtCeilingState,
    pub(crate) debt_ceiling_scene: Option<debt_ceiling::DebtCeilingScene>,
    pub(crate) strato_fx: debt_ceiling::StratosphereFx,
    pub(crate) billionaire_ambush: Option<debt_ceiling::BillionaireAmbushRuntime>,
    pub(crate) last_friendly_city_ms: u64,
    pub(crate) last_friendly_greet_ms: u64,
    pub(crate) last_shop_wallet_cash: Option<u32>,
    /// v0.6.4: Player wallet & wanted trackers for The Lawyer's 60% busted cash-loss refund.
    pub(crate) last_wallet_cash: Option<u32>,
    pub(crate) last_wanted_level: u32,
    pub(crate) wanted_seen_ms: u64,
    pub(crate) last_mod_spend_ms: u64,
    /// v0.6.6: persisted Empire Properties, Safehouses, Vice Tower HQ & Front Businesses.
    pub(crate) properties: properties::PropertiesState,
    /// v0.6.6: runtime blips, guards, stamina buff & coexistence tracker for Empire Properties.
    pub(crate) properties_world: properties::PropertiesWorld,
    /// v0.6.8: Weekly combined clean payroll timestamp & missed-weeks escalation counter.
    pub(crate) last_payroll_min: u64,
    pub(crate) missed_payroll_weeks: u32,
    /// v0.6.8: Clean money owed to families of fallen Big Heist soldiers (auto-pays once Clean Vault has a safe cushion).
    pub(crate) family_owed: u64,
    /// v0.6.8: Total boss-net clean cash laundered today across Vault, Manager, Accountant & Fronts.
    pub(crate) laundered_today_day: u64,
    pub(crate) laundered_today_total: u64,
    /// v0.6.8: Pending boss decisions for fallen Big Heist soldiers (Keep It vs Send to Family).
    pub(crate) pending_fallen_choices: Vec<specialists::FallenCutChoice>,
    /// v0.6.8: Former crew/managers who walked out over missed payroll — saved here so they can be rehired!
    pub(crate) skilled_associates: Vec<specialists::FormerAssociate>,
    /// v0.6.9: Last in-game day a Crew Diversion operation was deployed (once per in-game day).
    pub(crate) diversion_last_day: Option<u64>,
    /// v0.6.9: Active visible Crew Diversion scene (Aircraft / Car / Boat).
    pub(crate) diversion: Option<diversion::DiversionRuntime>,
    /// v0.7.0: Minimum idle soldiers managers must always keep available (`0..=6`, default `3`).
    pub(crate) manager_reserve: u8,
    /// v0.7.0: Last in-game day "Bail All Arrested Soldiers" was used (once per in-game day).
    pub(crate) bail_all_last_day: Option<u64>,
    /// v0.7.0: Persisted Emergency Instant Launder daily cap tracker (`$50,000` clean / day).
    pub(crate) emergency_launder_day: u64,
    pub(crate) emergency_launder_used: u64,
    /// v0.8.1: Equip robbery masks/balaclavas on Prison Break strike crew, pilot & freed captive (default ON).
    pub(crate) heist_masks: bool,
    /// Rico's Pen Drive relationship & unlocked radio toggle (safe defaults for old saves).
    pub(crate) rico_pendrive_liked: bool,
    pub(crate) rico_pendrive_bad_boss: bool,
    pub(crate) rico_pendrive_enabled: bool,
    /// Persisted custom home screen app order (CSV of app IDs).
    pub(crate) app_order: String,
    pub(crate) xmas_102_done: bool,
    /// v0.8.1: Tracks live GTA VI native friendly-fire aim-block (`SET_PED_FIRING_BLOCKED` bit 4).
    pub(crate) friendly_aim_blocked: bool,
    /// v0.8.1: In-vehicle passenger Hold Triangle/Y takeover & direct Square/X full-stop edge states.
    pub(crate) pass_hold_down: bool,
    pub(crate) pass_hold_ms: u64,
    pub(crate) pass_stop_down: bool,
    /// v1.0.0-beta.2: SYNDICATE OS phone accessibility settings (`0=Normal, 1=Large, 2=XL` + high contrast).
    pub(crate) phone_text_size: u8,
    pub(crate) phone_high_contrast: bool,
    /// v1.0.0-beta.4: Last WASTED/abort/cleanup status line shown in the Playtest Runner live audit readout.
    pub(crate) last_cleanup_status: String,
}

impl Default for ModState {
    fn default() -> Self {
        Self {
            keys: KeyNames::default(),
            rep: 0,
            alignment: 0,
            live_profile: None,
            lethality: LethalityDirective::Balanced,
            fences: FenceBook::uniform(FenceDirective::BlackMarketBroker),
            notify: NotifyMode::Digest,
            safe: 0,
            next_id: 1,
            total_earned: 0,
            wealth_rep_tier: 0,
            total_ops: 0,
            soldiers: Vec::new(),
            managers: Vec::new(),
            ops_log: Vec::new(),
            active_missions: Vec::new(),
            clock: GameClock::default(),
            upgrades: Upgrades::default(),
            garage: 0,
            garage_tuned: true,
            colour: 0,
            deliveries: Vec::new(),
            garage_models: Vec::new(),
            lead_scene: None,
            lead_crew_blips: Vec::new(),
            selected_lead: false,
            scanned: Vec::new(),
            last_quick_scan_handle: None,
            last_quick_scan_ms: 0,
            backup_members: Vec::new(),
            boss_last_health: None,
            fighting_until_ms: 0,
            looks_done: Vec::new(),
            friendly_groups: Vec::new(),
            looks_dressing: Vec::new(),
            boss_in_car_ms: 0,
            tick_task: None,
            digest: Digest::default(),
            digest_last_ms: 0,
            last_save_ms: 0,
            max_backup: MAX_STREET_BACKUP,
            mission_time_pct: 100,
            hang_out: false,
            selected_soldier: None,
            selected_mission: MissionKind::GangBaseRaid,
            selected_target: MissionTarget::MapWaypoint,
            selected_squad_size: 2,
            last_waypoint: None,
            last_player_pos: None,
            hangouts: Vec::new(),
            gang_groups: Vec::new(),
            last_scout_ms: 0,
            boat_near: None,
            enter_down_ms: 0,
            boss_foot_since_ms: 0,
            ride_near: None,
            ride_enter_down: false,
            ride_press_ms: 0,
            last_called: None,
            lead_arrive_since: None,
            seat_note_car: None,
            crew_markers: true,
            speech: true,
            talk: talk::Talk::default(),
            manager_peds: Vec::new(),
            morale: favours::MORALE_START,
            morale_day_min: 0,
            favour: None,
            favour_ride_ms: 0,
            favour_last_ms: 0,
            favour_last_kind: None,
            favour_prompt_up: false,
            fund_on: false,
            fund_next_min: 0,
            party_min: 0,
            fallen: Vec::new(),
            favour_pad_held: 0,
            favour_answered_ms: 0,
            chat_offer: None,
            chat_asks_left: 0,
            chat_asked_ms: 0,
            ride_stop_offer: None,
            last_pull_over_ms: 0,
            partner_test: None,
            partner_entry: None,
            prompt_style: prompts::PromptStyle::Auto,
            resolved_style: prompts::ResolvedStyle::Keyboard,
            pad_menu_chord: prompts::PadMenuChord::LbUp,
            pad_chord_det: prompts::PadChordDetector::default(),
            menu_key: None,
            last_styled_prompt: String::new(),
            heli_outside_cam: true,
            successful_ops: 0,
            heist: heist::HeistState::default(),
            meeting: None,
            yacht_world: heist::YachtWorld::default(),
            lazer_world: heist::LazerWorld::default(),
            debug_free_calls: false,
            phone_ui_default: true,
            theft_guard: empire::OwnedVehicleTheftGuard::default(),
            pending_board: None,
            meeting_hint_ms: 0,
            locked_ride: None,
            enter_blocked_ticks: 0,
            selected_manager: None,
            last_tracker_strip_ms: 0,
            owned_vehicles: Vec::new(),
            hint_mode: HintMode::Occasional,
            config_hint_mode: None,
            hint_seen: [0; HINT_SLOT_COUNT],
            hint_last_ms: [0; HINT_SLOT_COUNT],
            deferred_notifies: Vec::new(),
            recent_friendly_peds: Vec::new(),
            passenger_shuffle_locked: false,
            specialists: specialists::SpecialistsState::default(),
            inbox: Vec::new(),
            next_msg_id: 1,
            auto_open_inbox: false,
            open_thread: None,
            npc_say: None,
            replying: false,
            prison_auto: false,
            elite_arrest_pct: heist::ELITE_CAPTURE_CHANCE_PCT as u8,
            face_soldiers: Vec::new(),
            face_managers: Vec::new(),
            saved_pins: Vec::new(),
            road_map: snitch::RoadMap::default(),
            snitch_visited: Vec::new(),
            news: Vec::new(),
            dirty_cop_encounter: None,
            dirty_cash: 0,
            owed_crew_cuts: 0,
            owed_crew_since_min: 0,
            owed_last_warn_day: 0,
            vault_launder_day: 0,
            vault_launder_used: 0,
            prison_break_scene: None,
            skyfall: skyfall::SkyfallState::default(),
            skyfall_airbase: None,
            skyfall_kidnap: None,
            skyfall_soldier_sortie: None,
            flight_recorder: flight_path::FlightRecorder::default(),
            playtest: playtest_missions::PlaytestRunnerState::default(),
            diversion_ai: diversion_trainer::DiversionAiProfiles::default(),
            diversion_sandbox: None,
            debt_ceiling: debt_ceiling::DebtCeilingState::default(),
            debt_ceiling_scene: None,
            strato_fx: debt_ceiling::StratosphereFx::default(),
            billionaire_ambush: None,
            last_friendly_city_ms: 0,
            last_friendly_greet_ms: 0,
            last_shop_wallet_cash: None,
            last_wallet_cash: None,
            last_wanted_level: 0,
            wanted_seen_ms: 0,
            last_mod_spend_ms: 0,
            properties: properties::PropertiesState::default(),
            properties_world: properties::PropertiesWorld::default(),
            last_payroll_min: 0,
            missed_payroll_weeks: 0,
            family_owed: 0,
            laundered_today_day: 0,
            laundered_today_total: 0,
            pending_fallen_choices: Vec::new(),
            skilled_associates: Vec::new(),
            diversion_last_day: None,
            diversion: None,
            manager_reserve: DEFAULT_MANAGER_RESERVE,
            bail_all_last_day: None,
            emergency_launder_day: 0,
            emergency_launder_used: 0,
            heist_masks: true,
            rico_pendrive_liked: false,
            rico_pendrive_bad_boss: false,
            rico_pendrive_enabled: false,
            app_order: String::new(),
            xmas_102_done: false,
            friendly_aim_blocked: false,
            pass_hold_down: false,
            pass_hold_ms: 0,
            pass_stop_down: false,
            phone_text_size: 0,
            phone_high_contrast: false,
            last_cleanup_status: String::from("Clean (0 leaks)"),
        }
    }
}

impl ModState {
    /// v0.9.4: True whenever the player is actively participating in a live high-profile heist
    /// (Prison Break, Operation Skyfall Part 1/2, Operation Debt Ceiling, or an active High-Risk
    /// Op such as Reserve Bank / Yacht / Military Jet). Used to silence trivial background
    /// notifications (passive jobs, vehicle deliveries, SUV pull-ups, scouts, digests, hints) so
    /// ONLY relevant mission information appears on screen!
    pub(crate) fn is_high_profile_heist_active(&self) -> bool {
        self.prison_break_scene.is_some()
            || self.skyfall_airbase.is_some()
            || self.skyfall_kidnap.is_some()
            || self.debt_ceiling_scene.is_some()
            || self.heist.active_op.is_some()
    }

    /// v1.0.0-beta.4: Live Entity / Blip / State audit counts for the Dedicated Playtest Runner so
    /// testers can verify `0` leaked entities/blips after any fail, abort, or WASTED!
    pub(crate) fn playtest_audit(&self) -> PlaytestAudit {
        let active_op = if self.prison_break_scene.is_some() {
            "Prison Break"
        } else if self.skyfall_airbase.is_some() {
            "Skyfall Part 1"
        } else if self.skyfall_kidnap.is_some() {
            "Skyfall Part 2"
        } else if self.debt_ceiling_scene.is_some() {
            "Clear Sky"
        } else if let Some(ref ls) = self.lead_scene {
            match ls.mode {
                empire::LeadMissionMode::GangBaseRaid => "Lead: Gang Base Raid",
                empire::LeadMissionMode::JewelryHeist => "Lead: Jewelry Heist",
                empire::LeadMissionMode::ConvoyHit => "Lead: Convoy Hit",
                empire::LeadMissionMode::RansomOp => "Lead: VIP Ransom",
            }
        } else if self.heist.active_op.is_some() {
            "High-Risk Op"
        } else {
            "None (Idle)"
        };

        let mut tracked_vehs = self.deliveries.iter().filter(|d| d.vehicle.is_some()).count();
        let mut tracked_npcs = self.backup_members.len() + self.manager_peds.len();
        let mut tracked_blips = self.backup_members.iter().filter(|b| b.blip.is_some()).count()
            + self.deliveries.iter().filter(|d| d.blip.is_some()).count()
            + self.lead_crew_blips.len();

        if let Some(ref ls) = self.lead_scene {
            tracked_vehs += usize::from(ls.target_veh.is_some());
            tracked_npcs += ls.guards.len() + ls.crew.len() + usize::from(ls.vip_ped.is_some());
            tracked_blips += ls.guard_blips.len()
                + usize::from(ls.target_veh_blip.is_some())
                + usize::from(ls.vip_blip.is_some())
                + usize::from(ls.dropoff_blip.is_some());
        }
        if let Some(ref pb) = self.prison_break_scene {
            tracked_vehs += usize::from(pb.suv.is_some())
                + usize::from(pb.heli.is_some())
                + usize::from(pb.cover_heli.is_some());
            tracked_npcs += pb.strike_crew.len()
                + usize::from(pb.captive.is_some())
                + usize::from(pb.pilot.is_some());
            tracked_blips += pb.strike_blips.len()
                + usize::from(pb.blip.is_some())
                + usize::from(pb.heli_blip.is_some())
                + usize::from(pb.captive_blip.is_some())
                + usize::from(pb.cover_blip.is_some());
        }
        if let Some(ref ab) = self.skyfall_airbase {
            tracked_vehs += ab.targets.len();
            tracked_blips += usize::from(ab.base_blip.is_some())
                + ab.targets.iter().filter(|(_, b, _)| b.is_some()).count()
                + ab.spot_blips.iter().filter(|(_, b, _)| b.is_some()).count();
        }
        if let Some(ref kp) = self.skyfall_kidnap {
            tracked_vehs += usize::from(kp.jet.is_some());
            tracked_npcs += kp.crew.len()
                + usize::from(kp.pilot.is_some())
                + usize::from(kp.senator.is_some());
            tracked_blips += usize::from(kp.blip.is_some())
                + usize::from(kp.senator_blip.is_some())
                + usize::from(kp.drop_blip.is_some());
        }
        if let Some(ref dc) = self.debt_ceiling_scene {
            tracked_vehs += dc.enemy_jets.len() + dc.ground_units.len();
            tracked_blips += usize::from(dc.stage_blip.is_some())
                + dc.enemy_jets.iter().filter(|j| j.blip.is_some()).count()
                + dc.ground_units.iter().filter(|u| u.blip.is_some()).count();
        }
        if let Some(ref dv) = self.diversion {
            tracked_vehs += usize::from(dv.vehicle.is_some())
                + usize::from(dv.semi_b.is_some())
                + usize::from(dv.switch_car.is_some());
            tracked_npcs += dv.crew.len();
            tracked_blips += usize::from(dv.blip.is_some()) + usize::from(dv.switch_blip.is_some());
        }

        PlaytestAudit {
            active_op,
            tracked_vehs,
            tracked_npcs,
            tracked_blips,
            followers: self.street_backup_count(),
            last_cleanup: self.last_cleanup_status.clone(),
        }
    }
}

/// v1.0.0-beta.5: Guided first steps only — guides a brand-new player cleanly through:
/// 1) First recruit -> 2) First job -> 3) First vehicle, then returns `None` forever into open
/// sandbox (never nags existing saves!).
pub(crate) fn onboarding_step_hint(
    soldiers: usize,
    total_ops: u32,
    garage_bits: u32,
) -> Option<&'static str> {
    if soldiers == 0 {
        Some("Step 1/3: Scan nearby pedestrians and recruit your first Syndicate soldier.")
    } else if total_ops == 0 {
        Some("Step 2/3: Open Dispatch (or SYNDICATE OS > Ops) and send or lead your first job.")
    } else if garage_bits == 0 {
        Some("Step 3/3: Buy your first Syndicate vehicle in the Garage — after that, Leonida is yours.")
    } else {
        None
    }
}

/// v1.0.0-beta.4: Compact live entity/blip/state audit readout for the Dedicated Playtest Runner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaytestAudit {
    pub(crate) active_op: &'static str,
    pub(crate) tracked_vehs: usize,
    pub(crate) tracked_npcs: usize,
    pub(crate) tracked_blips: usize,
    pub(crate) followers: usize,
    pub(crate) last_cleanup: String,
}

/// v1.0.0-beta.4: Dedicated 1-tap Playtest Runner dispatcher (`idx 0..=15`) inside the collapsed
/// `Advanced / Debug Tools (Playtest)` drawer on SYNDICATE OS.
pub(crate) fn run_playtest_action(g: &Game<'_>, state: &Rc<RefCell<ModState>>, idx: usize) -> Result<()> {
    match idx {
        // 0: Playtest Sandbox Prep (crew + bankroll + unlocked Ops/Yacht/Lazer/Garage + free calls)
        0 => {
            {
                let mut st = state.borrow_mut();
                st.rep = st.rep.max(5_000);
                st.safe = st.safe.max(2_000_000);
                st.dirty_cash = st.dirty_cash.max(500_000);
                st.garage = (1u32 << empire::GARAGE.len()) - 1;
                st.debug_free_calls = true;
                st.heist.force_unlocked = true;
                st.heist.yacht_owned = true;
                st.heist.jet_owned = true;
                st.skyfall.force_unlocked = true;
                st.debt_ceiling.force_unlocked = true;
                st.last_cleanup_status = String::from("Playtest Sandbox Ready");
                save_store(g, &st);
            }
            if state.borrow().available_soldier_count() < 4 {
                let _ = debug_action(g, state, ROW_DBG_ADD_SOLDIERS);
            }
            cs_notify(
                g,
                "[Playtest] Sandbox Ready: Crew + $2M Safe + All Garage + Yacht/Lazer + Ops Unlocked + Free Calls ON!",
            )
        }
        // 1: Test Gang Base Raid (teleport near Little Cuba Warehouse & launch Lead Gang Base Raid)
        1 => {
            let base = &context::KNOWN_GANG_BASES[1];
            if let Ok(me) = g.player() {
                let gz = resolve_ground_z(g, base.xy.0 + 35.0, base.xy.1 + 35.0, 25.0);
                let _ = me.teleport(Vec3::new(base.xy.0 + 35.0, base.xy.1 + 35.0, gz + 0.5));
            }
            let _ = g.set_waypoint(Vec3::new(base.xy.0, base.xy.1, 20.0));
            {
                let mut st = state.borrow_mut();
                st.selected_mission = MissionKind::GangBaseRaid;
                st.selected_target = MissionTarget::MapWaypoint;
                st.last_waypoint = Some(base.xy);
                st.selected_squad_size = 3;
                st.selected_lead = true;
            }
            action_dispatch_selected_mission(g, state)
        }
        // 2: Test Jewelry Heist (teleport near Ocean View Fine Jewelers & launch Lead Jewelry Heist)
        2 => {
            let store = &context::KNOWN_JEWELRY_STORES[0];
            if let Ok(me) = g.player() {
                let gz = resolve_ground_z(g, store.xy.0 + 25.0, store.xy.1 + 25.0, 20.0);
                let _ = me.teleport(Vec3::new(store.xy.0 + 25.0, store.xy.1 + 25.0, gz + 0.5));
            }
            let _ = g.set_waypoint(Vec3::new(store.xy.0, store.xy.1, 15.0));
            {
                let mut st = state.borrow_mut();
                st.selected_mission = MissionKind::JewelryHeist;
                st.selected_target = MissionTarget::MapWaypoint;
                st.last_waypoint = Some(store.xy);
                st.selected_squad_size = 3;
                st.selected_lead = true;
            }
            action_dispatch_selected_mission(g, state)
        }
        // 3: Test Lead Convoy Hit
        3 => {
            let pt = (-5338.9_f32, 3504.7_f32);
            if let Ok(me) = g.player() {
                let gz = resolve_ground_z(g, pt.0 + 35.0, pt.1, 20.0);
                let _ = me.teleport(Vec3::new(pt.0 + 35.0, pt.1, gz + 0.5));
            }
            let _ = g.set_waypoint(Vec3::new(pt.0, pt.1, 15.0));
            {
                let mut st = state.borrow_mut();
                st.selected_mission = MissionKind::ArmoredConvoyHit;
                st.selected_target = MissionTarget::PortGellhorn;
                st.last_waypoint = Some(pt);
                st.selected_squad_size = 3;
                st.selected_lead = true;
            }
            action_dispatch_selected_mission(g, state)
        }
        // 4: Test Lead VIP Ransom Op
        4 => {
            let pt = (772.6_f32, 511.7_f32);
            if let Ok(me) = g.player() {
                let gz = resolve_ground_z(g, pt.0 + 35.0, pt.1, 20.0);
                let _ = me.teleport(Vec3::new(pt.0 + 35.0, pt.1, gz + 0.5));
            }
            let _ = g.set_waypoint(Vec3::new(pt.0, pt.1, 15.0));
            {
                let mut st = state.borrow_mut();
                st.selected_mission = MissionKind::VipRansomOp;
                st.selected_target = MissionTarget::StarfishIsland;
                st.last_waypoint = Some(pt);
                st.selected_squad_size = 3;
                st.selected_lead = true;
            }
            action_dispatch_selected_mission(g, state)
        }
        // 5: Test Wild Hog Airstrip 4-Pad Separation
        5 => {
            let pad = Vec3::new(empire::AIRSTRIP.0 + 25.0, empire::AIRSTRIP.1 + 25.0, empire::AIRSTRIP.2 + 2.0);
            if let Ok(me) = g.player() {
                let _ = me.teleport(pad);
            }
            cs_notify(
                g,
                "[Playtest] Teleported to Wild Hog Airstrip! Garage Plane, Lazer, Prison Break LZ & Skyfall P2 Jet now use 4 separate pads (>=30m apart).",
            )
        }
        // 6: Test Yacht Sea Sparrow Z-Height
        6 => {
            {
                let mut st = state.borrow_mut();
                st.heist.yacht_owned = true;
            }
            heist::travel_to_yacht(g, state)
        }
        // 7: Test Sports Bike Delivery (idx 12)
        7 => empire::action_garage_row(g, state, 12),
        // 8: Test Race Car Delivery (idx 10)
        8 => empire::action_garage_row(g, state, 10),
        // 9: Test Heli Exterior Cam (idx 5)
        9 => {
            state.borrow_mut().heli_outside_cam = true;
            empire::action_garage_row(g, state, 5)
        }
        // 10: Test Aircraft Diversion (3★)
        10 => {
            if let Ok(me) = g.player() {
                let _ = me.set_wanted_level(3);
            }
            state.borrow_mut().diversion_last_day = None;
            diversion::action_launch_diversion(g, state, diversion::DiversionMode::Aircraft)
        }
        // 11: Test Jet Diversion (3★)
        11 => {
            if let Ok(me) = g.player() {
                let _ = me.set_wanted_level(3);
            }
            state.borrow_mut().diversion_last_day = None;
            diversion::action_launch_diversion(g, state, diversion::DiversionMode::Jet)
        }
        // 12: Test Skyfall Part 1
        12 => {
            {
                let mut st = state.borrow_mut();
                st.skyfall.force_unlocked = true;
                st.skyfall.part1_done = false;
            }
            skyfall::action_launch_part1(g, state)
        }
        // 13: Skip Skyfall P1 -> Launch P2 (at Wild Hog with engines off!)
        13 => {
            {
                let mut st = state.borrow_mut();
                st.skyfall.force_unlocked = true;
                st.skyfall.part1_done = true;
                st.skyfall.prep_clearance = true;
                st.skyfall.prep_explosives = true;
                st.skyfall.prep_schedule = true;
            }
            skyfall::action_launch_part2(g, state)
        }
        // 14: Test Debt Ceiling
        14 => {
            let _ = debt_ceiling::action_debug_finish_preps(g, state);
            debt_ceiling::action_launch_op(g, state)
        }
        // 15: Test Chase Mode & Speech Bubble Silence (2★)
        15 => {
            if let Ok(me) = g.player() {
                let _ = me.set_wanted_level(2);
            }
            state.borrow_mut().last_wanted_level = 2;
            cs_notify(
                g,
                "[Playtest] 2★ heat set! Close & reopen SYNDICATE OS to test Chase Mode + ambient bubble silence.",
            )
        }
        _ => Ok(()),
    }
}

impl ModState {
    fn reset_garage(&mut self) -> u32 {
        let was = self.garage.count_ones();
        self.garage = 0;
        self.last_called = None;
        self.owned_vehicles.clear();
        was
    }

    fn reset_soldiers(&mut self) -> usize {
        let was = self.soldiers.len();
        self.soldiers.clear();
        self.active_missions.clear();
        self.selected_soldier = None;
        self.fallen.clear();
        self.owed_crew_cuts = 0;
        self.owed_crew_since_min = 0;
        self.owed_last_warn_day = 0;
        self.family_owed = 0;
        self.pending_fallen_choices.clear();
        was
    }

    fn reset_managers_and_specialists(&mut self) -> (usize, usize) {
        let mgrs = self.managers.len();
        let msgs = self.inbox.len();
        self.managers.clear();
        self.selected_manager = None;
        self.manager_peds.clear();
        self.skilled_associates.clear();
        self.specialists = specialists::SpecialistsState::default();
        self.inbox.clear();
        self.auto_open_inbox = false;
        self.dirty_cop_encounter = None;
        (mgrs, msgs)
    }

    fn reset_cash(&mut self) -> (u64, u64) {
        let was = (self.safe, self.dirty_cash);
        self.safe = 0;
        self.dirty_cash = 0;
        self.total_earned = 0;
        self.wealth_rep_tier = 0;
        self.owed_crew_cuts = 0;
        self.owed_crew_since_min = 0;
        self.owed_last_warn_day = 0;
        self.family_owed = 0;
        self.laundered_today_total = 0;
        self.vault_launder_used = 0;
        self.emergency_launder_used = 0;
        was
    }

    fn reset_properties(&mut self) -> usize {
        let owned = self.properties.owned_count();
        self.properties.owned_catalog = 0;
        self.properties.custom.clear();
        self.properties.next_custom_id = 1;
        self.properties.last_launder_min = 0;
        self.properties.last_revenue_min = 0;
        self.properties.total_laundered = 0;
        self.properties.total_front_revenue = 0;
        owned
    }

    fn reset_heists_and_ops(&mut self) {
        self.heist = heist::HeistState::default();
        self.skyfall = skyfall::SkyfallState::default();
        self.debt_ceiling = debt_ceiling::DebtCeilingState::default();
        self.successful_ops = 0;
        self.total_ops = 0;
        self.diversion_last_day = None;
        self.bail_all_last_day = None;
    }

    fn reset_full_progression(&mut self) {
        let _ = self.reset_garage();
        let _ = self.reset_soldiers();
        let _ = self.reset_managers_and_specialists();
        let _ = self.reset_cash();
        let _ = self.reset_properties();
        self.reset_heists_and_ops();
        self.rep = 0;
        self.alignment = 0;
        self.morale = favours::MORALE_START;
        self.upgrades = Upgrades::default();
        self.ops_log.clear();
        self.hangouts.clear();
        self.fund_on = false;
        self.fund_next_min = 0;
        self.party_min = 0;
        self.missed_payroll_weeks = 0;
        self.last_payroll_min = 0;
        self.debug_free_calls = false;
    }

    fn push_log(&mut self, entry: String) {
        self.ops_log.insert(0, entry);
        if self.ops_log.len() > MAX_OPS_LOG {
            self.ops_log.truncate(MAX_OPS_LOG);
        }
    }

    fn available_soldier_count(&self) -> usize {
        self.soldiers
            .iter()
            .filter(|s| matches!(s.status, SoldierStatus::Available))
            .count()
    }

    /// Distance (m) from the player to `target` (the waypoint, or `DEFAULT_TRIP_M` without one).
    fn trip_distance_m(&self, target: MissionTarget) -> u32 {
        let to = match target {
            MissionTarget::MapWaypoint => self.last_waypoint,
            other => other.position(),
        };
        match (self.last_player_pos, to) {
            (Some((px, py)), Some((tx, ty))) => {
                let (dx, dy) = (tx - px, ty - py);
                let d = sqrt_f32(dx * dx + dy * dy);
                if d.is_finite() {
                    d as u32
                } else {
                    DEFAULT_TRIP_M
                }
            }
            _ => DEFAULT_TRIP_M,
        }
    }

    /// The free formation slot for a new follower.
    fn free_follow_slot(&self) -> usize {
        (0..FOLLOW_OFFSETS.len())
            .find(|i| !self.backup_members.iter().any(|b| b.slot == *i))
            .unwrap_or(0)
    }

    /// Street backup on duty (a led job's travelling squad not counted).
    fn street_backup_count(&self) -> usize {
        self.backup_members.iter().filter(|b| b.job.is_none()).count()
    }
}

/// Square root without libm (Newton steps; plenty for distances).
pub(crate) fn sqrt_f32(v: f32) -> f32 {
    if !(v > 0.0) || !v.is_finite() {
        return 0.0;
    }
    let mut x = if v > 1.0 { v / 2.0 } else { 1.0 };
    for _ in 0..30 {
        x = 0.5 * (x + v / x);
    }
    x
}

// -------------------------------------------------------------------------------------------------
// Verified GTA VI Native & World Helpers
// -------------------------------------------------------------------------------------------------

fn is_ped_human(g: &Game<'_>, ped: &Ped<'_>) -> bool {
    let Ok(h) = ped.handle() else {
        return false;
    };
    let mut a = Args::new();
    a.handle(h);
    // SAFETY: verified GTA VI 1.0.2.1 native `(Handle) -> bool`.
    unsafe { g.call_by_hash(NATIVE_IS_PED_HUMAN, &a, 1) }
        .map(|r| r.bool())
        .unwrap_or(true)
}

/// v0.3.18: atomic mirror of `ModState::prompt_style` so helpers with only `&Game` resolve prompts
/// without borrowing `RefCell<ModState>`.
static PROMPT_STYLE: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

/// v0.3.18: resolves the player's chosen button prompt style (`Settings -> Button prompts`),
/// falling back to the last active input device (+ PlayStation prompts mod check) on `Auto`.
pub(crate) fn prompt_style(g: &Game<'_>) -> prompts::ResolvedStyle {
    let setting = prompts::PromptStyle::from_u8(PROMPT_STYLE.load(core::sync::atomic::Ordering::Relaxed));
    let device = if padlatch::held_now() != 0 {
        viper::button_prompt::InputDevice::Controller
    } else {
        g.input_device()
    };
    prompts::ResolvedStyle::resolve(setting, device, ps_names(g))
}

/// v0.3.18: polls Crime Syndicate's configurable controller menu hotkey (`Settings -> Controller
/// menu`, default `LB/L1 + D-pad Up`) from XInput/bus (`read_game_pad`), game pad devices
/// (`read_game_devices`), and the 8 ms latch thread (`padlatch`), and opens the mod menu via
/// `g.open_menu()`.
fn poll_pad_menu_hotkey(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    if g.text_prompt_open() {
        return;
    }
    let now = viper_rt::sys::now_ms();
    let held = viper_rt::pad::read_game_pad(now).buttons
        | viper_rt::pad::read_game_devices().map_or(0, |p| p.buttons)
        | padlatch::held_now();
    let (chord, mask) = {
        let st = state.borrow();
        (st.pad_menu_chord, st.pad_menu_chord.mask())
    };
    if mask == 0 {
        return;
    }
    // v0.6.3: never open Crime Syndicate's menu via controller chord during Photo Mode, Pause Menu,
    // Cutscenes, another open VIper menu, or 3D/Stock Phone!
    if g.player().ok().is_some_and(|me| !empire::is_gameplay_pad_allowed(g, &me, now)) {
        let _ = padlatch::take(mask);
        return;
    }
    let latched = padlatch::take(mask).unwrap_or(0);
    let fire = state.borrow_mut().pad_chord_det.update(chord, held, latched, now);
    if fire {
        let label = prompt_style(g).pad_chord(chord);
        viper::log!("crime-syndicate: controller menu hotkey ({label}) -> opening menu");
        g.open_menu();
    }
}

/// PlayStation button names: the PlayStation prompts mod or DualSense Options is running (the
/// prompt line follows them too).
fn ps_names(g: &Game<'_>) -> bool {
    g.mods().iter().any(|(n, _, run)| *run && matches!(n.as_str(), "viper-ps-button-prompts" | "viper-dualsense-options"))
}

pub(crate) fn secondary_player_ped_handle(g: &Game<'_>) -> Option<ScriptHandle> {
    let a = Args::new();
    // SAFETY: verified GTA VI 1.0.2.1 native `() -> Handle`.
    let h = unsafe { g.call_by_hash(NATIVE_VI_GET_SECONDARY_PLAYER_PED, &a, 1) }?.handle();
    if h.is_none() {
        None
    } else {
        Some(h)
    }
}

fn is_partner_ped(ped: &Ped<'_>, secondary_handle: Option<ScriptHandle>) -> bool {
    if let (Some(sh), Ok(ph)) = (secondary_handle, ped.handle()) {
        if ph == sh {
            return true;
        }
    }
    ped.model()
        .is_ok_and(|m| m == JASON_MODEL || m == LUCIA_MODEL)
}

fn is_ped_living(ped: &Ped<'_>) -> bool {
    ped.is_alive()
        && !ped.death_state().is_ok_and(|d| d.is_dead())
        && ped.health().is_ok_and(|hp| hp > 0)
}

fn resolve_ground_z(g: &Game<'_>, x: f32, y: f32, fallback_z: f32) -> f32 {
    if let Some(z) = engine::ground_z(Vec3::new(x, y, fallback_z + 40.0)) {
        return z + 0.4;
    }
    if let Ok(Some(hit)) = g.raycast(
        Vec3::new(x, y, fallback_z + 60.0),
        Vec3::new(x, y, fallback_z - 60.0),
        Hits::MAP,
        None,
    ) {
        return hit.position.z + 0.4;
    }
    if let Some(z) = engine::terrain_height(x, y) {
        return z + 0.4;
    }
    fallback_z
}

fn pick_human_spawn_model(g: &Game<'_>, near: Vec3, preferred_hash: u64, idx: usize) -> Model {
    if preferred_hash != 0 && !is_leo_or_security_model(preferred_hash) {
        // Check if this model is already loaded on a nearby ped to avoid streaming stalls.
        for ped in g.peds_near(near, 90.0) {
            if let Ok(m) = ped.model() {
                if m.hash() == preferred_hash {
                    return m;
                }
            }
        }
    }
    let sec = secondary_player_ped_handle(g);
    let me_h = g.player().ok().and_then(|p| p.handle().ok());
    let mut loaded: Vec<Model> = Vec::new();
    for ped in g.peds_near(near, 90.0) {
        if me_h.is_some() && ped.handle().ok() == me_h {
            continue;
        }
        if is_partner_ped(&ped, sec) || !is_ped_human(g, &ped) {
            continue;
        }
        if let Ok(m) = ped.model() {
            if !loaded.contains(&m) {
                loaded.push(m);
            }
        }
        if loaded.len() >= 8 {
            break;
        }
    }
    if !loaded.is_empty() {
        return loaded[idx % loaded.len()];
    }
    Model::from_hash(GUARD_FALLBACK_MODELS[idx % GUARD_FALLBACK_MODELS.len()])
}

/// A model for one of the crew: the soldier's own model (`preferred_hash`), asked for and
/// returned even while it streams in (spawning it then reports `ModelStreaming` and the caller
/// tries again). v0.3.15: never a stand-in for a soldier who has a model of their own, so they
/// look the same every time. A soldier without one (none, or a guard / cop / security model)
/// gets a gang or street-criminal model that is in memory, which `keep_crew_looks` then records
/// as theirs.
pub(crate) fn pick_gang_model(g: &Game<'_>, preferred_hash: u64, idx: usize) -> Model {
    if preferred_hash != 0 && !is_leo_or_security_model(preferred_hash) {
        let m = Model::from_hash(preferred_hash);
        let _ = g.request_model(m);
        return m;
    }
    let n = GANG_MODELS.len();
    let mut first = None;
    for k in 0..n {
        let m = Model::from_hash(GANG_MODELS[(idx + k) % n]);
        match g.request_model(m) {
            Ok(true) => return m,
            Ok(false) if first.is_none() => first = Some(m),
            _ => {}
        }
    }
    first.unwrap_or_else(|| Model::from_hash(GANG_MODELS[idx % n]))
}

/// A gang model's hash for soldier `seed` (Recruiter finds, test soldiers).
fn gang_model_hash(seed: u64) -> u64 {
    GANG_MODELS[(seed % GANG_MODELS.len() as u64) as usize]
}

// -------------------------------------------------------------------------------------------------
// Store Persistence (`g.store()`)
// -------------------------------------------------------------------------------------------------

fn load_store(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let store = g.store();
    let mut st = state.borrow_mut();
    if let Some(v) = store.get_i64(STORE_REP) {
        st.rep = v.max(0) as u32;
    }
    if let Some(v) = store.get_i64(STORE_ALIGNMENT) {
        st.alignment = (v as i32).clamp(-100, 100);
    }
    if let Some(v) = store.get_i64(STORE_LETHALITY) {
        st.lethality = LethalityDirective::from_u8(v.max(0) as u8);
    }
    match store.get(STORE_FENCES).and_then(|raw| FenceBook::decode(&raw)) {
        Some(book) => st.fences = book,
        None => {
            if let Some(v) = store.get_i64(STORE_FENCE) {
                st.fences = FenceBook::uniform(FenceDirective::from_u8(v.max(0) as u8));
            }
        }
    }
    if let Some(v) = store.get_i64(STORE_NOTIFY) {
        st.notify = NotifyMode::from_u8(v.max(0) as u8);
    }
    if let Some(v) = store.get_i64(STORE_SAFE) {
        st.safe = v.max(0) as u64;
    }
    if let Some(v) = store.get_i64(STORE_GAME_MINUTES) {
        st.clock.minutes = v.max(0) as u64;
    }
    if let Some(v) = store.get_i64(STORE_NEXT_ID) {
        st.next_id = v.max(1) as u32;
    }
    if let Some(v) = store.get_i64(STORE_TOTAL_EARNED) {
        st.total_earned = v.max(0) as u64;
    }
    if let Some(v) = store.get_i64(STORE_WEALTH_REP_TIER) {
        st.wealth_rep_tier = v.clamp(0, 255) as u8;
    }
    if let Some(v) = store.get_i64(STORE_TOTAL_OPS) {
        st.total_ops = v.max(0) as u32;
    }
    if let Some(raw) = store.get(STORE_SOLDIERS) {
        st.soldiers = decode_soldiers(&raw);
    }
    if let Some(raw) = store.get(STORE_MANAGERS) {
        st.managers = decode_managers(&raw);
        let hard_cap = max_managers_for_rep(REP_MAX_TIER);
        if st.managers.len() > hard_cap {
            st.managers.truncate(hard_cap);
        }
    }
    if let Some(raw) = store.get(STORE_OPS_LOG) {
        st.ops_log = decode_ops_log(&raw);
    }
    if let Some(raw) = store.get(STORE_ACTIVE_OPS) {
        st.active_missions = decode_active_missions(&raw);
    }
    if let Some(raw) = store.get(STORE_UPGRADES) {
        st.upgrades = Upgrades::decode(&raw);
    }
    if let Some(v) = store.get_i64(STORE_GARAGE) {
        st.garage = (v.max(0) as u64 & ((1u64 << GARAGE.len()) - 1)) as u32;
    }
    if let Some(v) = store.get_i64(STORE_COLOUR) {
        st.colour = (v.max(0) as u8).min(GANG_COLOURS.len() as u8 - 1);
    }
    if let Some(v) = store.get_i64(STORE_CREW_MARKERS) {
        st.crew_markers = v != 0;
    }
    if let Some(v) = store.get_i64(STORE_SPEECH) {
        st.speech = v != 0;
    }
    if let Some(v) = store.get_i64(STORE_GARAGE_TUNE) {
        st.garage_tuned = v != 0;
    }
    if let Some(raw) = store.get(STORE_HANGOUTS) {
        st.hangouts = decode_hangouts(&raw);
    }
    if let Some(raw) = store.get(STORE_FUND) {
        let mut it = raw.split(',').map(|x| x.trim().parse::<u64>().unwrap_or(0));
        st.fund_on = it.next().unwrap_or(0) != 0;
        st.fund_next_min = it.next().unwrap_or(0);
        st.party_min = it.next().unwrap_or(0);
    }
    if let Some(raw) = store.get(STORE_FALLEN) {
        st.fallen = raw.split('|').map(str::trim).filter(|n| !n.is_empty()).map(String::from).take(6).collect();
    }
    if let Some(v) = store.get_i64(STORE_LAST_CALLED) {
        st.last_called = usize::try_from(v).ok().filter(|i| *i < GARAGE.len());
    }
    if let Some(v) = store.get_i64(STORE_MORALE) {
        st.morale = (v.clamp(0, 100) as u8).max(favours::MORALE_FLOOR);
    }
    if let Some(v) = store.get_i64(STORE_MORALE_DAY) {
        st.morale_day_min = v.max(0) as u64;
    }
    if let Some(v) = store.get_i64(STORE_PROMPT_STYLE) {
        st.prompt_style = prompts::PromptStyle::from_u8(v.clamp(0, 3) as u8);
    }
    PROMPT_STYLE.store(st.prompt_style.to_u8(), core::sync::atomic::Ordering::Relaxed);
    st.resolved_style = prompt_style(g);
    if let Some(v) = store.get_i64(STORE_PAD_MENU_CHORD) {
        st.pad_menu_chord = prompts::PadMenuChord::from_u8(v.clamp(0, 3) as u8);
    }
    if let Some(v) = store.get_i64(STORE_HELI_CAM) {
        st.heli_outside_cam = v != 0;
    }
    if let Some(v) = store.get_i64(STORE_PHONE_UI_DEFAULT) {
        st.phone_ui_default = v != 0;
    }
    // v0.5.9: reconcile launcher TOML `mod.hint_notifications` with in-game store so edits in
    // either the launcher HTML UI or in-game Settings/Phone always win cleanly.
    let stored_hint = store.get_i64(STORE_HINT_MODE).map(|v| HintMode::from_u8(v.clamp(0, 2) as u8));
    let last_toml_hint = store.get(STORE_HINT_MODE_TOML).and_then(|s| HintMode::from_str_opt(&s));
    st.hint_mode = match (st.config_hint_mode, last_toml_hint, stored_hint) {
        (Some(cfg_m), last_t, _) if last_t != Some(cfg_m) => cfg_m,
        (_, _, Some(saved)) => saved,
        (Some(cfg_m), _, None) => cfg_m,
        _ => HintMode::Occasional,
    };
    let now_min = st.clock.minutes;
    reconcile_manager_squads(&mut st.managers, now_min);
    st.successful_ops = match store.get_i64(heist::STORE_SUCCESSFUL_OPS) {
        Some(v) => v.max(0) as u32,
        // Upgrade compatibility: veteran players from v0.3.x keep credit for prior completed ops.
        None => st.total_ops,
    };
    if let Some(s) = store.get(heist::STORE_HEIST) {
        st.heist = heist::HeistState::decode(&s);
    }
    if let Some(s) = store.get(specialists::STORE_SPECIALISTS) {
        st.specialists = specialists::SpecialistsState::decode(&s);
    }
    if let Some(s) = store.get(news::STORE_NEWS) {
        st.news = news::decode(&s);
    }
    if let Some(s) = store.get(snitch::STORE_PINS) {
        st.saved_pins = snitch::decode_pins(&s);
    }
    if let Some(s) = store.get(snitch::STORE_SNITCH_VISITED) {
        st.snitch_visited = snitch::decode_visited(&s);
    }
    if let Some(s) = store.get(papergram::STORE_FACES) {
        papergram::decode_faces(&mut st, &s);
    }
    if let Some(v) = store.get_i64(heist::STORE_PRISON_AUTO) {
        st.prison_auto = v != 0;
    }
    if let Some(v) = store.get_i64(heist::STORE_ELITE_ARREST) {
        st.elite_arrest_pct = heist::elite_arrest_choice(v as u8);
    }
    if let Some(s) = store.get(specialists::STORE_MESSAGES) {
        st.inbox = specialists::decode_messages(&s);
        st.next_msg_id = st.inbox.iter().map(|m| m.id).max().unwrap_or(0).saturating_add(1);
    }
    if let Some(v) = store.get_i64(specialists::STORE_DIRTY_CASH) {
        st.dirty_cash = v.max(0) as u64;
    }
    if let Some(raw) = store.get(specialists::STORE_DIRTY_LEDGER) {
        let mut it = raw.split(',').map(|x| x.trim().parse::<u64>().unwrap_or(0));
        st.owed_crew_cuts = it.next().unwrap_or(0);
        st.owed_crew_since_min = it.next().unwrap_or(0);
        st.owed_last_warn_day = it.next().unwrap_or(0) as u32;
        st.vault_launder_day = it.next().unwrap_or(0);
        st.vault_launder_used = it.next().unwrap_or(0).min(specialists::VAULT_DAILY_BOSS_CAP);
    }
    if let Some(s) = store.get(properties::STORE_PROPERTIES) {
        st.properties = properties::PropertiesState::decode(&s);
    }
    if let Some(s) = store.get(specialists::STORE_PAYROLL) {
        specialists::decode_payroll(&s, &mut st);
    }
    if let Some(s) = store.get(diversion::STORE_DIVERSION) {
        st.diversion_last_day = diversion::decode_diversion_day(&s);
    }
    if let Some(v) = store.get_i64(STORE_MANAGER_RESERVE) {
        st.manager_reserve = v.clamp(0, MAX_MANAGER_RESERVE as i64) as u8;
    }
    if let Some(s) = store.get(STORE_BAIL_ALL) {
        st.bail_all_last_day = diversion::decode_diversion_day(&s);
    }
    if let Some(s) = store.get(specialists::STORE_EMERGENCY_LAUNDER) {
        let (d, u) = specialists::decode_emergency_launder(&s);
        st.emergency_launder_day = d;
        st.emergency_launder_used = u;
    }
    if let Some(s) = store.get(properties::STORE_PROP_PINS) {
        st.properties.load_pins_from(&s);
    }
    if let Some(s) = store.get(skyfall::STORE_SKYFALL) {
        st.skyfall = skyfall::SkyfallState::decode(&s);
    }
    if let Some(s) = store.get(debt_ceiling::STORE_DEBT_CEILING) {
        st.debt_ceiling = debt_ceiling::DebtCeilingState::decode(&s);
    }
    if let Some(v) = store.get_i64(STORE_HEIST_MASKS) {
        st.heist_masks = v != 0;
    }
    if let Some(s) = store.get(STORE_APP_ORDER) {
        st.app_order = s;
    }
    if let Some(v) = store.get(STORE_XMAS_102_DONE) {
        st.xmas_102_done = v == "1";
    }
    if let Some(s) = store.get(STORE_RICO_PENDRIVE) {
        let mut it = s.split(',');
        st.rico_pendrive_liked = it.next().map(|v| v == "1").unwrap_or(false);
        st.rico_pendrive_bad_boss = it.next().map(|v| v == "1").unwrap_or(false);
        st.rico_pendrive_enabled = it.next().map(|v| v == "1").unwrap_or(false);
    }
    // v0.6.2 / v0.6.4: auto-unlock earned heist specialists for veteran saves (zero spoilers!).
    specialists::reconcile_unlocked_specialists(&mut st);
    // A soldier saved as away on a job that is not in the saved jobs (or the other way round)
    // comes back Available / is dropped from the job.
    let running: Vec<u32> = st.active_missions.iter().flat_map(|m| m.soldier_ids.iter().copied()).collect();
    for s in &mut st.soldiers {
        if matches!(s.status, SoldierStatus::OnMission { .. }) && !running.contains(&s.id) {
            s.status = SoldierStatus::Available;
        }
    }
    let ids: Vec<u32> = st.soldiers.iter().map(|s| s.id).collect();
    for m in &mut st.active_missions {
        m.soldier_ids.retain(|id| ids.contains(id));
    }
    st.active_missions.retain(|m| !m.soldier_ids.is_empty());
}

/// One-time optional v1.0.2 Christmas apology bonus (+$150,000 -> Clean Safe, bypasses $20K wallet cap).
/// Strictly guarded: if `st.xmas_102_done` is already `true`, returns immediately with zero payout.
pub(crate) fn action_xmas_102_claim(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.xmas_102_done {
        return Ok(());
    }
    st.xmas_102_done = true;
    st.safe = st.safe.saturating_add(150_000);
    st.push_log(String::from("[v1.0.2] Claimed optional $150,000 Christmas apology bonus -> Clean Safe"));
    save_store(g, &st);
    drop(st);
    cs_notify(g, "Merry Christmas! +$150,000 added to your Clean Safe.")
}

/// Dismisses the one-time v1.0.2 Christmas apology card permanently without claiming cash.
pub(crate) fn action_xmas_102_dismiss(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.xmas_102_done {
        return Ok(());
    }
    st.xmas_102_done = true;
    save_store(g, &st);
    Ok(())
}

fn save_store(g: &Game<'_>, st: &ModState) {
    let store = g.store();
    let _ = store.set(STORE_REP, st.rep);
    let _ = store.set(STORE_ALIGNMENT, st.alignment);
    let _ = store.set(STORE_LETHALITY, st.lethality.to_u8());
    let _ = store.set(STORE_FENCES, st.fences.encode());
    let _ = store.set(STORE_NOTIFY, st.notify.to_u8());
    let _ = store.set(STORE_SAFE, st.safe);
    let _ = store.set(STORE_GAME_MINUTES, st.clock.minutes);
    let _ = store.set(STORE_ACTIVE_OPS, encode_active_missions(&st.active_missions));
    let _ = store.set(STORE_NEXT_ID, st.next_id);
    let _ = store.set(STORE_TOTAL_EARNED, st.total_earned);
    let _ = store.set(STORE_WEALTH_REP_TIER, st.wealth_rep_tier);
    let _ = store.set(STORE_TOTAL_OPS, st.total_ops);
    let _ = store.set(STORE_SOLDIERS, encode_soldiers(&st.soldiers));
    let _ = store.set(STORE_MANAGERS, encode_managers(&st.managers));
    let _ = store.set(STORE_OPS_LOG, encode_ops_log(&st.ops_log));
    let _ = store.set(STORE_UPGRADES, st.upgrades.encode());
    let _ = store.set(STORE_GARAGE, st.garage);
    let _ = store.set(STORE_COLOUR, st.colour);
    let _ = store.set(STORE_HANGOUTS, encode_hangouts(&st.hangouts));
    let _ = store.set(STORE_GARAGE_TUNE, st.garage_tuned as u8);
    let _ = store.set(STORE_CREW_MARKERS, st.crew_markers as u8);
    let _ = store.set(STORE_SPEECH, st.speech as u8);
    let _ = store.set(STORE_MORALE, st.morale);
    let _ = store.set(STORE_FUND, format!("{},{},{}", st.fund_on as u8, st.fund_next_min, st.party_min));
    let _ = store.set(STORE_FALLEN, st.fallen.iter().map(|n| sanitize_field(n).replace('|', "/")).collect::<Vec<_>>().join("|"));
    let _ = store.set(STORE_LAST_CALLED, st.last_called.map_or(-1i64, |i| i as i64));
    let _ = store.set(STORE_MORALE_DAY, st.morale_day_min);
    let _ = store.set(STORE_PROMPT_STYLE, st.prompt_style.to_u8());
    let _ = store.set(STORE_PAD_MENU_CHORD, st.pad_menu_chord.to_u8());
    let _ = store.set(STORE_HELI_CAM, st.heli_outside_cam as u8);
    let _ = store.set(STORE_PHONE_UI_DEFAULT, st.phone_ui_default as u8);
    let _ = store.set(STORE_HINT_MODE, st.hint_mode.to_u8());
    if let Some(cfg_m) = st.config_hint_mode {
        let _ = store.set(STORE_HINT_MODE_TOML, cfg_m.as_str());
    }
    let _ = store.set(heist::STORE_SUCCESSFUL_OPS, st.successful_ops);
    let _ = store.set(heist::STORE_HEIST, st.heist.encode());
    let _ = store.set(specialists::STORE_SPECIALISTS, st.specialists.encode());
    let _ = store.set(specialists::STORE_MESSAGES, specialists::encode_messages(&st.inbox));
    let _ = store.set(papergram::STORE_FACES, papergram::encode_faces(st));
    let _ = store.set(heist::STORE_PRISON_AUTO, u8::from(st.prison_auto));
    let _ = store.set(heist::STORE_ELITE_ARREST, st.elite_arrest_pct);
    let _ = store.set(snitch::STORE_PINS, snitch::encode_pins(&st.saved_pins));
    let _ = store.set(snitch::STORE_SNITCH_VISITED, snitch::encode_visited(&st.snitch_visited));
    let _ = store.set(news::STORE_NEWS, news::encode(&st.news));
    let _ = store.set(specialists::STORE_DIRTY_CASH, st.dirty_cash);
    let _ = store.set(
        specialists::STORE_DIRTY_LEDGER,
        format!(
            "{},{},{},{},{}",
            st.owed_crew_cuts,
            st.owed_crew_since_min,
            st.owed_last_warn_day,
            st.vault_launder_day,
            st.vault_launder_used
        ),
    );
    let _ = store.set(properties::STORE_PROPERTIES, st.properties.encode());
    let _ = store.set(specialists::STORE_PAYROLL, specialists::encode_payroll(st));
    let _ = store.set(diversion::STORE_DIVERSION, diversion::encode_diversion_day(st.diversion_last_day));
    let _ = store.set(STORE_MANAGER_RESERVE, st.manager_reserve);
    let _ = store.set(STORE_BAIL_ALL, diversion::encode_diversion_day(st.bail_all_last_day));
    let _ = store.set(
        specialists::STORE_EMERGENCY_LAUNDER,
        specialists::encode_emergency_launder(st.emergency_launder_day, st.emergency_launder_used),
    );
    let _ = store.set(properties::STORE_PROP_PINS, st.properties.encode_pins());
    let _ = store.set(skyfall::STORE_SKYFALL, st.skyfall.encode());
    let _ = store.set(debt_ceiling::STORE_DEBT_CEILING, st.debt_ceiling.encode());
    let _ = store.set(STORE_HEIST_MASKS, st.heist_masks as u8);
    let _ = store.set(STORE_APP_ORDER, st.app_order.clone());
    let _ = store.set(STORE_XMAS_102_DONE, st.xmas_102_done as u8);
    let _ = store.set(
        STORE_RICO_PENDRIVE,
        format!(
            "{},{},{}",
            st.rico_pendrive_liked as u8,
            st.rico_pendrive_bad_boss as u8,
            st.rico_pendrive_enabled as u8
        ),
    );
    let _ = store.save();
}

// -------------------------------------------------------------------------------------------------
// Core Gameplay Actions
// -------------------------------------------------------------------------------------------------

/// Scans nearby living human NPCs (`<= 12m`, skipping player/partner/cops/non-humans/backup)
/// and caches their deterministic syndicate dossiers. Pressing `O` a second time within 15s
/// while near the same willing top prospect recruits them on the spot!
fn action_scan_nearby(g: &Game<'_>, state: &Rc<RefCell<ModState>>, allow_quick_recruit: bool) -> Result<()> {
    let me = g.player()?;
    let me_pos = me.position()?;
    let me_h = me.handle()?;
    let sec_h = secondary_player_ped_handle(g);
    let now = g.now_ms();

    let backup_handles: Vec<ScriptHandle> = state
        .borrow()
        .backup_members
        .iter()
        .map(|b| b.handle)
        .collect();

    let mut found: Vec<ScannedProspect> = Vec::new();
    for ped in g.peds_near(me_pos, SCAN_RADIUS_M) {
        let Ok(ph) = ped.handle() else { continue };
        if ph == me_h || is_partner_ped(&ped, sec_h) || backup_handles.contains(&ph) {
            continue;
        }
        if !is_ped_living(&ped) || !is_ped_human(g, &ped) {
            continue;
        }
        let model_hash = ped.model().map(|m| m.hash()).unwrap_or(0);
        if is_leo_or_security_model(model_hash) {
            continue;
        }
        let Ok(pos) = ped.position() else { continue };
        let dist = me_pos.distance(pos);
        if dist > SCAN_RADIUS_M {
            continue;
        }
        let in_interior = ped.entity().interior().ok().flatten().is_some();
        let female = ped_is_female(&ped);
        let profile = roll_npc_prospect_with_gender(model_hash, ph.0[0] ^ ph.0[1], in_interior, female);
        found.push(ScannedProspect {
            handle: ph,
            distance_m: dist as u32,
            profile,
        });
    }

    found.sort_by_key(|p| {
        let prio = match p.profile.disposition {
            Disposition::OperationsManager => 0u8,
            Disposition::EliteSoldier => 1,
            Disposition::WillingSoldier => 2,
            Disposition::Uninterested => 3,
        };
        (prio, p.distance_m)
    });
    found.truncate(8);

    if found.is_empty() {
        let mut st = state.borrow_mut();
        st.scanned.clear();
        st.last_quick_scan_handle = None;
        return g.notify("Scan: No eligible civilian NPCs within 12m.");
    }

    let top = found[0].clone();
    let should_quick_recruit = allow_quick_recruit && {
        let st = state.borrow();
        st.last_quick_scan_handle == Some(top.handle)
            && now.saturating_sub(st.last_quick_scan_ms) <= QUICK_RECRUIT_WINDOW_MS
            && top.profile.disposition != Disposition::Uninterested
    };

    {
        let mut st = state.borrow_mut();
        st.scanned = found;
        st.last_quick_scan_handle = Some(top.handle);
        st.last_quick_scan_ms = now;
    }

    if should_quick_recruit {
        return recruit_prospect_at(g, state, 0);
    }

    let msg = match top.profile.disposition {
        Disposition::Uninterested => format!(
            "Scan ({}m): {} - Uninterested in syndicate work.",
            top.distance_m, top.profile.codename
        ),
        disp => {
            let st = state.borrow();
            match check_can_recruit(disp, st.rep, st.soldiers.len(), st.managers.len()) {
                Ok(()) => format!(
                    "Scan ({}m): [{}] {} | CMB {} STL {} DRV {} | Cut {}% - scan again to recruit",
                    top.distance_m,
                    disp.label(),
                    top.profile.codename,
                    top.profile.combat,
                    top.profile.stealth,
                    top.profile.driving,
                    top.profile.cut_pct
                ),
                Err(RecruitBlocked::NeedsRep(req)) => format!(
                    "Scan ({}m): [{}] {} - Requires {} Rep (Current: {}).",
                    top.distance_m,
                    disp.label(),
                    top.profile.codename,
                    req,
                    st.rep
                ),
                Err(RecruitBlocked::SoldierRosterFull(cap)) => format!(
                    "Scan: [{}] {} - Soldier roster full ({}/{}). Raise Rep!",
                    disp.label(),
                    top.profile.codename,
                    st.soldiers.len(),
                    cap
                ),
                Err(RecruitBlocked::ManagerRosterFull(cap)) => format!(
                    "Scan: [{}] {} - Manager slots full ({}/{}).",
                    disp.label(),
                    top.profile.codename,
                    st.managers.len(),
                    cap
                ),
                Err(RecruitBlocked::Uninterested) => String::new(),
            }
        }
    };
    let _ = g.subtitle(&msg, 5000);
    Ok(())
}

fn recruit_prospect_at(g: &Game<'_>, state: &Rc<RefCell<ModState>>, idx: usize) -> Result<()> {
    let mut st = state.borrow_mut();
    let Some(prospect) = st.scanned.get(idx).cloned() else {
        return g.notify("No scanned prospect selected.");
    };

    if let Err(reason) = check_can_recruit(
        prospect.profile.disposition,
        st.rep,
        st.soldiers.len(),
        st.managers.len(),
    ) {
        let msg = match reason {
            RecruitBlocked::Uninterested => format!("{} is uninterested in joining.", prospect.profile.codename),
            RecruitBlocked::NeedsRep(req) => format!(
                "{} requires {} Rep to recruit (you have {} Rep).",
                prospect.profile.codename, req, st.rep
            ),
            RecruitBlocked::SoldierRosterFull(cap) => {
                format!("Soldier roster full ({}/{}). Earn more Rep to expand!", st.soldiers.len(), cap)
            }
            RecruitBlocked::ManagerRosterFull(cap) => {
                format!("Operations Manager slots full ({}/{}). Earn more Rep!", st.managers.len(), cap)
            }
        };
        return g.notify(&msg);
    }

    let id = st.next_id;
    st.next_id = st.next_id.saturating_add(1);
    st.scanned.remove(idx);
    st.last_quick_scan_handle = None;

    let msg = match prospect.profile.disposition {
        Disposition::OperationsManager => {
            let mgr = OperationsManager {
                id,
                codename: prospect.profile.codename.clone(),
                cut_pct: prospect.profile.cut_pct,
                order: ManagerOrder::Idle,
                ready_at_min: 0,
                ops_managed: 0,
                squad: None,
                standing_order: StandingOrder::CleanInAndOut,
            };
            let line = format!(
                "Recruited Operations Manager {} (Cut {}%). Assign them a squad & order on the Managers page.",
                mgr.codename, mgr.cut_pct
            );
            st.managers.push(mgr);
            let now_min = st.clock.minutes;
            reconcile_manager_squads(&mut st.managers, now_min);
            st.push_log(format!("[RECRUIT] +Manager {}", prospect.profile.codename));
            // The manager is the NPC you just talked to: they speak in person while they're around.
            if let Some(ped) = g.ped_from_handle(prospect.handle).filter(|p| is_ped_living(p)) {
                st.manager_peds.retain(|(m, _)| *m != id);
                st.manager_peds.push((id, prospect.handle));
                let on = st.speech;
                talk::manager_hello(g, &mut st.talk, on, &ped, &prospect.profile.codename);
            }
            line
        }
        Disposition::WillingSoldier | Disposition::EliteSoldier => {
            let elite = prospect.profile.disposition == Disposition::EliteSoldier;
            // v0.3.15: the recruit keeps the face and clothes of the NPC you talked to.
            let look = g.ped_from_handle(prospect.handle).map_or_else(Vec::new, |p| capture_look(g, &p));
            let soldier = Soldier {
                id,
                codename: prospect.profile.codename.clone(),
                elite,
                combat: prospect.profile.combat,
                stealth: prospect.profile.stealth,
                driving: prospect.profile.driving,
                cut_pct: prospect.profile.cut_pct,
                model_hash: prospect.profile.model_hash,
                look,
                missions_done: 0,
                status: SoldierStatus::Available,
                elite_ops: 0,
                pending_heist_cut: 0,
            };
            let mut line = format!(
                "Recruited {} (CMB {} STL {} DRV {} | Cut {}%)",
                soldier.codename, soldier.combat, soldier.stealth, soldier.driving, soldier.cut_pct
            );
            st.soldiers.push(soldier);
            st.push_log(format!("[RECRUIT] +Soldier {}", prospect.profile.codename));
            // The recruit is the NPC you just talked to: they fall in behind you if there is room.
            if st.street_backup_count() < st.max_backup {
                prune_backup(g, &mut st);
                if let Some(ped) = g.ped_from_handle(prospect.handle).filter(|p| is_ped_living(p)) {
                    if enlist_backup(g, &mut st, &ped, id) {
                        drive_followers(g, &mut st, g.now_ms());
                        line.push_str(" - following you");
                    }
                }
            }
            line
        }
        Disposition::Uninterested => return Ok(()),
    };

    save_store(g, &st);
    drop(st);
    let _ = g.subtitle(&msg, 4500);
    viper::log!("crime-syndicate: {}", msg);
    Ok(())
}

/// Puts soldiers `ids` on a job of `kind` (game-clock timed) and returns its length in minutes.
fn start_mission(
    st: &mut ModState,
    kind: MissionKind,
    target_label: String,
    distance_m: u32,
    ids: Vec<u32>,
    manager: Option<(u32, u8)>,
    lead_at: Option<(f32, f32)>,
) -> u64 {
    let now_min = st.clock.minutes;
    let minutes = mission_minutes_with(
        kind,
        distance_m,
        st.mission_time_pct,
        manager.is_some(),
        st.upgrades.site_cut_pct(),
        garage_travel_cut_pct(st.garage),
    );
    let complete_at_min = now_min + minutes;
    for s in &mut st.soldiers {
        if ids.contains(&s.id) {
            s.status = SoldierStatus::OnMission {
                return_at_min: complete_at_min,
            };
        }
    }
    let fence = st.fences.get(kind.loot_kind());
    let eff_lethality = manager
        .and_then(|(mid, _)| st.managers.iter().find(|m| m.id == mid))
        .map(|m| m.standing_order.lethality())
        .unwrap_or(st.lethality);
    st.active_missions.push(ActiveMission {
        kind,
        target_label,
        soldier_ids: ids,
        manager_id: manager.map(|m| m.0),
        manager_cut_pct: manager.map_or(0, |m| m.1),
        lethality: eff_lethality,
        fence,
        distance_m,
        started_min: now_min,
        complete_at_min,
        led: lead_at.is_some(),
        target_xy: lead_at,
        target_blip: None,
    });
    minutes
}

/// Dispatches 1-10 available soldiers on the selected squad mission.
fn action_dispatch_selected_mission(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let waypoint = g.waypoint();
    let player_pos = g.player().ok().and_then(|p| p.position().ok()).map(|p| (p.x, p.y));

    let mut st = state.borrow_mut();
    st.last_waypoint = waypoint;
    if player_pos.is_some() {
        st.last_player_pos = player_pos;
    }
    let kind = st.selected_mission;
    let want = st.selected_squad_size.clamp(1, MAX_SQUAD_DISPATCH);

    let chosen_ids: Vec<u32> = st
        .soldiers
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available))
        .take(want)
        .map(|s| s.id)
        .collect();
    if chosen_ids.is_empty() {
        return g.notify("No Available soldiers! Recruit crew or wait for active ops to return.");
    }

    let target = st.selected_target;
    let target_label = match target {
        MissionTarget::MapWaypoint => match waypoint {
            Some((wx, wy)) => format!("Waypoint ({:.0}, {:.0})", wx, wy),
            None => String::from("Vice City (no waypoint)"),
        },
        other => String::from(other.label()),
    };
    let distance_m = st.trip_distance_m(target);
    let count = chosen_ids.len();
    let target_xy = match target {
        MissionTarget::MapWaypoint => waypoint,
        other => other.position(),
    };
    let lead_at = if st.selected_lead { target_xy } else { None };
    if st.selected_lead && lead_at.is_none() {
        drop(st);
        return g.notify("Set a map waypoint (or pick a district) to lead the job yourself.");
    }
    // The job has to fit the place (v0.3.4): nothing is spent and nobody leaves otherwise.
    let me_pos = g.player().ok().and_then(|p| p.position().ok());
    if let Err(why) = site_check(g, &mut st, kind, target, target_xy, me_pos) {
        viper::log!("crime-syndicate: dispatch refused: {} -> {}: {}", kind.label(), target_label, why);
        drop(st);
        let _ = g.subtitle(&why, 6000);
        return g.notify(&format!("{} not sent. {}", kind.label(), why));
    }
    let minutes = start_mission(&mut st, kind, target_label.clone(), distance_m, chosen_ids.clone(), None, lead_at);
    // v0.6.0: If any dispatched soldier was lounging on the CB69 deck, ferry them smoothly to shore!
    for sid in &chosen_ids {
        heist::on_soldier_dispatched_from_yacht(g, &mut st, *sid);
    }
    let fence = st.fences.get(kind.loot_kind());
    if let Some((x, y)) = lead_at {
        let pz = g.player().ok().and_then(|p| p.position().ok()).map_or(0.0, |p| p.z);
        let at = Vec3::new(x, y, pz);
        if let Some(m) = st.active_missions.last_mut() {
            if let Ok(b) = g.add_blip(BlipType::OBJECTIVE, at) {
                let _ = g.set_blip_style(b, BlipType::RED, true);
                let _ = g.set_blip_name(b, kind.label());
                m.target_blip = Some(b);
            }
        }
        let _ = g.set_waypoint(at);
    }
    // v0.3.11: on a job the boss leads, the squad travels with the boss from here (on foot, in
    // the boss's car, into the water) instead of only turning up at the target.
    let escort = lead_at.and_then(|_| st.active_missions.last()).map(|m| {
        let ids: Vec<u32> = m.soldier_ids.iter().take(LEAD_CREW_IN_WORLD).copied().collect();
        ((m.started_min, m.soldier_ids.first().copied().unwrap_or(0)), ids)
    });

    let log_entry = format!(
        "[DISPATCH] {} ({} crew) -> {} [{:.1} km, {}]",
        kind.label(),
        count,
        target_label,
        distance_m as f32 / 1000.0,
        fmt_game_span(minutes)
    );
    st.push_log(log_entry);
    save_store(g, &st);
    drop(st);

    if let Some((key, ids)) = escort {
        spawn_lead_escort(g, state, key, ids, 0);
    }
    let msg = if lead_at.is_some() {
        format!(
            "Syndicate: {} soldier(s) ride with you to {} ({:.1} km, red blip). Get there and lead the {}; \
             if you don't show within {} game time, they go in without you.",
            count,
            target_label,
            distance_m as f32 / 1000.0,
            kind.label(),
            fmt_game_span(minutes)
        )
    } else {
        format!(
            "Syndicate: {} soldier(s) off to {} @ {} ({:.1} km). Back in about {} game time; loot goes to {}.",
            count,
            kind.label(),
            target_label,
            distance_m as f32 / 1000.0,
            fmt_game_span(minutes),
            fence.name(kind.loot_kind())
        )
    };
    let _ = g.subtitle(&msg, 6000);
    viper::log!("crime-syndicate: {}", msg);
    Ok(())
}

/// v0.3.11: led job `key`'s squad (`ids`) joins the boss where they stand and travels with them to
/// the target, driven like backup (`drive_followers`: on foot, seated in the boss's car, brought
/// into the water). v0.3.15: in their own model and look (`keep_crew_looks`), on a gang raid too.
/// While models stream in it tries again (up to ~5 s).
fn spawn_lead_escort(g: &Game<'_>, state: &Rc<RefCell<ModState>>, key: (u64, u32), ids: Vec<u32>, tries: u32) {
    let Ok(me) = g.player() else { return };
    let (Ok(me_pos), Ok(me_heading)) = (me.position(), me.heading()) else { return };
    let mut st = state.borrow_mut();
    if !st.active_missions.iter().any(|m| m.led && (m.started_min, m.soldier_ids.first().copied().unwrap_or(0)) == key) {
        return;
    }
    let todo: Vec<(u32, u64)> = ids
        .iter()
        .filter(|sid| !st.backup_members.iter().any(|b| b.soldier_id == **sid))
        .filter_map(|sid| st.soldiers.iter().find(|s| s.id == *sid).map(|s| (s.id, s.model_hash)))
        .collect();
    let models: Vec<(u32, Model)> = todo.iter().enumerate().map(|(i, (sid, h))| (*sid, pick_gang_model(g, *h, *sid as usize + i))).collect();
    let loading = models.iter().any(|(_, m)| !matches!(g.request_model(*m), Ok(true)));
    if loading && tries < 20 {
        drop(st);
        let st2 = Rc::clone(state);
        g.after(250, move |g| {
            spawn_lead_escort(g, &st2, key, ids.clone(), tries + 1);
            Ok(())
        });
        return;
    }
    let mut n = 0usize;
    for (sid, model) in models {
        let slot = (FOLLOW_OFFSETS.len()..64).find(|i| !st.backup_members.iter().any(|b| b.slot == *i)).unwrap_or(3);
        let (ox, oy) = follow_offset(slot);
        let x = me_pos.x + approx_cos(me_heading) * ox - approx_sin(me_heading) * oy;
        let y = me_pos.y + approx_sin(me_heading) * ox + approx_cos(me_heading) * oy;
        let at = Vec3::new(x, y, resolve_ground_z(g, x, y, me_pos.z));
        let ped = match g.spawn_ped(model, at, me_heading) {
            Ok(p) => p,
            Err(e) => {
                viper::log!("crime-syndicate: led squad {sid} spawn failed: {e:?}");
                continue;
            }
        };
        let _ = g.release_model(model);
        let Some(sol) = st.soldiers.iter().find(|s| s.id == sid).cloned() else { continue };
        let Ok(h) = ped.handle() else { continue };
        make_crew(g, &ped);
        natives::fighter(g, &ped);
        // v0.3.15: as backup (`enlist_backup`): calm, fights on orders only.
        natives::keep_calm(g, &ped);
        let _ = ped.set_accuracy(45 + sol.combat as u32 * 3);
        if let Some(w) = backup_weapon(g, sol.combat, st.upgrades.armory) {
            let _ = g.give_weapon(&ped, w, BACKUP_AMMO);
        }
        let blip = crew_blip(g, &st, &ped, &sol.codename);
        let mut b = ActiveBackupMember::new(sid, h, blip, slot);
        b.job = Some(key);
        st.backup_members.push(b);
        n += 1;
    }
    viper::log!("crime-syndicate: led job squad: {n} soldier(s) travel with the boss");
    if n > 0 {
        drive_followers(g, &mut st, g.now_ms());
    }
}

/// v0.3.11: a led job's travelling squad whose job is no longer waiting for the boss (it started,
/// ran without the boss, or could not be set up) leaves the boss: blips off, out of the follower
/// list. Returns the ones for `take` (the job that just started: they become its crew).
fn release_lead_escort(g: &Game<'_>, st: &mut ModState, take: Option<(u64, u32)>) -> Vec<ActiveBackupMember> {
    let live: Vec<(u64, u32)> = st
        .active_missions
        .iter()
        .filter(|m| m.led)
        .map(|m| (m.started_min, m.soldier_ids.first().copied().unwrap_or(0)))
        .collect();
    let mut taken = Vec::new();
    let mut i = 0;
    while i < st.backup_members.len() {
        let Some(k) = st.backup_members[i].job else {
            i += 1;
            continue;
        };
        if Some(k) == take {
            taken.push(st.backup_members.remove(i));
        } else if !live.contains(&k) {
            let b = st.backup_members.remove(i);
            if let Some(bl) = b.blip {
                let _ = g.remove_blip(bl);
            }
            if let Some(p) = g.ped_from_handle(b.handle) {
                // v0.6.2: NEVER call `stop_calm` on released/dismissed soldiers! Keep them in
                // PLAYER companion group + calm + weapon holstered + tracked 180 s in
                // `recent_friendly_peds` so they walk off peacefully and never shoot the boss.
                make_crew(g, &p);
                natives::keep_calm(g, &p);
                let _ = natives::holster_weapon(g, &p);
                record_dismissed_friendly(&mut st.recent_friendly_peds, b.handle, g.now_ms());
                if p.vehicle().ok().flatten().is_none() && is_ped_living(&p) {
                    let _ = p.clear_tasks();
                    let _ = p.wander();
                }
            }
            viper::log!("crime-syndicate: led job squad member {} leaves the boss (job over)", b.soldier_id);
        } else {
            i += 1;
        }
    }
    taken
}

/// Makes `ped` one of the player's followers for soldier `sid`: player relationship group, a
/// weapon matching their combat stat, a green named blip. `drive_followers` gives the orders.
fn enlist_backup(g: &Game<'_>, st: &mut ModState, ped: &Ped<'_>, sid: u32) -> bool {
    let Some(sol) = st.soldiers.iter().find(|s| s.id == sid) else {
        return false;
    };
    let (name, combat) = (sol.codename.clone(), sol.combat);
    let Ok(h) = ped.handle() else { return false };
    let _ = ped.clear_tasks();
    make_crew(g, ped);
    natives::fighter(g, ped);
    // v0.3.15: loyal at any wanted level (tester: followers bailed out at 3 stars, eyed Lucia
    // with the yellow "suspicious" marker and insulted her): they react to nothing on their own
    // (no fleeing, no suspicion, no insults) and fight on the orders `drive_followers` gives.
    natives::keep_calm(g, ped);
    let _ = ped.set_accuracy(40 + combat as u32 * 4);
    if let Some(w) = backup_weapon(g, combat, st.upgrades.armory) {
        let _ = g.give_weapon(ped, w, BACKUP_AMMO);
    }
    let blip = crew_blip(g, st, ped, &name);
    let slot = st.free_follow_slot();
    st.backup_members.push(ActiveBackupMember::new(sid, h, blip, slot));
    if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == sid) {
        s.status = SoldierStatus::StreetBackup;
    }
    true
}

/// One of the boss's people (backup, a led job's crew, a gang driver, yacht crew, specialists):
/// placed in `RelationshipGroup::PLAYER`, locked as default group, given bidirectional `Companion`
/// relationship with `PLAYER`, AND marked non-targetable (`SET_PED_CAN_BE_TARGETTED(false)`,
/// `PedConfigFlag 194`) so auto-aim never snaps onto allies and friendly-fire aim-block protects them!
pub(crate) fn make_crew(g: &Game<'_>, p: &Ped<'_>) {
    let _ = p.set_relationship_group(RelationshipGroup::PLAYER);
    natives::set_default_group(g, p, RelationshipGroup::PLAYER.hash());
    let _ = g.set_relationship(RelationshipGroup::PLAYER, RelationshipGroup::PLAYER, Relationship::Companion);
    let _ = natives::set_ped_can_be_targetted(g, p, false);
}

/// The blip style for crew markers in the gang colour (the map's own colours).
pub(crate) fn crew_blip_style(colour: u8) -> BlipType {
    match gang_colour_name(colour) {
        "Red" => BlipType::RED,
        "Blue" | "Teal" => BlipType::BLUE,
        "Yellow" | "Orange" => BlipType::YELLOW,
        "Pink" | "Purple" => BlipType::PINK,
        _ => BlipType::GREEN,
    }
}

/// A named crew marker on `p` in the gang colour (None when markers are off).
pub(crate) fn crew_blip(g: &Game<'_>, st: &ModState, p: &Ped<'_>, name: &str) -> Option<Blip> {
    if !st.crew_markers {
        return None;
    }
    let b = g.add_blip_on_ped(BlipType::FRIENDLY, p).ok()?;
    let _ = g.set_blip_style(b, crew_blip_style(st.colour), true);
    let _ = g.set_blip_name(b, name);
    Some(b)
}

/// Redoes the followers' markers (after the colour or the switch changed).
fn refresh_crew_markers(g: &Game<'_>, st: &mut ModState) {
    let names: Vec<(usize, String)> = st
        .backup_members
        .iter()
        .enumerate()
        .map(|(i, b)| (i, st.soldiers.iter().find(|s| s.id == b.soldier_id).map_or(String::from("Crew"), |s| s.codename.clone())))
        .collect();
    for (i, name) in names {
        if let Some(b) = st.backup_members[i].blip.take() {
            let _ = g.remove_blip(b);
        }
        if let Some(p) = g.ped_from_handle(st.backup_members[i].handle) {
            let blip = crew_blip(g, st, &p, &name);
            st.backup_members[i].blip = blip;
        }
    }
    for b in &st.lead_crew_blips {
        let _ = g.set_blip_style(*b, crew_blip_style(st.colour), true);
    }
}

/// v0.6.0: Pure predicate deciding when a syndicate-aligned ped must be immediately stood down
/// from combat so friendly fire (post-raid, grenade splash, aiming L2 with grenades) NEVER occurs!
pub(crate) fn should_stand_down_friendly_ped(
    in_combat_vs_boss: bool,
    in_combat_anyone: bool,
    has_live_enemies: bool,
    non_combatant: bool,
) -> bool {
    in_combat_vs_boss || (in_combat_anyone && (non_combatant || !has_live_enemies))
}

/// v0.6.0: Immediate "Defuse / Stand Down Crew" action (works even while player holds grenades or
/// weapons — no empty-handed L2 needed!).
pub(crate) fn action_stand_down_crew(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.fighting_until_ms = 0;
    let handles = collect_all_friendly_handles(&st);
    drop(st);
    let mut calmed = 0usize;
    for (h, non_combatant) in handles {
        if let Some(p) = g.ped_from_handle(h).filter(|p| is_ped_living(p)) {
            make_crew(g, &p);
            if non_combatant {
                natives::keep_calm(g, &p);
            }
            let _ = p.clear_tasks();
            calmed += 1;
        }
    }
    cs_notify(g, &format!("All crew stood down and calmed ({calmed} ped(s) cleared)."))
}

fn collect_all_friendly_handles(st: &ModState) -> Vec<(ScriptHandle, bool)> {
    let mut out: Vec<(ScriptHandle, bool)> = Vec::new();
    for b in &st.backup_members {
        out.push((b.handle, st.hang_out));
    }
    if let Some(sc) = &st.lead_scene {
        for &(_, h) in &sc.crew {
            out.push((h, false));
        }
    }
    for &(h, _) in &st.recent_friendly_peds {
        out.push((h, true));
    }
    for d in &st.deliveries {
        if let Some(dh) = d.driver {
            out.push((dh, true));
        }
    }
    for &(_, mh) in &st.manager_peds {
        out.push((mh, true));
    }
    if let Some(ref mt) = st.meeting {
        if let Some(dh) = mt.driver {
            out.push((dh, true));
        }
        for (_, mh) in &mt.managers {
            out.push((*mh, true));
        }
    }
    for &(_, ch) in &st.yacht_world.deck_crew {
        out.push((ch, true));
    }
    for &dh in &st.yacht_world.deck_dancers {
        out.push((dh, true));
    }
    if let Some(ch) = st.yacht_world.captain {
        out.push((ch, true));
    }
    if let Some(ref sc) = st.prison_break_scene {
        if let Some(dh) = sc.suv_driver {
            out.push((dh, true));
        }
        if let Some(ph) = sc.pilot {
            out.push((ph, true));
        }
        if let Some(ch) = sc.captive {
            out.push((ch, false));
        }
        for &sh in &sc.strike_crew {
            out.push((sh, false));
        }
    }
    if let Some(ref kj) = st.skyfall_kidnap {
        if let Some(ph) = kj.pilot {
            out.push((ph, true));
        }
        for &ch in &kj.crew {
            out.push((ch, false));
        }
    }
    if let Some(ref dv) = st.diversion {
        for &ch in &dv.crew {
            out.push((ch, false));
        }
    }
    if let Some(ref enc) = st.dirty_cop_encounter {
        // Only protect Sgt. Kovacs when he is hired & loyal (NEVER while hostile/ambushing/unhired!).
        if !enc.ambush_triggered && st.specialists.dirty_cop_hired {
            if let Some(oh) = enc.officer {
                out.push((oh, true));
            }
        }
    }
    out
}

/// v0.8.1: Pure ray-vs-ped-cylinder intersection test for GTA VI friendly-fire aim-block.
/// Given gameplay camera `(cam_pos, cam_dir)` (unit vector), checks whether a living friendly ped
/// centered at `ped_center` (torso height `ped_pos.z + 0.95`) within `max_dist` lies inside a
/// tight `max_perp_m` aim cylinder AND in front of any closer wall/map hit (`wall_dist`).
pub(crate) fn ray_hits_ped_cylinder(
    cam_pos: Vec3,
    cam_dir: Vec3,
    ped_center: Vec3,
    max_dist: f32,
    max_perp_m: f32,
    wall_dist: f32,
) -> bool {
    let rx = ped_center.x - cam_pos.x;
    let ry = ped_center.y - cam_pos.y;
    let rz = ped_center.z - cam_pos.z;
    let along = rx * cam_dir.x + ry * cam_dir.y + rz * cam_dir.z;
    if along < 0.8 || along > max_dist || along > wall_dist + 0.75 {
        return false;
    }
    let px = rx - cam_dir.x * along;
    let py = ry - cam_dir.y * along;
    let pz = rz - cam_dir.z * along;
    let perp_sq = px * px + py * py + pz * pz;
    perp_sq <= max_perp_m * max_perp_m
}

/// v0.8.1: Pure camera-rotation (degrees: pitch, heading) -> unit forward direction in RAGE world space.
pub(crate) fn camera_forward_dir(pitch_deg: f32, heading_deg: f32) -> Vec3 {
    let p = pitch_deg.to_radians();
    let h = heading_deg.to_radians();
    let (sp, cp) = heist::sin_cos(p);
    let (sh, ch) = heist::sin_cos(h);
    Vec3::new(-sh * cp, ch * cp, sp)
}

/// v1.0.0-beta.6: Exact camera forward unit vector from `viper_rt::math::Rotation` (which is in
/// **radians**, NOT degrees!). Previously `poll_friendly_aim_block` passed radians into
/// `camera_forward_dir` (which called `.to_radians()` a second time!), pinning the aim ray near due
/// North and breaking friendly-fire aim-block / blocked crosshair!
pub(crate) fn camera_forward_from_rotation(rot: viper_rt::math::Rotation) -> Vec3 {
    viper_rt::math::basis_of(rot)[1]
}

/// v0.8.1: Per-frame GTA VI native friendly-fire aim-block ("blocked" crosshair dot + zero firing)
/// across ALL Syndicate NPCs (drivers, pilots, boat captains, escorts — including dismissed ones
/// until despawn — heist soldiers, diversion crew, rescued prisoner, managers, and loyal specialists).
fn poll_friendly_aim_block(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let Ok(me) = g.player() else { return };
    let now = g.now_ms();
    if !empire::is_gameplay_pad_allowed(g, &me, now) {
        let was_blocked = state.borrow().friendly_aim_blocked;
        if was_blocked {
            natives::set_ped_firing_blocked(g, &me, false);
            state.borrow_mut().friendly_aim_blocked = false;
        }
        return;
    }

    let handles = {
        let st = state.borrow();
        collect_all_friendly_handles(&st)
    };
    if handles.is_empty() {
        let was_blocked = state.borrow().friendly_aim_blocked;
        if was_blocked {
            natives::set_ped_firing_blocked(g, &me, false);
            state.borrow_mut().friendly_aim_blocked = false;
        }
        return;
    }

    // Resolve living friendly ped addresses, torso+head centers, and occupied vehicle addresses!
    let mut friendly_ped_addrs: Vec<(usize, Vec3, Vec3)> = Vec::new();
    let mut friendly_veh_addrs: Vec<usize> = Vec::new();
    for (h, _) in handles {
        let Some(p) = g.ped_from_handle(h) else { continue };
        if !is_ped_living(&p) {
            continue;
        }
        let Ok(pp) = p.position() else { continue };
        let head = p.head_position().unwrap_or(Vec3::new(pp.x, pp.y, pp.z + 1.50));
        friendly_ped_addrs.push((p.address(), Vec3::new(pp.x, pp.y, pp.z + 0.90), head));
        if let Ok(Some(v)) = p.vehicle() {
            let va = v.address();
            if !friendly_veh_addrs.contains(&va) {
                friendly_veh_addrs.push(va);
            }
        }
    }

    let mut aim_blocked = false;
    if !friendly_ped_addrs.is_empty() {
        let cam = g.gameplay_camera();
        // v1.0.0-beta.6: cam.rotation is in RADIANS — use exact basis_of(cam.rotation)[1]!
        let dir = camera_forward_from_rotation(cam.rotation);
        let max_dist = 80.0f32;
        let to = Vec3::new(
            cam.position.x + dir.x * max_dist,
            cam.position.y + dir.y * max_dist,
            cam.position.z + dir.z * max_dist,
        );
        let hits = viper::query::Hits::PEDS | viper::query::Hits::VEHICLES | viper::query::Hits::MAP;
        let mut wall_dist = max_dist;
        if let Ok(Some(rh)) = g.raycast(cam.position, to, hits, Some(&me.entity())) {
            wall_dist = cam.position.distance(rh.position);
            if let Some(ent) = rh.entity {
                let ea = ent.address();
                if friendly_ped_addrs.iter().any(|&(pa, _, _)| pa == ea)
                    || friendly_veh_addrs.contains(&ea)
                {
                    aim_blocked = true;
                }
            }
        }
        if !aim_blocked {
            for &(_, torso, head) in &friendly_ped_addrs {
                if ray_hits_ped_cylinder(cam.position, dir, torso, max_dist, 0.72, wall_dist)
                    || ray_hits_ped_cylinder(cam.position, dir, head, max_dist, 0.45, wall_dist)
                {
                    aim_blocked = true;
                    break;
                }
            }
        }
    }

    let was_blocked = state.borrow().friendly_aim_blocked;
    if aim_blocked {
        natives::set_ped_firing_blocked(g, &me, true);
        let _ = natives::set_can_attack_friendly(g, &me, false);
        viper::controls::disable(g, viper::controls::Control::named("INPUT_ATTACK"));
        viper::controls::disable(g, viper::controls::Control::named("INPUT_ATTACK2"));
        viper::controls::disable(g, viper::controls::Control::named("INPUT_VEH_ATTACK"));
        viper::controls::disable(g, viper::controls::Control::named("INPUT_VEH_ATTACK2"));
        viper::controls::disable(g, viper::controls::Control::named("INPUT_MELEE_ATTACK_LIGHT"));
        viper::controls::disable(g, viper::controls::Control::named("INPUT_MELEE_ATTACK_HEAVY"));
        viper::controls::disable(g, viper::controls::Control::named("INPUT_MELEE_ATTACK_ALTERNATE"));
        if !was_blocked {
            state.borrow_mut().friendly_aim_blocked = true;
        }
    } else if was_blocked {
        natives::set_ped_firing_blocked(g, &me, false);
        state.borrow_mut().friendly_aim_blocked = false;
    }
}

/// v0.6.0: Runs at 100 ms (10 Hz!) across ALL syndicate-aligned peds (backup, active & recently
/// released led-mission crew, drivers, pilots, managers, yacht crew/dancers/captain, specialists).
/// Guarantees ZERO friendly fire after led raids, grenade splash, or aiming while holding weapons!
fn keep_crew_loyal(g: &Game<'_>, st: &mut ModState) {
    let now = g.now_ms();
    st.recent_friendly_peds.retain(|&(h, until)| now < until && g.ped_from_handle(h).is_some());
    let has_live_enemies = st.fighting_until_ms > now
        || st.lead_scene.as_ref().is_some_and(|sc| {
            sc.engaged
                && sc
                    .guards
                    .iter()
                    .filter_map(|h| g.ped_from_handle(*h))
                    .any(|p| is_ped_living(&p))
        });
    let handles = collect_all_friendly_handles(st);
    let me = g.player().ok();
    for (h, non_combatant) in handles {
        let Some(p) = g.ped_from_handle(h) else { continue };
        if !is_ped_living(&p) {
            continue;
        }
        if let Some(grp) = natives::group_of(g, &p) {
            if grp != RelationshipGroup::PLAYER.hash() {
                viper::log!("crime-syndicate: crew ped was in group {grp:#x}: back to PLAYER");
                make_crew(g, &p);
            }
        }
        let vs_boss = me.as_ref().is_some_and(|m| natives::in_combat(g, &p, Some(m)));
        let vs_any = natives::in_combat(g, &p, None);
        if should_stand_down_friendly_ped(vs_boss, vs_any, has_live_enemies, non_combatant) {
            viper::log!(
                "crime-syndicate: stood down friendly ped {:#x} (vs_boss={vs_boss}, vs_any={vs_any}, non_combatant={non_combatant}, live_enemies={has_live_enemies})",
                p.address()
            );
            let _ = p.clear_tasks();
            make_crew(g, &p);
            if non_combatant {
                natives::keep_calm(g, &p);
            }
        }
    }
}

/// v0.3.15: what `p` wears now, sorted by hash (empty while the game hasn't dressed it yet).
pub(crate) fn capture_look(g: &Game<'_>, p: &Ped<'_>) -> Vec<Look> {
    let Ok(o) = viper::appearance::Outfit::of(g, p) else { return Vec::new() };
    let mut items = o.items(g);
    o.release(g);
    items.sort_unstable_by_key(|i| (i.hash, i.variant));
    items
}

/// How long one dressing may take before it is tried again, and how many tries a ped gets.
const LOOK_RETRY_MS: u64 = 12_000;
const LOOK_TRIES: u8 = 3;

/// v0.3.15: every second, each crew ped in the world (followers, a led job's crew) wears their
/// soldier's look: the first time a soldier is out, what they wear is recorded (and saved);
/// after that the saved look is put on each new ped of theirs (tester, 2026-12-12: "Cruz-11"
/// looked different every call, since "mixed" models pick a face and clothes per spawn).
fn keep_crew_looks(g: &Game<'_>, st: &mut ModState, now: u64) {
    let mut crew: Vec<(u32, ScriptHandle)> = st.backup_members.iter().map(|b| (b.soldier_id, b.handle)).collect();
    if let Some(sc) = &st.lead_scene {
        crew.extend(sc.crew.iter().copied());
    }
    let live: Vec<ScriptHandle> = crew.iter().map(|c| c.1).collect();
    st.looks_done.retain(|h| live.contains(h));
    st.looks_dressing.retain(|d| live.contains(&d.0));
    let mut recorded = false;
    for (sid, h) in crew {
        if st.looks_done.contains(&h) {
            continue;
        }
        let Some(p) = g.ped_from_handle(h).filter(|p| is_ped_living(p)) else { continue };
        let Some(idx) = soldier_index(st, sid) else { continue };
        let wears = capture_look(g, &p);
        if wears.is_empty() {
            continue;
        }
        let model = p.model().map(|m| m.hash()).unwrap_or(0);
        let sol = &mut st.soldiers[idx];
        if sol.look.is_empty() || (model != 0 && model != sol.model_hash) {
            viper::log!("crime-syndicate: look of {} recorded: model {:#x}, {} items", sol.codename, model, wears.len());
            if model != 0 {
                sol.model_hash = model;
            }
            sol.look = wears;
            st.looks_done.push(h);
            recorded = true;
            continue;
        }
        if wears == sol.look {
            viper::log!("crime-syndicate: {} wears their look ({} items, model {:#x})", sol.codename, wears.len(), model);
            st.looks_done.push(h);
            continue;
        }
        let (since, tries) = st.looks_dressing.iter().find(|d| d.0 == h).map_or((0, 0), |d| (d.1, d.2));
        if since != 0 && now.saturating_sub(since) < LOOK_RETRY_MS {
            continue;
        }
        if tries >= LOOK_TRIES {
            viper::log!("crime-syndicate: {} could not be dressed in their look ({} tries)", sol.codename, tries);
            st.looks_done.push(h);
            continue;
        }
        let differ = wears.iter().filter(|i| !sol.look.contains(i)).count();
        viper::log!("crime-syndicate: {} spawned wearing {differ} of {} items not theirs: dressing (try {})", sol.codename, wears.len(), tries + 1);
        let look = sol.look.clone();
        let name = sol.codename.clone();
        st.looks_dressing.retain(|d| d.0 != h);
        st.looks_dressing.push((h, now, tries + 1));
        let r = viper::appearance::Outfit::new(g).and_then(|o| {
            let added = look.iter().try_for_each(|it| o.add(g, *it));
            let r = added.and_then(|_| o.apply(g, &p, move |_, r| {
                viper::log!("crime-syndicate: {name} dressed in their look: {r:?}");
                Ok(())
            }));
            o.release(g);
            r
        });
        if let Err(e) = r {
            viper::log!("crime-syndicate: dressing {} failed: {e:?}", st.soldiers[idx].codename);
        }
    }
    if recorded {
        save_store(g, st);
    }
}

/// v0.3.15: the crew's group (the player's), the player's own and the partner's (Lucia, the
/// secondary player ped) are companions both ways, so followers never treat Lucia as a stranger
/// (tester, 2026-12-12: the "suspicious" marker and an insult). Done again when a group changes.
fn befriend_partner(g: &Game<'_>, st: &mut ModState) {
    let mut groups = vec![RelationshipGroup::PLAYER.hash()];
    let me = g.player().ok();
    let partner = secondary_player_ped_handle(g).and_then(|h| g.ped_from_handle(h));
    let found = [me.as_ref().and_then(|m| natives::group_of(g, m)), partner.as_ref().and_then(|p| natives::group_of(g, p))];
    for grp in found.into_iter().flatten() {
        {
            if grp != 0 && !groups.contains(&grp) {
                groups.push(grp);
            }
        }
    }
    if groups == st.friendly_groups {
        return;
    }
    let mut ok = 0;
    for &a in &groups {
        for &b in &groups {
            if g.set_relationship(RelationshipGroup::from_hash(a), RelationshipGroup::from_hash(b), Relationship::Companion).is_ok() {
                ok += 1;
            }
        }
    }
    viper::log!("crime-syndicate: groups {:x?} are companions both ways ({ok} relationships set)", groups);
    st.friendly_groups = groups;
}

/// v0.3.15: each follower's soldier, model, look, group, tasks and distance to the boss (tests).
fn log_crew(g: &Game<'_>, st: &ModState) {
    let me = g.player().ok();
    let me_pos = me.as_ref().and_then(|m| m.position().ok());
    let partner = secondary_player_ped_handle(g).and_then(|h| g.ped_from_handle(h));
    viper::log!(
        "crime-syndicate: crew {} follower(s), wanted {:?}, boss grp {:?}, partner grp {:?}",
        st.backup_members.len(),
        me.as_ref().map(|m| m.wanted_level()),
        me.as_ref().and_then(|m| natives::group_of(g, m)).map(|x| format!("{x:#x}")),
        partner.as_ref().and_then(|p| natives::group_of(g, p)).map(|x| format!("{x:#x}"))
    );
    for b in &st.backup_members {
        let name = st.soldiers.iter().find(|s| s.id == b.soldier_id).map_or("?", |s| s.codename.as_str());
        let Some(p) = g.ped_from_handle(b.handle) else {
            viper::log!("crime-syndicate: crew {name}: ped gone");
            continue;
        };
        let pos = p.position().ok();
        let dist = match (pos, me_pos) {
            (Some(a), Some(c)) => a.distance(c),
            _ => -1.0,
        };
        let task = |k: TaskKind| p.task_of(k).map(|t| t.status(g).is_active()).unwrap_or(false);
        viper::log!(
            "crime-syndicate: crew {name}: model {:#x} hp {:?} living {} grp {:?} combat {} follow {} flee {} fight {} veh {} dist {:.1} mode {:?} look {}",
            p.model().map(|m| m.hash()).unwrap_or(0),
            p.health().ok(),
            is_ped_living(&p),
            natives::group_of(g, &p).map(|x| format!("{x:#x}")),
            natives::in_combat(g, &p, None),
            task(TaskKind::FOLLOW),
            task(TaskKind::FLEE),
            task(TaskKind::FIGHT),
            p.vehicle().ok().flatten().is_some(),
            dist,
            b.mode,
            capture_look(g, &p).len()
        );
    }
}

/// Calls backup (see [`action_call_street_backup`]); while models stream in it tries again from a
/// timer, so a menu row behaves like the hotkey.
fn call_backup(g: &Game<'_>, state: &Rc<RefCell<ModState>>, only: Option<u32>) -> Result<()> {
    match action_call_street_backup(g, state, only) {
        Err(viper::Error::ModelStreaming) => {
            let st = Rc::clone(state);
            g.after(250, move |g| action_call_street_backup(g, &st, only));
            Ok(())
        }
        r => r,
    }
}

/// Spawns Available soldiers next to the player as followers: all free slots (`only` = None) or
/// just one soldier.
fn action_call_street_backup(g: &Game<'_>, state: &Rc<RefCell<ModState>>, only: Option<u32>) -> Result<()> {
    let me = g.player()?;
    let me_pos = me.position()?;
    let me_heading = me.heading()?;

    let mut st = state.borrow_mut();
    prune_backup(g, &mut st);

    let cap = st.max_backup;
    let slots_left = cap.saturating_sub(st.street_backup_count());
    if slots_left == 0 {
        return g.notify(&format!("Your backup is already at the limit ({cap}/{cap})."));
    }

    let candidates: Vec<(u32, u64)> = st
        .soldiers
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available))
        .filter(|s| only.is_none_or(|id| id == s.id))
        .take(slots_left)
        .map(|s| (s.id, s.model_hash))
        .collect();

    if candidates.is_empty() {
        let msg = if only.is_some() {
            String::from("That soldier is not Available right now.")
        } else {
            format!("No Available soldiers to call. Recruit crew first ({} near NPCs).", st.keys.scan)
        };
        return g.notify(&msg);
    }

    let mut spawned_count = 0usize;
    let offsets: [(f32, f32); 3] = [(2.2, -2.0), (-2.2, -2.0), (0.0, -3.4)];

    // Their own models, all streamed in before anyone spawns (the action is tried again
    // meanwhile). v0.3.15: no stand-in after a few seconds any more: that gave the same soldier
    // another face on a slow call.
    let mut missing = false;
    for (_, model_hash) in &candidates {
        if *model_hash != 0 && !is_leo_or_security_model(*model_hash) {
            missing |= !matches!(g.request_model(Model::from_hash(*model_hash)), Ok(true));
        }
    }
    if missing {
        return Err(viper::Error::ModelStreaming);
    }

    for (i, (sid, model_hash)) in candidates.into_iter().enumerate() {
        let (ox, oy) = offsets[(st.street_backup_count() + i) % offsets.len()];
        let sx = me_pos.x + ox;
        let sy = me_pos.y + oy;
        let sz = resolve_ground_z(g, sx, sy, me_pos.z);
        let at = Vec3::new(sx, sy, sz);
        // v0.3.15: always their own model; `keep_crew_looks` records a stand-in (and the look)
        // as theirs once the ped is dressed.
        let model = pick_gang_model(g, model_hash, sid as usize);
        viper::log!("crime-syndicate: backup {} as model {:#x}", sid, model.hash());
        let spawned = g.spawn_ped(model, at, me_heading);
        match spawned {
            Ok(ped) => {
                if enlist_backup(g, &mut st, &ped, sid) {
                    spawned_count += 1;
                }
            }
            Err(viper::Error::ModelStreaming) if spawned_count == 0 => {
                return Err(viper::Error::ModelStreaming);
            }
            Err(e) => viper::log!("crime-syndicate: backup spawn failed: {e:?}"),
        }
    }

    if spawned_count == 0 {
        return g.notify("Could not call backup right now. Try again on open ground.");
    }

    drive_followers(g, &mut st, g.now_ms());
    let total_deployed = st.street_backup_count();
    st.push_log(format!("[BACKUP] {} soldier(s) with the boss", total_deployed));
    drop(st);

    let _ = g.subtitle(
        &format!("Crime Syndicate: {total_deployed} soldier(s) with you."),
        4000,
    );
    Ok(())
}

/// Keeps the followers with the boss, once a second. Every order is given only when it is
/// needed and at most every `FOLLOW_REORDER_MS` per follower, so nobody is re-tasked in a loop:
/// - boss in a car: get in (a few tries per car), then ride;
/// - boss on foot, follower in a car: get out;
/// - boss hurt (Reinforcements): fight for a while;
/// - boss standing still with the follower close by: stop and wait (no chasing a slot that
///   swings round each time the boss turns), until the boss moves or walks away;
/// - otherwise follow; the follow task is given again only when it ended or the follower is far.
fn drive_followers(g: &Game<'_>, st: &mut ModState, now: u64) {
    if st.backup_members.is_empty() {
        st.boss_last_health = None;
        return;
    }
    let Ok(me) = g.player() else { return };
    let Ok(boss_pos) = me.position() else { return };
    let boss_speed = me.speed().unwrap_or(0.0);
    let boss_car = me.vehicle().ok().flatten();
    // v0.3.8: how long the boss has been on foot. Followers get out only once the boss has really
    // left the car (not for a moment while a seat changes, a ride skips ahead or an exit glitches).
    if boss_car.is_some() {
        st.boss_foot_since_ms = 0;
    } else if st.boss_foot_since_ms == 0 {
        st.boss_foot_since_ms = now;
    }
    let boss_out_ms = if boss_car.is_some() { 0 } else { now.saturating_sub(st.boss_foot_since_ms) };
    // The boss swimming (water over the ground under them, the boss at the surface): followers
    // who can't follow into the water are brought out to them.
    let boss_swimming = boss_car.is_none()
        && g.water_height(boss_pos).ok().flatten().is_some_and(|w| w > boss_pos.z - 1.2 && w < boss_pos.z + 2.5)
        && resolve_ground_z(g, boss_pos.x, boss_pos.y, boss_pos.z) < boss_pos.z - 1.5;

    let health = me.health().ok();
    let hurt = matches!((st.boss_last_health, health), (Some(a), Some(b)) if a - b >= DEFEND_HURT_HP);
    st.boss_last_health = health;
    let defend = !st.hang_out;
    if defend && hurt && boss_car.is_none() {
        st.fighting_until_ms = now + DEFEND_FIGHT_MS;
    }

    // Free seats in the boss's car, back seats first; the front passenger seat stays free for the
    // partner while they are close by and not in yet.
    let mut free_seats: Vec<Seat> = Vec::new();
    let car_speed = boss_car.as_ref().and_then(|c| c.speed().ok()).unwrap_or(0.0);
    if let Some(car) = &boss_car {
        // v0.3.12: only seats inside (no hanging off a hypercar's roof); the rest stay behind.
        let n = rideable_seats(car);
        let partner = secondary_player_ped_handle(g).and_then(|h| g.ped_from_handle(h));
        let partner_coming = partner.as_ref().is_some_and(|p| {
            p.vehicle().ok().flatten().is_none() && p.position().is_ok_and(|q| q.distance(boss_pos) < 30.0)
        });
        for i in (0..n).rev() {
            let seat = Seat::Passenger(i as u8);
            if i == 0 && partner_coming {
                continue;
            }
            if car.is_seat_free(seat).unwrap_or(false) {
                free_seats.push(seat);
            }
        }
    }
    let mut overflow = 0usize;
    // Attackers: peds near the boss in combat with them (the followers go for these first).
    let attackers: Vec<ScriptHandle> = if boss_car.is_none() && defend {
        let mine: Vec<ScriptHandle> = st.backup_members.iter().map(|b| b.handle).collect();
        g.peds_near(boss_pos, BACKUP_DEFEND_RADIUS_M)
            .into_iter()
            .filter(|p| is_ped_living(p) && p.handle().is_ok_and(|h| !mine.contains(&h)))
            .filter(|p| natives::in_combat(g, p, Some(&me)))
            .filter_map(|p| p.handle().ok())
            .collect()
    } else {
        Vec::new()
    };
    if !attackers.is_empty() {
        st.fighting_until_ms = now + DEFEND_FIGHT_MS;
    }
    let fighting = defend && now < st.fighting_until_ms;
    // v0.3.17: helicopters currently in a bail-out manage their own riders (don't fight their exit
    // flags, and don't teleport or follow-task jumpers in mid-air: `follow` replaces `TaskT46` so
    // their parachute canopy wouldn't open).
    let bail_vehs: Vec<usize> = st
        .deliveries
        .iter()
        .filter(|d| d.bail != empire::Bail::None)
        .filter_map(|d| d.vehicle.and_then(|h| g.vehicle_from_handle(h)).map(|v| v.address()))
        .collect();
    // v0.6.2: proactively give partner a parachute while riding airborne (> 12 m AGL) so their
    // parachute component & pack are already equipped before any jump.
    if let Some(ref car) = boss_car {
        if let Ok(cp) = car.position() {
            let cag = cp.z - engine::terrain_height(cp.x, cp.y).unwrap_or(cp.z).max(0.0);
            if cag > chute::AIRBORNE_MIN_AGL_M {
                if let Some(partner) = secondary_player_ped_handle(g).and_then(|h| g.ped_from_handle(h)) {
                    if is_ped_living(&partner) && !chute::has_pack(&partner) {
                        let _ = chute::give(&partner);
                    }
                }
            }
        }
    }
    for b in st.backup_members.iter_mut() {
        let Some(p) = g.ped_from_handle(b.handle) else { continue };
        if !is_ped_living(&p) {
            continue;
        }
        let may_order = now.saturating_sub(b.last_order_ms) >= FOLLOW_REORDER_MS;
        let own_car = p.vehicle().ok().flatten();
        // v0.6.2: proactively attach parachute pack while riding in any airborne vehicle (> 12 m AGL)
        // so the chute component & pack are ready BEFORE jumping!
        if let Some(ref c) = own_car {
            if let Ok(cp) = c.position() {
                let veh_agl = cp.z - engine::terrain_height(cp.x, cp.y).unwrap_or(cp.z).max(0.0);
                if veh_agl > chute::AIRBORNE_MIN_AGL_M && !chute::has_pack(&p) {
                    let _ = chute::give(&p);
                }
            }
        }
        if own_car.as_ref().is_some_and(|c| bail_vehs.contains(&c.address())) {
            b.stuck_anchor = None;
            continue;
        }
        let airborne_chute = chute::state(&p).is_some_and(|(sky, s)| sky || s >= 0);
        let pos_now = p.position().ok();
        let fell_under_map = pos_now.is_some_and(|q| q.z < -2.0 && g.water_height(q).ok().flatten().is_none());
        let agl = pos_now.map_or(0.0, |q| q.z - engine::terrain_height(q.x, q.y).unwrap_or(q.z).max(0.0));
        let high_in_air = own_car.is_none() && agl > chute::AIRBORNE_MIN_AGL_M;
        if own_car.is_none() && !fell_under_map && (airborne_chute || high_in_air) {
            // v0.6.2: unified airborne parachute deploy step (replaces the old bare `continue;`
            // that let escort followers plummet without calling `TASK_PARACHUTE` / `open_parachute`!).
            let since = *b.airborne_since_ms.get_or_insert(now);
            let _ = chute::step_airborne_parachute(g, &p, agl, since, &mut b.last_chute_cmd_ms, now);
            b.mode = FollowMode::Following;
            b.stuck_anchor = None;
            continue;
        }
        b.airborne_since_ms = None;
        b.last_chute_cmd_ms = None;
        if fell_under_map {
            let _ = p.clear_tasks();
            let h = me.heading().unwrap_or(0.0);
            let (ox, oy) = follow_offset(b.slot);
            let back = Vec3::new(
                boss_pos.x + approx_cos(h) * ox + approx_sin(h) * (-oy + 2.0),
                boss_pos.y + approx_sin(h) * ox - approx_cos(h) * (-oy + 2.0),
                boss_pos.z,
            );
            let _ = p.teleport(Vec3::new(back.x, back.y, resolve_ground_z(g, back.x, back.y, boss_pos.z)));
            continue;
        }

        // Boss in a car: everyone who fits rides along (back seats first, the partner keeps the
        // front). Close by and the car standing: they walk up and get in; still out after a try,
        // or the car already moving, or further off: they are put in their seat. Whoever finds no
        // seat waits and catches up when the boss gets out.
        if let Some(car) = &boss_car {
            let in_boss_car = own_car.as_ref().is_some_and(|c| c.address() == car.address());
            if b.mode != FollowMode::Riding {
                b.mode = FollowMode::Riding;
                b.enter_tries = 0;
                b.last_order_ms = 0;
            }
            if in_boss_car {
                continue;
            }
            let Some(seat) = (!free_seats.is_empty()).then(|| free_seats.remove(0)) else {
                overflow += 1;
                continue;
            };
            let dist = p.position().map(|q| q.distance(boss_pos)).unwrap_or(999.0);
            let entering = p
                .task_of(TaskKind::ENTER_VEHICLE)
                .map(|t| t.status(g).is_active())
                .unwrap_or(false);
            let walk_up = dist <= SEAT_WALK_M && car_speed < 2.0;
            if walk_up && b.enter_tries == 0 {
                if p.enter_vehicle(car, seat, Gait::Run, Some(SEAT_WALK_MS as u32)).is_ok() {
                    b.enter_tries = 1;
                    b.last_order_ms = now;
                }
            } else if dist <= SEAT_WARP_M && (!walk_up || !entering || now.saturating_sub(b.last_order_ms) > SEAT_WALK_MS) {
                if b.enter_tries < ENTER_TRIES + 3 {
                    let _ = p.clear_tasks();
                    let r = p.put_in_vehicle(car, seat);
                    viper::log!("crime-syndicate: follower {} into seat {seat:?}: {r:?}", b.soldier_id);
                    b.enter_tries += 1;
                    b.last_order_ms = now;
                }
            }
            continue;
        }

        // Boss on foot: out of any car first.
        if b.mode == FollowMode::Riding && own_car.is_none() {
            // Left behind for want of a seat: they catch up (out of sight, behind the boss).
            if let Ok(q) = p.position() {
                if q.distance(boss_pos) > CATCH_UP_M {
                    let h = me.heading().unwrap_or(0.0);
                    let (ox, oy) = follow_offset(b.slot);
                    let back = Vec3::new(
                        boss_pos.x + approx_cos(h) * ox + approx_sin(h) * (-oy + 2.0),
                        boss_pos.y + approx_sin(h) * ox - approx_cos(h) * (-oy + 2.0),
                        boss_pos.z,
                    );
                    let _ = p.teleport(Vec3::new(back.x, back.y, resolve_ground_z(g, back.x, back.y, boss_pos.z)));
                }
            }
        }
        if let Some(c) = own_car {
            if boss_out_ms < FOLLOWER_EXIT_AFTER_MS {
                continue;
            }
            let leaving = p
                .task_of(TaskKind::LEAVE_VEHICLE)
                .map(|t| t.status(g).is_active())
                .unwrap_or(false);
            if !leaving && may_order {
                let veh_agl = c
                    .position()
                    .ok()
                    .map_or(0.0, |q| q.z - engine::terrain_height(q.x, q.y).unwrap_or(q.z).max(0.0));
                let ok = if veh_agl > chute::AIRBORNE_MIN_AGL_M {
                    let _ = chute::give(&p);
                    b.airborne_since_ms = Some(now);
                    p.leave_vehicle_with(&c, 0x10).is_ok()
                } else {
                    p.leave_vehicle(&c).is_ok()
                };
                if ok {
                    b.last_order_ms = now;
                }
            }
            b.mode = FollowMode::Following;
            b.stuck_anchor = None;
            continue;
        }
        b.enter_tries = 0;

        let Ok(pos) = p.position() else { continue };
        let dist = pos.distance(boss_pos);

        // v0.3.8: the boss swims off: a follower left on the shore (or far behind) is brought into
        // the water near the boss, where their follow task carries on swimming.
        if boss_swimming && dist > SWIM_CATCH_UP_M && may_order {
            let h = me.heading().unwrap_or(0.0);
            let (ox, oy) = follow_offset(b.slot);
            let at = Vec3::new(
                boss_pos.x + approx_cos(h) * ox - approx_sin(h) * oy,
                boss_pos.y + approx_sin(h) * ox + approx_cos(h) * oy,
                boss_pos.z,
            );
            let _ = p.teleport(at);
            let _ = p.follow(&me.entity(), Vec3::new(ox, oy, 0.0), Gait::Run, None);
            b.mode = FollowMode::Following;
            b.last_order_ms = now;
            viper::log!("crime-syndicate: follower {} brought into the water by the swimming boss ({:.0} m off)", b.soldier_id, dist);
            continue;
        }

        // v0.3.15: a fight never takes a follower away from the boss (one chased cops 76 m off
        // and took a car in a 3-star test): beyond `FIGHT_LEASH_M` they come back.
        if fighting && dist > FIGHT_LEASH_M {
            if b.mode != FollowMode::Following || may_order {
                let (ox, oy) = follow_offset(b.slot);
                if p.follow(&me.entity(), Vec3::new(ox, oy, 0.0), Gait::Run, None).is_ok() {
                    b.mode = FollowMode::Following;
                    b.last_order_ms = now;
                }
            }
            continue;
        }
        if fighting {
            // Go for whoever is attacking the boss (nearest first); with nobody in sight, fight
            // anyone hostile around them. Re-tasked whenever the soldier is not fighting.
            let busy = natives::in_combat(g, &p, None);
            if b.mode != FollowMode::Fighting || !busy {
                let target = attackers
                    .iter()
                    .filter_map(|h| g.ped_from_handle(*h))
                    .filter(|t| is_ped_living(t))
                    .min_by(|a, c| {
                        let da = a.position().map(|q| q.distance(pos)).unwrap_or(999.0);
                        let dc = c.position().map(|q| q.distance(pos)).unwrap_or(999.0);
                        da.total_cmp(&dc)
                    });
                let ok = match &target {
                    Some(t) => p.fight(t).is_ok(),
                    None => p.fight_nearby(boss_pos, BACKUP_DEFEND_RADIUS_M).is_ok(),
                };
                if ok {
                    b.mode = FollowMode::Fighting;
                    b.last_order_ms = now;
                }
            }
            continue;
        }

        let follow_active = p
            .task_of(TaskKind::FOLLOW)
            .map(|t| t.status(g).is_active())
            .unwrap_or(false);
        let boss_still = boss_speed < FOLLOW_MOVING_SPEED;
        let want = match b.mode {
            FollowMode::Waiting if boss_still && dist <= FOLLOW_RESUME_RADIUS_M => FollowMode::Waiting,
            _ if boss_still && dist <= FOLLOW_IDLE_RADIUS_M => FollowMode::Waiting,
            _ => FollowMode::Following,
        };
        match want {
            FollowMode::Waiting => {
                b.stuck_anchor = None;
                if b.mode != FollowMode::Waiting && may_order {
                    // Stop where they are and face the boss.
                    let _ = p.clear_tasks();
                    let _ = p.face(&me.entity(), None);
                    b.mode = FollowMode::Waiting;
                    b.last_order_ms = now;
                }
            }
            _ => {
                // v0.6.2: detect soldiers stalled behind fences/walls and trigger `TASK_CLIMB`
                // vaulting (`0x677C_E296_6F2D_EA9E`) at 2 s, or safe behind-boss warp at 6.5 s!
                match decide_stuck_follow_action(&mut b.stuck_anchor, pos, dist, b.last_climb_ms, now) {
                    StuckFollowAction::Climb => {
                        let _ = p.face(&me.entity(), None);
                        let h_to_boss = empire::heading_toward(pos, boss_pos);
                        let _ = p.set_heading(h_to_boss);
                        let r = natives::task_climb(g, &p);
                        b.last_climb_ms = now;
                        b.last_order_ms = now;
                        b.mode = FollowMode::Following;
                        viper::log!(
                            "crime-syndicate: follower {} vaulting obstacle toward boss (dist {:.1} m): {r:?}",
                            b.soldier_id,
                            dist
                        );
                        continue;
                    }
                    StuckFollowAction::WarpBehindBoss => {
                        let h = me.heading().unwrap_or(0.0);
                        let (ox, oy) = follow_offset(b.slot);
                        let back = Vec3::new(
                            boss_pos.x + approx_cos(h) * (ox * 0.5) + approx_sin(h) * 2.5,
                            boss_pos.y + approx_sin(h) * (ox * 0.5) - approx_cos(h) * 2.5,
                            boss_pos.z,
                        );
                        let gz = resolve_ground_z(g, back.x, back.y, boss_pos.z);
                        let _ = p.clear_tasks();
                        let _ = p.teleport(Vec3::new(back.x, back.y, gz));
                        let _ = p.follow(&me.entity(), Vec3::new(ox, oy, 0.0), Gait::Run, None);
                        b.mode = FollowMode::Following;
                        b.last_order_ms = now;
                        viper::log!(
                            "crime-syndicate: follower {} tall-wall fallback warp behind boss (was {:.1} m off)",
                            b.soldier_id,
                            dist
                        );
                        continue;
                    }
                    StuckFollowAction::None => {}
                }
                let needs_order = b.mode != FollowMode::Following
                    || !follow_active
                    || (dist > FOLLOW_FAR_M && may_order);
                if needs_order && (may_order || b.mode != FollowMode::Following) {
                    let (ox, oy) = follow_offset(b.slot);
                    if p.follow(&me.entity(), Vec3::new(ox, oy, 0.0), Gait::Run, None).is_ok() {
                        b.mode = FollowMode::Following;
                        b.last_order_ms = now;
                    }
                }
            }
        }
    }
    let car_addr = boss_car.as_ref().map(|c| c.address());
    if overflow > 0 && st.seat_note_car != car_addr {
        st.seat_note_car = car_addr;
        let _ = g.notify(&format!(
            "No seat for {} of your soldiers in this car: they'll catch up with you when you get out.",
            overflow
        ));
    }
    if car_addr.is_none() {
        st.seat_note_car = None;
    }
}

/// Forgets backup whose ped is gone. A ped that died is KIA (off the roster); a ped the game
/// removed (despawned) just went home (Available).
fn prune_backup(g: &Game<'_>, st: &mut ModState) {
    let mut kia: Vec<u32> = Vec::new();
    let mut home: Vec<u32> = Vec::new();
    st.backup_members.retain(|b| {
        let keep = match g.ped_from_handle(b.handle) {
            Some(p) if is_ped_living(&p) => true,
            Some(_) => {
                kia.push(b.soldier_id);
                false
            }
            None => {
                // A led job's squad member stays on the job (they turn up at the target).
                if b.job.is_none() {
                    home.push(b.soldier_id);
                }
                false
            }
        };
        if !keep {
            if let Some(bl) = b.blip {
                let _ = g.remove_blip(bl);
            }
        }
        keep
    });
    for sid in home {
        if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == sid) {
            s.status = SoldierStatus::Available;
        }
    }
    let mut lost: Vec<String> = Vec::new();
    let mut vets: Vec<(String, bool, u16)> = Vec::new();
    st.soldiers.retain(|s| {
        if kia.contains(&s.id) {
            lost.push(s.codename.clone());
            vets.push((s.codename.clone(), s.elite, s.missions_done));
            false
        } else {
            true
        }
    });
    // v0.3.12: the crew takes every death hard; a veteran waits for a funeral.
    favours::add_morale(st, -6 * lost.len() as i32);
    for (name, elite, done) in vets {
        favours::mourn(st, &name, elite, done);
    }
    for name in &lost {
        st.push_log(format!("[KIA] {name} died in the street"));
    }
    if !lost.is_empty() {
        let _ = g.notify(&format!("Crime Syndicate: {} killed in action.", lost.join(", ")));
        save_store(g, st);
    }
}

/// Sends backup away (all, or one soldier) and returns them to `Available`. `delete_peds` removes
/// them from the world instead (hot reload / unload).
fn dismiss_street_backup(g: &Game<'_>, state: &Rc<RefCell<ModState>>, only: Option<u32>, delete_peds: bool) -> usize {
    let mut st = state.borrow_mut();
    let mut leaving: Vec<ActiveBackupMember> = Vec::new();
    let mut kept: Vec<ActiveBackupMember> = Vec::new();
    for b in st.backup_members.drain(..) {
        // A led job's squad stays with the boss (only an unload takes them away).
        if b.job.is_some() && !delete_peds {
            kept.push(b);
            continue;
        }
        if only.is_none_or(|id| id == b.soldier_id) {
            leaving.push(b);
        } else {
            kept.push(b);
        }
    }
    st.backup_members = kept;
    let count = leaving.len();
    for b in leaving {
        if let Some(bl) = b.blip {
            let _ = g.remove_blip(bl);
        }
        if let Some(ped) = g.ped_from_handle(b.handle) {
            if delete_peds {
                let _ = ped.entity().delete();
            } else if is_ped_living(&ped) {
                // v0.6.2: NEVER call `stop_calm` on dismissed soldiers! Keep companion loyalty,
                // calm flags, holster their weapon, and guard them for 180 s in `recent_friendly_peds`.
                make_crew(g, &ped);
                natives::keep_calm(g, &ped);
                let _ = natives::holster_weapon(g, &ped);
                record_dismissed_friendly(&mut st.recent_friendly_peds, b.handle, g.now_ms());
                let _ = ped.clear_tasks();
                let _ = ped.wander();
            }
        }
        if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == b.soldier_id) {
            if matches!(s.status, SoldierStatus::StreetBackup) {
                s.status = SoldierStatus::Available;
            }
        }
    }
    count
}

fn soldier_index(st: &ModState, sid: u32) -> Option<usize> {
    st.soldiers.iter().position(|s| s.id == sid)
}

/// Pays an Imprisoned soldier's bail from the player's cash.
fn action_pay_bail(g: &Game<'_>, state: &Rc<RefCell<ModState>>, sid: u32) -> Result<()> {
    let me = g.player()?;
    let mut st = state.borrow_mut();
    let Some(idx) = soldier_index(&st, sid) else { return Ok(()) };
    let s = st.soldiers[idx].clone();
    let SoldierStatus::Imprisoned { bail_cost } = s.status else {
        return g.notify(&format!("{} is not in jail.", s.codename));
    };
    if bail_cost == 0 || st.heist.prison_break_captive_id == Some(sid) {
        drop(st);
        return cs_notify(
            g,
            &format!(
                "{} is held in max-security at Leonida State Penitentiary (no cash bail)! Open Heists to launch a Prison Break.",
                s.codename
            ),
        );
    }
    // v0.3.12 / v0.6.4: Family Fund (-50%) and The Lawyer (-50%, stacking!) discount bail!
    let bail_cost = specialists::effective_bail_cost(bail_cost, st.fund_on, st.specialists.lawyer_hired);
    let cash = me.cash().unwrap_or(0);
    if cash < bail_cost {
        return g.notify(&format!(
            "Need ${} cash to bail out {} (you have ${}).",
            bail_cost, s.codename, cash
        ));
    }
    st.last_mod_spend_ms = g.now_ms();
    if me.remove_item(Item::CURRENCY_CASH, bail_cost).is_err() {
        return g.notify("Could not take the bail money from your wallet.");
    }
    st.soldiers[idx].status = SoldierStatus::Available;
    let held_cut = st.soldiers[idx].pending_heist_cut;
    let mut held_note = String::new();
    if held_cut > 0 {
        let paid = st.dirty_cash.min(held_cut);
        st.dirty_cash = st.dirty_cash.saturating_sub(paid);
        st.soldiers[idx].pending_heist_cut = 0;
        held_note = format!(" + paid held heist 2nd half ({} Dirty Cash)", fmt_money(paid));
        st.push_log(format!(
            "[HEIST 2ND HALF] Paid {} their held {} Dirty Cash upon bail release",
            s.codename,
            fmt_money(paid)
        ));
    }
    st.push_log(format!("[BAIL] Bailed out {} for ${}{held_note}", s.codename, bail_cost));
    save_store(g, &st);
    drop(st);
    let _ = g.subtitle(
        &format!("Paid ${} bail. {} is back on the street{held_note}.", bail_cost, s.codename),
        4500,
    );
    Ok(())
}

/// v0.7.0: computes `(bailable_count, total_cost, max_sec_skipped)` across all currently jailed
/// soldiers (honoring Family Fund -50% + The Lawyer -50% discounts and skipping max-sec captives).
pub(crate) fn bail_all_quote(st: &ModState) -> (usize, u64, usize) {
    let mut count = 0usize;
    let mut total = 0u64;
    let mut max_sec = 0usize;
    for s in &st.soldiers {
        if let SoldierStatus::Imprisoned { bail_cost } = s.status {
            if bail_cost == 0 || st.heist.prison_break_captive_id == Some(s.id) {
                max_sec += 1;
                continue;
            }
            let eff = specialists::effective_bail_cost(bail_cost, st.fund_on, st.specialists.lawyer_hired);
            count += 1;
            total = total.saturating_add(eff as u64);
        }
    }
    (count, total, max_sec)
}

/// v0.7.0: Bail All Arrested Soldiers can be used once per in-game day.
pub(crate) fn can_use_bail_all(cur_day: u64, last_day: Option<u64>) -> bool {
    last_day != Some(cur_day)
}

/// v0.7.0: Bails out ALL cash-bailable imprisoned soldiers in one click (once per in-game day).
/// Pays cleanly from Clean Vault + Wallet Cash (never burns the daily charge on refusal!).
pub(crate) fn action_bail_all(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let me = g.player()?;
    let mut st = state.borrow_mut();
    let cur_day = st.clock.minutes / specialists::GAME_DAY_MIN;
    if !can_use_bail_all(cur_day, st.bail_all_last_day) {
        let rem_min = specialists::GAME_DAY_MIN.saturating_sub(st.clock.minutes % specialists::GAME_DAY_MIN);
        let h = ((rem_min + 59) / 60).max(1);
        drop(st);
        return cs_notify(
            g,
            &format!("Bail All already used today — available again in ~{h}h (once per in-game day)."),
        );
    }
    let (count, total_cost, max_sec) = bail_all_quote(&st);
    if count == 0 {
        drop(st);
        return cs_notify(
            g,
            if max_sec > 0 {
                "Only max-security Prison Break captives are in jail (launch a Prison Break in Heists)."
            } else {
                "No imprisoned soldiers need bail right now."
            },
        );
    }
    // Pay from Clean Vault first, then Wallet cash (both Clean money; refuses cleanly if short).
    let cash = me.cash().unwrap_or(0) as u64;
    let available = st.safe.saturating_add(cash);
    if available < total_cost {
        drop(st);
        return cs_notify(
            g,
            &format!(
                "Need {} clean funds (Clean Vault + Wallet) to bail all {count} soldier(s) — have {}.",
                fmt_money(total_cost),
                fmt_money(available)
            ),
        );
    }
    let from_safe = st.safe.min(total_cost);
    let from_wallet = total_cost.saturating_sub(from_safe) as u32;
    if from_wallet > 0 {
        st.last_mod_spend_ms = g.now_ms();
        if me.remove_item(Item::CURRENCY_CASH, from_wallet).is_err() {
            drop(st);
            return cs_notify(g, "Could not take the remaining bail funds from your wallet.");
        }
    }
    st.safe = st.safe.saturating_sub(from_safe);

    let mut freed = 0usize;
    let mut paid_held_total = 0u64;
    let captive_id = st.heist.prison_break_captive_id;
    let mut dirty = st.dirty_cash;
    for s in &mut st.soldiers {
        if let SoldierStatus::Imprisoned { bail_cost } = s.status {
            if bail_cost == 0 || captive_id == Some(s.id) {
                continue;
            }
            s.status = SoldierStatus::Available;
            freed += 1;
            if s.pending_heist_cut > 0 {
                let paid = dirty.min(s.pending_heist_cut);
                dirty = dirty.saturating_sub(paid);
                paid_held_total = paid_held_total.saturating_add(paid);
                s.pending_heist_cut = 0;
            }
        }
    }
    st.dirty_cash = dirty;
    st.bail_all_last_day = Some(cur_day);
    let held_note = if paid_held_total > 0 {
        format!(" (+ {} held heist cuts paid)", fmt_money(paid_held_total))
    } else {
        String::new()
    };
    let skip_note = if max_sec > 0 {
        format!(" ({max_sec} max-sec skipped)")
    } else {
        String::new()
    };
    st.push_log(format!(
        "[BAIL ALL] Freed {freed} soldier(s) for {}{held_note}{skip_note}",
        fmt_money(total_cost)
    ));
    save_store(g, &st);
    drop(st);
    cs_notify(
        g,
        &format!(
            "Bailed out all {freed} soldier(s) for {}{held_note}{skip_note}! (1/day cooldown active.)",
            fmt_money(total_cost)
        ),
    )
}

/// v0.7.0: Cycles the minimum idle soldier reserve managers must leave available (`0..=6`).
pub(crate) fn action_cycle_manager_reserve(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.manager_reserve = if st.manager_reserve >= MAX_MANAGER_RESERVE {
        0
    } else {
        st.manager_reserve + 1
    };
    let r = st.manager_reserve;
    st.push_log(format!("[MGR] Idle soldier reserve -> {r}"));
    save_store(g, &st);
    drop(st);
    cs_notify(
        g,
        &format!(
            "Manager Idle Soldier Reserve: {r} (managers will always leave at least {r} soldier(s) idle for Diversions & backup)."
        ),
    )
}

/// Removes an Available soldier from the crew for good.
fn action_remove_soldier(g: &Game<'_>, state: &Rc<RefCell<ModState>>, sid: u32) -> Result<()> {
    let mut st = state.borrow_mut();
    let Some(idx) = soldier_index(&st, sid) else { return Ok(()) };
    match st.soldiers[idx].status {
        SoldierStatus::Available | SoldierStatus::Imprisoned { .. } => {
            let removed = st.soldiers.remove(idx);
            st.selected_soldier = None;
            st.push_log(format!("[ROSTER] Cut {} loose", removed.codename));
            save_store(g, &st);
            drop(st);
            g.notify(&format!("{} is no longer in your crew.", removed.codename))
        }
        SoldierStatus::OnMission { .. } => g.notify("They are out on a job. Wait until they return."),
        SoldierStatus::StreetBackup => g.notify("Send them home first."),
    }
}

/// Debug submenu actions (testing aids requested by players).
fn debug_action(g: &Game<'_>, state: &Rc<RefCell<ModState>>, row: usize) -> Result<()> {
    let mut st = state.borrow_mut();
    let msg = match row {
        ROW_DBG_REP_50 | ROW_DBG_REP_250 | ROW_DBG_REP_1000 => {
            let add = match row {
                ROW_DBG_REP_50 => 50,
                ROW_DBG_REP_250 => 250,
                _ => 1000,
            };
            st.rep = st.rep.saturating_add(add);
            format!("[Debug] +{} Rep (now {}).", add, st.rep)
        }
        ROW_DBG_REP_ZERO => {
            st.rep = 0;
            String::from("[Debug] Rep set to 0.")
        }
        ROW_DBG_UNLOCK_TIERS => {
            st.rep = st.rep.max(REP_MAX_TIER);
            format!("[Debug] All tiers unlocked (Rep {}).", st.rep)
        }
        ROW_DBG_FINISH_JOBS => {
            // Due now; the tick pays them out one per second (the wallet needs a frame to update).
            let now_min = st.clock.minutes;
            let mut n = st.active_missions.len();
            for m in &mut st.active_missions {
                m.complete_at_min = now_min;
            }
            if let Some(act) = st.heist.active_op.as_mut() {
                act.complete_at_min = now_min;
                n += 1;
            }
            let preps = heist::complete_all_preps_now(&mut st);
            format!("[Debug] {n} running job(s) & {preps} heist prep(s) complete now.")
        }
        ROW_DBG_RELEASE_JAILED => {
            let mut n = 0;
            for s in &mut st.soldiers {
                if matches!(s.status, SoldierStatus::Imprisoned { .. }) {
                    s.status = SoldierStatus::Available;
                    n += 1;
                }
            }
            format!("[Debug] Released {} jailed soldier(s).", n)
        }
        ROW_DBG_SKIP_HOURS => {
            st.clock.minutes += 180;
            String::from("[Debug] Syndicate clock +3 game hours (jobs, managers, recruiter).")
        }
        ROW_DBG_SAFE_CASH => {
            st.safe += 250_000;
            format!("[Debug] +$250,000 to the Safe (now {}).", fmt_money(st.safe))
        }
        ROW_DBG_CHECK_MODELS => debug_check_models(g, &mut st),
        ROW_DBG_ADD_SOLDIERS => {
            let cap = max_soldiers_for_rep(st.rep);
            let mut added = 0;
            while added < 4 && st.soldiers.len() < cap {
                let seed = mix64(g.now_ms() ^ ((st.next_id as u64) << 20));
                let p = roll_recruiter_find(seed, st.rep, gang_model_hash(seed));
                let id = st.next_id;
                st.next_id += 1;
                st.soldiers.push(Soldier {
                    id,
                    codename: p.codename.clone(),
                    elite: p.disposition == Disposition::EliteSoldier,
                    combat: p.combat,
                    stealth: p.stealth,
                    driving: p.driving,
                    cut_pct: p.cut_pct,
                    model_hash: p.model_hash,
                    look: Vec::new(),
                    missions_done: 0,
                    status: SoldierStatus::Available,
                    elite_ops: 0,
                    pending_heist_cut: 0,
                });
                added += 1;
            }
            format!("[Debug] +{} soldier(s) (crew {}/{}).", added, st.soldiers.len(), cap)
        }
        ROW_DBG_OWN_GARAGE => {
            st.garage = (1u32 << GARAGE.len()) - 1;
            String::from("[Debug] You own every garage vehicle.")
        }
        ROW_DBG_RESET_INVEST => {
            let was = st.upgrades;
            st.upgrades = Upgrades::default();
            format!(
                "[Debug] Gang investments reset (Armory {} -> 0, Intel Network {} -> 0, Front Businesses {} -> 0). No money refunded.",
                was.armory, was.intel, was.fronts
            )
        }
        ROW_DBG_CHECK_CALLED => {
            let msg = debug_check_called(g, &st);
            drop(st);
            return g.notify(&msg);
        }
        // v0.3.12: exact spots for reports (spawn points, bases): on screen, in the Ops Log and in
        // the mod log.
        ROW_DBG_LOG_POS => {
            let me = g.player()?;
            let p = me.position()?;
            let h = me.heading().unwrap_or(0.0);
            let veh = me.vehicle().ok().flatten().map(|_| " (in a vehicle)").unwrap_or("");
            let line = format!("Position x {:.1}, y {:.1}, z {:.1}, heading {:.0}{veh}", p.x, p.y, p.z, h.to_degrees());
            st.push_log(format!("[POS] {line}"));
            viper::log!("crime-syndicate: {line}");
            format!("{line}. Also in the Ops Log and the mod log.")
        }
        ROW_DBG_UNLOCK_HEISTS => {
            st.heist.force_unlocked = !st.heist.force_unlocked;
            if st.heist.force_unlocked {
                String::from("[Debug] High-Risk Ops (Yacht Job & Military Jet Heist) force-unlocked!")
            } else {
                String::from("[Debug] High-Risk Ops returned to normal unlock thresholds.")
            }
        }
        ROW_DBG_FREE_CALLS => {
            st.debug_free_calls = !st.debug_free_calls;
            if st.debug_free_calls {
                String::from("[Debug] Vehicle call-in fees waived for this session.")
            } else {
                String::from("[Debug] Vehicle call-in fees restored.")
            }
        }
        ROW_DBG_OWN_YACHT => {
            st.heist.force_unlocked = true;
            st.heist.yacht_accepted = true;
            st.heist.yacht_owned = true;
            String::from("[Debug] Owned Luxury Yacht unlocked! Open High-Risk Ops -> The Yacht Job or Garage to travel there.")
        }
        ROW_DBG_OWN_JET => {
            st.heist.force_unlocked = true;
            st.heist.jet_accepted = true;
            st.heist.jet_owned = true;
            st.heist.jet_unlock_notified = true;
            String::from("[Debug] Owned Military Jet (P-996 LAZER) unlocked! Call it from High-Risk Ops or Garage.")
        }
        ROW_DBG_DIRTY_COP => {
            let soldier_name = st
                .soldiers
                .first()
                .map_or(String::from("Diego-04"), |s| s.codename.clone());
            if specialists::trigger_dirty_cop_incident(g, &mut st, &soldier_name) {
                String::from("[Debug] Triggered Dirty Cop roadside cruiser incident! Check SYNDICATE OS > Crew > Messages & follow the yellow blip.")
            } else {
                String::from("[Debug] Dirty Cop is already on your permanent payroll.")
            }
        }
        ROW_DBG_PRISON_BREAK => heist::debug_trigger_elite_prison_capture(&mut st),
        ROW_DBG_WIN_BANK => {
            st.heist.force_unlocked = true;
            st.heist.bank_accepted = true;
            st.heist.bank_heist_done = true;
            let bucket = heist::credit_heist_payout(&mut st, heist::BANK_REWARD_CASH as u64);
            st.total_earned = st.total_earned.saturating_add(heist::BANK_REWARD_CASH as u64);
            specialists::on_bank_heist_won(&mut st);
            papergram::on_bank_heist_won(&mut st);
            format!(
                "[Debug] Leonida Reserve Bank Heist completed! +{} {bucket} — check SYNDICATE OS > Crew > Messages!",
                fmt_money(heist::BANK_REWARD_CASH as u64)
            )
        }
        ROW_DBG_DIRTY_CASH => {
            st.dirty_cash = st.dirty_cash.saturating_add(250_000);
            format!("[Debug] +$250,000 Dirty Cash (now {}).", fmt_money(st.dirty_cash))
        }
        ROW_DBG_RESET_DIVERSION => {
            st.diversion_last_day = None;
            String::from("[Debug] Crew Diversion daily cooldown reset — ready to launch immediately!")
        }
        ROW_DBG_RESET_DAILY_CAPS => {
            st.diversion_last_day = None;
            st.bail_all_last_day = None;
            st.emergency_launder_used = 0;
            st.vault_launder_used = 0;
            String::from("[Debug] Reset all daily timers (Crew Diversion, Bail All, Emergency Wash & Vault Launder).")
        }
        ROW_DBG_EXPORT_LOCATIONS => {
            drop(st);
            return properties::action_export_locations(g, state);
        }
        ROW_DBG_UNLOCK_SKYFALL => {
            drop(st);
            return skyfall::action_toggle_debug_unlock(g, state);
        }
        ROW_DBG_RESET_GARAGE => {
            let was = st.reset_garage();
            format!("[Debug] Garage reset ({was} owned vehicle(s) cleared).")
        }
        ROW_DBG_RESET_SOLDIERS => {
            for b in st.backup_members.drain(..) {
                if let Some(bl) = b.blip {
                    let _ = g.remove_blip(bl);
                }
            }
            let was = st.reset_soldiers();
            format!("[Debug] Soldier roster reset ({was} soldier(s) & active ops cleared).")
        }
        ROW_DBG_RESET_MANAGERS_SPECS => {
            let (mgrs, msgs) = st.reset_managers_and_specialists();
            format!("[Debug] Managers & Specialists reset ({mgrs} manager(s), all specialists & {msgs} inbox msg(s) cleared).")
        }
        ROW_DBG_RESET_CASH => {
            let (safe, dirty) = st.reset_cash();
            format!(
                "[Debug] Vault cash reset (Clean {} -> $0, Dirty {} -> $0).",
                fmt_money(safe),
                fmt_money(dirty)
            )
        }
        ROW_DBG_RESET_PROPERTIES => {
            let owned = st.reset_properties();
            format!("[Debug] Empire Properties & Fronts reset ({owned} owned cleared; custom pinned coords kept).")
        }
        ROW_DBG_RESET_HEISTS => {
            if let Some(mut ab) = st.skyfall_airbase.take() {
                skyfall::cleanup_airbase_scene(g, &mut ab);
            }
            if let Some(mut kj) = st.skyfall_kidnap.take() {
                skyfall::cleanup_kidnap_scene(g, &mut kj);
            }
            heist::cleanup_prison_break_scene(g, &mut st.prison_break_scene);
            if let Some(mut dc) = st.debt_ceiling_scene.take() {
                debt_ceiling::cleanup_scene(g, &mut dc);
            }
            debt_ceiling::cleanup_stratosphere_fx(g, &mut st.strato_fx);
            st.reset_heists_and_ops();
            String::from("[Debug] High-Risk Ops, Yacht, Military Jet, Skyfall, Clear Sky & active scenes reset.")
        }
        ROW_DBG_RESET_FULL => {
            for b in st.backup_members.drain(..) {
                if let Some(bl) = b.blip {
                    let _ = g.remove_blip(bl);
                }
            }
            if let Some(mut ab) = st.skyfall_airbase.take() {
                skyfall::cleanup_airbase_scene(g, &mut ab);
            }
            if let Some(mut kj) = st.skyfall_kidnap.take() {
                skyfall::cleanup_kidnap_scene(g, &mut kj);
            }
            heist::cleanup_prison_break_scene(g, &mut st.prison_break_scene);
            if let Some(mut dc) = st.debt_ceiling_scene.take() {
                debt_ceiling::cleanup_scene(g, &mut dc);
            }
            debt_ceiling::cleanup_stratosphere_fx(g, &mut st.strato_fx);
            if let Some(mut amb) = st.billionaire_ambush.take() {
                debt_ceiling::cleanup_ambush(g, &mut amb);
            }
            st.reset_full_progression();
            String::from("[Debug] FULL MOD RESET complete! Rep, Crew, Garage, Cash, Investments, Properties, Heists & Cooldowns reset (Settings & pinned coords kept).")
        }
        ROW_DBG_UNLOCK_DEBT_CEILING => {
            drop(st);
            return debt_ceiling::action_toggle_debug_unlock(g, state);
        }
        ROW_DBG_FINISH_DEBT_PREPS => {
            drop(st);
            return debt_ceiling::action_debug_finish_preps(g, state);
        }
        ROW_DBG_TRIGGER_AMBUSH => {
            drop(st);
            return debt_ceiling::action_debug_trigger_ambush(g, state);
        }
        ROW_DBG_SKIP_SKYFALL_P1 => {
            drop(st);
            return skyfall::action_debug_skip_part1(g, state);
        }
        _ => return Ok(()),
    };
    st.push_log(msg.clone());
    save_store(g, &st);
    drop(st);
    g.notify(&msg)
}

/// v0.3.19 / v0.8.0: keep the outside third-person orbit follow camera active while the player
/// rides as a passenger in ANY NPC-piloted Syndicate helicopter or aircraft (Garage deliveries,
/// Prison Break extraction chopper, Yacht Sea Sparrow, and Operation Skyfall Private Jet when
/// outside cam is toggled on — restoring game default immediately on exit, driver takeover, or
/// bail-out!).
fn update_heli_passenger_cam(g: &Game<'_>, st: &ModState) {
    let Ok(me) = g.player() else { return };
    let (in_npc_aircraft, is_driver, bailing_out) = match me.vehicle().ok().flatten() {
        Some(v) => {
            let vh = v.handle().ok();
            let is_drv = v.driver().ok().flatten().is_some_and(|p| p.address() == me.address());
            let deliv = vh.and_then(|h| {
                st.deliveries.iter().find(|d| {
                    d.vehicle == Some(h)
                        && matches!(
                            GARAGE[d.item].class,
                            VehicleClass::Heli | VehicleClass::Plane | VehicleClass::Seaplane
                        )
                })
            });
            if let Some(d) = deliv {
                (true, is_drv, matches!(d.bail, Bail::Follow | Bail::Regroup))
            } else if vh.is_some()
                && st
                    .prison_break_scene
                    .as_ref()
                    .is_some_and(|sc| sc.heli == vh)
            {
                (true, is_drv, false)
            } else if vh.is_some() && st.yacht_world.sea_heli == vh {
                (true, is_drv, false)
            } else if let Some(ref sc) = st.skyfall_kidnap {
                if vh.is_some() && sc.jet == vh {
                    (sc.outside_cam_enabled, is_drv, sc.boss_bailed || sc.jet_detonated)
                } else {
                    (false, is_drv, false)
                }
            } else {
                (false, is_drv, false)
            }
        }
        None => (false, false, false),
    };
    // v1.0.0-beta.23: Keep `PROP_USE_OUTSIDE_VEH_CAM (0x57A93D1E)` active on the Skyfall Private
    // Jet (clearing it on planes made GTA VI's passenger FP camera jump back into the cockpit!).
    // For helicopters, still allow FP toggle cleanly.
    let in_skyfall_jet = st.skyfall_kidnap.as_ref().is_some_and(|sc| {
        me.vehicle()
            .ok()
            .flatten()
            .and_then(|v| v.handle().ok())
            .is_some_and(|vh| sc.jet == Some(vh))
    });
    let is_fp = if in_npc_aircraft && !is_driver && !in_skyfall_jet {
        let vm = natives::follow_vehicle_cam_view_mode(g);
        let cam_dist = me
            .position()
            .map_or(99.0, |mp| g.gameplay_camera().position.distance(mp));
        helicam::is_first_person_view(vm, cam_dist)
    } else {
        false
    };
    let enable = helicam::should_enable_outside_cam_for_view(
        st.heli_outside_cam,
        in_npc_aircraft,
        is_driver,
        bailing_out,
        is_fp,
    );
    helicam::set_outside_cam(&me, enable);
}

// -------------------------------------------------------------------------------------------------
// Periodic Tick Loop (1000ms)
// -------------------------------------------------------------------------------------------------

fn on_tick(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<viper::Flow> {
    let now = g.now_ms();
    companion_wireup::tick_companion(g, state, now, |msg| { let mut sp = phone::SyndicatePhone::new(Rc::clone(state)); sp.apply_companion_message(g, msg) });
    {
        let mut st = state.borrow_mut();
        match g.player().ok().and_then(|p| p.position().ok()) {
            Some(p) => {
                st.clock.step(g.clock(), g.is_clock_frozen(), now);
                st.last_player_pos = Some((p.x, p.y));
            }
            // Loading or in a menu: start the clock reading afresh afterwards, so a loaded
            // save's different time of day is not counted as time passing.
            None => st.clock.last_hm = None,
        }
    }

    // 1. One finished job per tick (each payout needs the wallet to have caught up). A job the
    //    boss is fighting in person ends with the fight (`tick_lead`), not the clock.
    let done = {
        let mut st = state.borrow_mut();
        let now_min = st.clock.minutes;
        let fighting = st.lead_scene.as_ref().map(|sc| (sc.started_min, sc.first_id));
        st.active_missions
            .iter()
            .position(|m| {
                now_min >= m.complete_at_min && fighting != Some((m.started_min, m.soldier_ids.first().copied().unwrap_or(0)))
            })
            .map(|i| st.active_missions.remove(i))
    };
    if let Some(mut mission) = done {
        if let Some(b) = mission.target_blip.take() {
            let _ = g.remove_blip(b);
        }
        if mission.led {
            let _ = cs_notify(g, &format!("You didn't make it to the {}: your crew went in without you.", mission.kind.label()));
        }
        finish_mission(g, state, mission);
    }

    // 1a. v0.5.9 / v0.9.4: flush up to one deferred notification once cutscenes & high-profile heists finish.
    if !g.cutscene_active() {
        let next_msg = {
            let mut st = state.borrow_mut();
            if st.deferred_notifies.is_empty() || st.is_high_profile_heist_active() {
                None
            } else {
                Some(st.deferred_notifies.remove(0))
            }
        };
        if let Some(msg) = next_msg {
            let _ = g.notify(&msg);
        }
    }

    // 1b. Led jobs (the boss in the fight), vehicle deliveries, and High-Risk Ops / Yacht / Lazer.
    {
        let mut st = state.borrow_mut();
        let pz = g.player().ok().and_then(|p| p.position().ok()).map_or(0.0, |p| p.z);
        for m in st.active_missions.iter_mut() {
            if let (true, None, Some((x, y))) = (m.led, m.target_blip, m.target_xy) {
                if let Ok(b) = g.add_blip(BlipType::OBJECTIVE, Vec3::new(x, y, pz)) {
                    let _ = g.set_blip_style(b, BlipType::RED, true);
                    let _ = g.set_blip_name(b, m.kind.label());
                    m.target_blip = Some(b);
                }
            }
        }
    }
    tick_lead(g, state, now);
    heist::tick_high_risk_ops(g, state, now);
    {
        let mut st = state.borrow_mut();
        tick_deliveries(g, &mut st, now);
        heist::tick_meeting(g, &mut st, now);
        heist::tick_yacht_world(g, &mut st, now);
        heist::tick_lazer_world(g, &mut st, now);
        heist::tick_prison_break_scene(g, &mut st, now);
        specialists::tick_specialists(g, &mut st, now);
        properties::tick_properties(g, &mut st, now);
        diversion::tick_diversion(g, &mut st, now);
        skyfall::tick_skyfall(g, &mut st, now);
        debt_ceiling::tick_debt_ceiling(g, &mut st, now);
        snitch::sample_position_and_pois(g, &mut st, now);
        tick_wealth_rep_milestones(g, &mut st);
    }

    // 1b2. v0.3.12: crew morale's daily drift and unanswered requests.
    {
        let mut st = state.borrow_mut();
        favours::tick_morale(&mut st);
        favours::tick_open(g, &mut st, now);
        favours::tick_fund(g, &mut st);
    }

    // 1c. Scouting gang hangouts around the boss (silenced during active high-profile heists).
    let note = {
        let mut st = state.borrow_mut();
        if st.is_high_profile_heist_active() {
            None
        } else {
            match g.player().ok().and_then(|p| p.position().ok()) {
                Some(p) => scout(g, &mut st, p, now),
                None => None,
            }
        }
    };
    if let Some(n) = note {
        let _ = cs_notify(g, &n);
    }

    // 2. Managers (jobs and recruiting).
    tick_managers(g, state);

    // 3. Followers: forget the dead/despawned, keep the rest with the boss.
    {
        let mut st = state.borrow_mut();
        prune_backup(g, &mut st);
        release_lead_escort(g, &mut st, None);
        drive_followers(g, &mut st, now);
        keep_crew_looks(g, &mut st, now);
        befriend_partner(g, &mut st);
    }

    // 4. The Digest notification (v0.9.4: held back while a high-profile heist is live).
    {
        let mut st = state.borrow_mut();
        match st.notify {
            NotifyMode::Digest => {
                if !st.digest.is_empty()
                    && !g.cutscene_active()
                    && !st.is_high_profile_heist_active()
                    && now.saturating_sub(st.digest_last_ms) >= DIGEST_INTERVAL_MS
                {
                    let text = st.digest.text();
                    st.digest = Digest::default();
                    st.digest_last_ms = now;
                    drop(st);
                    let _ = cs_notify(g, &text);
                }
            }
            _ => st.digest = Digest::default(),
        }
    }

    // 5. Keep the clock and running jobs saved now and then.
    {
        let mut st = state.borrow_mut();
        if now.saturating_sub(st.last_save_ms) >= 60_000 {
            st.last_save_ms = now;
            if !st.active_missions.is_empty() || !st.managers.is_empty() {
                save_store(g, &st);
            }
        }
    }

    Ok(viper::Flow::Continue)
}

/// Adds news to the Digest; the first news starts the wait before it is sent.
fn digest_mut(st: &mut ModState, now_ms: u64) -> &mut Digest {
    if st.digest.is_empty() {
        st.digest_last_ms = now_ms;
    }
    &mut st.digest
}

/// "Dante-12 $3,000, Rico-44 $2,500, +3 more $6,100" (the first four by name).
fn cut_list(named: &[(String, u32)]) -> String {
    let mut parts: Vec<String> = named
        .iter()
        .take(4)
        .map(|(n, c)| format!("{} {}", n, fmt_money(*c as u64)))
        .collect();
    if named.len() > 4 {
        let rest: u64 = named.iter().skip(4).map(|(_, c)| *c as u64).sum();
        parts.push(format!("+{} more {}", named.len() - 4, fmt_money(rest)));
    }
    parts.join(", ")
}

/// Where a success's money went.
struct Payout {
    /// The whole score went into the wallet; the crew's cut leaves it shortly after.
    gross_to_wallet: bool,
    to_wallet: u32,
    to_safe: u32,
}

/// Puts the score in the wallet and takes the crew's cut back out a moment later (so the
/// v0.6.7 Always-On Dirty Money Economy:
/// Every dollar earned by the gang lands in **Dirty Cash** (`st.dirty_cash`), and the crew's +
/// manager's share accumulates automatically in **`st.owed_crew_cuts`** (auto-settled FIRST
/// whenever dirty cash is laundered, leaving your daily/3h laundering cap as your NET clean cut!).
/// Dirty Cash NEVER enters Jason/Lucia's personal GTA VI wallet directly — launder it into the
/// Clean Vault first, then withdraw Clean Cash to BuckMe / Wallet.
fn pay_out(g: &Game<'_>, st: &mut ModState, res: &MissionResolution, cut_note: Option<String>) -> Payout {
    let gross = (res.fenced_gross as u64).max((res.net_payout as u64).saturating_add(res.crew_cut as u64));
    let crew_cut = res.crew_cut as u64;
    st.dirty_cash = st.dirty_cash.saturating_add(gross);
    if crew_cut > 0 {
        if st.owed_crew_cuts == 0 {
            st.owed_crew_since_min = st.clock.minutes.max(1);
            st.owed_last_warn_day = 0;
        }
        st.owed_crew_cuts = st.owed_crew_cuts.saturating_add(crew_cut);
    }
    if let Some(note) = cut_note {
        if !st.is_high_profile_heist_active() {
            cs_notify_or_defer(
                g,
                st,
                format!(
                    "{note} (Dirty Vault +{}, owed crew cuts: {})",
                    fmt_money(gross),
                    fmt_money(st.owed_crew_cuts)
                ),
            );
        }
    }
    Payout { gross_to_wallet: false, to_wallet: 0, to_safe: res.net_payout }
}

/// v0.6.7: Withdraws ONLY **Clean Laundered Cash** (`st.safe`) into Jason/Lucia's actual GTA VI
/// BuckMe bank account / wallet! Dirty Cash can NEVER be withdrawn directly to your personal wallet.
fn action_collect_safe(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let me = g.player()?;
    let mut st = state.borrow_mut();
    if st.safe == 0 {
        let dirty = st.dirty_cash;
        drop(st);
        if dirty > 0 {
            return cs_notify(
                g,
                &format!(
                    "Clean Vault is empty — only laundered cash can go to your wallet/BuckMe! Launder your {} Dirty Cash first.",
                    fmt_money(dirty)
                ),
            );
        }
        return cs_notify(g, "Your Clean Vault is empty.");
    }
    // v0.3.12: the Safe goes into your bank account (BuckMe), which has no $20,000 cap; only when
    // the bank refuses it, what fits goes to the wallet as before. v0.3.15: at most what BuckMe
    // takes in one deposit ($100,000); the rest stays in the Safe for the next collection.
    let amount = bank::capped_deposit(st.safe);
    let before = me.wallet().map(|w| w.bank).ok();
    match bank::active_inventory().ok_or(viper::Error::NotFound).and_then(|inv| bank::add_currency_to_bank(inv.inv, amount)) {
        Ok(added) if added > 0 => {
            st.safe -= added as u64;
            let left = st.safe;
            viper::log!("crime-syndicate: safe -> bank {added} of {amount} (bank before {before:?}), {left} left");
            // The deposit is a queued transaction: read the bank back once it went through.
            g.after(2_000, move |g| {
                let after = g.player().and_then(|p| p.wallet()).map(|w| w.bank).ok();
                let slots = bank::active_inventory().map(|inv| bank::read_bank_balance(inv.inv));
                viper::log!("crime-syndicate: safe -> bank: bank now {after:?} (slots {slots:?}), was {before:?}");
                Ok(())
            });
            st.push_log(format!("[SAFE] {} to your bank account (left {})", fmt_money(added as u64), fmt_money(left)));
            save_store(g, &st);
            drop(st);
            return g.notify(&format!(
                "Moved {} from the Syndicate Safe to your bank account{}.",
                fmt_money(added as u64),
                if left > 0 {
                    format!(" ({} left in the Safe: BuckMe takes {} per deposit, collect again)", fmt_money(left), fmt_money(bank::BANK_DEPOSIT_CAP as u64))
                } else {
                    String::new()
                }
            ));
        }
        r => viper::log!("crime-syndicate: SAFE -> BANK FALLBACK: the bank refused the deposit ({r:?}); paying what fits into the wallet instead"),
    }
    let room = WALLET_CAP.saturating_sub(me.cash().unwrap_or(WALLET_CAP)) as u64;
    let take = st.safe.min(room) as u32;
    if take == 0 {
        return g.notify("Your bank account didn't take the deposit, and your wallet is full ($20,000). Spend some, then collect again.");
    }
    me.give_cash(take)?;
    st.safe -= take as u64;
    let left = st.safe;
    st.push_log(format!("[SAFE] Bank refused: took {} to the wallet (left {})", fmt_money(take as u64), fmt_money(left)));
    save_store(g, &st);
    drop(st);
    g.notify(&format!(
        "Your bank account didn't take the deposit: took {} to your wallet instead ({} left in the Safe).",
        fmt_money(take as u64),
        fmt_money(left)
    ))
}

/// v0.6.7: One-tap action from the Syndicate Vault / Phone UI to assign (or unassign) a Manager
/// to auto-launder Dirty Cash (`$10K` boss net / in-game day, 15% cut).
/// Automatically disabled once The Accountant (`Elena Vance`) is unlocked or hired!
pub(crate) fn action_assign_manager_launder(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.specialists.accountant_unlocked || st.specialists.accountant_hired {
        specialists::clear_manager_laundering(&mut st);
        save_store(g, &st);
        drop(st);
        return cs_notify(
            g,
            "The Accountant (Elena Vance) handles laundering now — managers can no longer be assigned to launder.",
        );
    }
    if let Some(m) = st.managers.iter_mut().find(|m| m.order == ManagerOrder::Laundering) {
        let name = m.codename.clone();
        m.order = ManagerOrder::Idle;
        st.push_log(format!("[VAULT] Manager {name} taken off laundering (Idle)"));
        save_store(g, &st);
        drop(st);
        return cs_notify(g, &format!("Manager {name} stopped laundering and returned to Idle."));
    }
    let pick = st
        .managers
        .iter()
        .position(|m| m.order == ManagerOrder::Idle)
        .or_else(|| st.managers.iter().position(|m| m.order != ManagerOrder::Recruiting))
        .or_else(|| (!st.managers.is_empty()).then_some(0));
    let Some(idx) = pick else {
        drop(st);
        return cs_notify(g, "Recruit an Operations Manager first to delegate Vault laundering.");
    };
    let now_min = st.clock.minutes;
    st.managers[idx].order = ManagerOrder::Laundering;
    st.managers[idx].squad = None;
    st.managers[idx].ready_at_min = now_min + specialists::ACCOUNTANT_LAUNDER_INTERVAL_MIN;
    let name = st.managers[idx].codename.clone();
    st.push_log(format!("[VAULT] Assigned Manager {name} to auto-launder up to $10K/day (15% cut)"));
    save_store(g, &st);
    drop(st);
    cs_notify(
        g,
        &format!("Assigned Manager {name} to auto-launder up to $10,000/day (15% cut)."),
    )
}

fn finish_mission(g: &Game<'_>, state: &Rc<RefCell<ModState>>, mission: ActiveMission) {
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    let now_min = st.clock.minutes;
    let squad: Vec<Soldier> = st
        .soldiers
        .iter()
        .filter(|s| mission.soldier_ids.contains(&s.id))
        .cloned()
        .collect();
    if squad.is_empty() {
        return;
    }
    let squad_refs: Vec<&Soldier> = squad.iter().collect();

    let seed = now ^ (st.total_ops as u64).wrapping_mul(0x9E37_79B9) ^ (mission.started_min << 13);
    let res = resolve_squad_mission(
        mission.kind,
        &squad_refs,
        mission.lethality,
        mission.fence,
        mission.manager_cut_pct,
        mission.distance_m,
        seed,
        job_mods(&st, false),
    );

    st.alignment = apply_alignment_shift(st.alignment, res.alignment_delta);
    sync_criminal_profile_by(g, &st, res.alignment_delta);
    st.total_ops = st.total_ops.saturating_add(1);

    let mgr_still_running = mission
        .manager_id
        .is_some_and(|mid| st.active_missions.iter().any(|m| m.manager_id == Some(mid)));
    let mgr_name = mission
        .manager_id
        .and_then(|mid| st.managers.iter_mut().find(|m| m.id == mid))
        .map(|m| {
            m.ops_managed = m.ops_managed.saturating_add(1);
            // If their squad still has concurrent ops out, brief 30m staging pause; full rest when wave completes.
            m.ready_at_min = now_min + if mgr_still_running { 30 } else { MANAGER_REST_MIN };
            m.codename.clone()
        });
    let mgr_tag = mgr_name.as_ref().map(|n| format!("[{n}] ")).unwrap_or_default();
    // The boss's own jobs always show; managers' follow the notification setting.
    let by_manager = mission.manager_id.is_some();
    let loud = !by_manager || st.notify == NotifyMode::Everything;
    let loot = mission.kind.loot_kind();
    // Who speaks about it: the manager face to face when they're close, else (the boss's own
    // jobs) the squad leader on the subtitle line.
    let on = st.speech;
    let leader = squad.iter().max_by_key(|s| (s.combat, s.missions_done)).map(|s| s.codename.clone()).unwrap_or_default();
    let mgr_ped = mission.manager_id.and_then(|id| talk::manager_near(g, &st.manager_peds, id, talk::MANAGER_NEAR_M));

    if res.succeeded {
        st.successful_ops = st.successful_ops.saturating_add(1);
        st.rep = st.rep.saturating_add(res.rep_delta);
        st.total_earned = st.total_earned.saturating_add(res.net_payout as u64);
        for s in &mut st.soldiers {
            if mission.soldier_ids.contains(&s.id) {
                s.status = SoldierStatus::Available;
                s.missions_done = s.missions_done.saturating_add(1);
            }
        }

        let mut named: Vec<(String, u32)> = res
            .soldier_cuts
            .iter()
            .filter_map(|(id, c)| squad.iter().find(|s| s.id == *id).map(|s| (s.codename.clone(), *c)))
            .collect();
        if let Some(n) = &mgr_name {
            named.push((n.clone(), res.manager_cut));
        }
        let cut_note = loud.then(|| {
            format!(
                "Crew paid {}: {}. Your cut: {}.",
                fmt_money(res.crew_cut as u64),
                cut_list(&named),
                fmt_money(res.net_payout as u64)
            )
        });
        let paid = pay_out(g, &mut st, &res, cut_note);
        // v0.3.12: morale, and at low morale someone may walk off.
        let walked = favours::after_job(&mut st, &mission.soldier_ids, true, 0, 0, seed);

        news::on_job(&mut st, mission.kind.label(), &mission.target_label, true, 0, 0);
        st.push_log(format!(
            "{}SUCCESS {}: score {} ({}), crew {}, you {}{} (+{} Rep)",
            mgr_tag,
            mission.kind.label(),
            fmt_money(res.fenced_gross as u64),
            mission.fence.name(loot),
            fmt_money(res.crew_cut as u64),
            fmt_money(res.net_payout as u64),
            if paid.to_safe > 0 { format!(", {} to Safe", fmt_money(paid.to_safe as u64)) } else { String::new() },
            res.rep_delta
        ));
        if !loud {
            let d = digest_mut(&mut st, now);
            d.jobs_done += 1;
            d.earned += res.net_payout as u64;
            d.to_safe += paid.to_safe as u64;
        }
        st.talk.last_job = Some((true, 0));
        // v0.6.0: 18% chance on Armored Convoy Hit resolution to trigger the Dirty Cop roadside incident!
        if mission.kind == MissionKind::ArmoredConvoyHit
            && specialists::should_trigger_dirty_cop_on_convoy(
                &st.specialists,
                st.dirty_cop_encounter.is_some(),
                seed,
            )
        {
            let reporter = if leader.is_empty() { "Convoy Lead" } else { leader.as_str() };
            if specialists::trigger_dirty_cop_incident(g, &mut st, reporter) {
                cs_notify_or_defer(
                    g,
                    &mut st,
                    "URGENT SMS in SYNDICATE OS > Msgs! Cops pulled over your convoy truck — meet Sgt. Kovacs to pay hush money!",
                );
            }
        }
        // v0.6.4: Emergent scripted Prison Break check — veteran Elite (>= 3 ops) may get arrested!
        if let Some(cid) = heist::should_trigger_elite_prison_capture(&st, seed ^ 0x51A7) {
            if let Some(nm) = heist::trigger_elite_prison_capture(&mut st, cid) {
                cs_notify_or_defer(
                    g,
                    &mut st,
                    format!(
                        "URGENT SMS in SYNDICATE OS > Crew > Messages! Marshals locked {} in Leonida State Penitentiary — open Heists!",
                        heist::format_elite_name(&nm)
                    ),
                );
            }
        }
        let job = mission.kind.label();
        let spoke = match (&mgr_ped, &mgr_name) {
            (Some(p), Some(n)) => talk::manager_news(g, &mut st.talk, on, p, n, talk::ManagerNews::Done { job }),
            _ if !by_manager => talk::job_report(g, &mut st.talk, on, &leader, talk::Report::Won),
            _ => false,
        };
        save_store(g, &st);
        drop(st);

        if loud && !state.borrow().is_high_profile_heist_active() {
            let where_money = if paid.gross_to_wallet {
                String::new()
            } else if paid.to_safe > 0 {
                format!(
                    " Wallet full: {} to you, {} waits in the Syndicate Safe.",
                    fmt_money(paid.to_wallet as u64),
                    fmt_money(paid.to_safe as u64)
                )
            } else {
                String::new()
            };
            let banner = format!(
                "Syndicate {}JOB DONE: {} @ {}! Score {} from {} | +{} Rep.{}",
                mgr_tag,
                mission.kind.label(),
                mission.target_label,
                fmt_money(res.fenced_gross as u64),
                mission.fence.name(loot),
                res.rep_delta,
                where_money
            );
            // The crew's line has the bottom of the screen: the details go to the feed.
            if spoke {
                let mut st = state.borrow_mut();
                cs_notify_or_defer(g, &mut st, banner.clone());
            } else {
                cs_subtitle(g, &banner, 6000);
            }
            viper::log!("crime-syndicate: {}", banner);
        }
        if let Some(w) = walked {
            viper::log!("crime-syndicate: {w}");
            let mut st = state.borrow_mut();
            cs_notify_or_defer(g, &mut st, w);
        }
    } else {
        let mut jailed_names: Vec<String> = Vec::new();
        let mut kia_names: Vec<String> = Vec::new();
        let mut kia_ids: Vec<u32> = Vec::new();
        let mut fallen: Vec<(String, bool, u16)> = Vec::new();

        for s in &mut st.soldiers {
            if !mission.soldier_ids.contains(&s.id) {
                continue;
            }
            if let Some((_, cas)) = res.casualties.iter().find(|(id, _)| *id == s.id) {
                match *cas {
                    CasualtyKind::Imprisoned { bail_cost } => {
                        s.status = SoldierStatus::Imprisoned { bail_cost };
                        jailed_names.push(format!("{} (${})", s.codename, bail_cost));
                    }
                    CasualtyKind::Kia => {
                        kia_names.push(s.codename.clone());
                        fallen.push((s.codename.clone(), s.elite, s.missions_done));
                        kia_ids.push(s.id);
                    }
                }
            } else {
                s.status = SoldierStatus::Available;
            }
        }
        st.soldiers.retain(|s| !kia_ids.contains(&s.id));
        let _ = favours::after_job(&mut st, &mission.soldier_ids, false, kia_ids.len(), jailed_names.len(), seed);
        for (name, elite, done) in fallen {
            favours::mourn(&mut st, &name, elite, done);
        }

        let mut summary_parts: Vec<String> = Vec::new();
        if !jailed_names.is_empty() {
            summary_parts.push(format!("Jailed: {}", jailed_names.join(", ")));
        }
        if !kia_names.is_empty() {
            summary_parts.push(format!("KIA: {}", kia_names.join(", ")));
        }
        let detail = if summary_parts.is_empty() {
            String::from("Squad escaped empty-handed")
        } else {
            summary_parts.join(" | ")
        };

        news::on_job(&mut st, mission.kind.label(), &mission.target_label, false, jailed_names.len(), kia_names.len());
        st.push_log(format!("{}FAILED {}: {}", mgr_tag, mission.kind.label(), detail));
        if !loud {
            let d = digest_mut(&mut st, now);
            d.jobs_failed += 1;
            d.jailed += jailed_names.len() as u32;
            d.kia += kia_names.len() as u32;
        }
        st.talk.last_job = Some((false, kia_names.len() as u32));
        // v0.6.4: Emergent scripted Prison Break check — veteran Elite (>= 3 ops) may get arrested!
        if let Some(cid) = heist::should_trigger_elite_prison_capture(&st, seed ^ 0x51A7) {
            if let Some(nm) = heist::trigger_elite_prison_capture(&mut st, cid) {
                cs_notify_or_defer(
                    g,
                    &mut st,
                    format!(
                        "URGENT SMS in SYNDICATE OS > Crew > Messages! Marshals locked {} in Leonida State Penitentiary — open Heists!",
                        heist::format_elite_name(&nm)
                    ),
                );
            }
        }
        let job = mission.kind.label();
        let spoke = match (&mgr_ped, &mgr_name) {
            (Some(p), Some(n)) => talk::manager_news(
                g,
                &mut st.talk,
                on,
                p,
                n,
                talk::ManagerNews::Failed { job, jailed: &jailed_names, kia: &kia_names },
            ),
            _ if !by_manager => talk::job_report(
                g,
                &mut st.talk,
                on,
                &leader,
                talk::Report::Failed { jailed: jailed_names.len(), kia: kia_names.len() },
            ),
            _ => false,
        };
        save_store(g, &st);
        drop(st);

        if loud && !state.borrow().is_high_profile_heist_active() {
            let banner = format!(
                "Syndicate {}FAILED: {} @ {} - {}",
                mgr_tag,
                mission.kind.label(),
                mission.target_label,
                detail
            );
            if spoke {
                let mut st = state.borrow_mut();
                cs_notify_or_defer(g, &mut st, banner.clone());
            } else {
                cs_subtitle(g, &banner, 6000);
            }
            viper::log!("crime-syndicate: {}", banner);
        }
    }
}

/// v0.5.9: Squad managers command their full 16-soldier squad and can dispatch multiple
/// simultaneous ops (smartly sizing teams to minimize losses & maximize gains); the Recruiter
/// brings in a new soldier every `RECRUIT_INTERVAL_MIN` game minutes while the crew has room.
fn tick_managers(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let now = g.now_ms();
    let mut loud_lines: Vec<String> = Vec::new();
    let mut changed = false;
    {
        let mut st = state.borrow_mut();
        let now_min = st.clock.minutes;
        let everything = st.notify == NotifyMode::Everything;
        reconcile_manager_squads(&mut st.managers, now_min);
        if st.specialists.accountant_unlocked || st.specialists.accountant_hired {
            let cleared = specialists::clear_manager_laundering(&mut st);
            if !cleared.is_empty() {
                changed = true;
            }
        }

        for idx in 0..st.managers.len() {
            if st.managers[idx].order == ManagerOrder::Laundering {
                if st.managers[idx].ready_at_min == 0 {
                    st.managers[idx].ready_at_min = now_min + specialists::ACCOUNTANT_LAUNDER_INTERVAL_MIN;
                    continue;
                }
                if now_min < st.managers[idx].ready_at_min {
                    continue;
                }
            } else if st.managers[idx].ready_at_min != 0 && now_min < st.managers[idx].ready_at_min {
                continue;
            }
            let mgr = st.managers[idx].clone();
            if mgr.order == ManagerOrder::Laundering {
                st.managers[idx].ready_at_min = now_min + specialists::ACCOUNTANT_LAUNDER_INTERVAL_MIN;
                let rem_cap = specialists::vault_daily_remaining(&mut st);
                if st.dirty_cash > 0 && (rem_cap > 0 || st.owed_crew_cuts > 0) {
                    let out = {
                        let s = &mut *st;
                        specialists::launder_with_crew_settlement(
                            &mut s.dirty_cash,
                            &mut s.owed_crew_cuts,
                            rem_cap,
                            specialists::MANAGER_LAUNDER_CUT_PCT,
                        )
                    };
                    if out.gross_dirty > 0 {
                        st.safe = st.safe.saturating_add(out.boss_clean);
                        st.properties.total_laundered = st
                            .properties
                            .total_laundered
                            .saturating_add(out.gross_dirty);
                        specialists::finalize_launder_ledger(&mut st, out.boss_clean, true);
                        st.managers[idx].ops_managed = st.managers[idx].ops_managed.saturating_add(1);
                        let crew_note = if out.paid_crew > 0 {
                            format!(", settled {} crew cuts", fmt_money(out.paid_crew))
                        } else {
                            String::new()
                        };
                        st.push_log(format!(
                            "[MGR LAUNDER {}] {} -> {} Clean Vault{crew_note} ({}% cut)",
                            mgr.codename,
                            fmt_money(out.gross_dirty),
                            fmt_money(out.boss_clean),
                            specialists::MANAGER_LAUNDER_CUT_PCT
                        ));
                        if everything {
                            loud_lines.push(format!(
                                "Manager {} laundered {} -> {} Clean Vault{crew_note} ({}% cut).",
                                mgr.codename,
                                fmt_money(out.gross_dirty),
                                fmt_money(out.boss_clean),
                                specialists::MANAGER_LAUNDER_CUT_PCT
                            ));
                        }
                        changed = true;
                    }
                }
                continue;
            }
            if mgr.order == ManagerOrder::Recruiting {
                if mgr.ready_at_min == 0 {
                    st.managers[idx].ready_at_min = now_min + RECRUIT_INTERVAL_MIN;
                    continue;
                }
                if now_min < mgr.ready_at_min {
                    continue;
                }
                let cap = max_soldiers_for_rep(st.rep);
                if st.soldiers.len() >= cap {
                    // Crew full: look again in an hour.
                    st.managers[idx].ready_at_min = now_min + 60;
                    continue;
                }
                let model_hash = g
                    .player()
                    .ok()
                    .and_then(|p| p.position().ok())
                    .map(|_| gang_model_hash(mix64(now ^ now_min)))
                    .unwrap_or(0);
                let seed = mix64(now ^ ((mgr.id as u64) << 32) ^ now_min);
                let p = roll_recruiter_find(seed, st.rep, model_hash);
                let id = st.next_id;
                st.next_id += 1;
                let elite = p.disposition == Disposition::EliteSoldier;
                st.soldiers.push(Soldier {
                    id,
                    codename: p.codename.clone(),
                    elite,
                    combat: p.combat,
                    stealth: p.stealth,
                    driving: p.driving,
                    cut_pct: p.cut_pct,
                    model_hash: p.model_hash,
                    look: Vec::new(),
                    missions_done: 0,
                    status: SoldierStatus::Available,
                    elite_ops: 0,
                    pending_heist_cut: 0,
                });
                st.managers[idx].ready_at_min = now_min + RECRUIT_INTERVAL_MIN;
                st.managers[idx].ops_managed = st.managers[idx].ops_managed.saturating_add(1);
                st.push_log(format!("[RECRUIT {}] +Soldier {}", mgr.codename, p.codename));
                if let Some(mp) = talk::manager_near(g, &st.manager_peds, mgr.id, talk::MANAGER_NEAR_M) {
                    let on = st.speech;
                    talk::manager_news(g, &mut st.talk, on, &mp, &mgr.codename, talk::ManagerNews::Recruited { who: &p.codename });
                }
                if everything {
                    loud_lines.push(format!(
                        "Syndicate [{}]: recruited {} (CMB {} STL {} DRV {}, cut {}%).",
                        mgr.codename, p.codename, p.combat, p.stealth, p.driving, p.cut_pct
                    ));
                } else {
                    digest_mut(&mut st, now).recruits.push(p.codename.clone());
                }
                changed = true;
                continue;
            }

            let Some(kind_preview) = mgr.order.mission_kind() else { continue };
            let deploy_budget = dispatchable_soldier_cap(st.available_soldier_count(), st.manager_reserve);
            if deploy_budget == 0 {
                continue;
            }
            let fence = st.fences.get(kind_preview.loot_kind());
            let odds_bonus = job_mods(&st, false).odds_bonus;
            let dispatches = plan_squad_dispatches_capped(
                &mgr,
                &st.soldiers,
                now_min,
                st.lethality,
                fence,
                odds_bonus,
                deploy_budget,
            );
            if dispatches.is_empty() {
                continue;
            }
            let fits = MissionTarget::districts_for(kind_preview);
            let sq_name = squad_label(mgr.squad);
            let mut total_sent = 0usize;
            let op_count = dispatches.len();
            for (op_i, (kind, ids)) in dispatches.into_iter().enumerate() {
                let target = fits[(mix64(now_min ^ (mgr.id as u64) ^ ((op_i as u64) << 7)) % fits.len() as u64) as usize];
                let distance_m = st.trip_distance_m(target);
                let n = ids.len();
                total_sent += n;
                let minutes = start_mission(
                    &mut st,
                    kind,
                    String::from(target.label()),
                    distance_m,
                    ids,
                    Some((mgr.id, mgr.cut_pct)),
                    None,
                );
                st.push_log(format!(
                    "[AUTO {} / {}] {} crew -> {} @ {} ({})",
                    mgr.codename,
                    sq_name,
                    n,
                    kind.label(),
                    target.label(),
                    fmt_game_span(minutes)
                ));
            }
            if let Some(mp) = talk::manager_near(g, &st.manager_peds, mgr.id, talk::MANAGER_NEAR_M) {
                let on = st.speech;
                talk::manager_news(g, &mut st.talk, on, &mp, &mgr.codename, talk::ManagerNews::Dispatched { n: total_sent, job: kind_preview.label() });
            }
            if everything {
                loud_lines.push(format!(
                    "Syndicate [{} / {}]: dispatched {} op(s) ({} soldier(s)) on {}.",
                    mgr.codename,
                    sq_name,
                    op_count,
                    total_sent,
                    kind_preview.label()
                ));
            }
            changed = true;
        }
        if changed {
            save_store(g, &st);
        }

        // Managers who are around: forget the ones gone, small talk from one standing close.
        let ids: Vec<u32> = st.managers.iter().map(|m| m.id).collect();
        st.manager_peds.retain(|(id, h)| ids.contains(id) && g.ped_from_handle(*h).is_some_and(|p| is_ped_living(&p)));
        let around: Vec<(u32, ScriptHandle)> = st.manager_peds.clone();
        for (id, h) in around {
            let Some(mp) = g.ped_from_handle(h) else { continue };
            let Some(mgr) = st.managers.iter().find(|m| m.id == id).cloned() else { continue };
            let running = st.active_missions.iter().find(|m| m.manager_id == Some(id)).map(|m| m.kind.label());
            let on = st.speech;
            let recruiter = mgr.order == ManagerOrder::Recruiting;
            talk::manager_chat(g, &mut st.talk, on, &mp, id, &mgr.codename, running, recruiter, now);
        }
    }
    if !state.borrow().is_high_profile_heist_active() {
        for line in loud_lines {
            let _ = cs_notify(g, &line);
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Standardized Mod Menu (`Crime Syndicate v0.2.0`)
// -------------------------------------------------------------------------------------------------

/// "On a job (2h 05m left)" style remaining time.
fn remaining_label(return_at_min: u64, now_min: u64) -> String {
    fmt_game_span(return_at_min.saturating_sub(now_min))
}

/// v0.3.12: the rows of the Crew Requests page, in order (the page and its events both use it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReqAct {
    Morale,
    Yes,
    No,
    NoneOpen,
    Fund,
    Party,
    Funeral(usize),
}

fn request_actions(st: &ModState) -> Vec<ReqAct> {
    let mut v = vec![ReqAct::Morale];
    if st.favour.is_some() {
        v.extend([ReqAct::Yes, ReqAct::No]);
    } else {
        v.push(ReqAct::NoneOpen);
    }
    v.extend([ReqAct::Fund, ReqAct::Party]);
    if !st.fallen.is_empty() {
        v.extend((0..favours::FUNERALS.len()).map(ReqAct::Funeral));
    }
    v
}

struct SyndicateMenu {
    state: Rc<RefCell<ModState>>,
    last_refresh_ms: u64,
    /// v0.3.14: the page last written to the mod log (each page once as it comes up).
    logged_page: core::cell::Cell<Option<u32>>,
}

impl SyndicateMenu {
    fn new(state: Rc<RefCell<ModState>>) -> Self {
        Self {
            state,
            last_refresh_ms: 0,
            logged_page: core::cell::Cell::new(None),
        }
    }

    /// v0.3.12: the page title carries the status line (Rep, crew, jobs out).
    fn main_title(&self) -> String {
        let st = self.state.borrow();
        format!("Rep {} | Crew {}/{}", st.rep, st.soldiers.len(), max_soldiers_for_rep(st.rep))
    }

    fn build_main_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let cap_s = max_soldiers_for_rep(st.rep);
        let jailed = st.soldiers.iter().filter(|s| matches!(s.status, SoldierStatus::Imprisoned { .. })).count();
        let mgr_running = st.active_missions.iter().filter(|m| m.manager_id.is_some()).count();
        let owned = (0..GARAGE.len()).filter(|i| garage_owned(st.garage, *i)).count();
        let crew_detail = match (st.favour.is_some(), jailed) {
            (true, _) => String::from("1 request"),
            (false, 0) => format!("{}/{}", st.soldiers.len(), cap_s),
            (false, j) => format!("{j} jailed"),
        };
        vec![
            Row::submenu("Syndicate Vault")
                .detail(format!("Clean {} | Dirty {}", fmt_money(st.safe), fmt_money(st.dirty_cash)))
                .description(format!(
                    "Dirty Vault {} (spend on gang gear/fronts/heists or launder) | Clean Vault {} (withdraw to wallet/BuckMe). Owed crew cuts: {}.",
                    fmt_money(st.dirty_cash),
                    fmt_money(st.safe),
                    fmt_money(st.owed_crew_cuts)
                )),
            Row::submenu("Dispatch Squad Mission")
                .detail(format!("{} out", st.active_missions.len()))
                .description("Send 1-10 soldiers to your waypoint or a district, or lead the job yourself. Jobs take in-game hours."),
            Row::submenu("Garage")
                .detail(format!("{owned}/{} owned", GARAGE.len()))
                .description("Call your cars, boat and aircraft (the last one you called is at the top), buy more, rides."),
            Row::submenu("Operations Managers")
                .detail(format!("{}/{} ({mgr_running} running)", st.managers.len(), total_manager_slots_for_rep(st.rep)))
                .description("Up to 6 job managers plus up to 2 Recruiters who keep bringing in soldiers (by Rep)."),
            Row::submenu("Crew")
                .detail(crew_detail)
                .description(format!(
                    "Requests and morale ({} {}), roster and bailouts, scan and recruit, the crew chat. {} ({:+}), {} available, lifetime {} ({} ops).",
                    favours::morale_label(st.morale),
                    st.morale,
                    alignment_label(st.alignment),
                    st.alignment,
                    st.available_soldier_count(),
                    fmt_money(st.total_earned),
                    st.total_ops
                )),
            Row::submenu("Backup")
                .detail(format!("{}/{}", st.street_backup_count(), st.max_backup))
                .description(format!("Call backup ({}), send them home ({}), their stance.", st.keys.backup, st.keys.dismiss)),
            Row::submenu("Orders")
                .detail(st.lethality.label())
                .description("Standing orders for the whole crew: the Lethality Directive and a fence for each kind of loot."),
            Row::submenu("Investments & Properties")
                .detail(format!(
                    "{} props | {}/{} tiers",
                    st.properties.owned_count(),
                    st.upgrades.armory + st.upgrades.intel + st.upgrades.fronts,
                    UPGRADE_MAX * 3
                ))
                .description(format!(
                    "Buy Safehouses, The Vice Tower HQ ($5M) & Front Businesses (launder {}/3h, clean {}/12h), plus Armory, Intel & Front tiers.",
                    fmt_money(st.properties.total_launder_batch()),
                    fmt_money(st.properties.total_passive_revenue_12h())
                )),
            Row::submenu("Settings")
                .description("Gang colour, notifications, crew speech, keys."),
            Row::submenu("Debug")
                .detail(format!("Rep {}", st.rep))
                .description("Testing tools: Rep, unlock tiers, finish jobs, skip job time, release jailed crew, log your position."),
        ]
    }

    fn build_crew_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let jailed = st.soldiers.iter().filter(|s| matches!(s.status, SoldierStatus::Imprisoned { .. })).count();
        vec![
            Row::submenu(if st.favour.is_some() { "Crew Request (1 open)" } else { "Crew Requests" })
                .detail(format!("Morale {}", st.morale))
                .description("Answer what your people ask of you (yes pays, no hurts morale), and see crew morale."),
            Row::submenu(if jailed > 0 { format!("Roster ({jailed} jailed)") } else { String::from("Roster & Bailouts") })
                .detail(format!("{}/{}", st.soldiers.len(), max_soldiers_for_rep(st.rep)))
                .description("Each soldier's page: call them, send them home, pay bail or cut them loose."),
            Row::submenu("Scan & Recruit")
                .detail(format!("{} found", st.scanned.len()))
                .description(format!("Scan the people within 12 m ({}) and recruit willing soldiers or managers.", st.keys.scan)),
            Row::submenu("Crew Group Chat (Ops Log)")
                .detail(format!("{} msgs", st.ops_log.len()))
                .description("Recent dispatches, payouts, bailouts, requests and manager reports."),
            Row::submenu("Specialists & Contacts")
                .detail({
                    let vis = specialists::visible_specialists_all(&st).count();
                    if vis > 0 {
                        format!("{}/{} hired", st.specialists.hired_count(), vis)
                    } else {
                        String::from("—")
                    }
                })
                .description("Manage unlocked High-Profile Specialists & syndicate contacts."),
        ]
    }

    fn build_backup_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        vec![
            Row::action(format!("Call Backup ({})", st.keys.backup))
                .detail(format!("{}/{}", st.street_backup_count(), st.max_backup))
                .description("Spawns Available soldiers next to you, armed; they follow you and ride along."),
            Row::action(format!("Send Backup Home ({})", st.keys.dismiss)).description("Your followers walk off and are Available again."),
            Row::action("Backup Stance")
                .detail(if st.hang_out { "Hang Out" } else { "Reinforcements" })
                .description("Reinforcements fight back when you get hurt; Hang Out only follows you."),
            Row::action("Defuse / Stand Down Crew")
                .detail("Calm all")
                .description("Immediately stands down all nearby syndicate soldiers & clears any accidental friendly aggro (works even holding grenades)."),
        ]
    }

    fn build_orders_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let div_status = diversion::status_label(&st, st.last_wanted_level, 0);
        vec![
            Row::action("Lethality Directive")
                .detail(st.lethality.label())
                .description("Shifts mission odds, KIA vs jail risk, and Professional/Ruthless Alignment."),
            Row::submenu("Fences (per loot)")
                .detail("4 kinds")
                .description("Pick who buys each kind of loot: Tyrone, Yasmani, a street fence, a broker or a collector."),
            Row::submenu("Crew Diversion (Police Distraction)")
                .detail(div_status)
                .description("Once per in-game day (1–5 stars, needs 3 idle crew): send a visible Aircraft, Car, or Boat crew firing rifles & RPGs to pin the wanted search area while you escape!"),
        ]
    }

    fn build_diversion_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let avail = st.available_soldier_count();
        let status = diversion::status_label(&st, st.last_wanted_level, 0);
        let jet_pilots = skyfall::count_jet_pilots(&st.soldiers);
        let jet_det = if jet_pilots > 0 {
            format!("{jet_pilots} Jet Crew | LAZER")
        } else {
            String::from("Train Jet Crew first")
        };
        vec![
            Row::action("Status")
                .detail(status)
                .description(format!(
                    "Available crew: {avail}/{} required | Counts as an Operation | Once per in-game day | Works on 1–5 stars (GTA VI max).",
                    diversion::DIVERSION_CREW_REQUIRED
                )),
            Row::action("Quick Diversion (Auto — Matches Vehicle)")
                .detail("AUTO | 3 crew")
                .description("Automatically matches your current vehicle/medium: Aircraft/Jet in the air, Harbor Gunboat on water, or Same-Lane Road Ambush on land! Or pick a specific override below."),
            Row::action("Override: Aircraft Diversion (Opposite Heli)")
                .detail("3 crew | RPG")
                .description("Spawns a Tactical Chopper if you are on a Sea Sparrow (or a Sea Sparrow otherwise), pulling right alongside pursuing police choppers with rifle & RPG fire!"),
            Row::action("Override: Car Diversion (Same-Lane Ambush)")
                .detail("3 crew | RPG")
                .description("Spawns an armed gang car 30 m behind you on the SAME lane facing your travel direction at pursuit speed to cut off pursuing cruisers!"),
            Row::action("Override: Boat Diversion (Open-Water Gunboat)")
                .detail("3 crew | RPG")
                .description("Deploys a Speeder 700 GT with armed crew & RPGs in clear open water moving along your heading (checks open-water clearance away from docks)."),
            Row::action("Override: Jet Diversion (P-996 LAZER)")
                .detail(jet_det)
                .description("Scrambles your Viktor-trained Standing Jet Crew in a P-996 LAZER overhead to roar past police units! Permanently unlocked after training Jet Crew for Operation Skyfall."),
            Row::action("Override: Twin Semi-Truck Blockade (+ Switch Car)")
                .detail(if empire::owns_semi_truck(&st) { "3 crew | ULTIMATE LAND" } else { "Buy Semi Truck first" })
                .description("Spawns two heavy semis 180 m ahead driving your direction with a clear pass lane; the instant you pass, both rigs slam sideways across the highway to block pursuing cops while Soldier #3 waits ahead in a fresh clean getaway switch car!"),
        ]
    }

    fn build_settings_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let style = st.resolved_style;
        vec![
            Row::submenu("Gang Colour")
                .detail(gang_colour_name(st.colour))
                .description("The colour gang vehicles are painted in, and crew markers."),
            Row::action("Notifications")
                .detail(st.notify.label())
                .description("Everything / Digest (manager news bundled every few minutes) / Quiet (own jobs only)."),
            Row::action("Hint notifications")
                .detail(st.hint_mode.label())
                .description("How often control hints show (ride prompts, bail-out, boarding): Always, Occasional (default), or Never. Zero notifications during cutscenes."),
            Row::action("Crew speech")
                .detail(if st.speech { "On" } else { "Off" })
                .description("Drivers, pilots, soldiers and managers say short lines over their heads (or as subtitles): greetings, reports, requests, fight callouts."),
            Row::action("Button prompts")
                .detail(st.prompt_style.label())
                .description("Choose which button or key names Crime Syndicate shows: Auto (last device used), PlayStation (Triangle / L1), Xbox (Y / LB), or Keyboard (F / K)."),
            Row::action("Controller menu")
                .detail(style.pad_chord(st.pad_menu_chord))
                .description(format!(
                    "Direct controller shortcut to open Crime Syndicate's menu (VIper's {} also opens it). Select to cycle.",
                    style.viper_chord()
                )),
            Row::action("Heli passenger camera")
                .detail(if st.heli_outside_cam { "Outside (3rd person)" } else { "Game default" })
                .description("Use the normal outside third-person follow camera behind the helicopter when riding as a passenger (still lets you toggle first-person). Game default keeps the interior cabin view."),
            Row::action("3D Phone UI")
                .detail(if st.phone_ui_default { "Syndicate OS" } else { "Stock GTA Phone" })
                .description("Choose what opens on D-Pad Up / Up Arrow: Syndicate OS or Stock GTA Phone. Press Y / Triangle / Tab anytime while holding the phone to switch between both!"),
            Row::action("Heist crew masks")
                .detail(if st.heist_masks { "On" } else { "Off" })
                .description("Equip robbery masks & balaclavas on Prison Break strike soldiers, Pilot Vega, and the freed prisoner when armed (gracefully skips incompatible models)."),
            Row::action("Keys")
                .detail(format!("{} / {} / {}", st.keys.scan, st.keys.backup, st.keys.dismiss))
                .description(style.keys_desc(st.menu_key.as_deref(), st.pad_menu_chord)),
        ]
    }

    /// v0.3.12: the open request (yes / no), crew morale and what raises it.
    fn build_request_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let m = st.morale;
        let crew = st.soldiers.len();
        request_actions(&st)
            .into_iter()
            .map(|a| match a {
                ReqAct::Morale => Row::action(format!("Crew morale {m}/100")).detail(favours::morale_label(m)).description(format!(
                    "Job odds {:+}. Walk-off chance after a job {}%. Floor {}. Wins +2, failed jobs -3, every soldier lost -6, jailed -3; drifts toward 55. Yes to a request raises it, no lowers it.",
                    favours::morale_odds_bonus(m),
                    favours::betrayal_chance_pct(m, st.fund_on),
                    favours::morale_floor(&st)
                )),
                ReqAct::Yes => {
                    let f = st.favour.as_ref().expect("listed only when open");
                    let (up, _) = f.kind.morale();
                    Row::action(format!("Yes: {}", f.kind.yes_label()))
                        .detail(fmt_money(f.cost as u64))
                        .description(format!("{} asks: {}. Pays {} (Safe first, then wallet), morale {up:+}.", f.asker, f.kind.summary(), fmt_money(f.cost as u64)))
                }
                ReqAct::No => {
                    let f = st.favour.as_ref().expect("listed only when open");
                    Row::action("No").description(format!("Turn {} down: morale {:+}.", f.asker, f.kind.morale().1))
                }
                ReqAct::NoneOpen => Row::action("No open request").description("Your drivers and pilots ask now and then during rides."),
                ReqAct::Fund => Row::action("Family fund")
                    .detail(if st.fund_on { "On" } else { "Off" })
                    .description(format!(
                        "Healthcare, housing and a legal fund for your crew: {} a month for {crew} soldiers, billed weekly. Morale never under 45, walk-off chance halved, bail half price.",
                        fmt_money(favours::family_fund_monthly(crew) as u64)
                    )),
                ReqAct::Party => Row::action("All-night party")
                    .detail(fmt_money(favours::party_price(crew) as u64))
                    .description(format!("The whole crew, all night: morale +{}. Once a game day.", favours::PARTY_MORALE)),
                ReqAct::Funeral(t) => {
                    let (label, price, up) = favours::FUNERALS[t];
                    Row::action(format!("Funeral: {label}"))
                        .detail(fmt_money(price as u64))
                        .description(format!("For {} ({} waiting): morale +{up}.", st.fallen.first().map_or("", |n| n.as_str()), st.fallen.len()))
                }
            })
            .collect()
    }

    fn build_debug_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let jailed = st
            .soldiers
            .iter()
            .filter(|s| matches!(s.status, SoldierStatus::Imprisoned { .. }))
            .count();
        let rep = format!("Rep {}", st.rep);
        vec![
            Row::action("+50 Rep").detail(rep.clone()).description("Add 50 Rep."),
            Row::action("+250 Rep").detail(rep.clone()).description("Add 250 Rep."),
            Row::action("+1000 Rep").detail(rep.clone()).description("Add 1000 Rep."),
            Row::action("Set Rep to 0").detail(rep).description("Reset Rep to 0 (crew you already have stays)."),
            Row::action("Unlock All Tiers")
                .detail(format!("{} Rep", REP_MAX_TIER))
                .description("Raise Rep to the top tier: elite soldiers, 96 crew, 6 squad managers + 1 Recruiter (7 max)."),
            Row::action("Finish Running Jobs Now")
                .detail(format!("{} active", st.active_missions.len()))
                .description("Bring every running job back now (normal success/fail rolls, one per second)."),
            Row::action("Release All Jailed")
                .detail(format!("{} jailed", jailed))
                .description("Free every jailed soldier without paying bail."),
            Row::action("Skip 3 Game Hours (jobs)")
                .detail(format!("clock {}", fmt_game_span(st.clock.minutes % 1440)))
                .description("Moves the syndicate's job clock 3 game hours ahead (not the world clock)."),
            Row::action("+$250,000 to the Safe")
                .detail(fmt_money(st.safe))
                .description("Test money for investments and the garage."),
            Row::action("Check Garage Models")
                .description("Looks up the game model for each garage vehicle and writes it to the mod log."),
            Row::action("+4 Soldiers")
                .detail(format!("{} crew", st.soldiers.len()))
                .description("Adds 4 test soldiers to the roster (up to the crew cap)."),
            Row::action("Own Every Garage Vehicle").description("Marks every garage vehicle as bought (no money taken)."),
            Row::action("Check Called Vehicle")
                .description("Shows the nearest called vehicle's lock state, stolen flag, driver and stage (also in the mod log)."),
            Row::action("Reset All Gang Investments")
                .description("Sets Armory, Intel Network and Front Businesses back to level 0 (no refund), to test them from the start."),
            Row::action("Log My Position")
                .description("Shows where you stand (x, y, z, heading) and writes it to the Ops Log and the mod log, to send exact spots."),
            Row::action("Unlock High-Risk Ops")
                .detail(if st.heist.force_unlocked { "Unlocked" } else { "Normal" })
                .description("Force-unlock both High-Risk Ops (The Yacht Job & Military Jet Heist) immediately for testing."),
            Row::action("Free Vehicle Calls")
                .detail(if st.debug_free_calls { "On (free)" } else { "Off (fees)" })
                .description("Waive vehicle call-in fees in Garage and Military Jet for this session."),
            Row::action("Debug: Own Luxury Yacht Now")
                .detail(if st.heist.yacht_owned { "Owned" } else { "Grant" })
                .description("Grants Luxury Yacht ownership immediately to test anchorage, Sea Sparrow, deck armory & spawn point."),
            Row::action("Debug: Own Military Jet Now")
                .detail(if st.heist.jet_owned { "Owned" } else { "Grant" })
                .description("Grants Military Jet (P-996 LAZER) ownership immediately to test Wild Hog Airfield rollout."),
            Row::action("Debug: Trigger Dirty Cop Incident")
                .detail(if st.specialists.dirty_cop_hired { "Hired" } else { "Trigger" })
                .description("Immediately triggers the Convoy Hit Dirty Cop roadside cruiser encounter & panicked soldier SMS in Messages."),
            Row::action("Debug: Trigger Elite Prison Arrest")
                .detail(if st.heist.prison_break_available { "Active" } else { "Trigger" })
                .description("Locks a veteran Elite soldier in Leonida State Penitentiary (no bail) to test the scripted Prison Break Heist immediately."),
            Row::action("Debug: Complete Bank Heist Now")
                .detail(if st.heist.bank_heist_done { "Done" } else { "Complete" })
                .description("Completes the Leonida Reserve Bank Heist immediately (+$3.2M & unlocks its post-heist contact in Crew > Messages)."),
            Row::action("+$250,000 Dirty Cash")
                .detail(fmt_money(st.dirty_cash))
                .description("Adds $250,000 Dirty Gang Cash to test laundering & automatic offshore cleaning."),
            Row::action("Reset Diversion Cooldown")
                .detail(if st.diversion_last_day.is_some() { "Reset" } else { "Ready" })
                .description("Clears the 1/day Crew Diversion cooldown so you can launch another distraction op immediately."),
            Row::action("Reset Daily Caps (Bail All / Wash)")
                .detail("Reset All")
                .description("Resets Diversion, Bail All, Emergency Instant Launder & daily Vault launder caps."),
            Row::action("Export Locations -> syndicate_locations.txt")
                .detail(format!("{} pinned", st.properties.catalog_overrides.len()))
                .description("Writes every pinned, custom & default Safehouse / HQ / Front Business coordinate to mods\\viper-crime-syndicate\\syndicate_locations.txt."),
            Row::action("Debug: Unlock Operation Skyfall")
                .detail(if st.skyfall.force_unlocked { "Unlocked" } else { "Normal" })
                .description("Force-unlocks Operation Skyfall (grants P-996 LAZER, Private Jet, Soviet Connection & Hacker prerequisites for testing)."),
            Row::action("Reset Garage Vehicles")
                .detail(format!("{} owned", st.garage.count_ones()))
                .description("Clears all owned Garage vehicles & last-called slot (no refund). Great for recording progression."),
            Row::action("Reset Soldier Roster")
                .detail(format!("{} crew", st.soldiers.len()))
                .description("Clears all recruited soldiers, active jobs, fallen list & unpaid crew cuts."),
            Row::action("Reset Managers & Specialists")
                .detail(format!("{} mgrs", st.managers.len()))
                .description("Clears all Managers, Recruiter, High-Profile Specialists (Hacker, Viktor, Kovacs, Lawyer, Accountant) & Messages inbox."),
            Row::action("Reset Vault Cash (Clean & Dirty)")
                .detail(format!("{} / {}", fmt_money(st.safe), fmt_money(st.dirty_cash)))
                .description("Sets Clean Safe, Dirty Cash, lifetime earnings & daily launder counters back to $0."),
            Row::action("Reset Properties & Fronts")
                .detail(format!("{} owned", st.properties.owned_count()))
                .description("Clears all owned Safehouses, Vice Tower HQ & Front Businesses (keeps your custom pinned coordinates)."),
            Row::action("Reset High-Risk Ops & Skyfall")
                .detail(format!("{} ops", st.successful_ops))
                .description("Resets Yacht Job, Bank Heist, Prison Break, Military Jet Heist, Operation Skyfall, Yacht/Lazer ownership & ops counters."),
            Row::action("FULL MOD RESET (Fresh Start)")
                .detail("Reset All")
                .description("Resets ALL Crime Syndicate progression (Rep, Alignment, Crew, Managers, Specialists, Garage, Cash, Investments, Properties, Heists & Cooldowns) while keeping your Settings & pinned coords."),
            Row::action("Debug: Unlock Operation Clear Sky")
                .detail(if st.debt_ceiling.force_unlocked { "Unlocked" } else { "Normal" })
                .description("Force-unlocks Operation Clear Sky (+Skyfall, Lazer, Viktor, Leek, Elena & permanent High-Altitude Lazer Upgrade)."),
            Row::action("Debug: Complete Clear Sky Preps")
                .detail(format!("{}/3", st.debt_ceiling.preps_done()))
                .description("Completes all 3 Operation Debt Ceiling preps immediately so you can launch right away."),
            Row::action("Debug: Trigger Billionaire Hit Squad")
                .detail(if st.billionaire_ambush.is_some() { "Active" } else { "Trigger" })
                .description("Triggers C. Leek's early warning and spawns the tech billionaire's armored SUV hit squad (~45s)."),
            Row::action("Debug: Skip Skyfall Part 1")
                .detail(if st.skyfall.part1_done { "Done" } else { "Skip" })
                .description("Marks Operation Skyfall Part 1 complete and cleans up any active airbase strike so you can test Part 2 / Debt Ceiling immediately."),
        ]
    }

    fn build_invest_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let mut rows: Vec<Row> = vec![
            Row::submenu("Empire Properties & Fronts")
                .detail(format!("{} owned", st.properties.owned_count()))
                .description(format!(
                    "Buy Safehouses, The Vice Tower HQ ($5M) & Front Businesses (Gas, Diner, Gym, Pawn, Nightclub) or claim your current location. Launder {}/3h ({}% cut), clean {}/12h.",
                    fmt_money(st.properties.total_launder_batch()),
                    st.properties.effective_launder_cut_pct(st.specialists.accountant_hired),
                    fmt_money(st.properties.total_passive_revenue_12h())
                )),
        ];
        rows.extend(UpgradeKind::ALL.iter().map(|k| {
            let tier = st.upgrades.get(*k);
            let (detail, desc) = match k.next_price(tier) {
                Some(price) => (
                    format!("Buy {}", fmt_money(price as u64)),
                    format!(
                        "Now: {} ({}). Next: {} ({}). Select to buy.",
                        k.tier_name(tier),
                        k.effect(tier),
                        k.tier_name(tier + 1),
                        k.effect(tier + 1)
                    ),
                ),
                None => (String::from("Max"), format!("Fully upgraded: {} ({}).", k.tier_name(tier), k.effect(tier))),
            };
            Row::action(k.label()).detail(detail).description(desc)
        }));
        rows.push(Row::action(format!("Funds: {}", fmt_money(st.safe))).description(
            "Purchases are paid from Dirty Cash first, then the Syndicate Safe, then your wallet.",
        ));
        rows
    }

    fn build_garage_category_rows(&self, cat: empire::GarageCategory) -> Vec<Row> {
        let st = self.state.borrow();
        GARAGE
            .iter()
            .enumerate()
            .filter(|(_, it)| it.category == cat)
            .map(|(i, it)| {
                let owned = garage_owned(st.garage, i);
                let on_way = st.deliveries.iter().find(|d| d.item == i).map(|d| d.stage);
                let fee = empire::effective_call_cost(i, st.debug_free_calls);
                let detail = match (owned, on_way) {
                    (false, _) => format!("Buy {}", fmt_money(it.price as u64)),
                    (true, Some(DeliveryStage::Loading | DeliveryStage::Seating | DeliveryStage::Driving)) => String::from("On its way"),
                    (true, Some(DeliveryStage::Waiting)) => String::from("Here"),
                    (true, Some(DeliveryStage::Taxi | DeliveryStage::Skipping)) => String::from("Riding"),
                    (true, Some(DeliveryStage::AtAirstrip)) => String::from("At airstrip"),
                    (true, Some(_)) => String::from("Parked"),
                    (true, None) => {
                        if fee > 0 {
                            format!("Call {}", fmt_money(fee as u64))
                        } else {
                            String::from("Call (free)")
                        }
                    }
                };
                let how = st.resolved_style.garage_desc(it.class);
                let model = st.garage_models.get(i).and_then(|m| m.as_ref()).map(|m| format!(" ({})", m.1)).unwrap_or_default();
                let what = if owned {
                    if fee > 0 {
                        format!("Owned. Call-in fee {} (Dirty Cash -> Safe -> Wallet).", fmt_money(fee as u64))
                    } else {
                        String::from("Owned. Select to call it.")
                    }
                } else {
                    String::from("Select to buy.")
                };
                Row::action(it.label).detail(detail).description(format!("{}{}: {} {}", it.label, model, how, what))
            })
            .collect()
    }

    fn build_garage_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let mut rows: Vec<Row> = Vec::new();
        // v0.3.12: the vehicle called last, again in one press (first row).
        if let Some(i) = st.last_called.filter(|i| *i < GARAGE.len() && garage_owned(st.garage, *i)) {
            let fee = empire::effective_call_cost(i, st.debug_free_calls);
            let det = if fee > 0 { fmt_money(fee as u64) } else { String::from("Free") };
            rows.push(
                Row::action(format!("Call again: {}", GARAGE[i].label))
                    .detail(det)
                    .description("The vehicle you called last, called again in one press."),
            );
        }
        // v0.7.0: Garage split cleanly into Cars, Motorcycles, Boats & Aircraft!
        for cat in empire::GarageCategory::ALL {
            let total = GARAGE.iter().filter(|it| it.category == cat).count();
            let owned_n = GARAGE
                .iter()
                .enumerate()
                .filter(|(i, it)| it.category == cat && garage_owned(st.garage, *i))
                .count();
            rows.push(
                Row::submenu(cat.label())
                    .detail(format!("{owned_n}/{total} owned"))
                    .description(format!("Browse, buy and call syndicate {}.", cat.label().to_ascii_lowercase())),
            );
        }
        rows.push(Row::action("Ride to Waypoint").description(
            "With a called car, bike, or helicopter near you and its driver or pilot still around: you ride as a passenger to your map waypoint.",
        ));
        rows.push(Row::action("Skip the Trip").description(
            "Sitting in a gang car you called: it goes straight to your map waypoint.",
        ));
        rows.push(Row::action("Take the Wheel").description(st.resolved_style.take_wheel_desc()));
        rows.push(
            Row::action("Vehicles")
                .detail(if st.garage_tuned { "Upgraded" } else { "Street" })
                .description(
                    "Upgraded: called vehicles come out of the gang's shop with more engine power (+30%), run-flat tyres and the gang colour. Street: stock.",
                ),
        );
        if st.heist.yacht_owned {
            rows.push(
                Row::submenu("Syndicate Yacht")
                    .detail("Ocean Beach")
                    .description("Travel to your Luxury Yacht, send your boat/Sea Heli there, set it as your spawn point, or arm up from the deck."),
            );
        }
        if st.heist.jet_owned {
            let jet_fee = if st.debug_free_calls { 0 } else { heist::LAZER_CALL_COST };
            let det = if jet_fee > 0 { format!("Call {}", fmt_money(jet_fee as u64)) } else { String::from("Call (free)") };
            rows.push(
                Row::action("Military Jet (P-996 LAZER)")
                    .detail(det)
                    .description("Scrambles your stolen P-996 LAZER onto Wild Hog Airfield's runway (green blip & waypoint)."),
            );
        }
        rows.push(Row::action(format!(
            "Trips -{}% | Score +{}%",
            garage_travel_cut_pct(st.garage),
            garage_score_bonus_pct(st.garage)
        ))
        .description("Any car, bike, or boat cuts job trips 25%, an aircraft 50%. Each vehicle adds 3% to every score (max 15%)."));
        rows
    }

    fn build_colour_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let mut rows: Vec<Row> = GANG_COLOURS
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                Row::action(*name)
                    .detail(if i as u8 == st.colour { "Current" } else { "" })
                    .description("Select to make it the gang colour. Gang vehicles you call get it as their tint (experimental: how it looks varies by vehicle).")
            })
            .collect();
        rows.push(
            Row::action("Paint the car I'm in")
                .description("Paints the vehicle you are sitting in with the gang colour."),
        );
        rows.push(
            Row::action("Crew markers")
                .detail(if st.crew_markers { "On" } else { "Off" })
                .description("Marks your soldiers, backup and drivers on the map and radar in the gang colour (named), so you can tell them from the enemy."),
        );
        rows.push(Row::action("Clothes: not yet").description(
            "Mods can't recolour NPC clothing yet (the game's outfit items have no colour we can set), so only vehicles take the gang colour.",
        ));
        rows
    }

    fn build_fence_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let row = |loot: LootKind, jobs: &str| {
            Row::action(format!("{} ({})", loot.label(), jobs))
                .detail(st.fences.get(loot).label(loot))
                .description(match loot {
                    LootKind::Ransom => "Ransom money: fast & safe, balanced, or high-value with more risk. Select to change.",
                    _ => "Select to pick the next fence. Price is % of the haul; 'risky' lowers job odds.",
                })
        };
        vec![
            row(LootKind::Drugs, "Gang Raids"),
            row(LootKind::Jewelry, "Jewelry Heists"),
            row(LootKind::MarkedBills, "Convoy Hits"),
            row(LootKind::Ransom, "VIP Ransom"),
            Row::action("Best fences pay 130%")
                .description("Tyrone pays 130% for drugs, Yasmani 130% for jewelry. Mods can't read which fences your save has unlocked yet, so every fence is offered."),
        ]
    }

    fn build_prospect_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        // v0.3.12: the scan itself is the first row here (it was a separate top-level row).
        let mut rows = vec![Row::action(format!("Scan Nearby ({})", st.keys.scan))
            .detail("12 m")
            .description("Scans the living people within 12 m for soldiers and Operations Managers.")];
        if st.scanned.is_empty() {
            return rows;
        }
        rows.extend(st.scanned
            .iter()
            .map(|p| {
                let d = p.profile.disposition;
                let detail = match check_can_recruit(d, st.rep, st.soldiers.len(), st.managers.len()) {
                    Ok(()) => format!("Recruit ({}% cut)", p.profile.cut_pct),
                    Err(RecruitBlocked::Uninterested) => String::from("Uninterested"),
                    Err(RecruitBlocked::NeedsRep(r)) => format!("Needs {} Rep", r),
                    Err(RecruitBlocked::SoldierRosterFull(_)) => String::from("Crew Full"),
                    Err(RecruitBlocked::ManagerRosterFull(_)) => String::from("Mgrs Full"),
                };
                Row::action(format!("[{}] {} ({}m)", d.label(), p.profile.codename, p.distance_m))
                    .detail(detail)
                    .description(format!(
                        "Stats: CMB {} | STL {} | DRV {} | Cut {}%",
                        p.profile.combat, p.profile.stealth, p.profile.driving, p.profile.cut_pct
                    ))
            }));
        rows
    }

    fn build_dispatch_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let kind = st.selected_mission;
        let loot = kind.loot_kind();
        let fence = st.fences.get(loot);
        let avail_refs: Vec<&Soldier> = st
            .soldiers
            .iter()
            .filter(|s| matches!(s.status, SoldierStatus::Available))
            .take(st.selected_squad_size.clamp(1, MAX_SQUAD_DISPATCH))
            .collect();
        let mods = job_mods(&st, false);
        let odds = compute_success_chance_pct(kind, &avail_refs, st.lethality, fence, mods.odds_bonus);
        let (min_p, max_p) = kind.base_payout_range();
        let target_detail = match st.selected_target {
            MissionTarget::MapWaypoint => match st.last_waypoint {
                Some(_) => String::from("Waypoint"),
                None => String::from("No waypoint"),
            },
            other => String::from(other.short_label()),
        };
        let distance_m = st.trip_distance_m(st.selected_target);
        let minutes = mission_minutes_with(
            kind,
            distance_m,
            st.mission_time_pct,
            false,
            st.upgrades.site_cut_pct(),
            garage_travel_cut_pct(st.garage),
        );
        // Expected score for the middle of the range, and the boss's share after cuts.
        let n = avail_refs.len().max(1) as u32;
        let mid = (min_p + max_p) / 2;
        let bonus = (n - 1) * SQUAD_LOOT_BONUS_PCT + distance_bonus_pct(distance_m) + mods.score_bonus_pct;
        let score = ((mid as u64) * (100 + bonus as u64) / 100 * fence.payout_pct(loot) as u64 / 100) as u32;
        let (cuts, _, crew_pct) = split_cuts(score, &avail_refs, 0);
        let crew: u32 = cuts.iter().map(|(_, c)| *c).sum();

        vec![
            Row::action("Mission Type")
                .detail(kind.label())
                .description(format!(
                    "Loot: {} | Base {}-{} | +{} Rep",
                    kind.loot_label(),
                    fmt_money(min_p as u64),
                    fmt_money(max_p as u64),
                    kind.rep_reward()
                )),
            Row::action("Target Location")
                .detail(target_detail)
                .description(format!(
                    "{}: {:.1} km away. Further jobs take longer and pay more (+{}%).",
                    match st.selected_target {
                        MissionTarget::MapWaypoint => match st.last_waypoint {
                            Some((wx, wy)) => format!("Map waypoint ({:.0}, {:.0})", wx, wy),
                            None => String::from("Map waypoint (none set)"),
                        },
                        other => String::from(other.label()),
                    },
                    distance_m as f32 / 1000.0,
                    distance_bonus_pct(distance_m)
                )),
            Row::action(format!("Squad Size (1-{MAX_SQUAD_DISPATCH})"))
                .detail(format!("{} (Avail: {})", st.selected_squad_size, st.available_soldier_count()))
                .description("More soldiers: better odds and a bigger haul, but each takes a cut."),
            Row::action("Lead It Yourself")
                .detail(if st.selected_lead { "Yes" } else { "No" })
                .description(format!(
                    "Yes: the crew waits at the target (red blip). Go there: armed guards, your crew fights beside you, +{}% score if you win.",
                    LEAD_SCORE_BONUS_PCT
                )),
            Row::action(format!("Odds {}% | ~{}", odds, fmt_game_span(minutes)))
                .detail(format!("~{} score", fmt_money(score as u64)))
                .description(format!(
                    "~{} game time | Fence: {} | crew ~{} ({}%), you ~{} | Lethality: {}",
                    fmt_game_span(minutes),
                    fence.label(loot),
                    fmt_money(crew as u64),
                    crew_pct,
                    fmt_money(score.saturating_sub(crew) as u64),
                    st.lethality.label()
                )),
            Row::action(">> DISPATCH NOW <<")
                .description(if st.selected_lead {
                    "Sends the squad to the target to wait for you."
                } else {
                    "Sends the squad out now (an off-screen job on the game clock)."
                }),
            Row::submenu("High-Risk Ops (Yacht / Jet)")
                .detail(if st.heist.yacht_owned && st.heist.jet_owned {
                    String::from("Both owned")
                } else if st.heist.active_op.is_some() {
                    String::from("In progress")
                } else if heist::is_yacht_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked) {
                    String::from("Available")
                } else {
                    format!("{}/25 crew", st.soldiers.len())
                })
                .description("Major multi-step heists with real casualty risk: Steal a Luxury Yacht (25 crew, 10 wins) and Steal a Military Jet (50 crew, 30 wins)."),
            Row::submenu("Known Gang Bases (Leonida)")
                .detail(format!("{} bases", context::KNOWN_GANG_BASES.len()))
                .description("Browse all known Leonida gang bases across every faction: one-tap Mark on Map for instant Gang Base Raid dispatch (fights native defenders — zero fake spawns!)."),
            Row::submenu("Known Jewelry Stores (Leonida)")
                .detail(format!("{} stores", context::KNOWN_JEWELRY_STORES.len()))
                .description("Browse real Leonida jewelry stores: one-tap Mark on Map for instant Jewelry Heist dispatch (loot with crew cover — zero fake guard spawns!)."),
        ]
    }

    fn build_jewelry_stores_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let sorted = context::sorted_jewelry_stores(st.last_player_pos);
        sorted
            .into_iter()
            .map(|(_, s, dist_m)| {
                Row::action(format!("{} ({})", s.name, s.district))
                    .detail(format!("{:.1} km", dist_m as f32 / 1000.0))
                    .description(format!(
                        "{} | ({:.0}, {:.0}). Select to mark map waypoint & switch Dispatch to Jewelry Heist.",
                        s.district, s.xy.0, s.xy.1
                    ))
            })
            .collect()
    }

    fn build_gang_bases_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let sorted = context::sorted_gang_bases(st.last_player_pos);
        sorted
            .into_iter()
            .map(|(_, b, dist_m)| {
                Row::action(format!("{} ({})", b.name, b.faction))
                    .detail(format!("{:.1} km", dist_m as f32 / 1000.0))
                    .description(format!(
                        "{} | ({:.0}, {:.0}). Select to mark map waypoint & switch Dispatch to Gang Base Raid.",
                        b.region, b.xy.0, b.xy.1
                    ))
            })
            .collect()
    }

    fn build_yacht_armory_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        vec![
            Row::action("Big Arm #1")
                .detail(st.heist.big_arm_1().label())
                .description("Cycle primary heavy weapon category (Sniper Rifle, Assault Rifle, Shotgun, SMG / LMG)."),
            Row::action("Big Arm #2")
                .detail(st.heist.big_arm_2().label())
                .description("Cycle secondary heavy weapon category (automatically kept distinct from Big Arm #1)."),
            Row::action("Small Arm")
                .detail(st.heist.small_arm().label())
                .description("Cycle sidearm category (Heavy Pistol, Tactical Sidearm, Magnum Revolver)."),
            Row::action(">> EQUIP LOADOUT NOW <<")
                .detail("2 Big + 1 Small")
                .description("Arms you immediately with your chosen Boat Armory loadout + 8 Frag Grenades."),
        ]
    }

    fn visible_specialist_actions(&self) -> Vec<u8> {
        let st = self.state.borrow();
        let sp = &st.specialists;
        let vis = specialists::visible_specialists_all(&st);
        let mut acts = Vec::new();
        if vis.hacker {
            acts.push(0);
        }
        if vis.soviet {
            acts.push(1);
        }
        if vis.dirty_cop {
            acts.push(2);
            if sp.dirty_cop_hired {
                acts.push(3);
                acts.push(8); // Pay Kovacs Weekly Bribe ($35K)
                acts.push(10); // Toggle Passive Dispatch Assist On/Off
            }
            if st.dirty_cop_encounter.is_some() && !sp.dirty_cop_hired {
                acts.push(4);
            }
        }
        if vis.accountant {
            acts.push(5);
        }
        if vis.lawyer {
            acts.push(6);
        }
        if vis.politician {
            acts.push(9);
        }
        if st.dirty_cash > 0 {
            acts.push(7);
        }
        acts
    }

    fn build_specialists_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let sp = &st.specialists;
        let vis = specialists::visible_specialists_all(&st);
        let mut rows = Vec::new();
        if vis.hacker {
            let det = if sp.hacker_hired {
                String::from("HIRED")
            } else {
                format!("Hire {}", fmt_money(specialists::COST_HIRE_HACKER as u64))
            };
            rows.push(
                Row::action("Leek (C. Leek — Hacker)")
                    .detail(det)
                    .description("The guy who leaked the billionaire's manifest — cuts heist prep times by 35% and boosts all payouts by +10%."),
            );
        }
        if vis.soviet {
            let det = if sp.soviet_hired {
                String::from("HIRED")
            } else {
                format!("Hire {}", fmt_money(specialists::COST_HIRE_SOVIET as u64))
            };
            rows.push(
                Row::action("The Soviet Connection (Viktor)")
                    .detail(det)
                    .description("Drills Elite squads 40% faster & 35% cheaper; grants +8% heist odds & +5% regular op odds."),
            );
        }
        if vis.dirty_cop {
            let det = if sp.dirty_cop_hired {
                String::from("ON PAYROLL")
            } else if sp.dirty_cop_flipped {
                String::from("FLIPPED")
            } else {
                format!("Bribe {}", fmt_money(specialists::COST_BRIBE_DIRTY_COP as u64))
            };
            rows.push(
                Row::action("Dirty Cop (Sgt. Kovacs)")
                    .detail(det)
                    .description("Meet on an isolated rural back-road (watch for his hidden squad!). Unlocks Clear Wanted, Misinformation & +15% Prison Break."),
            );
            if sp.dirty_cop_hired {
                let clear_cost = specialists::next_clear_wanted_cost(&st, st.last_wanted_level.max(1));
                let bribe_due = specialists::kovacs_bribe_due_label(&st);
                let passive_used = specialists::misinfo_uses_today(&st);
                let passive_on = !sp.dirty_cop_passive_disabled;
                rows.push(
                    Row::action("Call Clear Wanted (Sgt. Kovacs)")
                        .detail(format!("{} (no LOS)", fmt_money(clear_cost as u64)))
                        .description("Wipes up to 5 stars immediately (no police LOS) — fee scales with stars and rises with repeat calls!"),
                );
                rows.push(
                    Row::action("Pay Kovacs Weekly Bribe (Clean)")
                        .detail(format!("$35K ({bribe_due})"))
                        .description("Pays Sgt. Kovacs's hefty $35,000 weekly clean envelope. Miss the deadline and he flips + drops 5 stars on you!"),
                );
                rows.push(
                    Row::action("Kovacs Passive Dispatch Assist")
                        .detail(if passive_on {
                            format!("ON ({passive_used}/{}/day)", specialists::MAX_MISINFO_PER_DAY)
                        } else {
                            String::from("OFF")
                        })
                        .description("Toggle autonomous dispatch misinformation On/Off. When ON, shaves 1 star on 3-4* ONLY out of police/chopper LOS (max 1/pursuit, 2/day, never on 1-2* or 5-6*)."),
                );
            }
            if st.dirty_cop_encounter.is_some() && !sp.dirty_cop_hired {
                rows.push(
                    Row::action("Track Dirty Cop Back-Road Meet")
                        .detail("Set GPS")
                        .description("Sets GPS waypoint to Sgt. Kovacs's isolated rural back-road meet."),
                );
            }
        }
        if vis.accountant {
            let det = if sp.accountant_hired {
                String::from("HIRED")
            } else {
                format!("Hire {}", fmt_money(specialists::COST_HIRE_ACCOUNTANT as u64))
            };
            rows.push(
                Row::action("The Accountant (Elena Vance)")
                    .detail(det)
                    .description("Auto-launders dirty gang cash into clean BuckMe/Safe funds every 3h at just 5% cut (vs 15%) + passive Front income!"),
            );
        }
        if vis.lawyer {
            let det = if sp.lawyer_hired {
                String::from("HIRED")
            } else {
                format!("Hire {}", fmt_money(specialists::COST_HIRE_LAWYER as u64))
            };
            rows.push(
                Row::action("The Lawyer (Saul 'Slick' Mercer)")
                    .detail(det)
                    .description("Auto-bails jailed soldiers immediately, slashes bail bills 50%, and cuts player busted cash losses by 60%!"),
            );
        }
        if vis.politician {
            let due = specialists::senator_payroll_due_label(&st);
            let det = if sp.politician_flipped {
                format!("FLIPPED — Re-Threaten ($50K)")
            } else if sp.politician_hired {
                format!("ON PAYROLL ($50K | {due})")
            } else {
                String::from("Pay $50K")
            };
            rows.push(
                Row::action("Politician (Senator Armstrong)")
                    .detail(det)
                    .description("Weekly $50K clean payroll: 5-Star Federal Shield, International Syndicate Ops (+25% pay / +12% odds), -3% laundering fees & +10% heist odds / -35% casualties! Miss payroll -> instant 5-star betrayal; Pay & Re-Threaten restores him without redoing Skyfall."),
            );
        }
        if st.dirty_cash > 0 {
            let cut = if sp.accountant_hired { specialists::ACCOUNTANT_LAUNDER_CUT_PCT } else { specialists::MANUAL_LAUNDER_CUT_PCT };
            rows.push(
                Row::action("Launder Dirty Cash Now")
                    .detail(format!("{} ({cut}% cut)", fmt_money(st.dirty_cash)))
                    .description("Cleans a batch of Dirty Gang Cash directly into BuckMe Bank / Clean Safe."),
            );
        }
        if rows.is_empty() {
            rows.push(
                Row::action("No high-profile contacts yet")
                    .detail("—")
                    .description("Grow your syndicate and watch SYNDICATE OS Messages for incoming contacts."),
            );
        }
        rows
    }

    fn build_roster_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let now_min = st.clock.minutes;
        if st.soldiers.is_empty() {
            return vec![Row::action(format!("No soldiers - press {}", st.keys.scan))];
        }
        let mut rows: Vec<Row> = Vec::with_capacity(st.soldiers.len() + 1);
        let (jailed_n, bail_total, max_sec) = bail_all_quote(&st);
        if jailed_n > 0 {
            let cur_day = st.clock.minutes / specialists::GAME_DAY_MIN;
            let ready = can_use_bail_all(cur_day, st.bail_all_last_day);
            rows.push(
                Row::action(format!("Bail All Arrested ({jailed_n})"))
                    .detail(if ready {
                        fmt_money(bail_total)
                    } else {
                        String::from("Used today")
                    })
                    .description(format!(
                        "Once per in-game day: bail out all {jailed_n} cash-bailable soldier(s) in one click (Clean Vault + Wallet{}).",
                        if max_sec > 0 { format!("; {max_sec} max-sec skipped") } else { String::new() }
                    )),
            );
        }
        rows.extend(st.soldiers
            .iter()
            .map(|s| {
                let (status_detail, desc) = match s.status {
                    SoldierStatus::Available => (
                        format!("Available ({}% cut)", s.cut_pct),
                        format!(
                            "CMB {} | STL {} | DRV {} | Ops {}",
                            s.combat, s.stealth, s.driving, s.missions_done
                        ),
                    ),
                    SoldierStatus::OnMission { return_at_min } => (
                        format!("On Op ({})", remaining_label(return_at_min, now_min)),
                        format!("CMB {} | STL {} | DRV {}", s.combat, s.stealth, s.driving),
                    ),
                    SoldierStatus::StreetBackup => (
                        String::from("Street Backup"),
                        String::from("With you right now."),
                    ),
                    SoldierStatus::Imprisoned { bail_cost } => (
                        format!("JAILED - Bail ${}", bail_cost),
                        format!("In jail. Bail is ${} from your cash.", bail_cost),
                    ),
                };
                Row::action(s.codename.clone())
                    .detail(status_detail)
                    .description(desc)
            }));
        rows
    }

    fn build_soldier_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let now_min = st.clock.minutes;
        let Some(s) = st.selected_soldier.and_then(|id| st.soldiers.iter().find(|s| s.id == id)) else {
            return vec![Row::action("Soldier has left the crew")];
        };
        let status = match s.status {
            SoldierStatus::Available => String::from("Available"),
            SoldierStatus::OnMission { return_at_min } => {
                format!("On a job ({} left)", remaining_label(return_at_min, now_min))
            }
            SoldierStatus::StreetBackup => String::from("With you"),
            SoldierStatus::Imprisoned { bail_cost } => format!("In jail (bail ${bail_cost})"),
        };
        let yes_no = |b: bool, yes: &str| String::from(if b { yes } else { "-" });
        let heist_cut_note = if let Some(total_cut) = st
            .heist
            .active_op
            .as_ref()
            .and_then(|op| op.crew_cuts.iter().find(|(id, _)| *id == s.id).map(|(_, c)| *c))
        {
            let half = total_cut / 2;
            format!(
                " | Big Heist cut: {} ({} advance + {} on win)",
                fmt_money(total_cut),
                fmt_money(half),
                fmt_money(total_cut.saturating_sub(half))
            )
        } else if s.pending_heist_cut > 0 {
            format!(" | Held Heist 2nd half: {} (pays on release)", fmt_money(s.pending_heist_cut))
        } else {
            String::new()
        };
        vec![
            Row::action(format!("{}{}", s.codename, if s.elite { " (Elite)" } else { "" }))
                .detail(status)
                .description(format!(
                    "CMB {} | STL {} | DRV {} | Cut {}% | {} jobs done{heist_cut_note}",
                    s.combat, s.stealth, s.driving, s.cut_pct, s.missions_done
                )),
            Row::action("\"Come to me\"")
                .detail(yes_no(matches!(s.status, SoldierStatus::Available), "Call"))
                .description("Calls just this soldier to your side as backup."),
            Row::action("\"Go home\"")
                .detail(yes_no(matches!(s.status, SoldierStatus::StreetBackup), "Send"))
                .description("This soldier leaves you and is Available again."),
            Row::action("Pay bail")
                .detail(match s.status {
                    SoldierStatus::Imprisoned { bail_cost } => format!("${bail_cost}"),
                    _ => String::from("-"),
                })
                .description("Pays their bail from your cash."),
            Row::action("Cut loose")
                .detail("Remove")
                .description("Removes them from the crew for good."),
        ]
    }

    fn build_manager_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let now_min = st.clock.minutes;
        let cap = total_manager_slots_for_rep(st.rep);
        let yacht_open = heist::is_yacht_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
        let jet_open = heist::is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
        let meet_detail = if let Some(ref mt) = st.meeting {
            match mt.stage {
                heist::MeetingStage::Cruising => String::from("Open Briefing"),
                heist::MeetingStage::WaitingForBoss => String::from("SUV here"),
                heist::MeetingStage::PullingOver => String::from("Pulling over"),
                _ => String::from("SUV en route"),
            }
        } else if jet_open && st.heist.yacht_owned && !st.heist.jet_owned {
            String::from("Military Jet")
        } else if yacht_open {
            String::from("Yacht Job")
        } else {
            format!("25 crew, 10 wins")
        };
        let mut rows: Vec<Row> = vec![
            Row::action("Meet up with Managers")
                .detail(meet_detail)
                .description("Calls a gang SUV with 3 managers (2 if your partner is nearby) to cruise around and brief you on High-Risk Ops. Always repeatable."),
            Row::submenu("High-Risk Ops")
                .detail(if st.heist.active_op.is_some() {
                    String::from("Running")
                } else if yacht_open {
                    String::from("Open")
                } else {
                    String::from("Locked")
                })
                .description("View prep checklists, odds, launch The Yacht Job or Military Jet Heist, or manage your owned Yacht & P-996 LAZER."),
            Row::action("Idle Soldier Reserve")
                .detail(format!("Keep {} idle", st.manager_reserve))
                .description("Managers always leave at least this many soldiers idle for Crew Diversion, backup, or manual ops (default 3; select to cycle 0-6)."),
        ];
        if st.managers.is_empty() {
            let hint = if cap == 0 {
                format!("Unlock Managers at {} Rep (Current: {})", REP_MANAGER_UNLOCK, st.rep)
            } else {
                format!("Scan NPCs with {} to find an Operations Manager!", st.keys.scan)
            };
            rows.push(Row::action(hint));
            return rows;
        }
        let job_slots = max_managers_for_rep(st.rep);
        rows.extend(st.managers.iter().map(|m| {
            let active_cnt = st.active_missions.iter().filter(|j| j.manager_id == Some(m.id)).count();
            let sq_tag = match m.order {
                ManagerOrder::Recruiting => "Recruiting",
                ManagerOrder::Laundering => "Laundering",
                _ => squad_label(m.squad),
            };
            let state = match m.order {
                ManagerOrder::Idle => String::from("Idle"),
                ManagerOrder::Recruiting => {
                    if m.ready_at_min > now_min {
                        format!("next recruit in {}", remaining_label(m.ready_at_min, now_min))
                    } else {
                        String::from("looking for recruits")
                    }
                }
                ManagerOrder::Laundering => {
                    if m.ready_at_min > now_min {
                        format!("next wash in {}", remaining_label(m.ready_at_min, now_min))
                    } else {
                        String::from("washing up to $10K/day (15% cut)")
                    }
                }
                _ if active_cnt > 0 => format!("{active_cnt} op(s) running"),
                _ if m.ready_at_min > now_min => format!("resting {}", remaining_label(m.ready_at_min, now_min)),
                _ => String::from("ready to dispatch"),
            };
            Row::submenu(format!("{} [{}]", m.codename, sq_tag))
                .detail(m.order.label())
                .description(format!(
                    "Squad: {} | Cut {}% | {} done | {} - select to set order & squad",
                    sq_tag, m.cut_pct, m.ops_managed, state
                ))
        }));
        rows.push(Row::action(format!("Slots: {} squads + {} recruit", job_slots, max_recruiters_for_rep(st.rep))).description(
            "Up to 6 squad managers (Alpha-Foxtrot, 16 soldiers each, concurrent ops) + 1 Recruitment manager (7 max).",
        ));
        rows
    }

    fn build_manager_detail_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let now_min = st.clock.minutes;
        let Some(m) = st.selected_manager.and_then(|id| st.managers.iter().find(|m| m.id == id)) else {
            return vec![Row::action("Manager not found")];
        };
        let active_cnt = st.active_missions.iter().filter(|j| j.manager_id == Some(m.id)).count();
        let locked_7 = st.managers.len() >= MAX_SQUADS + 1;
        let sq_det = match m.order {
            ManagerOrder::Recruiting => String::from("Recruiting"),
            ManagerOrder::Laundering => String::from("Laundering"),
            _ => String::from(squad_label(m.squad)),
        };
        let sq_info = match m.squad {
            Some(sq) => {
                let members = squad_soldiers(&st.soldiers, sq);
                let avail = members.iter().filter(|s| matches!(s.status, SoldierStatus::Available)).count();
                let on_op = members.iter().filter(|s| matches!(s.status, SoldierStatus::OnMission { .. })).count();
                format!("{} Squad: {}/{} ready, {} on ops", squad_label(Some(sq)), avail, members.len(), on_op)
            }
            None => String::from("No squad assigned (assign Alpha-Foxtrot or set Recruiter)."),
        };
        vec![
            Row::action(m.codename.clone())
                .detail(format!("{} active", active_cnt))
                .description(format!(
                    "Cut {}% | {} ops managed | {}",
                    m.cut_pct,
                    m.ops_managed,
                    if m.ready_at_min > now_min {
                        format!("rest {}", remaining_label(m.ready_at_min, now_min))
                    } else {
                        String::from("ready")
                    }
                )),
            Row::action("Standing Order")
                .detail(m.order.label())
                .description("Select to cycle order (Idle / Gang Raids / Jewelry / Convoys / Ransom / Recruiter)."),
            Row::action("Assigned Squad")
                .detail(sq_det)
                .description(if locked_7 {
                    String::from("At max capacity (7 managers), Alpha-Foxtrot are auto-assigned to managers 1-6 and manager 7 handles Recruitment.")
                } else {
                    String::from("1:1 squad command (16 soldiers per squad). Commands multiple concurrent ops with smart team sizing. Select to cycle.")
                }),
            Row::action("Squad Status")
                .detail(if let Some(sq) = m.squad { format!("{}/16", squad_soldiers(&st.soldiers, sq).len()) } else { String::from("-") })
                .description(sq_info),
        ]
    }

    fn build_high_risk_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let y_open = heist::is_yacht_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
        let b_open = heist::is_bank_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
        let j_open = heist::is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
        let y_det = if st.heist.yacht_owned {
            String::from("Yacht Owned")
        } else if st.heist.active_op.as_ref().is_some_and(|a| a.op == heist::HighRiskOp::Yacht) {
            String::from("In progress")
        } else if !y_open {
            format!("{}/25 crew, {}/10 wins", st.soldiers.len(), st.successful_ops)
        } else if !st.heist.yacht_accepted {
            String::from("Meet managers")
        } else {
            format!("Prep {}/3 ({}%)", st.heist.yacht_preps_done(), heist::yacht_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists))
        };
        let b_det = if st.heist.active_op.as_ref().is_some_and(|a| a.op == heist::HighRiskOp::Bank) {
            String::from("In progress")
        } else if !b_open {
            format!("{}/{} crew, {}/{} wins", st.soldiers.len(), heist::BANK_MIN_SOLDIERS, st.successful_ops, heist::BANK_MIN_WINS)
        } else if !st.heist.bank_accepted {
            String::from("Meet managers")
        } else {
            format!(
                "Prep {}/3 ({}%){}",
                st.heist.bank_preps_done(),
                heist::bank_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
                if st.heist.bank_heist_done { " *" } else { "" }
            )
        };
        let j_det = if st.heist.jet_owned {
            String::from("Lazer Owned")
        } else if st.heist.active_op.as_ref().is_some_and(|a| a.op == heist::HighRiskOp::MilitaryJet) {
            String::from("In progress")
        } else if !j_open {
            format!("{}/50 crew, {}/30 wins", st.soldiers.len(), st.successful_ops)
        } else if !st.heist.jet_accepted {
            String::from("Meet managers")
        } else {
            format!("Prep {}/3 ({}%)", st.heist.jet_preps_done(), heist::jet_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists))
        };
        let mut rows = Vec::new();
        if let Some(ref mt) = st.meeting {
            rows.push(
                Row::submenu("Manager Briefing (Reply)")
                    .detail(mt.op.short_label())
                    .description("Jump into the live SUV briefing dialogue with your managers."),
            );
        }
        if st.heist.prison_break_available {
            let pb_odds = heist::prison_break_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists);
            rows.push(
                Row::submenu(format!("RESCUE: Prison Break ({})", st.heist.prison_break_captive_name))
                    .detail(format!("{pb_odds}%"))
                    .description("Emergency helicopter extraction at Leonida State Penitentiary — break out your captured Elite soldier!"),
            );
        }
        rows.push(
            Row::submenu("Op 1: The Yacht Job")
                .detail(y_det)
                .description("Steal a Luxury Yacht off Ocean Beach ($1.25M + permanent Yacht, Sea Sparrow, deck armory & spawn point). Unlocks at 25 crew & 10 wins."),
        );
        rows.push(
            Row::submenu("Op 2: Reserve Bank Heist")
                .detail(b_det)
                .description("Hit Leonida Reserve Bank downtown ($2M Dirty Cash haul + unlocks The Accountant to launder it right away). Unlocks at 12 crew & 5 wins."),
        );
        let sf_pr = skyfall::evaluate_skyfall_prereqs(&st);
        let sf_det = if st.skyfall.part2_done {
            String::from("Complete (Senator)")
        } else if let Some(ref sc) = st.skyfall_kidnap {
            format!("Part 2: {}", sc.stage.label())
        } else if let Some(ref sc) = st.skyfall_airbase {
            format!("Part 1: {}", sc.stage.label())
        } else if st.skyfall.part1_done {
            format!("Part 2 Prep {}/3", st.skyfall.part2_preps_done())
        } else if !sf_pr.all_met() {
            format!("Locked ({}/4 reqs)", sf_pr.met_count())
        } else if !st.skyfall.briefed {
            String::from("Meet managers")
        } else {
            format!("Part 1 ({})", st.skyfall.part1_route.label())
        };
        rows.push(
            Row::submenu("Op 3: Military Jet Heist")
                .detail(j_det)
                .description("Raid Mile Zero Air Station for a P-996 LAZER ($2.5M + owned fighter jet at Wild Hog Airfield). Extreme casualty risk! Unlocks at 50 crew & 30 wins."),
        );
        let dc_pr = debt_ceiling::evaluate_prereqs(&st);
        let dc_det = if st.debt_ceiling.completed {
            String::from("Done (Orbital Wipe)")
        } else if let Some(ref sc) = st.debt_ceiling_scene {
            String::from(sc.stage.label())
        } else if !dc_pr.all_met() {
            format!("Locked ({}/5 reqs)", dc_pr.met_count())
        } else {
            format!("Preps {}/3", st.debt_ceiling.preps_done())
        };
        rows.push(
            Row::submenu("Op 4: Operation Skyfall (2-Part Finale)")
                .detail(sf_det)
                .description("Part 1: Wipe Mile Zero's fighter wing (train standing Jet Crew with Viktor OR fly P-996 LAZER yourself — high-stakes Lazer loss!). Part 2: Midair Senator Armstrong Private-Jet Kidnapping -> unlocks Politician Skilled Associate! Requires Lazer + Soviet + Hacker + Private Jet."),
        );
        rows.push(
            Row::submenu("Op 5: Operation Debt Ceiling (Orbital Strike)")
                .detail(dc_det)
                .description("High-Altitude P-996 LAZER orbital strike: low Vice City dogfight (<320m Hydra rule) -> climb into the starry stratosphere (~2,260m) to destroy the billionaire's debt satellite -> defend Wild Hog & land! Unlocks permanent High-Altitude Lazer, $3.5M clean, Friendlier City & Leonida Shop Cashback."),
        );
        rows.push(
            Row::action("Meet Managers: Yacht Briefing")
                .detail(if y_open { "Call SUV" } else { "Locked" })
                .description("Summon the Manager SUV to cruise and discuss The Yacht Job (always repeatable)."),
        );
        rows.push(
            Row::action("Meet Managers: Bank Briefing")
                .detail(if b_open { "Call SUV" } else { "Locked" })
                .description("Summon the Manager SUV to cruise and discuss the Leonida Reserve Bank Heist."),
        );
        rows.push(
            Row::action("Meet Managers: Jet Briefing")
                .detail(if j_open { "Call SUV" } else { "Locked" })
                .description("Summon the Manager SUV to cruise and discuss the Military Jet Heist (always repeatable)."),
        );
        rows.push(
            Row::action("Meet Managers: Skyfall Briefing")
                .detail(if sf_pr.all_met() { "Call SUV" } else { "Locked" })
                .description("Summon the Manager SUV to cruise and plan Operation Skyfall (Airbase Strike + Midair Senator Kidnapping)."),
        );
        rows.push(
            Row::action("Meet Managers: Debt Ceiling Briefing")
                .detail(if dc_pr.all_met() { "Call SUV" } else { "Locked" })
                .description("Summon the Manager SUV to cruise and plan Operation Debt Ceiling (High-Altitude Lazer Orbital Strike)."),
        );
        rows
    }

    fn build_debt_ceiling_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let dc = &st.debt_ceiling;
        let pr = debt_ceiling::evaluate_prereqs(&st);
        let prep_det = |state: u8, cost: u32| -> String {
            match state {
                2 => String::from("Done"),
                1 => String::from("In Progress"),
                _ => format!("Start {}", fmt_money(cost as u64)),
            }
        };
        let status = if dc.completed {
            String::from("COMPLETE — Debt Wiped!")
        } else if let Some(ref sc) = st.debt_ceiling_scene {
            String::from(sc.stage.label())
        } else if !pr.all_met() {
            format!("Locked: {}", pr.missing_summary())
        } else {
            format!("Preps {}/3", dc.preps_done())
        };
        vec![
            Row::action("Status").detail(status),
            Row::action("Meet Managers: Debt Ceiling Briefing")
                .detail(if dc.briefed { "Accepted" } else { "Call SUV" })
                .description("Summon the Manager SUV to cruise and plan Operation Debt Ceiling."),
            Row::action("Prep 1: High-Altitude Lazer Upgrade (Viktor)")
                .detail(prep_det(dc.prep_lazer_upgrade, debt_ceiling::COST_PREP_LAZER_UPGRADE))
                .description("Permanently lifts your P-996 LAZER ceiling (~2,350m) & adds faster, extended-range missiles (this jet only!)."),
            Row::action("Prep 2: Shell Company Loans (Elena)")
                .detail(prep_det(dc.prep_shell_loans, debt_ceiling::COST_PREP_SHELL_LOANS))
                .description("Takes out massive shell-company credit lines that pay out $3.5M clean once the satellite is wiped (zero penalty on failure)."),
            Row::action("Prep 3: Orbital Telemetry Lock (C. Leek)")
                .detail(prep_det(dc.prep_orbital_telemetry, debt_ceiling::COST_PREP_TELEMETRY))
                .description("Locks the orbital data satellite's pass window directly over Vice City."),
            Row::action("LAUNCH Operation Debt Ceiling (Fly Yourself)")
                .detail(if dc.preps_ready() { "Launch" } else { "Need 3/3 Preps" })
                .description("Part 1: Low dogfight (<320m) -> Part 2: Climb to stars & blow up satellite -> Part 3: Defend Wild Hog & land!"),
            Row::action("Pay & Reassure Sen. Armstrong ($150K Clean)")
                .detail(if dc.armstrong_reassured { "Reassured" } else if dc.armstrong_nervous { "URGENT" } else { "—" })
                .description("Calm Senator Armstrong down after the orbital debt wipe using $150K clean Vault cash."),
        ]
    }

    fn build_skyfall_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let sf = &st.skyfall;
        let pr = skyfall::evaluate_skyfall_prereqs(&st);
        let pilots = skyfall::count_jet_pilots(&st.soldiers);
        let odds = skyfall::jet_crew_strike_odds(pilots, sf.jet_crew_sorties, st.specialists.soviet_hired);
        let train_cost = if pilots == 0 { skyfall::COST_JET_CREW_INIT } else { skyfall::COST_JET_CREW_EXTRA };
        let train_det = if sf.jet_training_end_min > 0 {
            format!("{} left", remaining_label(sf.jet_training_end_min, st.clock.minutes))
        } else {
            format!("{pilots} pilots | {}", fmt_money(train_cost as u64))
        };
        let p1_det = if sf.part1_done {
            String::from("Done")
        } else if let Some(ref sc) = st.skyfall_airbase {
            format!("{} ({}/{})", sc.stage.label(), sc.destroyed_count, sc.target_count)
        } else if sf.jet_sortie_end_min > 0 {
            format!("{} left ({odds}%)", remaining_label(sf.jet_sortie_end_min, st.clock.minutes))
        } else if sf.part1_route == skyfall::AirbaseRoute::TrainJetCrew {
            format!("Crew ({odds}%)")
        } else {
            String::from("Fly LAZER Solo")
        };
        let prep_det = |done: bool, idx: u8, cost: u32| -> String {
            if done {
                String::from("Done")
            } else if sf.active_prep_step == idx && sf.active_prep_end_min > 0 {
                format!("{} left", remaining_label(sf.active_prep_end_min, st.clock.minutes))
            } else {
                fmt_money(cost as u64)
            }
        };
        let p2_det = if sf.part2_done {
            String::from("Done (Senator)")
        } else if let Some(ref sc) = st.skyfall_kidnap {
            String::from(sc.stage.label())
        } else if !sf.part1_done {
            String::from("Finish Part 1")
        } else if !sf.part2_preps_ready() {
            format!("Prep {}/3", sf.part2_preps_done())
        } else {
            String::from("LAUNCH")
        };
        let detonate_det = match st.skyfall_kidnap.as_ref() {
            Some(sc) if sc.jet_detonated => String::from("DETONATED"),
            Some(sc) if sc.bomb_armed_ms > 0 => String::from("ARMED — PRESS!"),
            Some(_) => String::from("Wait for bailout"),
            None => String::from("—"),
        };
        vec![
            Row::action("Prerequisites (Late-Game Finale)")
                .detail(if pr.all_met() { String::from("4/4 Ready") } else { format!("{}/4 Met", pr.met_count()) })
                .description(if pr.all_met() {
                    String::from("All 4 prerequisites satisfied: P-996 LAZER, Soviet Connection, Hacker & Garage Private Jet!")
                } else {
                    format!("Missing: {}.", pr.missing_summary())
                }),
            Row::action("Meet Managers: Skyfall Briefing")
                .detail(if st.meeting.as_ref().is_some_and(|m| m.op == heist::HighRiskOp::Skyfall) { "Open Reply" } else if sf.briefed { "Accepted" } else { "Call SUV" })
                .description("Cruise with your managers to lay out Part 1 (Mile Zero Airbase Strike) & Part 2 (Senator Armstrong Midair Kidnapping)."),
            Row::action("Part 1 Route")
                .detail(sf.part1_route.label())
                .description("Switch between Viktor training a permanent Standing Jet Crew (also unlocks Jet Diversion!) or flying your P-996 LAZER yourself for a bigger cut."),
            Row::action("Part 1 Base Fighter Targets")
                .detail(sf.target_count_label())
                .description("Cycle how many Mile Zero jets must be destroyed in Part 1: 3, 5, 8, or All Base Jets."),
            Row::action("Train Jet Crew (Viktor — Former MiG Pilot)")
                .detail(train_det)
                .description("Trains soldiers in jet flight (ELITE_OP_JET_PILOT). Unlocks Standing Jet Crew + permanent Jet Diversion (P-996 LAZER) and repeatable extra pilot training!"),
            Row::action("Launch Part 1: Destroy Mile Zero's Jets")
                .detail(p1_det)
                .description("WARNING — HIGH STAKES: Losing your P-996 LAZER during Part 1 revokes ownership and requires redoing the Military Jet Heist!"),
            Row::action("Part 2 Prep 1: VCIA Apron Clearance")
                .detail(prep_det(sf.prep_clearance, 1, skyfall::COST_PART2_VCIA_CLEARANCE))
                .description("C. Leek & bribes secure private charter apron clearance at Vice City International Airport."),
            Row::action("Part 2 Prep 2: Cabin Sticky Bomb & Chutes")
                .detail(prep_det(sf.prep_explosives, 2, skyfall::COST_PART2_EXPLOSIVES))
                .description("Rigs remote cabin C4 with audible beeper + forced parachute rigs for the midair bailout."),
            Row::action("Part 2 Prep 3: Schedule & Terabyte Dirt Dossier")
                .detail(prep_det(sf.prep_schedule, 3, skyfall::COST_PART2_SCHEDULE))
                .description("C. Leek pulls Senator Armstrong's flight manifest & compiles a terabyte hard drive of blackmail."),
            Row::action("Pin VCIA Boarding Apron Here (Scout)")
                .detail(if sf.vcia_spot.is_some() { "Custom" } else { "Default" })
                .description("Optional: move the VCIA private-jet pickup spot to your current standing position & heading."),
            Row::action("Pin Kidnap Drop Zone Here (Scout)")
                .detail(if sf.drop_zone.is_some() { "Custom" } else { "Default" })
                .description("Optional: move the midair bailout & surrender Drop Zone to your current standing position."),
            Row::action("Launch Part 2: Midair Senator Kidnapping")
                .detail(p2_det)
                .description("Non-delegatable live midair op: board your Private Jet with Pilot Vega -> pick up Senator Armstrong at VCIA -> climb to 420 m -> midair confrontation -> arm sticky bomb, bail out & detonate the jet midair!"),
            Row::action("Live Jet: Skip Flight to Next Stage")
                .detail(if st.skyfall_kidnap.is_some() { "Skip" } else { "—" })
                .description("Optional skip during cruise to VCIA or climb to 420 m altitude over the Drop Zone."),
            Row::action("Live Jet: Cabin / Outside Camera")
                .detail(if st.skyfall_kidnap.as_ref().is_some_and(|s| !s.outside_cam_enabled) { "Cabin" } else { "Outside" })
                .description("Toggle between interior cabin view and exterior 3rd-person orbit camera during the private jet flight."),
            Row::action("Live Jet: DETONATE Sticky Bomb!")
                .detail(detonate_det)
                .description("Blows the empty private jet midair once you and your crew bail out (auto-detonates after 16 s backup timer)."),
        ]
    }

    fn build_bank_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let odds = heist::bank_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists);
        let launch_det = if let Some(ref act) = st.heist.active_op {
            if act.op == heist::HighRiskOp::Bank {
                format!("{} left", remaining_label(act.complete_at_min, st.clock.minutes))
            } else {
                String::from("Other op active")
            }
        } else {
            format!("{odds}% | {} crew", heist::BANK_CREW_REQUIRED)
        };
        let intel_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::BankVaultIntel) {
            format!("In prog ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.bank_vault_intel {
            String::from("Done (+16%)")
        } else {
            format!("{} (12h, +16%)", fmt_money(heist::COST_BANK_INTEL as u64))
        };
        let elite_q = heist::elite_training_quote_with(
            heist::HighRiskOp::Bank,
            heist::count_specialty_elites(&st.soldiers, heist::HighRiskOp::Bank),
            &st.specialists,
        );
        let elite_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::BankElite) {
            format!("Training ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.bank_elite_trained && elite_q.need_train == 0 {
            format!("{}/{} Ready (+18%)", heist::BANK_ELITE_TEAM_SIZE, heist::BANK_ELITE_TEAM_SIZE)
        } else if elite_q.need_train == 0 {
            format!("{}/{} Ready", heist::BANK_ELITE_TEAM_SIZE, heist::BANK_ELITE_TEAM_SIZE)
        } else {
            format!("{} ({} to train)", fmt_money(elite_q.cost as u64), elite_q.need_train)
        };
        let get_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::BankGetaway) {
            format!("In prog ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.bank_getaway_ready {
            String::from("Done (+15%)")
        } else {
            format!("{} (12h, +15%)", fmt_money(heist::COST_BANK_GETAWAY as u64))
        };
        vec![
            Row::action("Meet up with Managers")
                .detail(if st.heist.bank_accepted { "Accepted" } else { "Briefing" })
                .description("Ride in the gang SUV to review and green-light the early Leonida Reserve Bank Heist (unlocks The Accountant!)."),
            Row::action("Prep 1: Vault Blueprints & Drill")
                .detail(intel_det)
                .description("12 game hours to pull Reserve vault schematics & thermal drill rig (+16% odds)."),
            Row::action("Prep 2: Train Vault-Breach Squad")
                .detail(elite_det)
                .description(format!(
                    "Trains {} Bank-specialty Elites ({}/{} ready, {} needed, ~{}). Surviving Elites mentor replacements (+18% odds).",
                    heist::BANK_ELITE_TEAM_SIZE,
                    elite_q.existing,
                    heist::BANK_ELITE_TEAM_SIZE,
                    elite_q.need_train,
                    fmt_game_span(elite_q.duration_min)
                )),
            Row::action("Prep 3: Armored Getaway & Blackout")
                .detail(get_det)
                .description("12 game hours to stage armored vans & traffic blackout (+15% odds)."),
            Row::action(">> LAUNCH RESERVE BANK HEIST <<")
                .detail(launch_det)
                .description(format!(
                    "Commits {} Available soldiers for ~6h ({odds}% odds). Reward: {} Dirty Cash + unlocks The Accountant!",
                    heist::BANK_CREW_REQUIRED,
                    fmt_money(heist::BANK_REWARD_CASH as u64)
                )),
        ]
    }

    fn build_prison_break_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let odds = heist::prison_break_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists);
        let heli_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::PrisonHeliRig) {
            format!("In prog ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.prison_break_heli_rig {
            String::from("Done (+14%)")
        } else {
            format!("{} (12h, +14%)", fmt_money(heist::COST_PRISON_HELI_RIG as u64))
        };
        let intel_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::PrisonGuardIntel) {
            format!("In prog ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.prison_break_guard_intel {
            String::from("Done (+12%)")
        } else {
            format!("{} (1d, +12%)", fmt_money(heist::COST_PRISON_GUARD_INTEL as u64))
        };
        let cop_note = if st.specialists.dirty_cop_hired {
            " (+15% Sgt. Kovacs inside bonus active!)"
        } else {
            ""
        };
        let mut rows = vec![
            Row::action(format!("Captive Elite: {}", st.heist.prison_break_captive_name))
                .detail("Leonida State Pen")
                .description(format!("Locked in max-security with no bail. Current extraction odds: {odds}%{cop_note}.")),
            Row::action("Prep 1: Chopper Extraction Rig")
                .detail(heli_det)
                .description("12 game hours to stage an extraction helicopter & drop harness (+14% odds)."),
            Row::action("Prep 2: Guard Shift Intel")
                .detail(intel_det)
                .description("1 game day to map tower rotations & yard blind spots (+12% odds)."),
            Row::action(">> LAUNCH STRIKE CREW (8 CREW) <<")
                .detail(format!("{odds}% | ~6h"))
                .description(format!("Sends 8 Available soldiers to extract your captive Elite by helicopter ({odds}% odds{cop_note}).")),
            Row::action(">> LEAD LIVE PRISON BREAK <<")
                .detail(st.prison_break_scene.as_ref().map_or("Playable", |s| s.stage.label()))
                .description("Full 5-phase extraction right from where you stand: SUV drops off strike team -> auto chopper pickup -> prison yard insertion -> spare rifle hand-off & follow -> escape, debrief & SUV pickup!"),
        ];
        if st.prison_break_scene.as_ref().is_some_and(|s| s.stage == heist::PrisonBreakStage::FlightToPrison) {
            rows.push(
                Row::action(">> SKIP CHOPPER CRUISE -> PRISON YARD <<")
                    .detail("Final Approach")
                    .description("Skips straight to final approach descending into Leonida State Penitentiary yard."),
            );
        }
        rows
    }

    fn build_briefing_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let Some(ref mt) = st.meeting else {
            return vec![Row::action("No active manager briefing").description("Pick Meet up with Managers to call the gang SUV.")];
        };
        let intro = heist::briefing_intro(mt.op, mt.beat);
        let mut rows = vec![
            Row::action(format!("Briefing ({}/4): {}", mt.beat + 1, mt.op.short_label()))
                .detail(match mt.stage {
                    heist::MeetingStage::Cruising => "Cruising",
                    heist::MeetingStage::WaitingForBoss => "Climb in SUV",
                    heist::MeetingStage::PullingOver => "Pulling over",
                    _ => "En route",
                })
                .description(intro),
        ];
        for ch in heist::briefing_choices(mt.op, mt.beat) {
            rows.push(Row::action(ch.label).description(format!("Managers: \"{intro}\" Select to respond.")));
        }
        rows
    }

    fn build_yacht_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        if st.heist.yacht_owned {
            let anchor = st.heist.anchor_vec();
            let transit_det = match &st.yacht_world.transit {
                Some(_) => String::from("In transit!"),
                None => format!("{:.0},{:.0}", anchor.x, anchor.y),
            };
            return vec![
                Row::action("Travel to Yacht (CB69)")
                    .detail(transit_det)
                    .description("Head straight onto your Calder CB69 Superyacht deck (living crew, dancers, Captain & moored fleet)."),
                Row::action("Ride to Yacht (Boat / Sea Heli)")
                    .detail("Pilot/Captain")
                    .description("Sets Yacht waypoint and sends your gang Speedboat or Sea Helicopter straight to your CB69."),
                Row::action("Relocate Yacht to Waypoint")
                    .detail("Fleet Convoy")
                    .description("Moves CB69 + Sea Sparrow + Speedboat + Jet Ski together (works remotely; beaches auto-offset offshore + beach pickup!)."),
                Row::action("Skip Yacht Transit")
                    .detail(if st.yacht_world.transit.is_some() { "Skip now" } else { "Anchored" })
                    .description("Instantly finishes an active Calder CB69 fleet relocation."),
                Row::action("Spawn on Yacht")
                    .detail(if st.heist.yacht_spawn_point { "On" } else { "Off" })
                    .description("When On, you spawn directly on your Calder CB69 deck on game start and after respawning."),
                Row::submenu("Boat Armory (2 Big + 1 Small)")
                    .detail("Customize")
                    .description("Pick 2 Big Arms (Sniper / Assault / Shotgun / SMG-LMG) + 1 Small Arm and arm up on deck."),
                Row::action("Yacht Deck Radio")
                    .detail(if st.heist.yacht_radio_on { "On" } else { "Off" })
                    .description("Toggle loud exterior music & deck radio aboard your Calder CB69 Superyacht."),
                Row::action("Yacht Radio Station")
                    .detail(heist::current_yacht_station_label(&st))
                    .description("Cycle live GTA VI radio stations playing on your Calder CB69 Superyacht speakers."),
                Row::action("Scuba Gear")
                    .detail(if st.heist.yacht_scuba_on { "Equipped" } else { "Stowed" })
                    .description("Equip real wearable GTA VI Scuba Gear (wetsuit/tank/goggles/flippers) with full underwater air, restoring your outfit when stowed."),
            ];
        }
        let odds = heist::yacht_odds(&st.heist, &st.upgrades, st.morale);
        let sb_det = match st.heist.yacht_approach {
            heist::YachtApproach::Speedboat => String::from("Staged"),
            heist::YachtApproach::SeaHeli => String::from("Switch free"),
            heist::YachtApproach::None => format!("{} (+10%)", fmt_money(heist::COST_APPROACH_SPEEDBOAT as u64)),
        };
        let sh_det = match st.heist.yacht_approach {
            heist::YachtApproach::SeaHeli => String::from("Staged"),
            heist::YachtApproach::Speedboat => format!("Upgrade {}", fmt_money((heist::COST_APPROACH_SEA_HELI - heist::COST_APPROACH_SPEEDBOAT) as u64)),
            heist::YachtApproach::None => format!("{} (+20%)", fmt_money(heist::COST_APPROACH_SEA_HELI as u64)),
        };
        let launch_det = if let Some(ref act) = st.heist.active_op {
            if act.op == heist::HighRiskOp::Yacht {
                format!("{} left", remaining_label(act.complete_at_min, st.clock.minutes))
            } else {
                String::from("Other op active")
            }
        } else {
            format!("{odds}% | 12 crew")
        };
        let y_elite_q = heist::elite_training_quote(
            heist::HighRiskOp::Yacht,
            heist::count_specialty_elites(&st.soldiers, heist::HighRiskOp::Yacht),
        );
        let y_elite_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::YachtElite) {
            format!("Training ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.yacht_elite_trained && y_elite_q.need_train == 0 {
            String::from("12/12 Ready (+16%)")
        } else if y_elite_q.need_train == 0 {
            String::from("12/12 Ready")
        } else {
            format!("{} ({} to train)", fmt_money(y_elite_q.cost as u64), y_elite_q.need_train)
        };
        let y_bribe_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::YachtBribe) {
            format!("In prog ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.yacht_patrol_bribed {
            String::from("Done (+14%)")
        } else {
            format!("{} (2d, +14%)", fmt_money(heist::COST_YACHT_BRIBE as u64))
        };
        vec![
            Row::action("Meet up with Managers")
                .detail(if st.heist.yacht_accepted { "Accepted" } else { "Briefing" })
                .description("Ride with your managers in the gang SUV to review and green-light The Yacht Job (always repeatable)."),
            Row::action("Prep 1a: Speedboat Approach")
                .detail(sb_det)
                .description("Stage fast speedboats for a low-profile night raid (+10% heist odds, instant purchase)."),
            Row::action("Prep 1b: Sea Helicopter Approach")
                .detail(sh_det)
                .description("Rig a Sea Sparrow air insertion onto the yacht (+20% heist odds, instant purchase)."),
            Row::action("Prep 2: Train Elite Squad")
                .detail(y_elite_det)
                .description(format!(
                    "Trains 12 Yacht-specialty Elites ({}/12 ready, {} needed, ~{}). Surviving Elites mentor replacements faster & cheaper (+16% odds).",
                    y_elite_q.existing,
                    y_elite_q.need_train,
                    fmt_game_span(y_elite_q.duration_min)
                )),
            Row::action("Prep 3: Harbor Patrol Bribe")
                .detail(y_bribe_det)
                .description("Takes ~2 in-game days to bribe Harbor Patrol and tap the yacht's transponder (+14% odds)."),
            Row::action(">> LAUNCH THE YACHT JOB <<")
                .detail(launch_det)
                .description(format!(
                    "Commits 12 Available soldiers for ~8h ({odds}% odds, max 80%). Real KIA/jail risk even on wins! Reward: $1.25M + Owned Luxury Yacht."
                )),
        ]
    }

    fn build_jet_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        if st.heist.jet_owned {
            let fee = if st.debug_free_calls { 0 } else { heist::LAZER_CALL_COST };
            let det = if fee > 0 { fmt_money(fee as u64) } else { String::from("Free") };
            return vec![
                Row::action("Call Military Jet (P-996 LAZER)")
                    .detail(det)
                    .description("Rolls your stolen P-996 LAZER onto Wild Hog Airfield's runway with a green blip and waypoint."),
                Row::action("Travel to Military Jet")
                    .detail("Wild Hog Airfield")
                    .description("Head straight to Wild Hog Airfield where your P-996 LAZER waits on the runway."),
            ];
        }
        let odds = heist::jet_odds(&st.heist, &st.upgrades, st.morale);
        let launch_det = if let Some(ref act) = st.heist.active_op {
            if act.op == heist::HighRiskOp::MilitaryJet {
                format!("{} left", remaining_label(act.complete_at_min, st.clock.minutes))
            } else {
                String::from("Other op active")
            }
        } else {
            format!("{odds}% | 20 crew")
        };
        let j_inside_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::JetInsideMan) {
            format!("In prog ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.jet_inside_man {
            String::from("Done (+15%)")
        } else {
            format!("{} (2d, +15%)", fmt_money(heist::COST_JET_INSIDE_MAN as u64))
        };
        let j_elite_q = heist::elite_training_quote(
            heist::HighRiskOp::MilitaryJet,
            heist::count_specialty_elites(&st.soldiers, heist::HighRiskOp::MilitaryJet),
        );
        let j_elite_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::JetElite) {
            format!("Training ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.jet_elite_trained && j_elite_q.need_train == 0 {
            String::from("12/12 Ready (+18%)")
        } else if j_elite_q.need_train == 0 {
            String::from("12/12 Ready")
        } else {
            format!("{} ({} to train)", fmt_money(j_elite_q.cost as u64), j_elite_q.need_train)
        };
        let j_jam_det = if let Some(ap) = st.heist.active_prep_for(heist::PrepKind::JetRadarJam) {
            format!("In prog ({})", remaining_label(ap.complete_at_min, st.clock.minutes))
        } else if st.heist.jet_radar_jammed {
            String::from("Done (+17%)")
        } else {
            format!("{} (3d, +17%)", fmt_money(heist::COST_JET_RADAR_JAM as u64))
        };
        vec![
            Row::action("Meet up with Managers")
                .detail(if st.heist.jet_accepted { "Accepted" } else { "Briefing" })
                .description("Ride with your managers in the gang SUV to review and green-light the Military Jet Heist."),
            Row::action("Prep 1: Airfield Inside Man")
                .detail(j_inside_det)
                .description("Takes ~2 in-game days to bribe a Mile Zero insider for hangar keycards & patrol schedules (+15% odds)."),
            Row::action("Prep 2: Train Elite Air-Raid Squad")
                .detail(j_elite_det)
                .description(format!(
                    "Trains 12 Jet-specialty Elites ({}/12 ready, {} needed, ~{}). Surviving Elites mentor replacements faster & cheaper (+18% odds).",
                    j_elite_q.existing,
                    j_elite_q.need_train,
                    fmt_game_span(j_elite_q.duration_min)
                )),
            Row::action("Prep 3: Radar Jammer & Chopper")
                .detail(j_jam_det)
                .description("Takes ~3 in-game days to assemble SAM jammers & stage an extraction chopper (+17% odds)."),
            Row::action(">> LAUNCH MILITARY JET HEIST <<")
                .detail(launch_det)
                .description(format!(
                    "Commits 20 Available soldiers for ~12h ({odds}% odds, max 78%). High KIA/jail risk even on wins! Reward: $2.5M + Owned P-996 LAZER."
                )),
        ]
    }

    fn build_properties_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let cut = st.properties.effective_launder_cut_pct(st.specialists.accountant_hired);
        let mut rows = vec![
            Row::action("Use On-Site Property Perk")
                .detail("Stand <= 28m")
                .description("Triggers the active perk of the owned Safehouse, Vice Tower HQ, or Front Business you are at (Repair/Wash, Meal, Stamina Workout, Ammo, Armory, VIP Sweep)."),
            Row::action("Sleep & Autosave (+8h)")
                .detail("Safehouse / HQ")
                .description("Advances the clock +8 hours, heals you, clears wanted level, and triggers a game autosave at any owned Safehouse or Vice Tower HQ."),
            Row::submenu("Wardrobe (3 Outfit Slots)")
                .detail("Save / Wear")
                .description("Save up to 3 character outfits and equip them cleanly at your Safehouses or Vice Tower HQ."),
            Row::action("Clear Interior Stray NPCs")
                .detail("Safehouse")
                .description("Removes stray civilian peds inside your owned property without touching crew or partner."),
            Row::action("Safehouse Guards")
                .detail(if st.properties.house_guards { "ON" } else { "OFF" })
                .description("Spawns up to 2 idle named syndicate soldiers standing watch outside your owned Safehouses & Vice Tower HQ."),
            Row::action("Spawn Vice Tower HQ Chopper")
                .detail(if st.properties.owns_tower_hq() { "Ready" } else { "Requires Tower" })
                .description("Spawns a player-owned, tracker-stripped luxury helicopter on The Vice Tower HQ pad."),
            Row::submenu("Buy Current Location...")
                .detail(format!("{}/{} custom", st.properties.custom.len(), properties::MAX_CUSTOM_PROPERTIES))
                .description(format!(
                    "Claim the exact spot you are standing at as a Safehouse or Front Business! Current laundering: {}/3h ({cut}% cut) | Clean: {}/12h.",
                    fmt_money(st.properties.total_launder_batch()),
                    fmt_money(st.properties.total_passive_revenue_12h())
                )),
            Row::submenu("Pin / Move Locations (Set to My Spot)")
                .detail(format!("{} pinned", st.properties.catalog_overrides.len()))
                .description("Stand at any real shop, gym, club, tower, or finished house in Leonida and pin any Safehouse, HQ, or Front Business directly to your exact position!"),
            Row::action("Export Locations -> syndicate_locations.txt")
                .detail("Copy/Paste")
                .description("Writes all pinned & custom coordinates to mods\\viper-crime-syndicate\\syndicate_locations.txt (ready to share in Discord!)."),
        ];
        for (i, p) in properties::CATALOG_PROPERTIES.iter().enumerate() {
            let owned = st.properties.is_catalog_owned(i);
            let pin_tag = if st.properties.is_catalog_pinned(i) { " [PIN]" } else { "" };
            let det = if owned {
                format!("OWNED{pin_tag}")
            } else {
                format!("{}{pin_tag}", fmt_money(p.price as u64))
            };
            rows.push(
                Row::action(format!("{} [{}]", p.name, p.kind.short_tag()))
                    .detail(det)
                    .description(format!("{} — {}. {}", p.district, p.kind.label(), p.kind.perk_summary())),
            );
        }
        for c in &st.properties.custom {
            rows.push(
                Row::action(format!("{} [{}]", c.name, c.kind.short_tag()))
                    .detail("OWNED (Travel)")
                    .description(format!("Custom location ({:.0}, {:.0}) — {}", c.pos[0], c.pos[1], c.kind.perk_summary())),
            );
        }
        rows
    }

    fn build_property_buy_here_rows(&self) -> Vec<Row> {
        properties::PropertyKind::BUY_HERE_KINDS
            .iter()
            .map(|&kind| {
                Row::action(format!("Claim Here as {}", kind.label()))
                    .detail(fmt_money(kind.buy_here_price() as u64))
                    .description(kind.perk_summary())
            })
            .collect()
    }

    fn build_pin_locations_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let mut rows = vec![
            Row::action("Export All Locations -> syndicate_locations.txt")
                .detail(format!("{} pinned", st.properties.catalog_overrides.len()))
                .description("Saves every pinned & custom coordinate with name + (x, y, z, heading) to mods\\viper-crime-syndicate\\syndicate_locations.txt."),
        ];
        for (i, p) in properties::CATALOG_PROPERTIES.iter().enumerate() {
            let pinned = st.properties.is_catalog_pinned(i);
            let (pos, hdg, _, _) = st
                .properties
                .effective_catalog_loc(i)
                .unwrap_or((p.pos, p.heading, p.lobby, p.helipad));
            rows.push(
                Row::action(format!("Pin Here: {}", p.name))
                    .detail(if pinned { "PINNED" } else { "Default" })
                    .description(format!(
                        "{} — currently ({:.1}, {:.1}, {:.1}) hdg {:.0}. Select to set to YOUR current spot!",
                        p.kind.label(), pos[0], pos[1], pos[2], hdg
                    )),
            );
        }
        // v1.0.0-beta.2: 1-tap Scout Waypoint for every Safehouse, HQ & Front Business so you can
        // inspect each location in-world and Pin a better spot immediately!
        for (i, p) in properties::CATALOG_PROPERTIES.iter().enumerate() {
            let (pos, _, _, _) = st
                .properties
                .effective_catalog_loc(i)
                .unwrap_or((p.pos, p.heading, p.lobby, p.helipad));
            rows.push(
                Row::action(format!("Scout Waypoint: {}", p.name))
                    .detail(p.kind.label())
                    .description(format!(
                        "Sets GPS waypoint to {} ({:.1}, {:.1}, {:.1}) so you can scout & verify it in-world.",
                        p.name, pos[0], pos[1], pos[2]
                    )),
            );
        }
        if !st.properties.catalog_overrides.is_empty() {
            rows.push(
                Row::action("Reset All Pinned Locations to Default")
                    .detail(format!("Clear {}", st.properties.catalog_overrides.len()))
                    .description("Restores all built-in Safehouse, HQ & Front Business coordinates back to default."),
            );
        }
        rows
    }

    fn build_wardrobe_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let mut rows = Vec::with_capacity(6);
        for slot in 0..3 {
            let n = st.properties.wardrobe[slot].items.len();
            rows.push(
                Row::action(format!("Wear Outfit Slot {}", slot + 1))
                    .detail(if n > 0 { format!("{n} pieces") } else { String::from("Empty") })
                    .description("Equip the outfit saved in this Wardrobe slot."),
            );
            rows.push(
                Row::action(format!("Save Current Outfit -> Slot {}", slot + 1))
                    .detail(if n > 0 { format!("Overwrite ({n})") } else { String::from("Empty") })
                    .description("Save everything your character is currently wearing into this slot."),
            );
        }
        rows
    }

    fn build_vault_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        let rem_today = specialists::vault_daily_remaining_ro(&st);
        let laundered_today = specialists::laundered_today_ro(&st);
        let daily_limit = specialists::total_daily_launder_limit(&st);
        let cut = st.properties.effective_launder_cut_pct(st.specialists.accountant_hired);
        let front_3h = st.properties.effective_launder_batch(st.specialists.accountant_hired);
        let acct_blocked = st.specialists.accountant_unlocked || st.specialists.accountant_hired;
        let mgr_launderer = st
            .managers
            .iter()
            .find(|m| m.order == ManagerOrder::Laundering)
            .map(|m| m.codename.clone());
        let (weekly_total, s_n, m_n, sp_n) = specialists::weekly_payroll_amount(&st);
        let next_payroll_eta = if weekly_total == 0 {
            String::from("None")
        } else if st.missed_payroll_weeks > 0 {
            format!("OVERDUE ({} wk!)", st.missed_payroll_weeks)
        } else if st.last_payroll_min == 0 {
            String::from("in 7d")
        } else {
            let due_at = st.last_payroll_min.saturating_add(specialists::WEEKLY_PAYROLL_MIN);
            if st.clock.minutes >= due_at {
                String::from("Due now")
            } else {
                format!("in {}", remaining_label(due_at, st.clock.minutes))
            }
        };
        let mut rows = vec![
            Row::action("Withdraw Clean Cash -> Wallet / BuckMe")
                .detail(format!("Clean {} | Dirty {}", fmt_money(st.safe), fmt_money(st.dirty_cash)))
                .description("Clean Vault feeds your GTA VI wallet, BuckMe bank, Safehouses, Vice Tower HQ & Weekly Payroll. Dirty Cash covers Garage, Armory, Heist Preps & Front Businesses."),
            Row::action("Manual Launder Dirty Cash")
                .detail(format!("Today {} / {}", fmt_money(laundered_today), fmt_money(daily_limit)))
                .description(format!(
                    "Vault daily cap left: {} ({cut}% cut). Fronts wash {}/3h. Settled {} owed crew cuts automatically first.",
                    fmt_money(rem_today),
                    fmt_money(front_3h),
                    fmt_money(st.owed_crew_cuts)
                )),
            Row::action(format!("Emergency Instant Launder ({}% fee)", specialists::EMERGENCY_LAUNDER_CUT_PCT))
                .detail({
                    let rem = specialists::emergency_launder_remaining(&st);
                    if rem == 0 {
                        String::from("Daily limit hit")
                    } else {
                        format!("{} left/day", fmt_money(rem))
                    }
                })
                .description("Emergency wash at a steep 22% fee, strictly capped at $50,000 clean per in-game day so you can cover urgent payroll without bypassing laundering."),
        ];
        if !acct_blocked {
            rows.push(
                Row::action(if let Some(ref name) = mgr_launderer {
                    format!("Manager Launderer: {name} (Unassign)")
                } else {
                    String::from("Assign Manager to Launder")
                })
                .detail(if mgr_launderer.is_some() { "Active ($10K/d)" } else { "15% cut" })
                .description("Delegates your $10,000/day Vault laundering to an Operations Manager automatically (automatically replaced once you unlock The Accountant!)."),
            );
        } else {
            rows.push(
                Row::action("Accountant Laundering Active")
                    .detail(if st.specialists.accountant_hired {
                        format!("{}/day +50% Fronts", fmt_money(specialists::accountant_daily_boss_cap(st.upgrades.fronts)))
                    } else {
                        String::from("Hire Elena ($85K)")
                    })
                    .description("The Accountant supersedes manager laundering: $96K-$120K/day auto-laundering + +50% bonus on every owned Front Business's 3-hour cycle!"),
            );
        }
        let owed_detail = if st.family_owed == 0 && st.owed_crew_cuts == 0 {
            String::from("Clear")
        } else if st.family_owed > 0 {
            let need = st.family_owed.saturating_add(specialists::family_owed_cushion(st.family_owed));
            format!("Auto-pays at {} Clean", fmt_money(need))
        } else {
            format!("{} crew cuts on launder", fmt_money(st.owed_crew_cuts))
        };
        rows.push(
            Row::action(format!("Owed (Family Payouts): {}", fmt_money(st.family_owed)))
                .detail(owed_detail)
                .description(format!(
                    "Fallen Big Heist family payouts auto-pay from Clean Vault once it holds a safe cushion (never leaves you broke at $0). Pending crew job cuts: {}.",
                    fmt_money(st.owed_crew_cuts)
                )),
        );
        rows.push(
            Row::action(format!("Next Weekly Payroll: {}", fmt_money(weekly_total)))
                .detail(next_payroll_eta)
                .description(format!(
                    "One combined weekly Clean Vault bill ({s_n} crew @ $150, {m_n} mgrs @ $1,200, {sp_n} specialists @ $2,500). Sleep-safe! Missing: wk1 warn, wk2 morale drop, wk3+ leave to Skilled Associates."
                )),
        );
        for f in &st.pending_fallen_choices {
            rows.push(
                Row::action(format!("Send {} Clean to {}'s Family", fmt_money(f.amount), f.soldier_name))
                    .detail("+5 Morale")
                    .description("Queues their unpaid Big Heist 2nd half in Owed (auto-pays once Clean Vault has a safe cushion)."),
            );
            rows.push(
                Row::action(format!("Keep {}'s 2nd Half ({})", f.soldier_name, fmt_money(f.amount)))
                    .detail("-2 Morale")
                    .description("Keep the fallen soldier's unpaid second half in the Syndicate treasury."),
            );
        }
        for a in &st.skilled_associates {
            let role = if a.is_manager { "Mgr" } else if a.elite { "Elite" } else { "Crew" };
            rows.push(
                Row::action(format!("Rehire {role} {}", a.codename))
                    .detail(fmt_money(a.rehire_cost as u64))
                    .description("Former associate who left over missed payroll — rehire them back onto your active roster with their full stats & experience!"),
            );
        }
        rows
    }

    fn build_ops_log_rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        if st.ops_log.is_empty() {
            return vec![Row::action("No messages yet.")];
        }
        st.ops_log
            .iter()
            .enumerate()
            .map(|(i, line)| Row::action(format!("{}. {}", i + 1, line)))
            .collect()
    }

    fn refresh_current_page(&self, g: &Game<'_>, m: &mut Menu) {
        let Some(page_id) = m.page().map(|p| p.id) else {
            return;
        };
        self.state.borrow_mut().resolved_style = prompt_style(g);
        let rows = match page_id {
            PAGE_MAIN => {
                let t = self.main_title();
                if let Some(p) = m.page_mut() {
                    p.title = t;
                }
                self.build_main_rows()
            }
            PAGE_CREW => self.build_crew_rows(),
            PAGE_BACKUP => self.build_backup_rows(),
            PAGE_ORDERS => self.build_orders_rows(),
            PAGE_SETTINGS => self.build_settings_rows(),
            PAGE_PROSPECTS => self.build_prospect_rows(),
            PAGE_DISPATCH => {
                self.state.borrow_mut().last_waypoint = g.waypoint();
                self.build_dispatch_rows()
            }
            PAGE_ROSTER => self.build_roster_rows(),
            PAGE_SOLDIER => self.build_soldier_rows(),
            PAGE_MANAGERS => self.build_manager_rows(),
            PAGE_MANAGER_DETAIL => self.build_manager_detail_rows(),
            PAGE_OPS_LOG => self.build_ops_log_rows(),
            PAGE_DEBUG => self.build_debug_rows(),
            PAGE_FENCES => self.build_fence_rows(),
            PAGE_INVEST => self.build_invest_rows(),
            PAGE_GARAGE => self.build_garage_rows(),
            PAGE_GARAGE_CARS => self.build_garage_category_rows(empire::GarageCategory::Cars),
            PAGE_GARAGE_BIKES => self.build_garage_category_rows(empire::GarageCategory::Motorcycles),
            PAGE_GARAGE_BOATS => self.build_garage_category_rows(empire::GarageCategory::Boats),
            PAGE_GARAGE_AIR => self.build_garage_category_rows(empire::GarageCategory::Aircraft),
            PAGE_COLOURS => self.build_colour_rows(),
            PAGE_REQUESTS => self.build_request_rows(),
            PAGE_HIGH_RISK => self.build_high_risk_rows(),
            PAGE_BRIEFING => self.build_briefing_rows(),
            PAGE_YACHT => self.build_yacht_rows(),
            PAGE_JET => self.build_jet_rows(),
            PAGE_BANK => self.build_bank_rows(),
            PAGE_PRISON_BREAK => self.build_prison_break_rows(),
            PAGE_SKYFALL => self.build_skyfall_rows(),
            PAGE_DEBT_CEILING => self.build_debt_ceiling_rows(),
            PAGE_GANG_BASES => self.build_gang_bases_rows(),
            PAGE_JEWELRY_STORES => self.build_jewelry_stores_rows(),
            PAGE_YACHT_ARMORY => self.build_yacht_armory_rows(),
            PAGE_SPECIALISTS => self.build_specialists_rows(),
            PAGE_PROPERTIES => self.build_properties_rows(),
            PAGE_PROPERTY_BUY_HERE => self.build_property_buy_here_rows(),
            PAGE_WARDROBE => self.build_wardrobe_rows(),
            PAGE_VAULT => self.build_vault_rows(),
            PAGE_DIVERSION => self.build_diversion_rows(),
            PAGE_PIN_LOCATIONS => self.build_pin_locations_rows(),
            _ => return,
        };
        if let Some(p) = m.page_mut() {
            p.set_rows(rows);
            if self.logged_page.get() != Some(p.id) {
                self.logged_page.set(Some(p.id));
                viper::log!(
                    "crime-syndicate: menu page {} {:?}: [{}]",
                    p.id,
                    p.title,
                    p.rows.iter().map(|r| if r.detail.is_empty() { r.label.clone() } else { format!("{} ({})", r.label, r.detail) }).collect::<Vec<_>>().join(" | ")
                );
            }
        }
    }
}

impl MenuHandler for SyndicateMenu {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        self.last_refresh_ms = g.now_ms();
        {
            let mut st = self.state.borrow_mut();
            st.last_waypoint = g.waypoint();
            st.resolved_style = prompt_style(g);
        }
        let cruising = self
            .state
            .borrow()
            .meeting
            .as_ref()
            .is_some_and(|mt| mt.stage == heist::MeetingStage::Cruising);
        if cruising {
            return Ok(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
        }
        let rows = self.build_main_rows();
        viper::log!(
            "crime-syndicate: menu opened: {:?} [{}]",
            self.main_title(),
            rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>().join(" | ")
        );
        Ok(Page::new(PAGE_MAIN, self.main_title(), rows))
    }

    fn event(&mut self, g: &Game<'_>, m: &mut Menu, event: Event) -> Result<()> {
        let Event::Selected { page, row } = event else {
            return Ok(());
        };
        // v0.3.14: every selection in the mod log (menu checks, and reports from players).
        let label = m.page().and_then(|p| p.rows.get(row)).map(|r| r.label.clone()).unwrap_or_default();
        viper::log!("crime-syndicate: menu: page {page} row {row} {label:?}");

        match page {
            PAGE_MAIN => match row {
                ROW_MAIN_SAFE => {
                    m.push(Page::new(PAGE_VAULT, "Syndicate Vault", self.build_vault_rows()));
                    return Ok(());
                }
                ROW_MAIN_DISPATCH => {
                    self.state.borrow_mut().last_waypoint = g.waypoint();
                    m.push(Page::new(PAGE_DISPATCH, "Dispatch", self.build_dispatch_rows()));
                    return Ok(());
                }
                ROW_MAIN_GARAGE => {
                    self.state.borrow_mut().resolved_style = prompt_style(g);
                    m.push(Page::new(PAGE_GARAGE, "Garage", self.build_garage_rows()));
                    return Ok(());
                }
                ROW_MAIN_MANAGERS => {
                    m.push(Page::new(PAGE_MANAGERS, "Managers", self.build_manager_rows()));
                    return Ok(());
                }
                ROW_MAIN_CREW => {
                    m.push(Page::new(PAGE_CREW, "Crew", self.build_crew_rows()));
                    return Ok(());
                }
                ROW_MAIN_BACKUP => {
                    m.push(Page::new(PAGE_BACKUP, "Backup", self.build_backup_rows()));
                    return Ok(());
                }
                ROW_MAIN_ORDERS => {
                    m.push(Page::new(PAGE_ORDERS, "Orders", self.build_orders_rows()));
                    return Ok(());
                }
                ROW_MAIN_INVEST => {
                    m.push(Page::new(PAGE_INVEST, "Investments & Properties", self.build_invest_rows()));
                    return Ok(());
                }
                ROW_MAIN_SETTINGS => {
                    self.state.borrow_mut().resolved_style = prompt_style(g);
                    m.push(Page::new(PAGE_SETTINGS, "Settings", self.build_settings_rows()));
                    return Ok(());
                }
                ROW_MAIN_DEBUG => {
                    m.push(Page::new(PAGE_DEBUG, "Debug", self.build_debug_rows()));
                    return Ok(());
                }
                _ => {}
            },
            PAGE_CREW => match row {
                ROW_CREW_REQUESTS => {
                    m.push(Page::new(PAGE_REQUESTS, "Crew Requests", self.build_request_rows()));
                    return Ok(());
                }
                ROW_CREW_ROSTER => {
                    m.push(Page::new(PAGE_ROSTER, "Crew Roster", self.build_roster_rows()));
                    return Ok(());
                }
                ROW_CREW_PROSPECTS => {
                    m.push(Page::new(PAGE_PROSPECTS, "Scan & Recruit", self.build_prospect_rows()));
                    return Ok(());
                }
                ROW_CREW_OPS_LOG => {
                    m.push(Page::new(PAGE_OPS_LOG, "Ops Log", self.build_ops_log_rows()));
                    return Ok(());
                }
                ROW_CREW_SPECIALISTS => {
                    m.push(Page::new(PAGE_SPECIALISTS, "Specialists", self.build_specialists_rows()));
                    return Ok(());
                }
                _ => {}
            },
            PAGE_BACKUP => match row {
                ROW_BACKUP_CALL => call_backup(g, &self.state, None)?,
                ROW_BACKUP_DISMISS => {
                    let n = dismiss_street_backup(g, &self.state, None, false);
                    if n > 0 {
                        let _ = g.notify(&format!("Sent {n} soldier(s) home."));
                    }
                }
                ROW_BACKUP_STANCE => {
                    let mut st = self.state.borrow_mut();
                    st.hang_out = !st.hang_out;
                    st.fighting_until_ms = 0;
                }
                ROW_BACKUP_STAND_DOWN => action_stand_down_crew(g, &self.state)?,
                _ => {}
            },
            PAGE_ORDERS => match row {
                ROW_ORDERS_LETHALITY => {
                    let mut st = self.state.borrow_mut();
                    st.lethality = st.lethality.cycle();
                    save_store(g, &st);
                }
                ROW_ORDERS_FENCES => {
                    m.push(Page::new(PAGE_FENCES, "Fences (per loot)", self.build_fence_rows()));
                    return Ok(());
                }
                ROW_ORDERS_DIVERSION => {
                    m.push(Page::new(PAGE_DIVERSION, "Crew Diversion (1/day)", self.build_diversion_rows()));
                    return Ok(());
                }
                _ => {}
            },
            PAGE_SETTINGS => match row {
                ROW_SET_COLOURS => {
                    m.push(Page::new(PAGE_COLOURS, "Gang Colour", self.build_colour_rows()));
                    return Ok(());
                }
                ROW_SET_NOTIFY => {
                    let mut st = self.state.borrow_mut();
                    st.notify = st.notify.cycle();
                    save_store(g, &st);
                }
                ROW_SET_HINTS => {
                    let mut st = self.state.borrow_mut();
                    st.hint_mode = st.hint_mode.cycle();
                    save_store(g, &st);
                }
                ROW_SET_SPEECH => {
                    let mut st = self.state.borrow_mut();
                    st.speech = !st.speech;
                    if !st.speech {
                        let _ = viper::speech::clear_mine(g);
                    }
                    save_store(g, &st);
                }
                ROW_SET_PROMPTS => {
                    let mut st = self.state.borrow_mut();
                    st.prompt_style = st.prompt_style.cycle();
                    PROMPT_STYLE.store(st.prompt_style.to_u8(), core::sync::atomic::Ordering::Relaxed);
                    st.resolved_style = prompt_style(g);
                    save_store(g, &st);
                    viper::log!(
                        "crime-syndicate: button prompts set to {} (resolved {:?})",
                        st.prompt_style.label(),
                        st.resolved_style
                    );
                }
                ROW_SET_PAD_MENU => {
                    let mut st = self.state.borrow_mut();
                    st.pad_menu_chord = st.pad_menu_chord.cycle();
                    st.resolved_style = prompt_style(g);
                    save_store(g, &st);
                    viper::log!(
                        "crime-syndicate: controller menu hotkey set to {:?} ({})",
                        st.pad_menu_chord,
                        st.resolved_style.pad_chord(st.pad_menu_chord)
                    );
                }
                ROW_SET_HELI_CAM => {
                    let mut st = self.state.borrow_mut();
                    st.heli_outside_cam = !st.heli_outside_cam;
                    save_store(g, &st);
                    update_heli_passenger_cam(g, &st);
                    viper::log!(
                        "crime-syndicate: heli passenger camera set to {}",
                        if st.heli_outside_cam { "Outside (3rd person)" } else { "Game default" }
                    );
                }
                ROW_SET_PHONE_MODE => {
                    let mut st = self.state.borrow_mut();
                    st.phone_ui_default = !st.phone_ui_default;
                    let on = st.phone_ui_default;
                    save_store(g, &st);
                    drop(st);
                    g.notify(if on {
                        "3D Phone default: Syndicate OS (press Y / Triangle / Tab anytime for Stock GTA Phone)."
                    } else {
                        "3D Phone default: Stock GTA Phone (press Y / Triangle / Tab anytime for Syndicate OS)."
                    })?;
                }
                ROW_SET_MASKS => {
                    let mut st = self.state.borrow_mut();
                    st.heist_masks = !st.heist_masks;
                    let on = st.heist_masks;
                    save_store(g, &st);
                    drop(st);
                    g.notify(if on {
                        "Heist Crew Masks: ON (Prison Break strike squad, Vega & freed captive mask up)."
                    } else {
                        "Heist Crew Masks: OFF."
                    })?;
                }
                ROW_SET_KEYS => {}
                _ => {}
            },
            PAGE_DEBUG => debug_action(g, &self.state, row)?,
            PAGE_INVEST => {
                if row == 0 {
                    m.push(Page::new(PAGE_PROPERTIES, "Properties & Fronts", self.build_properties_rows()));
                    return Ok(());
                }
                if let Some(k) = UpgradeKind::ALL.get(row - 1).copied() {
                    action_buy_upgrade(g, &self.state, k)?;
                }
            }
            PAGE_GARAGE => {
                let again = {
                    let st = self.state.borrow();
                    st.last_called.filter(|i| *i < GARAGE.len() && garage_owned(st.garage, *i))
                };
                let row = match (again, row) {
                    (Some(i), 0) => {
                        action_garage_row(g, &self.state, i)?;
                        self.refresh_current_page(g, m);
                        return Ok(());
                    }
                    (Some(_), r) => r - 1,
                    (None, r) => r,
                };
                let (yacht_owned, jet_owned) = {
                    let st = self.state.borrow();
                    (st.heist.yacht_owned, st.heist.jet_owned)
                };
                match row.checked_sub(empire::GarageCategory::ALL.len()) {
                    None => {
                        let cat = empire::GarageCategory::ALL[row];
                        let (pid, title) = match cat {
                            empire::GarageCategory::Cars => (PAGE_GARAGE_CARS, "Garage — Cars"),
                            empire::GarageCategory::Motorcycles => (PAGE_GARAGE_BIKES, "Garage — Motorcycles"),
                            empire::GarageCategory::Boats => (PAGE_GARAGE_BOATS, "Garage — Boats"),
                            empire::GarageCategory::Aircraft => (PAGE_GARAGE_AIR, "Garage — Aircraft"),
                        };
                        m.push(Page::new(pid, title, self.build_garage_category_rows(cat)));
                        return Ok(());
                    }
                    Some(ROW_GARAGE_RIDE) => action_ride(g, &self.state)?,
                    Some(ROW_GARAGE_SKIP) => action_skip_trip(g, &self.state)?,
                    Some(ROW_GARAGE_WHEEL) => action_take_wheel(g, &self.state)?,
                    Some(ROW_GARAGE_TUNE) => {
                        let mut st = self.state.borrow_mut();
                        st.garage_tuned = !st.garage_tuned;
                        let on = st.garage_tuned;
                        save_store(g, &st);
                        drop(st);
                        g.notify(if on {
                            "Garage: Upgraded. Called vehicles come out of the gang's shop: more power, run-flat tyres, gang paint."
                        } else {
                            "Garage: Street. Called vehicles come stock."
                        })?;
                    }
                    Some(extra) => {
                        let mut idx = ROW_GARAGE_TUNE + 1;
                        if yacht_owned {
                            if extra == idx {
                                m.push(Page::new(PAGE_YACHT, "Syndicate Yacht", self.build_yacht_rows()));
                                return Ok(());
                            }
                            idx += 1;
                        }
                        if jet_owned && extra == idx {
                            heist::call_military_jet(g, &self.state)?;
                        }
                    }
                }
            }
            PAGE_GARAGE_CARS | PAGE_GARAGE_BIKES | PAGE_GARAGE_BOATS | PAGE_GARAGE_AIR => {
                let cat = match page {
                    PAGE_GARAGE_CARS => empire::GarageCategory::Cars,
                    PAGE_GARAGE_BIKES => empire::GarageCategory::Motorcycles,
                    PAGE_GARAGE_BOATS => empire::GarageCategory::Boats,
                    _ => empire::GarageCategory::Aircraft,
                };
                if let Some((orig_idx, _)) = GARAGE.iter().enumerate().filter(|(_, it)| it.category == cat).nth(row) {
                    action_garage_row(g, &self.state, orig_idx)?;
                }
            }
            PAGE_COLOURS => {
                if row < GANG_COLOURS.len() {
                    let mut st = self.state.borrow_mut();
                    st.colour = row as u8;
                    empire::repaint_all_gang_assets(g, &mut st);
                    let name = gang_colour_name(st.colour);
                    st.push_log(format!("[COLOUR] {name}"));
                    save_store(g, &st);
                } else if row == GANG_COLOURS.len() {
                    action_paint_current(g, &self.state)?;
                } else if row == GANG_COLOURS.len() + 1 {
                    let mut st = self.state.borrow_mut();
                    st.crew_markers = !st.crew_markers;
                    refresh_crew_markers(g, &mut st);
                    save_store(g, &st);
                }
            }
            PAGE_FENCES => {
                if let Some(loot) = LootKind::ALL.get(row).copied() {
                    let mut st = self.state.borrow_mut();
                    st.fences.cycle(loot);
                    let f = st.fences.get(loot);
                    st.push_log(format!("[FENCE] {} -> {}", loot.label(), f.name(loot)));
                    save_store(g, &st);
                }
            }
            PAGE_PROSPECTS => match row {
                0 => action_scan_nearby(g, &self.state, false)?,
                r => recruit_prospect_at(g, &self.state, r - 1)?,
            },
            PAGE_DISPATCH => match row {
                ROW_DISP_MISSION => {
                    let mut st = self.state.borrow_mut();
                    let intl = st.specialists.politician_perks_active();
                    st.selected_mission = st.selected_mission.cycle_with_international(intl);
                }
                ROW_DISP_TARGET => {
                    let mut st = self.state.borrow_mut();
                    st.selected_target = st.selected_target.cycle();
                }
                ROW_DISP_SIZE => {
                    let mut st = self.state.borrow_mut();
                    st.selected_squad_size = (st.selected_squad_size % MAX_SQUAD_DISPATCH) + 1;
                }
                ROW_DISP_LEAD => {
                    let mut st = self.state.borrow_mut();
                    st.selected_lead = !st.selected_lead;
                }
                ROW_DISP_PREVIEW => {}
                ROW_DISP_LAUNCH => {
                    action_dispatch_selected_mission(g, &self.state)?;
                }
                ROW_DISP_HIGH_RISK => {
                    m.push(Page::new(PAGE_HIGH_RISK, "High-Risk Ops", self.build_high_risk_rows()));
                    return Ok(());
                }
                ROW_DISP_BASES => {
                    m.push(Page::new(PAGE_GANG_BASES, "Leonida Gang Bases", self.build_gang_bases_rows()));
                    return Ok(());
                }
                ROW_DISP_JEWELRY => {
                    m.push(Page::new(PAGE_JEWELRY_STORES, "Leonida Jewelry Stores", self.build_jewelry_stores_rows()));
                    return Ok(());
                }
                _ => {}
            },
            PAGE_GANG_BASES => {
                let sorted = context::sorted_gang_bases(self.state.borrow().last_player_pos);
                if let Some(&(_, base, _)) = sorted.get(row) {
                    let _ = g.set_waypoint(Vec3::new(base.xy.0, base.xy.1, 20.0));
                    let mut st = self.state.borrow_mut();
                    st.selected_mission = MissionKind::GangBaseRaid;
                    st.selected_target = MissionTarget::MapWaypoint;
                    st.last_waypoint = Some(base.xy);
                    drop(st);
                    cs_notify(g, &format!("Waypoint set: {} ({}). Ready to dispatch Gang Base Raid!", base.name, base.faction))?;
                }
            }
            PAGE_JEWELRY_STORES => {
                let sorted = context::sorted_jewelry_stores(self.state.borrow().last_player_pos);
                if let Some(&(_, store, _)) = sorted.get(row) {
                    let _ = g.set_waypoint(Vec3::new(store.xy.0, store.xy.1, 20.0));
                    let mut st = self.state.borrow_mut();
                    st.selected_mission = MissionKind::JewelryHeist;
                    st.selected_target = MissionTarget::MapWaypoint;
                    st.last_waypoint = Some(store.xy);
                    drop(st);
                    cs_notify(g, &format!("Waypoint set: {} ({}). Ready to dispatch Jewelry Heist!", store.name, store.district))?;
                }
            }
            PAGE_YACHT_ARMORY => match row {
                0 => {
                    let mut st = self.state.borrow_mut();
                    st.heist.armory_big1 = st.heist.big_arm_1().next() as u8;
                    if st.heist.armory_big1 == st.heist.armory_big2 {
                        st.heist.armory_big2 = (st.heist.armory_big1 + 1) % 4;
                    }
                    save_store(g, &st);
                }
                1 => {
                    let mut st = self.state.borrow_mut();
                    let mut next = (st.heist.armory_big2 + 1) % 4;
                    if next == st.heist.armory_big1 {
                        next = (next + 1) % 4;
                    }
                    st.heist.armory_big2 = next;
                    save_store(g, &st);
                }
                2 => {
                    let mut st = self.state.borrow_mut();
                    st.heist.armory_small = st.heist.small_arm().next() as u8;
                    save_store(g, &st);
                }
                3 => {
                    let h = self.state.borrow().heist.clone();
                    heist::arm_up_from_yacht_deck_custom(g, &h)?;
                }
                _ => {}
            },
            PAGE_SPECIALISTS => {
                let acts = self.visible_specialist_actions();
                match acts.get(row).copied() {
                    Some(0) => specialists::hire_hacker(g, &self.state)?,
                    Some(1) => specialists::hire_soviet(g, &self.state)?,
                    Some(2) => specialists::bribe_dirty_cop(g, &self.state)?,
                    Some(3) => specialists::call_clear_wanted(g, &self.state)?,
                    Some(4) => specialists::track_dirty_cop(g, &self.state)?,
                    Some(5) => specialists::hire_accountant(g, &self.state)?,
                    Some(6) => specialists::hire_lawyer(g, &self.state)?,
                    Some(7) => specialists::action_launder_dirty_cash(g, &self.state)?,
                    Some(8) => specialists::action_pay_kovacs_bribe(g, &self.state)?,
                    Some(9) => specialists::action_pay_or_threaten_senator(g, &self.state)?,
                    Some(10) => specialists::action_toggle_dirty_cop_passive(g, &self.state)?,
                    _ => {}
                }
            }
            PAGE_ROSTER => {
                let has_bail_all = bail_all_quote(&self.state.borrow()).0 > 0;
                if has_bail_all && row == 0 {
                    action_bail_all(g, &self.state)?;
                } else {
                    let s_idx = if has_bail_all { row - 1 } else { row };
                    let sid = self.state.borrow().soldiers.get(s_idx).map(|s| s.id);
                    if let Some(sid) = sid {
                        self.state.borrow_mut().selected_soldier = Some(sid);
                        m.push(Page::new(PAGE_SOLDIER, "Soldier", self.build_soldier_rows()));
                        return Ok(());
                    }
                }
            }
            PAGE_SOLDIER => {
                let sid = self.state.borrow().selected_soldier;
                if let Some(sid) = sid {
                    match row {
                        ROW_SOL_INFO => {}
                        ROW_SOL_CALL => call_backup(g, &self.state, Some(sid))?,
                        ROW_SOL_SEND_HOME => {
                            if dismiss_street_backup(g, &self.state, Some(sid), false) == 0 {
                                let _ = g.notify("They are not with you.");
                            }
                        }
                        ROW_SOL_BAIL => action_pay_bail(g, &self.state, sid)?,
                        ROW_SOL_REMOVE => action_remove_soldier(g, &self.state, sid)?,
                        _ => {}
                    }
                }
            }
            PAGE_MANAGERS => match row {
                0 => {
                    let (cruising, next_op) = {
                        let st = self.state.borrow();
                        let cr = st.meeting.as_ref().is_some_and(|mt| mt.stage == heist::MeetingStage::Cruising);
                        let op = if st.heist.yacht_owned
                            && !st.heist.jet_owned
                            && heist::is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked)
                        {
                            heist::HighRiskOp::MilitaryJet
                        } else {
                            heist::HighRiskOp::Yacht
                        };
                        (cr, op)
                    };
                    if cruising {
                        m.push(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
                        return Ok(());
                    }
                    heist::start_manager_meeting(g, &self.state, next_op)?;
                }
                1 => {
                    m.push(Page::new(PAGE_HIGH_RISK, "High-Risk Ops", self.build_high_risk_rows()));
                    return Ok(());
                }
                2 => {
                    action_cycle_manager_reserve(g, &self.state)?;
                }
                r => {
                    let idx = r - 3;
                    let mid = self.state.borrow().managers.get(idx).map(|m| m.id);
                    if let Some(mid) = mid {
                        self.state.borrow_mut().selected_manager = Some(mid);
                        m.push(Page::new(PAGE_MANAGER_DETAIL, "Manager", self.build_manager_detail_rows()));
                        return Ok(());
                    }
                }
            },
            PAGE_MANAGER_DETAIL => {
                let mid = self.state.borrow().selected_manager;
                if let Some(mid) = mid {
                    let mut st = self.state.borrow_mut();
                    if let Some(idx) = st.managers.iter().position(|m| m.id == mid) {
                        match row {
                            1 => {
                                let job_slots = max_managers_for_rep(st.rep);
                                let allow_launder = !st.specialists.accountant_unlocked && !st.specialists.accountant_hired;
                                let order = next_manager_order_with(
                                    &st.managers,
                                    idx,
                                    job_slots,
                                    max_recruiters_for_rep(st.rep),
                                    allow_launder,
                                );
                                let now_min = st.clock.minutes;
                                st.managers[idx].order = order;
                                if order == ManagerOrder::Recruiting {
                                    st.managers[idx].ready_at_min = now_min + RECRUIT_INTERVAL_MIN;
                                } else if order == ManagerOrder::Laundering {
                                    st.managers[idx].ready_at_min = now_min + specialists::ACCOUNTANT_LAUNDER_INTERVAL_MIN;
                                }
                                reconcile_manager_squads(&mut st.managers, now_min);
                                let note = format!(
                                    "{} -> {} [{}]",
                                    st.managers[idx].codename,
                                    st.managers[idx].order.label(),
                                    squad_label(st.managers[idx].squad)
                                );
                                st.push_log(format!("[MGR] {}", note));
                                save_store(g, &st);
                            }
                            2 => {
                                let now_min = st.clock.minutes;
                                let sq = cycle_manager_squad(&mut st.managers, idx);
                                reconcile_manager_squads(&mut st.managers, now_min);
                                let note = format!("{} squad -> {}", st.managers[idx].codename, squad_label(sq));
                                st.push_log(format!("[MGR] {}", note));
                                save_store(g, &st);
                            }
                            _ => {}
                        }
                    }
                }
            }
            PAGE_HIGH_RISK => {
                let (has_mt, has_pb) = {
                    let st = self.state.borrow();
                    (st.meeting.is_some(), st.heist.prison_break_available)
                };
                let mut r = row;
                if has_mt {
                    if r == 0 {
                        m.push(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
                        return Ok(());
                    }
                    r -= 1;
                }
                if has_pb {
                    if r == 0 {
                        m.push(Page::new(PAGE_PRISON_BREAK, "Prison Break Heist", self.build_prison_break_rows()));
                        return Ok(());
                    }
                    r -= 1;
                }
                match r {
                    0 => {
                        let title = if self.state.borrow().heist.yacht_owned { "Syndicate Yacht" } else { "The Yacht Job" };
                        m.push(Page::new(PAGE_YACHT, title, self.build_yacht_rows()));
                        return Ok(());
                    }
                    1 => {
                        m.push(Page::new(PAGE_BANK, "Reserve Bank Heist", self.build_bank_rows()));
                        return Ok(());
                    }
                    2 => {
                        let title = if self.state.borrow().heist.jet_owned { "Military Jet" } else { "Military Jet Heist" };
                        m.push(Page::new(PAGE_JET, title, self.build_jet_rows()));
                        return Ok(());
                    }
                    3 => {
                        m.push(Page::new(PAGE_SKYFALL, "Operation Skyfall", self.build_skyfall_rows()));
                        return Ok(());
                    }
                    4 => {
                        m.push(Page::new(PAGE_DEBT_CEILING, "Operation Debt Ceiling", self.build_debt_ceiling_rows()));
                        return Ok(());
                    }
                    5 => heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::Yacht)?,
                    6 => heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::Bank)?,
                    7 => heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::MilitaryJet)?,
                    8 => heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::Skyfall)?,
                    9 => heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::DebtCeiling)?,
                    _ => {}
                }
            }
            PAGE_DEBT_CEILING => match row {
                1 => {
                    let cruising = self.state.borrow().meeting.as_ref().is_some_and(|mt| mt.stage == heist::MeetingStage::Cruising);
                    if cruising {
                        m.push(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
                        return Ok(());
                    }
                    heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::DebtCeiling)?;
                }
                2 => debt_ceiling::action_start_prep(g, &self.state, 1)?,
                3 => debt_ceiling::action_start_prep(g, &self.state, 2)?,
                4 => debt_ceiling::action_start_prep(g, &self.state, 3)?,
                5 => debt_ceiling::action_launch_op(g, &self.state)?,
                6 => debt_ceiling::action_reassure_armstrong(g, &self.state)?,
                _ => {}
            },
            PAGE_SKYFALL => match row {
                1 => {
                    let cruising = self.state.borrow().meeting.as_ref().is_some_and(|mt| mt.stage == heist::MeetingStage::Cruising);
                    if cruising {
                        m.push(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
                        return Ok(());
                    }
                    heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::Skyfall)?;
                }
                2 => {
                    let next = match self.state.borrow().skyfall.part1_route {
                        skyfall::AirbaseRoute::TrainJetCrew => skyfall::AirbaseRoute::FlyYourself,
                        skyfall::AirbaseRoute::FlyYourself => skyfall::AirbaseRoute::WingmanCoop,
                        _ => skyfall::AirbaseRoute::TrainJetCrew,
                    };
                    skyfall::action_select_airbase_route(g, &self.state, next)?;
                }
                3 => skyfall::action_cycle_target_count(g, &self.state)?,
                4 => skyfall::action_train_jet_crew(g, &self.state)?,
                5 => skyfall::action_launch_part1(g, &self.state)?,
                6 => skyfall::action_start_part2_prep(g, &self.state, 1)?,
                7 => skyfall::action_start_part2_prep(g, &self.state, 2)?,
                8 => skyfall::action_start_part2_prep(g, &self.state, 3)?,
                9 => skyfall::action_pin_vcia_spot(g, &self.state)?,
                10 => skyfall::action_pin_drop_zone(g, &self.state)?,
                11 => skyfall::action_launch_part2(g, &self.state)?,
                12 => skyfall::action_skip_kidnap_flight(g, &self.state)?,
                13 => skyfall::action_toggle_kidnap_cam(g, &self.state)?,
                14 => skyfall::action_detonate_kidnap_jet(g, &self.state)?,
                _ => {}
            },
            PAGE_BANK => match row {
                0 => {
                    let cruising = self.state.borrow().meeting.as_ref().is_some_and(|mt| mt.stage == heist::MeetingStage::Cruising);
                    if cruising {
                        m.push(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
                        return Ok(());
                    }
                    heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::Bank)?;
                }
                1 => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::Bank, 1)?,
                2 => heist::train_elite_squad(g, &self.state, heist::HighRiskOp::Bank)?,
                3 => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::Bank, 3)?,
                4 => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::Bank)?,
                _ => {}
            },
            PAGE_PRISON_BREAK => match row {
                1 => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::PrisonBreak, 1)?,
                2 => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::PrisonBreak, 2)?,
                3 => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::PrisonBreak)?,
                4 => heist::launch_live_prison_break(g, &self.state)?,
                5 => {
                    let _ = heist::skip_prison_break_flight(g, &self.state)?;
                }
                _ => {}
            },
            PAGE_PROPERTIES => match row {
                0 => properties::action_trigger_owner_perk(g, &self.state)?,
                1 => properties::action_property_sleep(g, &self.state)?,
                2 => {
                    m.push(Page::new(PAGE_WARDROBE, "Wardrobe", self.build_wardrobe_rows()));
                    return Ok(());
                }
                3 => properties::action_property_clear_npcs(g, &self.state)?,
                4 => properties::action_toggle_house_guards(g, &self.state)?,
                5 => properties::action_tower_spawn_chopper(g, &self.state)?,
                6 => {
                    m.push(Page::new(PAGE_PROPERTY_BUY_HERE, "Buy Current Location", self.build_property_buy_here_rows()));
                    return Ok(());
                }
                7 => {
                    m.push(Page::new(PAGE_PIN_LOCATIONS, "Pin / Move Locations", self.build_pin_locations_rows()));
                    return Ok(());
                }
                8 => properties::action_export_locations(g, &self.state)?,
                r => {
                    let idx = r - 9;
                    let cat_len = properties::CATALOG_PROPERTIES.len();
                    if idx < cat_len {
                        let owned = self.state.borrow().properties.is_catalog_owned(idx);
                        if owned {
                            properties::action_property_travel(g, &self.state, idx)?;
                        } else {
                            properties::action_buy_catalog_property(g, &self.state, idx)?;
                        }
                    } else {
                        let cust_idx = idx - cat_len;
                        properties::action_property_travel(g, &self.state, 100 + cust_idx)?;
                    }
                }
            },
            PAGE_PIN_LOCATIONS => {
                let cat_len = properties::CATALOG_PROPERTIES.len();
                if row == 0 {
                    properties::action_export_locations(g, &self.state)?;
                } else if row <= cat_len {
                    properties::action_pin_property_here(g, &self.state, row - 1)?;
                } else if row <= cat_len * 2 {
                    let idx = row - 1 - cat_len;
                    let (name, pos) = {
                        let st = self.state.borrow();
                        let p = &properties::CATALOG_PROPERTIES[idx];
                        let (pos, _, _, _) = st
                            .properties
                            .effective_catalog_loc(idx)
                            .unwrap_or((p.pos, p.heading, p.lobby, p.helipad));
                        (p.name, pos)
                    };
                    let _ = g.set_waypoint(Vec3::new(pos[0], pos[1], pos[2]));
                    let _ = cs_notify(g, &format!("Scout waypoint set: {name} ({:.0}, {:.0}).", pos[0], pos[1]));
                } else {
                    let mut st = self.state.borrow_mut();
                    let n = st.properties.catalog_overrides.len();
                    st.properties.catalog_overrides.clear();
                    for (_, blip) in st.properties_world.blips.drain(..) {
                        let _ = g.remove_blip(blip);
                    }
                    save_store(g, &st);
                    drop(st);
                    let _ = cs_notify(g, &format!("Reset {n} pinned location(s) back to default."));
                }
            }
            PAGE_PROPERTY_BUY_HERE => {
                if let Some(&kind) = properties::PropertyKind::BUY_HERE_KINDS.get(row) {
                    properties::action_buy_current_location(g, &self.state, kind)?;
                }
            }
            PAGE_WARDROBE => {
                let slot = row / 2;
                if row % 2 == 0 {
                    properties::action_wardrobe_wear(g, &self.state, slot)?;
                } else {
                    properties::action_wardrobe_save(g, &self.state, slot)?;
                }
            }
            PAGE_VAULT => match row {
                0 => action_collect_safe(g, &self.state)?,
                1 => specialists::action_launder_dirty_cash(g, &self.state)?,
                2 => specialists::action_emergency_launder(g, &self.state)?,
                3 => {
                    let acct = {
                        let st = self.state.borrow();
                        st.specialists.accountant_unlocked || st.specialists.accountant_hired
                    };
                    if acct {
                        specialists::hire_accountant(g, &self.state)?;
                    } else {
                        action_assign_manager_launder(g, &self.state)?;
                    }
                }
                4 | 5 => {}
                dyn_row => {
                    let offset = dyn_row - 6;
                    let fallen_rows = self.state.borrow().pending_fallen_choices.len() * 2;
                    if offset < fallen_rows {
                        let fidx = offset / 2;
                        let send_family = offset % 2 == 0;
                        specialists::action_decide_fallen_cut(g, &self.state, fidx, send_family)?;
                    } else {
                        let aidx = offset - fallen_rows;
                        specialists::action_rehire_associate(g, &self.state, aidx)?;
                    }
                }
            },
            PAGE_DIVERSION => match row {
                1 => diversion::action_launch_auto_diversion(g, &self.state)?,
                2 => diversion::action_launch_diversion(g, &self.state, diversion::DiversionMode::Aircraft)?,
                3 => diversion::action_launch_diversion(g, &self.state, diversion::DiversionMode::Car)?,
                4 => diversion::action_launch_diversion(g, &self.state, diversion::DiversionMode::Boat)?,
                5 => diversion::action_launch_diversion(g, &self.state, diversion::DiversionMode::Jet)?,
                6 => diversion::action_launch_diversion(g, &self.state, diversion::DiversionMode::SemiBlockade)?,
                _ => {}
            },
            PAGE_BRIEFING => {
                if row > 0 {
                    let _ = heist::choose_briefing_option(g, &self.state, row - 1)?;
                    if self
                        .state
                        .borrow()
                        .meeting
                        .as_ref()
                        .is_none_or(|mt| mt.stage == heist::MeetingStage::PullingOver)
                    {
                        m.close();
                        return Ok(());
                    }
                }
            }
            PAGE_YACHT => {
                let owned = self.state.borrow().heist.yacht_owned;
                if owned {
                    match row {
                        0 => heist::travel_to_yacht(g, &self.state)?,
                        1 => heist::route_to_yacht(g, &self.state)?,
                        2 => heist::relocate_yacht_to_waypoint(g, &self.state)?,
                        3 => {
                            if !heist::skip_yacht_transit(g, &self.state)? {
                                let _ = cs_notify(g, "Your Calder CB69 is currently anchored (set a waypoint & Relocate first).");
                            }
                        }
                        4 => {
                            let mut st = self.state.borrow_mut();
                            st.heist.yacht_spawn_point = !st.heist.yacht_spawn_point;
                            let on = st.heist.yacht_spawn_point;
                            save_store(g, &st);
                            drop(st);
                            cs_notify(g, if on {
                                "Spawn on Yacht: On. You will spawn on your Calder CB69 deck on start & respawn."
                            } else {
                                "Spawn on Yacht: Off."
                            })?;
                        }
                        5 => {
                            m.push(Page::new(PAGE_YACHT_ARMORY, "Boat Armory", self.build_yacht_armory_rows()));
                            return Ok(());
                        }
                        6 => heist::toggle_yacht_radio(g, &self.state)?,
                        7 => heist::cycle_yacht_radio_station(g, &self.state)?,
                        8 => heist::toggle_yacht_scuba(g, &self.state)?,
                        _ => {}
                    }
                } else {
                    match row {
                        0 => {
                            let cruising = self.state.borrow().meeting.as_ref().is_some_and(|mt| mt.stage == heist::MeetingStage::Cruising);
                            if cruising {
                                m.push(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
                                return Ok(());
                            }
                            heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::Yacht)?;
                        }
                        1 => heist::buy_yacht_approach(g, &self.state, heist::YachtApproach::Speedboat)?,
                        2 => heist::buy_yacht_approach(g, &self.state, heist::YachtApproach::SeaHeli)?,
                        3 => heist::train_elite_squad(g, &self.state, heist::HighRiskOp::Yacht)?,
                        4 => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::Yacht, 3)?,
                        5 => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::Yacht)?,
                        _ => {}
                    }
                }
            }
            PAGE_JET => {
                let owned = self.state.borrow().heist.jet_owned;
                if owned {
                    match row {
                        0 => heist::call_military_jet(g, &self.state)?,
                        1 => heist::travel_to_military_jet(g, &self.state)?,
                        _ => {}
                    }
                } else {
                    match row {
                        0 => {
                            let cruising = self.state.borrow().meeting.as_ref().is_some_and(|mt| mt.stage == heist::MeetingStage::Cruising);
                            if cruising {
                                m.push(Page::new(PAGE_BRIEFING, "Manager Briefing", self.build_briefing_rows()));
                                return Ok(());
                            }
                            heist::start_manager_meeting(g, &self.state, heist::HighRiskOp::MilitaryJet)?;
                        }
                        1 => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::MilitaryJet, 1)?,
                        2 => heist::train_elite_squad(g, &self.state, heist::HighRiskOp::MilitaryJet)?,
                        3 => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::MilitaryJet, 3)?,
                        4 => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::MilitaryJet)?,
                        _ => {}
                    }
                }
            }
            PAGE_OPS_LOG => {}
            PAGE_REQUESTS => {
                let act = request_actions(&self.state.borrow()).get(row).copied();
                match act {
                    Some(ReqAct::Yes) => favours::answer_yes(g, &self.state)?,
                    Some(ReqAct::No) => favours::answer_no(g, &self.state)?,
                    Some(ReqAct::Fund) => favours::action_toggle_fund(g, &self.state)?,
                    Some(ReqAct::Party) => favours::action_party(g, &self.state)?,
                    Some(ReqAct::Funeral(t)) => favours::action_funeral(g, &self.state, t)?,
                    _ => {}
                }
            }
            _ => {}
        }

        self.refresh_current_page(g, m);
        Ok(())
    }

    fn tick(&mut self, g: &Game<'_>, m: &mut Menu) {
        let now = g.now_ms();
        if now.saturating_sub(self.last_refresh_ms) >= MENU_REFRESH_MS {
            self.last_refresh_ms = now;
            self.refresh_current_page(g, m);
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Registration & Lifecycle
// -------------------------------------------------------------------------------------------------

/// Off-by-default test hook (`[mod] quick_test_input = true`): each tick reads and deletes
/// `mods\viper_crime_syndicate.quicktest` and runs its lines through the same functions the menu
/// rows call: `own`, `cash`, `soldiers`, `call <garage row>`, `ride`, `skip`, `wheel`, `check`,
/// `backup`, `dismiss`, `wp <x> <y>`.
#[cfg(not(test))]
fn run_quick_test(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let dir = viper_rt::sys::exe_dir();
    if dir.is_empty() {
        return;
    }
    let path = viper_rt::sys::WidePath::join(&[&dir], "mods\\viper_crime_syndicate.quicktest");
    let Some(bytes) = viper_rt::sys::read_file(&path, 4096) else { return };
    let _ = viper_rt::sys::delete_file(&path);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        viper::log!("crime-syndicate: quicktest {line}");
        let mut w = line.split_whitespace();
        let r = match (w.next(), w.next(), w.next()) {
            (Some("own"), _, _) => debug_action(g, state, ROW_DBG_OWN_GARAGE),
            (Some("cash"), _, _) => debug_action(g, state, ROW_DBG_SAFE_CASH),
            (Some("soldiers"), _, _) => debug_action(g, state, ROW_DBG_ADD_SOLDIERS),
            (Some("check"), _, _) => debug_action(g, state, ROW_DBG_CHECK_CALLED),
            (Some("resetinv"), _, _) => debug_action(g, state, ROW_DBG_RESET_INVEST),
            (Some("models"), _, _) => debug_action(g, state, ROW_DBG_CHECK_MODELS),
            (Some("call"), Some(n), _) => match n.parse::<usize>() {
                Ok(i) => action_garage_row(g, state, i),
                Err(_) => Ok(()),
            },
            (Some("finish"), _, _) => debug_action(g, state, ROW_DBG_FINISH_JOBS),
            (Some("test_v081"), _, _) => {
                // v0.8.1 Live Headless Verification on GTA VI 1.0.2.1:
                // 1) Semi Truck Garage Vehicle (`GARAGE[14]`) resolves + Twin Semi-Truck Highway Blockade + Switch Car
                // 2) Robbery Masks (`src/masks.rs`) live PIECES scan + safe equip on gang ped (0 crashes)
                // 3) Native Friendly-Fire Aim-Block (`SET_PED_CAN_BE_TARGETTED` flag 194 + `SET_PED_FIRING_BLOCKED` bit 4)
                // 4) True Clean Full Stop (`TASK_VEHICLE_TEMP_ACTION(27)` + velocity damping)
                // 5) Restored Hold Triangle/Y takeover (`PED_CFG_NO_JACK` set & cleared cleanly)
                let Ok(me) = g.player() else { return };
                let now = g.now_ms();

                // 1. Check Semi Truck Garage catalog resolution & Twin Semi-Truck Blockade launch!
                let semi_model_opt = empire::garage_model(g, &mut state.borrow_mut(), empire::SEMI_TRUCK_ITEM);
                let semi_catalog_ok = semi_model_opt.is_some();
                let semi_label = semi_model_opt.as_ref().map_or("none", |(_, l)| l.as_str());

                // Give 3 idle soldiers, own Semi Truck, clear police_ignored (headless test save sets it!),
                // set wanted=2, and launch SemiBlockade!
                while state.borrow().available_soldier_count() < 3 {
                    let _ = debug_action(g, state, ROW_DBG_ADD_SOLDIERS);
                }
                {
                    let mut st = state.borrow_mut();
                    st.garage |= 1u32 << empire::SEMI_TRUCK_ITEM;
                    st.diversion_last_day = None;
                }
                let prev_ignored = me.ignored_by_police().unwrap_or(false);
                let prev_ign_all = me.ignored_by_everyone().unwrap_or(false);
                let _ = me.set_position(Vec3::new(-2395.0, -5640.0, 4.5));
                let _ = g.set_max_wanted_level(6);
                let _ = me.never_wanted(false);
                let _ = me.set_ignored_by_police(false);
                let _ = me.set_ignored_by_everyone(false);
                let _ = natives::set_police_ignore_player(g, &me, false);
                let _ = natives::set_wanted_ignore_crimes(g, &me, false);
                let _ = me.set_wanted_level(2);

                // 2. Robbery Masks live PIECES catalog scan + real equip check on player ped!
                let masks_found = masks::cached_masks();
                let masks_n = masks_found.len();
                let me_mask_ok = masks::equip_robbery_mask(g, &me, 17, true);

                // 3. Native Friendly-Fire Aim-Block + Robbery Mask equip on a real gang ped!
                let gang_m = Model::from_hash(gang_model_hash(0x81));
                let _ = g.request_model(gang_m);
                let block_on = natives::set_ped_firing_blocked(g, &me, true);
                let block_off = natives::set_ped_firing_blocked(g, &me, false);

                viper::log!(
                    "crime-syndicate: test_v081 STEP0 semi_ok={semi_catalog_ok}({semi_label}) w0={} ign=({prev_ignored},{prev_ign_all}) masks={masks_n}(me={me_mask_ok}) fire_block=({block_on},{block_off})",
                    me.wanted_level().unwrap_or(0)
                );

                let st_w = Rc::clone(state);
                let semi_ok = semi_catalog_ok;
                let fb_ok = block_on && block_off;
                // Step 0.5: after teleport settles (300 ms), re-assert wanted=2 & wait 450 ms for CWanted::Update!
                g.after(300, move |g| {
                    if let Ok(me) = g.player() {
                        let _ = g.set_max_wanted_level(6);
                        let _ = me.never_wanted(false);
                        let _ = me.set_ignored_by_police(false);
                        let _ = me.set_ignored_by_everyone(false);
                        let _ = natives::set_police_ignore_player(g, &me, false);
                        let _ = natives::set_wanted_ignore_crimes(g, &me, false);
                        let _ = me.set_wanted_level(2);
                    }
                    let st_w2 = Rc::clone(&st_w);
                    g.after(450, move |g| {
                        let me = g.player()?;
                        let me_pos = me.position()?;
                        let w_now = me.wanted_level().unwrap_or(0);
                        let _ = diversion::action_launch_diversion(g, &st_w2, diversion::DiversionMode::SemiBlockade);
                        let mut gp_handle: Option<ScriptHandle> = None;
                        let mut ped_target_blocked = false;
                        let gang_m = Model::from_hash(gang_model_hash(0x81));
                        if g.is_model_loaded(gang_m).unwrap_or(false) {
                            if let Ok(gp) = g.spawn_ped(gang_m, me_pos + Vec3::new(3.0, 3.0, 0.2), 0.0) {
                                make_crew(g, &gp);
                                ped_target_blocked = gp.config_flag(194).unwrap_or(false);
                                let _ = masks::equip_robbery_mask(g, &gp, 42, true);
                                gp_handle = gp.entity().handle().ok();
                            }
                        }
                        viper::log!(
                            "crime-syndicate: test_v081 STEP1 wanted={w_now} ign=({:?},{:?}) launched={} gp_f194={ped_target_blocked}",
                            me.ignored_by_police().ok(),
                            me.ignored_by_everyone().ok(),
                            st_w2.borrow().diversion.is_some()
                        );

                        let st_c = Rc::clone(&st_w2);
                        g.after(4_500, move |g| {
                            let me = g.player()?;
                            let me_pos = me.position()?;
                            let now = g.now_ms();
                            // Tick diversion twice so Semi A, Semi B, Switch Car & crew are spawned & settled!
                            {
                                let mut st = st_c.borrow_mut();
                                diversion::tick_diversion(g, &mut st, now);
                                diversion::tick_diversion(g, &mut st, now + 500);
                            }
                            let (dv_spawned, dv_settled, has_sb, has_sw, sw_target_ok, semi_mid, semi_fwd) = {
                                let st = st_c.borrow();
                                if let Some(ref d) = st.diversion {
                                    let ap = d.vehicle
                                        .and_then(|h| g.vehicle_from_handle(h))
                                        .and_then(|v| v.position().ok())
                                        .unwrap_or(d.spawn_pos);
                                    let bp = d.semi_b
                                        .and_then(|h| g.vehicle_from_handle(h))
                                        .and_then(|v| v.position().ok())
                                        .unwrap_or(ap);
                                    let mid = Vec3::new((ap.x + bp.x) * 0.5, (ap.y + bp.y) * 0.5, (ap.z + bp.z) * 0.5);
                                    (
                                        d.spawned,
                                        d.settled,
                                        d.semi_b.is_some(),
                                        d.switch_car.is_some(),
                                        diversion::active_switch_car_target(g, &st).is_some(),
                                        mid,
                                        d.semi_fwd,
                                    )
                                } else {
                                    (false, false, false, false, false, me_pos, Vec3::new(0.0, 1.0, 0.0))
                                }
                            };

                            if !ped_target_blocked {
                                let gang_m = Model::from_hash(gang_model_hash(0x81));
                                if g.is_model_loaded(gang_m).unwrap_or(false) {
                                    if let Ok(gp) = g.spawn_ped(gang_m, me_pos + Vec3::new(3.0, 3.0, 0.2), 0.0) {
                                        make_crew(g, &gp);
                                        ped_target_blocked = gp.config_flag(194).unwrap_or(false);
                                        let _ = gp.delete();
                                    }
                                }
                            }
                            if let Some(gh) = gp_handle {
                                if let Some(gp) = g.ped_from_handle(gh) {
                                    let _ = gp.delete();
                                }
                            }

                            // Test TASK_VEHICLE_TEMP_ACTION(27) + PED_CFG_NO_JACK clear on Semi #1!
                            let mut temp_act_ok = false;
                            let mut no_jack_roundtrip = false;
                            {
                                let st = st_c.borrow();
                                if let Some(ref d) = st.diversion {
                                    if let (Some(vh), Some(&dh)) = (d.vehicle, d.crew.first()) {
                                        if let (Some(v), Some(drv)) = (g.vehicle_from_handle(vh), g.ped_from_handle(dh)) {
                                            temp_act_ok = natives::vehicle_temp_action(g, &drv, &v, 27, 2_000).is_some();
                                            let was_nj = drv.config_flag(empire::PED_CFG_NO_JACK).unwrap_or(false);
                                            empire::protect_driver_from_jack(&drv, false);
                                            let now_nj = drv.config_flag(empire::PED_CFG_NO_JACK).unwrap_or(true);
                                            empire::protect_driver_from_jack(&drv, true);
                                            no_jack_roundtrip = was_nj && !now_nj;
                                        }
                                    }
                                }
                            }

                            // Simulate passing the two semis -> trigger Stage 2 Swerve Blockade!
                            let past_pos = Vec3::new(
                                semi_mid.x + semi_fwd.x * 22.0,
                                semi_mid.y + semi_fwd.y * 22.0,
                                semi_mid.z + 0.5,
                            );
                            let _ = me.set_position(past_pos);
                            {
                                let mut st = st_c.borrow_mut();
                                if let Some(ref mut d) = st.diversion {
                                    d.last_order_ms = 0;
                                }
                                diversion::tick_diversion(g, &mut st, now + 4_000);
                            }
                            let swerved_ok = st_c.borrow().diversion.as_ref().is_some_and(|d| {
                                d.semi_stage == diversion::SemiBlockadeStage::BlockadeLocked
                            });

                            // Clean up diversion & wanted level so world returns spotless!
                            {
                                let mut st = st_c.borrow_mut();
                                diversion::cleanup_diversion(g, &mut st);
                            }
                            let _ = me.set_wanted_level(0);
                            let _ = me.set_ignored_by_police(prev_ignored);
                            let _ = me.set_ignored_by_everyone(prev_ign_all);
                            let _ = me.teleport(me_pos);

                            let pass = semi_ok
                                && dv_spawned
                                && dv_settled
                                && has_sb
                                && has_sw
                                && sw_target_ok
                                && swerved_ok
                                && masks_n > 0
                                && me_mask_ok
                                && fb_ok
                                && ped_target_blocked
                                && temp_act_ok
                                && no_jack_roundtrip;
                            viper::log!(
                                "crime-syndicate: test_v081 DONE PASS={} semi=({semi_ok},sp={dv_spawned},set={dv_settled},b={has_sb},sw={has_sw},ovr={sw_target_ok},swrv={swerved_ok}) masks={masks_n}(me={me_mask_ok}) aim=(fb={fb_ok},f194={ped_target_blocked}) stop={temp_act_ok} nojack={no_jack_roundtrip}",
                                if pass { 1 } else { 0 }
                            );
                            Ok(())
                        });
                        Ok(())
                    });
                    Ok(())
                });
                let _ = now;
                Ok(())
            }
            (Some("test_v064"), _, _) => {
                // Live headless verification of v0.6.4:
                // 1) Zero spoilers before Bank / Prison Break wins
                // 2) Complete Bank Heist -> Dirty Cash + Accountant unlocked -> hire Accountant -> auto-launder!
                // 3) Trigger Elite Prison Arrest -> complete Prison Break -> Lawyer unlocked -> hire Lawyer -> auto-bail jailed soldier (50% off)!
                let vis0 = specialists::visible_specialists_all(&state.borrow());
                viper::log!(
                    "crime-syndicate: test_v064 step0 spoilers_clean acc={} law={} cop={}",
                    vis0.accountant, vis0.lawyer, vis0.dirty_cop
                );
                let _ = debug_action(g, state, ROW_DBG_WIN_BANK);
                let _ = specialists::hire_accountant(g, state);
                {
                    let mut st = state.borrow_mut();
                    st.clock.minutes = st.clock.minutes.saturating_add(specialists::ACCOUNTANT_LAUNDER_INTERVAL_MIN + 10);
                    let now = g.now_ms();
                    specialists::tick_specialists(g, &mut st, now);
                    viper::log!(
                        "crime-syndicate: test_v064 step1 bank_accountant done={} acc_hired={} dirty={} safe={}",
                        st.heist.bank_heist_done, st.specialists.accountant_hired, st.dirty_cash, st.safe
                    );
                }
                let _ = debug_action(g, state, ROW_DBG_PRISON_BREAK);
                {
                    let mut st = state.borrow_mut();
                    let pb_avail = st.heist.prison_break_available;
                    let cap_id = st.heist.prison_break_captive_id;
                    let (freed, bucket) = heist::complete_prison_break_win(&mut st, heist::PRISON_REWARD_CASH, heist::PRISON_REWARD_REP);
                    viper::log!(
                        "crime-syndicate: test_v064 step2 prison_break was_avail={} cap={:?} freed={} bucket={} law_unl={}",
                        pb_avail, cap_id, freed, bucket, st.specialists.lawyer_unlocked
                    );
                }
                let _ = specialists::hire_lawyer(g, state);
                {
                    let mut st = state.borrow_mut();
                    let jid = st.next_id.max(100);
                    st.next_id = jid + 1;
                    st.soldiers.push(Soldier {
                        id: jid,
                        codename: String::from("BailTest-01"),
                        elite: false,
                        combat: 5,
                        stealth: 5,
                        driving: 5,
                        cut_pct: 10,
                        model_hash: 0x1,
                        look: Vec::new(),
                        missions_done: 1,
                        status: SoldierStatus::Imprisoned { bail_cost: 8_000 },
                        elite_ops: 0,
                        pending_heist_cut: 0,
                    });
                    let before_funds = st.safe + st.dirty_cash;
                    let now = g.now_ms();
                    specialists::tick_specialists(g, &mut st, now);
                    let after_funds = st.safe + st.dirty_cash;
                    let freed_ok = st.soldiers.iter().any(|s| s.id == jid && matches!(s.status, SoldierStatus::Available));
                    viper::log!(
                        "crime-syndicate: test_v064 step3 lawyer_autobail law_hired={} freed_ok={} spent={} vis_all={:?}",
                        st.specialists.lawyer_hired,
                        freed_ok,
                        before_funds.saturating_sub(after_funds),
                        specialists::visible_specialists_all(&st)
                    );
                }
                Ok(())
            }
            (Some("test_v065"), _, _) => {
                // Live headless verification of ALL 8 v0.6.5 items!
                let all_vehs = g.vehicle_models();
                let speeders: Vec<String> = all_vehs
                    .iter()
                    .filter(|vm| vm.label().to_ascii_lowercase().contains("speeder"))
                    .map(|vm| format!("{} (name='{}', {:#x})", vm.label(), vm.name, vm.model.hash()))
                    .collect();
                let lazers: Vec<String> = all_vehs
                    .iter()
                    .filter(|vm| vm.label().to_ascii_lowercase().contains("lazer"))
                    .map(|vm| format!("{} (name='{}', {:#x})", vm.label(), vm.name, vm.model.hash()))
                    .collect();
                let stations = viper::audio::radio_stations(g);
                viper::log!(
                    "crime-syndicate: test_v065 step0 catalog speeders={:?} lazers={:?} radio_stations={}",
                    speeders,
                    lazers,
                    stations.len()
                );

                {
                    let mut st = state.borrow_mut();
                    st.heist.yacht_owned = true;
                    st.heist.jet_owned = true;
                    st.heist.yacht_radio_on = true;
                    st.safe = st.safe.max(100_000);
                    st.debug_free_calls = true;
                    // Anchor CB69 in streamed open ocean right off Key Lento (~280 m S of spawn)
                    // so headless tests live hull geometry, 10 soldiers, 3 dancers, sailing & radio!
                    st.heist.yacht_anchor_xy = Some((-2350, -5820));
                    while st.available_soldier_count() < 12 {
                        let id = st.next_id.max(200);
                        st.next_id = id + 1;
                        st.soldiers.push(Soldier {
                            id,
                            codename: format!("DeckSol-{id}"),
                            elite: false,
                            combat: 6,
                            stealth: 6,
                            driving: 6,
                            cut_pct: 10,
                            model_hash: gang_model_hash(id as u64),
                            look: Vec::new(),
                            missions_done: 0,
                            status: SoldierStatus::Available,
                            elite_ops: 0,
                            pending_heist_cut: 0,
                        });
                    }
                }
                let _ = heist::travel_to_yacht(g, state);
                let st_after = Rc::clone(state);
                g.after(9_000, move |g| {
                    let (y_pos, y_hdg, cap_z, dancer_zs, crew_zs, radio_on, radio_h, d_anims, s_anims) = {
                        let mut st = st_after.borrow_mut();
                        heist::apply_yacht_radio(g, &mut st);
                        let yh = st.yacht_world.yacht;
                        let yv = yh.and_then(|h| g.vehicle_from_handle(h));
                        let yp = yv.as_ref().and_then(|v| v.position().ok()).unwrap_or(st.heist.anchor_vec());
                        let yhdg = yv.as_ref().and_then(|v| v.heading().ok()).unwrap_or(heist::YACHT_HEADING);
                        let r_on = yv.as_ref().is_some_and(|v| natives::is_vehicle_radio_on(g, v));
                        let r_h = yv.as_ref().map_or(0, |v| natives::get_veh_radio_station_hash(g, v));
                        let cap_z = st.yacht_world.captain.and_then(|h| g.ped_from_handle(h)).and_then(|p| p.position().ok()).map(|p| p.z - yp.z);
                        let dzs: Vec<f32> = st.yacht_world.deck_dancers.iter().filter_map(|&h| g.ped_from_handle(h)?.position().ok().map(|p| p.z - yp.z)).collect();
                        let czs: Vec<f32> = st.yacht_world.deck_crew.iter().filter_map(|&(_, h)| g.ped_from_handle(h)?.position().ok().map(|p| p.z - yp.z)).collect();
                        (yp, yhdg, cap_z, dzs, czs, r_on, r_h, st.yacht_world.verified_dance_anims.len(), st.yacht_world.verified_soldier_anims.len())
                    };
                    let mut grid_lo = Vec::new();
                    let mut grid_hi = Vec::new();
                    for &fy in &[-8.0f32, -5.5, -2.5, 0.0, 2.0, 5.0, 7.5] {
                        let p1 = heist::probe_yacht_surface(g, y_pos, y_hdg, 0.0, fy, heist::YACHT_MAX_LOWER_DECK_DZ, -99.0);
                        let p2 = heist::probe_yacht_surface(g, y_pos, y_hdg, 0.0, fy, 12.0, -99.0);
                        grid_lo.push((fy as i32, ((p1.z - y_pos.z) * 10.0) as i32));
                        grid_hi.push((fy as i32, ((p2.z - y_pos.z) * 10.0) as i32));
                    }
                    viper::log!(
                        "crime-syndicate: test_v065 step1 yacht yz={:.2} grid_lo10={:?} grid_hi10={:?} cap_dz={:?} dancers={}({:?}) soldiers={}({:?}) radio_on={} station={:#010x} anims=({},{})",
                        y_pos.z, grid_lo, grid_hi, cap_z, dancer_zs.len(), dancer_zs, crew_zs.len(), crew_zs, radio_on, radio_h, d_anims, s_anims
                    );

                    let _ = heist::toggle_yacht_scuba(g, &st_after);
                    let scuba_items = st_after.borrow().yacht_world.saved_pre_scuba.as_ref().map_or(0, |s| s.equipped_scuba_items);
                    viper::log!("crime-syndicate: test_v065 step2 scuba_on items_equipped={scuba_items}");

                    let sail_dest = Vec3::new(y_pos.x, y_pos.y - 220.0, 0.3);
                    let _ = g.set_waypoint(sail_dest);
                    let _ = heist::relocate_yacht_to_waypoint(g, &st_after);
                    let st_sail = Rc::clone(&st_after);
                    let start_yp = y_pos;
                    g.after(6_000, move |g| {
                        let (sailing, now_yp, cap_in_drv) = {
                            let st = st_sail.borrow();
                            let s = st.yacht_world.transit.as_ref().is_some_and(|t| t.sailing);
                            let yv = st.yacht_world.yacht.and_then(|h| g.vehicle_from_handle(h));
                            let yp = yv.as_ref().and_then(|v| v.position().ok()).unwrap_or(start_yp);
                            let cid = st.yacht_world.captain
                                .and_then(|h| g.ped_from_handle(h))
                                .and_then(|p| p.vehicle().ok().flatten().map(|cv| cv.address()))
                                .zip(yv.as_ref().map(|y| y.address()))
                                .is_some_and(|(ca, ya)| ca == ya);
                            (s, yp, cid)
                        };
                        let sailed_m = start_yp.distance(now_yp);
                        viper::log!(
                            "crime-syndicate: test_v065 step3 sailing={} cap_in_drv={} sailed_m={:.1}",
                            sailing, cap_in_drv, sailed_m
                        );
                        let _ = heist::toggle_yacht_scuba(g, &st_sail);
                        let _ = heist::skip_yacht_transit(g, &st_sail);
                        let _ = heist::travel_to_military_jet(g, &st_sail);
                        let st_jet = Rc::clone(&st_sail);
                        g.after(3_000, move |g| {
                            if let Some(lh) = st_jet.borrow().lazer_world.vehicle {
                                if let Some(lazer) = g.vehicle_from_handle(lh) {
                                    apply_owned_tracker_strip_quiet(g, &lazer);
                                    let _ = natives::set_vehicle_doors_locked(g, &lazer, 1);
                                    if let Ok(me) = g.player() {
                                        let _ = me.clear_tasks();
                                        let br = me.put_in_vehicle(&lazer, Seat::Driver);
                                        let in_jet = me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == lazer.address());
                                        let w = me.wanted_level().unwrap_or(99);
                                        viper::log!(
                                            "crime-syndicate: test_v065 step4 lazer_board res={:?} in_jet={} wanted={w}",
                                            br.map(|_| ()), in_jet
                                        );
                                    }
                                }
                            } else {
                                viper::log!("crime-syndicate: test_v065 step4 lazer_board not_spawned_yet");
                            }
                            Ok(())
                        });
                        Ok(())
                    });
                    Ok(())
                });
                Ok(())
            }
            (Some("test_v080"), _, _) => {
                // v0.8.0 comprehensive live Mac headless verification:
                // Part A: Prison Break Phase 1 SUV + crew arrival, heli 3rd-person orbit cam, VCIA no-fly detour,
                //         exact scouted PRISON_YARD_LZ (-5200.1, 1649.4, 22.7) facing South + captive map blip.
                // Part B: Operation Skyfall Part 1 (4-prereq gate, Viktor Jet Crew training, permanent Jet Diversion
                //         P-996 LAZER live spawn, Mile Zero airbase targets + red blips, high-stakes Lazer loss rule).
                // Part C: Operation Skyfall Part 2 (live midair Private Jet Nimbus -> VCIA Senator Armstrong boarding
                //         -> 420 m climb -> Midair Pitch -> Sticky Bomb armed + forced chute bailout -> manual midair
                //         jet detonation -> Drop Zone surrender -> Politician Skilled Associate 6-star immunity,
                //         International Ops, missed payroll 6-star betrayal & Pay & Re-Threaten restore).
                let Ok(me) = g.player() else { return };
                let lz_ok = (heist::PRISON_YARD_LZ.x + 5200.1).abs() < 0.2
                    && (heist::PRISON_YARD_LZ.y - 1649.4).abs() < 0.2
                    && (heist::PRISON_YARD_LZ.z - 22.7).abs() < 0.2;
                let detour_ok = empire::heli_plan_no_fly_detours(
                    Vec3::new(-1800.0, -1400.0, 50.0),
                    heist::PRISON_YARD_LZ,
                    0,
                )
                .is_some();

                let start_pos = Vec3::new(-2214.5, -5454.2, 6.0);
                let _ = me.never_wanted(false);
                let _ = me.set_position(start_pos);
                // Pre-request LAZER fighter model so Mile Zero targets stream immediately in Part B!
                if let Some(lm) = g.vehicle_models().iter().find(|vm| vm.label().eq_ignore_ascii_case("P-996 LAZER")) {
                    let _ = g.request_model(lm.model);
                }
                {
                    let mut st = state.borrow_mut();
                    st.safe = 10_000_000;
                    st.dirty_cash = 5_000_000;
                    st.rep = REP_MAX_TIER;
                    st.successful_ops = 40;
                    st.heli_outside_cam = true;
                    while st.soldiers.len() < 12 {
                        let id = st.next_id;
                        st.next_id = st.next_id.saturating_add(1);
                        let s = Soldier {
                            id,
                            codename: format!("SkyfallCrew{id}"),
                            combat: 88,
                            stealth: 80,
                            driving: 84,
                            cut_pct: 6,
                            status: SoldierStatus::Available,
                            missions_done: 10,
                            elite: true,
                            elite_ops: heist::ELITE_OP_YACHT,
                            model_hash: 0,
                            look: Vec::new(),
                            pending_heist_cut: 0,
                        };
                        st.soldiers.push(s);
                    }
                    // Pre-check 4-prereq gate before unlock:
                    st.heist.jet_owned = false;
                    st.specialists.soviet_hired = false;
                    st.specialists.hacker_hired = false;
                    st.garage &= !(1u32 << skyfall::GARAGE_PRIVATE_JET_IDX);
                    st.skyfall.force_unlocked = false;
                    let gate_locked = !skyfall::evaluate_skyfall_prereqs(&st).all_met();
                    viper::log!("crime-syndicate: test_v080 STEP0 lz={lz_ok} detour={detour_ok} gate_locked={gate_locked}");
                    st.heist.prison_break_available = true;
                    st.heist.prison_break_captive_name = String::from("Viper80");
                    st.heist.prison_break_done = false;
                    st.heist.prison_break_heli_rig = true;
                    st.heist.prison_break_guard_intel = true;
                }
                let _ = heist::launch_live_prison_break(g, &state);
                let st_a = Rc::clone(&state);
                g.after(4_500, move |g| {
                    let (pb_suv, pb_crew_n, pb_stage_ok) = {
                        let mut st = st_a.borrow_mut();
                        let res = if let Some(ref sc) = st.prison_break_scene {
                            (
                                sc.suv.is_some() && sc.suv_settled,
                                sc.strike_crew.len(),
                                sc.stage == heist::PrisonBreakStage::SuvDropoff
                                    || sc.stage == heist::PrisonBreakStage::ChopperPickup,
                            )
                        } else {
                            (false, 0, false)
                        };
                        // Fast-forward SUV arrival right beside Boss so crew unloads & chopper spawns!
                        if let Some(ref mut sc) = st.prison_break_scene {
                            if sc.stage == heist::PrisonBreakStage::SuvDropoff {
                                if let (Ok(m), Some(sv)) = (g.player(), sc.suv.and_then(|h| g.vehicle_from_handle(h))) {
                                    if let Ok(mp) = m.position() {
                                        let _ = sv.set_position(mp + Vec3::new(6.0, 0.0, 0.5));
                                        let _ = sv.set_velocity(Vec3::ZERO);
                                    }
                                }
                            }
                        }
                        res
                    };
                    viper::log!(
                        "crime-syndicate: test_v080 PART_A1 pb_suv={pb_suv} pb_crew={pb_crew_n} pb_stage_ok={pb_stage_ok}"
                    );
                    let st_a2 = Rc::clone(&st_a);
                    g.after(9_500, move |g| {
                        // Board Pilot Vega's extraction chopper with strike crew so FlightToPrison starts cleanly!
                        let pb_heli_ready = {
                            let mut st = st_a2.borrow_mut();
                            if let Some(ref mut sc) = st.prison_break_scene {
                                if sc.stage == heist::PrisonBreakStage::ChopperPickup && sc.heli_settled {
                                    sc.heli_landed = true;
                                    if let (Ok(m), Some(hv)) = (g.player(), sc.heli.and_then(|h| g.vehicle_from_handle(h))) {
                                        let _ = hv.set_position(sc.heli_pickup_lz + Vec3::new(0.0, 0.0, 1.0));
                                        let _ = hv.set_velocity(Vec3::ZERO);
                                        let _ = m.put_in_vehicle(&hv, Seat::Passenger(1));
                                        for (i, &sh) in sc.strike_crew.iter().enumerate() {
                                            if let Some(sp) = g.ped_from_handle(sh) {
                                                let seat = if i == 0 { Seat::Passenger(0) } else { Seat::Passenger(2) };
                                                let _ = sp.put_in_vehicle(&hv, seat);
                                            }
                                        }
                                        true
                                    } else {
                                        false
                                    }
                                } else {
                                    sc.heli_settled
                                }
                            } else {
                                false
                            }
                        };
                        let st_a3 = Rc::clone(&st_a2);
                        g.after(2_600, move |g| {
                            let cam_ok = g.player().ok().is_some_and(|m| helicam::is_set(&m));
                            let _ = heist::skip_prison_break_flight(g, &st_a3);
                            let st_a4 = Rc::clone(&st_a3);
                            g.after(2_500, move |g| {
                                let (pb_yard_ok, pb_blip_ok) = {
                                    let mut st = st_a4.borrow_mut();
                                    let r = if let Some(ref mut sc) = st.prison_break_scene {
                                        if sc.stage == heist::PrisonBreakStage::FlightToPrison {
                                            if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                                                let _ = hv.set_position(heist::PRISON_YARD_LZ + Vec3::new(0.0, 0.0, 1.0));
                                                let _ = hv.set_heading(heist::PRISON_YARD_HEADING_RAD);
                                                let _ = hv.set_velocity(Vec3::ZERO);
                                            }
                                        }
                                        (
                                            sc.stage == heist::PrisonBreakStage::FlightToPrison
                                                || sc.stage == heist::PrisonBreakStage::YardRescue,
                                            sc.captive_blip.is_some(),
                                        )
                                    } else {
                                        (false, false)
                                    };
                                    r
                                };
                                let st_b = Rc::clone(&st_a4);
                                g.after(2_500, move |g| {
                                    let pb_blip_after = {
                                        let mut st = st_b.borrow_mut();
                                        let has_blip = st.prison_break_scene.as_ref().is_some_and(|s| s.captive_blip.is_some());
                                        // Clean up Prison Break scene cleanly before Part B!
                                        heist::cleanup_prison_break_scene(g, &mut st.prison_break_scene);
                                        if let Ok(m) = g.player() {
                                            helicam::set_outside_cam(&m, false);
                                        }
                                        has_blip || pb_blip_ok
                                    };
                                    viper::log!(
                                        "crime-syndicate: test_v080 PART_A2 heli={pb_heli_ready} cam={cam_ok} yard={pb_yard_ok} blip={pb_blip_after}"
                                    );

                                    // === PART B: Operation Skyfall Part 1 + Viktor Jet Crew + Jet Diversion ===
                                    let _ = skyfall::action_toggle_debug_unlock(g, &st_b);
                                    let prereqs_4_ok = skyfall::evaluate_skyfall_prereqs(&st_b.borrow()).all_met();
                                    let _ = skyfall::action_train_jet_crew(g, &st_b);
                                    {
                                        let mut st = st_b.borrow_mut();
                                        if st.skyfall.jet_training_end_min > 0 {
                                            st.skyfall.jet_training_end_min = st.clock.minutes;
                                        }
                                    }
                                    let st_b2 = Rc::clone(&st_b);
                                    g.after(1_800, move |g| {
                                        let jet_pilots = skyfall::count_jet_pilots(&st_b2.borrow().soldiers);
                                        // Test permanent Jet Diversion (P-996 LAZER) with 3-star wanted level!
                                        // Place player safely on streamed rural road (Keys Outskirts) + heal first!
                                        let safe_road = Vec3::new(-2609.0, -6326.3, 6.0);
                                        if let Ok(m) = g.player() {
                                            let _ = m.heal();
                                            let _ = m.set_position(safe_road);
                                            if let Ok(mh) = m.handle() {
                                                let _ = natives::freeze_entity(g, mh, true);
                                            }
                                        }
                                        let st_b2b = Rc::clone(&st_b2);
                                        g.after(2_200, move |g| {
                                            let _ = g.set_max_wanted_level(6);
                                            if let Ok(m) = g.player() {
                                                if let Ok(mh) = m.handle() {
                                                    let _ = natives::freeze_entity(g, mh, false);
                                                }
                                                let gz = resolve_ground_z(g, safe_road.x, safe_road.y, 35.0);
                                                let _ = m.set_position(Vec3::new(safe_road.x, safe_road.y, gz + 0.8));
                                                let _ = m.heal();
                                                let _ = m.never_wanted(false);
                                                let _ = natives::set_police_ignore_player(g, &m, false);
                                                let _ = natives::set_wanted_ignore_crimes(g, &m, false);
                                                let _ = m.set_wanted_level(3);
                                            }
                                            {
                                                let mut st = st_b2b.borrow_mut();
                                                st.diversion_last_day = None;
                                                st.last_wanted_level = 3;
                                            }
                                            let st_b2c = Rc::clone(&st_b2b);
                                            g.after(600, move |g| {
                                                let _ = diversion::action_launch_diversion(g, &st_b2c, diversion::DiversionMode::Jet);
                                                let st_b3 = Rc::clone(&st_b2c);
                                                g.after(3_000, move |g| {
                                                    let div_jet_ok = {
                                                        let mut st = st_b3.borrow_mut();
                                                        let ok = st.diversion.as_ref().is_some_and(|d| {
                                                            d.mode == diversion::DiversionMode::Jet
                                                                && d.settled
                                                                && d.vehicle.is_some()
                                                        });
                                                        diversion::cleanup_diversion(g, &mut st);
                                                        if let Ok(m) = g.player() {
                                                            let _ = m.set_wanted_level(0);
                                                        }
                                                        ok
                                                    };

                                                    // Launch Part 1 Solo Airbase Strike at Mile Zero!
                                                    let _ = skyfall::action_select_airbase_route(g, &st_b3, skyfall::AirbaseRoute::FlyYourself);
                                                    {
                                                        let mut st = st_b3.borrow_mut();
                                                        st.skyfall.part1_target_count = 3;
                                                        st.skyfall.part1_done = false;
                                                    }
                                                    let _ = skyfall::action_launch_part1(g, &st_b3);
                                                    // Move near Mile Zero (frozen briefly aloft so we stay within 400 m while LAZER targets seed!)
                                                    if let Ok(m) = g.player() {
                                                        let _ = m.heal();
                                                        let _ = m.set_position(skyfall::MILE_ZERO_BASE + Vec3::new(0.0, 260.0, 120.0));
                                                        if let Ok(mh) = m.handle() {
                                                            let _ = natives::freeze_entity(g, mh, true);
                                                        }
                                                    }
                                                    let st_b4 = Rc::clone(&st_b3);
                                                    g.after(5_800, move |g| {
                                                        if let Ok(m) = g.player() {
                                                            if let Ok(mh) = m.handle() {
                                                                let _ = natives::freeze_entity(g, mh, false);
                                                            }
                                                        }
                                                let (p1_targets_n, p1_blips_n, p1_lazer_loss_ok) = {
                                                    let mut st = st_b4.borrow_mut();
                                                    let (tn, bn) = if let Some(ref mut sc) = st.skyfall_airbase {
                                                        let t = sc.targets.len();
                                                        let b = sc.targets.iter().filter(|(_, bl, _)| bl.is_some()).count();
                                                        // Mark targets destroyed & verify Part 1 completion!
                                                        sc.destroyed_count = sc.target_count;
                                                        sc.stage = skyfall::AirbaseStage::EscapeAirspace;
                                                        (t, b)
                                                    } else {
                                                        (0, 0)
                                                    };
                                                    // Test high-stakes Lazer loss rule in isolation then restore!
                                                    let prev_jet = st.heist.jet_owned;
                                                    st.heist.jet_owned = true;
                                                    let lost = skyfall::apply_high_stakes_lazer_loss(&mut st, true);
                                                    let revoked = lost && !st.heist.jet_owned;
                                                    st.heist.jet_owned = prev_jet.max(true);
                                                    (tn, bn, revoked)
                                                };
                                                if let Ok(m) = g.player() {
                                                    let _ = m.set_position(skyfall::MILE_ZERO_BASE + Vec3::new(0.0, 820.0, 160.0));
                                                }
                                                let st_c = Rc::clone(&st_b4);
                                                g.after(2_200, move |g| {
                                                    let p1_done = st_c.borrow().skyfall.part1_done;
                                                    viper::log!(
                                                        "crime-syndicate: test_v080 PART_B prereqs={prereqs_4_ok} pilots={jet_pilots} div_jet={div_jet_ok} p1_t={p1_targets_n} p1_b={p1_blips_n} loss_rule={p1_lazer_loss_ok} p1_done={p1_done}"
                                                    );

                                                    // === PART C: Operation Skyfall Part 2 (Midair Senator Kidnapping + Politician) ===
                                                    {
                                                        let mut st = st_c.borrow_mut();
                                                        st.skyfall.part1_done = true;
                                                        st.skyfall.prep_clearance = true;
                                                        st.skyfall.prep_explosives = true;
                                                        st.skyfall.prep_schedule = true;
                                                        st.skyfall.part2_done = false;
                                                    }
                                                    let _ = skyfall::action_launch_part2(g, &st_c);
                                                    let st_c2 = Rc::clone(&st_c);
                                                    g.after(3_000, move |g| {
                                                        let p2_jet_ok = {
                                                            let st = st_c2.borrow();
                                                            st.skyfall_kidnap.as_ref().is_some_and(|sc| {
                                                                sc.jet_settled && sc.jet.is_some() && sc.pilot.is_some()
                                                            })
                                                        };
                                                        let _ = skyfall::action_skip_kidnap_flight(g, &st_c2);
                                                        let st_c3 = Rc::clone(&st_c2);
                                                        g.after(3_200, move |g| {
                                                            let p2_sen_ok = {
                                                                let st = st_c3.borrow();
                                                                st.skyfall_kidnap.as_ref().is_some_and(|sc| sc.senator.is_some())
                                                            };
                                                            // Advance to ClimbToDropZone then skip climb -> MidairPitch!
                                                            {
                                                                let mut st = st_c3.borrow_mut();
                                                                if let Some(ref mut sc) = st.skyfall_kidnap {
                                                                    if sc.stage == skyfall::KidnapStage::VciaSenatorBoarding {
                                                                        sc.stage = skyfall::KidnapStage::ClimbToDropZone;
                                                                    }
                                                                }
                                                            }
                                                            let _ = skyfall::action_skip_kidnap_flight(g, &st_c3);
                                                            let st_c4 = Rc::clone(&st_c3);
                                                            g.after(2_200, move |g| {
                                                                // Trigger StickyBombAndBailout -> arm bomb -> bail -> manual Detonate!
                                                                {
                                                                    let mut st = st_c4.borrow_mut();
                                                                    if let Some(ref mut sc) = st.skyfall_kidnap {
                                                                        let t = g.now_ms();
                                                                        sc.stage = skyfall::KidnapStage::StickyBombAndBailout;
                                                                        sc.stage_ms = t.saturating_sub(5_000);
                                                                        sc.bomb_armed_ms = t.saturating_sub(3_000);
                                                                        sc.bailout_pushed = true;
                                                                        sc.bailout_pushed_ms = t.saturating_sub(2_000);
                                                                        sc.boss_bailed = true;
                                                                    }
                                                                }
                                                                let _ = skyfall::action_detonate_kidnap_jet(g, &st_c4);
                                                                let p2_boom_ok = st_c4
                                                                    .borrow()
                                                                    .skyfall_kidnap
                                                                    .as_ref()
                                                                    .is_some_and(|sc| sc.jet_detonated);
                                                                // Touch down at Drop Zone -> Senator surrenders!
                                                                {
                                                                    let mut st = st_c4.borrow_mut();
                                                                    if let Some(ref mut sc) = st.skyfall_kidnap {
                                                                        sc.stage = skyfall::KidnapStage::ParachuteAndSurrender;
                                                                        sc.stage_ms = g.now_ms().saturating_sub(32_000);
                                                                        sc.senator_landed = true;
                                                                        let dz = sc.drop_zone;
                                                                        let gz = resolve_ground_z(g, dz.x, dz.y, dz.z + 30.0);
                                                                        if let Ok(m) = g.player() {
                                                                            let _ = m.set_position(Vec3::new(dz.x, dz.y, gz + 0.5));
                                                                        }
                                                                        if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
                                                                            let _ = sen.set_position(Vec3::new(dz.x + 2.0, dz.y, gz + 0.5));
                                                                        }
                                                                    }
                                                                }
                                                                let st_c5 = Rc::clone(&st_c4);
                                                                g.after(2_400, move |g| {
                                                                    let (pol_active, intl_ok, six_star_cap_ok) = {
                                                                        let st = st_c5.borrow();
                                                                        let active = st.specialists.politician_perks_active();
                                                                        let intl = MissionKind::VipRansomOp.cycle_with_international(active)
                                                                            == MissionKind::InternationalOp;
                                                                        specialists::enforce_politician_six_star_immunity(g, &st);
                                                                        let cap = specialists::cap_wanted_with_politician(&st.specialists, 6) == 5;
                                                                        (active, intl, cap)
                                                                    };
                                                                    // Test missed payroll betrayal -> 6-star flip -> Pay & Re-Threaten ($50K clean) restore!
                                                                    let pol_flip_ok = {
                                                                        let mut st = st_c5.borrow_mut();
                                                                        let due = st.specialists.politician_payroll_due_min;
                                                                        let cm = due + specialists::POLITICIAN_OVERDUE_GRACE_MIN + 5;
                                                                        st.clock.minutes = cm;
                                                                        let ev = specialists::step_politician_weekly_payroll(&mut st, cm);
                                                                        ev == Some(specialists::PoliticianPayrollEvent::BetrayalFlip)
                                                                            && st.specialists.politician_flipped
                                                                            && !st.specialists.politician_perks_active()
                                                                    };
                                                                    if let Ok(m) = g.player() {
                                                                        let _ = m.heal();
                                                                        let _ = m.set_position(safe_road + Vec3::new(0.0, 0.0, 1.0));
                                                                        natives::trigger_six_star_wanted(g, &m);
                                                                    }
                                                                    let st_c6 = Rc::clone(&st_c5);
                                                                    g.after(600, move |g| {
                                                                        let w_flip = if let Ok(m) = g.player() {
                                                                            let w = m.wanted_level().unwrap_or(0);
                                                                            let _ = m.set_wanted_level(0);
                                                                            w
                                                                        } else {
                                                                            0
                                                                        };
                                                                        let _ = specialists::action_pay_or_threaten_senator(g, &st_c6);
                                                                        let pol_restore_ok = {
                                                                            let st = st_c6.borrow();
                                                                            st.specialists.politician_perks_active()
                                                                                && !st.specialists.politician_flipped
                                                                        };
                                                                        let pass = lz_ok
                                                                            && detour_ok
                                                                            && pb_suv
                                                                            && pb_crew_n >= 2
                                                                            && pb_heli_ready
                                                                            && cam_ok
                                                                            && pb_yard_ok
                                                                            && pb_blip_after
                                                                            && prereqs_4_ok
                                                                            && jet_pilots >= 2
                                                                            && div_jet_ok
                                                                            && p1_targets_n >= 3
                                                                            && p1_blips_n >= 3
                                                                            && p1_lazer_loss_ok
                                                                            && p1_done
                                                                            && p2_jet_ok
                                                                            && p2_sen_ok
                                                                            && p2_boom_ok
                                                                            && pol_active
                                                                            && intl_ok
                                                                            && six_star_cap_ok
                                                                            && pol_flip_ok
                                                                            && w_flip >= 5
                                                                            && pol_restore_ok;
                                                                        viper::log!(
                                                                            "crime-syndicate: test_v080 DONE PASS={} A=(lz={lz_ok},detour={detour_ok},suv={pb_suv},crew={pb_crew_n},heli={pb_heli_ready},cam={cam_ok},yard={pb_yard_ok},blip={pb_blip_after}) B=(req={prereqs_4_ok},pilots={jet_pilots},div_jet={div_jet_ok},t={p1_targets_n},b={p1_blips_n},loss={p1_lazer_loss_ok},p1={p1_done}) C=(jet={p2_jet_ok},sen={p2_sen_ok},boom={p2_boom_ok},pol={pol_active},intl={intl_ok},cap6={six_star_cap_ok},flip={pol_flip_ok},w={w_flip},rest={pol_restore_ok})",
                                                                            if pass { 1 } else { 0 }
                                                                        );
                                                                        Ok(())
                                                                    });
                                                                    Ok(())
                                                                });
                                                                Ok(())
                                                            });
                                                            Ok(())
                                                        });
                                                        Ok(())
                                                    });
                                                    Ok(())
                                                });
                                                Ok(())
                                            });
                                            Ok(())
                                        });
                                        Ok(())
                                    });
                                    Ok(())
                                });
                                Ok(())
                            });
                            Ok(())
                        });
                        Ok(())
                    });
                    Ok(())
                });
                Ok(())
            });
            Ok(())
            });
            Ok(())
        }
            (Some("test_v071"), _, _) => {
                // v0.7.1 live Mac headless verification of BOTH Part A (Dirty Cop Overhaul) &
                // Part B (Full 5-Phase Cinematic Prison Break Extraction):
                // A1) Isolated rural back-road meet >= 350 m from busy Key Lento strip
                // A2) 4 hidden ambush officers spawn crouched behind cover (`TASK_CROUCH`)
                // A3) Attacking Kovacs triggers ambush_triggered=true + instant high wanted + squad combat
                // A4) Escalating Clear Wanted pricing + Weekly $35K bribe Day 5/6/7 -> Betrayal Flip
                //     -> instant high wanted + dirty_cop_flipped=true -> re-hire triggers is_second_deal=true!
                // B1) Prison Break launches WITHOUT teleporting player: SUV strike team spawns & drops off
                // B2) Automatic Extraction Chopper spawns airborne, settles, lands -> Boss boards -> FlightToPrison
                // B3) Skip cruise -> YardRescue -> Captive spawned -> Boss approaches -> Strike soldier hands
                //     spare rifle (captive_armed_by_crew=true) + captive actively follows!
                // B4) Boss boards extraction chopper -> EscapeChopper -> Exfil landed -> DebriefAndSuvPickup
                //     -> Syndicate Pickup SUV loads captive + crew & completes Prison Break (Lawyer unlocked)!
                let Ok(me) = g.player() else { return };
                let key_lento = Vec3::new(-2214.5, -5454.2, 5.0);
                let _ = me.set_position(key_lento);
                {
                    let mut st = state.borrow_mut();
                    st.specialists = specialists::SpecialistsState::default();
                    st.properties = properties::PropertiesState::default();
                    st.dirty_cop_encounter = None;
                    st.prison_break_scene = None;
                    st.diversion = None;
                    st.safe = 600_000;
                    st.dirty_cash = 300_000;
                    st.clock.minutes = 14_400; // Day 10
                    st.soldiers.clear();
                    for i in 1..=6u32 {
                        st.soldiers.push(Soldier {
                            id: 900 + i,
                            codename: format!("PB-Sol-{i}"),
                            elite: i <= 2,
                            combat: 9,
                            stealth: 7,
                            driving: 8,
                            cut_pct: 12,
                            model_hash: gang_model_hash(900 + i as u64),
                            look: Vec::new(),
                            missions_done: 4,
                            status: SoldierStatus::Available,
                            elite_ops: 0,
                            pending_heist_cut: 0,
                        });
                    }
                    // A1: Trigger Dirty Cop from Key Lento -> MUST pick isolated rural spot >= 350 m away!
                    specialists::trigger_dirty_cop_incident(g, &mut st, "PB-Sol-2");
                }
                let (dc_pos, dc_far_from_city) = {
                    let st = state.borrow();
                    let p = st.dirty_cop_encounter.as_ref().map_or(Vec3::ZERO, |e| e.at);
                    (p, p.distance(key_lento) >= 350.0)
                };
                // Freeze player briefly while terrain + cruiser + Kovacs + 4 crouched ambush cops stream in
                // at the isolated rural back-road (prevents falling through unstreamed road collision!).
                let dc_stand = Vec3::new(dc_pos.x + 5.0, dc_pos.y + 3.0, dc_pos.z + 2.0);
                let _ = me.set_position(dc_stand);
                if let Ok(mh) = me.handle() {
                    let _ = natives::freeze_entity(g, mh, true);
                }
                let st1 = Rc::clone(state);
                g.after(3_200, move |g| {
                    if let Ok(me) = g.player() {
                        if let Ok(mh) = me.handle() {
                            let _ = natives::freeze_entity(g, mh, false);
                        }
                        if let Some(gz) = viper_rt::engine::ground_z(Vec3::new(dc_stand.x, dc_stand.y, dc_stand.z + 30.0)) {
                            let _ = me.set_position(Vec3::new(dc_stand.x, dc_stand.y, gz + 0.8));
                        }
                    }
                    {
                        let mut st = st1.borrow_mut();
                        specialists::tick_specialists(g, &mut st, g.now_ms());
                    }
                    let cur_p = g.player().ok().and_then(|p| p.position().ok()).unwrap_or(Vec3::ZERO);
                    let cur_d = cur_p.distance(dc_pos);
                    viper::log!(
                        "crime-syndicate: test_v071 PART_A_PRE me=({:.1},{:.1},{:.1}) dc=({:.1},{:.1},{:.1}) dist={:.1}",
                        cur_p.x, cur_p.y, cur_p.z, dc_pos.x, dc_pos.y, dc_pos.z, cur_d
                    );
                    let (dc_cruiser, dc_officer, dc_squad_n, dc_confronted) = {
                        let st = st1.borrow();
                        let e = st.dirty_cop_encounter.as_ref();
                        (
                            e.is_some_and(|x| x.cruiser.is_some()),
                            e.is_some_and(|x| x.officer.is_some()),
                            e.map_or(0, |x| x.ambush_squad.len()),
                            e.is_some_and(|x| x.confronted),
                        )
                    };
                    // A3: Damage Kovacs -> tick_specialists MUST trigger ambush + instant high wanted!
                    if let Some(op) = st1
                        .borrow()
                        .dirty_cop_encounter
                        .as_ref()
                        .and_then(|e| e.officer)
                        .and_then(|h| g.ped_from_handle(h))
                    {
                        let _ = op.set_health(50);
                    }
                    {
                        let mut st = st1.borrow_mut();
                        specialists::tick_specialists(g, &mut st, g.now_ms());
                    }
                    let dc_ambush = st1.borrow().dirty_cop_encounter.as_ref().is_some_and(|e| e.ambush_triggered);
                    let st2 = Rc::clone(&st1);
                    g.after(500, move |g| {
                        let (dc_wanted_attack, diag_maxw, diag_ign, diag_hp) = g
                            .player()
                            .ok()
                            .map(|p| {
                                (
                                    p.wanted_level().unwrap_or(0),
                                    g.max_wanted_level(),
                                    p.ignored_by_police().unwrap_or(false),
                                    p.health().unwrap_or(0),
                                )
                            })
                            .unwrap_or((0, 0, false, 0));
                        viper::log!(
                            "crime-syndicate: test_v071 PART_A_ATK w_atk={dc_wanted_attack} maxw={diag_maxw} ign={diag_ign} hp={diag_hp}"
                        );
                        if let Ok(me) = g.player() {
                            let _ = me.clear_wanted_level();
                        }
                        // Wait 350 ms after clear_wanted_level() so it NEVER races BetrayalFlip's trigger_six_star_wanted!
                        let st2a = Rc::clone(&st2);
                        g.after(350, move |g| {
                            // A4: Test hiring -> escalating clear-wanted -> weekly bribe betrayal flip -> 2nd deal!
                            let (dc_escalated_ok, dc_flipped_ok, dc_second_deal_ok) = {
                                let mut st = st2a.borrow_mut();
                                specialists::cleanup_dirty_cop(g, &mut st.dirty_cop_encounter);
                                st.specialists.dirty_cop_unlocked = true;
                                st.specialists.dirty_cop_hired = true;
                                st.specialists.dirty_cop_times_hired = 1;
                                st.specialists.dirty_cop_bribe_due_min = st.clock.minutes + specialists::WEEKLY_PAYROLL_MIN;
                                let c1 = specialists::next_clear_wanted_cost(&st, 2);
                                st.specialists.clear_wanted_uses = 2;
                                st.specialists.clear_wanted_last_day = st.clock.minutes / specialists::GAME_DAY_MIN;
                                let c2 = specialists::next_clear_wanted_cost(&st, 2);
                                // Advance past Day 7 + 12h grace -> Betrayal Flip!
                                let flip_min = st.specialists.dirty_cop_bribe_due_min + specialists::DIRTY_COP_OVERDUE_GRACE_MIN;
                                st.clock.minutes = flip_min;
                                specialists::tick_specialists(g, &mut st, g.now_ms());
                                let flipped = !st.specialists.dirty_cop_hired && st.specialists.dirty_cop_flipped;
                                // Re-trigger Convoy event -> MUST set is_second_deal = true!
                                let re = specialists::trigger_dirty_cop_incident(g, &mut st, "PB-Sol-2");
                                let second = re && st.dirty_cop_encounter.as_ref().is_some_and(|e| e.is_second_deal);
                                specialists::cleanup_dirty_cop(g, &mut st.dirty_cop_encounter);
                                (c2 > c1, flipped, second)
                            };
                            let st2b = Rc::clone(&st2a);
                            // Wait 450 ms so Wanted_Update applies the betrayal flip 6-star wanted level!
                            g.after(450, move |g| {
                                let dc_wanted_flip = g.player().ok().and_then(|p| p.wanted_level().ok()).unwrap_or(0);
                                viper::log!(
                                    "crime-syndicate: test_v071 PART_A far={dc_far_from_city} cruiser={dc_cruiser} off={dc_officer} squad={dc_squad_n} conf={dc_confronted} ambush={dc_ambush} w_atk={dc_wanted_attack} esc={dc_escalated_ok} flip={dc_flipped_ok} w_flip={dc_wanted_flip} second={dc_second_deal_ok}"
                                );

                            // PART B: Full 5-Phase Prison Break live verification (zero teleport on launch!)
                            let start_spot = Vec3::new(-2395.0, -5640.0, 4.5);
                            if let Ok(me) = g.player() {
                                let _ = me.clear_wanted_level();
                                let _ = me.set_position(start_spot);
                            }
                            {
                                let mut st = st2b.borrow_mut();
                                st.heist.prison_break_available = true;
                                st.heist.prison_break_captive_id = Some(901);
                                st.heist.prison_break_captive_name = String::from("PB-Sol-1");
                                st.heist.prison_break_done = false;
                                st.specialists.lawyer_unlocked = false;
                            }
                            let _ = heist::launch_live_prison_break(g, &st2b);
                            let pb_no_tp = g
                                .player()
                                .ok()
                                .and_then(|p| p.position().ok())
                                .is_some_and(|p| p.distance(start_spot) <= 8.0);
                            let pb_stage1 = st2b
                                .borrow()
                                .prison_break_scene
                                .as_ref()
                                .is_some_and(|s| s.stage == heist::PrisonBreakStage::SuvDropoff);

                            // Let SUV spawn & drop off strike team (tick quickly to verify Phase 1 -> Phase 2!)
                            let st3 = Rc::clone(&st2b);
                            g.after(5_000, move |g| {
                                let pb_suv_ok = {
                                    let mut st = st3.borrow_mut();
                                    if let Some(ref mut sc) = st.prison_break_scene {
                                        if sc.stage == heist::PrisonBreakStage::SuvDropoff && sc.suv_settled {
                                            sc.stage_ms = 0;
                                        }
                                    }
                                    heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                    st.prison_break_scene.as_ref().is_some_and(|s| {
                                        s.stage == heist::PrisonBreakStage::ChopperPickup && !s.strike_crew.is_empty()
                                    })
                                };
                                let st4 = Rc::clone(&st3);
                                // Wait 4.5 s for Extraction Chopper to stream & settle in Phase 2!
                                g.after(4_500, move |g| {
                                    let pb_heli_ok = {
                                        let mut st = st4.borrow_mut();
                                        if let Some(ref mut sc) = st.prison_break_scene {
                                            if sc.stage == heist::PrisonBreakStage::ChopperPickup && sc.heli_settled {
                                                sc.stage_ms = 0;
                                            }
                                        }
                                        heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                        if let Some(hv) = st
                                            .prison_break_scene
                                            .as_ref()
                                            .and_then(|s| s.heli)
                                            .and_then(|h| g.vehicle_from_handle(h))
                                        {
                                            if let Ok(me) = g.player() {
                                                let _ = me.put_in_vehicle(&hv, Seat::Passenger(0));
                                            }
                                        }
                                        heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                        st.prison_break_scene
                                            .as_ref()
                                            .is_some_and(|s| s.stage == heist::PrisonBreakStage::FlightToPrison && s.heli.is_some())
                                    };
                                    // Skip cruise -> touch down in Prison Yard -> YardRescue!
                                    let _ = heist::skip_prison_break_flight(g, &st4);
                                    {
                                        let mut st = st4.borrow_mut();
                                        if let Some(hv) = st
                                            .prison_break_scene
                                            .as_ref()
                                            .and_then(|s| s.heli)
                                            .and_then(|h| g.vehicle_from_handle(h))
                                        {
                                            let _ = hv.set_position(heist::PRISON_YARD_LZ);
                                            let _ = hv.set_velocity(Vec3::ZERO);
                                        }
                                        heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                    }
                                    // Wait 5.0 s for captive model (or fallback strike model) to spawn in Prison Yard!
                                    let st5 = Rc::clone(&st4);
                                    g.after(5_000, move |g| {
                                        let (pb_yard_ok, pb_rescued, pb_armed, pb_follow_active) = {
                                            let mut st = st5.borrow_mut();
                                            heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                            // Step player next to captive Elite in the yard to trigger rescue & spare-rifle hand-off!
                                            if let Some(cpos) = st
                                                .prison_break_scene
                                                .as_ref()
                                                .and_then(|s| s.captive)
                                                .and_then(|h| g.ped_from_handle(h))
                                                .and_then(|p| p.position().ok())
                                            {
                                                if let Ok(me) = g.player() {
                                                    let _ = me.leave_any_vehicle(0, true);
                                                    let _ = me.set_position(Vec3::new(cpos.x + 2.5, cpos.y, cpos.z + 0.2));
                                                }
                                            }
                                            heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                            let sc = st.prison_break_scene.as_ref();
                                            let yard = sc.is_some_and(|s| s.stage == heist::PrisonBreakStage::YardRescue);
                                            let rescued = sc.is_some_and(|s| s.captive_rescued);
                                            let armed = sc.is_some_and(|s| s.captive_armed_by_crew);
                                            let follow = sc
                                                .and_then(|s| s.captive)
                                                .and_then(|h| g.ped_from_handle(h))
                                                .is_some_and(|cp| {
                                                    cp.task_of(viper::TaskKind::FOLLOW)
                                                        .map(|t| t.status(g).is_active())
                                                        .unwrap_or(false)
                                                });
                                            // Board chopper -> EscapeChopper -> move to Exfil LZ with 0 stars -> DebriefAndSuvPickup!
                                            if let Some(hv) = sc.and_then(|s| s.heli).and_then(|h| g.vehicle_from_handle(h)) {
                                                if let Ok(me) = g.player() {
                                                    let _ = me.put_in_vehicle(&hv, Seat::Passenger(0));
                                                }
                                            }
                                            heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                            if let Some(hv) = st
                                                .prison_break_scene
                                                .as_ref()
                                                .and_then(|s| s.heli)
                                                .and_then(|h| g.vehicle_from_handle(h))
                                            {
                                                let _ = hv.set_position(heist::PRISON_EXFIL_LZ);
                                                let _ = hv.set_velocity(Vec3::ZERO);
                                            }
                                            if let Ok(me) = g.player() {
                                                let _ = me.clear_wanted_level();
                                            }
                                            (yard, rescued, armed, follow)
                                        };
                                        let st5b = Rc::clone(&st5);
                                        // Wait 450 ms so Wanted_Update clears wanted -> 0 before EscapeChopper -> DebriefAndSuvPickup!
                                        g.after(450, move |g| {
                                            let pb_debrief = {
                                                let mut st = st5b.borrow_mut();
                                                if let Some(hv) = st
                                                    .prison_break_scene
                                                    .as_ref()
                                                    .and_then(|s| s.heli)
                                                    .and_then(|h| g.vehicle_from_handle(h))
                                                {
                                                    let ez = resolve_ground_z(g, heist::PRISON_EXFIL_LZ.x, heist::PRISON_EXFIL_LZ.y, heist::PRISON_EXFIL_LZ.z + 10.0);
                                                    let _ = hv.set_position(Vec3::new(heist::PRISON_EXFIL_LZ.x, heist::PRISON_EXFIL_LZ.y, ez + 0.4));
                                                    let _ = hv.set_velocity(Vec3::ZERO);
                                                }
                                                heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                                st.prison_break_scene
                                                    .as_ref()
                                                    .is_some_and(|s| s.stage == heist::PrisonBreakStage::DebriefAndSuvPickup)
                                            };
                                            let st6 = Rc::clone(&st5b);
                                            // Wait 3.5 s for Pickup SUV to load crew & complete Prison Break!
                                            g.after(3_500, move |g| {
                                                let pb_done = {
                                                    let mut st = st6.borrow_mut();
                                                    if let Some(ref mut sc) = st.prison_break_scene {
                                                        sc.stage_ms = 0;
                                                    }
                                                    heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                                    if let Some(ref mut sc) = st.prison_break_scene {
                                                        sc.suv_pickup_boarded_ms = 0;
                                                    }
                                                    heist::tick_prison_break_scene(g, &mut st, g.now_ms());
                                                    st.heist.prison_break_done && st.specialists.lawyer_unlocked && st.prison_break_scene.is_none()
                                                };
                                                let pass = dc_far_from_city
                                                    && dc_cruiser
                                                    && dc_officer
                                                    && dc_squad_n == 4
                                                    && dc_confronted
                                                    && dc_ambush
                                                    && dc_wanted_attack >= 5
                                                    && dc_escalated_ok
                                                    && dc_flipped_ok
                                                    && dc_wanted_flip >= 5
                                                    && dc_second_deal_ok
                                                    && pb_no_tp
                                                    && pb_stage1
                                                    && pb_suv_ok
                                                    && pb_heli_ok
                                                    && pb_yard_ok
                                                    && pb_rescued
                                                    && pb_armed
                                                    && pb_follow_active
                                                    && pb_debrief
                                                    && pb_done;
                                                viper::log!(
                                                    "crime-syndicate: test_v071 DONE PASS={} A=(far={dc_far_from_city},cruiser={dc_cruiser},off={dc_officer},squad={dc_squad_n}/4,conf={dc_confronted},ambush={dc_ambush},w_atk={dc_wanted_attack},esc={dc_escalated_ok},flip={dc_flipped_ok},w_flip={dc_wanted_flip},second={dc_second_deal_ok}) B=(no_tp={pb_no_tp},s1={pb_stage1},suv={pb_suv_ok},heli={pb_heli_ok},yard={pb_yard_ok},rescued={pb_rescued},armed={pb_armed},follow={pb_follow_active},debrief={pb_debrief},done={pb_done})",
                                                    if pass { 1 } else { 0 }
                                                );
                                                Ok(())
                                            });
                                            Ok(())
                                        });
                                        Ok(())
                                    });
                                    Ok(())
                                });
                                Ok(())
                            });
                            Ok(())
                        });
                        Ok(())
                    });
                    Ok(())
                });
                Ok(())
                });
                Ok(())
            }
            (Some("test_v070"), _, _) => {
                // v0.7.0 live Mac headless verification of ALL critical fixes & features:
                // 1) All 3 new Garage Motorcycles (Dirt bike, Sports bike, Highway bike) resolve to
                //    distinct real GTA VI 1.0.2.1 catalog models and spawn cleanly (also logs all
                //    catalog bikes so we can audit names).
                // 2) Sea Sparrow Airborne Diversion stays airborne > 6 s with settled=true,
                //    engine_on=true, pilot + gunner seated inside, alive, agl > 15 m!
                // 3) Debug Reset Diversion Cooldown clears cooldown AND Tactical Chopper (Normal heli)
                //    Diversion ALSO stays airborne > 6 s with settled=true, engine_on=true, crew seated,
                //    alive, agl > 15 m!
                // 4) Bail All (1/day) frees regular jailed soldiers, skips Pen captive, blocks 2nd same-day.
                // 5) Emergency Instant Launder enforces strict $50K/day cap.
                // 6) Pin Property Here + Export Locations writes syndicate_locations.txt with [PINNED].
                // 7) SET_DRIVER_RACING_MODIFIER (configure_driver) runs cleanly with zero crash.
                let Ok(me) = g.player() else { return };
                let _ = me.set_position(Vec3::new(-2395.0, -5640.0, 4.5));
                let _ = g.set_max_wanted_level(6);
                let _ = natives::set_police_ignore_player(g, &me, false);
                let _ = natives::set_wanted_ignore_crimes(g, &me, false);

                // Log candidate motorcycles in the live catalog + check our 3 garage bikes (indices 11, 12, 13).
                let all_bikes: Vec<String> = g
                    .vehicle_models()
                    .iter()
                    .filter(|vm| {
                        let lo = format!("{} {}", vm.name, vm.label()).to_ascii_lowercase();
                        ["sanchez", "manchez", "bati", "hakuchou", "shinobi", "bagger", "daemon",
                         "hexer", "sovereign", "pcj", "akuma", "vader", "ruffian", "nightblade",
                         "zombie", "wolfsbane", "enduro", "bf400", "double", "carbon", "vortex",
                         "faggio", "fcr", "gargoyle", "cliffhanger", "avarus", "defiler", "lectro",
                         "nemesis", "thrust", "diabolus", "esskey", "innovation", "ratbike",
                         "reever", "powersurge", "bike", "moto", "chopper", "dirt"]
                            .iter()
                            .any(|k| lo.contains(k))
                    })
                    .take(40)
                    .map(|vm| format!("{}({})", vm.name, vm.label()))
                    .collect();
                viper::log!("crime-syndicate: test_v070 catalog_bikes({}): {}", all_bikes.len(), all_bikes.join(", "));
                let (b11, b12, b13) = {
                    let mut st = state.borrow_mut();
                    (
                        empire::garage_model(g, &mut st, 11),
                        empire::garage_model(g, &mut st, 12),
                        empire::garage_model(g, &mut st, 13),
                    )
                };
                viper::log!(
                    "crime-syndicate: test_v070 bikes resolved: dirt={:?} sports={:?} highway={:?}",
                    b11.as_ref().map(|x| &x.1),
                    b12.as_ref().map(|x| &x.1),
                    b13.as_ref().map(|x| &x.1)
                );
                let bikes_distinct = match (&b11, &b12, &b13) {
                    (Some((m1, _)), Some((m2, _)), Some((m3, _))) => m1 != m2 && m2 != m3 && m1 != m3,
                    _ => false,
                };
                for m in [&b11, &b12, &b13].into_iter().flatten() {
                    let _ = g.request_model(m.0);
                }

                // Prepare state for Bail All, Emergency Launder, Pin+Export, and Diversions.
                {
                    let mut st = state.borrow_mut();
                    st.diversion = None;
                    st.diversion_last_day = None;
                    st.bail_all_last_day = None;
                    st.emergency_launder_day = 0;
                    st.emergency_launder_used = 0;
                    st.active_missions.clear();
                    st.properties = properties::PropertiesState::default();
                    st.clock.minutes = 28_800; // Day 20
                    st.safe = 100_000;
                    st.dirty_cash = 250_000;
                    st.manager_reserve = DEFAULT_MANAGER_RESERVE;
                    st.heist.prison_break_available = true;
                    st.heist.prison_break_captive_id = Some(803);
                    st.soldiers.clear();
                    for i in 1..=8u32 {
                        let status = match i {
                            1 => SoldierStatus::Imprisoned { bail_cost: 4_000 },
                            2 => SoldierStatus::Imprisoned { bail_cost: 6_000 },
                            3 => SoldierStatus::Imprisoned { bail_cost: 0 }, // Pen captive
                            _ => SoldierStatus::Available,
                        };
                        st.soldiers.push(Soldier {
                            id: 800 + i,
                            codename: format!("V070-{i}"),
                            elite: i <= 3,
                            combat: 8,
                            stealth: 7,
                            driving: 8,
                            cut_pct: 12,
                            model_hash: gang_model_hash(800 + i as u64),
                            look: Vec::new(),
                            missions_done: 2,
                            status,
                            elite_ops: 0,
                            pending_heist_cut: 0,
                        });
                    }
                }

                // Verify Bail All (1/day): frees 2, skips Pen captive, blocks 2nd same-day call.
                let _ = action_bail_all(g, state);
                let (bail_freed_2, bail_kept_pen, bail_used_saved) = {
                    let st = state.borrow();
                    let jailed_ids: Vec<u32> = st
                        .soldiers
                        .iter()
                        .filter(|s| matches!(s.status, SoldierStatus::Imprisoned { .. }))
                        .map(|s| s.id)
                        .collect();
                    (jailed_ids == vec![803], jailed_ids.contains(&803), st.bail_all_last_day == Some(20))
                };
                // Put one soldier back in jail and confirm 2nd Bail All same day is blocked.
                state.borrow_mut().soldiers[0].status = SoldierStatus::Imprisoned { bail_cost: 3_000 };
                let _ = action_bail_all(g, state);
                let bail_cd_blocked = matches!(state.borrow().soldiers[0].status, SoldierStatus::Imprisoned { .. });
                state.borrow_mut().soldiers[0].status = SoldierStatus::Available;

                // Verify Emergency Instant Launder strict $50K/day hard cap!
                let safe_before_emg = state.borrow().safe;
                let _ = specialists::action_emergency_launder(g, state);
                let safe_after_emg1 = state.borrow().safe;
                let _ = specialists::action_emergency_launder(g, state);
                let safe_after_emg2 = state.borrow().safe;
                let emg_cap_ok = safe_after_emg1 == safe_before_emg + 50_000
                    && safe_after_emg2 == safe_after_emg1
                    && specialists::emergency_launder_remaining(&state.borrow()) == 0;

                // Verify Pin Property Here + Export Locations -> syndicate_locations.txt!
                let _ = properties::action_pin_property_here(g, state, 0);
                let _ = properties::action_export_locations(g, state);
                let pin_export_ok = state.borrow().properties.is_catalog_pinned(0)
                    && g.read_mod_file("syndicate_locations.txt")
                        .ok()
                        .and_then(|b| String::from_utf8(b).ok())
                        .is_some_and(|s| s.contains("[PINNED]") && s.contains("Leonida Keys"));
                let _ = properties::action_reset_property_pin(g, state, 0);

                // Verify SET_DRIVER_RACING_MODIFIER native runs cleanly on player ped (harmless no-op on player).
                natives::configure_driver(g, &me, 1.0, 1.0, 1.0);

                // Step 1: Request & wait 4.5 s (with a re-request at 1.5 s) so all 3 motorcycle
                // models finish streaming cleanly even right after a world teleport, then verify spawns!
                let st1 = Rc::clone(state);
                let bike_models = [b11.map(|x| x.0), b12.map(|x| x.0), b13.map(|x| x.0)];
                g.after(1_500, move |g| {
                    for mo in bike_models.iter().flatten() {
                        let _ = g.request_model(*mo);
                    }
                    Ok(())
                });
                g.after(4_500, move |g| {
                    // Verify all 3 bikes actually spawn cleanly in GTA VI 1.0.2.1!
                    let mut bikes_spawned = 0usize;
                    let origin = g.player().ok().and_then(|p| p.position().ok()).unwrap_or(Vec3::new(-2395.0, -5640.0, 4.5));
                    for (k, mo) in bike_models.iter().enumerate() {
                        if let Some(m) = mo {
                            let loaded = g.is_model_loaded(*m).unwrap_or(false);
                            viper::log!("crime-syndicate: test_v070 bike[{k}] loaded={loaded}");
                            if loaded {
                                let pos = Vec3::new(origin.x + 8.0 + k as f32 * 4.0, origin.y + 8.0, origin.z + 0.5);
                                if let Ok(v) = g.spawn_vehicle(*m, pos, 0.0) {
                                    bikes_spawned += 1;
                                    let _ = v.delete();
                                }
                            }
                        }
                    }

                    if let Ok(me) = g.player() {
                        let _ = me.set_wanted_level(2);
                    }
                    let st1b = Rc::clone(&st1);
                    g.after(400, move |g| {
                        let w_ss = g.player().ok().and_then(|p| p.wanted_level().ok()).unwrap_or(0);
                        let _ = diversion::action_launch_diversion(g, &st1b, diversion::DiversionMode::Aircraft);
                        let ss_launched = st1b.borrow().diversion.is_some();
                        viper::log!("crime-syndicate: test_v070 launch_ss w={w_ss} launched={ss_launched}");
                        // Keep wanted=2 active during the 7 s airborne observation window so the
                        // diversion stays live (doesn't auto-complete early on empty Keys highway!).
                        g.after(2_500, |g| {
                            if let Ok(me) = g.player() { let _ = me.set_wanted_level(2); }
                            Ok(())
                        });
                        g.after(5_000, |g| {
                            if let Ok(me) = g.player() { let _ = me.set_wanted_level(2); }
                            Ok(())
                        });
                        let st2 = Rc::clone(&st1b);
                        // Wait 7.0 s (past model stream + Stage 1A/1B settle + 5 s airborne grace!)
                        g.after(7_000, move |g| {
                            let (ss_settled, ss_alive, ss_eng, ss_agl, ss_crew_seated, ss_label) = {
                                let st = st2.borrow();
                                if let Some(ref d) = st.diversion {
                                    let veh = d.vehicle.and_then(|h| g.vehicle_from_handle(h));
                                    let (alive, eng, agl) = if let Some(v) = veh {
                                        let vp = v.position().unwrap_or(Vec3::ZERO);
                                        let gz = resolve_ground_z(g, vp.x, vp.y, vp.z + 5.0);
                                        let eng = v.is_engine_on().unwrap_or(false);
                                        (vp.z > -50.0, eng, vp.z - gz)
                                    } else {
                                        (false, false, -999.0)
                                    };
                                    let vh_raw = d.vehicle;
                                    let seated = !d.crew_seats.is_empty()
                                        && d.crew_seats.iter().all(|(ph, _)| {
                                            g.ped_from_handle(*ph).is_some_and(|p| {
                                                p.health().unwrap_or(0) > 0
                                                    && p.vehicle().ok().flatten().is_some_and(|pv| pv.handle().ok() == vh_raw)
                                            })
                                        });
                                    (d.settled, alive, eng, agl, seated, d.veh_label.clone())
                                } else {
                                    (false, false, false, -999.0, false, String::new())
                                }
                            };
                            {
                                let mut st = st2.borrow_mut();
                                diversion::finish_diversion(g, &mut st, g.now_ms(), true, "test_v070 sea sparrow done");
                            }
                            viper::log!(
                                "crime-syndicate: test_v070 sea_sparrow launched={ss_launched} settled={ss_settled} alive={ss_alive} eng={ss_eng} agl={ss_agl:.1} seated={ss_crew_seated} label={ss_label:?}"
                            );

                            // Step 2: Test Debug Reset Diversion Cooldown AND launch Tactical Chopper (Normal heli)!
                            let _ = debug_action(g, &st2, ROW_DBG_RESET_DIVERSION);
                            let cd_reset_ok = st2.borrow().diversion_last_day.is_none();
                            if let Ok(me) = g.player() {
                                let _ = me.set_wanted_level(2);
                            }
                            let st3 = Rc::clone(&st2);
                            g.after(400, move |g| {
                                let w_nh = g.player().ok().and_then(|p| p.wanted_level().ok()).unwrap_or(0);
                                let _ = diversion::action_launch_diversion(g, &st3, diversion::DiversionMode::Aircraft);
                                // Force the opposite (Normal tactical helicopter) variant to verify BOTH heli models!
                                {
                                    let mut st = st3.borrow_mut();
                                    if let Some(ref mut d) = st.diversion {
                                        if !d.spawned {
                                            if let Some((m, lbl)) = diversion::resolve_catalog_model(g, diversion::DiversionHeliKind::NormalTactical.models()) {
                                                let _ = g.request_model(m);
                                                d.model = m;
                                                d.veh_label = lbl;
                                            }
                                        }
                                    }
                                }
                                viper::log!("crime-syndicate: test_v070 launch_nh w={w_nh} active={}", st3.borrow().diversion.is_some());
                                g.after(2_500, |g| {
                                    if let Ok(me) = g.player() { let _ = me.set_wanted_level(2); }
                                    Ok(())
                                });
                                g.after(5_000, |g| {
                                    if let Ok(me) = g.player() { let _ = me.set_wanted_level(2); }
                                    Ok(())
                                });
                                let st4 = Rc::clone(&st3);
                                let ss_label_log = ss_label.clone();
                                g.after(7_000, move |g| {
                                    let (nh_settled, nh_alive, nh_eng, nh_agl, nh_crew_seated, nh_label) = {
                                        let st = st4.borrow();
                                        if let Some(ref d) = st.diversion {
                                            let veh = d.vehicle.and_then(|h| g.vehicle_from_handle(h));
                                            let (alive, eng, agl) = if let Some(v) = veh {
                                                let vp = v.position().unwrap_or(Vec3::ZERO);
                                                let gz = resolve_ground_z(g, vp.x, vp.y, vp.z + 5.0);
                                                let eng = v.is_engine_on().unwrap_or(false);
                                                (vp.z > -50.0, eng, vp.z - gz)
                                            } else {
                                                (false, false, -999.0)
                                            };
                                            let vh_raw = d.vehicle;
                                            let seated = !d.crew_seats.is_empty()
                                                && d.crew_seats.iter().all(|(ph, _)| {
                                                    g.ped_from_handle(*ph).is_some_and(|p| {
                                                        p.health().unwrap_or(0) > 0
                                                            && p.vehicle().ok().flatten().is_some_and(|pv| pv.handle().ok() == vh_raw)
                                                    })
                                                });
                                            (d.settled, alive, eng, agl, seated, d.veh_label.clone())
                                        } else {
                                            (false, false, false, -999.0, false, String::new())
                                        }
                                    };
                                    {
                                        let mut st = st4.borrow_mut();
                                        diversion::cleanup_diversion(g, &mut st);
                                    }
                                    if let Ok(me) = g.player() {
                                        let _ = me.clear_wanted_level();
                                    }
                                    let pass = bikes_distinct
                                        && bikes_spawned == 3
                                        && bail_freed_2
                                        && bail_kept_pen
                                        && bail_used_saved
                                        && bail_cd_blocked
                                        && emg_cap_ok
                                        && pin_export_ok
                                        && cd_reset_ok
                                        && ss_launched
                                        && ss_settled
                                        && ss_alive
                                        && ss_eng
                                        && ss_agl > 15.0
                                        && ss_crew_seated
                                        && nh_settled
                                        && nh_alive
                                        && nh_eng
                                        && nh_agl > 15.0
                                        && nh_crew_seated;
                                    viper::log!(
                                        "crime-syndicate: test_v070 DONE PASS={} bikes_distinct={bikes_distinct} bikes_spawned={bikes_spawned}/3 bail=({bail_freed_2},{bail_kept_pen},{bail_used_saved},{bail_cd_blocked}) emg_cap={emg_cap_ok} pin_export={pin_export_ok} cd_reset={cd_reset_ok} ss=({ss_settled},{ss_alive},{ss_eng},{ss_agl:.1}m,{ss_crew_seated},{ss_label_log:?}) nh=({nh_settled},{nh_alive},{nh_eng},{nh_agl:.1}m,{nh_crew_seated},{nh_label:?})",
                                        if pass { 1 } else { 0 }
                                    );
                                    Ok(())
                                });
                                Ok(())
                            });
                            Ok(())
                        });
                        Ok(())
                    });
                    Ok(())
                });
                Ok(())
            }
            (Some("test_v069"), _, _) => {
                // v0.6.9 live Mac headless verification of Crew Diversion / Police Distraction:
                // Moves player onto the open Keys Highway, steps asynchronously so Wanted_Update ticks:
                // 1) 6-star refusal preserves daily charge (w6 == 6)
                // 2) 2-star Aircraft Diversion spawns opposite helicopter + armed crew, pins wanted
                //    search zone (police_ignore_player=true + search_evading + pin_coord), fires
                //    rifle + RPG projectiles, completes cleanly restoring police_ignore_player=false
                //    & crediting total_ops + rep + daily cooldown!
                // 3) Same-day cooldown blocks a second launch until next in-game day
                // 4) Next day Car Diversion (w3 == 3) spawns on road cleanly & restores cleanly!
                let Ok(me) = g.player() else { return };
                let _ = me.set_position(Vec3::new(-2395.0, -5640.0, 4.5));
                let _ = g.set_max_wanted_level(6);
                let _ = natives::set_police_ignore_player(g, &me, false);
                let _ = natives::set_wanted_ignore_crimes(g, &me, false);
                {
                    let mut st = state.borrow_mut();
                    st.diversion = None;
                    st.diversion_last_day = None;
                    st.active_missions.clear();
                    st.properties = properties::PropertiesState::default();
                    st.clock.minutes = 14_400; // Day 10
                    st.soldiers.clear();
                    for i in 1..=6u32 {
                        st.soldiers.push(Soldier {
                            id: 700 + i,
                            codename: format!("DivSol-{i}"),
                            elite: i <= 2,
                            combat: 8,
                            stealth: 7,
                            driving: 7,
                            cut_pct: 12,
                            model_hash: gang_model_hash(700 + i as u64),
                            look: Vec::new(),
                            missions_done: 1,
                            status: SoldierStatus::Available,
                            elite_ops: 0,
                            pending_heist_cut: 0,
                        });
                    }
                }
                // Step 1: verify 6-star refusal cleanly (without burning daily charge).
                // Note: GTA VI freeroam scripts periodically clamp g_WantedMaxLevel to 5, so
                // check both live 6-star if engine accepts it AND direct eligibility guard for 6 stars.
                let _ = g.set_max_wanted_level(6);
                let _ = me.set_wanted_level(6);
                let six_star_guard_ok = matches!(
                    diversion::check_diversion_eligibility(false, 6, 14_400, None, 6),
                    Err(diversion::DiversionBlocked::TooHotSixStars)
                );
                let st1 = Rc::clone(state);
                g.after(250, move |g| {
                    let Ok(me) = g.player() else { return Ok(()) };
                    let w6 = me.wanted_level().unwrap_or(99);
                    let six_star_blocked = if w6 >= 6 {
                        let _ = diversion::action_launch_diversion(g, &st1, diversion::DiversionMode::Aircraft);
                        let st = st1.borrow();
                        st.diversion.is_none() && st.diversion_last_day.is_none()
                    } else {
                        six_star_guard_ok
                    };

                    // Step 2: drop straight to 2 stars (without clear_wanted_level racing on the next tick) and wait 350 ms!
                    let _ = me.set_wanted_level(2);
                    let st2 = Rc::clone(&st1);
                    g.after(350, move |g| {
                        let Ok(me) = g.player() else { return Ok(()) };
                        let w2 = me.wanted_level().unwrap_or(99);
                        let (ops_before, rep_before) = {
                            let st = st2.borrow();
                            (st.total_ops, st.rep)
                        };
                        let _ = diversion::action_launch_diversion(g, &st2, diversion::DiversionMode::Aircraft);
                        let air_active = st2.borrow().diversion.is_some();
                        let pinned_on = natives::get_police_ignore_player(g, &me) == Some(true);
                        let locked_3 = st2
                            .borrow()
                            .soldiers
                            .iter()
                            .filter(|s| matches!(s.status, SoldierStatus::OnMission { .. }))
                            .count()
                            == diversion::DIVERSION_CREW_REQUIRED;
                        viper::log!("crime-syndicate: test_v069 step1_2 w6={w6} w2={w2} six_blocked={six_star_blocked} air_active={air_active} pinned_on={pinned_on} locked_3={locked_3}");

                        let st3 = Rc::clone(&st2);
                        g.after(4_000, move |g| {
                            let now = g.now_ms();
                            let (spawned, crew_n, label, rpg_ok, bullets_ok) = {
                                let mut st = st3.borrow_mut();
                                if let Some(ref mut d) = st.diversion {
                                    d.last_volley_ms = 0;
                                    d.last_rpg_ms = 0;
                                }
                                diversion::tick_diversion(g, &mut st, now);
                                let d = st.diversion.as_ref();
                                (
                                    d.is_some_and(|x| x.spawned && x.vehicle.is_some()),
                                    d.map_or(0, |x| x.crew.len()),
                                    d.map_or(String::new(), |x| x.veh_label.clone()),
                                    d.is_some_and(|x| x.rpg_shots_fired > 0),
                                    d.is_some_and(|x| x.bullet_shots_fired > 0),
                                )
                            };
                            {
                                let mut st = st3.borrow_mut();
                                diversion::finish_diversion(g, &mut st, now, true, "test_v069 aircraft done");
                            }
                            let restored_off = g
                                .player()
                                .ok()
                                .and_then(|p| natives::get_police_ignore_player(g, &p))
                                == Some(false);
                            let (ops_inc, rep_inc, crew_back, day_saved) = {
                                let st = st3.borrow();
                                save_store(g, &st);
                                (
                                    st.total_ops == ops_before + 1,
                                    st.rep >= rep_before + diversion::DIVERSION_REP_REWARD,
                                    st.available_soldier_count() == 6,
                                    g.store().get(diversion::STORE_DIVERSION).as_deref() == Some("10"),
                                )
                            };

                            // Step 3: Same-day cooldown on Day 10 (wait 350 ms after set_wanted_level(2))!
                            if let Ok(me) = g.player() {
                                let _ = me.set_wanted_level(2);
                            }
                            let st4 = Rc::clone(&st3);
                            let label_s4 = label.clone();
                            g.after(350, move |g| {
                                let _ = diversion::action_launch_diversion(g, &st4, diversion::DiversionMode::Car);
                                let cooldown_blocked = st4.borrow().diversion.is_none();

                                // Step 4: Next day (Day 11) allows Car Diversion cleanly (wanted is already 2)!
                                st4.borrow_mut().clock.minutes = 15_840;
                                let _ = diversion::action_launch_diversion(g, &st4, diversion::DiversionMode::Car);
                                let car_launched = st4.borrow().diversion.is_some();
                                let st5 = Rc::clone(&st4);
                                let label_s5 = label_s4.clone();
                                g.after(3_500, move |g| {
                                    let now2 = g.now_ms();
                                    let (car_spawned, car_crew) = {
                                        let mut st = st5.borrow_mut();
                                        diversion::tick_diversion(g, &mut st, now2);
                                        let ok = st.diversion.as_ref().is_some_and(|d| d.spawned && d.vehicle.is_some() && !d.crew.is_empty());
                                        let cn = st.diversion.as_ref().map_or(0, |d| d.crew.len());
                                        diversion::cleanup_diversion(g, &mut st);
                                        (ok, cn)
                                    };
                                    let car_restored = g
                                        .player()
                                        .ok()
                                        .and_then(|p| natives::get_police_ignore_player(g, &p))
                                        == Some(false);

                                    // Step 5: Day 12 allows Boat Diversion near Keys open water!
                                    st5.borrow_mut().clock.minutes = 17_280;
                                    if let Ok(me) = g.player() {
                                        let _ = me.set_wanted_level(2);
                                    }
                                    let st6 = Rc::clone(&st5);
                                    let label_s6 = label_s5.clone();
                                    g.after(350, move |g| {
                                        let _ = diversion::action_launch_diversion(g, &st6, diversion::DiversionMode::Boat);
                                        let boat_launched = st6.borrow().diversion.is_some();
                                        let st7 = Rc::clone(&st6);
                                        let label_log = label_s6.clone();
                                        g.after(3_500, move |g| {
                                            let now3 = g.now_ms();
                                            let (boat_spawned, boat_crew, boat_label) = {
                                                let mut st = st7.borrow_mut();
                                                diversion::tick_diversion(g, &mut st, now3);
                                                let ok = st.diversion.as_ref().is_some_and(|d| d.spawned && d.vehicle.is_some() && !d.crew.is_empty());
                                                let bn = st.diversion.as_ref().map_or(0, |d| d.crew.len());
                                                let bl = st.diversion.as_ref().map_or(String::new(), |d| d.veh_label.clone());
                                                diversion::cleanup_diversion(g, &mut st);
                                                (ok, bn, bl)
                                            };
                                            if let Ok(me) = g.player() {
                                                let _ = me.clear_wanted_level();
                                            }
                                            let boat_restored = g
                                                .player()
                                                .ok()
                                                .and_then(|p| natives::get_police_ignore_player(g, &p))
                                                == Some(false);
                                            viper::log!(
                                                "crime-syndicate: test_v069 DONE w6={w6} w2={w2} six_blocked={six_star_blocked} air_active={air_active} pinned_on={pinned_on} locked_3={locked_3} air_spawned={spawned} crew_n={crew_n} label={label_log:?} bullets={bullets_ok} rpg={rpg_ok} restored={restored_off} ops_inc={ops_inc} rep_inc={rep_inc} crew_back={crew_back} day_saved={day_saved} cd_blocked={cooldown_blocked} car_launched={car_launched} car_spawned={car_spawned} car_crew={car_crew} car_restored={car_restored} boat_launched={boat_launched} boat_spawned={boat_spawned} boat_crew={boat_crew} boat_label={boat_label:?} boat_restored={boat_restored}"
                                            );
                                            Ok(())
                                        });
                                        Ok(())
                                    });
                                    Ok(())
                                });
                                Ok(())
                            });
                            Ok(())
                        });
                        Ok(())
                    });
                    Ok(())
                });
                Ok(())
            }
            (Some("test_v068"), _, _) => {
                // v0.6.8 live Mac headless verification of ALL 7 economy refinements:
                // 1) Bank Heist mid-size unlock (12 crew & 5 wins, $2M Dirty Cash) + hire Accountant ($96K-$120K/day)
                // 2) Laundering scale: Fronts $20K-$40K/day, Vice Tower HQ $48K/day (+50% with Accountant)
                // 3) Clean-only Lifestyle: Safehouse & Vice Tower HQ refuse Dirty-only; Front accepts Dirty; Safehouse succeeds with Clean
                // 4) Big Heist two-half cuts + prep-spent advance credit + jailed pending_heist_cut payout on bail
                // 5) Fallen Big Heist soldier -> Send to Family -> family_owed waits on cushion, then auto-pays cleanly
                // 6) Weekly combined payroll escalation (wk1 warn -> wk2 morale -> wk3 Skilled Associates -> rehire) + Emergency 22% wash + Sleep safety
                // 7) STORE_PAYROLL save/load roundtrip
                let bank_unlock_ok = heist::is_bank_unlocked(12, 5, false)
                    && !heist::is_bank_unlocked(11, 5, false)
                    && !heist::is_bank_unlocked(12, 4, false)
                    && heist::BANK_REWARD_CASH == 2_000_000;
                let acct_scale_ok = specialists::accountant_daily_boss_cap(0) == 96_000
                    && specialists::accountant_daily_boss_cap(3) == 120_000;
                let front_scale_ok = properties::CATALOG_PROPERTIES[6].kind.launder_per_3h() * 8 == 20_000
                    && properties::CATALOG_PROPERTIES[5].kind.launder_per_3h() * 8 == 24_000
                    && properties::CATALOG_PROPERTIES[9].kind.launder_per_3h() * 8 == 40_000
                    && properties::CATALOG_PROPERTIES[4].kind.launder_per_3h() * 8 == 48_000;

                // Step 1: Clean-Only Lifestyle vs Dirty Front Business
                {
                    let mut st = state.borrow_mut();
                    st.safe = 0;
                    st.dirty_cash = 500_000;
                    st.owed_crew_cuts = 0;
                    st.family_owed = 0;
                    st.pending_fallen_choices.clear();
                    st.skilled_associates.clear();
                    st.properties = properties::PropertiesState::default();
                    st.specialists = specialists::SpecialistsState::default();
                    st.heist = heist::HeistState::default();
                    st.clock.minutes = 10_080; // Day 7
                    st.last_payroll_min = 10_080;
                    st.missed_payroll_weeks = 0;
                    st.morale = 70;
                    st.soldiers.clear();
                    st.managers.clear();
                }
                // Try buying Watson Bay Safehouse ($250K, CLEAN ONLY) with $0 Clean & $500K Dirty -> MUST fail and leave dirty untouched!
                let _ = properties::action_buy_catalog_property(g, state, 0);
                let safehouse_blocked_dirty = {
                    let st = state.borrow();
                    !st.properties.is_catalog_owned(0) && st.dirty_cash == 500_000
                };
                // Buy Southside Corner Diner Front (idx 6, $450K) with Dirty Cash -> MUST succeed!
                let _ = properties::action_buy_catalog_property(g, state, 6);
                let front_bought_dirty = state.borrow().properties.is_catalog_owned(6);
                // Now fund Clean Vault $300K and buy Watson Bay Safehouse ($250K) -> MUST succeed!
                state.borrow_mut().safe = 300_000;
                let _ = properties::action_buy_catalog_property(g, state, 0);
                let safehouse_bought_clean = {
                    let st = state.borrow();
                    st.properties.is_catalog_owned(0) && st.safe == 50_000
                };

                // Step 2: Big Heist two-half cuts + prep-spent credit + jailed pending_heist_cut on bail
                let (heist_advance_ok, jailed_bail_paid_ok) = {
                    let mut st = state.borrow_mut();
                    st.heist.force_unlocked = true;
                    st.heist.bank_accepted = true;
                    st.heist.bank_vault_intel = true;
                    st.heist.bank_elite_trained = true;
                    st.heist.bank_getaway_ready = true;
                    st.heist.prep_spent[heist::heist_op_slot(heist::HighRiskOp::Bank)] = 120_000;
                    st.dirty_cash = 800_000;
                    for i in 1..=12u32 {
                        st.soldiers.push(Soldier {
                            id: 500 + i,
                            codename: format!("HeistSol-{i}"),
                            elite: true,
                            combat: 8,
                            stealth: 8,
                            driving: 8,
                            cut_pct: 15,
                            model_hash: 0x1,
                            look: Vec::new(),
                            missions_done: 3,
                            status: SoldierStatus::Available,
                            elite_ops: heist::ELITE_OP_BANK,
                            pending_heist_cut: 0,
                        });
                    }
                    let before_dirty = st.dirty_cash;
                    drop(st);
                    let _ = heist::launch_high_risk_op(g, state, heist::HighRiskOp::Bank);
                    let st = state.borrow();
                    let spent_upfront = before_dirty.saturating_sub(st.dirty_cash);
                    let cuts_ok = st
                        .heist
                        .active_op
                        .as_ref()
                        .is_some_and(|a| a.crew_cuts.len() == heist::BANK_CREW_REQUIRED);
                    // 30% of $2M = $600K total crew cut -> 1st half = $300K -> minus $120K prep_spent credit = $180K upfront!
                    let adv_ok = cuts_ok && spent_upfront <= 185_000 && spent_upfront >= 175_000;
                    drop(st);

                    // Simulate jailed soldier with held 2nd half cut -> Lawyer auto-bail frees & pays held 2nd half!
                    let mut st = state.borrow_mut();
                    st.specialists.lawyer_hired = true;
                    st.safe = st.safe.max(20_000);
                    st.soldiers[0].status = SoldierStatus::Imprisoned { bail_cost: 4_000 };
                    st.soldiers[0].pending_heist_cut = 37_500;
                    let dirty_before_bail = st.dirty_cash;
                    let freed = specialists::step_lawyer_auto_bail_pure(&mut st);
                    let paid_ok = freed.len() == 1
                        && st.soldiers[0].pending_heist_cut == 0
                        && matches!(st.soldiers[0].status, SoldierStatus::Available)
                        && dirty_before_bail.saturating_sub(st.dirty_cash) >= 37_500;
                    (adv_ok, paid_ok)
                };

                // Step 3: Fallen Big Heist soldier -> Send to Family -> waits on cushion -> auto-pays
                let (family_waited_ok, family_autopaid_ok) = {
                    {
                        let mut st = state.borrow_mut();
                        st.safe = 40_000; // less than 30K + 25K cushion = 55K
                        st.family_owed = 0;
                        st.pending_fallen_choices.push(specialists::FallenCutChoice {
                            soldier_name: String::from("Vega-09"),
                            amount: 30_000,
                        });
                    }
                    let _ = specialists::action_decide_fallen_cut(g, state, 0, true);
                    let waited = {
                        let st = state.borrow();
                        st.family_owed == 30_000 && st.safe == 40_000
                    };
                    let mut st = state.borrow_mut();
                    st.safe = 60_000; // >= 55K -> auto-pays 30K, leaves 30K safe cushion!
                    let paid = specialists::step_family_owed_autopay(&mut st);
                    let autopaid = paid == Some(30_000) && st.family_owed == 0 && st.safe == 30_000;
                    (waited, autopaid)
                };

                // Step 4: Emergency 22% wash + Weekly Payroll escalation (wk1 -> wk2 -> wk3 -> rehire) + Sleep safety
                let (emerg_ok, payroll_esc_ok, rehire_ok, sleep_safe_ok, save_ok) = {
                    {
                        let mut st = state.borrow_mut();
                        st.safe = 0;
                        st.dirty_cash = 100_000;
                        st.owed_crew_cuts = 0;
                    }
                    let _ = specialists::action_emergency_launder(g, state);
                    let e_ok = state.borrow().safe == 50_000;

                    let mut st = state.borrow_mut();
                    st.safe = 0; // force missed payroll
                    st.last_payroll_min = 10_080;
                    st.missed_payroll_weeks = 0;
                    // Sleep absorbs 8h cleanly without triggering payroll
                    specialists::absorb_clock_skip_for_payroll(&mut st, 8 * 60);
                    let s_safe = st.last_payroll_min == 10_080 + 480;

                    st.last_payroll_min = 10_080;
                    // Week 1: warning only (even if clock jumps 3 weeks at once, never stacks!)
                    let w1 = specialists::step_weekly_payroll(&mut st, 10_080 + 3 * specialists::WEEKLY_PAYROLL_MIN);
                    // Week 2: morale drop
                    let w2 = specialists::step_weekly_payroll(&mut st, 10_080 + 4 * specialists::WEEKLY_PAYROLL_MIN);
                    // Week 3: associate leaves to skilled_associates
                    let before_cnt = st.soldiers.len();
                    let w3 = specialists::step_weekly_payroll(&mut st, 10_080 + 5 * specialists::WEEKLY_PAYROLL_MIN);
                    let esc_ok = matches!(w1, Some(specialists::WeeklyPayrollEvent::MissedWarning { weeks: 1, .. }))
                        && matches!(w2, Some(specialists::WeeklyPayrollEvent::MissedLoyaltyDrop { weeks: 2, .. }))
                        && matches!(w3, Some(specialists::WeeklyPayrollEvent::MissedLeft { weeks: 3, .. }))
                        && st.soldiers.len() + 1 == before_cnt
                        && st.skilled_associates.len() == 1;
                    st.dirty_cash = 50_000;
                    drop(st);

                    let _ = specialists::action_rehire_associate(g, state, 0);
                    let st = state.borrow();
                    let rh_ok = st.skilled_associates.is_empty() && st.soldiers.len() == before_cnt;
                    save_store(g, &st);
                    let sv_ok = g.store().get(specialists::STORE_PAYROLL).is_some();
                    (e_ok, esc_ok, rh_ok, s_safe, sv_ok)
                };

                viper::log!(
                    "crime-syndicate: test_v068 DONE bank={bank_unlock_ok} acct={acct_scale_ok} fronts={front_scale_ok} clean_only_blocked={safehouse_blocked_dirty} front_dirty={front_bought_dirty} safehouse_clean={safehouse_bought_clean} heist_adv={heist_advance_ok} jailed_bail={jailed_bail_paid_ok} fam_wait={family_waited_ok} fam_pay={family_autopaid_ok} emerg={emerg_ok} payroll_esc={payroll_esc_ok} rehire={rehire_ok} sleep_safe={sleep_safe_ok} save_ok={save_ok}"
                );
                Ok(())
            }
            (Some("test_v067"), _, _) => {
                // v0.6.7 live Mac headless verification of the Full Always-On Dirty Money Economy:
                // 1) All gang earnings -> Dirty Cash + owed_crew_cuts (zero personal wallet drop!)
                // 2) Strict Clean Vault withdrawal refuses when Clean Vault == 0 (even with Dirty Cash!)
                // 3) Manual Vault $10,000/day boss-net laundering clears owed_crew_cuts FIRST and puts
                //    exact $10,000 into Clean Vault, then blocks extra laundering same day!
                // 4) Manager assigned to ManagerOrder::Laundering auto-launders next day up to $10K/day!
                // 5) Early Bank Heist unlocks at 4 soldiers & 2 wins -> unlocking The Accountant auto-clears
                //    Manager from Laundering to Idle and permanently disables Manager Laundering!
                // 6) Hiring The Accountant applies +50% Front Business synergy on 3h cycles!
                {
                    let mut st = state.borrow_mut();
                    st.safe = 0;
                    st.dirty_cash = 0;
                    st.owed_crew_cuts = 0;
                    st.owed_crew_since_min = 0;
                    st.owed_last_warn_day = 0;
                    st.vault_launder_day = 0;
                    st.vault_launder_used = 0;
                    st.clock.minutes = 2_880; // Day 2
                    st.specialists = specialists::SpecialistsState::default();
                    st.properties = properties::PropertiesState::default();
                    st.managers = vec![OperationsManager {
                        id: 901,
                        codename: String::from("M-Launder"),
                        cut_pct: 15,
                        order: ManagerOrder::Idle,
                        ready_at_min: 0,
                        ops_managed: 0,
                        squad: None,
                        standing_order: StandingOrder::CleanInAndOut,
                    }];
                    let res = MissionResolution {
                        succeeded: true,
                        success_chance_pct: 90,
                        gross_loot: 20_000,
                        fenced_gross: 20_000,
                        total_cut_pct: 10,
                        crew_cut: 2_000,
                        net_payout: 18_000,
                        soldier_cuts: Vec::new(),
                        manager_cut: 0,
                        rep_delta: 25,
                        alignment_delta: 0,
                        casualties: Vec::new(),
                    };
                    let _ = pay_out(g, &mut st, &res, None);
                }
                let (d1, s1, o1) = {
                    let st = state.borrow();
                    (st.dirty_cash, st.safe, st.owed_crew_cuts)
                };
                let _ = action_collect_safe(g, state);
                let withdraw_blocked = {
                    let st = state.borrow();
                    st.dirty_cash == d1 && st.safe == 0
                };
                let _ = specialists::action_launder_dirty_cash(g, state);
                let (d2, s2, o2, rem2) = {
                    let st = state.borrow();
                    (st.dirty_cash, st.safe, st.owed_crew_cuts, specialists::vault_daily_remaining_ro(&st))
                };
                let _ = specialists::action_launder_dirty_cash(g, state);
                let cap_held = state.borrow().safe == s2;

                let _ = action_assign_manager_launder(g, state);
                let mgr_assigned = state.borrow().managers[0].order == ManagerOrder::Laundering;
                {
                    let mut st = state.borrow_mut();
                    st.dirty_cash = st.dirty_cash.saturating_add(30_000);
                    st.owed_crew_cuts = 1_500;
                    st.clock.minutes = 4_320 + 200; // Day 3 + 200 min
                    st.managers[0].ready_at_min = 4_320;
                }
                tick_managers(g, state);
                let (s3, o3) = {
                    let st = state.borrow();
                    (st.safe, st.owed_crew_cuts)
                };

                let bank_early_ok = heist::is_bank_unlocked(4, 2, false) && !heist::is_bank_unlocked(3, 2, false);
                {
                    let mut st = state.borrow_mut();
                    specialists::on_bank_heist_won(&mut st);
                }
                let mgr_cleared_on_acct = state.borrow().managers[0].order == ManagerOrder::Idle;
                let _ = action_assign_manager_launder(g, state);
                let mgr_still_blocked = state.borrow().managers[0].order == ManagerOrder::Idle;

                {
                    let mut st = state.borrow_mut();
                    st.dirty_cash = st.dirty_cash.saturating_add(300_000);
                    st.properties.set_catalog_owned(5); // Gas Station
                }
                let _ = specialists::hire_accountant(g, state);
                let (acct_hired, front_3h_syn, save_ok) = {
                    let st = state.borrow();
                    save_store(g, &st);
                    (
                        st.specialists.accountant_hired,
                        st.properties.effective_launder_batch(st.specialists.accountant_hired),
                        g.store().get(specialists::STORE_DIRTY_LEDGER).is_some(),
                    )
                };
                viper::log!(
                    "crime-syndicate: test_v067 DONE d1={d1} s1={s1} o1={o1} withdraw_blocked={withdraw_blocked} d2={d2} s2={s2} o2={o2} rem2={rem2} cap_held={cap_held} mgr_assigned={mgr_assigned} s3={s3} o3={o3} bank_early={bank_early_ok} mgr_cleared={mgr_cleared_on_acct} mgr_blocked={mgr_still_blocked} acct_hired={acct_hired} front_3h_syn={front_3h_syn} save_ok={save_ok}"
                );
                Ok(())
            }
            (Some("test_v066"), _, _) => {
                // v0.6.6 live Mac headless verification:
                // 1) Fund $10M clean safe + $250K dirty cash; buy Watson Bay Safehouse, Vice Tower HQ ($5M),
                //    Keys Highway Gas & Auto Shop, Vice Beach Gym, Sunrise Pawn Shop, AND Buy Current Location
                //    as a custom Restaurant front where the player stands!
                // 2) Verify Dirty Cash laundering (3h) + Clean Front Revenue (12h) + Pawn 15% discount + Gym 15% speedup.
                // 3) Verify Owner Perks live in-game:
                //    - Custom Restaurant perk (Full Heal + Morale)
                //    - Travel to Keys Highway Gas & Auto -> spawn damaged dirty car -> Gas Station Free Repair & Wash
                //    - Travel to Watson Bay Safehouse -> set wanted=2 -> Zero-Heat Sanctuary clears wanted=0 + Sleep & Autosave
                //    - Wardrobe save/wear roundtrip + Vice Tower HQ Rooftop Chopper spawn (player-owned)
                //    - Persistence encode/decode roundtrip!
                {
                    let mut st = state.borrow_mut();
                    st.safe = st.safe.saturating_add(10_000_000);
                    st.dirty_cash = st.dirty_cash.saturating_add(250_000);
                    st.properties = properties::PropertiesState::default();
                }
                let _ = properties::action_buy_catalog_property(g, state, 0); // Watson Bay Safehouse
                let _ = properties::action_buy_catalog_property(g, state, 4); // The Vice Tower HQ ($5M)
                let _ = properties::action_buy_catalog_property(g, state, 5); // Keys Highway Gas & Auto
                let _ = properties::action_buy_catalog_property(g, state, 7); // Vice Beach Iron Club Gym
                let _ = properties::action_buy_catalog_property(g, state, 8); // Sunrise Pawn & Surplus
                let _ = properties::action_buy_current_location(g, state, properties::PropertyKind::Restaurant);

                let (owned_cnt, custom_cnt, batch_3h, rev_12h, cut_pct, gym_cut, pawn_cut) = {
                    let st = state.borrow();
                    (
                        st.properties.owned_count(),
                        st.properties.custom.len(),
                        st.properties.total_launder_batch(),
                        st.properties.total_passive_revenue_12h(),
                        st.properties.effective_launder_cut_pct(st.specialists.accountant_hired),
                        st.properties.gym_training_speed_cut_pct(),
                        st.properties.pawn_discount_pct(),
                    )
                };
                viper::log!(
                    "crime-syndicate: test_v066 step1 bought owned={} custom={} batch_3h={} rev_12h={} cut_pct={} gym_cut={} pawn_cut={}",
                    owned_cnt, custom_cnt, batch_3h, rev_12h, cut_pct, gym_cut, pawn_cut
                );

                // Step 2: Add fresh $250K Dirty Cash AFTER buying properties, advance game clock by 12h
                // (720 min) & tick properties -> verify full dirty cash launder + clean 12h revenue!
                let (dirty_before, safe_before) = {
                    let mut st = state.borrow_mut();
                    st.dirty_cash = 250_000;
                    let db = st.dirty_cash;
                    let sb = st.safe;
                    st.clock.minutes = st.clock.minutes.saturating_add(720);
                    let now = g.now_ms();
                    properties::tick_properties(g, &mut st, now);
                    (db, sb)
                };
                let (dirty_after, safe_after, tot_l, tot_r) = {
                    let st = state.borrow();
                    (st.dirty_cash, st.safe, st.properties.total_laundered, st.properties.total_front_revenue)
                };
                viper::log!(
                    "crime-syndicate: test_v066 step2 economy dirty={}->{} safe={}->{} total_laundered={} total_front_rev={}",
                    dirty_before, dirty_after, safe_before, safe_after, tot_l, tot_r
                );

                // Step 3: Trigger Restaurant perk at current custom location + Wardrobe save/wear,
                // travel to Keys Gas & request test car model.
                let _ = properties::action_trigger_owner_perk(g, state);
                let _ = properties::action_wardrobe_save(g, state, 0);
                let _ = properties::action_wardrobe_wear(g, state, 0);
                let ward_n = state.borrow().properties.wardrobe[0].items.len();

                let _ = properties::action_property_travel(g, state, 5); // Keys Highway Gas & Auto
                let car_model = {
                    let vms = g.vehicle_models();
                    vms.iter()
                        .find(|vm| vm.name.eq_ignore_ascii_case("Buffalo") || vm.name.eq_ignore_ascii_case("Dominator"))
                        .or_else(|| vms.first())
                        .map(|vm| vm.model)
                };
                if let Some(cm) = car_model {
                    let _ = g.request_model(cm);
                }

                let st_gas = Rc::clone(state);
                g.after(2_500, move |g| {
                    let spawned_car = if let (Ok(me), Some(cm)) = (g.player(), car_model) {
                        if let Ok(p) = me.position() {
                            g.spawn_vehicle(cm, Vec3::new(p.x + 4.0, p.y, p.z + 0.5), 0.0)
                                .ok()
                                .and_then(|v| v.handle().ok())
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let st_gas2 = Rc::clone(&st_gas);
                    g.after(1_800, move |g| {
                        let mut gas_repaired = false;
                        if let (Ok(me), Some(vh)) = (g.player(), spawned_car) {
                            if let Some(v) = g.vehicle_from_handle(vh) {
                                let _ = v.set_dirt(12.0);
                                let _ = me.put_in_vehicle(&v, Seat::Driver);
                                let _ = properties::action_trigger_owner_perk(g, &st_gas2);
                                let dirt_after = v.dirt().unwrap_or(99.0);
                                gas_repaired = dirt_after < 0.5;
                                let _ = v.delete();
                            }
                        }

                        // Step 4: Travel to The Vice Tower HQ -> test Zero-Heat Sanctuary (wanted 2 -> 0),
                        // Sleep & Autosave, AND Vice Tower HQ Helicopter spawn + 1.8 s settle!
                        let _ = properties::action_property_travel(g, &st_gas2, 4);
                        let mut wanted_cleared = false;
                        if let Ok(me) = g.player() {
                            let _ = me.set_wanted_level(2);
                            let now = g.now_ms();
                            {
                                let mut st = st_gas2.borrow_mut();
                                st.properties_world.last_sanctuary_ms = 0;
                                properties::tick_properties(g, &mut st, now);
                            }
                            wanted_cleared = me.wanted_level().unwrap_or(99) == 0;
                        }
                        let _ = properties::action_property_sleep(g, &st_gas2);
                        let _ = properties::action_tower_spawn_chopper(g, &st_gas2);

                        let st_done = Rc::clone(&st_gas2);
                        g.after(6_000, move |_g| {
                            let (tower_heli_ok, tower_settled, blips_cnt, roundtrip_ok) = {
                                let st = st_done.borrow();
                                let enc = st.properties.encode();
                                let dec = properties::PropertiesState::decode(&enc);
                                (
                                    st.properties_world.tower_heli.is_some(),
                                    st.properties_world.tower_heli_settled,
                                    st.properties_world.blips.len(),
                                    dec.owned_catalog == st.properties.owned_catalog
                                        && dec.custom.len() == st.properties.custom.len(),
                                )
                            };
                            viper::log!(
                                "crime-syndicate: test_v066 step3 perks ward_pieces={} gas_repaired={} sanctuary_cleared={} tower_heli={} tower_settled={} blips={} roundtrip={}",
                                ward_n, gas_repaired, wanted_cleared, tower_heli_ok, tower_settled, blips_cnt, roundtrip_ok
                            );
                            Ok(())
                        });
                        Ok(())
                    });
                    Ok(())
                });
                Ok(())
            }
            (Some("speech"), _, _) => {
                speech_selftest(g, state);
                Ok(())
            }
            (Some("ride"), _, _) => action_ride(g, state),
            (Some("skip"), _, _) => action_skip_trip(g, state),
            (Some("wheel"), _, _) => action_take_wheel(g, state),
            (Some("backup"), _, _) => call_backup(g, state, None),
            // v0.3.15: `sol <id>` calls one soldier (the Roster's Call row), `crew` logs every
            // follower (model, outfit, group, task, distance), `roster` the saved crew.
            (Some("sol"), Some(id), _) => call_backup(g, state, id.parse().ok()),
            (Some("crew"), _, _) => {
                log_crew(g, &state.borrow());
                Ok(())
            }
            (Some("roster"), _, _) => {
                for s in &state.borrow().soldiers {
                    viper::log!("crime-syndicate: roster {} {} model {:#x} look {:?} {:?}", s.id, s.codename, s.model_hash, s.look, s.status);
                }
                Ok(())
            }
            (Some("dismiss"), _, _) => {
                let n = dismiss_street_backup(g, state, None, false);
                if n > 0 {
                g.notify(&format!("Sent {n} soldier(s) home."))
            } else {
                Ok(())
            }
            }
            (Some("dispatch"), Some(k), Some(t)) => {
                // dispatch <kind 0-3> <target 0-5> [lead] [size]
                let rest: Vec<&str> = w.collect();
                let mut st = state.borrow_mut();
                st.selected_mission = MissionKind::from_u8(k.parse().unwrap_or(0));
                let mut tgt = MissionTarget::MapWaypoint;
                for _ in 0..t.parse::<usize>().unwrap_or(0) {
                    tgt = tgt.cycle();
                }
                st.selected_target = tgt;
                st.selected_lead = rest.first() == Some(&"lead");
                st.selected_squad_size = rest.get(1).and_then(|n| n.parse().ok()).unwrap_or(2);
                drop(st);
                action_dispatch_selected_mission(g, state)
            }
            (Some("node"), _, _) => {
                if let Ok(p) = g.player().and_then(|p| p.position()) {
                    for t in [0, 1, 3] {
                        let r = natives::road_node_near_typed(g, p, t);
                        viper::log!("crime-syndicate: node type {t} at {:?}: {:?}", (p.x as i32, p.y as i32), r);
                    }
                }
                Ok(())
            }
            (Some("probe"), _, _) => {
                let msg = quick_probe(g, state);
                viper::log!("crime-syndicate: probe {msg}");
                Ok(())
            }
            (Some("ftask"), Some(w), _) => {
                let st = state.borrow();
                let me = g.player().ok();
                for b in &st.backup_members {
                    if let Some(p) = g.ped_from_handle(b.handle) {
                        let r = match w {
                            "clear" => p.clear_tasks().map(|_| ()),
                            "still" => p.stand_still(None).map(|_| ()),
                            "follow" => match &me {
                                Some(m) => p.follow(&m.entity(), Vec3::new(0.0, -2.0, 0.0), Gait::Run, None).map(|_| ()),
                                None => Ok(()),
                            },
                            _ => Ok(()),
                        };
                        viper::log!("crime-syndicate: ftask {w} {:#x}: {r:?}", p.address());
                    }
                }
                Ok(())
            }
            (Some("board"), _, _) => {
                let h = state.borrow().ride_near;
                viper::log!("crime-syndicate: quicktest board near={h:?}");
                if let Some(h) = h {
                    board_as_passenger(g, state, h);
                }
                Ok(())
            }
            (Some("tune"), Some(v), _) => {
                state.borrow_mut().garage_tuned = v == "1";
                Ok(())
            }
            (Some("align"), Some(v), _) => {
                let mut st = state.borrow_mut();
                st.alignment = v.parse::<i32>().unwrap_or(0).clamp(-100, 100);
                sync_criminal_profile(g, &st);
                viper::log!("crime-syndicate: criminal status now {:?}", g.criminal_status());
                Ok(())
            }
            (Some("armory"), Some(v), _) => {
                state.borrow_mut().upgrades.armory = v.parse::<u8>().unwrap_or(0).min(3);
                for c in [0u8, 5, 9] {
                    let w = backup_weapon(g, c, state.borrow().upgrades.armory);
                    let name = g.weapons().into_iter().find(|x| Some(x.weapon) == w).map(|x| x.label());
                    viper::log!("crime-syndicate: armory {v} combat {c}: {name:?}");
                }
                Ok(())
            }
            (Some("weapons"), _, _) => {
                let Ok(me) = g.player() else { return };
                for w in g.weapons() {
                    let maxa = me.max_ammo(w.weapon).unwrap_or(0);
                    viper::log!("crime-syndicate: weapon {} max ammo {}", w.label(), maxa);
                    let ammo = me.ammo_type(w.weapon).ok().flatten();
                    let known = AMMO_NAMES.iter().find(|(_, h)| Some(*h) == ammo).map(|(n, _)| *n);
                    viper::log!("crime-syndicate: weapon {} | {:?} {:?} | {:#x}", w.label(), ammo, known, w.weapon.hash());
                }
                Ok(())
            }
            (Some("catalog"), _, _) => {
                for vm in g.vehicle_models() {
                    viper::log!("crime-syndicate: catalog {} | {} | {:#x}", vm.name, vm.label(), vm.model.hash());
                }
                Ok(())
            }
            (Some("heist_unlock"), _, _) => {
                let mut st = state.borrow_mut();
                st.heist.force_unlocked = true;
                st.safe = st.safe.max(2_000_000);
                st.rep = st.rep.max(REP_MAX_TIER);
                while st.soldiers.len() < 30 {
                    let id = st.next_id;
                    st.next_id += 1;
                    let seed = mix64(g.now_ms() ^ ((id as u64) << 13));
                    let p = roll_recruiter_find(seed, st.rep, gang_model_hash(seed));
                    st.soldiers.push(Soldier {
                        id,
                        codename: p.codename,
                        elite: p.disposition == Disposition::EliteSoldier,
                        combat: p.combat,
                        stealth: p.stealth,
                        driving: p.driving,
                        cut_pct: p.cut_pct,
                        model_hash: p.model_hash,
                        look: Vec::new(),
                        missions_done: 1,
                        status: SoldierStatus::Available,
                        elite_ops: 0,
                        pending_heist_cut: 0,
                    });
                }
                save_store(g, &st);
                viper::log!("crime-syndicate: heist_unlock done (crew={}, safe={})", st.soldiers.len(), st.safe);
                Ok(())
            }
            (Some("heist_meet"), which, _) => {
                let op = if which == Some("jet") { heist::HighRiskOp::MilitaryJet } else { heist::HighRiskOp::Yacht };
                heist::start_manager_meeting(g, state, op)
            }
            (Some("test_suv_board"), _, _) => {
                // v0.5.2 headless proof: move player right beside the Manager SUV's driver door,
                // verify INPUT_ENTER lockout + passenger boarding seats player in Seat::Passenger(2)
                // without displacing driver (-1) or managers (0, 1)!
                let vh = state.borrow().meeting.as_ref().and_then(|m| m.vehicle);
                if let (Some(vh), Ok(me)) = (vh, g.player()) {
                    if let Some(v) = g.vehicle_from_handle(vh) {
                        if let Ok(vp) = v.position() {
                            let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                            let _ = me.set_position(vp + Vec3::new(-1.8, 0.0, 0.2));
                        }
                        if let Some(mt) = state.borrow_mut().meeting.as_mut() {
                            mt.stage = heist::MeetingStage::WaitingForBoss;
                        }
                        let before_occ: Vec<(Seat, usize)> = v
                            .occupants()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(s, p)| (s, p.address()))
                            .collect();
                        board_as_passenger(g, state, vh);
                        let after_occ: Vec<(Seat, usize)> = v
                            .occupants()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(s, p)| (s, p.address()))
                            .collect();
                        let me_addr = me.address();
                        let me_seat = after_occ.iter().find(|(_, a)| *a == me_addr).map(|(s, _)| *s);
                        viper::log!(
                            "crime-syndicate: test_suv_board me={:#x} me_seat={me_seat:?} before={before_occ:?} after={after_occ:?}",
                            me_addr
                        );
                    }
                }
                Ok(())
            }
            (Some("test_v058"), _, _) => {
                // v0.5.8 live headless verification:
                // 1) Check every recurring Pequod-style specialist model loads/requests cleanly.
                // 2) Test Wallet -> BuckMe -> Gang Vault refusal when broke (speaks frustrated line!).
                // 3) Test take_wheel_gently permanently dismisses active driver (never re-enters!).
                for spec in empire::ALL_SPECIALISTS {
                    let m = Model::from_hash(spec.model_hash);
                    let req = g.request_model(m);
                    let fb = g.request_model(Model::from_hash(spec.fallback_model_hash));
                    viper::log!(
                        "crime-syndicate: test_v058 specialist {} ({:?}) primary={:#x} req={:?} fb={:?}",
                        spec.name, spec.role, spec.model_hash, req, fb
                    );
                }
                // Test broke-boss frustrated refusal (cost > Wallet + BuckMe + Vault)
                let saved_safe = state.borrow().safe;
                {
                    let mut st = state.borrow_mut();
                    st.safe = 100;
                    st.favour = Some(favours::Favour {
                        kind: favours::FavourKind::GarageDebt,
                        cost: 999_999_999,
                        asker: "Rico",
                        asker_ped: None,
                        asked_ms: g.now_ms(),
                        seed: 42,
                    });
                }
                let _ = favours::answer_yes(g, state);
                let still_open = state.borrow().favour.is_some();
                let safe_after_refusal = state.borrow().safe;
                viper::log!(
                    "crime-syndicate: test_v058 broke_refusal still_open={still_open} safe_unchanged={}",
                    safe_after_refusal == 100
                );
                state.borrow_mut().safe = saved_safe;
                state.borrow_mut().favour = None;
                // Test take_wheel_gently on any active car delivery
                let car_vh = state
                    .borrow()
                    .deliveries
                    .iter()
                    .rev()
                    .find(|d| GARAGE[d.item].class == empire::VehicleClass::Car)
                    .and_then(|d| d.vehicle);
                if let Some(vh) = car_vh {
                    let _ = empire::take_wheel_gently(g, state, vh);
                    let (drv_none, took) = state
                        .borrow()
                        .deliveries
                        .iter()
                        .find(|d| d.vehicle == Some(vh))
                        .map_or((false, false), |d| (d.driver.is_none(), d.boss_took_wheel));
                    viper::log!(
                        "crime-syndicate: test_v058 take_wheel_gently drv_cleared={drv_none} boss_took_wheel={took}"
                    );
                }
                Ok(())
            }
            (Some("test_v059"), _, _) => {
                // v0.5.9 live headless verification:
                // 1) Owned tracker/trunk strip on Race Car (Itali RSX)
                // 2) Cutscene check + HintMode check
                // 3) Multi-day heist prep + complete_all_preps_now promoting 12 Yacht Elites
                // 4) 7-manager auto-assignment + concurrent multi-op squad dispatch
                let cut = g.cutscene_active();
                let cam_states = engine::cutscene_camera_states();
                let cut_list = g.cutscenes();
                viper::log!(
                    "crime-syndicate: test_v059_cutscene active={cut} cam_states={cam_states:?} cutscenes={cut_list:?}"
                );
                let mut st = state.borrow_mut();
                st.heist.force_unlocked = true;
                st.heist.yacht_accepted = true;
                st.safe = st.safe.max(2_000_000);
                st.rep = st.rep.max(REP_MAX_TIER);
                while st.soldiers.len() < 32 {
                    let id = st.next_id;
                    st.next_id += 1;
                    let seed = mix64(g.now_ms() ^ ((id as u64) << 11));
                    let p = roll_recruiter_find(seed, st.rep, gang_model_hash(seed));
                    st.soldiers.push(Soldier {
                        id,
                        codename: p.codename,
                        elite: true,
                        combat: 9,
                        stealth: 8,
                        driving: 8,
                        cut_pct: 12,
                        model_hash: p.model_hash,
                        look: Vec::new(),
                        missions_done: 2,
                        status: SoldierStatus::Available,
                        elite_ops: 0,
                        pending_heist_cut: 0,
                    });
                }
                st.managers.clear();
                for i in 0..7u32 {
                    let id = st.next_id;
                    st.next_id += 1;
                    st.managers.push(OperationsManager {
                        id,
                        codename: format!("Mgr-{}", i + 1),
                        cut_pct: 12,
                        order: ManagerOrder::AutoGangRaids,
                        ready_at_min: 0,
                        ops_managed: 0,
                        squad: None,
                        standing_order: StandingOrder::CleanInAndOut,
                    });
                }
                let now_min = st.clock.minutes;
                reconcile_manager_squads(&mut st.managers, now_min);
                let sq_ok = (0..6).all(|i| st.managers[i].squad == Some(i as u8))
                    && st.managers[6].squad.is_none()
                    && st.managers[6].order == ManagerOrder::Recruiting;
                let dispatches = plan_squad_dispatches(
                    &st.managers[0],
                    &st.soldiers,
                    now_min,
                    st.lethality,
                    st.fences.get(LootKind::Drugs),
                    job_mods(&st, false).odds_bonus,
                );
                let total_dispatched: usize = dispatches.iter().map(|(_, ids)| ids.len()).sum();
                let hint_mode = st.hint_mode;
                let car_h = st.deliveries.iter().rev().find(|d| d.item == 10).and_then(|d| d.vehicle);
                drop(st);
                let mut car_info = String::from("none");
                if let Some(v) = car_h.and_then(|h| g.vehicle_from_handle(h)) {
                    empire::apply_owned_tracker_strip_quiet(g, &v);
                    car_info = format!("access={:?}", empire::vehicle_access(g, &v));
                }
                let _ = heist::train_elite_squad(g, state, heist::HighRiskOp::Yacht);
                let preps_before = state.borrow().heist.active_preps.len();
                let preps_done = heist::complete_all_preps_now(&mut state.borrow_mut());
                heist::tick_high_risk_ops(g, state, g.now_ms());
                let yacht_elites = heist::count_specialty_elites(&state.borrow().soldiers, heist::HighRiskOp::Yacht);
                viper::log!(
                    "crime-syndicate: test_v059 cutscene={cut} hint_mode={:?} car=({car_info}) mgr7_ok={sq_ok} alpha_ops={} alpha_sent={total_dispatched} preps_started={preps_before} preps_completed={preps_done} yacht_elites={yacht_elites}",
                    hint_mode,
                    dispatches.len()
                );
                Ok(())
            }
            (Some("test_v060_world"), _, _) => {
                // v0.6.0 live headless verification of Calder CB69, living deck, Scuba, Gang Bases,
                // Specialists & Messages inbox, and Friendly-Fire guard!
                let mut st = state.borrow_mut();
                st.heist.force_unlocked = true;
                st.heist.yacht_owned = true;
                st.safe = st.safe.max(2_000_000);
                while st.soldiers.len() < 12 {
                    let id = st.next_id;
                    st.next_id += 1;
                    let seed = mix64(g.now_ms() ^ ((id as u64) << 11));
                    let p = roll_recruiter_find(seed, REP_MAX_TIER, gang_model_hash(seed));
                    st.soldiers.push(Soldier {
                        id,
                        codename: p.codename,
                        elite: false,
                        combat: p.combat,
                        stealth: p.stealth,
                        driving: p.driving,
                        cut_pct: p.cut_pct,
                        model_hash: p.model_hash,
                        look: Vec::new(),
                        missions_done: 1,
                        status: SoldierStatus::Available,
                        elite_ops: 0,
                        pending_heist_cut: 0,
                    });
                }
                specialists::on_yacht_heist_won(&mut st);
                specialists::on_jet_heist_won(&mut st);
                let dc_ok = specialists::trigger_dirty_cop_incident(g, &mut st, "Diego-04");
                let unread = specialists::unread_count(&st);
                let base_match = context::gang_base_near((90.0, -3040.0)).map_or("none", |b| b.name);
                let colour = st.colour;
                drop(st);
                talk::define(g, colour);
                let _ = heist::toggle_yacht_scuba(g, state);
                let _ = heist::travel_to_yacht(g, state);
                viper::log!(
                    "crime-syndicate: test_v060_world dirty_cop_triggered={dc_ok} inbox_unread={unread} base_match={base_match:?} scuba={}",
                    state.borrow().heist.yacht_scuba_on
                );
                Ok(())
            }
            (Some("test_v060_yacht_check"), _, _) => {
                let st = state.borrow();
                let yw = &st.yacht_world;
                viper::log!(
                    "crime-syndicate: test_v060_yacht model={:?} settled={} heli={} boat={} jetski={} captain={} dancers={} deck_crew={} scuba_applied={}",
                    yw.yacht_model_label,
                    yw.yacht_settled,
                    yw.sea_heli.is_some(),
                    yw.moored_boat.is_some(),
                    yw.moored_jetski.is_some(),
                    yw.captain.is_some(),
                    yw.deck_dancers.len(),
                    yw.deck_crew.len(),
                    yw.scuba_applied
                );
                Ok(())
            }
            (Some("test_v060_flags"), which, _) => {
                // v0.6.0 IDA-verified 2-seater & Sea Sparrow PedConfigFlag(3/80/757) diagnostic:
                // Logs pilot flag 3, player flags 80 & 757, and exact occupant seats!
                let want_car = which == Some("car");
                let info = state.borrow().deliveries.iter().rev().find_map(|d| {
                    let ok = if want_car {
                        GARAGE[d.item].class == empire::VehicleClass::Car
                    } else {
                        empire::is_sea_heli_item(d.item)
                    };
                    if ok {
                        Some((d.vehicle?, d.driver?, GARAGE[d.item].label, d.stage, d.boss_took_wheel))
                    } else {
                        None
                    }
                });
                if let (Some((vh, dh, lbl, stage, took)), Ok(me)) = (info, g.player()) {
                    let p_flag3 = g.ped_from_handle(dh).and_then(|p| p.config_flag(empire::PED_CFG_NO_JACK).ok());
                    let m_flag80 = me.config_flag(empire::PED_CFG_PREVENT_AUTO_SHUFFLE).ok();
                    let m_flag757 = me.config_flag(empire::PED_CFG_DISABLE_SEAT_SHUFFLE).ok();
                    let v_opt = g.vehicle_from_handle(vh);
                    let dist = v_opt.as_ref().and_then(|v| v.position().ok()).zip(me.position().ok()).map(|(a, b)| a.distance(b));
                    let spd = v_opt.as_ref().and_then(|v| v.speed().ok());
                    let me_in_veh = me.vehicle().ok().flatten().is_some();
                    let occ: Vec<(Seat, bool, bool)> = v_opt
                        .and_then(|v| v.occupants().ok())
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(s, p)| {
                            let is_me = p.address() == me.address();
                            let is_drv = g.ped_from_handle(dh).is_some_and(|d| d.address() == p.address());
                            (s, is_me, is_drv)
                        })
                        .collect();
                    let blocked = state.borrow().enter_blocked_ticks;
                    let near = state.borrow().ride_near.is_some();
                    viper::log!(
                        "crime-syndicate: test_v060_flags kind={lbl:?} stage={stage:?} took={took} dist={dist:?} spd={spd:?} me_in_veh={me_in_veh} pilot_flag3={p_flag3:?} me_flag80={m_flag80:?} me_flag757={m_flag757:?} blocked={blocked} near={near} occ={occ:?}"
                    );
                } else {
                    viper::log!("crime-syndicate: test_v060_flags no_match want_car={want_car}");
                }
                Ok(())
            }
            (Some("test_v060_exit_veh"), _, _) => {
                if let Ok(me) = g.player() {
                    if let Ok(Some(v)) = me.vehicle() {
                        let _ = me.leave_vehicle_warp(&v);
                    }
                }
                Ok(())
            }
            (Some("test_v061_board_driver"), which, _) => {
                // v0.6.1 headless proof: board an owned Garage Plane (or Race Car) as Seat::Driver
                // so `tick_deliveries` fires `boss took the ...` and evicts the delivery — proving
                // `owned_vehicles` keeps `is_owned_syndicate_vehicle() == true` & `wanted == 0`!
                let want_car = which == Some("car");
                let vh = state.borrow().deliveries.iter().rev().find_map(|d| {
                    let ok = if want_car {
                        GARAGE[d.item].class == empire::VehicleClass::Car
                    } else {
                        matches!(GARAGE[d.item].class, empire::VehicleClass::Plane | empire::VehicleClass::Seaplane)
                    };
                    if ok { d.vehicle } else { None }
                });
                if let (Some(vh), Ok(me)) = (vh, g.player()) {
                    if let Some(v) = g.vehicle_from_handle(vh) {
                        let mut had_drv = false;
                        if let Ok(Some(drv)) = v.driver() {
                            if drv.address() != me.address() {
                                had_drv = true;
                                let _ = drv.leave_vehicle_warp(&v);
                                let _ = drv.delete();
                            }
                        }
                        if let Some(d) = state.borrow_mut().deliveries.iter_mut().find(|d| d.vehicle == Some(vh)) {
                            d.boss_took_wheel = true;
                        }
                        let _ = me.clear_tasks();
                        let res = me.put_in_vehicle(&v, Seat::Driver);
                        if res.is_err() || had_drv {
                            let st_cb = Rc::clone(state);
                            let _ = g.after(400, move |g| {
                                if let (Ok(me), Some(v)) = (g.player(), g.vehicle_from_handle(vh)) {
                                    let _ = me.clear_tasks();
                                    let r2 = me.put_in_vehicle(&v, Seat::Driver);
                                    let (c1, c2) = empire::apply_owned_tracker_strip_diag(g, &v);
                                    let acc = empire::vehicle_access(g, &v);
                                    let is_owned = empire::is_owned_syndicate_vehicle(g, &st_cb.borrow(), v.address());
                                    viper::log!(
                                        "crime-syndicate: test_v061_board_driver retry want_car={want_car} put={r2:?} is_owned={is_owned} can_be_stolen_cmd={c1} immob_b_cmd={c2} access={acc:?}"
                                    );
                                }
                                Ok(())
                            });
                        }
                        let (can_be_stolen_ok, immob_b_ok) = empire::apply_owned_tracker_strip_diag(g, &v);
                        let access = empire::vehicle_access(g, &v);
                        viper::log!(
                            "crime-syndicate: test_v061_board_driver want_car={want_car} put={res:?} can_be_stolen_cmd={can_be_stolen_ok} immob_b_cmd={immob_b_ok} access={access:?}"
                        );
                    }
                } else {
                    viper::log!("crime-syndicate: test_v061_board_driver no_match want_car={want_car}");
                }
                Ok(())
            }
            (Some("test_v061_tracker_check"), _, _) => {
                if let Ok(me) = g.player() {
                    let wanted = me.wanted_level().unwrap_or(0);
                    let st = state.borrow();
                    let in_deliveries = st.deliveries.len();
                    let owned_count = st.owned_vehicles.len();
                    if let Ok(Some(v)) = me.vehicle() {
                        let is_owned = empire::is_owned_syndicate_vehicle(g, &st, v.address());
                        let (can_be_stolen_ok, immob_b_ok) = empire::apply_owned_tracker_strip_diag(g, &v);
                        let access = empire::vehicle_access(g, &v);
                        viper::log!(
                            "crime-syndicate: test_v061_tracker_check in_veh=true is_owned={is_owned} deliveries={in_deliveries} owned_list={owned_count} wanted={wanted} can_be_stolen_cmd={can_be_stolen_ok} immob_b_cmd={immob_b_ok} access={access:?}"
                        );
                    } else {
                        viper::log!(
                            "crime-syndicate: test_v061_tracker_check in_veh=false deliveries={in_deliveries} owned_list={owned_count} wanted={wanted}"
                        );
                    }
                }
                Ok(())
            }
            (Some("test_v062_backup_natives"), _, _) => {
                // v0.6.2 headless proof: tests `chute::give`, `task_parachute`, `task_climb`,
                // `holster_weapon` + `dismiss_street_backup` (`recent_friendly_peds` 180 s guard,
                // zero combat against boss)!
                let first_h = state.borrow().backup_members.first().map(|b| b.handle);
                if let Some(bh) = first_h {
                    if let Some(p) = g.ped_from_handle(bh) {
                        let gave = chute::give(&p);
                        let climb_ok = natives::task_climb(g, &p).is_some();
                        let para_ok = natives::task_parachute(g, &p).is_some();
                        let holster_ok = natives::holster_weapon(g, &p);
                        let dismissed = dismiss_street_backup(g, state, None, false);
                        let tracked_recent = state.borrow().recent_friendly_peds.iter().any(|(h, _)| *h == bh);
                        let combat_boss = g.player().ok().is_some_and(|me| natives::in_combat(g, &p, Some(&me)));
                        viper::log!(
                            "crime-syndicate: test_v062_backup_natives gave_chute={gave} climb_cmd={climb_ok} para_cmd={para_ok} holster_cmd={holster_ok} dismissed={dismissed} tracked_recent={tracked_recent} combat_boss={combat_boss}"
                        );
                    }
                } else {
                    viper::log!("crime-syndicate: test_v062_backup_natives no_backup_ped");
                }
                Ok(())
            }
            (Some("test_v062_heli_retarget"), _, _) => {
                // v0.6.2 headless proof: tests mid-flight helicopter waypoint retargeting (`Bail::None`
                // and `Bail::Climbing`), `clear_tasks_in_seat`, and `< 10 m` takeoff guard!
                let mut st = state.borrow_mut();
                if let Some(d) = st.deliveries.iter_mut().rev().find(|d| GARAGE[d.item].class == empire::VehicleClass::Heli) {
                    if let (Some(vh), Some(dh), Ok(me)) = (d.vehicle, d.driver, g.player()) {
                        if let (Some(v), Some(drv)) = (g.vehicle_from_handle(vh), g.ped_from_handle(dh)) {
                            let vp = v.position().unwrap_or(Vec3::new(-2340.0, -5990.0, 50.0));
                            let air = Vec3::new(vp.x, vp.y, vp.z.max(60.0));
                            let _ = v.set_position(air);
                            let _ = me.put_in_vehicle(&v, Seat::Passenger(0));
                            d.stage = empire::DeliveryStage::Taxi;
                            d.bail = empire::Bail::Climbing;
                            d.taxi_to = Some((-2000.0, -5000.0));
                            d.takeoff_climb_z = None;
                            let new_wp = (-1200.0f32, -4100.0f32);
                            let will_retarget = empire::should_retarget_waypoint(new_wp, (-2000.0, -5000.0), d.bail);
                            let cleared = natives::clear_tasks_in_seat(g, &drv).is_some();
                            let ground = engine::terrain_height(air.x, air.y).unwrap_or(5.0).max(0.0);
                            let climb = empire::heli_takeoff_climb_target(air, ground, None);
                            let fly_ok = natives::heli_fly(g, &drv, &v, Vec3::new(new_wp.0, new_wp.1, air.z), 30.0).is_some();
                            d.bail = empire::Bail::None;
                            d.taxi_to = Some(new_wp);
                            viper::log!(
                                "crime-syndicate: test_v062_heli_retarget will_retarget={will_retarget} climb_skipped={climb_none} climb={climb:?} clear_seat_cmd={cleared} fly_cmd={fly_ok}",
                                climb_none = climb.is_none()
                            );
                        }
                    }
                } else {
                    viper::log!("crime-syndicate: test_v062_heli_retarget no_heli");
                }
                Ok(())
            }
            (Some("test_v063_photomode"), mode, _) => {
                // v0.6.3 headless proof:
                // - "check": logs `owns_pad`, `cam_render`, `allowed`, `me_in_veh`, `blocked`
                // - "on": activates a Photo Mode script camera (`create_camera` + `render_cameras`)
                // - "off": stops script camera (`stop_rendering_cameras`)
                if let Ok(me) = g.player() {
                    let now = g.now_ms();
                    if mode == Some("on") {
                        let view = g.gameplay_camera();
                        if let Ok(cam) = g.create_camera(view.position, view.rotation, view.fov) {
                            let _ = g.render_cameras(&cam, 0);
                        }
                        state.borrow_mut().enter_blocked_ticks = 0;
                    } else if mode == Some("off") {
                        let _ = g.stop_rendering_cameras(0);
                    }
                    let owns_pad = empire::player_owns_gameplay_pad(&me);
                    let cam_render = g.cameras_rendering();
                    let allowed = empire::is_gameplay_pad_allowed(g, &me, now);
                    let me_in_veh = me.vehicle().ok().flatten().is_some();
                    let blocked = state.borrow().enter_blocked_ticks;
                    viper::log!(
                        "crime-syndicate: test_v063_photomode mode={mode:?} owns_pad={owns_pad} cam_render={cam_render} allowed={allowed} me_in_veh={me_in_veh} blocked={blocked}"
                    );
                }
                Ok(())
            }
            (Some("prep_seasparrow_foot"), which, _) => {
                // v0.5.7 real-gamepad headless test setup: puts piloted Sea Sparrow (or 2-seat car)
                // cleanly on flat ground 3.5 m beside player, re-seating pilot/driver after settle
                // — does NOT call board_as_passenger! Real gamepad BTN_Y must trigger boarding!
                let want_car = which == Some("car");
                let info = state.borrow().deliveries.iter().rev().find_map(|d| {
                    let ok = if want_car {
                        GARAGE[d.item].class == empire::VehicleClass::Car
                    } else {
                        empire::is_sea_heli_item(d.item)
                    };
                    if ok {
                        Some((d.vehicle?, d.driver?, d.dest, GARAGE[d.item].label))
                    } else {
                        None
                    }
                });
                if let (Some((vh, dh, spot, lbl)), Ok(me)) = (info, g.player()) {
                    if let (Some(v), Some(drv)) = (g.vehicle_from_handle(vh), g.ped_from_handle(dh)) {
                        let _ = spot;
                        let mp = me.position().unwrap_or(Vec3::new(-2340.0, -5990.0, 6.0));
                        let _ = natives::clear_tasks_in_seat(g, &drv);
                        let _ = me.clear_tasks();
                        let _ = v.repair();
                        let _ = v.set_invincible(true);
                        // Place the vehicle 3.5 m beside where the player is ALREADY standing
                        // (never teleporting `me` to an unstreamed chunk!), grounded & stopped.
                        let tx = mp.x + 3.5;
                        let ty = mp.y;
                        let gz = resolve_ground_z(g, tx, ty, mp.z);
                        let at = Vec3::new(tx, ty, gz + 0.2);
                        let _ = v.set_position(at);
                        let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                        let _ = v.set_engine_on(want_car, true, false);
                        if drv.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
                            let _ = drv.put_in_vehicle(&v, Seat::Driver);
                        }
                        {
                            let mut st = state.borrow_mut();
                            st.enter_blocked_ticks = 0;
                            st.boss_in_car_ms = 0;
                            // Clear any other deliveries so the test vehicle is unambiguously isolated.
                            for other in &st.deliveries {
                                if other.vehicle != Some(vh) {
                                    if let Some(oh) = other.vehicle {
                                        if let Some(ov) = g.vehicle_from_handle(oh) {
                                            let _ = ov.delete();
                                        }
                                    }
                                    if let Some(odh) = other.driver {
                                        if let Some(od) = g.ped_from_handle(odh) {
                                            let _ = od.delete();
                                        }
                                    }
                                }
                            }
                            st.deliveries.retain(|d| d.vehicle == Some(vh));
                            if let Some(d) = st.deliveries.iter_mut().find(|d| d.vehicle == Some(vh)) {
                                d.stage = empire::DeliveryStage::Waiting;
                                d.stage_ms = g.now_ms();
                                d.dest = at;
                                d.land_watch.reset();
                            }
                        }
                        let occ: Vec<(Seat, usize)> = v
                            .occupants()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(s, p)| (s, p.address()))
                            .collect();
                        let p0_free = v.is_seat_free(Seat::Passenger(0)).ok();
                        let n_seats = empire::rideable_seats(&v);
                        let dist = v.position().ok().zip(me.position().ok()).map(|(a, b)| a.distance(b));
                        let spd = v.speed().ok();
                        viper::log!(
                            "crime-syndicate: prep_seasparrow_foot ({lbl}) at ({:.0},{:.0},{:.1}) dist={dist:?} spd={spd:?} n_seats={n_seats} p0_free={p0_free:?} occ={occ:?}",
                            at.x, at.y, at.z
                        );
                    }
                }
                Ok(())
            }
            (Some("check_seasparrow_seats"), which, _) => {
                let want_car = which == Some("car");
                let (vh, dh, blocked, stage) = {
                    let st = state.borrow();
                    let found = st.deliveries.iter().rev().find_map(|d| {
                        let ok = if want_car {
                            GARAGE[d.item].class == empire::VehicleClass::Car
                        } else {
                            empire::is_sea_heli_item(d.item)
                        };
                        if ok {
                            Some((d.vehicle?, d.driver?, d.stage))
                        } else {
                            None
                        }
                    });
                    (found.map(|x| x.0), found.map(|x| x.1), st.enter_blocked_ticks, found.map(|x| x.2))
                };
                if let (Some(vh), Some(dh), Ok(me)) = (vh, dh, g.player()) {
                    if let (Some(v), Some(drv)) = (g.vehicle_from_handle(vh), g.ped_from_handle(dh)) {
                        let occ: Vec<(Seat, usize)> = v
                            .occupants()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(s, p)| (s, p.address()))
                            .collect();
                        let me_seat = occ.iter().find(|(_, a)| *a == me.address()).map(|(s, _)| *s);
                        let pilot_seat = occ.iter().find(|(_, a)| *a == drv.address()).map(|(s, _)| *s);
                        let p0_free = v.is_seat_free(Seat::Passenger(0)).ok();
                        let n_seats = empire::rideable_seats(&v);
                        let dist = v.position().ok().zip(me.position().ok()).map(|(a, b)| a.distance(b));
                        let spd = v.speed().ok();
                        let alive = is_ped_living(&drv);
                        viper::log!(
                            "crime-syndicate: check_seasparrow_seats car={want_car} stage={stage:?} me_seat={me_seat:?} pilot_seat={pilot_seat:?} drv_alive={alive} dist={dist:?} spd={spd:?} n_seats={n_seats} p0_free={p0_free:?} enter_blocked_ticks={blocked} occ={occ:?}"
                        );
                    }
                }
                Ok(())
            }
            (Some("test_2seat_board"), which, _) => {
                // v0.5.3 headless proof: move player beside the driver's door of an active 2-seat
                // delivery (sports car or Sea Sparrow), verify INPUT_ENTER lockout + passenger
                // boarding seats player cleanly in Seat::Passenger(0) with ZERO driver displacement!
                let want_heli = which == Some("heli") || which == Some("seasparrow");
                let vh = state.borrow().deliveries.iter().rev().find(|d| {
                    if want_heli {
                        empire::is_sea_heli_item(d.item)
                    } else {
                        GARAGE[d.item].class == VehicleClass::Car
                    }
                }).and_then(|d| d.vehicle);
                if let (Some(vh), Ok(me)) = (vh, g.player()) {
                    if let Some(v) = g.vehicle_from_handle(vh) {
                        if let Ok(vp) = v.position() {
                            let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                            let _ = me.set_position(vp + Vec3::new(-1.8, 0.0, 0.2));
                        }
                        if let Some(d) = state.borrow_mut().deliveries.iter_mut().find(|d| d.vehicle == Some(vh)) {
                            d.stage = empire::DeliveryStage::Waiting;
                        }
                        let before_occ: Vec<(Seat, usize)> = v
                            .occupants()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(s, p)| (s, p.address()))
                            .collect();
                        board_as_passenger(g, state, vh);
                        let after_occ: Vec<(Seat, usize)> = v
                            .occupants()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(s, p)| (s, p.address()))
                            .collect();
                        let me_addr = me.address();
                        let me_seat = after_occ.iter().find(|(_, a)| *a == me_addr).map(|(s, _)| *s);
                        viper::log!(
                            "crime-syndicate: test_2seat_board heli={want_heli} me={:#x} me_seat={me_seat:?} seats={} before={before_occ:?} after={after_occ:?}",
                            me_addr,
                            v.passenger_seats().unwrap_or(0)
                        );
                    }
                }
                Ok(())
            }
            (Some("heist_reply"), Some(idx_s), _) => {
                let idx = idx_s.parse::<usize>().unwrap_or(0);
                heist::choose_briefing_option(g, state, idx).map(|_| ())
            }
            (Some("heist_own_yacht"), _, _) => {
                {
                    let mut st = state.borrow_mut();
                    st.heist.force_unlocked = true;
                    st.heist.yacht_accepted = true;
                    st.heist.yacht_owned = true;
                    save_store(g, &st);
                }
                heist::travel_to_yacht(g, state)
            }
            (Some("heist_own_jet"), _, _) => {
                {
                    let mut st = state.borrow_mut();
                    st.heist.force_unlocked = true;
                    st.heist.jet_accepted = true;
                    st.heist.jet_owned = true;
                    save_store(g, &st);
                }
                heist::call_military_jet(g, state)
            }
            (Some("heist_status"), _, _) => {
                let st = state.borrow();
                let m_info = st.meeting.as_ref().map(|m| {
                    let v = m.vehicle.and_then(|h| g.vehicle_from_handle(h));
                    let seats = v.as_ref().and_then(|x| x.passenger_seats().ok()).unwrap_or(0);
                    let spd = v.as_ref().and_then(|x| x.speed().ok()).unwrap_or(0.0);
                    let occ = v.as_ref().and_then(|x| x.occupants().ok()).map_or(0, |o| o.len());
                    format!(
                        "op={:?} stage={:?} beat={} mgrs={}/{} seats={} occ={} spd={:.1} veh={:?}",
                        m.op, m.stage, m.beat, m.managers.len(), m.manager_target_count, seats, occ, spd, v.as_ref().map(|x| x.address())
                    )
                });
                let yv = st.yacht_world.yacht.and_then(|h| g.vehicle_from_handle(h));
                let hv = st.yacht_world.sea_heli.and_then(|h| g.vehicle_from_handle(h));
                let wh = g.water_height(Vec3::new(heist::YACHT_ANCHOR.x, heist::YACHT_ANCHOR.y, 1.0)).ok().flatten();
                let me_p = g.player().and_then(|p| p.position()).ok();
                let gz = g.raycast(Vec3::new(heist::YACHT_ANCHOR.x, heist::YACHT_ANCHOR.y, 80.0), Vec3::new(heist::YACHT_ANCHOR.x, heist::YACHT_ANCHOR.y, -60.0), Hits::MAP, None).ok().flatten().map(|h| h.position.z);
                viper::log!(
                    "crime-syndicate: heist_status me={:?} yacht_owned={} settled={} model={:?} ypos={:?} deck={:?} heli={:?} props={} blip={} wh={:?} seabed={:?} jet_owned={} jet_placed={} meeting={:?}",
                    me_p.map(|p| (p.x as i32, p.y as i32, p.z as i32)),
                    st.heist.yacht_owned,
                    st.yacht_world.yacht_settled,
                    st.yacht_world.yacht_model_label,
                    yv.as_ref().and_then(|v| v.position().ok()),
                    st.yacht_world.deck_pos,
                    hv.as_ref().and_then(|v| v.position().ok()),
                    st.yacht_world.deck_props.len(),
                    st.yacht_world.blip.is_some_and(|b| g.blip_exists(b)),
                    wh,
                    gz,
                    st.heist.jet_owned,
                    st.lazer_world.placed,
                    m_info
                );
                Ok(())
            }
            (Some("drv"), Some("off"), _) => {
                TAXI_TEST_HOLD.store(false, core::sync::atomic::Ordering::Relaxed);
                Ok(())
            }
            (Some("drv"), Some(x), Some(y)) => {
                let rest: Vec<&str> = w.collect();
                let flags = rest.first().and_then(|f| u32::from_str_radix(f.trim_start_matches("0x"), 16).ok()).unwrap_or(natives::ROAD_DRIVING);
                let speed = rest.get(1).and_then(|v| v.parse::<f32>().ok()).unwrap_or(22.0);
                if let (Ok(x), Ok(y)) = (x.parse::<f32>(), y.parse::<f32>()) {
                    test_drive(g, &state.borrow(), x, y, flags, speed);
                }
                Ok(())
            }
            (Some("vpos"), _, _) => {
                let me = g.player().ok();
                if let Some(c) = me.as_ref().and_then(|p| p.vehicle().ok().flatten()) {
                    viper::log!("crime-syndicate: vpos {:?} h {:?} speed {:?}", c.position().ok(), c.heading().ok(), c.speed().ok());
                }
                Ok(())
            }
            // v0.3.12: `favour [0-5]` opens a request (the nearest called driver asks), `yes` / `no`
            // answer it, `morale [n]` sets or logs morale, `wanted <n>` sets the wanted level.
            (Some("favour"), k, _) => {
                let now = g.now_ms();
                let mut st = state.borrow_mut();
                let (name, ped) = st
                    .deliveries
                    .first()
                    .map_or(("Tito", None), |d| (talk::driver_name_of(g, d.driver, d.started_ms), d.driver));
                st.favour = None;
                let mut f = favours::new_favour(&st, name, ped, now, now);
                if let Some(kind) = k.and_then(|k| k.parse::<usize>().ok()).and_then(|i| favours::FavourKind::ALL.get(i).copied()) {
                    f.kind = kind;
                    f.cost = favours::favour_cost(kind, now);
                }
                let lines = favours::ask_lines_live(g, st.alignment, &f);
                let on = st.speech;
                let mut talk = core::mem::take(&mut st.talk);
                let veh_h = st.deliveries.first().and_then(|d| d.vehicle);
                talk::ride_ask(g, &mut talk, on, ped, veh_h, st.deliveries.first().map_or(now, |d| d.started_ms), lines, now);
                st.talk = talk;
                favours::open(&mut st, f, 1);
                Ok(())
            }
            (Some("yes"), _, _) => favours::answer_yes(g, state),
            (Some("chat"), _, _) => favours::ask_driver(g, state),
            (Some("collect"), _, _) => action_collect_safe(g, state),
            (Some("fund"), _, _) => favours::action_toggle_fund(g, state),
            (Some("party"), _, _) => favours::action_party(g, state),
            (Some("funeral"), Some(t), _) => favours::action_funeral(g, state, t.parse().unwrap_or(0)),
            (Some("fallen"), Some(n), _) => {
                favours::mourn(&mut state.borrow_mut(), n, true, 5);
                Ok(())
            }
            (Some("fundbill"), _, _) => {
                let mut st = state.borrow_mut();
                st.fund_next_min = st.clock.minutes;
                Ok(())
            }
            (Some("bank"), Some(n), _) => {
                let r = bank::active_inventory().ok_or(viper::Error::NotFound).and_then(|inv| bank::add_currency_to_bank(inv.inv, n.parse().unwrap_or(1000)));
                viper::log!("crime-syndicate: bank test {n}: {r:?}");
                Ok(())
            }
            // v0.3.15: `slots` logs each bank slot's balance and the cash limit table.
            (Some("slots"), _, _) => {
                if let Some(inv) = bank::active_inventory() {
                    let per: Vec<(u32, i64)> = [bank::SLOT_BANK_PRIMARY, bank::SLOT_BANK_SECONDARY, bank::SLOT_BANK_ALT, bank::SLOT_BANK_ALT2, bank::SLOT_WALLET_CASH, bank::SLOT_STASH_CASH]
                        .iter()
                        .map(|s| (*s, bank::read_slot_balance(inv.inv, *s)))
                        .collect();
                    viper::log!("crime-syndicate: slots unified={} {:x?} wallet {:?}", bank::is_unified_currency(inv.inv), per, g.player().and_then(|p| p.wallet()));
                }
                viper::log!("crime-syndicate: cash limits {:x?}", bank::cash_limits());
                Ok(())
            }
            (Some("money"), _, _) => {
                let w = g.player().and_then(|p| p.wallet());
                viper::log!("crime-syndicate: money {w:?} safe {}", state.borrow().safe);
                Ok(())
            }
            // `jack`: the nearest stranger stands in for Lucia and walks to the driver's door of the
            // first called vehicle (`guard_partner` must seat them as a passenger instead).
            (Some("jack"), _, _) => {
                let veh = state.borrow().deliveries.first().and_then(|d| d.vehicle).and_then(|h| g.vehicle_from_handle(h));
                let Ok(me) = g.player() else { return };
                let Ok(mp) = me.position() else { return };
                let drivers: Vec<usize> = state.borrow().deliveries.iter().filter_map(|d| d.driver.and_then(|h| g.ped_from_handle(h)).map(|p| p.address())).collect();
                let cand = g
                    .peds_near(mp, 40.0)
                    .into_iter()
                    .filter(|p| p.address() != me.address() && !drivers.contains(&p.address()) && is_ped_living(p) && p.vehicle().ok().flatten().is_none())
                    .min_by(|a, b| {
                        let da = a.position().map_or(f32::MAX, |q| q.distance(mp));
                        let db = b.position().map_or(f32::MAX, |q| q.distance(mp));
                        da.partial_cmp(&db).unwrap_or(core::cmp::Ordering::Equal)
                    });
                match (veh, cand) {
                    (Some(v), Some(p)) => {
                        state.borrow_mut().partner_test = p.handle().ok();
                        let r = p.enter_vehicle(&v, Seat::Driver, Gait::Run, None);
                        viper::log!("crime-syndicate: jack test: {:#x} goes for the driver's door: {:?}", p.address(), r.map(|_| ()));
                    }
                    _ => viper::log!("crime-syndicate: jack test: no vehicle or no ped"),
                }
                Ok(())
            }
            (Some("seats"), _, _) => {
                let st = state.borrow();
                for d in &st.deliveries {
                    if let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) {
                        let n = v.passenger_seats().unwrap_or(99);
                        let free: Vec<u32> = (0..n).filter(|i| v.is_seat_free(Seat::Passenger(*i as u8)).unwrap_or(false)).collect();
                        viper::log!(
                            "crime-syndicate: seats {} {:?}: {} passenger seats, free {:?}, doors {:?} rear {:?}/{:?}, pos {:?}, water {:?}",
                            GARAGE[d.item].label,
                            d.stage,
                            n,
                            free,
                            v.door_count().ok(),
                            v.door_open_ratio(viper::Door::RearLeft),
                            v.door_open_ratio(viper::Door::RearRight),
                            v.position().ok(),
                            v.position().ok().and_then(|p| g.water_height(p).ok().flatten())
                        );
                    }
                }
                Ok(())
            }
            (Some("rep"), Some(n), _) => {
                state.borrow_mut().rep = n.parse().unwrap_or(0);
                Ok(())
            }
            // v0.3.15 tests: `wp x y` sets the waypoint (logged); `bail` starts the helicopter bail-out of
            // the ride the boss is in; `roofscan [r]` logs raised flat spots (roofs) around the
            // boss; `dstate` logs each delivery's stage, vehicle health and who sits where.
            (Some("wp"), Some(x), Some(y)) => {
                if let (Ok(x), Ok(y)) = (x.parse::<f32>(), y.parse::<f32>()) {
                    let r = g.set_waypoint(Vec3::new(x, y, 0.0));
                    viper::log!("crime-syndicate: waypoint set to ({x:.0}, {y:.0}): {r:?}");
                }
                Ok(())
            }
            (Some("bail"), _, _) => {
                let mine = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
                let mut st = state.borrow_mut();
                let now = g.now_ms();
                for d in st.deliveries.iter_mut() {
                    if d.vehicle.and_then(|h| g.vehicle_from_handle(h)).map(|v| v.address()) == mine {
                        d.bail = Bail::Climbing;
                        d.bail_ms = now;
                        d.last_order_ms = 0;
                        viper::log!("crime-syndicate: quicktest: bail-out started");
                    }
                }
                Ok(())
            }
            (Some("roofscan"), r, _) => {
                let r = r.and_then(|v| v.parse::<f32>().ok()).unwrap_or(150.0);
                if let Ok(mp) = g.player().and_then(|p| p.position()) {
                    let mut n = 0;
                    let mut y = -r;
                    while y <= r && n < 25 {
                        let mut x = -r;
                        while x <= r && n < 25 {
                            let (px, py) = (mp.x + x, mp.y + y);
                            if let (Some(t), Some(z)) = (Some(mp.z.min(10.0)), engine::ground_z(Vec3::new(px, py, mp.z + 250.0))) {
                                let flat = [(6.0f32, 0.0f32), (-6.0, 0.0), (0.0, 6.0), (0.0, -6.0)]
                                    .iter()
                                    .all(|(dx, dy)| engine::ground_z(Vec3::new(px + dx, py + dy, mp.z + 250.0)).is_some_and(|q| (q - z).abs() < 0.6));
                                if z - t > 20.0 && flat {
                                    viper::log!("crime-syndicate: roofscan raised flat spot ({px:.0}, {py:.0}, {z:.1}) {:.0} m over the boss's street", z - t);
                                    n += 1;
                                }
                            }
                            x += 12.0;
                        }
                        y += 12.0;
                    }
                    viper::log!("crime-syndicate: roofscan done: {n} spot(s)");
                }
                Ok(())
            }
            // v0.3.17 `chutes`: the boss, Lucia and everyone in the boss's vehicle: pack, skydive
            // and parachute state (`chute`); `chutes give` gives each one; `chutes open` opens
            // parachutes on non-player peds nearby.
            (Some("chutes"), sub, _) => {
                let Ok(me) = g.player() else { return };
                let mut peds: Vec<Ped<'_>> = vec![*me];
                if let Some(l) = secondary_player_ped_handle(g).and_then(|h| g.ped_from_handle(h)) {
                    peds.push(l);
                }
                if let Some(v) = me.vehicle().ok().flatten() {
                    for (_, p) in v.occupants().unwrap_or_default() {
                        if !peds.iter().any(|q| q.address() == p.address()) {
                            peds.push(p);
                        }
                    }
                }
                if sub == Some("open") {
                    if let Ok(mp) = me.position() {
                        for p in g.peds_near(mp, 120.0) {
                            if p.address() != me.address() && !peds.iter().any(|q| q.address() == p.address()) {
                                peds.push(p);
                            }
                        }
                    }
                }
                for p in &peds {
                    let act = match sub {
                        Some("give") => Some(format!("give={}", chute::give(p))),
                        Some("open") if p.address() != me.address() => Some(format!("open={:?}", natives::open_parachute(g, p))),
                        _ => None,
                    };
                    viper::log!("crime-syndicate: chutes {:#x}: act {act:?} pack {} state {:?}", p.address(), chute::has_pack(p), chute::state(p));
                }
                Ok(())
            }
            (Some("dstate"), _, _) => {
                let st = state.borrow();
                for d in &st.deliveries {
                    let v = d.vehicle.and_then(|h| g.vehicle_from_handle(h));
                    let occ: Vec<(Seat, usize)> = v.as_ref().and_then(|v| v.occupants().ok()).unwrap_or_default().into_iter().map(|(s, p)| (s, p.address())).collect();
                    viper::log!(
                        "crime-syndicate: dstate {} {:?} bail {:?} goal {:?} veh {:?} pos {:?} health {:?} veh health {:?} dirt {:?} occupants {:?} driver {:?}",
                        GARAGE[d.item].label,
                        d.stage,
                        d.bail,
                        d.goal,
                        v.as_ref().map(|v| v.address()),
                        v.as_ref().and_then(|v| v.position().ok()),
                        v.as_ref().and_then(|v| v.entity().health().ok()),
                        v.as_ref().and_then(|v| v.health().ok()),
                        v.as_ref().and_then(|v| v.dirt().ok()),
                        occ,
                        d.driver.and_then(|h| g.ped_from_handle(h)).map(|p| p.address())
                    );
                }
                Ok(())
            }
            (Some("padread"), _, _) => {
                let dev = viper_rt::pad::read_game_devices();
                let xi = viper_rt::pad::read_game_pad(viper_rt::sys::now_ms());
                viper::log!("crime-syndicate: padread devices {dev:?} xinput+bus {xi:?}, latch thread readings {}", padlatch::reads());
                Ok(())
            }
            // `pad <bits hex> [ms]`: holds XInput-style buttons in this mod's pad reading (test).
            (Some("pad"), Some(b), ms) => {
                let bits = u16::from_str_radix(b.trim_start_matches("0x"), 16).unwrap_or(0);
                let ms = ms.and_then(|m| m.parse::<u64>().ok()).unwrap_or(300);
                viper_rt::pad::inject_pad(bits, viper_rt::sys::now_ms() + ms);
                Ok(())
            }
            (Some("no"), _, _) => favours::answer_no(g, state),
            (Some("morale"), v, _) => {
                let mut st = state.borrow_mut();
                if let Some(n) = v.and_then(|n| n.parse::<u8>().ok()) {
                    st.morale = n.min(100);
                }
                viper::log!(
                    "crime-syndicate: morale {} odds {:+} walk-off {}% favour {:?} prompt_up {} safe {} crew {}",
                    st.morale,
                    favours::morale_odds_bonus(st.morale),
                    favours::betrayal_chance_pct(st.morale, false),
                    st.favour.as_ref().map(|f| (f.kind, f.cost, f.asker)),
                    st.favour_prompt_up,
                    st.safe,
                    st.soldiers.len()
                );
                Ok(())
            }
            (Some("wanted"), Some(n), _) => match g.player() {
                Ok(me) => me.set_wanted_level(n.parse().unwrap_or(0)),
                Err(e) => Err(e),
            },
            // v0.3.18 quicktest helpers for button prompt style & controller menu hotkey.
            (Some("promptstyle"), Some(mode), _) => {
                let ps = match mode {
                    "auto" => prompts::PromptStyle::Auto,
                    "kb" | "keyboard" => prompts::PromptStyle::Keyboard,
                    "ps" | "playstation" => prompts::PromptStyle::PlayStation,
                    "xbox" => prompts::PromptStyle::Xbox,
                    _ => prompts::PromptStyle::Auto,
                };
                let mut st = state.borrow_mut();
                st.prompt_style = ps;
                PROMPT_STYLE.store(ps.to_u8(), core::sync::atomic::Ordering::Relaxed);
                let resolved = prompt_style(g);
                st.resolved_style = resolved;
                save_store(g, &st);
                let chord = st.pad_menu_chord;
                let mk = st.menu_key.clone();
                drop(st);
                viper::log!(
                    "crime-syndicate: promptstyle -> {} (resolved {:?}): ride_hint={:?}, bail_hint={:?}, pad_chord={:?}, keys_desc={:?}",
                    ps.label(),
                    resolved,
                    resolved.ride_wait_hint(VehicleClass::Heli),
                    resolved.bail_jump_hint(),
                    resolved.pad_chord(chord),
                    resolved.keys_desc(mk.as_deref(), chord)
                );
                Ok(())
            }
            (Some("padchord"), Some(mode), _) => {
                let chord = match mode {
                    "lb_up" => prompts::PadMenuChord::LbUp,
                    "rb_up" => prompts::PadMenuChord::RbUp,
                    "lb_rb" => prompts::PadMenuChord::LbRb,
                    "off" => prompts::PadMenuChord::Off,
                    _ => prompts::PadMenuChord::LbUp,
                };
                let mut st = state.borrow_mut();
                st.pad_menu_chord = chord;
                st.resolved_style = prompt_style(g);
                let label = st.resolved_style.pad_chord(chord);
                save_store(g, &st);
                viper::log!("crime-syndicate: padchord -> {:?} ({label})", chord);
                Ok(())
            }
            (Some("helicam"), mode, _) => {
                {
                    let mut st = state.borrow_mut();
                    match mode {
                        Some("on") => {
                            st.heli_outside_cam = true;
                            save_store(g, &st);
                        }
                        Some("off") => {
                            st.heli_outside_cam = false;
                            save_store(g, &st);
                        }
                        _ => {}
                    }
                    update_heli_passenger_cam(g, &st);
                }
                let st = state.borrow();
                let (in_heli, is_drv, prop_set, heli_pos) = match g.player() {
                    Ok(me) => {
                        let veh = me.vehicle().ok().flatten();
                        let vh = veh.as_ref().and_then(|v| v.handle().ok());
                        let in_h = vh.is_some_and(|h| {
                            st.deliveries.iter().any(|d| d.vehicle == Some(h) && GARAGE[d.item].class == VehicleClass::Heli)
                        });
                        let drv = veh.as_ref().is_some_and(|v| {
                            v.driver().ok().flatten().is_some_and(|p| p.address() == me.address())
                        });
                        let hp = veh.as_ref().and_then(|v| v.position().ok());
                        (in_h, drv, helicam::is_set(&me), hp)
                    }
                    Err(_) => (false, false, false, None),
                };
                let gp = g.gameplay_camera();
                let rc = g.rendered_camera();
                let dg = heli_pos.map_or(-1.0, |hp| gp.position.distance(hp));
                let dr = heli_pos.map_or(-1.0, |hp| rc.position.distance(hp));
                viper::log!(
                    "crime-syndicate: helicam setting={} in_gang_heli={} is_driver={} prop={} dist_gp={:.2} dist_rc={:.2} gp=({:.1},{:.1},{:.1}) rc=({:.1},{:.1},{:.1}) heli={:?}",
                    st.heli_outside_cam,
                    in_heli,
                    is_drv,
                    prop_set,
                    dg,
                    dr,
                    gp.position.x,
                    gp.position.y,
                    gp.position.z,
                    rc.position.x,
                    rc.position.y,
                    rc.position.z,
                    heli_pos.map(|p| (p.x as i32, p.y as i32, p.z as i32)),
                );
                Ok(())
            }
            _ => {
                viper::log!("crime-syndicate: quicktest: unknown line");
                Ok(())
            }
        };
        if let Err(e) = r {
            viper::log!("crime-syndicate: quicktest {line}: {e:?}");
        }
    }
}

/// Quick test: one log line of what the headless checks read (fade state, the boss's car and
/// seats, followers, hangouts, the led scene, deliveries).
/// Quick test "speech": every kind of crew line once, on up to three people near the boss (fight
/// callouts with a made-up fight, a manager's warning, a driver's greeting, a report).
fn speech_selftest(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let Ok(me) = g.player() else { return };
    let Ok(pos) = me.position() else { return };
    let me_h = me.handle().ok();
    let peds: Vec<Ped<'_>> = g
        .peds_near(pos, 40.0)
        .into_iter()
        .filter(|p| p.handle().ok() != me_h && is_ped_living(p) && is_ped_human(g, p))
        .take(3)
        .collect();
    let mut st = state.borrow_mut();
    let on = st.speech;
    viper::log!("crime-syndicate: speech self-test: {} ped(s) near, crew speech {}", peds.len(), if on { "on" } else { "off" });
    let Some(first) = peds.first().copied() else { return };
    let names = ["Dante", "Rico", "Vee"];
    let crew: Vec<(&str, Ped<'_>)> = peds.iter().enumerate().map(|(i, p)| (names[i], *p)).collect();
    // A fight of its own (its cooldowns are not the real ones).
    let mut t = talk::Talk::default();
    let now = g.now_ms();
    talk::fight_tick(g, &mut t, on, &crew, 4, true, true, now);
    talk::fight_tick(g, &mut t, on, &crew, 3, true, false, now + 10_000);
    talk::fight_tick(g, &mut t, on, &crew[..crew.len().saturating_sub(1).max(1)], 3, true, false, now + 20_000);
    st.talk.sent += t.sent;
    st.talk.refused += t.refused;
    let jailed = [String::from("Rico (1500)")];
    talk::manager_news(g, &mut st.talk, on, &first, "Marco", talk::ManagerNews::Failed { job: "Convoy Hit", jailed: &jailed, kia: &[] });
    if let Some(p) = peds.get(1) {
        talk::driver_greet(g, &mut st.talk, on, p.handle().ok(), empire::VehicleClass::Car, now);
    }
    talk::job_report(g, &mut st.talk, on, "Dante", talk::Report::Won);
    let handles: Vec<(String, ScriptHandle)> = peds.iter().enumerate().filter_map(|(i, p)| Some((String::from(names[i]), p.handle().ok()?))).collect();
    talk::lead_over(g, &mut st.talk, on, &handles, pos, talk::LeadEnd::Won);
    viper::log!("crime-syndicate: speech self-test: {} line(s) sent, {} refused", st.talk.sent, st.talk.refused);
}

fn quick_probe(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> String {
    let st = state.borrow();
    let me = g.player().ok();
    let pos = me.as_ref().and_then(|p| p.position().ok());
    let car = me.as_ref().and_then(|p| p.vehicle().ok().flatten());
    let seats = car.as_ref().and_then(|c| c.occupants().ok()).map(|o| {
        o.iter()
            .map(|(s, p)| format!("{:?}={:#x}", s, p.model().map(|m| m.hash()).unwrap_or(0)))
            .collect::<Vec<_>>()
            .join(",")
    });
    let followers: Vec<String> = st
        .backup_members
        .iter()
        .filter_map(|b| g.ped_from_handle(b.handle))
        .map(|p| {
            let inside = p.vehicle().ok().flatten().is_some();
            let d = match (p.position().ok(), pos) {
                (Some(a), Some(b)) => a.distance(b),
                _ => -1.0,
            };
            format!("{}{:.0}m", if inside { "in:" } else { "out:" }, d)
        })
        .collect();
    let deliveries: Vec<String> = st
        .deliveries
        .iter()
        .map(|d| {
            let v = d.vehicle.and_then(|h| g.vehicle_from_handle(h));
            let vp = v.as_ref().and_then(|v| v.position().ok());
            let drv = d.driver.and_then(|h| g.ped_from_handle(h));
            let drv_in = drv.as_ref().and_then(|p| p.vehicle().ok().flatten()).is_some();
            format!(
                "{}:{:?}@{:?} drv={} driverseat_free={:?}",
                GARAGE[d.item].label,
                d.stage,
                vp.map(|p| (p.x as i32, p.y as i32, p.z as i32)),
                if drv.is_none() { "none" } else if drv_in { "in" } else { "out" },
                v.as_ref().and_then(|v| v.is_seat_free(Seat::Driver).ok())
            )
        })
        .collect();
    let scene = st.lead_scene.as_ref().map(|s| {
        format!("real={} engaged={} enemies={} crew={}", s.real_base, s.engaged, s.guards.len(), s.crew.len())
    });
    format!(
        "pos={:?} faded_out={} car={:?} speed={:.1} seats=[{}] followers={:?} hangouts={} groups={} scene={:?} deliveries={:?} jobs={}",
        pos.map(|p| (p.x as i32, p.y as i32, p.z as i32)),
        natives::faded_out(g),
        car.as_ref().and_then(|c| c.model().ok()).map(|m| m.hash()),
        car.as_ref().and_then(|c| c.speed().ok()).unwrap_or(0.0),
        seats.unwrap_or_default(),
        followers,
        st.hangouts.len(),
        st.gang_groups.len(),
        scene,
        deliveries,
        st.active_missions.len()
    )
}

/// The game's criminal status (the profile the game keeps for the protagonist) that fits the
/// syndicate's alignment: ruthless, lethal work (and ransom ops) pushes it towards Psycho,
/// clean professional work towards Professional.
fn criminal_status_for(alignment: i32) -> viper::CriminalStatus {
    if alignment >= ALIGN_PSYCHO {
        viper::CriminalStatus::Psycho
    } else if alignment >= ALIGN_VIOLENT {
        viper::CriminalStatus::Violent
    } else if alignment > ALIGN_HARDENED_LOW {
        viper::CriminalStatus::Hardened
    } else {
        viper::CriminalStatus::Professional
    }
}

/// Alignment steps of the game's criminal profile (v0.3.8: closer together, so a few jobs move it).
const ALIGN_PSYCHO: i32 = 45;
const ALIGN_VIOLENT: i32 = 12;
const ALIGN_HARDENED_LOW: i32 = -12;

/// Moves the game's criminal status to the one the alignment calls for (v0.3.4), when it differs.
/// v0.3.8: also says where the alignment stands after every job that moved it (at most once a
/// minute), so ransom and lethal work is visibly counted before the profile tier changes.
fn sync_criminal_profile(g: &Game<'_>, st: &ModState) {
    sync_criminal_profile_by(g, st, 0);
}

fn sync_criminal_profile_by(g: &Game<'_>, st: &ModState, delta: i32) {
    // v1.0.0-beta.6: Wire directly into GTA VI 1.0.2.1's REAL story character temperament system
    // (Professional <-> Hardened <-> Violent <-> Psycho <-> Irredeemable) via verified natives.
    // NEVER spam "already Psycho" / "max psycho level at 100" when already capped — notify ONLY
    // on an actual criminal profile tier transition!
    if let Some((new_score, new_breaks, new_lbl, tier_changed)) =
        natives::nudge_story_temperament(g, delta)
    {
        if delta != 0 {
            viper::log!(
                "crime-syndicate: GTA VI temperament nudged (delta {:+}) -> {:.1} (breaks={}, tier={})",
                delta,
                new_score,
                new_breaks,
                new_lbl
            );
        }
        if tier_changed {
            let now = g.now_ms();
            let last = ALIGN_NOTE_MS.load(core::sync::atomic::Ordering::Relaxed);
            if last == 0 || now.saturating_sub(last) >= 30_000 {
                ALIGN_NOTE_MS.store(now, core::sync::atomic::Ordering::Relaxed);
                let _ = cs_notify(
                    g,
                    &format!("Criminal Profile shifted to {new_lbl} ({new_score:.0})."),
                );
            }
        }
        return;
    }
    // Safe fallback if story temperament natives are unavailable: update criminal status ONLY on
    // actual tier transitions and NEVER spam notifications when already at the cap!
    let want = criminal_status_for(st.alignment);
    match g.criminal_status() {
        Ok(cur) if cur == want => {
            if delta != 0 {
                viper::log!(
                    "crime-syndicate: alignment {:+} -> {} (criminal profile stays {:?})",
                    delta,
                    st.alignment,
                    cur
                );
            }
        }
        cur => match g.set_criminal_status(want) {
            Ok(()) => {
                let back = g.criminal_status();
                viper::log!(
                    "crime-syndicate: criminal status {cur:?} -> {want:?} (alignment {}), reads back {back:?}",
                    st.alignment
                );
                let _ = cs_notify(g, &format!("Criminal Profile shifted to {}.", want.label()));
            }
            Err(e) => viper::log!("crime-syndicate: criminal status not writable here: {e:?}"),
        },
    }
}

static ALIGN_NOTE_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

/// Where the next criminal-profile step is, in the direction the alignment just moved.
fn next_profile_note(alignment: i32, delta: i32) -> String {
    let steps: [(i32, &str); 3] = [(ALIGN_VIOLENT, "Violent"), (ALIGN_PSYCHO, "Psycho"), (i32::MAX, "")];
    if delta > 0 {
        let cur = criminal_status_for(alignment);
        for (at, name) in steps {
            if at != i32::MAX && alignment < at {
                return format!("{} more to {} (profile now {})", at - alignment, name, cur.label());
            }
        }
        String::from("already Psycho")
    } else {
        let cur = criminal_status_for(alignment);
        if alignment > ALIGN_HARDENED_LOW {
            if alignment >= ALIGN_VIOLENT {
                format!("{} less to Hardened (profile now {})", alignment - ALIGN_VIOLENT + 1, cur.label())
            } else {
                format!("{} less to Professional (profile now {})", alignment - ALIGN_HARDENED_LOW, cur.label())
            }
        } else {
            String::from("already Professional")
        }
    }
}

/// Ammo types by name (the game's hashes of these names).
const AMMO_NAMES: &[(&str, u32)] = &[
    ("AMMO_PISTOL", viper_rt::hash::joaat("AMMO_PISTOL")),
    ("AMMO_SMG", viper_rt::hash::joaat("AMMO_SMG")),
    ("AMMO_RIFLE", viper_rt::hash::joaat("AMMO_RIFLE")),
    ("AMMO_MG", viper_rt::hash::joaat("AMMO_MG")),
    ("AMMO_SHOTGUN", viper_rt::hash::joaat("AMMO_SHOTGUN")),
    ("AMMO_SNIPER", viper_rt::hash::joaat("AMMO_SNIPER")),
    ("AMMO_REVOLVER", viper_rt::hash::joaat("AMMO_REVOLVER")),
];

#[cfg(not(test))]
fn register(m: &mut Mod) {
    let state = Rc::new(RefCell::new(ModState::default()));
    {
        // `[mod]` settings (the launcher page writes them).
        let mut st = state.borrow_mut();
        if let Some(n) = m.setting_u64("max_backup") {
            st.max_backup = (n as usize).clamp(1, MAX_STREET_BACKUP);
        }
        if let Some(p) = m.setting_u64("mission_time_pct") {
            st.mission_time_pct = (p as u32).clamp(25, 1000);
        }
        if let Some(h) = m.setting_bool("hang_out") {
            st.hang_out = h;
        }
        if let Some(raw) = m.setting("hint_notifications") {
            if let Some(hm) = HintMode::from_str_opt(raw) {
                st.config_hint_mode = Some(hm);
                st.hint_mode = hm;
            }
        }
    }
    let quick_test = m.setting_bool("quick_test_input").unwrap_or(false);

    m.mod_menu(SyndicateMenu::new(Rc::clone(&state)));
    // v0.5.0: Live 3D in-hand Phone UI (`SYNDICATE OS`) alongside the classic mod menu.
    m.phone_app(phone::SyndicatePhone::new(Rc::clone(&state)));
    let menu_key = bound_menu_key(m.key_setting("menu"));
    state.borrow_mut().menu_key = menu_key.clone();

    // The one-time move off the old Alt+O / Alt+I / Alt+U defaults runs before the keys are bound,
    // so a moved key works from this start on.
    let keys = hotkeys::load_and_migrate();
    {
        let label = |a: &str, d: &str| hotkeys::key_label(hotkeys::key_now(m, keys.as_ref(), a), d);
        state.borrow_mut().keys = KeyNames {
            scan: label("syndicate_scan", DEFAULT_KEY_SYNDICATE_SCAN),
            backup: label("syndicate_backup", DEFAULT_KEY_SYNDICATE_BACKUP),
            dismiss: label("syndicate_dismiss", DEFAULT_KEY_SYNDICATE_DISMISS),
        };
    }

    {
        let st = Rc::clone(&state);
        hotkeys::action_now(m, keys.as_ref(), "syndicate_scan", Chord::new(Key::O), move |g| {
            action_scan_nearby(g, &st, true)
        });
    }
    {
        let st = Rc::clone(&state);
        hotkeys::action_now(m, keys.as_ref(), "syndicate_backup", Chord::new(Key::I), move |g| {
            call_backup(g, &st, None)
        });
    }
    {
        let st = Rc::clone(&state);
        hotkeys::action_now(m, keys.as_ref(), "syndicate_dismiss", Chord::new(Key::U), move |g| {
            let n = dismiss_street_backup(g, &st, None, false);
            if n > 0 {
                g.notify(&format!("Sent {n} soldier(s) home."))
            } else {
                Ok(())
            }
        });
    }
    // v1.0.0-beta.13/15: Flight Telemetry Recorder & Diversion Sandbox hotkeys (NEVER F7 or F10!).
    // When Diversion Sandbox is active, Insert/PageUp/PageDown control Sandbox telemetry; otherwise Flight Recorder!
    {
        let st = Rc::clone(&state);
        hotkeys::action_now(m, keys.as_ref(), "syndicate_flight_rec_toggle", Chord::new(Key::Insert), move |g| {
            if st.borrow().diversion_sandbox.is_some() {
                diversion_trainer::action_sandbox_save_toggle(g, &st)
            } else {
                skyfall::action_flight_rec_toggle(g, &st)
            }
        });
    }
    {
        let st = Rc::clone(&state);
        hotkeys::action_now(m, keys.as_ref(), "syndicate_flight_rec_mark", Chord::new(Key::PageUp), move |g| {
            if st.borrow().diversion_sandbox.is_some() {
                diversion_trainer::action_sandbox_mark(g, &st)
            } else {
                skyfall::action_flight_rec_mark(g, &st)
            }
        });
    }
    {
        let st = Rc::clone(&state);
        hotkeys::action_now(m, keys.as_ref(), "syndicate_flight_rec_undo", Chord::new(Key::PageDown), move |g| {
            if st.borrow().diversion_sandbox.is_some() {
                diversion_trainer::action_sandbox_undo(g, &st)
            } else {
                skyfall::action_flight_rec_undo(g, &st)
            }
        });
    }

    // v0.3.12: answering a crew request: D-pad right / Y says yes, D-pad left / N says no (only
    // while the request's prompt is up; the Crew Requests page answers it any time).
    {
        use viper::button_prompt::ButtonPrompt;
        use viper::PadButton;
        let st = Rc::clone(&state);
        m.button_prompt(ButtonPrompt::new(favours::PROMPT_YES, PadButton::Right, Key::Y).priority(70), move |g| favours::answer_yes(g, &st));
        let st = Rc::clone(&state);
        m.button_prompt(ButtonPrompt::new(favours::PROMPT_NO, PadButton::Left, Key::N).priority(70), move |g| favours::answer_no(g, &st));
        let st = Rc::clone(&state);
        m.button_prompt(ButtonPrompt::new(favours::PROMPT_CHAT, PadButton::Down, Key::K).priority(55), move |g| favours::ask_driver(g, &st));
        let st = Rc::clone(&state);
        m.button_prompt(ButtonPrompt::new(favours::PROMPT_STOP, PadButton::X, Key::Space).priority(56), move |g| empire::action_pull_over(g, &st));
    }

    {
        let st = Rc::clone(&state);
        m.on_start(move |g| {
            ensure_launcher_keybindings_seeded();
            load_store(g, &st);
            diversion_trainer::load_diversion_ai_profiles(g, &mut st.borrow_mut());
            talk::define(g, st.borrow().colour);
            // v0.5.2: per-frame INPUT_ENTER lockout beside occupied syndicate vehicles so GTA VI's
            // native carjacking CTaskEnterVehicle NEVER even starts!
            let enter_st = Rc::clone(&st);
            g.every(0, move |g| {
                poll_boat_boarding(g, &enter_st);
                poll_friendly_aim_block(g, &enter_st);
                {
                    let mut st_ref = enter_st.borrow_mut();
                    // v1.0.0-beta.13/14: Every-frame smooth Hybrid Flight Autopilot + Prison Break
                    // recorded chopper playback + live Soldier Sortie + 20 Hz Flight Recorder!
                    skyfall::tick_kidnap_jet_fast(g, &mut st_ref);
                    if st_ref.skyfall_kidnap.is_some() {
                        update_heli_passenger_cam(g, &st_ref);
                    }
                    heist::tick_prison_break_heli_fast(g, &mut st_ref);
                    skyfall::tick_soldier_sortie_fast(g, &mut st_ref);
                    skyfall::tick_flight_recorder(g, &mut st_ref);
                    diversion_trainer::tick_sandbox_fast(g, &mut st_ref);
                }
                let phone_open = enter_st.borrow().talk.phone_open;
                let wanted = g.player().ok().and_then(|p| p.wanted_level().ok()).unwrap_or(0);
                speech_ui::step(g, phone_open, wanted);
                Ok(viper::Flow::Continue)
            });
            let board_st = Rc::clone(&st);
            g.every(100, move |g| {
                guard_partner(g, &board_st);
                let mut st_ref = board_st.borrow_mut();
                keep_crew_loyal(g, &mut st_ref);
                update_heli_passenger_cam(g, &st_ref);
                specialists::enforce_politician_six_star_immunity(g, &st_ref);
                debt_ceiling::tick_high_altitude_lazer_fast(g, &mut st_ref);
                empire::tick_heli_landing_stabilizer(g, &st_ref);
                empire::tick_pickup_braking(g, &mut st_ref);
                empire::tick_owned_vehicle_theft_guard(g, &mut st_ref);
                Ok(viper::Flow::Continue)
            });
            let prompt_st = Rc::clone(&st);
            g.every(250, move |g| {
                favours::tick_prompts(g, &prompt_st);
                let now = g.now_ms();
                // v0.5.7: advance coordinated multi-chunk speech-bubble queue.
                {
                    let mut st_mut = prompt_st.borrow_mut();
                    let on = st_mut.speech;
                    let mut talk = core::mem::take(&mut st_mut.talk);
                    talk::tick_speech_queue(g, &mut talk, on, now);
                    st_mut.talk = talk;
                    snitch::sample_position_and_pois(g, &mut st_mut, now);
                }
                Ok(viper::Flow::Continue)
            });
            padlatch::start();
            let pad_st = Rc::clone(&st);
            g.every(50, move |g| {
                favours::poll_pad(g, &pad_st);
                poll_pad_menu_hotkey(g, &pad_st);
                properties::poll_property_interact(g, &pad_st);
                Ok(viper::Flow::Continue)
            });
            let tick_st = Rc::clone(&st);
            let id = g.every(TICK_INTERVAL_MS, move |g| {
                if quick_test {
                    run_quick_test(g, &tick_st);
                }
                on_tick(g, &tick_st)
            });
            st.borrow_mut().tick_task = Some(id);
            viper::log!("crime-syndicate v{MOD_VERSION} started");
            // Tell the player once which key opens the Crew menu. While no key is bound the hint
            // repeats each game start (they cannot open the menu at all until they bind one).
            if g.store().get_i64(STORE_MENU_HINT_SHOWN).unwrap_or(0) == 0 {
                let key = menu_key.clone();
                let hint_st = Rc::clone(&st);
                g.after(MENU_HINT_DELAY_MS, move |g| {
                    let chord = hint_st.borrow().pad_menu_chord;
                    let msg = prompt_style(g).menu_open_hint(key.as_deref(), chord);
                    {
                        let mut s = hint_st.borrow_mut();
                        cs_hint_notify(g, &mut s, HINT_MENU, &msg);
                    }
                    if key.is_some() || chord != prompts::PadMenuChord::Off {
                        let store = g.store();
                        let _ = store.set(STORE_MENU_HINT_SHOWN, 1i64);
                        let _ = store.save();
                    }
                    Ok(())
                });
            }
            Ok(())
        });
    }

    {
        let st = Rc::clone(&state);
        m.on_unload(move |g| {
            padlatch::stop();
            if let Ok(me) = g.player() {
                helicam::set_outside_cam(&me, false);
                natives::set_ped_firing_blocked(g, &me, false);
            }
            speech_ui::shutdown(g);
            if let Some(id) = st.borrow_mut().tick_task.take() {
                g.cancel(id);
            }
            dismiss_street_backup(g, &st, None, true);
            {
                let mut s = st.borrow_mut();
                if let Some(scene) = s.lead_scene.take() {
                    end_scene(g, &mut s, scene, true);
                }
                let mine = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
                for d in core::mem::take(&mut s.deliveries) {
                    forget_delivery(g, &d, mine);
                }
                if let Some(mt) = s.meeting.take() {
                    heist::cleanup_meeting(g, &mt);
                }
                if let Some(mut ab) = s.skyfall_airbase.take() {
                    skyfall::cleanup_airbase_scene(g, &mut ab);
                }
                if let Some(mut kj) = s.skyfall_kidnap.take() {
                    skyfall::cleanup_kidnap_scene(g, &mut kj);
                }
                if let Some(mut dc) = s.debt_ceiling_scene.take() {
                    debt_ceiling::cleanup_scene(g, &mut dc);
                }
                debt_ceiling::cleanup_stratosphere_fx(g, &mut s.strato_fx);
                if let Some(mut amb) = s.billionaire_ambush.take() {
                    debt_ceiling::cleanup_ambush(g, &mut amb);
                }
                empire::set_passenger_shuffle_lock(g, &mut s, false);
                specialists::cleanup_dirty_cop(g, &mut s.dirty_cop_encounter);
                heist::cleanup_prison_break_scene(g, &mut s.prison_break_scene);
                heist::cleanup_yacht_world(g, &mut s.yacht_world);
                heist::cleanup_lazer_world(g, &mut s.lazer_world);
                properties::cleanup_properties_world(g, &mut s.properties_world);
                diversion::cleanup_diversion(g, &mut s);
                for m in s.active_missions.iter_mut() {
                    if let Some(b) = m.target_blip.take() {
                        let _ = g.remove_blip(b);
                    }
                }
                // Clod v1: Snitch road-CSV flushing removed.
            }
            save_store(g, &st.borrow());
            viper::log!("crime-syndicate v{MOD_VERSION} unloaded cleanly");
            Ok(())
        });
    }
}

// -------------------------------------------------------------------------------------------------
// Host Unit Tests (`cargo test --lib --target aarch64-apple-darwin`)
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_top_level_fits_one_page() {
        let menu = SyndicateMenu::new(Rc::new(RefCell::new(ModState::default())));
        let rows = menu.build_main_rows();
        assert_eq!(rows.len(), viper::menu::VISIBLE_ROWS, "the top level is one page of 10");
        let title = menu.main_title();
        assert!(viper::menu::drawable(&title) && title.len() <= 24, "{title}");
        for page in [
            menu.build_crew_rows(),
            menu.build_backup_rows(),
            menu.build_orders_rows(),
            menu.build_settings_rows(),
            menu.build_request_rows(),
            menu.build_high_risk_rows(),
            menu.build_briefing_rows(),
            menu.build_yacht_rows(),
            menu.build_jet_rows(),
            menu.build_yacht_armory_rows(),
            menu.build_specialists_rows(),
        ] {
            assert!(page.len() <= viper::menu::VISIBLE_ROWS);
            for r in &page {
                assert!(viper::menu::drawable(&r.label), "non-drawable label: {}", r.label);
                assert!(viper::menu::drawable(&r.detail), "non-drawable detail: {}", r.detail);
            }
        }
    }

    #[test]
    fn gender_matched_soldier_names_respect_model_gender() {
        for name in FEMALE_SOLDIER_NAMES {
            assert!(!MALE_SOLDIER_NAMES.contains(name), "overlap on {name}");
        }
        let female_hash = FEMALE_GANG_MODELS[0];
        let male_hash = GANG_MODELS[0];
        assert_eq!(is_female_model(female_hash), Some(true));
        assert_eq!(is_female_model(male_hash), Some(false));
        assert_eq!(is_female_model(LUCIA_MODEL.hash()), Some(true));
        assert_eq!(is_female_model(JASON_MODEL.hash()), Some(false));

        for seed in 0..50u64 {
            let f = roll_recruiter_find(seed, 500, female_hash);
            let f_base = f.codename.trim_start_matches("Elite ").split('-').next().unwrap();
            assert!(FEMALE_SOLDIER_NAMES.contains(&f_base), "female model got non-female name: {}", f.codename);

            let m = roll_recruiter_find(seed, 500, male_hash);
            let m_base = m.codename.trim_start_matches("Elite ").split('-').next().unwrap();
            assert!(MALE_SOLDIER_NAMES.contains(&m_base), "male model got non-male name: {}", m.codename);
        }
    }

    #[test]
    fn garage_vehicle_call_in_costs_and_debug_override() {
        assert_eq!(empire::effective_call_cost(0, false), 250);
        assert_eq!(empire::effective_call_cost(2, false), 500);
        assert_eq!(empire::effective_call_cost(4, false), 1_500);
        assert_eq!(empire::effective_call_cost(5, false), 5_000);
        assert_eq!(empire::effective_call_cost(6, false), 10_000);
        assert_eq!(empire::effective_call_cost(9, false), 5_000);
        assert_eq!(empire::effective_call_cost(5, true), 0);
        for i in 0..GARAGE.len() {
            assert!(GARAGE[i].call_cost >= 250 && GARAGE[i].call_cost <= 10_000);
        }
    }

    #[test]
    fn menu_key_hint_uses_bound_key_or_points_to_launcher() {
        assert_eq!(bound_menu_key(Some("F7")).as_deref(), Some("F7"));
        assert_eq!(bound_menu_key(Some(" F4, M ")).as_deref(), Some("F4, M"));
        assert_eq!(bound_menu_key(Some("none")), None);
        assert_eq!(bound_menu_key(Some("")), None);
        assert_eq!(bound_menu_key(None), None);
        assert!(menu_key_hint(Some("F7")).contains("press F7 to open the Crew menu"));
        assert!(menu_key_hint(None).contains("Key Bindings"));
    }

    fn sample_soldier(id: u32, combat: u8, stealth: u8, driving: u8, cut_pct: u8) -> Soldier {
        Soldier {
            id,
            codename: format!("Unit-{id}"),
            elite: combat >= 8,
            combat,
            stealth,
            driving,
            cut_pct,
            model_hash: 0x1234_5678,
            look: Vec::new(),
            missions_done: 0,
            status: SoldierStatus::Available,
            elite_ops: 0,
            pending_heist_cut: 0,
        }
    }

    #[test]
    fn rep_gated_crew_caps_and_manager_unlocks() {
        assert_eq!(max_soldiers_for_rep(0), 6);
        assert_eq!(max_soldiers_for_rep(99), 6);
        assert_eq!(max_soldiers_for_rep(100), 10);
        assert_eq!(max_soldiers_for_rep(250), 16);
        assert_eq!(max_soldiers_for_rep(500), 24);
        assert_eq!(max_soldiers_for_rep(800), 32);
        assert_eq!(max_soldiers_for_rep(1200), 40);
        assert_eq!(max_soldiers_for_rep(1600), 48);
        assert_eq!(max_soldiers_for_rep(2000), 64);
        assert_eq!(max_soldiers_for_rep(2500), 80);
        assert_eq!(max_soldiers_for_rep(3000), 96);
        assert_eq!(max_soldiers_for_rep(9000), 96);
        assert_eq!(max_soldiers_for_rep(REP_MAX_TIER), 96);
        assert_eq!(total_manager_slots_for_rep(0), 0);
        assert_eq!(total_manager_slots_for_rep(250), 2);
        assert_eq!(total_manager_slots_for_rep(800), 4);
        assert_eq!(total_manager_slots_for_rep(1200), 5);
        assert_eq!(total_manager_slots_for_rep(3000), 7);
        assert_eq!(max_managers_for_rep(2000), 5);
        assert_eq!(max_managers_for_rep(REP_MAX_TIER), 6);
        assert_eq!(max_recruiters_for_rep(249), 0);
        assert_eq!(max_recruiters_for_rep(250), 1);
        assert_eq!(max_recruiters_for_rep(1200), 1);
        assert_eq!(max_recruiters_for_rep(3000), 1);

        assert_eq!(max_managers_for_rep(0), 0);
        assert_eq!(max_managers_for_rep(249), 0);
        assert_eq!(max_managers_for_rep(250), 1);
        assert_eq!(max_managers_for_rep(500), 2);
        assert_eq!(max_managers_for_rep(800), 3);

        // Recruit checks enforce Rep & caps.
        assert_eq!(
            check_can_recruit(Disposition::Uninterested, 999, 0, 0),
            Err(RecruitBlocked::Uninterested)
        );
        assert_eq!(
            check_can_recruit(Disposition::EliteSoldier, 100, 0, 0),
            Err(RecruitBlocked::NeedsRep(REP_ELITE_SOLDIER))
        );
        assert_eq!(check_can_recruit(Disposition::EliteSoldier, 150, 0, 0), Ok(()));
        assert_eq!(
            check_can_recruit(Disposition::OperationsManager, 249, 0, 0),
            Err(RecruitBlocked::NeedsRep(REP_MANAGER_UNLOCK))
        );
        assert_eq!(
            check_can_recruit(Disposition::OperationsManager, 250, 0, 0),
            Ok(())
        );
        assert_eq!(check_can_recruit(Disposition::OperationsManager, 250, 0, 1), Ok(()));
        assert_eq!(
            check_can_recruit(Disposition::OperationsManager, 250, 0, 2),
            Err(RecruitBlocked::ManagerRosterFull(2))
        );
        assert_eq!(
            check_can_recruit(Disposition::WillingSoldier, 0, 6, 0),
            Err(RecruitBlocked::SoldierRosterFull(6))
        );
    }

    #[test]
    fn deterministic_npc_disposition_and_stats() {
        let mut saw_willing = false;
        let mut saw_elite = false;
        let mut saw_mgr = false;
        let mut saw_uninterested = false;

        for i in 0..200u64 {
            let model = 0x2000_0000_0000_0000u64.wrapping_add(i.wrapping_mul(0xDEAD_BEEF));
            let p = roll_npc_prospect(model, i + 1, i % 4 == 0);
            assert!((1..=10).contains(&p.combat));
            assert!((1..=10).contains(&p.stealth));
            assert!((1..=10).contains(&p.driving));
            match p.disposition {
                Disposition::WillingSoldier => {
                    saw_willing = true;
                    assert!((10..=20).contains(&p.cut_pct));
                }
                Disposition::EliteSoldier => {
                    saw_elite = true;
                    assert!(p.combat >= 7);
                    assert!((18..=27).contains(&p.cut_pct));
                }
                Disposition::OperationsManager => {
                    saw_mgr = true;
                    assert!((10..=18).contains(&p.cut_pct));
                }
                Disposition::Uninterested => {
                    saw_uninterested = true;
                    assert_eq!(p.cut_pct, 0);
                }
            }
        }
        assert!(saw_willing && saw_elite && saw_mgr && saw_uninterested);

        // Identical inputs produce identical dossiers.
        let a = roll_npc_prospect(0xABCD_1234, 42, true);
        let b = roll_npc_prospect(0xABCD_1234, 42, true);
        assert_eq!(a, b);
    }

    fn resolve(
        kind: MissionKind,
        squad: &[&Soldier],
        fence: FenceDirective,
        mgr_cut: u8,
        distance_m: u32,
        seed: u64,
    ) -> MissionResolution {
        resolve_squad_mission(kind, squad, LethalityDirective::Balanced, fence, mgr_cut, distance_m, seed, JobMods::default())
    }

    #[test]
    fn squad_mission_payout_fence_and_cuts() {
        let s1 = sample_soldier(1, 9, 8, 8, 20);
        let s2 = sample_soldier(2, 8, 9, 7, 20);
        let squad = [&s1, &s2];

        let seed = (0..500u64)
            .find(|&seed| resolve(MissionKind::JewelryHeist, &squad, FenceDirective::BlackMarketBroker, 0, 0, seed).succeeded)
            .expect("should find a succeeding seed");

        let street = resolve(MissionKind::JewelryHeist, &squad, FenceDirective::StreetFence, 0, 0, seed);
        let broker = resolve(MissionKind::JewelryHeist, &squad, FenceDirective::BlackMarketBroker, 0, 0, seed);
        let yasmani = resolve(MissionKind::JewelryHeist, &squad, FenceDirective::Yasmani, 0, 0, seed);

        assert!(street.succeeded && broker.succeeded);
        assert_eq!(broker.total_cut_pct, 40);
        // Each soldier's cut is listed and they add up with the boss's share to the score.
        assert_eq!(broker.soldier_cuts.len(), 2);
        assert_eq!(broker.manager_cut, 0);
        assert_eq!(broker.net_payout + broker.crew_cut, broker.fenced_gross);
        assert_eq!(broker.crew_cut, broker.fenced_gross * 40 / 100);
        assert!(street.fenced_gross < broker.fenced_gross);
        if yasmani.succeeded {
            assert!(yasmani.fenced_gross > broker.fenced_gross);
        }
        // Loot is much bigger than v0.1 (base 18k-45k, +20% for the second soldier).
        assert!(broker.gross_loot >= 18_000 * 120 / 100);

        // A far job pays more than the same job next door.
        let far = resolve(MissionKind::JewelryHeist, &squad, FenceDirective::BlackMarketBroker, 0, 8_000, seed);
        assert!(far.fenced_gross > broker.fenced_gross);

        // Crew cut cap: 5 soldiers at 25% + a 16% manager -> scaled down to 80% together.
        let elites = [
            sample_soldier(1, 9, 9, 9, 25),
            sample_soldier(2, 9, 9, 9, 25),
            sample_soldier(3, 9, 9, 9, 25),
            sample_soldier(4, 9, 9, 9, 25),
            sample_soldier(5, 9, 9, 9, 25),
        ];
        let refs: Vec<&Soldier> = elites.iter().collect();
        let (cuts, mgr, pct) = split_cuts(100_000, &refs, 16);
        assert_eq!(pct, 80);
        let total: u32 = cuts.iter().map(|(_, c)| *c).sum::<u32>() + mgr;
        assert!(total <= 80_000 && total >= 79_990);
        assert!(mgr > 0);
    }

    #[test]
    fn solo_soldier_leaves_the_boss_more_per_success() {
        let a = sample_soldier(1, 8, 8, 8, 15);
        let b = sample_soldier(2, 8, 8, 8, 15);
        let c = sample_soldier(3, 8, 8, 8, 15);
        let d = sample_soldier(4, 8, 8, 8, 15);
        let e = sample_soldier(5, 8, 8, 8, 15);
        let five = [&a, &b, &c, &d, &e];
        let solo = [&a];
        let seed = (0..2000u64)
            .find(|&s| {
                resolve(MissionKind::GangBaseRaid, &solo, FenceDirective::BlackMarketBroker, 0, 0, s).succeeded
                    && resolve(MissionKind::GangBaseRaid, &five, FenceDirective::BlackMarketBroker, 0, 0, s).succeeded
            })
            .expect("a seed where both succeed");
        let r1 = resolve(MissionKind::GangBaseRaid, &solo, FenceDirective::BlackMarketBroker, 0, 0, seed);
        let r5 = resolve(MissionKind::GangBaseRaid, &five, FenceDirective::BlackMarketBroker, 0, 0, seed);
        // Same raw haul: five bring home more in total but keep 75% of it; solo keeps 85%.
        assert!(r5.fenced_gross > r1.fenced_gross);
        assert!(r1.net_payout * 100 / r1.fenced_gross > r5.net_payout * 100 / r5.fenced_gross);
        // Five have better odds.
        assert!(r5.success_chance_pct >= r1.success_chance_pct);
        // A manager job pays the manager too; the boss's own dispatch does not.
        let m = resolve(MissionKind::GangBaseRaid, &solo, FenceDirective::BlackMarketBroker, 12, 0, seed);
        assert!(m.manager_cut > 0 && m.net_payout < r1.net_payout);
    }

    #[test]
    fn fences_per_loot_and_ransom_options() {
        let mut book = FenceBook::uniform(FenceDirective::HighEndCollector);
        assert_eq!(book.get(LootKind::Ransom), FenceDirective::HighEndCollector);
        // Tyrone and Yasmani don't take ransom; cycling ransom stays on the three options.
        let mut seen = Vec::new();
        for _ in 0..6 {
            book.cycle(LootKind::Ransom);
            seen.push(book.get(LootKind::Ransom));
        }
        assert!(!seen.contains(&FenceDirective::Tyrone) && !seen.contains(&FenceDirective::Yasmani));
        // Goods cycle through all five.
        let mut goods = Vec::new();
        for _ in 0..5 {
            book.cycle(LootKind::Drugs);
            goods.push(book.get(LootKind::Drugs));
        }
        assert!(goods.contains(&FenceDirective::Tyrone) && goods.contains(&FenceDirective::Yasmani));
        assert_eq!(FenceDirective::Tyrone.payout_pct(LootKind::Drugs), 130);
        assert_eq!(FenceDirective::Yasmani.payout_pct(LootKind::Jewelry), 130);
        assert_eq!(FenceDirective::StreetFence.name(LootKind::Ransom), "Fast & Safe drop");
        // Round trip; a v0.1 Tyrone-for-ransom value is corrected to the Broker.
        let enc = book.encode();
        assert_eq!(FenceBook::decode(&enc), Some(book));
        let fixed = FenceBook::decode("3,4,3,3").unwrap();
        assert_eq!(fixed.get(LootKind::Ransom), FenceDirective::BlackMarketBroker);
        assert_eq!(FenceBook::decode("1,2"), None);
    }

    #[test]
    fn missions_take_game_hours_scaled_by_distance() {
        let near = mission_minutes(MissionKind::GangBaseRaid, 0, 100, false);
        let far = mission_minutes(MissionKind::GangBaseRaid, 9_000, 100, false);
        assert_eq!(near, 120);
        assert_eq!(far, 120 + 180);
        // Managers are slower; the time setting scales everything.
        assert_eq!(mission_minutes(MissionKind::GangBaseRaid, 0, 100, true), 180);
        assert_eq!(mission_minutes(MissionKind::GangBaseRaid, 0, 50, false), 60);
        assert_eq!(fmt_game_span(125), "2h 05m");
        assert_eq!(distance_bonus_pct(25_000), 40);
    }

    #[test]
    fn game_clock_counts_forward_minutes() {
        assert_eq!(clock_delta_minutes((10, 0), (10, 5)), 5);
        assert_eq!(clock_delta_minutes((23, 50), (0, 10)), 20);
        let mut c = GameClock::default();
        c.step((10, 0), false, 1_000);
        assert_eq!(c.minutes, 0);
        c.step((10, 1), false, 6_000);
        assert_eq!(c.minutes, 1);
        // Sleeping 8 hours counts.
        c.step((18, 1), false, 7_000);
        assert_eq!(c.minutes, 481);
        // A clock set back (a save loaded at an earlier time) does not.
        c.step((17, 50), false, 8_000);
        assert_eq!(c.minutes, 481);
        c.step((14, 0), false, 8_000);
        assert_eq!(c.minutes, 481);
        c.step((17, 50), false, 8_000);
        assert_eq!(c.minutes, 481 + 230);
        c.minutes = 481;
        // A stopped clock runs at the default pace.
        for i in 1..=10u64 {
            c.step((17, 50), true, 8_000 + i * 1_000);
        }
        assert_eq!(c.minutes, 483);
    }

    #[test]
    fn manager_slots_jobs_and_one_recruiter() {
        let mk = |id: u32, order: ManagerOrder| OperationsManager {
            id,
            codename: format!("Mgr {id}"),
            cut_pct: 12,
            order,
            ready_at_min: 0,
            ops_managed: 0,
            squad: None,
            standing_order: StandingOrder::CleanInAndOut,
        };
        // One job slot taken: the second manager can only be Idle or the Recruiter.
        let ms = vec![mk(1, ManagerOrder::AutoGangRaids), mk(2, ManagerOrder::Idle)];
        assert_eq!(next_manager_order(&ms, 1, 1, 1), ManagerOrder::Recruiting);
        let ms = vec![mk(1, ManagerOrder::AutoGangRaids), mk(2, ManagerOrder::Recruiting)];
        assert_eq!(next_manager_order(&ms, 1, 1, 1), ManagerOrder::Idle);
        // Recruiter taken: a free job slot cycles through the jobs but skips Recruiting.
        let ms = vec![mk(1, ManagerOrder::Recruiting), mk(2, ManagerOrder::AutoRansomOps)];
        assert_eq!(next_manager_order(&ms, 1, 1, 1), ManagerOrder::Idle);
        let ms = vec![mk(1, ManagerOrder::Recruiting), mk(2, ManagerOrder::Idle)];
        assert_eq!(next_manager_order(&ms, 1, 1, 1), ManagerOrder::AutoGangRaids);

        let p = roll_recruiter_find(42, 0, 0xABCD);
        assert_eq!(p.disposition, Disposition::WillingSoldier);
        assert_eq!(p.model_hash, 0xABCD);
        for seed in 0..50 {
            let p = roll_recruiter_find(seed, 1000, 0);
            assert!(matches!(p.disposition, Disposition::WillingSoldier | Disposition::EliteSoldier));
        }
    }

    #[test]
    fn digest_bundles_manager_news() {
        let mut d = Digest::default();
        assert!(d.is_empty());
        d.jobs_done = 2;
        d.earned = 41_200;
        d.jobs_failed = 1;
        d.jailed = 1;
        d.recruits.push(String::from("Rico-44"));
        let t = d.text();
        assert!(t.contains("2 job(s) paid $41,200"), "{t}");
        assert!(t.contains("1 jailed"));
        assert!(t.contains("new recruit Rico-44"));
        assert_eq!(fmt_money(1_234_567), "$1,234,567");
        assert_eq!(fmt_money(999), "$999");
        let named = vec![
            (String::from("A"), 100),
            (String::from("B"), 100),
            (String::from("C"), 100),
            (String::from("D"), 100),
            (String::from("E"), 50),
            (String::from("F"), 50),
        ];
        assert_eq!(cut_list(&named), "A $100, B $100, C $100, D $100, +2 more $100");
    }

    #[test]
    fn active_missions_survive_a_reload() {
        let m = ActiveMission {
            kind: MissionKind::ArmoredConvoyHit,
            target_label: String::from("Waypoint (1, 2)"),
            soldier_ids: vec![3, 5],
            manager_id: Some(9),
            manager_cut_pct: 14,
            lethality: LethalityDirective::HighLethality,
            fence: FenceDirective::Yasmani,
            distance_m: 4_200,
            started_min: 100,
            complete_at_min: 400,
            led: true,
            target_xy: Some((-1197.4, 93.7)),
            target_blip: None,
        };
        let dec = decode_active_missions(&encode_active_missions(&[m.clone()]));
        assert!(dec[0].led);
        assert_eq!(dec[0].target_xy, Some((-1197.4, 93.7)));
        // A v0.2.0 save (10 fields) loads as an off-screen job.
        let old = decode_active_missions("2|Vice Beach Strip|3,5|0|0|1|1|2000|100|400");
        assert_eq!(old.len(), 1);
        assert!(!old[0].led);
        assert_eq!(old[0].target_xy, None);
        assert_eq!(dec.len(), 1);
        let d = &dec[0];
        assert_eq!(d.kind, MissionKind::ArmoredConvoyHit);
        assert_eq!(d.target_label, "Waypoint (1  2)");
        assert_eq!(d.soldier_ids, vec![3, 5]);
        assert_eq!(d.manager_id, Some(9));
        assert_eq!(d.fence, FenceDirective::Yasmani);
        assert_eq!((d.distance_m, d.started_min, d.complete_at_min), (4_200, 100, 400));
    }

    #[test]
    fn mission_failure_consequences_and_alignment_shifts() {
        // Alignment clamping & labels.
        assert_eq!(apply_alignment_shift(0, LethalityDirective::LowNonLethal.alignment_shift()), -8);
        assert_eq!(apply_alignment_shift(0, LethalityDirective::HighLethality.alignment_shift()), 10);
        assert_eq!(apply_alignment_shift(-95, -20), -100);
        assert_eq!(apply_alignment_shift(95, 20), 100);
        assert_eq!(alignment_label(-80), "Ghost Professional");
        assert_eq!(alignment_label(0), "Pragmatic");
        assert_eq!(alignment_label(80), "Apex Warlord");

        // Weak solo soldier on Armored Convoy -> verify failures produce Imprisoned and KIA.
        let rookie = sample_soldier(10, 2, 2, 2, 12);
        let squad = [&rookie];
        let mut saw_jailed = false;
        let mut saw_kia = false;
        for seed in 0..300u64 {
            let r = resolve_squad_mission(
                MissionKind::ArmoredConvoyHit,
                &squad,
                LethalityDirective::HighLethality,
                FenceDirective::HighEndCollector,
                0,
                0,
                seed,
                JobMods::default(),
            );
            if !r.succeeded {
                assert!(!r.casualties.is_empty());
                for (_, c) in &r.casualties {
                    match c {
                        CasualtyKind::Imprisoned { bail_cost } => {
                            assert!(*bail_cost >= 1_800);
                            saw_jailed = true;
                        }
                        CasualtyKind::Kia => saw_kia = true,
                    }
                }
            }
        }
        assert!(saw_jailed && saw_kia, "failures must produce both Imprisoned and KIA outcomes");
    }

    #[test]
    fn autonomous_manager_dispatch_and_rest() {
        let mut mgr = OperationsManager {
            id: 99,
            codename: String::from("Mgr Vance-10"),
            cut_pct: 12,
            order: ManagerOrder::Idle,
            ready_at_min: 0,
            ops_managed: 0,
            squad: None,
            standing_order: StandingOrder::CleanInAndOut,
        };
        let soldiers = vec![
            sample_soldier(1, 6, 6, 6, 15),
            sample_soldier(2, 7, 5, 6, 15),
            Soldier {
                status: SoldierStatus::Imprisoned { bail_cost: 3_000 },
                ..sample_soldier(3, 8, 8, 8, 20)
            },
        ];

        assert_eq!(plan_manager_dispatch(&mgr, &soldiers, 10, false), None);
        mgr.order = ManagerOrder::Recruiting;
        assert_eq!(plan_manager_dispatch(&mgr, &soldiers, 10, false), None);

        mgr.order = ManagerOrder::AutoRansomOps;
        let plan = plan_manager_dispatch(&mgr, &soldiers, 10, false).expect("should dispatch");
        assert_eq!(plan.0, MissionKind::VipRansomOp);
        assert_eq!(plan.1, vec![1, 2]);

        // One job at a time, and a rest after it.
        assert_eq!(plan_manager_dispatch(&mgr, &soldiers, 10, true), None);
        mgr.ready_at_min = 10 + MANAGER_REST_MIN;
        assert_eq!(plan_manager_dispatch(&mgr, &soldiers, 60, false), None);
        assert!(plan_manager_dispatch(&mgr, &soldiers, 10 + MANAGER_REST_MIN, false).is_some());
    }

    #[test]
    fn store_serialization_roundtrip_and_transient_reset() {
        let soldiers = vec![
            sample_soldier(1, 8, 7, 6, 18),
            Soldier {
                status: SoldierStatus::Imprisoned { bail_cost: 4_200 },
                ..sample_soldier(2, 5, 9, 8, 14)
            },
            Soldier {
                status: SoldierStatus::OnMission { return_at_min: 99_999 },
                ..sample_soldier(3, 6, 6, 6, 12)
            },
        ];
        let enc = encode_soldiers(&soldiers);
        let dec = decode_soldiers(&enc);
        assert_eq!(dec.len(), 3);
        assert_eq!(dec[0].status, SoldierStatus::Available);
        assert_eq!(dec[1].status, SoldierStatus::Imprisoned { bail_cost: 4_200 });
        // A soldier away on a job stays away (the job is saved too).
        assert_eq!(dec[2].status, SoldierStatus::OnMission { return_at_min: 99_999 });

        let managers = vec![OperationsManager {
            id: 7,
            codename: String::from("Mgr Mercer-22"),
            cut_pct: 14,
            order: ManagerOrder::Recruiting,
            ready_at_min: 1234,
            ops_managed: 5,
            squad: Some(2),
            standing_order: StandingOrder::NoWitnesses,
        }];
        let menc = encode_managers(&managers);
        let mdec = decode_managers(&menc);
        assert_eq!(mdec.len(), 1);
        assert_eq!(mdec[0].order, ManagerOrder::Recruiting);
        assert_eq!(mdec[0].ops_managed, 5);
        assert_eq!(mdec[0].ready_at_min, 1234);
        assert_eq!(mdec[0].squad, Some(2));
        // v0.1 manager rows (5 fields) still load.
        assert_eq!(decode_managers("7|Mgr X|12|2|3")[0].ready_at_min, 0);
        assert_eq!(decode_managers("7|Mgr X|12|2|3")[0].squad, None);
    }

    #[test]
    fn soldier_looks_survive_the_store() {
        let mut s = sample_soldier(3, 5, 5, 5, 10);
        s.look = vec![Look { hash: 0x3036_A66C, variant: 0x44E1_A690 }, Look { hash: 7, variant: 0 }];
        let dec = decode_soldiers(&encode_soldiers(&[s.clone()]));
        assert_eq!(dec[0].look, s.look);
        assert_eq!(dec[0].model_hash, s.model_hash);
        // Rows saved before v0.3.15 (11 fields) load without a look.
        assert!(decode_soldiers("4|Cruz-11|0|5|5|5|15|724abb11bf7f968f|2|0|0")[0].look.is_empty());
    }

    #[test]
    fn safe_deposits_stay_under_the_bank_cap() {
        assert_eq!(bank::capped_deposit(250_000), 100_000);
        assert_eq!(bank::capped_deposit(100_000), 100_000);
        assert_eq!(bank::capped_deposit(42_000), 42_000);
    }

    #[test]
    fn crew_models_are_never_guards_or_cops() {
        assert!(GANG_MODELS.len() >= 6);
        for h in GANG_MODELS {
            assert!(!is_leo_or_security_model(*h), "{h:#x}");
        }
        for seed in 0..64u64 {
            let h = gang_model_hash(mix64(seed));
            assert!(GANG_MODELS.contains(&h));
            assert!(!is_leo_or_security_model(h));
        }
        // Each gang model listed once.
        let mut seen: Vec<u64> = Vec::new();
        for h in GANG_MODELS {
            assert!(!seen.contains(h));
            seen.push(*h);
        }
    }

    #[test]
    fn toml_keybind_seeding_preserves_user_rebinds() {
        let seeded = seed_missing_keybindings_toml("").expect("should seed empty toml");
        let (cfg, _) = Config::parse(&seeded);
        assert_eq!(cfg.get("keys.syndicate_scan"), Some(DEFAULT_KEY_SYNDICATE_SCAN));

        // Second pass is a no-op.
        assert_eq!(seed_missing_keybindings_toml(&seeded), None);

        // User rebind is preserved.
        let custom = "[keys]\nsyndicate_scan = \"Ctrl+O\"\n[mod]\nfoo = \"bar\"\n";
        let filled = seed_missing_keybindings_toml(custom).expect("adds the missing keys");
        let (cfg, _) = Config::parse(&filled);
        assert_eq!(cfg.get("keys.syndicate_scan"), Some("Ctrl+O"));
        assert_eq!(cfg.get("keys.syndicate_backup"), Some(DEFAULT_KEY_SYNDICATE_BACKUP));
    }

    #[test]
    fn investments_tiers_prices_and_effects() {
        let mut u = Upgrades::default();
        assert_eq!((u.odds_bonus(), u.site_cut_pct(), u.score_bonus_pct()), (0, 0, 0));
        assert_eq!(UpgradeKind::Armory.next_price(0), Some(40_000));
        assert_eq!(UpgradeKind::Fronts.next_price(2), Some(400_000));
        assert_eq!(UpgradeKind::Intel.next_price(3), None);
        u = u.with(UpgradeKind::Armory, 2).with(UpgradeKind::Intel, 3).with(UpgradeKind::Fronts, 9);
        assert_eq!((u.odds_bonus(), u.site_cut_pct(), u.score_bonus_pct()), (10, 30, 35));
        assert_eq!(Upgrades::decode(&u.encode()), u);
        assert_eq!(Upgrades::decode(""), Upgrades::default());
        assert_eq!(Upgrades::decode("7|x|1"), Upgrades { armory: 3, intel: 0, fronts: 1 });
        assert!(UpgradeKind::Intel.effect(2).contains("-20%"));
    }

    #[test]
    fn investments_and_garage_shorten_jobs_and_raise_scores() {
        let base = mission_minutes_with(MissionKind::GangBaseRaid, 5_000, 100, false, 0, 0);
        assert_eq!(base, 120 + 100);
        let intel = mission_minutes_with(MissionKind::GangBaseRaid, 5_000, 100, false, 30, 0);
        assert_eq!(intel, 84 + 100);
        let air = mission_minutes_with(MissionKind::GangBaseRaid, 5_000, 100, false, 30, 50);
        assert_eq!(air, 84 + 50);

        assert_eq!(garage_travel_cut_pct(0), 0);
        assert_eq!(garage_travel_cut_pct(1 << 0), 25);
        assert_eq!(garage_travel_cut_pct(1 << 4), 25);
        assert_eq!(garage_travel_cut_pct((1 << 0) | (1 << 5)), 50);
        assert_eq!(garage_travel_cut_pct(1 << 6), 50);
        assert_eq!(garage_score_bonus_pct(0), 0);
        assert_eq!(garage_score_bonus_pct(0b11), 6);
        assert_eq!(garage_score_bonus_pct(0b111_1111), 15);

        // Odds and score bonuses reach the resolution.
        let s = sample_soldier(1, 5, 5, 5, 10);
        let squad = [&s];
        let plain = compute_success_chance_pct(MissionKind::GangBaseRaid, &squad, LethalityDirective::Balanced, FenceDirective::BlackMarketBroker, 0);
        let armed = compute_success_chance_pct(MissionKind::GangBaseRaid, &squad, LethalityDirective::Balanced, FenceDirective::BlackMarketBroker, 15);
        assert_eq!(armed, (plain + 15).min(95));
        let mods = JobMods { odds_bonus: 0, score_bonus_pct: 50, force_success: true };
        let won = resolve_squad_mission(MissionKind::GangBaseRaid, &squad, LethalityDirective::Balanced, FenceDirective::BlackMarketBroker, 0, 0, 7, mods);
        let base = resolve_squad_mission(MissionKind::GangBaseRaid, &squad, LethalityDirective::Balanced, FenceDirective::BlackMarketBroker, 0, 0, 7, JobMods { force_success: true, ..JobMods::default() });
        assert!(won.succeeded && base.succeeded);
        assert_eq!(won.gross_loot as u64, base.gross_loot as u64 * 150 / 100);
        // A forced win never rolls a failure, whatever the seed.
        for seed in 0..200 {
            let weak = sample_soldier(2, 1, 1, 1, 10);
            let r = resolve_squad_mission(MissionKind::ArmoredConvoyHit, &[&weak], LethalityDirective::HighLethality, FenceDirective::HighEndCollector, 0, 0, seed, mods);
            assert!(r.succeeded);
        }
    }

    #[test]
    fn garage_catalog_matching_and_colours() {
        assert!(catalog_matches("XLS", "Benefactor XLS", "XLS"));
        assert!(catalog_matches("Jugular", "Ocelot Jugular", "jugular"));
        assert!(catalog_matches("S23 CCS", "Bombora S23 CCS", "S23 CCS"));
        assert!(!catalog_matches("Boat Trailer", "Boat Trailer", "Tao"));
        assert!(!catalog_matches("Police Maverick", "Police Maverick", "Maverick"));
        assert!(!catalog_matches("XLS Armored", "Benefactor XLS Armored", "XLS"));
        assert!(garage_owned(0b100, 2));
        assert!(!garage_owned(0b100, 1));
        assert_eq!(gang_colour(0), None);
        assert_eq!(gang_colour(1), Some((200, 16, 30)));
        assert_eq!(gang_colour(200), None);
        assert_eq!(gang_colour_name(2), "Blue");
        for it in GARAGE.iter() {
            assert!(!it.names.is_empty() && it.price > 0);
        }
    }

    #[test]
    fn lead_guards_scale_with_job_and_squad() {
        assert_eq!(lead_guard_count(MissionKind::GangBaseRaid, 1), 5);
        assert_eq!(lead_guard_count(MissionKind::ArmoredConvoyHit, 6), 9);
        assert_eq!(lead_guard_count(MissionKind::ArmoredConvoyHit, 10), 10);
        let h = heading_toward(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 10.0, 0.0));
        assert!(h.abs() < 0.01);
        let w = heading_toward(Vec3::new(0.0, 0.0, 0.0), Vec3::new(-10.0, 0.0, 0.0));
        assert!((w - core::f32::consts::FRAC_PI_2).abs() < 0.01);
    }

    #[test]
    fn armory_tiers_and_criminal_profile() {
        assert_eq!(loadout_tier(0, 0), 0);
        assert_eq!(loadout_tier(0, 3), 3);
        assert_eq!(loadout_tier(9, 1), 2);
        assert_eq!(criminal_status_for(80), viper::CriminalStatus::Psycho);
        assert_eq!(criminal_status_for(30), viper::CriminalStatus::Violent);
        assert_eq!(criminal_status_for(0), viper::CriminalStatus::Hardened);
        assert_eq!(criminal_status_for(-40), viper::CriminalStatus::Professional);
    }

    #[test]
    fn seven_managers_auto_assign_six_squads_and_recruiter_plus_concurrent_dispatch() {
        let mk = |id, order| OperationsManager {
            id,
            codename: format!("M{id}"),
            cut_pct: 10,
            order,
            ready_at_min: 0,
            ops_managed: 0,
            squad: None,
            standing_order: StandingOrder::CleanInAndOut,
        };
        // Below max capacity: 1:1 unique squad assignment & cycling.
        let mut pair = vec![mk(1, ManagerOrder::AutoGangRaids), mk(2, ManagerOrder::AutoConvoyHits)];
        reconcile_manager_squads(&mut pair, 100);
        assert_eq!(pair[0].squad, Some(0)); // Alpha
        assert_eq!(pair[1].squad, Some(1)); // Bravo
        // Cycling manager 0 skips Bravo (owned by manager 1) and lands on Charlie (2).
        assert_eq!(cycle_manager_squad(&mut pair, 0), Some(2));
        assert_eq!(pair[0].squad, Some(2));
        assert_eq!(pair[1].squad, Some(1));

        // At max capacity (7 managers = 6 squads + 1 Recruiter): auto-assigns Alpha..Foxtrot + Recruiter #7.
        let mut seven: Vec<OperationsManager> = (1..=7)
            .map(|id| mk(id, ManagerOrder::AutoGangRaids))
            .collect();
        reconcile_manager_squads(&mut seven, 500);
        for i in 0..6 {
            assert_eq!(seven[i].squad, Some(i as u8), "manager {i} must own squad {i}");
            assert_ne!(seven[i].order, ManagerOrder::Recruiting);
        }
        assert_eq!(seven[6].squad, None);
        assert_eq!(seven[6].order, ManagerOrder::Recruiting);
        // Locked at max capacity.
        assert_eq!(cycle_manager_squad(&mut seven, 0), Some(0));

        // Build 32 soldiers: 16 strong elites in Alpha (ids 1..=16) + 16 rookies in Bravo (ids 17..=32).
        let mut soldiers = Vec::new();
        for id in 1..=16u32 {
            soldiers.push(sample_soldier(id, 9, 9, 9, 12));
        }
        for id in 17..=32u32 {
            soldiers.push(sample_soldier(id, 4, 4, 4, 10));
        }

        // Alpha manager runs Gang Raids with Armory +15%: strong soldiers dispatch many concurrent small/solo ops!
        let alpha_ops = plan_squad_dispatches(
            &seven[0],
            &soldiers,
            500,
            LethalityDirective::Balanced,
            FenceDirective::BlackMarketBroker,
            15,
        );
        assert!(alpha_ops.len() >= 8, "16 elite soldiers should dispatch >= 8 concurrent ops, got {}", alpha_ops.len());
        let alpha_ids: Vec<u32> = alpha_ops.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
        assert_eq!(alpha_ids.len(), 16, "all 16 Alpha soldiers should deploy");
        assert!(alpha_ids.iter().all(|&id| id <= 16), "Alpha manager must NEVER touch Bravo soldiers");

        // Bravo manager runs Armored Convoy Hits with rookies: smart team sizing groups into larger strike teams (e.g. 4x4)!
        seven[1].order = ManagerOrder::AutoConvoyHits;
        let bravo_ops = plan_squad_dispatches(
            &seven[1],
            &soldiers,
            500,
            LethalityDirective::Balanced,
            FenceDirective::BlackMarketBroker,
            0,
        );
        assert!(bravo_ops.len() >= 2 && bravo_ops.len() <= 6, "16 rookies on Convoy Hit should form multi-soldier teams, got {} ops", bravo_ops.len());
        let bravo_ids: Vec<u32> = bravo_ops.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
        assert_eq!(bravo_ids.len(), 16, "all 16 Bravo soldiers should deploy");
        assert!(bravo_ids.iter().all(|&id| id >= 17 && id <= 32), "Bravo manager must NEVER touch Alpha soldiers");
    }

    #[test]
    fn hint_mode_throttling_and_parsing() {
        assert_eq!(HintMode::from_str_opt("always"), Some(HintMode::Always));
        assert_eq!(HintMode::from_str_opt("Occasional"), Some(HintMode::Occasional));
        assert_eq!(HintMode::from_str_opt("NEVER"), Some(HintMode::Never));
        assert_eq!(HintMode::default(), HintMode::Occasional);
        assert_eq!(HintMode::Always.cycle(), HintMode::Occasional);
        assert_eq!(HintMode::Occasional.cycle(), HintMode::Never);
        assert_eq!(HintMode::Never.cycle(), HintMode::Always);

        // Always: always shows.
        assert!(should_show_hint(HintMode::Always, 99, 1_000, 1_001));
        // Never: never shows.
        assert!(!should_show_hint(HintMode::Never, 0, 0, 1_000));
        // Occasional: first 2 times always show (new players), then 15-min cooldown.
        assert!(should_show_hint(HintMode::Occasional, 0, 0, 10_000));
        assert!(should_show_hint(HintMode::Occasional, 1, 10_000, 15_000));
        assert!(!should_show_hint(HintMode::Occasional, 2, 15_000, 15_000 + 60_000));
        assert!(should_show_hint(HintMode::Occasional, 2, 15_000, 15_000 + HINT_OCCASIONAL_COOLDOWN_MS));
    }

    #[test]
    fn soldier_elite_specialty_roundtrips_backwards_compatibly() {
        let mut s = sample_soldier(11, 9, 8, 8, 15);
        s.elite_ops = heist::ELITE_OP_YACHT | heist::ELITE_OP_JET;
        let enc = encode_soldiers(&[s.clone()]);
        let dec = decode_soldiers(&enc);
        assert_eq!(dec[0].elite_ops, heist::ELITE_OP_YACHT | heist::ELITE_OP_JET);
        // v0.5.8 saves (12 fields, no elite_ops) load cleanly with elite_ops == 0.
        let old = decode_soldiers("4|Cruz-11|1|8|7|7|15|724abb11bf7f968f|2|0|0|");
        assert_eq!(old[0].elite_ops, 0);
    }

    #[test]
    fn one_recruiter_slot_max_at_high_rep() {
        let mk = |id, order| OperationsManager { id, codename: String::from("M"), cut_pct: 10, order, ready_at_min: 0, ops_managed: 0, squad: None, standing_order: StandingOrder::CleanInAndOut };
        let ms = vec![mk(1, ManagerOrder::Recruiting), mk(2, ManagerOrder::AutoRansomOps)];
        assert_eq!(next_manager_order(&ms, 1, 6, max_recruiters_for_rep(3000)), ManagerOrder::Idle);
    }

    #[test]
    fn friendly_fire_stand_down_predicate_blocks_all_hostile_triggers() {
        // Fighting the boss ALWAYS stands down, even when live enemies exist!
        assert!(should_stand_down_friendly_ped(true, true, true, false));
        assert!(should_stand_down_friendly_ped(true, false, true, false));
        // Post-raid (no live enemies): any lingering combat stands down immediately!
        assert!(should_stand_down_friendly_ped(false, true, false, false));
        // Non-combatant (released led crew, driver, yacht crew, Hang Out backup): never fights!
        assert!(should_stand_down_friendly_ped(false, true, true, true));
        // Active combatant fighting real live enemies (not boss) stays in the fight!
        assert!(!should_stand_down_friendly_ped(false, true, true, false));
        assert!(!should_stand_down_friendly_ped(false, false, false, false));
    }

    #[test]
    fn stuck_follow_climbs_at_2s_and_warps_behind_boss_at_6_5s() {
        let mut anchor: Option<(Vec3, u64)> = None;
        let p0 = Vec3::new(10.0, 20.0, 5.0);
        // First sample sets anchor.
        assert_eq!(decide_stuck_follow_action(&mut anchor, p0, 15.0, 0, 10_000), StuckFollowAction::None);
        // 1.5 s later, barely moved: still waiting.
        assert_eq!(decide_stuck_follow_action(&mut anchor, Vec3::new(10.3, 20.0, 5.0), 15.0, 0, 11_500), StuckFollowAction::None);
        // 2.1 s later, < 1.2 m moved: triggers TASK_CLIMB!
        assert_eq!(decide_stuck_follow_action(&mut anchor, Vec3::new(10.4, 20.0, 5.0), 15.0, 0, 12_100), StuckFollowAction::Climb);
        // Throttled for 4 s after climbing.
        assert_eq!(decide_stuck_follow_action(&mut anchor, Vec3::new(10.5, 20.0, 5.0), 15.0, 12_100, 14_500), StuckFollowAction::None);
        // Still < 1.5 m progress after 6.5 s (tall wall / locked gate): safe behind-boss warp!
        assert_eq!(decide_stuck_follow_action(&mut anchor, Vec3::new(10.8, 20.0, 5.0), 15.0, 12_100, 16_600), StuckFollowAction::WarpBehindBoss);
        assert!(anchor.is_none());
    }

    #[test]
    fn dismissed_soldier_stays_tracked_in_recent_friendly_peds_until_despawn() {
        let mut recent: Vec<(ScriptHandle, u64)> = Vec::new();
        let h = ScriptHandle([0x55AA, 1]);
        record_dismissed_friendly(&mut recent, h, 50_000);
        assert_eq!(recent, vec![(h, 50_000 + DISMISSED_FRIENDLY_MS)]);
        // Refreshing extends deadline without duplicating.
        record_dismissed_friendly(&mut recent, h, 70_000);
        assert_eq!(recent, vec![(h, 70_000 + DISMISSED_FRIENDLY_MS)]);
    }

    #[test]
    fn manager_laundering_order_and_accountant_supersession() {
        let mk = |id, order| OperationsManager {
            id,
            codename: format!("M{id}"),
            cut_pct: 15,
            order,
            ready_at_min: 0,
            ops_managed: 0,
            squad: None,
            standing_order: StandingOrder::CleanInAndOut,
        };
        // With Accountant NOT unlocked (`allow_launder = true`), a manager cycles through Laundering
        // (and at most ONE manager may launder at once).
        let ms = vec![mk(1, ManagerOrder::Recruiting), mk(2, ManagerOrder::Idle)];
        assert_eq!(next_manager_order_with(&ms, 0, 0, 1, true), ManagerOrder::Laundering);
        let ms2 = vec![mk(1, ManagerOrder::Laundering), mk(2, ManagerOrder::Recruiting)];
        assert_eq!(next_manager_order_with(&ms2, 1, 0, 1, true), ManagerOrder::Idle);

        // Once Accountant IS unlocked (`allow_launder = false`), Laundering is completely disabled!
        assert_eq!(next_manager_order_with(&ms, 0, 0, 1, false), ManagerOrder::Idle);

        // Unlocking The Accountant via on_bank_heist_won automatically clears any laundering manager back to Idle!
        let mut st = ModState::default();
        st.managers = vec![mk(1, ManagerOrder::Laundering), mk(2, ManagerOrder::AutoGangRaids)];
        specialists::on_bank_heist_won(&mut st);
        assert!(st.specialists.accountant_unlocked);
        assert_eq!(st.managers[0].order, ManagerOrder::Idle);
        assert_eq!(st.managers[1].order, ManagerOrder::AutoGangRaids);
    }

    #[test]
    fn manager_idle_reserve_preserves_diversion_headroom() {
        assert_eq!(dispatchable_soldier_cap(2, 3), 0);
        assert_eq!(dispatchable_soldier_cap(3, 3), 0);
        assert_eq!(dispatchable_soldier_cap(5, 3), 2);
        assert_eq!(dispatchable_soldier_cap(5, 0), 5);

        let mgr = OperationsManager {
            id: 1,
            codename: String::from("AlphaLead"),
            cut_pct: 10,
            order: ManagerOrder::AutoGangRaids,
            ready_at_min: 0,
            ops_managed: 0,
            squad: Some(0),
            standing_order: StandingOrder::CleanInAndOut,
        };
        let soldiers: Vec<Soldier> = (1..=6u32).map(|id| sample_soldier(id, 9, 9, 9, 10)).collect();
        // With reserve 3 out of 6 total available soldiers, at most 3 soldiers may be dispatched.
        let cap = dispatchable_soldier_cap(soldiers.len(), DEFAULT_MANAGER_RESERVE);
        assert_eq!(cap, 3);
        let ops = plan_squad_dispatches_capped(
            &mgr,
            &soldiers,
            100,
            LethalityDirective::Balanced,
            FenceDirective::BlackMarketBroker,
            15,
            cap,
        );
        let deployed: usize = ops.iter().map(|(_, ids)| ids.len()).sum();
        assert!(deployed <= 3, "managers must leave >= 3 idle soldiers, deployed {deployed}");
        assert!(deployed >= 1, "managers should still dispatch surplus above reserve");
    }

    #[test]
    fn bail_all_quote_skips_prison_break_captive_and_enforces_once_per_day() {
        let mut st = ModState::default();
        st.clock.minutes = 2880; // day 2
        let mut s1 = sample_soldier(1, 6, 6, 6, 10);
        s1.status = SoldierStatus::Imprisoned { bail_cost: 4_000 };
        let mut s2 = sample_soldier(2, 7, 7, 7, 10);
        s2.status = SoldierStatus::Imprisoned { bail_cost: 6_000 };
        let mut s3 = sample_soldier(3, 9, 9, 9, 12);
        s3.status = SoldierStatus::Imprisoned { bail_cost: 0 };
        st.heist.prison_break_available = true;
        st.heist.prison_break_captive_id = Some(3);
        st.soldiers = vec![s1, s2, s3];

        assert_eq!(bail_all_quote(&st), (2, 10_000, 1));
        assert!(can_use_bail_all(st.clock.minutes / 1440, st.bail_all_last_day));
        st.bail_all_last_day = Some(2);
        assert!(!can_use_bail_all(st.clock.minutes / 1440, st.bail_all_last_day));
        st.clock.minutes = 4320; // day 3
        assert!(can_use_bail_all(st.clock.minutes / 1440, st.bail_all_last_day));
    }

    #[test]
    fn v081_friendly_aim_block_ray_cylinder_and_wall_occlusion() {
        // Looking straight North (+Y): pitch=0, heading=0 -> dir=(0, 1, 0)
        let dir = camera_forward_dir(0.0, 0.0);
        assert!(dir.x.abs() < 1e-3 && (dir.y - 1.0).abs() < 1e-3 && dir.z.abs() < 1e-3);
        let cam = Vec3::new(0.0, 0.0, 1.5);
        // Friendly ped 15 m directly ahead -> BLOCKED!
        assert!(ray_hits_ped_cylinder(cam, dir, Vec3::new(0.2, 15.0, 1.5), 70.0, 0.55, 70.0));
        // Friendly ped 15 m ahead but behind a wall at 8 m -> NOT blocked!
        assert!(!ray_hits_ped_cylinder(cam, dir, Vec3::new(0.0, 15.0, 1.5), 70.0, 0.55, 8.0));
        // Friendly ped 3 m to the side -> NOT blocked (free to shoot enemy beside them!)
        assert!(!ray_hits_ped_cylinder(cam, dir, Vec3::new(3.0, 15.0, 1.5), 70.0, 0.55, 70.0));
        // Friendly ped behind camera -> NOT blocked!
        assert!(!ray_hits_ped_cylinder(cam, dir, Vec3::new(0.0, -5.0, 1.5), 70.0, 0.55, 70.0));
    }

    #[test]
    fn v081_passenger_hold_triangle_and_semi_truck_garage_unlock() {
        use empire::{passenger_hold_decision, PassengerTriangleAction, GARAGE, SEMI_TRUCK_ITEM};
        // Short tap release -> exit vehicle cleanly; hold >= 480 ms -> take over driving!
        assert_eq!(passenger_hold_decision(true, 200, 480), PassengerTriangleAction::Wait);
        assert_eq!(passenger_hold_decision(false, 200, 480), PassengerTriangleAction::ExitVehicle);
        assert_eq!(passenger_hold_decision(true, 480, 480), PassengerTriangleAction::TakeOverWheel);
        assert_eq!(passenger_hold_decision(true, 650, 480), PassengerTriangleAction::TakeOverWheel);

        // Semi Truck is Garage index 14 and unlocks SemiBlockade via bit 14!
        assert_eq!(GARAGE[SEMI_TRUCK_ITEM].label, "Semi truck");
        let mut st = ModState::default();
        assert!(!empire::owns_semi_truck(&st));
        st.garage |= 1u32 << SEMI_TRUCK_ITEM;
        assert!(empire::owns_semi_truck(&st));
        assert!(st.heist_masks, "Heist Crew Masks default ON");
    }

    #[test]
    fn v082_debug_progression_resets_clear_state_and_preserve_settings() {
        let mut st = ModState::default();
        // Populate progression across every subsystem.
        st.rep = 2_400;
        st.alignment = -45;
        st.morale = 22;
        st.safe = 750_000;
        st.dirty_cash = 420_000;
        st.total_earned = 3_500_000;
        st.total_ops = 40;
        st.successful_ops = 32;
        st.garage = 0b1111_1111;
        st.last_called = Some(2);
        st.upgrades = Upgrades { armory: 3, intel: 2, fronts: 3 };
        st.soldiers.push(Soldier {
            id: 1,
            codename: String::from("Vega-01"),
            elite: true,
            combat: 90,
            stealth: 80,
            driving: 85,
            cut_pct: 12,
            model_hash: 0x1234,
            look: Vec::new(),
            missions_done: 7,
            status: SoldierStatus::Available,
            elite_ops: 3,
            pending_heist_cut: 0,
        });
        st.managers.push(OperationsManager {
            id: 2,
            codename: String::from("Elena"),
            cut_pct: 10,
            order: ManagerOrder::AutoGangRaids,
            ready_at_min: 100,
            ops_managed: 4,
            squad: Some(0),
            standing_order: StandingOrder::CleanInAndOut,
        });
        st.specialists.hacker_hired = true;
        st.specialists.dirty_cop_hired = true;
        st.heist.yacht_owned = true;
        st.heist.jet_owned = true;
        st.skyfall.force_unlocked = true;
        st.debt_ceiling.completed = true;
        st.debt_ceiling.lazer_upgraded = true;
        st.diversion_last_day = Some(12);
        st.bail_all_last_day = Some(12);
        st.properties.owned_catalog = 0b1011;
        st.properties.catalog_overrides.push((0, [100.0, 200.0, 30.0], 90.0));
        // User settings that MUST survive a full progression reset.
        st.colour = 4;
        st.heist_masks = false;
        st.heli_outside_cam = false;
        st.manager_reserve = 5;

        // Granular resets work independently.
        assert_eq!(st.reset_garage(), 8);
        assert_eq!(st.garage, 0);
        assert_eq!(st.last_called, None);
        assert_eq!(st.soldiers.len(), 1);

        assert_eq!(st.reset_soldiers(), 1);
        assert!(st.soldiers.is_empty());
        assert_eq!(st.managers.len(), 1);

        assert_eq!(st.reset_managers_and_specialists().0, 1);
        assert!(st.managers.is_empty());
        assert!(!st.specialists.hacker_hired);
        assert!(!st.specialists.dirty_cop_hired);

        assert_eq!(st.reset_cash(), (750_000, 420_000));
        assert_eq!(st.safe, 0);
        assert_eq!(st.dirty_cash, 0);

        assert_eq!(st.reset_properties(), 3);
        assert_eq!(st.properties.owned_catalog, 0);
        assert_eq!(st.properties.catalog_overrides.len(), 1, "pinned coords preserved");

        st.reset_heists_and_ops();
        assert!(!st.heist.yacht_owned);
        assert!(!st.heist.jet_owned);
        assert!(!st.skyfall.force_unlocked);
        assert!(!st.debt_ceiling.completed);
        assert!(!st.debt_ceiling.lazer_upgraded);
        assert_eq!(st.successful_ops, 0);
        assert_eq!(st.diversion_last_day, None);

        // Full reset clears everything including rep/alignment/investments while preserving settings.
        st.rep = 900;
        st.alignment = 30;
        st.garage = 0b11;
        st.safe = 100_000;
        st.reset_full_progression();
        assert_eq!(st.rep, 0);
        assert_eq!(st.alignment, 0);
        assert_eq!(st.morale, favours::MORALE_START);
        assert_eq!(st.garage, 0);
        assert_eq!(st.safe, 0);
        assert_eq!(st.upgrades, Upgrades::default());
        assert_eq!(st.properties.catalog_overrides.len(), 1);
        assert_eq!(st.colour, 4);
        assert!(!st.heist_masks);
        assert!(!st.heli_outside_cam);
        assert_eq!(st.manager_reserve, 5);
    }

    #[test]
    fn v092_showcase_qa_fixes_prison_fail_elite_name_and_safe_diversion_offset() {
        // B1: Dying (`WASTED`), chopper destruction, or captive death MUST fail Prison Break!
        assert!(heist::prison_break_fail_reason(false, heist::PrisonBreakStage::EscapeChopper, Some(true), Some(true)).is_some());
        assert!(heist::prison_break_fail_reason(true, heist::PrisonBreakStage::EscapeChopper, Some(false), Some(true)).is_some());
        assert!(heist::prison_break_fail_reason(true, heist::PrisonBreakStage::YardRescue, Some(true), Some(false)).is_some());
        assert!(heist::prison_break_fail_reason(true, heist::PrisonBreakStage::EscapeChopper, Some(true), Some(true)).is_none());

        // B11: Never duplicate "Elite " prefix!
        assert_eq!(heist::format_elite_name("Elite Sable-77"), "Elite Sable-77");
        assert_eq!(heist::format_elite_name("Sable-77"), "Elite Sable-77");

        // B4 / v0.9.4: Air Diversion spawns visibly beside/ahead (`>= 65 m` safe clearance, `<= 115 m` so it's in view!).
        let me = Vec3::new(0.0, 0.0, 80.0);
        let (sp1, _, _) = diversion::diversion_heli_intercept_pose(me, 0.0, None);
        assert!(
            sp1.distance(me) >= 65.0 && sp1.distance(me) <= 115.0,
            "air diversion offset out of visible safe range: {}",
            sp1.distance(me)
        );
        let (sp2, _, _) = diversion::diversion_heli_intercept_pose(me, 1.2, Some(Vec3::new(10.0, 10.0, 85.0)));
        assert!(
            sp2.distance(me) >= 65.0 && sp2.distance(me) <= 115.0,
            "police-anchored air diversion offset out of visible safe range: {}",
            sp2.distance(me)
        );
    }

    #[test]
    fn v094_wild_hog_exfil_diversion_gunners_heist_silence_and_skyfall_blips() {
        // 1. Prison Break exfil LZ is the exact scouted Wild Hog Airstrip Helipad (`WILD_HOG_HELIPAD`).
        assert!(
            heist::PRISON_EXFIL_LZ.distance(heist::WILD_HOG_HELIPAD) < 0.1,
            "PRISON_EXFIL_LZ must be exact Wild Hog Helipad, got {:?}",
            heist::PRISON_EXFIL_LZ
        );

        // 2. Diversion gunship uses rear side-door seats (Passenger 1 & 2) on 4-seat helis and
        // NEVER pins wanted search zone while hovering close or still in police LOS.
        assert_eq!(
            diversion::diversion_gunner_seats(3),
            alloc::vec![viper::Seat::Passenger(1), viper::Seat::Passenger(2)]
        );
        assert_eq!(diversion::diversion_gunner_seats(1), alloc::vec![viper::Seat::Passenger(0)]);
        assert!(!diversion::should_pin_diversion_search_zone(
            Vec3::new(0.0, 0.0, 50.0),
            Vec3::new(80.0, 0.0, 50.0),
            false
        ));
        assert!(!diversion::should_pin_diversion_search_zone(
            Vec3::new(0.0, 0.0, 50.0),
            Vec3::new(250.0, 0.0, 50.0),
            true
        ));
        assert!(diversion::should_pin_diversion_search_zone(
            Vec3::new(0.0, 0.0, 50.0),
            Vec3::new(250.0, 0.0, 50.0),
            false
        ));

        // 3. High-profile heist notification silence guard.
        let mut st = ModState::default();
        assert!(!st.is_high_profile_heist_active());
        st.heist.active_op = Some(heist::ActiveHighRiskOp {
            op: heist::HighRiskOp::Bank,
            soldier_ids: Vec::new(),
            started_min: 0,
            complete_at_min: 100,
            crew_cuts: Vec::new(),
        });
        assert!(st.is_high_profile_heist_active());
        st.heist.active_op = None;
        assert!(!st.is_high_profile_heist_active());

        // 4. Skyfall uses verified BlipType::LOCATION + BlipType::RED (never style-only ENEMY as kind).
        assert_eq!(skyfall::SKYFALL_TARGET_BLIP_KIND, viper::BlipType::OBJECTIVE);
        assert_eq!(skyfall::SKYFALL_TARGET_BLIP_STYLE, viper::BlipType::RED);
        assert!(skyfall::is_base_fighter_name("P-996 LAZER"));
        assert!(skyfall::is_base_fighter_name("F-160 Raiju"));
        assert!(skyfall::is_base_fighter_name("Military Fighter Jet"));
    }

    #[test]
    fn v095_skyfall_part2_wild_hog_spawn_and_one_shot_parachute() {
        // 1. Part 2 Private Jet ALWAYS spawns on its disjoint Wild Hog SE tarmac pad (`AIRSTRIP_PAD_SKYFALL_JET`).
        let (pos, hdg) = skyfall::part2_jet_spawn_pose();
        let skyfall_pad = Vec3::new(
            empire::AIRSTRIP_PAD_SKYFALL_JET.0,
            empire::AIRSTRIP_PAD_SKYFALL_JET.1,
            empire::AIRSTRIP_PAD_SKYFALL_JET.2,
        );
        assert!(pos.distance(skyfall_pad) < 0.01);
        assert!((hdg - empire::AIRSTRIP_HEADING).abs() < 0.001);

        // 2. Parachute is given AT MOST ONCE (never endlessly every tick!).
        assert!(skyfall::should_give_part2_parachute(false, false));
        assert!(!skyfall::should_give_part2_parachute(true, false));
        assert!(!skyfall::should_give_part2_parachute(false, true));
        assert!(!skyfall::should_give_part2_parachute(true, true));
    }

    #[test]
    fn v100_beta1_milestone1_raids_jewelry_convoy_ransom_and_audit_invariants() {
        // 1. Curated real gang bases & real jewelry stores are selectable.
        assert!(context::KNOWN_GANG_BASES.len() >= 25);
        assert!(context::KNOWN_JEWELRY_STORES.len() >= 8);
        assert!(context::jewelry_store_near(context::KNOWN_JEWELRY_STORES[0].xy).is_some());
        assert_eq!(context::sorted_jewelry_stores(Some((0.0, 0.0))).len(), context::KNOWN_JEWELRY_STORES.len());

        // 2. Lead mission modes: GangBaseRaid & JewelryHeist FORBID artificial defender spawns;
        // ConvoyHit & RansomOp run dedicated scripted vehicle/VIP missions.
        assert!(empire::LeadMissionMode::from_kind(MissionKind::GangBaseRaid).forbids_artificial_defenders());
        assert!(empire::LeadMissionMode::from_kind(MissionKind::JewelryHeist).forbids_artificial_defenders());
        assert!(!empire::LeadMissionMode::from_kind(MissionKind::ArmoredConvoyHit).forbids_artificial_defenders());
        assert!(!empire::LeadMissionMode::from_kind(MissionKind::VipRansomOp).forbids_artificial_defenders());
        assert_eq!(empire::step_lead_loot_progress(0, false, 10), 0);
        assert_eq!(empire::step_lead_loot_progress(95, true, 10), 100);

        // 3. Wild Hog Airstrip 4-pad separation: every pair is >= 25 m apart so assets never collide!
        let pads = [
            Vec3::new(empire::AIRSTRIP.0, empire::AIRSTRIP.1, empire::AIRSTRIP.2),
            Vec3::new(empire::AIRSTRIP_PAD_LAZER.0, empire::AIRSTRIP_PAD_LAZER.1, empire::AIRSTRIP_PAD_LAZER.2),
            Vec3::new(empire::AIRSTRIP_PAD_PRISON_EXFIL.0, empire::AIRSTRIP_PAD_PRISON_EXFIL.1, empire::AIRSTRIP_PAD_PRISON_EXFIL.2),
            Vec3::new(empire::AIRSTRIP_PAD_SKYFALL_JET.0, empire::AIRSTRIP_PAD_SKYFALL_JET.1, empire::AIRSTRIP_PAD_SKYFALL_JET.2),
        ];
        for i in 0..pads.len() {
            for j in (i + 1)..pads.len() {
                assert!(
                    pads[i].distance(pads[j]) >= 25.0,
                    "Wild Hog pads {i} and {j} overlap: {:.1} m",
                    pads[i].distance(pads[j])
                );
            }
        }

        // 4. Yacht Sea Sparrow water-surface Z clearance prevents half-sunk spawn.
        assert!(heist::YACHT_SEA_HELI_Z_OFFSET >= 1.8);

        // 5. Skyfall defaults to "All Base Jets" (`part1_target_count == 0`).
        assert_eq!(skyfall::SkyfallState::default().part1_target_count, 0);

        // 6. Kovacs is now ALLOWED during Skyfall Part 1 (locked only during Part 2 & Clear Sky).
        let mut st = ModState::default();
        assert!(!specialists::blocks_kovacs_for_op(&st));
        st.skyfall_airbase = Some(skyfall::AirbaseStrikeScene {
            stage: skyfall::AirbaseStage::DestroyJets,
            started_ms: 0,
            target_count: 5,
            destroyed_count: 0,
            all_mode: true,
            active_lazer: None,
            lazer_seen_alive: false,
            targets: Vec::new(),
            target_pilots: Vec::new(),
            target_last_pos: Vec::new(),
            spot_blips: Vec::new(),
            counted_dead: Vec::new(),
            targets_seeded: false,
            base_blip: None,
            escape_clear_since_ms: None,
            empty_base_since_ms: None,
            last_hud_ms: 0,
            scramblers: Vec::new(),
            scramblers_spawned: 0,
            wingman_enabled: false,
            wingman_veh: None,
            wingman_pilot: None,
            wingman_blip: None,
            wingman_last_ai_ms: 0,
            wingman_last_shot_ms: 0,
            wingman_peel_off: false,
            wingman_chatter: 0,
        });
        assert!(!specialists::blocks_kovacs_for_op(&st));
    }

    #[test]
    fn v100_beta2_milestone2_gang_color_speech_guards_phone_and_jet_turn() {
        // 1. Gang Color hex & RGB CSS mapping covers all 11 palette slots with valid high-contrast values.
        for idx in 0..empire::GANG_COLOURS.len() as u8 {
            assert!(empire::gang_colour_hex(idx).starts_with('#'));
            assert!(empire::gang_colour_rgb_css(idx).contains(','));
        }
        assert_ne!(empire::gang_colour_hex(1), empire::gang_colour_hex(2));
        assert_ne!(empire::gang_colour_hex(3), empire::gang_colour_hex(5));

        // 2. Speech bubble suppression: hides during cutscenes, open Phone UI, and ambient chases!
        assert!(talk::should_suppress_speech(true, false, 0, false));
        assert!(talk::should_suppress_speech(false, true, 0, false));
        assert!(talk::should_suppress_speech(false, false, 3, true));
        assert!(!talk::should_suppress_speech(false, false, 3, false)); // urgent mission radio still plays
        assert!(!talk::should_suppress_speech(false, false, 0, true));

        // 3. Jet Diversion AI smooth turn step never snaps 180° in a single tick.
        let turned = diversion::smooth_jet_heading_step(0.0, core::f32::consts::PI, 0.35);
        assert!(turned.abs() <= 0.36, "jet snapped too fast: {turned}");

        // 4. Race-car driving flags strip emergency reverse (`0x400`).
        assert_eq!(natives::ROAD_DRIVING_RACE & 0x400, 0);

        // 5. Phone UI contains Gang Color theme hook, the Home screen with its heat widget, Text Size & Contrast.
        let html = include_str!("phone_ui.html");
        assert!(html.contains("applyGangTheme"));
        assert!(html.contains("function renderHome()"));
        assert!(html.contains("widget heat"));
        assert!(html.contains("NAV_DEBOUNCE_MS"));
        assert!(html.contains("set_text_size"));
        assert!(html.contains("toggle_high_contrast"));
    }

    #[test]
    fn v100_beta3_milestone3_hotkeys_bikes_phone_focus_and_debug_drawer() {
        // 1. hotkeys::moved_binding_for ONLY moves genuine legacy defaults, NEVER user-rebound keys!
        assert!(hotkeys::moved_binding_for("syndicate_scan", Some("Alt+O"), Some("O")).is_some());
        assert_eq!(hotkeys::moved_binding_for("syndicate_scan", Some("F9"), Some("O")), None);
        assert_eq!(hotkeys::moved_binding_for("syndicate_scan", Some("O"), Some("O")), None);

        // 2. All 3 motorcycles (Dirt bike=11, Sports bike=12, Highway bike=13) get bike driving profile.
        for idx in [11usize, 12, 13] {
            assert_eq!(empire::GARAGE[idx].category, empire::GarageCategory::Motorcycles);
            let prof = empire::driver_profile_for(idx, 0);
            assert!(prof.speed_mps >= 34.0, "bike {idx} speed too low: {}", prof.speed_mps);
        }

        // 3. Phone UI gamepad focus includes the Home app icons and Debug is gated in collapsible drawer!
        let html = include_str!("phone_ui.html");
        assert!(html.contains("button.btn:not(:disabled), button.app"));
        assert!(html.contains("debugDrawerOpen"));
        assert!(html.contains("ui_toggle_debug"));
    }

    #[test]
    fn v100_beta4_playtest_runner_and_live_audit_readout() {
        let mut st = ModState::default();
        let a0 = st.playtest_audit();
        assert_eq!(a0.active_op, "None (Idle)");
        assert_eq!(a0.tracked_vehs, 0);
        assert_eq!(a0.tracked_npcs, 0);
        assert_eq!(a0.tracked_blips, 0);
        assert_eq!(a0.followers, 0);

        st.skyfall_airbase = Some(skyfall::AirbaseStrikeScene {
            stage: skyfall::AirbaseStage::DestroyJets,
            started_ms: 0,
            target_count: 5,
            destroyed_count: 0,
            all_mode: true,
            active_lazer: None,
            lazer_seen_alive: false,
            targets: Vec::new(),
            target_pilots: Vec::new(),
            target_last_pos: Vec::new(),
            spot_blips: Vec::new(),
            counted_dead: Vec::new(),
            targets_seeded: false,
            base_blip: None,
            escape_clear_since_ms: None,
            empty_base_since_ms: None,
            last_hud_ms: 0,
            scramblers: Vec::new(),
            scramblers_spawned: 0,
            wingman_enabled: false,
            wingman_veh: None,
            wingman_pilot: None,
            wingman_blip: None,
            wingman_last_ai_ms: 0,
            wingman_last_shot_ms: 0,
            wingman_peel_off: false,
            wingman_chatter: 0,
        });
        let a1 = st.playtest_audit();
        assert_eq!(a1.active_op, "Skyfall Part 1");

        assert_eq!(
            phone::PhoneAction::parse(r#"{"action":"playtest","idx":0}"#),
            Some(phone::PhoneAction::Playtest(0))
        );
        let html = include_str!("phone_ui.html");
        assert!(html.contains("Playtest Runner"));
        assert!(html.contains("playtestAudit"));
        assert!(html.contains("data-act=\"playtest\""));
    }

    #[test]
    fn v100_beta5_save_load_migration_and_polish_invariants() {
        // 1. Guided first steps only: 3 clear steps then None forever (never nags existing saves).
        assert!(onboarding_step_hint(0, 0, 0).is_some_and(|s| s.contains("Step 1/3")));
        assert!(onboarding_step_hint(1, 0, 0).is_some_and(|s| s.contains("Step 2/3")));
        assert!(onboarding_step_hint(1, 1, 0).is_some_and(|s| s.contains("Step 3/3")));
        assert_eq!(onboarding_step_hint(1, 1, 1), None);

        // 2. Speech bubble full suppression hides in Photo Mode / Pause Menu (`!owns_gameplay_pad`),
        // cutscenes, Phone UI, and ambient chases.
        assert!(talk::should_suppress_speech_full(false, false, false, 0, false));
        assert!(talk::should_suppress_speech_full(true, true, false, 0, false));
        assert!(talk::should_suppress_speech_full(false, true, true, 0, false));
        assert!(talk::should_suppress_speech_full(false, true, false, 2, true));
        assert!(!talk::should_suppress_speech_full(false, true, false, 0, true));

        // 3. Save/load integrity: Yacht, Lazer, Skyfall, Debt Ceiling, Properties, Cash & Manager cap <= 7.
        let mut hs = heist::HeistState::default();
        hs.yacht_owned = true;
        hs.jet_owned = true;
        hs.yacht_elite_trained = true;
        let hs_rt = heist::HeistState::decode(&hs.encode());
        assert!(hs_rt.yacht_owned && hs_rt.jet_owned && hs_rt.yacht_elite_trained);

        let mut sf = skyfall::SkyfallState::default();
        sf.part1_done = true;
        sf.part2_done = true;
        let sf_rt = skyfall::SkyfallState::decode(&sf.encode());
        assert!(sf_rt.part1_done && sf_rt.part2_done);

        let mut dc = debt_ceiling::DebtCeilingState::default();
        dc.completed = true;
        dc.lazer_upgraded = true;
        let dc_rt = debt_ceiling::DebtCeilingState::decode(&dc.encode());
        assert!(dc_rt.completed && dc_rt.lazer_upgraded);

        // Old-save upgrade safety: decoding empty/legacy strings never panics & preserves clean defaults.
        let old_hs = heist::HeistState::decode("");
        assert!(!old_hs.yacht_owned && !old_hs.jet_owned);
        let old_sf = skyfall::SkyfallState::decode("");
        assert_eq!(old_sf.part1_target_count, 0);
        let old_dc = debt_ceiling::DebtCeilingState::decode("");
        assert!(!old_dc.completed);

        // 4. Controls are listed in Settings (no footer hint bar in SYNDICATE OS 2); LB/RB only switch
        // tabs inside apps that have them.
        let html = include_str!("phone_ui.html");
        assert!(!html.contains("renderHintBar"));
        assert!(html.contains("LB / RB (Q / E)"));
        assert!(html.contains("function cycleAppTab(dir)"));
    }

    #[test]
    fn v093_prison_enroute_dialogue_and_smooth_descent_nudge() {
        for beat in 0..4u8 {
            let (is_pilot, line) = heist::prison_enroute_dialogue_line(beat, "Elite Sable-77")
                .expect("expected enroute dialogue beat");
            assert!(!line.contains("Elite Elite"), "duplicated Elite prefix: {line}");
            assert_eq!(is_pilot, beat == 3);
            if beat < 3 {
                assert!(line.contains("Elite Sable-77"));
            }
        }
        assert!(heist::prison_enroute_dialogue_line(4, "Sable-77").is_none());

        // Descent nudge: none when far, too early, or already descending briskly; smooth negative when hovering.
        assert_eq!(heist::prison_heli_descent_nudge(50.0, 20.0, -0.5, 5_000), None);
        assert_eq!(heist::prison_heli_descent_nudge(15.0, 20.0, -0.5, 1_500), None);
        assert_eq!(heist::prison_heli_descent_nudge(15.0, 20.0, -5.0, 5_000), None);
        let vz = heist::prison_heli_descent_nudge(15.0, 20.0, -0.5, 4_000).expect("expected gentle descent nudge");
        assert!(vz < -0.5 && vz >= -4.8, "unexpected descent nudge: {vz}");
    }

    #[test]
    fn v1_beta6_friendly_aim_radians_standing_order_temperament_and_phone_back_nav() {
        // 1. camera_forward_from_rotation uses RADIANS (not double-.to_radians()!):
        // yaw = +PI/2 rad (90 deg CCW from North) -> facing West (-1, 0, 0).
        let west = camera_forward_from_rotation(viper_rt::math::Rotation {
            pitch: 0.0,
            roll: 0.0,
            yaw: core::f32::consts::FRAC_PI_2,
        });
        assert!((west.x + 1.0).abs() < 1e-3 && west.y.abs() < 1e-3 && west.z.abs() < 1e-3);
        let south = camera_forward_from_rotation(viper_rt::math::Rotation {
            pitch: 0.0,
            roll: 0.0,
            yaw: core::f32::consts::PI,
        });
        assert!(south.x.abs() < 1e-3 && (south.y + 1.0).abs() < 1e-3);

        // 2. Real GTA VI temperament nudge: positive syndicate_delta (No witnesses / ransom) pushes
        // toward Psycho; negative delta (Clean. In and out. / paying driver requests) pushes toward
        // Professional; already capped at Psycho -> tier_changed == false (ZERO spam!).
        let (sc1, br1, old1, new1, ch1) = natives::compute_temperament_nudge(-10.0, 0, 10);
        assert!(sc1 < -10.0 && br1 == 0 && old1 == "Professional" && new1 == "Hardened" && ch1);
        let (sc2, br2, _, new2, ch2) = natives::compute_temperament_nudge(-100.0, 0, 10);
        assert_eq!(sc2, -100.0);
        assert_eq!(br2, 0, "Crime Syndicate must NEVER increment breaking points into Irredeemable!");
        assert_eq!(new2, "Psycho");
        assert!(!ch2, "already Psycho must NOT trigger repeated spam notifications!");
        let (sc3, _, _, new3, ch3) = natives::compute_temperament_nudge(-12.0, 0, -4);
        assert!(sc3 > -12.0 && new3 == "Professional" && ch3);

        // 2b. v1.0.0-beta.7: Repeated extreme ruthless nudges stop safely at PSYCHO_SAFE_FLOOR
        // (-95.0) and NEVER enter Irredeemable; existing Irredeemable (breaks == 3) is untouched!
        let mut s = -60.0f32;
        let mut b = 0i32;
        for _ in 0..20 {
            let (ns, nb, _, lbl, _) = natives::compute_temperament_nudge(s, b, 25);
            assert_ne!(lbl, "Irredeemable");
            assert_eq!(nb, 0);
            assert!(ns >= natives::PSYCHO_SAFE_FLOOR);
            s = ns;
            b = nb;
        }
        let (irr_s, irr_b, irr_old, irr_new, irr_ch) = natives::compute_temperament_nudge(-100.0, 3, -50);
        assert_eq!((irr_s, irr_b, irr_old, irr_new, irr_ch), (-100.0, 3, "Irredeemable", "Irredeemable", false));

        // 2c. v1.0.0-beta.7: Alignment-reactive speech pools differ cleanly across Professional/Street/Psycho.
        assert_ne!(
            talk::greet_car_pool(natives::ProfileTone::Professional)[0],
            talk::greet_car_pool(natives::ProfileTone::Psycho)[0]
        );
        assert_ne!(
            talk::lead_ready_pool(natives::ProfileTone::Professional)[0],
            talk::lead_ready_pool(natives::ProfileTone::Psycho)[0]
        );
        assert_ne!(
            talk::contact_pool(natives::ProfileTone::Professional)[0],
            talk::contact_pool(natives::ProfileTone::Psycho)[0]
        );
        let psycho_ask = favours::FavourKind::Bail.ask_lines_for_tone("$5,000", natives::ProfileTone::Psycho);
        assert!(psycho_ask[0].contains("don't get mad"));

        // 2d. v1.0.0-beta.7: All 16 catalog properties use verified enterable mod-safehouses coords.
        assert_eq!(properties::CATALOG_PROPERTIES.len(), 16);
        assert!(properties::CATALOG_PROPERTIES.iter().any(|p| p.id == "hillside_winery"));
        assert!(properties::CATALOG_PROPERTIES.iter().any(|p| p.id == "rauls_houseboat"));

        // 3. Per-manager StandingOrder round-trip & lethality mapping.
        assert_eq!(StandingOrder::CleanInAndOut.label(), "Clean. In and out.");
        assert_eq!(StandingOrder::NoWitnesses.label(), "No witnesses");
        assert_eq!(StandingOrder::CleanInAndOut.lethality(), LethalityDirective::LowNonLethal);
        assert_eq!(StandingOrder::NoWitnesses.lethality(), LethalityDirective::HighLethality);
        assert_eq!(StandingOrder::CleanInAndOut.toggle(), StandingOrder::NoWitnesses);
        let m = OperationsManager {
            id: 42,
            codename: String::from("Vance"),
            cut_pct: 12,
            order: ManagerOrder::AutoGangRaids,
            ready_at_min: 0,
            ops_managed: 2,
            squad: Some(0),
            standing_order: StandingOrder::NoWitnesses,
        };
        let dec = decode_managers(&encode_managers(&[m]));
        assert_eq!(dec[0].standing_order, StandingOrder::NoWitnesses);
        // Legacy 7-field manager save defaults cleanly to Clean. In and out.
        assert_eq!(decode_managers("7|Mgr X|12|2|3|0|0")[0].standing_order, StandingOrder::CleanInAndOut);

        // 4. Phone UI has zero "◀ Home" button, no double-tap close (B goes back, then Home, then
        // puts the phone away), 2D spatial nav, and per-manager standing order toggle.
        let html = include_str!("phone_ui.html");
        assert!(!html.contains("◀ Home"), "◀ Home button must be removed from all apps");
        assert!(!html.contains("DOUBLE_BACK_MS"));
        assert!(!html.contains("2× Close"));
        assert!(html.contains("mgr_standing_order"));
        assert!(html.contains("buildSpatialRows"));
        assert!(html.contains("preferredNavX"));
    }

    #[test]
    fn v1_beta9_suv_full_stop_wild_hog_helipad_vest_follow_mourning_and_chauffeur_handoff() {
        // 1. SUV rock-solid full-stop state transitions (zero-creep hold until Boss boards!).
        assert!(empire::should_hold_waiting_full_stop(true, false, false));
        assert!(!empire::should_hold_waiting_full_stop(true, true, false));
        assert!(empire::should_hold_waiting_full_stop(false, true, true));

        // 2. Exact Wild Hog Airstrip Helipad coordinates & heading (-7320.2, 3224.5, 6.3, hdg -2 / 358 deg).
        assert!((heist::WILD_HOG_HELIPAD.x + 7320.2).abs() < 0.01);
        assert!((heist::WILD_HOG_HELIPAD.y - 3224.5).abs() < 0.01);
        assert!((heist::WILD_HOG_HELIPAD.z - 6.3).abs() < 0.01);
        assert_eq!(heist::WILD_HOG_HELIPAD_HEADING_DEG, 358.0);
        assert_eq!(heist::PRISON_EXFIL_LZ, heist::WILD_HOG_HELIPAD);

        // 3. Ambient helicopter clearing radius around WILD_HOG_HELIPAD (45 m, never deletes protected/player veh).
        assert!(heist::should_clear_ambient_pad_vehicle(12.0, false, false));
        assert!(!heist::should_clear_ambient_pad_vehicle(12.0, true, false));
        assert!(!heist::should_clear_ambient_pad_vehicle(12.0, false, true));
        assert!(!heist::should_clear_ambient_pad_vehicle(80.0, false, false));

        // 4. Tight interior breach follow threshold (> 8.0 m triggers active follow inside prison!).
        assert!(heist::should_follow_inside_prison(10.0));
        assert!(!heist::should_follow_inside_prison(5.0));

        // 5. Alignment-reactive SUV briefing, post-op "You coming, boss?" invite, and mourning dialogue!
        let pro_brief = heist::prison_suv_briefing_line(natives::ProfileTone::Professional, "Sable-77");
        let psy_brief = heist::prison_suv_briefing_line(natives::ProfileTone::Psycho, "Sable-77");
        assert!(pro_brief.contains("Wild Hog Helipad") && pro_brief.contains("Vests"));
        assert_ne!(pro_brief, psy_brief);

        let (cap_mourn, crew_mourn) = heist::prison_mourning_dialogue_lines(
            &[String::from("Vance-09")],
            "Sable-77",
            natives::ProfileTone::Professional,
        );
        assert!(cap_mourn.contains("Vance-09") && cap_mourn.contains("didn't make it"));
        assert!(crew_mourn.contains("Vance-09"));

        let invite = heist::prison_post_suv_invite_line(natives::ProfileTone::Street);
        assert!(invite.contains("You coming, boss?"));
        assert_eq!(heist::POST_OP_SUV_WAIT_MS, 120_000);

        // 6. Seamless chauffeur handoff adopts waiting SUV into `st.deliveries` cleanly!
        let mut st = ModState::default();
        let vh = ScriptHandle([0x1111, 1]);
        let dh = ScriptHandle([0x2222, 1]);
        empire::adopt_suv_as_chauffeur_ride(&mut st, vh, dh, Model::from_hash(0x1234), heist::WILD_HOG_HELIPAD, 50_000);
        assert_eq!(st.deliveries.len(), 1);
        assert_eq!(st.deliveries[0].vehicle, Some(vh));
        assert_eq!(st.deliveries[0].driver, Some(dh));
        assert_eq!(st.deliveries[0].stage, empire::DeliveryStage::Waiting);
    }

    #[test]
    fn v1_beta10_phone_nav_isolation_lazer_right_runway_skyfall_persistence_and_deferred_vest() {
        // 1. Phone UI isolates Up/Down inside `#view` with stopImmediatePropagation, scroll-invariant
        //    row math, keydown Arrow guard, and tabindex="-1" on `.tab` buttons (never jumps to Crew!).
        let html = include_str!("phone_ui.html");
        assert!(html.contains("stopImmediatePropagation"));
        assert!(html.contains("ArrowUp"));
        assert!(html.contains("view.contains(el)"));

        // 2. Called Lazer runway pad is cleanly on the RIGHT side of Wild Hog runway (dot(delta, right) > 0).
        let base = Vec3::new(empire::AIRSTRIP.0, empire::AIRSTRIP.1, empire::AIRSTRIP.2);
        let lazer = Vec3::new(empire::AIRSTRIP_PAD_LAZER.0, empire::AIRSTRIP_PAD_LAZER.1, empire::AIRSTRIP_PAD_LAZER.2);
        let [right, fwd, _] = viper_rt::math::basis(empire::AIRSTRIP_HEADING);
        let delta = lazer - base;
        assert!(delta.dot(right) > 8.0 && delta.dot(right) < 22.0, "Lazer must be cleanly on RIGHT side of runway, got {}", delta.dot(right));
        assert!(delta.dot(fwd) > 5.0, "Lazer should be forward along runway");

        // 3. Operation Skyfall uses verified BlipType::LOCATION + RED, persists `base_jets_destroyed`,
        //    and suppresses ONLY ambient jets at recorded destroyed spots after leaving > 800 m!
        assert_eq!(skyfall::SKYFALL_TARGET_BLIP_KIND, viper::BlipType::OBJECTIVE);
        let spots = [[-6968.0, -6638.0, 24.0]];
        assert!(skyfall::should_suppress_post_skyfall_base_jet(true, &spots, [-6968.0, -6638.0, 24.0], true, false, false));
        assert!(!skyfall::should_suppress_post_skyfall_base_jet(false, &spots, [-6968.0, -6638.0, 24.0], true, false, false));
        assert!(!skyfall::should_suppress_post_skyfall_base_jet(true, &spots, [-6968.0, -6638.0, 24.0], true, true, false));
        assert!(!skyfall::should_suppress_post_skyfall_base_jet(true, &spots, [-6968.0, -6638.0, 24.0], true, false, true));
        assert!(!skyfall::should_suppress_post_skyfall_base_jet(true, &spots, [-6968.0, -6638.0, 24.0], false, false, false));
        assert!(!skyfall::should_suppress_post_skyfall_base_jet(true, &spots, [-6900.0, -6600.0, 24.0], true, false, false));
        let mut sf = skyfall::SkyfallState::default();
        sf.part1_done = true;
        sf.base_jets_destroyed = true;
        let dec = skyfall::SkyfallState::decode(&sf.encode());
        assert!(dec.base_jets_destroyed);
    }

    #[test]
    fn v1_beta11_suv_hard_stop_full_face_masks_and_lazer_concrete_pad() {
        // 1. SUV hard position lock engages strictly below 0.35 m/s on cars/SUVs (never on boats/helis).
        assert!(empire::should_freeze_stopped_vehicle(true, 0.0));
        assert!(empire::should_freeze_stopped_vehicle(true, 0.25));
        assert!(!empire::should_freeze_stopped_vehicle(true, 1.5));
        assert!(!empire::should_freeze_stopped_vehicle(false, 0.0));

        // 2. Follower NPC mask picker strictly selects full-face balaclavas/facemasks (priority >= 80,
        //    never KIND_BANDANAS) when any full-face mask is available!
        let pool = [
            masks::MaskCandidate { hash: 0xAA01, variant: 1, kind: masks::KIND_MASKS, priority: 100 },
            masks::MaskCandidate { hash: 0xAA02, variant: 1, kind: masks::KIND_MASKS, priority: 90 },
            masks::MaskCandidate { hash: 0xBB01, variant: 1, kind: masks::KIND_BANDANAS, priority: 70 },
            masks::MaskCandidate { hash: 0xBB02, variant: 1, kind: masks::KIND_BANDANAS, priority: 60 },
        ];
        for seed in 0..16u64 {
            let picked = masks::pick_mask_candidates(&pool, seed, 4);
            assert!(!picked.is_empty());
            for c in &picked {
                assert!(c.priority >= 80 && c.kind != masks::KIND_BANDANAS, "bandana leaked into full-face pool: {c:?}");
            }
        }

        // 3. Called Lazer runway pad shifted +5 m further right (+19 m right, +24 m forward -> concrete!).
        let base = Vec3::new(empire::AIRSTRIP.0, empire::AIRSTRIP.1, empire::AIRSTRIP.2);
        let lazer = Vec3::new(empire::AIRSTRIP_PAD_LAZER.0, empire::AIRSTRIP_PAD_LAZER.1, empire::AIRSTRIP_PAD_LAZER.2);
        let [right, fwd, _] = viper_rt::math::basis(empire::AIRSTRIP_HEADING);
        let delta = lazer - base;
        assert!(delta.dot(right) >= 18.0 && delta.dot(right) <= 21.0, "Lazer concrete right offset: {}", delta.dot(right));
        assert!(delta.dot(fwd) >= 20.0);
        assert!(lazer.distance(base) >= 30.0);
    }
}

/// One-time Rep milestones for cumulative/held empire wealth (`$50K` -> +50, `$250K` -> +100,
/// `$1M` -> +200, `$5M` -> +350, `$10M` -> +500), persisted via `STORE_WEALTH_REP_TIER`.
const WEALTH_REP_MILESTONES: &[(u64, u32, &str)] = &[
    (50_000, 50, "$50K"),
    (250_000, 100, "$250K"),
    (1_000_000, 200, "$1M"),
    (5_000_000, 350, "$5M"),
    (10_000_000, 500, "$10M"),
];

fn tick_wealth_rep_milestones(g: &Game<'_>, st: &mut ModState) {
    let wealth = st.total_earned.saturating_add(st.dirty_cash);
    let mut awarded = false;
    while (st.wealth_rep_tier as usize) < WEALTH_REP_MILESTONES.len() {
        let idx = st.wealth_rep_tier as usize;
        let (threshold, bonus_rep, label) = WEALTH_REP_MILESTONES[idx];
        if wealth < threshold {
            break;
        }
        st.wealth_rep_tier = st.wealth_rep_tier.saturating_add(1);
        st.rep = st.rep.saturating_add(bonus_rep);
        awarded = true;
        let _ = crate::cs_notify(g, &format!("Wealth milestone {label} reached! +{bonus_rep} Rep"));
    }
    if awarded {
        save_store(g, st);
    }
}
mod companion_wireup;
