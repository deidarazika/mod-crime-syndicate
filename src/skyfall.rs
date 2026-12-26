//! v0.8.0: **Operation Skyfall** — Two-Part Blockbuster Late-Game Heist & Standing Jet Crew:
//!
//! - **Strict 4-Prerequisite Late-Game Gate**:
//!   1. Own the **P-996 LAZER** (`st.heist.jet_owned`)
//!   2. Have **The Soviet Connection** (`st.specialists.soviet_hired`, former MiG pilot)
//!   3. Have **The Hacker** (`st.specialists.hacker_hired`, C. Leek)
//!   4. Own the **Private Jet** in the Syndicate Garage (`empire::garage_owned(st.garage, 6)`)
//! - **Part 1 — Destroy the Base's Jets (Mile Zero Air Station)**:
//!   - Choose between **Train Your Soldiers in Jet Flight** (Viktor trains a permanent **Standing Jet
//!     Crew** that unlocks **Jet Diversion** forever and can be expanded anytime after!) or **Fly the
//!     P-996 LAZER Yourself** (cheaper, bigger cut, personal risk).
//!   - Tunable target count (`3`, `5`, `8`, or `All Base Jets`), live scanning of Mile Zero's native
//!     parked/scrambling fighters plus guaranteed red-blipped base targets, and **High-Stakes Lazer
//!     Ownership Rule** (losing the Lazer *during* Part 1 revokes `jet_owned` so you must redo the
//!     Military Jet Heist!).
//! - **Part 2 — "Senator Armstrong" Midair Private-Jet Kidnapping (Non-Delegatable)**:
//!   - Multi-day preps (VCIA clearance, cabin sticky-bomb rig & chutes, schedule/terabyte dossier)
//!     plus scoutable/pinnable **VCIA Apron** & **Parachute Drop Zone** (with verified defaults!).
//!   - Full live midair execution: Pilot Vega flies your Garage Private Jet (`Nimbus`) to VCIA while
//!     you & crew sit in the cabin -> Senator Armstrong boards thinking it's his chartered jet ->
//!     smooth climb to 420 m over Drop Zone -> midair confrontation referencing the flight recording
//!     & C. Leek's terabyte hard drive -> cabin sticky-bomb escalation & panic -> midair parachute
//!     bailout (Boss, crew, AND forced-chute Senator!) -> manual or timed backup midair jet
//!     detonation fireball -> safe guided parachute landing at Drop Zone -> Senator caves in and
//!     joins your **Skilled Associates** on clean-money payroll!

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::speech::{Mode, Priority};
use viper::{Blip, BlipType, Game, Model, Result, ScriptHandle, Seat, Vec3, Vehicle};
use viper_rt::engine;

use crate::chute;
use crate::empire::{self, paint};
use crate::flight_path::{
    self, FlightPhase, FlightRecording, RecorderProfile, SKYFALL_FLIGHT_PATH_FILE,
    SKYFALL_SOLDIER_PATH_FILE,
};
use crate::heist::{sin_cos, GAME_DAY_MIN, LAZER_MODELS};
use crate::natives;
use crate::specialists;
use crate::talk::{self, SpeakerRole};
use crate::{fmt_game_span, fmt_money, gang_model_hash, mix64, save_store, sqrt_f32, ModState, Soldier, SoldierStatus};

// -------------------------------------------------------------------------------------------------
// Constants, Coordinates & Verified Models
// -------------------------------------------------------------------------------------------------

pub(crate) const STORE_SKYFALL: &str = "syndicate.skyfall";

/// Bit 4 on `Soldier::elite_ops`: permanently marks a soldier as a Viktor-trained **Jet Crew** pilot
/// (enables permanent **Jet Diversion** + Part 1 airbase strikes + repeatable expansion!).
pub(crate) const ELITE_OP_JET_PILOT: u8 = 1 << 4;

/// Garage index 6 = Plane (`Nimbus` Private Jet / Mammatus / Dodo).
pub(crate) const GARAGE_PRIVATE_JET_IDX: usize = 6;

/// Verified Mile Zero Air Station (military base) coordinates (`encrypted-trainer` / `brainrot-scene`).
pub(crate) const MILE_ZERO_BASE: Vec3 = Vec3::new(-6954.1, -6655.7, 24.0);
pub(crate) const MILE_ZERO_ESCAPE_M: f32 = 650.0;
pub(crate) const MILE_ZERO_SCAN_RADIUS_M: f32 = 1_400.0;
/// v1.0.0-beta.12: Player must leave Mile Zero (> 800 m) after Skyfall before post-Skyfall
/// destroyed-spot suppression arms, so untouched jets NEVER despawn in front of the player!
pub(crate) const SKYFALL_SUPPRESSION_ARM_DIST_M: f32 = 800.0;
/// v1.0.0-beta.12: Match radius for suppressing ONLY ambient jets at previously destroyed spots.
pub(crate) const SKYFALL_DESTROYED_SPOT_MATCH_M: f32 = 12.0;
/// v1.0.0-beta.12: Deduplication radius when merging scanned Mile Zero Lazer spots.
pub(crate) const SKYFALL_SCAN_DEDUP_M: f32 = 8.0;
/// v1.0.0-beta.12: Maximum persisted scanned / destroyed Mile Zero Lazer spots (easily fits 22+ jets).
pub(crate) const MAX_SCANNED_BASE_LAZERS: usize = 48;

/// Verified default Vice City International Airport (VCIA) apron parking spot (customizable via Pin!).
pub(crate) const DEFAULT_VCIA_SPOT: (f32, f32, f32, f32) = (-2481.7, -702.6, 12.0, 1.57);
/// Verified default drop zone: **Wild Hog Airstrip** (`empire::AIRSTRIP`) so Jason, crew & Senator
/// Armstrong all parachute straight down onto Wild Hog for the final cutscene (customizable via Pin!).
pub(crate) const DEFAULT_DROP_ZONE: (f32, f32, f32) = empire::AIRSTRIP;

/// Private Jet models prioritized for Part 2 (cabin seats for Boss + 2 crew + Senator Armstrong!).
pub(crate) const PRIVATE_JET_MODELS: &[&str] = &["Nimbus", "Shamal", "Luxor", "Miljet", "Mammatus"];

/// Verified GTA VI 1.0.2.1 suited executive / VIP ped hashes for **Senator Armstrong** (tried in order
/// with runtime `GetModelHashFromString` probe + guaranteed verified suited fallback!).
pub(crate) const SENATOR_PED_FALLBACKS: [u64; 3] = [
    0xAADE_160E_72B2_19A9, // s_m_x_aa_driverprivate_00 (tailored suit)
    0x7220_3D01_DECD_2655, // s_m_x_aa_valet_00 (formal jacket)
    0xCE2C_08B1_3D84_309F, // cs_parole_officer (older formal male)
];
const SENATOR_PED_NAMES: &[&str] = &[
    "a_m_o_aa_business_formal_mixed_high_00",
    "a_m_m_aa_business_formal_mixed_high_00",
    "a_m_o_business_01",
    "a_m_m_business_01",
    "s_m_x_aa_driverprivate_00",
];

/// Costs & multi-day prep durations (in-game minutes; Hacker cuts prep times by 35%!).
pub(crate) const COST_JET_CREW_INIT: u32 = 220_000;
pub(crate) const DUR_JET_CREW_INIT_MIN: u64 = 2 * GAME_DAY_MIN; // 2 in-game days for initial 2 pilots
pub(crate) const COST_JET_CREW_EXTRA: u32 = 75_000;
pub(crate) const DUR_JET_CREW_EXTRA_MIN: u64 = GAME_DAY_MIN; // 1 in-game day per extra pilot

pub(crate) const COST_PART2_VCIA_CLEARANCE: u32 = 140_000;
pub(crate) const DUR_PART2_VCIA_CLEARANCE_MIN: u64 = GAME_DAY_MIN + 720; // 1.5 in-game days
pub(crate) const COST_PART2_EXPLOSIVES: u32 = 90_000;
pub(crate) const DUR_PART2_EXPLOSIVES_MIN: u64 = GAME_DAY_MIN; // 1 in-game day
pub(crate) const COST_PART2_SCHEDULE: u32 = 110_000;
pub(crate) const DUR_PART2_SCHEDULE_MIN: u64 = GAME_DAY_MIN + 720; // 1.5 in-game days

pub(crate) const SKYFALL_PART1_SOLO_BONUS: u32 = 450_000;
pub(crate) const SKYFALL_PART1_CREW_BONUS: u32 = 200_000;
pub(crate) const SKYFALL_PART2_REWARD_CASH: u32 = 3_000_000;
pub(crate) const SKYFALL_PART2_REWARD_REP: u32 = 1_500;

/// Military fighter / jet model name substrings recognized when scanning Mile Zero Air Station.
/// v0.9.4: Covers all native GTA VI military jets & warplanes parked or scrambling at Mile Zero.
const BASE_JET_SUBSTRINGS: &[&str] = &[
    "lazer", "p-996", "p996", "hydra", "besra", "raiju", "f-160", "f160", "strikeforce", "b-11",
    "pyro", "molotok", "rogue", "starling", "nokota", "alkonost", "tula", "titan", "cargoplane",
    "fighter", "jet", "miljet", "avenger",
];

/// Explosion types for midair sticky-bomb & fuel-tank jet destruction.
const EXPLOSION_STICKY_BOMB: u32 = 2;
const EXPLOSION_PLANE: u32 = 8;

// -------------------------------------------------------------------------------------------------
// Persisted Operation Skyfall State
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AirbaseRoute {
    #[default]
    Unset = 0,
    TrainJetCrew = 1,
    FlyYourself = 2,
    WingmanCoop = 3,
}

impl AirbaseRoute {
    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::TrainJetCrew,
            2 => Self::FlyYourself,
            3 => Self::WingmanCoop,
            _ => Self::Unset,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Unset => "Choose Route",
            Self::TrainJetCrew => "Send a Soldier",
            Self::FlyYourself => "Fly Lazer Yourself",
            Self::WingmanCoop => "Wingman Co-op",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SkyfallState {
    pub(crate) force_unlocked: bool,
    pub(crate) unlock_notified: bool,
    pub(crate) briefed: bool,
    pub(crate) part1_route: AirbaseRoute,
    /// Tunable Mile Zero target jet count: `3`, `5`, `8`, or `0` = All Base Jets (guaranteed >= 6).
    pub(crate) part1_target_count: u8,
    pub(crate) part1_done: bool,
    /// Permanent counter of Viktor-trained Jet Crew graduates (synced with `ELITE_OP_JET_PILOT`!).
    pub(crate) jet_crew_trained_count: u8,
    pub(crate) jet_crew_sorties: u8,
    /// Active Viktor MiG flight training: `(end_min, soldier_ids)`.
    pub(crate) jet_training_end_min: u64,
    pub(crate) jet_training_ids: Vec<u32>,
    /// Active Jet Crew timed Part 1 sortie: `end_min` (0 when none running).
    pub(crate) jet_sortie_end_min: u64,
    pub(crate) jet_sortie_pilot_ids: Vec<u32>,
    /// Part 2 multi-day preps.
    pub(crate) prep_clearance: bool,
    pub(crate) prep_explosives: bool,
    pub(crate) prep_schedule: bool,
    /// Active Part 2 timed prep: `(step 1..=3, end_min)`.
    pub(crate) active_prep_step: u8,
    pub(crate) active_prep_end_min: u64,
    /// Player-pinned VCIA apron spot `(x, y, z, heading_rad)` (`None` = verified default VCIA apron).
    pub(crate) vcia_spot: Option<(f32, f32, f32, f32)>,
    /// Player-pinned parachute drop zone `(x, y, z)` (`None` = verified default Vice Beach clearing).
    pub(crate) drop_zone: Option<(f32, f32, f32)>,
    pub(crate) part2_done: bool,
    /// Legacy flag from v1.0.0-beta.10/11 (preserved for backward-compat save loading; per-spot
    /// `destroyed_jet_spots` + `suppression_armed` now govern post-Skyfall persistence!).
    pub(crate) base_jets_destroyed: bool,
    /// v1.0.0-beta.12: Leave-radius arming gate — stays `false` when Skyfall finishes so ZERO jets
    /// despawn while the player is still at Mile Zero (`<= 800 m`), and arms once `> 800 m` away!
    pub(crate) suppression_armed: bool,
    /// v1.0.0-beta.12: Deduplicated `(x, y, z, heading)` coordinates of Mile Zero Lazers discovered
    /// via **Scan Base Lazers** (used to blip all known jets immediately on Skyfall launch!).
    pub(crate) scanned_base_lazers: Vec<[f32; 4]>,
    /// v1.0.0-beta.12: Exact `(x, y, z)` coordinates of ONLY the specific Mile Zero jets destroyed
    /// during Skyfall Part 1 (on future revisits after leaving > 800 m, ONLY these spots are suppressed!).
    pub(crate) destroyed_jet_spots: Vec<[f32; 3]>,
    pub(crate) cached_fighter_hashes: Vec<u64>,
}

impl Default for SkyfallState {
    fn default() -> Self {
        Self {
            force_unlocked: false,
            unlock_notified: false,
            briefed: false,
            part1_route: AirbaseRoute::Unset,
            part1_target_count: 0, // v1.0.0-beta.1: "All Base Jets" default!
            part1_done: false,
            jet_crew_trained_count: 0,
            jet_crew_sorties: 0,
            jet_training_end_min: 0,
            jet_training_ids: Vec::new(),
            jet_sortie_end_min: 0,
            jet_sortie_pilot_ids: Vec::new(),
            prep_clearance: false,
            prep_explosives: false,
            prep_schedule: false,
            active_prep_step: 0,
            active_prep_end_min: 0,
            vcia_spot: None,
            drop_zone: None,
            part2_done: false,
            base_jets_destroyed: false,
            suppression_armed: false,
            scanned_base_lazers: Vec::new(),
            destroyed_jet_spots: Vec::new(),
            cached_fighter_hashes: Vec::new(),
        }
    }
}

impl SkyfallState {
    pub(crate) fn effective_vcia_spot(&self) -> (Vec3, f32) {
        let (x, y, z, h) = self.vcia_spot.unwrap_or(DEFAULT_VCIA_SPOT);
        (Vec3::new(x, y, z), h)
    }

    pub(crate) fn effective_drop_zone(&self) -> Vec3 {
        let (x, y, z) = self.drop_zone.unwrap_or(DEFAULT_DROP_ZONE);
        Vec3::new(x, y, z)
    }

    pub(crate) fn effective_target_count(&self) -> usize {
        match self.part1_target_count {
            0 => 12, // Half of the 24 Mile Zero base spots by default!
            n => (n as usize).clamp(3, 12),
        }
    }

    pub(crate) fn target_count_label(&self) -> &'static str {
        match self.part1_target_count {
            3 => "3 Jets",
            5 => "5 Jets",
            8 => "8 Jets",
            12 => "12 Jets",
            _ => "All Base Jets (12)",
        }
    }

    pub(crate) fn cycle_target_count(&mut self) {
        self.part1_target_count = match self.part1_target_count {
            3 => 5,
            5 => 8,
            8 => 12,
            12 => 0,
            _ => 3,
        };
    }

    pub(crate) fn part2_preps_done(&self) -> usize {
        self.prep_clearance as usize + self.prep_explosives as usize + self.prep_schedule as usize
    }

    pub(crate) fn part2_preps_ready(&self) -> bool {
        self.prep_clearance && self.prep_explosives && self.prep_schedule
    }

    pub(crate) fn encode(&self) -> String {
        let mut flags: u32 = 0;
        if self.force_unlocked { flags |= 1 << 0; }
        if self.unlock_notified { flags |= 1 << 1; }
        if self.briefed { flags |= 1 << 2; }
        if self.part1_done { flags |= 1 << 3; }
        if self.prep_clearance { flags |= 1 << 4; }
        if self.prep_explosives { flags |= 1 << 5; }
        if self.prep_schedule { flags |= 1 << 6; }
        if self.part2_done { flags |= 1 << 7; }
        if self.base_jets_destroyed { flags |= 1 << 8; }
        if self.suppression_armed { flags |= 1 << 9; }
        let tids: Vec<String> = self.jet_training_ids.iter().map(|id| format!("{id}")).collect();
        let sids: Vec<String> = self.jet_sortie_pilot_ids.iter().map(|id| format!("{id}")).collect();
        let vcia_s = match self.vcia_spot {
            Some((x, y, z, h)) => format!("{:.1},{:.1},{:.1},{:.3}", x, y, z, h),
            None => String::new(),
        };
        let drop_s = match self.drop_zone {
            Some((x, y, z)) => format!("{:.1},{:.1},{:.1}", x, y, z),
            None => String::new(),
        };
        let scanned_s: Vec<String> = self
            .scanned_base_lazers
            .iter()
            .take(MAX_SCANNED_BASE_LAZERS)
            .map(|s| format!("{:.1},{:.1},{:.1},{:.3}", s[0], s[1], s[2], s[3]))
            .collect();
        let destroyed_s: Vec<String> = self
            .destroyed_jet_spots
            .iter()
            .take(MAX_SCANNED_BASE_LAZERS)
            .map(|s| format!("{:.1},{:.1},{:.1}", s[0], s[1], s[2]))
            .collect();
        format!(
            "{flags}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.part1_route as u8,
            self.part1_target_count,
            self.jet_crew_trained_count,
            self.jet_crew_sorties,
            self.jet_training_end_min,
            tids.join(","),
            self.jet_sortie_end_min,
            sids.join(","),
            self.active_prep_step,
            self.active_prep_end_min,
            vcia_s,
            drop_s,
            scanned_s.join(";"),
            destroyed_s.join(";"),
        )
    }

    pub(crate) fn decode(s: &str) -> Self {
        let mut out = Self::default();
        let parts: Vec<&str> = s.split('|').collect();
        if parts.is_empty() || parts[0].is_empty() {
            return out;
        }
        let flags = parts[0].parse::<u32>().unwrap_or(0);
        out.force_unlocked = flags & (1 << 0) != 0;
        out.unlock_notified = flags & (1 << 1) != 0;
        out.briefed = flags & (1 << 2) != 0;
        out.part1_done = flags & (1 << 3) != 0;
        out.prep_clearance = flags & (1 << 4) != 0;
        out.prep_explosives = flags & (1 << 5) != 0;
        out.prep_schedule = flags & (1 << 6) != 0;
        out.part2_done = flags & (1 << 7) != 0;
        // Backward-compat with beta.10/11 saves: read legacy bit 8 without wiping all 22 jets
        // (suppression only triggers on recorded `destroyed_jet_spots` after leaving > 800 m!).
        out.base_jets_destroyed = flags & (1 << 8) != 0;
        out.suppression_armed = flags & (1 << 9) != 0;
        if let Some(v) = parts.get(1).and_then(|x| x.parse::<u8>().ok()) {
            out.part1_route = AirbaseRoute::from_u8(v);
        }
        if let Some(v) = parts.get(2).and_then(|x| x.parse::<u8>().ok()) {
            out.part1_target_count = v;
        }
        if let Some(v) = parts.get(3).and_then(|x| x.parse::<u8>().ok()) {
            out.jet_crew_trained_count = v;
        }
        if let Some(v) = parts.get(4).and_then(|x| x.parse::<u8>().ok()) {
            out.jet_crew_sorties = v;
        }
        if let Some(v) = parts.get(5).and_then(|x| x.parse::<u64>().ok()) {
            out.jet_training_end_min = v;
        }
        if let Some(v) = parts.get(6) {
            out.jet_training_ids = v.split(',').filter_map(|x| x.parse::<u32>().ok()).collect();
        }
        if let Some(v) = parts.get(7).and_then(|x| x.parse::<u64>().ok()) {
            out.jet_sortie_end_min = v;
        }
        if let Some(v) = parts.get(8) {
            out.jet_sortie_pilot_ids = v.split(',').filter_map(|x| x.parse::<u32>().ok()).collect();
        }
        if let Some(v) = parts.get(9).and_then(|x| x.parse::<u8>().ok()) {
            out.active_prep_step = v;
        }
        if let Some(v) = parts.get(10).and_then(|x| x.parse::<u64>().ok()) {
            out.active_prep_end_min = v;
        }
        if let Some(v) = parts.get(11) {
            let nums: Vec<f32> = v.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
            if nums.len() == 4 {
                out.vcia_spot = Some((nums[0], nums[1], nums[2], nums[3]));
            }
        }
        if let Some(v) = parts.get(12) {
            let nums: Vec<f32> = v.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
            if nums.len() == 3 {
                out.drop_zone = Some((nums[0], nums[1], nums[2]));
            }
        }
        if let Some(v) = parts.get(13) {
            if !v.is_empty() {
                for entry in v.split(';').take(MAX_SCANNED_BASE_LAZERS) {
                    let nums: Vec<f32> = entry.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                    if nums.len() == 4 {
                        out.scanned_base_lazers.push([nums[0], nums[1], nums[2], nums[3]]);
                    }
                }
            }
        }
        if let Some(v) = parts.get(14) {
            if !v.is_empty() {
                for entry in v.split(';').take(MAX_SCANNED_BASE_LAZERS) {
                    let nums: Vec<f32> = entry.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                    if nums.len() == 3 {
                        out.destroyed_jet_spots.push([nums[0], nums[1], nums[2]]);
                    }
                }
            }
        }
        out
    }
}

// -------------------------------------------------------------------------------------------------
// Pure Prerequisite, Standing Jet Crew, Odds & High-Stakes Lazer Rules (Host Unit-Tested)
// -------------------------------------------------------------------------------------------------

/// Breakdown of the 4 strict late-game prerequisites for Operation Skyfall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SkyfallPrereqs {
    pub(crate) has_lazer: bool,
    pub(crate) has_soviet: bool,
    pub(crate) has_hacker: bool,
    pub(crate) has_private_jet: bool,
    pub(crate) force_unlocked: bool,
}

impl SkyfallPrereqs {
    pub(crate) fn all_met(self) -> bool {
        self.force_unlocked || (self.has_lazer && self.has_soviet && self.has_hacker && self.has_private_jet)
    }

    pub(crate) fn met_count(self) -> usize {
        self.has_lazer as usize
            + self.has_soviet as usize
            + self.has_hacker as usize
            + self.has_private_jet as usize
    }

    pub(crate) fn missing_summary(self) -> String {
        let mut miss = Vec::new();
        if !self.has_lazer { miss.push("Own P-996 LAZER"); }
        if !self.has_soviet { miss.push("Hire Soviet Connection (Viktor)"); }
        if !self.has_hacker { miss.push("Hire The Hacker (C. Leek)"); }
        if !self.has_private_jet { miss.push("Own Private Jet in Garage"); }
        if miss.is_empty() {
            String::from("All 4 prerequisites met!")
        } else {
            format!("Missing: {}", miss.join(", "))
        }
    }
}

pub(crate) fn evaluate_skyfall_prereqs(st: &ModState) -> SkyfallPrereqs {
    SkyfallPrereqs {
        has_lazer: st.heist.jet_owned,
        has_soviet: st.specialists.soviet_hired,
        has_hacker: st.specialists.hacker_hired,
        has_private_jet: empire::garage_owned(st.garage, GARAGE_PRIVATE_JET_IDX),
        force_unlocked: st.skyfall.force_unlocked,
    }
}

/// Counts live Jet-Trained soldiers (`ELITE_OP_JET_PILOT`) across the roster.
pub(crate) fn count_jet_pilots(soldiers: &[Soldier]) -> usize {
    soldiers.iter().filter(|s| s.elite_ops & ELITE_OP_JET_PILOT != 0).count()
}

/// True if the player has a permanent standing Jet Crew (unlocks **Jet Diversion** forever!).
pub(crate) fn has_jet_crew(st: &ModState) -> bool {
    count_jet_pilots(&st.soldiers) > 0 || st.skyfall.jet_crew_trained_count > 0
}

/// Pure success odds (%) for deploying Viktor's Jet Crew on Part 1 Airbase Strike:
/// Rookie pilots have genuine failure risk (55% for 1 rookie, 68% for 2 rookies) and scale up to
/// 90% as you train more pilots & log real combat sorties!
pub(crate) fn jet_crew_strike_odds(trained_pilots: usize, prior_sorties: u8, soviet_hired: bool) -> u32 {
    if trained_pilots == 0 {
        return 0;
    }
    let base: u32 = 42;
    let pilot_bonus = (trained_pilots.min(4) as u32) * 13; // 1 -> +13 (55%), 2 -> +26 (68%), 3 -> +39 (81%)
    let exp_bonus = (prior_sorties.min(3) as u32) * 7;
    let soviet_bonus = if soviet_hired { 5 } else { 0 };
    (base + pilot_bonus + exp_bonus + soviet_bonus).min(92)
}

/// High-Stakes Lazer Rule: losing the P-996 LAZER *during* Part 1 revokes `st.heist.jet_owned`
/// so you must redo the Military Jet Heist to get another! Outside Part 1, returns `false` (normal
/// Garage respawn behavior stays untouched).
pub(crate) fn apply_high_stakes_lazer_loss(st: &mut ModState, during_part1: bool) -> bool {
    if !during_part1 || !st.heist.jet_owned {
        return false;
    }
    st.heist.jet_owned = false;
    st.heist.jet_accepted = true;
    true
}

/// Pure check for whether a vehicle catalog name/label is a military fighter jet at Mile Zero.
pub(crate) fn is_base_fighter_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    BASE_JET_SUBSTRINGS.iter().any(|k| low.contains(k))
}

// -------------------------------------------------------------------------------------------------
// Live World Scenes: Part 1 (Airbase Strike) & Part 2 (Senator Armstrong Midair Kidnapping)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AirbaseStage {
    ApproachBase,
    DestroyJets,
    EscapeAirspace,
}

impl AirbaseStage {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::ApproachBase => "Fly to Mile Zero",
            Self::DestroyJets => "Destroy Base Jets",
            Self::EscapeAirspace => "Escape Airspace",
        }
    }
}

/// Part 1 airborne defender waves: 2 waves of 2 jets (4 total, max 2 chasing at a time).
pub(crate) const SKYFALL_SCRAMBLER_WAVES: usize = 2;
pub(crate) const SKYFALL_SCRAMBLERS_PER_WAVE: usize = 2;
/// Hard cap matching the 24 verified Mile Zero Lazer apron spots (prevents 32-jet pileups!).
pub(crate) const SKYFALL_MAX_BASE_POOL: usize = 24;
/// Flare countermeasure timings (ms).
pub(crate) const FLARE_COOLDOWN_MS: u64 = 4_000;
pub(crate) const FLARE_LOCKOFF_MS: u64 = 2_800;
/// Keyboard `G` (0x47, unassigned across src/) & bottom face button (Cross / XInput A = 0x1000).
const VK_FLARE_G: u8 = 0x47;
const PAD_BTN_SOUTH_CROSS: u16 = 0x1000;
/// "Ped Flare 01A" prop model hash (verified by maintainer).
const PED_FLARE_01A_HASH: u64 = 0xFD07_81DA_0FAD_960B;
/// Proximity-gated homing assist radius (m) for parked target jets in Part 1.
const PARKED_JET_HOMING_RADIUS_M: f32 = 150.0;
const PARKED_JET_HOMING_MIN_SPEED_MPS: f32 = 30.0;
const MISSILE_MIN_SPEED_MPS: f32 = 85.0;
const FLARE_DEFENSE_RADIUS_M: f32 = 180.0;
static FLARE_LAST_DROP_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static FLARE_LOCKOFF_UNTIL_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static PAD_LOG_LAST_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static OBJ_DIAG_LAST_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static MISSILE_BEEP_LAST_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static MISSILE_WARN_LAST_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static MISSILE_PREV_DIST_BITS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0x7F7F_FFFF);
static FLARE_PTFX_PROBED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static FLARE_FX_LEFT_ID: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static FLARE_FX_RIGHT_ID: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static FLARE_FX_STOP_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
const FLARE_CANDIDATE_PTFX: &[&str] = &[
    "proj_flare_fuse",
    "proj_flare_trail",
    "exp_grd_flare",
    "muz_flare",
    "proj_heist_flare_trail",
    "scr_exp_flare",
    "ent_amb_smoke_general",
    "exp_air_molotov",
    "ent_dst_spark_electric",
    "fire_wrecked_plane_cockpit",
    "veh_exhaust_jet",
];
const FLARE_OWN_JET_MIN_DIST_M: f32 = 12.0;
const MISSILE_MIN_REL_SPEED_MPS: f32 = 35.0;

fn stop_active_flare_effects(g: &Game<'_>) {
    for slot in [&FLARE_FX_LEFT_ID, &FLARE_FX_RIGHT_ID] {
        let id = slot.swap(0, core::sync::atomic::Ordering::Relaxed);
        if let Some(h) = viper::LoopedEffect::from_id(id) {
            if !g.stop_looped_effect(h) {
                let _ = g.remove_looped_effect(h);
            }
        }
    }
    FLARE_FX_STOP_MS.store(0, core::sync::atomic::Ordering::Relaxed);
}

fn find_and_log_flare_effect(g: &Game<'_>) -> Option<viper::ParticleEffect> {
    let probe_now = !FLARE_PTFX_PROBED.swap(true, core::sync::atomic::Ordering::Relaxed);
    if probe_now {
        let loaded = g.particle_effects();
        let sample: Vec<String> = loaded.iter().take(24).map(|e| format!("0x{:08X}", e.hash())).collect();
        viper::log!(
            "crime-syndicate skyfall: loaded particle_effects count={} sample=[{}]",
            loaded.len(),
            sample.join(",")
        );
    }
    for &name in FLARE_CANDIDATE_PTFX {
        let fx = viper::ParticleEffect::from_name(name);
        if g.is_particle_effect_loaded(fx) {
            if probe_now {
                viper::log!("crime-syndicate skyfall: flare candidate HIT '{name}' (0x{:08X})", fx.hash());
            }
            return Some(fx);
        }
    }
    None
}

/// Checks flare input (`G` on keyboard or bottom face button Cross/A on controller), breaks homing
/// lock-on for ~2.8 s via verified `set_vehicle_allow_homing_lockon`, spawns `"Ped Flare 01A"` if
/// loaded, drops a safe zero-damage decoy burst behind the jet, deflects incoming fast objects in
/// `g.objects_near` downward, and emits both a toast notification and subtitle.
///
/// Note: VIper particle helpers (`request_asset(Asset::particle_asset(..))`, `start_looped_effect_on`,
/// `stop_looped_effect`, `particle_effects`) are not referenced anywhere in `src/` yet, so they are
/// intentionally omitted here until their exact Rust signatures are confirmed against `viper_rt`.
fn tick_aircraft_flares(g: &Game<'_>, me: &viper::Player<'_>, sc: &AirbaseStrikeScene, now: u64) {
    let Ok(Some(jet)) = me.vehicle() else { return };
    // Strictly lock flares & missile warnings to Part 1 fighter jet (NEVER Part 2 private jet / Nimbus!).
    let is_active_lazer = jet.handle().ok().is_some_and(|jh| Some(jh) == sc.active_lazer);
    let is_fighter_model = jet.model().ok().is_some_and(|m| {
        let mh = m.hash();
        mh == (viper_rt::hash::joaat("lazer") as u64)
            || mh == (viper_rt::hash::joaat("hydra") as u64)
    });
    if !is_active_lazer && !is_fighter_model {
        return;
    }
    let lock_until = FLARE_LOCKOFF_UNTIL_MS.load(core::sync::atomic::Ordering::Relaxed);
    if lock_until > 0 && now >= lock_until {
        FLARE_LOCKOFF_UNTIL_MS.store(0, core::sync::atomic::Ordering::Relaxed);
        let _ = natives::set_vehicle_allow_homing_lockon(g, &jet, true);
    }
    let fx_stop = FLARE_FX_STOP_MS.load(core::sync::atomic::Ordering::Relaxed);
    if fx_stop > 0 && now >= fx_stop {
        stop_active_flare_effects(g);
    }

    let pad_bits: u16 = viper_rt::pad::read_game_pad(now).buttons
        | viper_rt::pad::read_game_devices().map_or(0, |p| p.buttons);
    if pad_bits != 0 {
        let last_log = PAD_LOG_LAST_MS.load(core::sync::atomic::Ordering::Relaxed);
        if now.saturating_sub(last_log) >= 600 {
            PAD_LOG_LAST_MS.store(now, core::sync::atomic::Ordering::Relaxed);
            viper::log!(
                "crime-syndicate skyfall: pad buttons=0x{pad_bits:04X} (flare mask=0x{PAD_BTN_SOUTH_CROSS:04X})"
            );
        }
    }

    // Scan `objects_near(180m)` for approaching fast objects (ignore own-jet parts `< 12 m` or `< 35 m/s` relative).
    if let Ok(jp) = jet.position() {
        let jet_vel = jet.velocity().unwrap_or(Vec3::ZERO);
        let objs = g.objects_near(jp, FLARE_DEFENSE_RADIUS_M);
        let mut max_spd = 0.0f32;
        let mut closest_dist = f32::MAX;
        for obj in &objs {
            if let (Ok(op), Ok(vel)) = (obj.position(), obj.velocity()) {
                let spd = vel.length();
                if spd > max_spd {
                    max_spd = spd;
                }
                if spd >= MISSILE_MIN_SPEED_MPS {
                    let to_jet = Vec3::new(jp.x - op.x, jp.y - op.y, jp.z - op.z);
                    let d = to_jet.length();
                    if d < FLARE_OWN_JET_MIN_DIST_M {
                        continue;
                    }
                    let rel_v = Vec3::new(vel.x - jet_vel.x, vel.y - jet_vel.y, vel.z - jet_vel.z);
                    if rel_v.length() < MISSILE_MIN_REL_SPEED_MPS {
                        continue;
                    }
                    let approaching = rel_v.x * to_jet.x + rel_v.y * to_jet.y + rel_v.z * to_jet.z;
                    if approaching > 0.0 && d < closest_dist {
                        closest_dist = d;
                    }
                }
            }
        }
        let prev_dist = f32::from_bits(MISSILE_PREV_DIST_BITS.load(core::sync::atomic::Ordering::Relaxed));
        MISSILE_PREV_DIST_BITS.store(closest_dist.to_bits(), core::sync::atomic::Ordering::Relaxed);
        let closing = closest_dist <= FLARE_DEFENSE_RADIUS_M && closest_dist + 0.5 < prev_dist;
        if closing {
            let t = ((closest_dist - 40.0) / (FLARE_DEFENSE_RADIUS_M - 40.0)).clamp(0.0, 1.0);
            let interval_ms = (120.0 + t * (550.0 - 120.0)) as u64;
            let last_beep = MISSILE_BEEP_LAST_MS.load(core::sync::atomic::Ordering::Relaxed);
            if now.saturating_sub(last_beep) >= interval_ms {
                MISSILE_BEEP_LAST_MS.store(now, core::sync::atomic::Ordering::Relaxed);
                let _ = viper::audio::play_frontend(g, "NAV_UP_DOWN", "HUD_FRONTEND_DEFAULT_SOUNDSET");
            }
            let last_warn = MISSILE_WARN_LAST_MS.load(core::sync::atomic::Ordering::Relaxed);
            if now.saturating_sub(last_warn) >= 3_500 {
                MISSILE_WARN_LAST_MS.store(now, core::sync::atomic::Ordering::Relaxed);
                let _ = crate::cs_subtitle(g, "MISSILE — press G / Cross for flares", 1_400);
            }
        }
        let last_diag = OBJ_DIAG_LAST_MS.load(core::sync::atomic::Ordering::Relaxed);
        if now.saturating_sub(last_diag) >= 1_000 {
            OBJ_DIAG_LAST_MS.store(now, core::sync::atomic::Ordering::Relaxed);
            viper::log!(
                "crime-syndicate skyfall: objects_near(180m) count={} max_spd={max_spd:.1} m/s",
                objs.len()
            );
        }
    }

    let key_g = viper_rt::keys::read_game_keyboard().vk_down(VK_FLARE_G);
    let pad_cross = (pad_bits & PAD_BTN_SOUTH_CROSS) != 0;
    if !key_g && !pad_cross {
        return;
    }
    let last_drop = FLARE_LAST_DROP_MS.load(core::sync::atomic::Ordering::Relaxed);
    if now.saturating_sub(last_drop) < FLARE_COOLDOWN_MS {
        return;
    }
    FLARE_LAST_DROP_MS.store(now, core::sync::atomic::Ordering::Relaxed);
    FLARE_LOCKOFF_UNTIL_MS.store(now.saturating_add(FLARE_LOCKOFF_MS), core::sync::atomic::Ordering::Relaxed);

    // 1. Break homing lock-on on the player's jet.
    let _ = natives::set_vehicle_allow_homing_lockon(g, &jet, false);

    // 1b. Attach bright orange-white VIper particle flare effects if any candidate effect is loaded.
    stop_active_flare_effects(g);
    if let Some(fx) = find_and_log_flare_effect(g) {
        let opts = viper::EffectOptions {
            rotation: Vec3::ZERO,
            scale: 1.8,
            colour: Some([1.0, 0.45, 0.08, 1.0]),
        };
        let left_off = Vec3::new(-2.4, -3.5, -0.4);
        let right_off = Vec3::new(2.4, -3.5, -0.4);
        let _ = g.play_particle_effect_on(fx, &jet, left_off, opts);
        let _ = g.play_particle_effect_on(fx, &jet, right_off, opts);
        if let Ok(hl) = g.start_looped_effect_on(fx, &jet, left_off, opts) {
            FLARE_FX_LEFT_ID.store(hl.id(), core::sync::atomic::Ordering::Relaxed);
        }
        if let Ok(hr) = g.start_looped_effect_on(fx, &jet, right_off, opts) {
            FLARE_FX_RIGHT_ID.store(hr.id(), core::sync::atomic::Ordering::Relaxed);
        }
        FLARE_FX_STOP_MS.store(now.saturating_add(FLARE_LOCKOFF_MS), core::sync::atomic::Ordering::Relaxed);
    }

    // 2. Drop `"Ped Flare 01A"` + zero-damage decoy burst far enough behind the jet.
    let mut deflected = 0usize;
    if let (Ok(jp), Ok(jh), Ok(mh)) = (jet.position(), jet.handle(), me.handle()) {
        let hdg = jet.heading().unwrap_or(0.0);
        let (s, c) = sin_cos(hdg);
        let rear_origin = Vec3::new(jp.x + s * 18.0, jp.y - c * 18.0, jp.z - 2.5);
        let rear_end = Vec3::new(jp.x + s * 32.0, jp.y - c * 32.0, jp.z - 14.0);
        let flare_m = Model::from_hash(PED_FLARE_01A_HASH);
        let _ = g.request_model(flare_m);
        if g.is_model_loaded(flare_m).unwrap_or(false) {
            let _ = g.spawn_object(flare_m, rear_origin, hdg);
        }
        let _ = natives::shoot_projectile(g, rear_origin, rear_end, 0, 0xA271_9263, mh, jh);
        // 3. Deflect fast-moving objects (`>= 30 m/s`) moving toward the player's jet downward (`-z`).
        for obj in g.objects_near(jp, FLARE_DEFENSE_RADIUS_M) {
            let (Ok(op), Ok(vel)) = (obj.position(), obj.velocity()) else { continue };
            let spd = vel.length();
            if spd < MISSILE_MIN_SPEED_MPS {
                continue;
            }
            let to_jet = Vec3::new(jp.x - op.x, jp.y - op.y, jp.z - op.z);
            let approaching = vel.x * to_jet.x + vel.y * to_jet.y + vel.z * to_jet.z;
            if approaching > 0.0 {
                let _ = obj.set_velocity(Vec3::new(vel.x * 0.4, vel.y * 0.4, -spd.max(60.0)));
                deflected += 1;
            }
        }
    }
    let _ = viper::audio::play_frontend(g, "NAV_UP_DOWN", "HUD_FRONTEND_DEFAULT_SOUNDSET");
    let msg = if deflected > 0 {
        format!("Flares deployed — lock-on jammed (2.8s), deflected {deflected}")
    } else {
        String::from("Flares deployed — lock-on jammed (2.8s)")
    };
    let _ = crate::cs_notify(g, &msg);
    let _ = crate::cs_subtitle(g, &msg, 1_800);
}

/// Proximity-gated homing assist strictly for alive **parked** Mile Zero target jets in Part 1:
/// only steers fast-moving objects (`>= 30 m/s`) that enter a tight `75.0 m` sphere around the
/// parked jet while heading roughly toward it (`dot > 0.0`). Never hijacks missiles aimed at
/// airborne scramblers or flying elsewhere!
/// Prepends a straight-ahead initial climb-out gate (`600 m` along runway heading at `+150 m`,
/// min `220 m` abs) and enforces a safe minimum altitude floor on all airborne non-landing gates.
fn enforce_safe_flight_waypoints(
    wps: &mut Vec<flight_path::FlightWaypoint>,
    takeoff_pos: Vec3,
    takeoff_hdg: f32,
) {
    let min_z = (takeoff_pos.z + 160.0).max(220.0);
    for wp in wps.iter_mut() {
        if !wp.on_ground && wp.phase_id != FlightPhase::LandingSequence.id() && wp.pos.z < min_z {
            wp.pos.z = min_z;
        }
    }
    let (ss, cc) = sin_cos(takeoff_hdg);
    let gate_pos = Vec3::new(
        takeoff_pos.x - ss * 600.0,
        takeoff_pos.y + cc * 600.0,
        (takeoff_pos.z + 150.0).max(220.0),
    );
    wps.insert(
        0,
        flight_path::FlightWaypoint {
            pos: gate_pos,
            speed: 58.0,
            on_ground: false,
            phase_id: FlightPhase::WideCirclePath.id(),
        },
    );
}


/// Wingman Co-op helper: spawns a friendly Viktor-trained Lazer alongside the player on takeoff,
/// calls radio beats (takeoff, inbound, splash, escape), fires missiles toward blipped Mile Zero
/// ground targets during attack passes, and peels away drawing defenders during `EscapeAirspace`.
fn tick_wingman_coop(
    g: &Game<'_>,
    sc: &mut AirbaseStrikeScene,
    me_pos: Vec3,
    now: u64,
) {
    if !sc.wingman_enabled {
        return;
    }
    if sc.wingman_veh.is_none() {
        if let Some(lm) = resolve_vehicle_model(g, LAZER_MODELS) {
            let _ = g.request_model(lm);
            if g.is_model_loaded(lm).unwrap_or(false) {
                let sp = me_pos + Vec3::new(38.0, 22.0, 45.0);
                if let Ok(wv) = g.spawn_vehicle(lm, sp, empire::AIRSTRIP_HEADING) {
                    let _ = wv.set_engine_on(true, true, false);
                    let _ = natives::set_vehicle_allow_homing_lockon(g, &wv, false);
                    if let Ok(wvh) = wv.handle() {
                        let _ = natives::set_entity_as_mission_entity(g, wvh);
                        let pm = pick_loaded_pilot_model(g);
                        if let Ok(wp) = g.spawn_ped(pm, sp, empire::AIRSTRIP_HEADING) {
                            crate::make_crew(g, &wp);
                            natives::keep_calm(g, &wp);
                            let _ = wp.put_in_vehicle(&wv, Seat::Driver);
                            sc.wingman_pilot = wp.handle().ok();
                        }
                        if let Ok(b) = g.add_blip(BlipType::LOCATION, sp) {
                            let _ = g.set_blip_style(b, BlipType::BLUE, true);
                            let _ = g.set_blip_name(b, "Wingman Lazer");
                            sc.wingman_blip = Some(b);
                        }
                        sc.wingman_veh = Some(wvh);
                        sc.wingman_chatter = 1;
                        let _ = crate::cs_subtitle(g, "Wingman: Wheels up right on your wing, boss!", 3_400);
                    }
                }
            }
        }
        return;
    }

    let Some(wv) = sc.wingman_veh.and_then(|h| g.vehicle_from_handle(h)) else { return };
    if !wv.is_alive() {
        if let Some(b) = sc.wingman_blip.take() {
            let _ = g.remove_blip(b);
        }
        return;
    }
    let Ok(wpos) = wv.position() else { return };
    let Some(pilot) = sc.wingman_pilot.and_then(|ph| g.ped_from_handle(ph)) else { return };

    if sc.stage == AirbaseStage::EscapeAirspace {
        if !sc.wingman_peel_off {
            sc.wingman_peel_off = true;
            let _ = crate::cs_subtitle(
                g,
                "Wingman: I'll draw their fighters off your tail — break free and lose your stars!",
                4_200,
            );
        }
        if now.saturating_sub(sc.wingman_last_ai_ms) >= 2_500 {
            sc.wingman_last_ai_ms = now;
            let away = Vec3::new(MILE_ZERO_BASE.x - 1_400.0, MILE_ZERO_BASE.y - 1_400.0, 320.0);
            let _ = natives::plane_mission_goto(g, &pilot, &wv, away, 82.0);
        }
        return;
    }

    if sc.stage == AirbaseStage::DestroyJets && sc.wingman_chatter < 2 {
        sc.wingman_chatter = 2;
        let _ = crate::cs_subtitle(g, "Wingman: Inbound on Mile Zero — lighting up the apron!", 3_400);
    }

    if now.saturating_sub(sc.wingman_last_ai_ms) >= 2_500 {
        sc.wingman_last_ai_ms = now;
        let orbit = if sc.stage == AirbaseStage::DestroyJets {
            Vec3::new(MILE_ZERO_BASE.x + 180.0, MILE_ZERO_BASE.y + 180.0, 210.0)
        } else {
            me_pos + Vec3::new(45.0, 45.0, 40.0)
        };
        let _ = natives::plane_mission_goto(g, &pilot, &wv, orbit, 72.0);
    }

    if sc.stage == AirbaseStage::DestroyJets
        && wpos.distance(MILE_ZERO_BASE) <= 900.0
        && now.saturating_sub(sc.wingman_last_shot_ms) >= 5_500
    {
        if let Some((_, tp)) = sc.target_last_pos.first().copied() {
            sc.wingman_last_shot_ms = now;
            let tgt = Vec3::new(tp[0], tp[1], tp[2] + 0.5);
            if let Ok(ph) = pilot.handle() {
                if let Ok(wvh) = wv.handle() {
                    let _ = natives::shoot_projectile(g, wpos, tgt, 200, 0xA271_9263, ph, wvh);
                }
            }
            if sc.wingman_chatter < 3 {
                sc.wingman_chatter = 3;
                let _ = crate::cs_subtitle(g, "Wingman: Fox two — target apron hit!", 3_000);
            }
        }
    }
}

fn tick_parked_jet_homing_assist(g: &Game<'_>, sc: &AirbaseStrikeScene) {
    for &(vh, _, _) in &sc.targets {
        let Some(v) = g.vehicle_from_handle(vh) else { continue };
        if !v.is_alive() {
            continue;
        }
        let Ok(vp) = v.position() else { continue };
        if v.velocity().map(|vl| vl.length()).unwrap_or(0.0) > 4.0 {
            continue;
        }
        for obj in g.objects_near(vp, PARKED_JET_HOMING_RADIUS_M) {
            let (Ok(op), Ok(vel)) = (obj.position(), obj.velocity()) else { continue };
            let spd = vel.length();
            if spd < PARKED_JET_HOMING_MIN_SPEED_MPS {
                continue;
            }
            let raw_dz = vp.z - op.z;
            // Bias downward pull (1.4x) when missile is above a parked jet so it doesn't skim ~5 m overhead!
            let adj_dz = if raw_dz < 0.0 { raw_dz * 1.4 } else { raw_dz };
            let to_jet = Vec3::new(vp.x - op.x, vp.y - op.y, adj_dz);
            let dist = to_jet.length();
            if dist < 1.0 || dist > PARKED_JET_HOMING_RADIUS_M {
                continue;
            }
            let approaching = vel.x * to_jet.x + vel.y * to_jet.y + vel.z * to_jet.z;
            if approaching <= 0.0 {
                continue;
            }
            // Strong smooth curve: blend velocity direction toward parked jet (0.55 lerp), preserving speed!
            let cur_nx = vel.x / spd;
            let cur_ny = vel.y / spd;
            let cur_nz = vel.z / spd;
            let tgt_nx = to_jet.x / dist;
            let tgt_ny = to_jet.y / dist;
            let tgt_nz = to_jet.z / dist;
            let blend = 0.55f32;
            let bx = cur_nx + (tgt_nx - cur_nx) * blend;
            let by = cur_ny + (tgt_ny - cur_ny) * blend;
            let bz = cur_nz + (tgt_nz - cur_nz) * blend;
            let blen = crate::sqrt_f32(bx * bx + by * by + bz * bz).max(0.001);
            let steer_spd = spd.max(70.0);
            let _ = obj.set_velocity(Vec3::new(
                bx / blen * steer_spd,
                by / blen * steer_spd,
                bz / blen * steer_spd,
            ));
        }
    }
}

/// Unobstructed runway-facing Mile Zero spots (indices #1, #17, #21, #23 — all facing ~-0.38 rad)
/// used strictly for scrambling defenders so jets climb out cleanly without clipping hangars.
pub(crate) const SCRAMBLER_RUNWAY_SPOTS: &[(f32, f32, f32, f32)] = &[
    (-7253.7, -6400.1, 4.0, -0.388),
    (-7307.8, -6432.8, 4.0, -0.356),
    (-7269.3, -6388.0, 4.0, -0.374),
    (-7271.0, -6441.7, 4.0, -0.374),
];

pub(crate) struct ScramblerJet {
    pub(crate) handle: ScriptHandle,
    pub(crate) pilot: Option<ScriptHandle>,
    pub(crate) blip: Option<Blip>,
    pub(crate) climb_gate: Vec3,
    pub(crate) climbing: bool,
    pub(crate) attack_started_ms: u64,
    pub(crate) break_until_ms: u64,
    pub(crate) break_gate: Vec3,
    pub(crate) last_ai_ms: u64,
}

pub(crate) struct AirbaseStrikeScene {
    pub(crate) stage: AirbaseStage,
    #[allow(dead_code)]
    pub(crate) started_ms: u64,
    pub(crate) target_count: usize,
    pub(crate) destroyed_count: usize,
    pub(crate) all_mode: bool,
    /// Player's active P-996 LAZER handle (monitored for the High-Stakes Lazer Loss Rule!).
    pub(crate) active_lazer: Option<ScriptHandle>,
    pub(crate) lazer_seen_alive: bool,
    /// Tracked native enemy base fighter handles + their individual red blips + spawned flag.
    pub(crate) targets: Vec<(ScriptHandle, Option<Blip>, bool)>,
    /// v1.0.0-beta.24: Stationary hostile military pilots seated inside parked Mile Zero target
    /// jets so GTA's native Lazer homing missiles acquire a crisp red lock-on box on every target!
    pub(crate) target_pilots: Vec<ScriptHandle>,
    /// v1.0.0-beta.12: Last known world position for each tracked target handle so we record the
    /// exact destroyed jet coordinate (`destroyed_jet_spots`) when blown up!
    pub(crate) target_last_pos: Vec<(ScriptHandle, [f32; 3])>,
    /// v1.0.0-beta.12: Immediate launch-time coordinate blips from `scanned_base_lazers` (or baked
    /// apron fallback). Each entry is `(coord, blip, bound_or_done)` and seamlessly hands off to
    /// the live vehicle-attached blip once the player streams into Mile Zero!
    pub(crate) spot_blips: Vec<([f32; 3], Option<Blip>, bool)>,
    /// v0.9.4: Native jet handles already counted as destroyed so they are never double-counted.
    pub(crate) counted_dead: Vec<ScriptHandle>,
    pub(crate) targets_seeded: bool,
    pub(crate) base_blip: Option<Blip>,
    pub(crate) escape_clear_since_ms: Option<u64>,
    pub(crate) empty_base_since_ms: Option<u64>,
    pub(crate) last_hud_ms: u64,
    pub(crate) scramblers: Vec<ScramblerJet>,
    pub(crate) scramblers_spawned: usize,
    pub(crate) wingman_enabled: bool,
    pub(crate) wingman_veh: Option<ScriptHandle>,
    pub(crate) wingman_pilot: Option<ScriptHandle>,
    pub(crate) wingman_blip: Option<Blip>,
    pub(crate) wingman_last_ai_ms: u64,
    pub(crate) wingman_last_shot_ms: u64,
    pub(crate) wingman_peel_off: bool,
    pub(crate) wingman_chatter: u8,
}

/// v0.9.2 [CRITICAL B2]: Pure target-jet destruction check — returns `true` ONLY when a tracked
/// jet is genuinely destroyed (`!alive` or `hp <= 0.0`), NEVER when it merely streams out far away!
pub(crate) fn is_skyfall_target_destroyed(
    present_in_world: bool,
    alive: bool,
    hp: f32,
    player_near_base: bool,
) -> bool {
    if present_in_world {
        !alive || hp <= 0.0
    } else {
        // Never count a jet that simply streamed out while far from Mile Zero!
        false && player_near_base
    }
}

/// v0.9.1: Crisp, non-buried objective counter for Operation Skyfall Part 1 target jets.
pub(crate) fn format_skyfall_target_hud(destroyed: usize, target_count: usize, tracked_alive: usize) -> String {
    let rem = target_count.saturating_sub(destroyed);
    if rem == 0 {
        format!("SKYFALL — All {target_count} Mile Zero Jets Destroyed! Escape airspace (> 650 m)!")
    } else {
        format!("SKYFALL — Targets Destroyed: {destroyed} / {target_count} ({rem} left, {tracked_alive} blipped)")
    }
}

/// v1.0.0-beta.24: Canonical LONG-RANGE blip kind + colour style for hostile Skyfall base & target
/// jets (`BlipType::OBJECTIVE` layered with `BlipType::ENEMY` + `BlipType::RED` — `BlipType::LOCATION`
/// was short-range and invisible from Wild Hog Airstrip when getting into your Lazer!).
pub(crate) const SKYFALL_TARGET_BLIP_KIND: BlipType = BlipType::OBJECTIVE;
pub(crate) const SKYFALL_TARGET_BLIP_STYLE: BlipType = BlipType::RED;

/// v1.0.0-beta.17: All **24 verified Mile Zero Base Lazer coordinates** scanned live in-game by
/// `deidarazika` (`telemetry-imports/skyfall_lazer_coords.txt`). Used immediately for launch-time
/// target blips (unless overridden by a newer user scan) and fallback apron spawns!
/// Open-sky Mile Zero apron/runway spots (12 total — excludes the tight hangar-interior cluster
/// around `-6760..-6790, -6443..-6552` that spawned jets inside hangars or on rooftops).
pub(crate) const MILE_ZERO_APRON_SPOTS: &[(f32, f32, f32, f32)] = &[
    (-7253.7, -6400.1, 4.0, -0.388), // #1
    (-6991.7, -6812.6, 4.5, -2.810), // #2
    (-6870.1, -6136.9, 4.0, 1.890),  // #3
    (-7011.1, -6818.8, 4.4, -2.809), // #9
    (-7188.8, -6870.7, 4.5, -1.252), // #10
    (-7307.8, -6432.8, 4.0, -0.356), // #17
    (-7290.8, -6439.6, 4.0, -0.404), // #18
    (-6927.0, -6015.0, 4.0, -2.825), // #20
    (-7269.3, -6388.0, 4.0, -0.374), // #21
    (-6897.8, -6051.8, 4.0, 1.896),  // #22
    (-7271.0, -6441.7, 4.0, -0.374), // #23
];

/// v1.0.0-beta.12: Deduplicate & merge newly discovered Mile Zero Lazer coordinates `(x, y, z, hdg)`
/// into `existing` (8 m dedup radius, up to `MAX_SCANNED_BASE_LAZERS` = 48). Returns count added.
pub(crate) fn merge_scanned_base_lazers(existing: &mut Vec<[f32; 4]>, discovered: &[[f32; 4]]) -> usize {
    let r2 = SKYFALL_SCAN_DEDUP_M * SKYFALL_SCAN_DEDUP_M;
    let mut added = 0usize;
    for &spot in discovered {
        if existing.len() >= MAX_SCANNED_BASE_LAZERS {
            break;
        }
        let dup = existing.iter().any(|e| {
            let dx = e[0] - spot[0];
            let dy = e[1] - spot[1];
            let dz = e[2] - spot[2];
            (dx * dx + dy * dy + dz * dz) <= r2
        });
        if !dup {
            existing.push(spot);
            added += 1;
        }
    }
    added
}

/// v1.0.0-beta.12: Record the exact world position of a destroyed Mile Zero jet (deduplicated
/// within 8 m, capped at 48) so ONLY the specific jets blown up are suppressed on future revisits!
pub(crate) fn record_destroyed_jet_spot(spots: &mut Vec<[f32; 3]>, pos: [f32; 3]) -> bool {
    if spots.len() >= MAX_SCANNED_BASE_LAZERS {
        return false;
    }
    let r2 = SKYFALL_SCAN_DEDUP_M * SKYFALL_SCAN_DEDUP_M;
    let dup = spots.iter().any(|e| {
        let dx = e[0] - pos[0];
        let dy = e[1] - pos[1];
        let dz = e[2] - pos[2];
        (dx * dx + dy * dy + dz * dz) <= r2
    });
    if dup {
        return false;
    }
    spots.push(pos);
    true
}

/// v1.0.0-beta.12: Coordinates to blip immediately on Operation Skyfall Part 1 launch — uses all
/// saved `scanned_base_lazers` if scanned, otherwise falls back to baked `MILE_ZERO_APRON_SPOTS`.
pub(crate) fn launch_blip_spots(scanned: &[[f32; 4]]) -> Vec<[f32; 3]> {
    if !scanned.is_empty() {
        scanned.iter().map(|s| [s[0], s[1], s[2]]).collect()
    } else {
        MILE_ZERO_APRON_SPOTS.iter().map(|&(x, y, z, _)| [x, y, z]).collect()
    }
}

/// v1.0.0-beta.12: Formats `scanned_base_lazers` as a clean pasteable `skyfall_lazer_coords.txt`
/// file ready to share or bake into `MILE_ZERO_APRON_SPOTS`!
pub(crate) fn format_scanned_lazers_export(spots: &[[f32; 4]]) -> String {
    let mut out = String::from("# Crime Syndicate — Mile Zero Scanned Base Lazers\n");
    out.push_str(&format!("# Total saved: {}\n", spots.len()));
    out.push_str("# Pasteable Rust array tuples: (x, y, z, heading_rad)\n");
    for (i, s) in spots.iter().enumerate() {
        out.push_str(&format!(
            "    ({:.1}, {:.1}, {:.1}, {:.3}), // #{}\n",
            s[0],
            s[1],
            s[2],
            s[3],
            i + 1
        ));
    }
    out
}

/// v1.0.0-beta.12: Leave-radius arming gate — returns `true` (newly armed!) ONLY once the player
/// moves strictly beyond `SKYFALL_SUPPRESSION_ARM_DIST_M` (800 m) from Mile Zero after destroying
/// jets, guaranteeing ZERO jets ever despawn in front of the player right when Skyfall ends!
pub(crate) fn update_suppression_arming(
    armed: &mut bool,
    has_destroyed_spots: bool,
    player_dist_from_base_m: f32,
) -> bool {
    if has_destroyed_spots && !*armed && player_dist_from_base_m > SKYFALL_SUPPRESSION_ARM_DIST_M {
        *armed = true;
        true
    } else {
        false
    }
}

/// v1.0.0-beta.12: Pure predicate deciding whether an ambient parked fighter jet at Mile Zero
/// should be suppressed on future revisits after Skyfall.
/// STRICTLY requires:
/// - `suppression_armed == true` (player left > 800 m after Skyfall!)
/// - jet is within `SKYFALL_DESTROYED_SPOT_MATCH_M` (12 m) of an exact coordinate in `destroyed_spots`
/// - jet is an unoccupied ambient fighter (NEVER player's own vehicle or owned Syndicate Lazer!).
pub(crate) fn should_suppress_post_skyfall_base_jet(
    suppression_armed: bool,
    destroyed_spots: &[[f32; 3]],
    jet_pos: [f32; 3],
    is_fighter: bool,
    is_occupied: bool,
    is_player_or_owned: bool,
) -> bool {
    if !suppression_armed || !is_fighter || is_occupied || is_player_or_owned || destroyed_spots.is_empty() {
        return false;
    }
    let r2 = SKYFALL_DESTROYED_SPOT_MATCH_M * SKYFALL_DESTROYED_SPOT_MATCH_M;
    destroyed_spots.iter().any(|s| {
        let dx = jet_pos[0] - s[0];
        let dy = jet_pos[1] - s[1];
        let dz = jet_pos[2] - s[2];
        (dx * dx + dy * dy + dz * dz) <= r2
    })
}

fn attach_coord_jet_blip(g: &Game<'_>, pos: [f32; 3], label: &str) -> Option<Blip> {
    // v1.0.0-beta.25 ROOT-CAUSE FIX: NEVER layer `BlipType::ENEMY` on top of `BlipType::OBJECTIVE`
    // + `BlipType::RED` (that conflicted/hid the red blip icon in GTA VI 1.0.2.1!). Match the
    // exact verified GTA VI pattern from `collectibles-highlighter` & `heist.rs`: `OBJECTIVE` + `RED`!
    let bl = g
        .add_blip(SKYFALL_TARGET_BLIP_KIND, Vec3::new(pos[0], pos[1], pos[2]))
        .ok()?;
    let _ = g.set_blip_style(bl, SKYFALL_TARGET_BLIP_STYLE, true);
    let _ = g.set_blip_name(bl, label);
    Some(bl)
}

/// v1.0.0-beta.25: Attaches a guaranteed visible long-range red blip to a target jet using
/// `BlipType::OBJECTIVE` + `BlipType::RED` (NO conflicting `BlipType::ENEMY` layer!).
fn attach_hostile_jet_blip(g: &Game<'_>, v: &Vehicle<'_>, label: &str) -> Option<Blip> {
    let bl = g
        .add_blip_on_vehicle(SKYFALL_TARGET_BLIP_KIND, v)
        .or_else(|_| {
            let pos = v.position()?;
            g.add_blip(SKYFALL_TARGET_BLIP_KIND, pos)
        })
        .ok()?;
    let _ = g.set_blip_style(bl, SKYFALL_TARGET_BLIP_STYLE, true);
    let _ = g.set_blip_name(bl, label);
    Some(bl)
}

/// Pure proximity check used to avoid overlapping fallback target spawns and match static blips.
pub(crate) fn is_spot_near_any(spot: [f32; 3], coords: &[[f32; 3]], radius_m: f32) -> bool {
    let r2 = radius_m * radius_m;
    coords.iter().any(|c| {
        let dx = spot[0] - c[0];
        let dy = spot[1] - c[1];
        let dz = spot[2] - c[2];
        (dx * dx + dy * dy + dz * dz) <= r2
    })
}

fn handoff_spot_blips(g: &Game<'_>, sc: &mut AirbaseStrikeScene, pos: [f32; 3]) {
    for (sp, sblip, bound) in &mut sc.spot_blips {
        if !*bound {
            let dx = sp[0] - pos[0];
            let dy = sp[1] - pos[1];
            let dz = sp[2] - pos[2];
            if (dx * dx + dy * dy + dz * dz) <= 14.0 * 14.0 {
                *bound = true;
                if let Some(sb) = sblip.take() {
                    let _ = g.remove_blip(sb);
                }
            }
        }
    }
}

/// Ensures every Part 1 target jet (native OR fallback-spawned) is homing-lockable, marked as a
/// mission entity, and seated with a stationary hostile `ARMY` pilot (`Hate` vs `PLAYER`) when
/// within 750 m so missiles acquire lock-on reliably and jets never taxi away.
fn ensure_hostile_target_pilot(
    g: &Game<'_>,
    sc: &mut AirbaseStrikeScene,
    v: &Vehicle<'_>,
    vh: ScriptHandle,
    vp: Vec3,
    me_pos: Vec3,
) {
    let _ = natives::set_vehicle_allow_homing_lockon(g, v, true);
    let _ = natives::set_entity_as_mission_entity(g, vh);
    if v.driver().ok().flatten().is_none() && vp.distance(me_pos) <= 750.0 {
        let army_grp = viper::RelationshipGroup::from_hash(viper_rt::hash::joaat("ARMY"));
        let _ = g.set_relationship_both(army_grp, viper::RelationshipGroup::PLAYER, viper::Relationship::Hate);
        let pm = pick_loaded_pilot_model(g);
        let _ = g.request_model(pm);
        if let Ok(hp_ped) = g.spawn_ped(pm, vp + Vec3::new(0.0, 0.0, 1.5), 0.0) {
            let _ = hp_ped.set_relationship_group(army_grp);
            natives::keep_calm(g, &hp_ped);
            let _ = v.set_engine_on(false, true, true);
            let _ = natives::set_vehicle_handbrake(g, v, true);
            let _ = hp_ped.put_in_vehicle(v, Seat::Driver);
            let _ = natives::set_vehicle_doors_locked(g, v, 4);
            let _ = natives::freeze_entity(g, vh, true);
            if let Ok(ph) = hp_ped.handle() {
                sc.target_pilots.push(ph);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KidnapStage {
    /// Spawn Private Jet (`Nimbus`) with Vega + 2 crew; Boss boards cabin -> fly to VCIA apron.
    BoardAndFlyToVcia,
    /// Parked at VCIA with clearance; Senator Armstrong walks over thinking it's his jet & boards!
    VciaSenatorBoarding,
    /// Smooth climb from VCIA to 420 m AGL directly toward the chosen Drop Zone.
    ClimbToDropZone,
    /// Multi-line midair confrontation (flight recording + C. Leek's terabyte hard drive of dirt!).
    MidairPitch,
    /// Cabin sticky bomb armed with audible/visual beeps; Senator panics -> crew pushes Senator out
    /// with forced chute & bails; Boss can manually detonate jet midair (or 16 s backup timer!).
    StickyBombAndBailout,
    /// Parachute descent to Drop Zone -> Senator lands alive & terrified -> caves in & joins payroll!
    ParachuteAndSurrender,
}

impl KidnapStage {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::BoardAndFlyToVcia => "Board Jet -> VCIA",
            Self::VciaSenatorBoarding => "VCIA Boarding",
            Self::ClimbToDropZone => "Climb to Drop Zone",
            Self::MidairPitch => "Midair Confrontation",
            Self::StickyBombAndBailout => "Sticky Bomb & Bailout",
            Self::ParachuteAndSurrender => "Parachute & Surrender",
        }
    }
}

pub(crate) struct KidnapJetScene {
    pub(crate) stage: KidnapStage,
    pub(crate) stage_ms: u64,
    pub(crate) jet_model: Model,
    pub(crate) jet: Option<ScriptHandle>,
    pub(crate) jet_spawned_ms: u64,
    pub(crate) jet_settled: bool,
    pub(crate) pilot: Option<ScriptHandle>,
    pub(crate) crew: Vec<ScriptHandle>,
    pub(crate) senator: Option<ScriptHandle>,
    pub(crate) senator_boarded: bool,
    /// v1.0.0-beta.29: Real live Senator Armstrong black executive escort SUV + chauffeur arrival!
    pub(crate) senator_car: Option<ScriptHandle>,
    pub(crate) senator_driver: Option<ScriptHandle>,
    pub(crate) senator_car_blip: Option<Blip>,
    pub(crate) senator_car_arrived: bool,
    pub(crate) senator_car_arrived_ms: u64,
    pub(crate) senator_exited_car: bool,
    pub(crate) senator_seated_ms: u64,
    pub(crate) senator_car_order_ms: u64,
    pub(crate) vcia_pos: Vec3,
    pub(crate) vcia_hdg: f32,
    pub(crate) drop_zone: Vec3,
    pub(crate) pitch_step: u8,
    pub(crate) bomb_armed_ms: u64,
    pub(crate) last_beep_ms: u64,
    pub(crate) bailout_pushed: bool,
    pub(crate) bailout_pushed_ms: u64,
    pub(crate) jet_detonated: bool,
    pub(crate) boss_bailed: bool,
    pub(crate) senator_chute_deployed: bool,
    pub(crate) senator_landed: bool,
    pub(crate) player_chute_given: bool,
    pub(crate) outside_cam_enabled: bool,
    pub(crate) blip: Option<Blip>,
    pub(crate) senator_blip: Option<Blip>,
    pub(crate) drop_blip: Option<Blip>,
    /// v1.0.0-beta.13: Auto-loaded player-recorded flight telemetry (`skyfall_flight_path.txt`)
    /// + every-frame (`g.every(0)`) zero-jitter Hybrid Flight AI & Live ATC Go-Around state!
    pub(crate) recorded_path: Option<FlightRecording>,
    pub(crate) last_frame_ms: u64,
    pub(crate) playback_t_ms: f32,
    pub(crate) playback_stage: KidnapStage,
    pub(crate) leg1_finished: bool,
    pub(crate) leg2_finished: bool,
    pub(crate) roll_speed: f32,
    pub(crate) go_around_active: bool,
    pub(crate) go_around_until_ms: u64,
    pub(crate) last_atc_callout_ms: u64,
    pub(crate) offscreen_atc_done: bool,
    /// v1.0.0-beta.19: Last applied landing gear state (`1` = retracted, `2` = deployed, `0` = unset).
    pub(crate) gear_state: i32,
    /// v1.0.0-beta.20: Latched `0.0..=1.0` progress along `wide_circle_range()` so the parachute
    /// jump NEVER triggers early mid-circle and waits until the jet sweeps right over Wild Hog!
    pub(crate) wide_circle_progress: f32,
    /// v1.0.0-beta.20: One-shot radio callout while flying the wide circle back toward Wild Hog.
    pub(crate) wide_circle_callout_done: bool,
    /// v1.0.0-beta.22: Optional Syndicate Pickup SUV dispatched to drive Jason straight to Wild Hog
    /// Airstrip whenever Part 2 is launched away from the airstrip (> 220 m & on solid ground)!
    pub(crate) pickup_suv: Option<ScriptHandle>,
    pub(crate) pickup_driver: Option<ScriptHandle>,
    pub(crate) pickup_blip: Option<Blip>,
    pub(crate) pickup_suv_model: Model,
    pub(crate) pickup_dispatched: bool,
    pub(crate) pickup_spawned_ms: u64,
    pub(crate) pickup_settled: bool,
    pub(crate) pickup_waiting: bool,
    pub(crate) pickup_boarded: bool,
    pub(crate) pickup_arrived_wild_hog: bool,
    pub(crate) pickup_enroute_order_ms: u64,
    /// v1.0.0-beta.25: Closed-loop sequential invisible waypoints extracted from `recorded_path`
    /// (`deidarazika`'s exact flight data!) + native `TASK_PLANE_MISSION` order throttle + VCIA clearance!
    pub(crate) leg1_wps: Vec<flight_path::FlightWaypoint>,
    pub(crate) leg2_wps: Vec<flight_path::FlightWaypoint>,
    pub(crate) circle_wps: Vec<flight_path::FlightWaypoint>,
    pub(crate) wp_idx: usize,
    pub(crate) last_ai_wp_ms: u64,
    pub(crate) vcia_clearance_active: bool,
    /// v1.0.0-beta.26: `true` when GTA VI accepted native `TASK_PLANE_MISSION` so we NEVER fight
    /// RAGE's native plane AI with per-frame `jet.set_velocity(...)` overrides!
    pub(crate) native_plane_ai_ok: bool,
    /// Cabin attach & cinematic bailout state.
    pub(crate) cabin_attached: bool,
    pub(crate) player_detached_for_bombs: bool,
    pub(crate) bailout_door_opened: bool,
    pub(crate) bailout_cam_active: bool,
    pub(crate) last_level_ai_ms: u64,
}

/// Non-overlapping local offsets inside the private jet cabin (player, crew 1, crew 2, Senator).
pub(crate) const CABIN_OFFSETS: [Vec3; 4] = [
    Vec3::new(-0.45, -0.35, 0.20),
    Vec3::new(0.45, -0.35, 0.20),
    Vec3::new(-0.45, -1.55, 0.20),
    Vec3::new(0.45, -1.55, 0.20),
];
/// Door/cockpit exit offset used when moving everyone out during the cinematic bailout.
pub(crate) const JET_DOOR_EXIT_OFFSET: Vec3 = Vec3::new(-1.35, 1.40, -0.15);
/// Westward heading facing the ocean (`-X` direction: sin(FRAC_PI_2) = 1.0 -> (-1, 0)).
pub(crate) const WILD_HOG_WEST_HDG: f32 = core::f32::consts::FRAC_PI_2;
pub(crate) const WILD_HOG_OVERHEAD_ALT: f32 = 700.0;

fn local_offset_to_world(origin: Vec3, heading: f32, off: Vec3) -> Vec3 {
    let (s, c) = sin_cos(heading);
    Vec3::new(
        origin.x + off.x * c - off.y * s,
        origin.y + off.x * s + off.y * c,
        origin.z + off.z,
    )
}

/// v1.0.0-beta.25: Validated road-node spawner for the Skyfall Part 2 Pickup SUV — probes 8 compass
/// directions × 2 radii, rejects any node in water (`z <= water_z + 0.8`) or midair, and prefers
/// road lanes pointing TOWARD the player so the SUV never spawns in water or drives against traffic!
fn find_safe_road_spawn_toward_player(g: &Game<'_>, me_pos: Vec3, me_hdg: f32) -> (Vec3, f32) {
    let mut best: Option<(f32, Vec3, f32)> = None;
    let angles = [0.0f32, 1.57, -1.57, 3.14, 0.78, -0.78, 2.35, -2.35];
    for &dist in &[35.0f32, 65.0] {
        for &a in &angles {
            let (s, c) = sin_cos(me_hdg + a);
            let probe = Vec3::new(me_pos.x - s * dist, me_pos.y + c * dist, me_pos.z);
            if let Some((np, nhdg)) = natives::road_node_near(g, probe) {
                let d = np.distance(me_pos);
                if !(18.0..=110.0).contains(&d) || !natives::on_road(g, np).unwrap_or(true) {
                    continue;
                }
                // Reject any road node submerged in or skimming water!
                if g.water_height(Vec3::new(np.x, np.y, np.z + 2.0))
                    .ok()
                    .flatten()
                    .is_some_and(|wz| np.z <= wz + 0.8)
                {
                    continue;
                }
                // Prefer lanes whose heading points TOWARD Jason (so SUV arrives WITH traffic flow!).
                let (ns, nc) = sin_cos(nhdg);
                let to_me_x = me_pos.x - np.x;
                let to_me_y = me_pos.y - np.y;
                let to_len = sqrt_f32(to_me_x * to_me_x + to_me_y * to_me_y).max(1.0);
                let toward_dot = ((-ns) * to_me_x + nc * to_me_y) / to_len;
                let score = (d - 40.0).abs() - toward_dot * 28.0;
                if best.is_none_or(|(bs, _, _)| score < bs) {
                    best = Some((score, Vec3::new(np.x, np.y, np.z + 0.5), nhdg));
                }
            }
        }
    }
    if let Some((_, p, h)) = best {
        return (p, h);
    }
    if let Some((np, nh)) = natives::road_node_near(g, me_pos) {
        return (Vec3::new(np.x, np.y, np.z + 0.5), nh);
    }
    let gz = crate::resolve_ground_z(g, me_pos.x + 25.0, me_pos.y + 15.0, me_pos.z + 8.0);
    let p = Vec3::new(me_pos.x + 25.0, me_pos.y + 15.0, gz + 0.5);
    (p, crate::heading_toward(p, me_pos))
}

/// v1.0.0-beta.22: Pure helper — should Skyfall Part 2 dispatch a Syndicate Pickup SUV to drive
/// Jason to Wild Hog Airstrip? True when launching > 220 m from Wild Hog on/near solid ground!
pub(crate) fn should_dispatch_part2_pickup_suv(dist_to_wild_hog_m: f32, player_agl_m: f32) -> bool {
    dist_to_wild_hog_m > 220.0 && player_agl_m <= 15.0
}

/// Wild Hog Airstrip apron drop-off spot beside the Private Jet (~26 m off runway centerline so
/// the pickup SUV NEVER blocks the jet's takeoff roll!).
pub(crate) const WILD_HOG_SUV_APRON: Vec3 = Vec3::new(-7132.0, 3495.0, 6.3);

/// v1.0.0-beta.19: Reserves rear passenger cabin seat (`Seat::Passenger(1)`) for Jason on the
/// Skyfall Private Jet (NEVER co-pilot cockpit `Seat::Passenger(0)`!).
pub(crate) fn boss_cabin_seat(pass_seats: usize) -> Seat {
    if pass_seats >= 2 {
        Seat::Passenger(1)
    } else {
        Seat::Passenger(0)
    }
}

/// v1.0.0-beta.20: Dynamically fills ALL remaining rear passenger cabin seats on the Skyfall
/// Private Jet with armed Syndicate crew while keeping:
/// - `Seat::Driver` = Pilot Vega
/// - `Seat::Passenger(0)` = Co-pilot cockpit seat (untouched)
/// - `Seat::Passenger(1)` = Reserved for Jason (Boss)
/// - `Seat::Passenger(last)` = Reserved for Senator Armstrong when he boards at VCIA!
pub(crate) fn skyfall_cabin_crew_seats(pass_seats: usize) -> Vec<Seat> {
    let capped = pass_seats.min(10);
    if capped < 4 {
        return Vec::new();
    }
    let senator_seat = capped - 1;
    (2..senator_seat).map(|i| Seat::Passenger(i as u8)).collect()
}

/// v1.0.0-beta.20: Pure bailout readiness gate — prevents triggering the Skyfall Part 2 parachute
/// jump early mid-circle! Requires the midair confrontation dialogue (`>= 12 s`) AND:
/// - With a recorded/baked flight path: the jet must finish the full wide return circle
///   (`wide_circle_progress >= 0.92` & within `450 m` of Wild Hog / Drop Zone, or `>= 0.97` final
///   overflight).
/// - Without a recorded path: within `420 m` of the Drop Zone (or `90 s` safety fallback).
pub(crate) fn is_ready_for_wild_hog_bailout(
    has_recorded_path: bool,
    wide_circle_progress: f32,
    flat_dist_to_drop_zone_m: f32,
    elapsed_ms: u64,
) -> bool {
    if elapsed_ms < 12_000 {
        return false;
    }
    if has_recorded_path {
        (wide_circle_progress >= 0.92 && flat_dist_to_drop_zone_m <= 450.0)
            || wide_circle_progress >= 0.97
    } else {
        flat_dist_to_drop_zone_m <= 420.0 || elapsed_ms >= 90_000
    }
}

/// v0.9.5: Streaming range around Wild Hog Airstrip before spawning the Part 2 Private Jet on the tarmac.
pub(crate) const PART2_AIRSTRIP_SPAWN_RANGE_M: f32 = 450.0;

/// v1.0.0-beta.13: Canonical Part 2 Private Jet spawn pose — dead-center on Wild Hog concrete
/// runway (`AIRSTRIP_PAD_SKYFALL_JET`), or the exact `initial_position` from a recorded flight path!
pub(crate) fn part2_jet_spawn_pose() -> (Vec3, f32) {
    (
        Vec3::new(
            empire::AIRSTRIP_PAD_SKYFALL_JET.0,
            empire::AIRSTRIP_PAD_SKYFALL_JET.1,
            empire::AIRSTRIP_PAD_SKYFALL_JET.2,
        ),
        empire::AIRSTRIP_HEADING,
    )
}

pub(crate) fn part2_jet_spawn_pose_for(rec: Option<&FlightRecording>) -> (Vec3, f32) {
    rec.and_then(|r| r.initial_spawn_pose())
        .unwrap_or_else(part2_jet_spawn_pose)
}

/// v0.9.5: Pure one-shot parachute gate — NEVER re-spawns a parachute pack every tick!
pub(crate) fn should_give_part2_parachute(already_given: bool, has_pack: bool) -> bool {
    !already_given && !has_pack
}

/// Pure helper deciding whether the midair sticky bomb should detonate right now (either manual
/// trigger once armed & clear, or automatic 16-second backup timer after bailout push!).
pub(crate) fn should_detonate_kidnap_jet(
    bomb_armed: bool,
    already_detonated: bool,
    manual_trigger: bool,
    bailout_pushed_ms: u64,
    now_ms: u64,
) -> bool {
    if !bomb_armed || already_detonated {
        return false;
    }
    if manual_trigger {
        return true;
    }
    bailout_pushed_ms > 0 && now_ms.saturating_sub(bailout_pushed_ms) >= 16_000
}

// -------------------------------------------------------------------------------------------------
// Actions: Scouting Pins, Route Selection, Jet Crew Training, Preps, Launch & Live Controls
// -------------------------------------------------------------------------------------------------

/// v1.0.0-beta.14: Live watchable & followable Dispatched Soldier Sortie in Operation Skyfall!
/// Spawns your named soldier in a Syndicate P-996 LAZER (following `skyfall_soldier_path.txt` if
/// recorded, or a smooth Wild Hog -> Mile Zero -> Attack Orbit -> RTB path by default) so you can
/// fly wingman beside them, watch them strike base jets, and follow them back — while ALSO
/// progressing reliably on simulated timeline if you stay across the map!
pub(crate) struct SoldierSortieScene {
    pub(crate) pilot_name: String,
    pub(crate) pilot_id: u32,
    pub(crate) pilot_model_hash: u64,
    pub(crate) jet: Option<ScriptHandle>,
    pub(crate) pilot: Option<ScriptHandle>,
    pub(crate) blip: Option<Blip>,
    pub(crate) started_ms: u64,
    pub(crate) last_frame_ms: u64,
    pub(crate) playback_t_ms: f32,
    pub(crate) total_dur_ms: f32,
    pub(crate) recorded_path: Option<FlightRecording>,
    pub(crate) attack_window_ms: (f32, f32),
    pub(crate) targets_hit: usize,
    pub(crate) target_quota: usize,
    pub(crate) last_strike_ms: u64,
    pub(crate) radio_stage: u8,
    pub(crate) sim_pos: Vec3,
    pub(crate) sim_hdg: f32,
    pub(crate) finished: bool,
}

/// Default 120-second live soldier sortie timeline (Wild Hog -> Mile Zero -> Attack Orbit -> RTB)
/// used whenever `skyfall_soldier_path.txt` has not been recorded yet.
pub(crate) fn evaluate_default_sortie_pose(t_ms: f32, total_dur_ms: f32) -> (Vec3, Vec3, f32, u8) {
    let dur = total_dur_ms.max(10_000.0);
    let frac = (t_ms / dur).clamp(0.0, 1.0);
    let wh = Vec3::new(empire::AIRSTRIP_PAD_LAZER.0, empire::AIRSTRIP_PAD_LAZER.1, empire::AIRSTRIP_PAD_LAZER.2);
    let mz = Vec3::new(MILE_ZERO_BASE.x, MILE_ZERO_BASE.y, MILE_ZERO_BASE.z + 95.0);
    let (s0, c0) = sin_cos(empire::AIRSTRIP_HEADING);
    let fwd0 = Vec3::new(-s0, c0, 0.0);

    if frac < 0.12 {
        // Phase 1: Takeoff roll & climb out of Wild Hog
        let u = frac / 0.12;
        let dist = u * u * 520.0;
        let alt = if u > 0.45 { ((u - 0.45) / 0.55) * 210.0 } else { 0.0 };
        let pos = Vec3::new(wh.x + fwd0.x * dist, wh.y + fwd0.y * dist, wh.z + alt);
        let spd = (u * 88.0).max(6.0);
        let vel = Vec3::new(fwd0.x * spd, fwd0.y * spd, if u > 0.45 { 18.0 } else { 0.0 });
        (pos, vel, empire::AIRSTRIP_HEADING, 1)
    } else if frac < 0.46 {
        // Phase 2: High-speed ingress from Wild Hog to Mile Zero
        let u = (frac - 0.12) / 0.34;
        let p0 = Vec3::new(wh.x + fwd0.x * 520.0, wh.y + fwd0.y * 520.0, wh.z + 210.0);
        let p1 = Vec3::new(mz.x + 260.0, mz.y, mz.z);
        let pos = Vec3::new(
            p0.x + (p1.x - p0.x) * u,
            p0.y + (p1.y - p0.y) * u,
            p0.z + (p1.z - p0.z) * u,
        );
        let hdg = crate::heading_toward(p0, p1);
        let (s, c) = sin_cos(hdg);
        (pos, Vec3::new(-s * 110.0, c * 110.0, 0.0), hdg, 2)
    } else if frac < 0.74 {
        // Phase 3: Attack Run orbit right over Mile Zero Air Station!
        let u = (frac - 0.46) / 0.28;
        let ang = u * core::f32::consts::TAU * 1.5;
        let (sa, ca) = sin_cos(ang);
        let radius = 260.0;
        let pos = Vec3::new(mz.x + ca * radius, mz.y + sa * radius, mz.z);
        let vx = -sa * 85.0;
        let vy = ca * 85.0;
        let hdg = crate::heading_toward(pos, Vec3::new(pos.x + vx, pos.y + vy, pos.z));
        (pos, Vec3::new(vx, vy, 0.0), hdg, 3)
    } else {
        // Phase 4: Egress & RTB back to Wild Hog Airstrip
        let u = (frac - 0.74) / 0.26;
        let p0 = Vec3::new(mz.x - 260.0, mz.y, mz.z + 120.0);
        let p1 = Vec3::new(wh.x, wh.y, wh.z + 4.0);
        let pos = Vec3::new(
            p0.x + (p1.x - p0.x) * u,
            p0.y + (p1.y - p0.y) * u,
            p0.z + (p1.z - p0.z) * u,
        );
        let hdg = crate::heading_toward(p0, p1);
        let (s, c) = sin_cos(hdg);
        let spd = 95.0 * (1.0 - 0.65 * u);
        (pos, Vec3::new(-s * spd, c * spd, -6.0), hdg, 4)
    }
}

pub(crate) fn cleanup_soldier_sortie_scene(g: &Game<'_>, sc: &mut SoldierSortieScene) {
    if let Some(b) = sc.blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(ph) = sc.pilot.take() {
        if let Some(p) = g.ped_from_handle(ph) {
            let _ = p.delete();
        }
    }
    if let Some(jh) = sc.jet.take() {
        if let Some(v) = g.vehicle_from_handle(jh) {
            let _ = v.delete();
        }
    }
}

/// v1.0.0-beta.14: Cycle or select the active Flight Recorder profile (`Skyfall Jet`,
/// `Prison Break Chopper`, or `Skyfall Soldier Sortie`).
pub(crate) fn action_flight_rec_cycle_profile(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.flight_recorder.active {
        drop(st);
        return crate::cs_notify(g, "Stop & save the current recording before switching recorder profiles!");
    }
    let next = st.flight_recorder.cycle_profile();
    drop(st);
    crate::cs_notify(
        g,
        &format!(
            "Flight Recorder profile: {} ({} phases -> {})",
            next.label(),
            next.phase_count(),
            next.file_name()
        ),
    )
}

pub(crate) fn action_flight_rec_set_profile(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    prof_idx: usize,
) -> Result<()> {
    let Some(prof) = RecorderProfile::from_u8(prof_idx as u8) else {
        return Ok(());
    };
    let mut st = state.borrow_mut();
    if !st.flight_recorder.set_profile(prof) {
        drop(st);
        return crate::cs_notify(g, "Stop & save the current recording before switching recorder profiles!");
    }
    drop(st);
    crate::cs_notify(
        g,
        &format!(
            "Flight Recorder profile set to {} ({} phases -> {})!",
            prof.label(),
            prof.phase_count(),
            prof.file_name()
        ),
    )
}

/// v1.0.0-beta.13: Start or Stop & Save the **Skyfall Part 2 Flight Telemetry Recorder**
/// (`Insert` / `Numpad 7` or SYNDICATE OS button). On Stop & Save, exports `skyfall_flight_path.txt`
/// so Part 2 immediately auto-loads your recorded flight on the very next run!
pub(crate) fn action_flight_rec_toggle(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let now = g.now_ms();
    let (was_active, prof) = {
        let st = state.borrow();
        (st.flight_recorder.active, st.flight_recorder.profile)
    };
    if !was_active {
        let mut st = state.borrow_mut();
        st.flight_recorder.clear_instant_banner(g);
        st.flight_recorder.start(now);
        st.flight_recorder.set_flash(
            format!("REC STARTED [{}]", prof.short_label()),
            now,
            1_800,
        );
        // v1.0.0-beta.16: 100% instant in-place subtitle banner — ZERO queued feed notifications!
        st.flight_recorder.sync_instant_banner(g, now, true);
        Ok(())
    } else {
        let rec = {
            let mut st = state.borrow_mut();
            st.flight_recorder.clear_instant_banner(g);
            st.flight_recorder.stop_and_take()
        };
        let file_name = rec.profile.file_name();
        let kf_n = rec.keyframes.len();
        let total_kf = rec.profile.phase_count();
        let samp_n = rec.samples.len();
        if samp_n == 0 && kf_n == 0 {
            let _ = g.subtitle("REC STOPPED (0 samples — sit in an aircraft while recording!)", 3_000);
            return Ok(());
        }
        let text = rec.serialize();
        let wrote = g.write_mod_file(file_name, text.as_bytes()).is_ok();
        {
            let mut st = state.borrow_mut();
            st.push_log(format!(
                "[RECORDER] Saved {} ({kf_n}/{total_kf} KFs, {samp_n} samples) -> {file_name}",
                rec.profile.label()
            ));
        }
        let summary = if wrote {
            format!(
                "SAVED {} ({kf_n}/{total_kf} KFs, {samp_n} pts) -> {file_name}!",
                rec.profile.label()
            )
        } else {
            format!("RECORDED {kf_n}/{total_kf} KFs & {samp_n} pts (file write unavailable).")
        };
        let _ = g.subtitle(&summary, 4_000);
        Ok(())
    }
}

/// v1.0.0-beta.16: Instant, snappy keyframe mark (`PageUp` or SYNDICATE OS button) —
/// replaces the in-place banner on the EXACT frame pressed with ZERO notification queue lag!
pub(crate) fn action_flight_rec_mark(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    if !state.borrow().flight_recorder.active {
        let _ = g.subtitle("Flight Recorder is OFF — press [Ins] to start recording!", 2_200);
        return Ok(());
    }
    let me = g.player()?;
    let (pos, rot, speed) = if let Ok(Some(v)) = me.vehicle() {
        let p = v.position()?;
        let r = v.rotation().map(|r| [r.pitch, r.roll, r.yaw]).unwrap_or([0.0, 0.0, v.heading().unwrap_or(0.0)]);
        let spd = v.speed().unwrap_or(0.0);
        ([p.x, p.y, p.z], r, spd)
    } else {
        let p = me.position()?;
        let h = me.heading().unwrap_or(0.0);
        ([p.x, p.y, p.z], [0.0, 0.0, h], 0.0)
    };
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    if let Some(kf) = st.flight_recorder.mark_next_keyframe(now, pos, rot, speed) {
        let n = st.flight_recorder.recording.keyframes.len();
        st.flight_recorder.set_flash(
            format!("MARKED #{n}: {}", kf.phase_name),
            now,
            1_600,
        );
    } else {
        st.flight_recorder.set_flash(
            String::from("ALL KFs MARKED — Press [Ins] to Save!"),
            now,
            1_800,
        );
    }
    st.flight_recorder.sync_instant_banner(g, now, true);
    Ok(())
}

/// v1.0.0-beta.16: Instant, snappy keyframe undo (`PageDown` or SYNDICATE OS button) —
/// replaces the in-place banner on the EXACT frame pressed with ZERO notification queue lag!
pub(crate) fn action_flight_rec_undo(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    if !state.borrow().flight_recorder.active {
        return Ok(());
    }
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    if let Some(kf) = st.flight_recorder.undo_last_keyframe() {
        st.flight_recorder.set_flash(
            format!("UNDONE: {}", kf.phase_name),
            now,
            1_500,
        );
    } else {
        st.flight_recorder.set_flash(
            String::from("NOTHING TO UNDO"),
            now,
            1_200,
        );
    }
    st.flight_recorder.sync_instant_banner(g, now, true);
    Ok(())
}

/// v1.0.0-beta.16: Every-frame (`g.every(0)`) 20 Hz aircraft telemetry sampler + zero-queue
/// instant banner sync (ONLY updates when flash expires or state changes — ZERO per-second spam!).
pub(crate) fn tick_flight_recorder(g: &Game<'_>, st: &mut ModState) {
    if !st.flight_recorder.active {
        return;
    }
    let now = g.now_ms();
    if let Ok(me) = g.player() {
        if let Ok(Some(v)) = me.vehicle() {
            if let Ok(p) = v.position() {
                let vel = v.velocity().unwrap_or(Vec3::ZERO);
                let rot = v
                    .rotation()
                    .map(|r| [r.pitch, r.roll, r.yaw])
                    .unwrap_or([0.0, 0.0, v.heading().unwrap_or(0.0)]);
                let spd = vel.length();
                let hag = natives::vehicle_height_above_ground(g, &v).unwrap_or(0.0);
                let on_ground = hag < 2.5;
                st.flight_recorder.push_sample(
                    now,
                    [p.x, p.y, p.z],
                    [vel.x, vel.y, vel.z],
                    rot,
                    spd,
                    on_ground,
                );
            }
        }
    }
    // Syncs ONLY when text changes (e.g., when a 1.6s flash settles back to steady status) — ZERO spam!
    st.flight_recorder.sync_instant_banner(g, now, false);
}

/// v1.0.0-beta.12: Manual **Scan Base Lazers** action — scans the active vehicle pool across
/// Mile Zero Air Station for every Lazer/fighter currently streamed in, deduplicates & persists
/// all discovered `(x, y, z, heading)` spots into `st.skyfall.scanned_base_lazers`, and exports
/// a clean pasteable `skyfall_lazer_coords.txt` file alongside `syndicate_locations.txt`!
pub(crate) fn action_scan_base_lazers(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let player_veh_addr = g
        .player()
        .ok()
        .and_then(|me| me.vehicle().ok().flatten().map(|v| v.address()));
    let owned_lazer_addr = {
        let st = state.borrow();
        st.lazer_world
            .vehicle
            .and_then(|h| g.vehicle_from_handle(h))
            .map(|v| v.address())
    };
    let mut fighter_hashes: Vec<u64> = g
        .vehicle_models()
        .iter()
        .filter(|vm| is_base_fighter_name(&vm.label()) || is_base_fighter_name(&vm.name))
        .map(|vm| vm.model.hash())
        .collect();
    let lazer_joaat = viper_rt::hash::joaat("lazer") as u64;
    if !fighter_hashes.contains(&lazer_joaat) {
        fighter_hashes.push(lazer_joaat);
    }

    let mut discovered: Vec<[f32; 4]> = Vec::new();
    {
        let st = state.borrow();
        for v in g.vehicles() {
            let addr = v.address();
            if player_veh_addr == Some(addr)
                || owned_lazer_addr == Some(addr)
                || crate::empire::is_owned_syndicate_vehicle(g, &st, addr)
            {
                continue;
            }
            let Ok(vp) = v.position() else { continue };
            if vp.distance(MILE_ZERO_BASE) > MILE_ZERO_SCAN_RADIUS_M {
                continue;
            }
            let is_fighter = v.model().ok().is_some_and(|m| fighter_hashes.contains(&m.hash()));
            if !is_fighter {
                continue;
            }
            let hdg = v.heading().unwrap_or(0.0);
            discovered.push([vp.x, vp.y, vp.z, hdg]);
        }
    }

    let found_now = discovered.len();
    let (added, total, export_text) = {
        let mut st = state.borrow_mut();
        let added = merge_scanned_base_lazers(&mut st.skyfall.scanned_base_lazers, &discovered);
        let total = st.skyfall.scanned_base_lazers.len();
        let export_text = format_scanned_lazers_export(&st.skyfall.scanned_base_lazers);
        st.push_log(format!(
            "[SKYFALL] Scan Base Lazers: found {found_now} live (+{added} new, {total} total saved)"
        ));
        save_store(g, &st);
        (added, total, export_text)
    };

    if total > 0 {
        viper::log!("crime-syndicate: === SKYFALL SCANNED BASE LAZERS ({total}) ===\n{export_text}");
        let wrote = g.write_mod_file("skyfall_lazer_coords.txt", export_text.as_bytes()).is_ok();
        if wrote {
            crate::cs_notify(
                g,
                &format!(
                    "Scanned {found_now} Lazer(s) (+{added} new, {total} saved to skyfall_lazer_coords.txt)!"
                ),
            )
        } else {
            crate::cs_notify(
                g,
                &format!("Scanned {found_now} Lazer(s) (+{added} new, {total} saved; logged to viper.log)!"),
            )
        }
    } else {
        crate::cs_notify(
            g,
            "No base Lazers found in range — fly over Mile Zero Air Station so jets stream in, then scan again!",
        )
    }
}

/// v1.0.0-beta.1: Debug skip for Operation Skyfall Part 1 (marks Part 1 complete & cleans up any
/// live airbase scene so playtesters can test Part 2 / Debt Ceiling immediately!).
pub(crate) fn action_debug_skip_part1(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if let Some(mut ab) = st.skyfall_airbase.take() {
        cleanup_airbase_scene(g, &mut ab);
    }
    st.skyfall.part1_done = true;
    st.skyfall.base_jets_destroyed = true;
    st.push_log(String::from("[DEBUG] Operation Skyfall Part 1 marked complete."));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        "[Debug] Operation Skyfall Part 1 skipped/completed! Part 2 (Senator Armstrong Kidnap) is now available.",
    )
}

pub(crate) fn action_toggle_debug_unlock(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.skyfall.force_unlocked = !st.skyfall.force_unlocked;
    let on = st.skyfall.force_unlocked;
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        if on {
            "[Debug] Operation Skyfall force-unlocked! Check High-Risk Ops -> Op 5: Operation Skyfall."
        } else {
            "[Debug] Operation Skyfall force-unlock cleared (restored 4-prerequisite gate)."
        },
    )
}

pub(crate) fn action_select_airbase_route(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    route: AirbaseRoute,
) -> Result<()> {
    let mut st = state.borrow_mut();
    if !evaluate_skyfall_prereqs(&st).all_met() {
        let miss = evaluate_skyfall_prereqs(&st).missing_summary();
        drop(st);
        return crate::cs_notify(g, &format!("Operation Skyfall locked! {miss}"));
    }
    st.skyfall.briefed = true;
    st.skyfall.part1_route = route;
    save_store(g, &st);
    drop(st);
    match route {
        AirbaseRoute::TrainJetCrew => crate::cs_notify(
            g,
            "Part 1 route set: Train Standing Jet Crew with Viktor (Soviet Connection). Unlocks permanent Jet Diversion!",
        ),
        AirbaseRoute::FlyYourself => crate::cs_notify(
            g,
            "Part 1 route set: Fly your P-996 LAZER to Mile Zero yourself (cheaper + $450K bonus, High-Stakes Lazer risk!).",
        ),
        AirbaseRoute::WingmanCoop => crate::cs_notify(
            g,
            "Part 1 route set: Wingman Co-op (fly your Lazer with a Viktor-trained wingman drawing fire!).",
        ),
        AirbaseRoute::Unset => Ok(()),
    }
}

pub(crate) fn action_cycle_target_count(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.skyfall.cycle_target_count();
    let lbl = st.skyfall.target_count_label();
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, &format!("Mile Zero airbase strike target count set to: {lbl}"))
}

/// Viktor (Soviet Connection) trains available soldiers in jet flight! Initial batch trains 2 pilots
/// (`$220K`, 2 in-game days); subsequent calls train 1 additional pilot (`$75K`, 1 in-game day)
/// anytime after! Graduates gain `ELITE_OP_JET_PILOT` permanently -> unlocks Jet Diversion forever.
pub(crate) fn action_train_jet_crew(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if !evaluate_skyfall_prereqs(&st).all_met() && !has_jet_crew(&st) {
        let miss = evaluate_skyfall_prereqs(&st).missing_summary();
        drop(st);
        return crate::cs_notify(g, &format!("Operation Skyfall locked! {miss}"));
    }
    if st.skyfall.jet_training_end_min > 0 {
        let rem = st.skyfall.jet_training_end_min.saturating_sub(st.clock.minutes);
        drop(st);
        return crate::cs_notify(
            g,
            &format!("Viktor is already training Jet Crew pilots ({} left).", fmt_game_span(rem)),
        );
    }
    let already = count_jet_pilots(&st.soldiers);
    let batch_size = if already == 0 { 2 } else { 1 };
    let base_cost = if already == 0 { COST_JET_CREW_INIT } else { COST_JET_CREW_EXTRA };
    let base_dur = if already == 0 { DUR_JET_CREW_INIT_MIN } else { DUR_JET_CREW_EXTRA_MIN };
    let (cost, dur) = st.specialists.apply_soviet_elite_training(base_cost, base_dur);

    let candidates: Vec<usize> = st
        .soldiers
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.status, SoldierStatus::Available) && (s.elite_ops & ELITE_OP_JET_PILOT == 0))
        .map(|(i, _)| i)
        .take(batch_size)
        .collect();
    if candidates.is_empty() {
        drop(st);
        return crate::cs_notify(g, "No Available untrained soldiers right now — recruit or wait for soldiers to return.");
    }
    if let Err(msg) = empire::spend(g, &mut st, cost) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    let end_min = st.clock.minutes.saturating_add(dur);
    let mut ids = Vec::new();
    let mut names = Vec::new();
    for idx in candidates {
        let s = &mut st.soldiers[idx];
        s.status = SoldierStatus::OnMission { return_at_min: end_min };
        ids.push(s.id);
        names.push(s.codename.clone());
    }
    st.skyfall.jet_training_end_min = end_min;
    st.skyfall.jet_training_ids = ids;
    st.skyfall.part1_route = AirbaseRoute::TrainJetCrew;
    st.skyfall.briefed = true;
    st.push_log(format!(
        "[SKYFALL] Viktor began MiG/Lazer flight training for {} ({}, {})",
        names.join(", "),
        fmt_money(cost as u64),
        fmt_game_span(dur)
    ));
    save_store(g, &st);
    drop(st);
    let _ = crate::cs_subtitle(
        g,
        "Viktor: Two days on the stick and they'll fly a Lazer like a MiG-29. Don't expect miracles on their first sortie.",
        4_800,
    );
    crate::cs_notify(
        g,
        &format!(
            "Jet Crew training started for {} ({} — ready in {}).",
            names.join(", "),
            fmt_money(cost as u64),
            fmt_game_span(dur)
        ),
    )
}

/// Pin current player position as VCIA Landing/Parking Apron (works even before Part 2 launch!).
pub(crate) fn action_pin_vcia_spot(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let pos = me.position()?;
    let hdg = me.heading().unwrap_or(1.57);
    let mut st = state.borrow_mut();
    st.skyfall.vcia_spot = Some((pos.x, pos.y, pos.z, hdg));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        &format!("Pinned VCIA Private Jet parking spot to ({:.0}, {:.0}, {:.1})!", pos.x, pos.y, pos.z),
    )
}

#[allow(dead_code)]
pub(crate) fn action_reset_vcia_spot(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.skyfall.vcia_spot = None;
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, "Reset VCIA parking spot to default Vice City International Airport apron.")
}

/// Pin current player position as Parachute Drop Zone for Senator Armstrong's midair bailout!
pub(crate) fn action_pin_drop_zone(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let pos = me.position()?;
    let mut st = state.borrow_mut();
    st.skyfall.drop_zone = Some((pos.x, pos.y, pos.z));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        &format!("Pinned Senator Armstrong parachute drop zone to ({:.0}, {:.0}, {:.1})!", pos.x, pos.y, pos.z),
    )
}

#[allow(dead_code)]
pub(crate) fn action_reset_drop_zone(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.skyfall.drop_zone = None;
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, "Reset parachute drop zone to default open Vice Beach clearing.")
}

/// Start one of Part 2's three multi-day preps (`1` = VCIA Clearance, `2` = Sticky-Bomb Rig,
/// `3` = Senator Schedule & Terabyte Dossier).
pub(crate) fn action_start_part2_prep(g: &Game<'_>, state: &RefCell<ModState>, step: u8) -> Result<()> {
    let mut st = state.borrow_mut();
    if !st.skyfall.part1_done && !st.skyfall.force_unlocked {
        drop(st);
        return crate::cs_notify(g, "Complete Part 1 (Destroy Mile Zero's Jets) before prepping Part 2!");
    }
    let already_done = match step {
        1 => st.skyfall.prep_clearance,
        2 => st.skyfall.prep_explosives,
        3 => st.skyfall.prep_schedule,
        _ => true,
    };
    if already_done {
        drop(st);
        return crate::cs_notify(g, "That Part 2 prep step is already complete.");
    }
    if st.skyfall.active_prep_step != 0 {
        let rem = st.skyfall.active_prep_end_min.saturating_sub(st.clock.minutes);
        drop(st);
        return crate::cs_notify(
            g,
            &format!("A Part 2 prep is already underway ({} left).", fmt_game_span(rem)),
        );
    }
    let (label, cost, base_dur) = match step {
        1 => ("VCIA Apron Clearance (C. Leek)", COST_PART2_VCIA_CLEARANCE, DUR_PART2_VCIA_CLEARANCE_MIN),
        2 => ("Cabin Sticky-Bomb Rig & Chutes", COST_PART2_EXPLOSIVES, DUR_PART2_EXPLOSIVES_MIN),
        _ => ("Senator Schedule & Terabyte Dirt Dossier", COST_PART2_SCHEDULE, DUR_PART2_SCHEDULE_MIN),
    };
    let dur = st.specialists.apply_prep_duration(base_dur);
    if let Err(msg) = empire::spend(g, &mut st, cost) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.skyfall.active_prep_step = step;
    st.skyfall.active_prep_end_min = st.clock.minutes.saturating_add(dur);
    st.push_log(format!(
        "[SKYFALL] Started Part 2 prep: {label} ({}, {})",
        fmt_money(cost as u64),
        fmt_game_span(dur)
    ));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        &format!("Started {label} ({} — ready in {}).", fmt_money(cost as u64), fmt_game_span(dur)),
    )
}

/// Launch Part 1 (Mile Zero Airbase Strike) — either Solo in your P-996 LAZER or via Jet Crew!
pub(crate) fn action_launch_part1(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    let prereqs = evaluate_skyfall_prereqs(&st);
    if !prereqs.all_met() {
        let miss = prereqs.missing_summary();
        drop(st);
        return crate::cs_notify(g, &format!("Operation Skyfall locked! {miss}"));
    }
    if st.skyfall.part1_done {
        drop(st);
        return crate::cs_notify(g, "Part 1 (Mile Zero Airbase Strike) is already complete! Move on to Part 2.");
    }
    if !st.heist.jet_owned && !st.skyfall.force_unlocked {
        drop(st);
        return crate::cs_notify(
            g,
            "You need an owned P-996 LAZER for Part 1! Complete the Military Jet Heist to acquire one.",
        );
    }
    let route = match st.skyfall.part1_route {
        AirbaseRoute::Unset => AirbaseRoute::FlyYourself,
        r => r,
    };

    if route == AirbaseRoute::WingmanCoop && st.skyfall.jet_crew_trained_count == 0 {
        drop(st);
        return crate::cs_notify(g, "Train at least 1 Jet Crew pilot with Viktor first to launch Wingman Co-op!");
    }
    if route == AirbaseRoute::TrainJetCrew {
        if st.skyfall.jet_sortie_end_min > 0 {
            let rem = st.skyfall.jet_sortie_end_min.saturating_sub(st.clock.minutes);
            drop(st);
            return crate::cs_notify(
                g,
                &format!("Jet Crew airbase strike is already airborne ({} remaining).", fmt_game_span(rem)),
            );
        }
        let pilots: Vec<usize> = st
            .soldiers
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.status, SoldierStatus::Available) && (s.elite_ops & ELITE_OP_JET_PILOT != 0))
            .map(|(i, _)| i)
            .take(2)
            .collect();
        if pilots.is_empty() {
            drop(st);
            return crate::cs_notify(
                g,
                "No Available Jet-Trained pilots! Train soldiers with Viktor first or switch route to Fly Lazer Yourself.",
            );
        }
        let odds = jet_crew_strike_odds(pilots.len(), st.skyfall.jet_crew_sorties, st.specialists.soviet_hired);
        let dur = 180u64; // 3 in-game hours
        let end_min = st.clock.minutes.saturating_add(dur);
        let mut ids = Vec::new();
        let mut names = Vec::new();
        for idx in pilots {
            let s = &mut st.soldiers[idx];
            s.status = SoldierStatus::OnMission { return_at_min: end_min };
            ids.push(s.id);
            names.push(s.codename.clone());
        }
        st.skyfall.jet_sortie_end_min = end_min;
        st.skyfall.jet_sortie_pilot_ids = ids.clone();
        // v1.0.0-beta.14: Launch a LIVE watchable & followable in-world Soldier Sortie!
        // Auto-loads `skyfall_soldier_path.txt` if recorded, or uses our smooth default Wild Hog ->
        // Mile Zero -> Attack Orbit -> RTB timeline so you can literally escort & watch your soldier!
        let lead_name = names.first().cloned().unwrap_or_else(|| String::from("Viper-01"));
        let lead_id = ids.first().copied().unwrap_or(0);
        let lead_model_hash = st
            .soldiers
            .iter()
            .find(|s| s.id == lead_id)
            .map_or(gang_model_hash(0x5F1A), |s| s.model_hash);
        let recorded_path = g
            .read_mod_file(SKYFALL_SOLDIER_PATH_FILE)
            .ok()
            .and_then(|b| core::str::from_utf8(&b).ok().and_then(FlightRecording::deserialize));
        let (spawn_pos, spawn_hdg) = recorded_path
            .as_ref()
            .and_then(|r| r.sortie_spawn_pose())
            .unwrap_or_else(|| {
                (
                    Vec3::new(empire::AIRSTRIP_PAD_LAZER.0, empire::AIRSTRIP_PAD_LAZER.1, empire::AIRSTRIP_PAD_LAZER.2),
                    empire::AIRSTRIP_HEADING,
                )
            });
        let total_dur_ms = recorded_path
            .as_ref()
            .and_then(|r| {
                let (s, e) = r.sortie_full_range()?;
                Some(((r.samples[e].t_ms.saturating_sub(r.samples[s].t_ms)) as f32).max(15_000.0))
            })
            .unwrap_or(120_000.0);
        let attack_window_ms = recorded_path
            .as_ref()
            .and_then(|r| r.sortie_attack_window_ms())
            .unwrap_or((total_dur_ms * 0.46, total_dur_ms * 0.74));
        let now_ms = g.now_ms();
        let blip = g.add_blip(BlipType::LOCATION, spawn_pos).ok();
        if let Some(b) = blip {
            let _ = g.set_blip_style(b, BlipType::BLUE, true);
            let _ = g.set_blip_name(b, &format!("Skyfall Sortie: {lead_name}"));
        }
        if let Some(lm) = resolve_vehicle_model(g, LAZER_MODELS) {
            let _ = g.request_model(lm);
        }
        let target_quota = st.skyfall.effective_target_count();
        st.skyfall_soldier_sortie = Some(SoldierSortieScene {
            pilot_name: lead_name.clone(),
            pilot_id: lead_id,
            pilot_model_hash: lead_model_hash,
            jet: None,
            pilot: None,
            blip,
            started_ms: now_ms,
            last_frame_ms: now_ms,
            playback_t_ms: 0.0,
            total_dur_ms,
            recorded_path,
            attack_window_ms,
            targets_hit: 0,
            target_quota,
            last_strike_ms: 0,
            radio_stage: 0,
            sim_pos: spawn_pos,
            sim_hdg: spawn_hdg,
            finished: false,
        });
        st.push_log(format!(
            "[SKYFALL] Deployed LIVE Jet Crew sortie ({}) to Mile Zero ({odds}% odds; follow their blue blip from Wild Hog!)",
            names.join(", ")
        ));
        save_store(g, &st);
        drop(st);
        return crate::cs_notify(
            g,
            &format!(
                "LIVE SORTIE: {} scrambled from Wild Hog in your P-996 LAZER! Follow their blue blip to Mile Zero to watch the strike (or let them complete it remotely)!",
                lead_name
            ),
        );
    }

    // Route: Fly the P-996 LAZER Yourself!
    if st.skyfall_airbase.is_some() {
        drop(st);
        return crate::cs_notify(g, "Part 1 Airbase Strike is already live — destroy the red-blipped Mile Zero jets!");
    }
    // Clear destroyed spots on any fresh launch or retry while Part 1 is NOT complete!
    if !st.skyfall.part1_done {
        st.skyfall.destroyed_jet_spots.clear();
        st.skyfall.suppression_armed = false;
    }
    let target_count = st.skyfall.effective_target_count();
    let all_mode = st.skyfall.part1_target_count == 0;
    let lazer_h = st.lazer_world.vehicle;
    let base_blip = g.add_blip(SKYFALL_TARGET_BLIP_KIND, MILE_ZERO_BASE).ok();
    if let Some(b) = base_blip {
        let _ = g.set_blip_style(b, SKYFALL_TARGET_BLIP_STYLE, true);
        let _ = g.set_blip_style(b, BlipType::FLASH, true);
        let _ = g.set_blip_name(b, "Mile Zero Airbase Targets");
    }
    let _ = g.set_waypoint(MILE_ZERO_BASE);
    // Request P-996 LAZER model so Mile Zero target fighters stream cleanly.
    if let Some(lm) = resolve_vehicle_model(g, LAZER_MODELS) {
        let _ = g.request_model(lm);
    }
    // v1.0.0-beta.12: Immediately create red target blips at all scanned base Lazer spots (or
    // baked apron fallback) RIGHT on launch so every known jet is marked from anywhere in Leonida!
    let spot_blips: Vec<([f32; 3], Option<Blip>, bool)> = launch_blip_spots(&st.skyfall.scanned_base_lazers)
        .into_iter()
        .map(|pos| {
            let bl = attach_coord_jet_blip(g, pos, "Mile Zero Fighter");
            (pos, bl, false)
        })
        .collect();
    st.skyfall_airbase = Some(AirbaseStrikeScene {
        stage: AirbaseStage::ApproachBase,
        started_ms: g.now_ms(),
        target_count,
        destroyed_count: 0,
        all_mode,
        active_lazer: lazer_h,
        lazer_seen_alive: lazer_h.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.is_alive()),
        targets: Vec::new(),
        target_pilots: Vec::new(),
        target_last_pos: Vec::new(),
        spot_blips,
        counted_dead: Vec::new(),
        targets_seeded: false,
        base_blip,
        escape_clear_since_ms: None,
        empty_base_since_ms: None,
        last_hud_ms: 0,
        scramblers: Vec::new(),
        scramblers_spawned: 0,
        wingman_enabled: route == AirbaseRoute::WingmanCoop,
        wingman_veh: None,
        wingman_pilot: None,
        wingman_blip: None,
        wingman_last_ai_ms: 0,
        wingman_last_shot_ms: 0,
        wingman_peel_off: false,
        wingman_chatter: 0,
    });
    st.skyfall.part1_route = if route == AirbaseRoute::WingmanCoop {
        AirbaseRoute::WingmanCoop
    } else {
        AirbaseRoute::FlyYourself
    };
    st.push_log(format!(
        "[SKYFALL] Part 1 SOLO Airbase Strike launched — destroy {target_count} fighter jets at Mile Zero (HIGH-STAKES Lazer active!)"
    ));
    save_store(g, &st);
    drop(st);

    let _ = crate::cs_subtitle(
        g,
        &format!(
            "Manager: Mile Zero Air Station is marked. Take your P-996 LAZER, wipe out {target_count} fighters, and get out alive — lose your Lazer here and it's gone for good!"
        ),
        5_800,
    );
    crate::cs_notify(
        g,
        &format!(
            "Part 1 LIVE: Fly your P-996 LAZER to Mile Zero Air Station & destroy {target_count} base jets! (High-Stakes: losing your Lazer revokes ownership!)"
        ),
    )
}

/// Launch Part 2: **Senator Armstrong Midair Private-Jet Kidnapping** (strictly non-delegatable —
/// full live midair sequence with ZERO remote-strip fallback!).
pub(crate) fn action_launch_part2(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let me_pos = me.position()?;
    let mut st = state.borrow_mut();
    if st.skyfall_kidnap.is_some() {
        drop(st);
        return crate::cs_notify(g, "Operation Skyfall Part 2 is already live!");
    }
    if st.skyfall.part2_done && !st.skyfall.force_unlocked {
        drop(st);
        return crate::cs_notify(g, "Senator Armstrong is already under your thumb! Manage him in Crew -> Specialists.");
    }
    if (!st.skyfall.part1_done || !st.skyfall.part2_preps_ready()) && !st.skyfall.force_unlocked {
        drop(st);
        return crate::cs_notify(
            g,
            "Finish Part 1 (Mile Zero Airbase Strike) AND all 3 Part 2 preps before launching the Senator Armstrong kidnapping!",
        );
    }
    let Some(jet_model) = resolve_vehicle_model(g, PRIVATE_JET_MODELS) else {
        drop(st);
        return crate::cs_notify(g, "Private Jet model (Nimbus) unavailable in vehicle catalog.");
    };
    let _ = g.request_model(jet_model);
    let _ = g.request_model(Model::from_hash(empire::SPECIALIST_PILOT.model_hash));
    let _ = g.request_model(Model::from_hash(empire::SPECIALIST_PILOT.fallback_model_hash));
    for &mh in &SENATOR_PED_FALLBACKS {
        let _ = g.request_model(Model::from_hash(mh));
    }
    for &name in SENATOR_PED_NAMES {
        if let Some(h) = viper::native_vehicle::model_hash_from_name(name) {
            let _ = g.request_model(Model::from_hash(h));
        }
    }
    // v1.0.0-beta.17: Auto-load player-recorded `skyfall_flight_path.txt` if present on disk,
    // otherwise use `deidarazika`'s baked real in-game flight recording (Wild Hog -> VCIA ->
    // Taxi -> Departure -> 821m Wide Circle -> Wild Hog overflight) as the built-in default!
    let custom_on_disk = g
        .read_mod_file(SKYFALL_FLIGHT_PATH_FILE)
        .ok()
        .and_then(|bytes| core::str::from_utf8(&bytes).ok().and_then(FlightRecording::deserialize));
    let recorded_path = Some(
        custom_on_disk.unwrap_or_else(crate::baked_skyfall_path::baked_skyfall_flight_recording),
    );
    let has_recorded = recorded_path.is_some();

    let (mut vcia_pos, mut vcia_hdg) = st.skyfall.effective_vcia_spot();
    if let Some(ref rec) = recorded_path {
        if let Some(kf) = rec
            .keyframe(FlightPhase::TakeoffStartVcia)
            .or_else(|| rec.keyframe(FlightPhase::Taxiing))
        {
            vcia_pos = Vec3::new(kf.pos[0], kf.pos[1], kf.pos[2]);
            vcia_hdg = kf.rot[2];
        }
    }
    let drop_zone = st.skyfall.effective_drop_zone();
    let (airstrip_pos, _) = part2_jet_spawn_pose_for(recorded_path.as_ref());
    let now = g.now_ms();
    let me_pos = me.position().unwrap_or(airstrip_pos);
    let me_agl = me
        .vehicle()
        .ok()
        .flatten()
        .and_then(|v| natives::vehicle_height_above_ground(g, &v))
        .unwrap_or(0.0);
    let pickup_dispatched = should_dispatch_part2_pickup_suv(me_pos.distance(airstrip_pos), me_agl);
    let pickup_suv_model = resolve_vehicle_model(g, &["Baller ST-D", "Rebla GTS", "Dubsta", "Baller"])
        .unwrap_or_else(|| Model::from_hash(viper_rt::hash::joaat("baller") as u64));
    if pickup_dispatched {
        let _ = g.request_model(pickup_suv_model);
        let _ = g.request_model(Model::from_hash(empire::SPECIALIST_CHAUFFEUR.model_hash));
    }
    let airstrip_blip = g.add_blip(BlipType::OBJECTIVE, airstrip_pos).ok();
    if let Some(b) = airstrip_blip {
        let _ = g.set_blip_style(b, BlipType::YELLOW, true);
        let _ = g.set_blip_name(b, "Syndicate Private Jet (Wild Hog)");
    }
    let _ = g.set_waypoint(airstrip_pos);

    // v0.9.5: Equip player parachute ONCE on launch (if not already wearing one) — NEVER every tick!
    if should_give_part2_parachute(false, chute::has_pack(&me)) {
        chute::give(&me);
    }

    let mut leg1_wps = recorded_path
        .as_ref()
        .and_then(|r| r.leg1_range().map(|(s, e)| flight_path::extract_flight_waypoints(&r.samples, s, e, 240.0, 40.0)))
        .unwrap_or_default();
    let mut leg2_wps = recorded_path
        .as_ref()
        .and_then(|r| r.leg2_range().map(|(s, e)| flight_path::extract_flight_waypoints(&r.samples, s, e, 240.0, 40.0)))
        .unwrap_or_default();
    let (wh_pos, wh_hdg) = part2_jet_spawn_pose_for(recorded_path.as_ref());
    enforce_safe_flight_waypoints(&mut leg1_wps, wh_pos, wh_hdg);
    enforce_safe_flight_waypoints(&mut leg2_wps, vcia_pos, vcia_hdg);
    let mut circle_wps = recorded_path
        .as_ref()
        .and_then(|r| r.wide_circle_range().map(|(s, e)| flight_path::extract_flight_waypoints(&r.samples, s, e, 240.0, 40.0)))
        .unwrap_or_default();
    // Ensure the wide circle finishes directly overhead Wild Hog (raw recording ends 620.5 m west!).
    let wh_overhead = Vec3::new(empire::AIRSTRIP.0, empire::AIRSTRIP.1, WILD_HOG_OVERHEAD_ALT);
    let needs_wh_gate = circle_wps
        .last()
        .map_or(true, |last| last.pos.distance(wh_overhead) > 90.0);
    if needs_wh_gate {
        circle_wps.push(flight_path::FlightWaypoint {
            pos: wh_overhead,
            speed: 52.0,
            on_ground: false,
            phase_id: FlightPhase::WideCirclePath.id(),
        });
    }
    st.skyfall_kidnap = Some(KidnapJetScene {
        stage: KidnapStage::BoardAndFlyToVcia,
        stage_ms: now,
        jet_model,
        jet: None,
        jet_spawned_ms: 0,
        jet_settled: false,
        pilot: None,
        crew: Vec::new(),
        senator: None,
        senator_boarded: false,
        senator_car: None,
        senator_driver: None,
        senator_car_blip: None,
        senator_car_arrived: false,
        senator_car_arrived_ms: 0,
        senator_exited_car: false,
        senator_seated_ms: 0,
        senator_car_order_ms: 0,
        vcia_pos,
        vcia_hdg,
        drop_zone,
        pitch_step: 0,
        bomb_armed_ms: 0,
        last_beep_ms: 0,
        bailout_pushed: false,
        bailout_pushed_ms: 0,
        jet_detonated: false,
        boss_bailed: false,
        senator_chute_deployed: false,
        senator_landed: false,
        player_chute_given: true,
        outside_cam_enabled: true,
        blip: airstrip_blip,
        senator_blip: None,
        drop_blip: None,
        recorded_path,
        last_frame_ms: now,
        playback_t_ms: 0.0,
        playback_stage: KidnapStage::BoardAndFlyToVcia,
        leg1_finished: false,
        leg2_finished: false,
        roll_speed: 0.0,
        go_around_active: false,
        go_around_until_ms: 0,
        last_atc_callout_ms: 0,
        offscreen_atc_done: false,
        gear_state: 0,
        wide_circle_progress: 0.0,
        wide_circle_callout_done: false,
        pickup_suv: None,
        pickup_driver: None,
        pickup_blip: None,
        pickup_suv_model,
        pickup_dispatched,
        pickup_spawned_ms: 0,
        pickup_settled: false,
        pickup_waiting: false,
        pickup_boarded: false,
        pickup_arrived_wild_hog: false,
        pickup_enroute_order_ms: 0,
        leg1_wps,
        leg2_wps,
        circle_wps,
        wp_idx: 0,
        last_ai_wp_ms: 0,
        vcia_clearance_active: false,
        native_plane_ai_ok: false,
        cabin_attached: false,
        player_detached_for_bombs: false,
        bailout_door_opened: false,
        bailout_cam_active: false,
        last_level_ai_ms: 0,
    });
    st.push_log(format!(
        "[SKYFALL] Part 2 LIVE (Player Required, {}): Private Jet parked dead-center on Wild Hog runway -> VCIA ({:.0},{:.0}) -> Drop Zone ({:.0},{:.0})!",
        if has_recorded { "Custom Recorded Path" } else { "Hybrid Spline AI" },
        vcia_pos.x, vcia_pos.y, drop_zone.x, drop_zone.y
    ));
    save_store(g, &st);
    drop(st);

    let _ = crate::cs_subtitle(
        g,
        &format!(
            "Vega: Your Private Jet is parked at Wild Hog Airstrip with engines off ({:.0} m away). Head over, board the cabin seat, and I'll fly us to VCIA!",
            me_pos.distance(airstrip_pos)
        ),
        5_500,
    );
    crate::cs_notify(
        g,
        "Part 2 LIVE: Head to Wild Hog Airstrip (GPS set) & board your Private Jet (parked with engines off)!",
    )
}

/// Optional Skip Flight convenience button (matches Prison Break's Skip Chopper Cruise!).
pub(crate) fn action_skip_kidnap_flight(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let mut st = state.borrow_mut();
    let Some(ref mut sc) = st.skyfall_kidnap else {
        drop(st);
        return crate::cs_notify(g, "No active Private Jet flight to skip.");
    };
    let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) else {
        drop(st);
        return crate::cs_notify(g, "Private Jet is still streaming in — wait a second.");
    };
    let now = g.now_ms();
    match sc.stage {
        KidnapStage::BoardAndFlyToVcia => {
            // Ensure Boss is inside rear passenger cabin seat (NEVER co-pilot cockpit 0!), then park cleanly at VCIA apron!
            if me.vehicle().ok().flatten().map(|v| v.address()) != Some(jet.address()) {
                let pass_seats = jet.passenger_seats().unwrap_or(8) as usize;
                let _ = me.put_in_vehicle(&jet, boss_cabin_seat(pass_seats));
            }
            let gz = crate::resolve_ground_z(g, sc.vcia_pos.x, sc.vcia_pos.y, sc.vcia_pos.z + 25.0);
            let park = Vec3::new(sc.vcia_pos.x, sc.vcia_pos.y, gz + 1.2);
            let _ = jet.set_position(park);
            let _ = jet.set_heading(sc.vcia_hdg);
            let _ = jet.set_velocity(Vec3::ZERO);
            sc.stage = KidnapStage::VciaSenatorBoarding;
            sc.stage_ms = now;
            drop(st);
            let _ = crate::cs_subtitle(
                g,
                "Vega: Touchdown at VCIA apron — C. Leek's transponder spoof cleared us. Senator Armstrong is walking out from the VIP terminal now.",
                5_000,
            );
            crate::cs_notify(g, "Arrived at VCIA apron — Senator Armstrong is approaching the Private Jet!")
        }
        KidnapStage::ClimbToDropZone => {
            let gz = crate::resolve_ground_z(g, sc.drop_zone.x, sc.drop_zone.y, sc.drop_zone.z + 40.0);
            let cruise = Vec3::new(sc.drop_zone.x - 160.0, sc.drop_zone.y - 160.0, gz + 420.0);
            let hdg = crate::heading_toward(cruise, sc.drop_zone);
            let (s, c) = sin_cos(hdg);
            let _ = jet.set_position(cruise);
            let _ = jet.set_heading(hdg);
            let _ = jet.set_engine_on(true, true, false);
            let _ = jet.set_velocity(Vec3::new(-s * 48.0, c * 48.0, 0.0));
            sc.stage = KidnapStage::MidairPitch;
            sc.stage_ms = now;
            sc.pitch_step = 0;
            sc.wide_circle_progress = 0.0;
            sc.wide_circle_callout_done = false;
            sc.circle_wps.clear();
            drop(st);
            crate::cs_notify(g, "Cruising at 420 m over the Drop Zone — time to break the news to Senator Armstrong!")
        }
        _ => {
            drop(st);
            crate::cs_notify(g, "Skip Flight is only available during the VCIA approach or climb to the Drop Zone.")
        }
    }
}

/// Toggle Cabin View vs Outside 3rd-Person Orbit Camera during the Private Jet sequence!
pub(crate) fn action_toggle_kidnap_cam(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    let Some(ref mut sc) = st.skyfall_kidnap else {
        drop(st);
        return crate::cs_notify(g, "Not currently aboard the Operation Skyfall Private Jet.");
    };
    sc.outside_cam_enabled = !sc.outside_cam_enabled;
    let out = sc.outside_cam_enabled;
    drop(st);
    crate::cs_notify(
        g,
        if out {
            "Private Jet camera: Outside 3rd-person orbit."
        } else {
            "Private Jet camera: Interior cabin view."
        },
    )
}

/// Manual Sticky-Bomb Detonation button: blows the Private Jet midair on demand once the sticky
/// bomb is armed (forcing immediate chute bailout for any crew/Senator still aboard first!).
pub(crate) fn action_detonate_kidnap_jet(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    let now = g.now_ms();
    let Some(mut sc) = st.skyfall_kidnap.take() else {
        drop(st);
        return crate::cs_notify(g, "No armed sticky bomb on a Private Jet right now.");
    };
    if sc.stage != KidnapStage::StickyBombAndBailout || sc.bomb_armed_ms == 0 {
        st.skyfall_kidnap = Some(sc);
        drop(st);
        return crate::cs_notify(g, "Wait until the cabin sticky bomb is armed over the Drop Zone!");
    }
    if sc.jet_detonated {
        st.skyfall_kidnap = Some(sc);
        drop(st);
        return crate::cs_notify(g, "The Private Jet has already been detonated midair!");
    }
    if !sc.bailout_pushed {
        push_everyone_out_with_chutes(g, &mut sc, now);
    }
    detonate_kidnap_jet_midair(g, &mut sc);
    sc.stage = KidnapStage::ParachuteAndSurrender;
    sc.stage_ms = now;
    st.skyfall_kidnap = Some(sc);
    drop(st);
    crate::cs_notify(g, "BOOM! Sticky bomb detonated — the Private Jet is burning out of the sky! Land at the Drop Zone!")
}

// -------------------------------------------------------------------------------------------------
// 1 Hz Master Tick: Background Timers + Live Part 1 + Live Part 2
// -------------------------------------------------------------------------------------------------

pub(crate) fn tick_skyfall(g: &Game<'_>, st: &mut ModState, now: u64) {
    // 0. First-time unlock notification once ALL 4 prerequisites are satisfied!
    let prereqs = evaluate_skyfall_prereqs(st);
    if prereqs.all_met() && !st.skyfall.unlock_notified && !st.inbox.iter().any(|m| m.body.contains("Operation Skyfall")) {
        st.skyfall.unlock_notified = true;
        st.auto_open_inbox = true;
        specialists::push_inbox(
            st,
            "Syndicate Manager",
            1,
            "Boss — we've got the Lazer, Viktor, C. Leek, and our Private Jet. We're ready for the biggest score in Leonida: Operation Skyfall (take out Mile Zero's jets, then snatch Senator Armstrong midair!). Open High-Risk Ops or call the Manager SUV.",
            specialists::MsgAction::OpenHeists,
        );
        st.push_log(String::from("[SKYFALL] Unlocked Operation Skyfall — all 4 prerequisites met!"));
        save_store(g, st);
        crate::cs_notify_or_defer(
            g,
            st,
            String::from("OPERATION SKYFALL UNLOCKED! Check High-Risk Ops or call the Manager SUV!"),
        );
    }

    // 1. Complete Viktor's Jet Crew MiG Flight Training timer -> permanent `ELITE_OP_JET_PILOT`!
    if st.skyfall.jet_training_end_min > 0 && st.clock.minutes >= st.skyfall.jet_training_end_min {
        let ids = core::mem::take(&mut st.skyfall.jet_training_ids);
        st.skyfall.jet_training_end_min = 0;
        let mut grad_names = Vec::new();
        for sid in ids {
            if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == sid) {
                s.elite_ops |= ELITE_OP_JET_PILOT;
                if matches!(s.status, SoldierStatus::OnMission { .. }) {
                    s.status = SoldierStatus::Available;
                }
                grad_names.push(s.codename.clone());
            }
        }
        let total = count_jet_pilots(&st.soldiers) as u8;
        st.skyfall.jet_crew_trained_count = st.skyfall.jet_crew_trained_count.max(total).max(1);
        let msg = format!(
            "Jet Crew graduated ({})! Standing Jet Crew ({} pilots) now active — Jet Diversion (P-996 LAZER) permanently unlocked!",
            if grad_names.is_empty() { String::from("pilots") } else { grad_names.join(", ") },
            st.skyfall.jet_crew_trained_count
        );
        st.push_log(format!("[SKYFALL] {msg}"));
        specialists::push_inbox(st, "Viktor (Soviet Connection)", 2, msg.clone(), specialists::MsgAction::OpenHeists);
        save_store(g, st);
        crate::cs_notify_or_defer(g, st, msg);
    }

    // 2. Resolve Jet Crew Part 1 timed airbase strike sortie (with rookie failure & High-Stakes Lazer risk!).
    if st.skyfall.jet_sortie_end_min > 0 && st.clock.minutes >= st.skyfall.jet_sortie_end_min {
        let ids = core::mem::take(&mut st.skyfall.jet_sortie_pilot_ids);
        st.skyfall.jet_sortie_end_min = 0;
        let odds = jet_crew_strike_odds(ids.len().max(1), st.skyfall.jet_crew_sorties, st.specialists.soviet_hired);
        let roll = (mix64(now ^ st.clock.minutes ^ 0x5F1A_1101) % 100) as u32;
        st.skyfall.jet_crew_sorties = st.skyfall.jet_crew_sorties.saturating_add(1);
        for sid in &ids {
            if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == *sid) {
                if matches!(s.status, SoldierStatus::OnMission { .. }) {
                    s.status = SoldierStatus::Available;
                }
                if roll < odds {
                    s.missions_done = s.missions_done.saturating_add(1);
                }
            }
        }
        if roll < odds {
            st.skyfall.part1_done = true;
            st.skyfall.base_jets_destroyed = true;
            // Arm suppression only after player leaves > 800 m from Mile Zero!
            st.skyfall.suppression_armed = false;
            let pay = st.specialists.apply_payout_bonus(SKYFALL_PART1_CREW_BONUS);
            st.dirty_cash = st.dirty_cash.saturating_add(pay as u64);
            st.rep = st.rep.saturating_add(400);
            st.successful_ops = st.successful_ops.saturating_add(1);
            let msg = format!(
                "Part 1 COMPLETE! Your Jet Crew wiped out Mile Zero's fighters (+{} Dirty Cash)! Part 2 (Senator Armstrong Kidnapping) is now open!",
                fmt_money(pay as u64)
            );
            st.push_log(format!("[SKYFALL] {msg}"));
            save_store(g, st);
            crate::cs_notify_or_defer(g, st, msg);
        } else {
            // Rookie failure! 55% chance the Lazer was shot down -> High-Stakes Lazer Loss Rule!
            let lost_lazer = (mix64(now ^ 0xDEAD_1A2E) % 100) < 55;
            if lost_lazer && apply_high_stakes_lazer_loss(st, true) {
                let msg = String::from(
                    "Part 1 FAILED! Your rookie Jet Crew took SAM fire over Mile Zero and LOST your P-996 LAZER! Ownership revoked — redo the Military Jet Heist to get another Lazer!",
                );
                st.push_log(format!("[SKYFALL] {msg}"));
                save_store(g, st);
                crate::cs_notify_or_defer(g, st, msg);
            } else {
                let msg = String::from(
                    "Part 1 FAILED! Mile Zero's scrambles forced your Jet Crew to abort (your Lazer made it back smoking). Train more pilots or retry!",
                );
                st.push_log(format!("[SKYFALL] {msg}"));
                save_store(g, st);
                crate::cs_notify_or_defer(g, st, msg);
            }
        }
    }

    // 3. Complete Part 2 multi-day prep timer.
    if st.skyfall.active_prep_step != 0 && st.clock.minutes >= st.skyfall.active_prep_end_min {
        let step = st.skyfall.active_prep_step;
        st.skyfall.active_prep_step = 0;
        st.skyfall.active_prep_end_min = 0;
        let label = match step {
            1 => {
                st.skyfall.prep_clearance = true;
                "VCIA Apron Clearance ready!"
            }
            2 => {
                st.skyfall.prep_explosives = true;
                "Cabin Sticky-Bomb Rig & Parachutes ready!"
            }
            _ => {
                st.skyfall.prep_schedule = true;
                "Senator Armstrong Schedule & Terabyte Dirt Dossier ready!"
            }
        };
        st.push_log(format!("[SKYFALL] Part 2 Prep done: {label}"));
        save_store(g, st);
        crate::cs_notify_or_defer(g, st, format!("Operation Skyfall Part 2: {label}"));
    }

    // 4. Live Part 1 Solo Airbase Strike scene.
    tick_airbase_strike_scene(g, st, now);

    // 5. Live Part 2 Senator Armstrong Midair Private-Jet Kidnapping scene.
    tick_kidnap_jet_scene(g, st, now);

    // 5b. v1.0.0-beta.14: Live watchable & followable Dispatched Soldier Sortie (1 Hz manager).
    tick_soldier_sortie_scene(g, st, now);

    // 6. v1.0.0-beta.12: Leave-radius arming gate & per-jet post-Skyfall persistence — NEVER
    // despawns any jet while player is still within 800 m; after leaving > 800 m and revisiting,
    // suppresses ONLY ambient unoccupied Lazers at the exact coordinates of destroyed jets!
    tick_post_skyfall_base_persistence(g, st, now);
}

static LAST_POST_SKYFALL_SWEEP_MS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

fn tick_post_skyfall_base_persistence(g: &Game<'_>, st: &mut ModState, now: u64) {
    if st.skyfall.destroyed_jet_spots.is_empty() || st.skyfall_airbase.is_some() || st.debt_ceiling_scene.is_some() {
        return;
    }
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let dist_from_base = me_pos.distance(MILE_ZERO_BASE);

    // Step A: Arm suppression ONLY once the player has left > 800 m away from Mile Zero!
    if update_suppression_arming(&mut st.skyfall.suppression_armed, true, dist_from_base) {
        save_store(g, st);
        return;
    }
    if !st.skyfall.suppression_armed {
        return;
    }

    // Step B: On future revisits when armed, sweep every 3 s and suppress ONLY ambient jets at
    // the exact recorded coordinates in `destroyed_jet_spots` (leaving untouched jets alone!).
    let last = LAST_POST_SKYFALL_SWEEP_MS.load(core::sync::atomic::Ordering::Relaxed);
    if now.saturating_sub(last) < 3_000 {
        return;
    }
    if dist_from_base > 1_250.0 {
        return;
    }
    LAST_POST_SKYFALL_SWEEP_MS.store(now, core::sync::atomic::Ordering::Relaxed);

    let player_veh_addr = me.vehicle().ok().flatten().map(|v| v.address());
    let owned_lazer_addr = st.lazer_world.vehicle.and_then(|h| g.vehicle_from_handle(h)).map(|v| v.address());
    if st.skyfall.cached_fighter_hashes.is_empty() {
        let mut hashes: Vec<u64> = g
            .vehicle_models()
            .iter()
            .filter(|vm| is_base_fighter_name(&vm.label()) || is_base_fighter_name(&vm.name))
            .map(|vm| vm.model.hash())
            .collect();
        let lazer_joaat = viper_rt::hash::joaat("lazer") as u64;
        if !hashes.contains(&lazer_joaat) {
            hashes.push(lazer_joaat);
        }
        st.skyfall.cached_fighter_hashes = hashes;
    }
    let fighter_hashes = &st.skyfall.cached_fighter_hashes;

    for v in g.vehicles() {
        let addr = v.address();
        let is_player_or_owned = player_veh_addr == Some(addr)
            || owned_lazer_addr == Some(addr)
            || crate::empire::is_owned_syndicate_vehicle(g, st, addr);
        let Ok(vp) = v.position() else { continue };
        let is_fighter = v.model().ok().is_some_and(|m| fighter_hashes.contains(&m.hash()));
        let is_occupied = !v.occupants().unwrap_or_default().is_empty();
        if should_suppress_post_skyfall_base_jet(
            st.skyfall.suppression_armed,
            &st.skyfall.destroyed_jet_spots,
            [vp.x, vp.y, vp.z],
            is_fighter,
            is_occupied,
            is_player_or_owned,
        ) {
            let _ = v.delete();
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Part 1 Live Execution: Mile Zero Airbase Strike + Live Fighter Scan + High-Stakes Lazer Guard
// -------------------------------------------------------------------------------------------------

fn tick_airbase_strike_scene(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Some(mut sc) = st.skyfall_airbase.take() else { return };
    let Ok(me) = g.player() else {
        st.skyfall_airbase = Some(sc);
        return;
    };
    let Ok(me_pos) = me.position() else {
        st.skyfall_airbase = Some(sc);
        return;
    };

    // v1.0.0-beta.1: Uniform WASTED fail guard — dying during Skyfall Part 1 immediately fails & cleans up (ZERO payout!).
    if !me.is_alive() {
        cleanup_airbase_scene(g, &mut sc);
        crate::flush_op_notifications(g, st);
        st.push_log(String::from("[SKYFALL] Part 1 FAILED — player went down (WASTED). No payout."));
        save_store(g, st);
        let _ = crate::cs_notify(g, "Operation Skyfall Part 1 FAILED — you went down! No payout.");
        return;
    }

    // Track player's active P-996 LAZER if they climbed into one (or from `lazer_world.jet`).
    if sc.active_lazer.is_none() {
        if let Some(lh) = st.lazer_world.vehicle {
            sc.active_lazer = Some(lh);
        } else if let Ok(Some(v)) = me.vehicle() {
            if let Ok(m) = v.model() {
                if g.vehicle_models().iter().any(|vm| vm.model.hash() == m.hash() && is_base_fighter_name(&vm.label())) {
                    sc.active_lazer = v.handle().ok();
                }
            }
        }
    }

    // HIGH-STAKES LAZER LOSS RULE: if the player's tracked P-996 LAZER is destroyed during Part 1,
    // immediately revoke `st.heist.jet_owned = false` and abort Part 1!
    if let Some(lh) = sc.active_lazer {
        match g.vehicle_from_handle(lh) {
            Some(v) if v.is_alive() => {
                sc.lazer_seen_alive = true;
            }
            _ if sc.lazer_seen_alive => {
                cleanup_airbase_scene(g, &mut sc);
                let revoked = apply_high_stakes_lazer_loss(st, true);
                st.lazer_world.vehicle = None;
                st.lazer_world.placed = false;
                st.lazer_world.requested = false;
                st.push_log(String::from(
                    "[SKYFALL] HIGH-STAKES LOSS: Your P-996 LAZER was destroyed during Part 1! Ownership revoked — redo Military Jet Heist!",
                ));
                save_store(g, st);
                if revoked {
                    crate::cs_notify_or_defer(
                        g,
                        st,
                        String::from("P-996 LAZER DESTROYED IN OPERATION SKYFALL! Ownership LOST — redo the Military Jet Heist to get another!"),
                    );
                }
                return;
            }
            _ => {}
        }
    }

    // Cap Part 1 wanted heat strictly at 5 stars on every tick (no impossible 6-star escape pre-Senator!).
    let _ = natives::set_max_wanted_level(g, 5);
    if me.wanted_level().unwrap_or(0) > 5 {
        let _ = me.set_wanted_level(5);
        let _ = natives::set_max_wanted_level(g, 5);
    }
    tick_aircraft_flares(g, &me, &sc, now);
    tick_wingman_coop(g, &mut sc, me_pos, now);
    if sc.stage == AirbaseStage::DestroyJets {
        tick_parked_jet_homing_assist(g, &sc);
    }

    let dist_base = me_pos.distance(MILE_ZERO_BASE);

    // v1.0.0-beta.25: Always keep the Military Base map marker alive during ApproachBase/DestroyJets!
    if sc.stage != AirbaseStage::EscapeAirspace {
        if sc.base_blip.map_or(true, |b| !g.blip_exists(b)) {
            if let Ok(b) = g.add_blip(SKYFALL_TARGET_BLIP_KIND, MILE_ZERO_BASE) {
                let _ = g.set_blip_style(b, SKYFALL_TARGET_BLIP_STYLE, true);
                let _ = g.set_blip_style(b, BlipType::FLASH, true);
                let _ = g.set_blip_name(b, "Mile Zero Airbase Targets");
                sc.base_blip = Some(b);
            }
        }
        for (sp, sblip, bound) in &mut sc.spot_blips {
            if !*bound && sblip.map_or(true, |b| !g.blip_exists(b)) {
                *sblip = attach_coord_jet_blip(g, *sp, "Mile Zero Fighter");
            }
        }
    }

    // v1.0.0-beta.10: Scan the full active vehicle pool (`g.vehicles()`) across Mile Zero for
    // native military Lazers/fighters, track their live Vehicle entity handles, attach red
    // `BlipType::LOCATION` blips to every target, and guarantee fallback apron spawns if fewer
    // than `target_count` native jets streamed in once inside 450 m!
    if dist_base <= MILE_ZERO_SCAN_RADIUS_M && sc.stage != AirbaseStage::EscapeAirspace {
        if sc.stage == AirbaseStage::ApproachBase {
            sc.stage = AirbaseStage::DestroyJets;
        }
        if dist_base <= 1_050.0 && me.wanted_level().unwrap_or(0) < 4 {
            let _ = me.set_wanted_level(4);
        }
        let player_veh_h = me.vehicle().ok().flatten().and_then(|v| v.handle().ok());
        let catalog = g.vehicle_models();
        let mut fighter_hashes: Vec<u64> = catalog
            .iter()
            .filter(|vm| is_base_fighter_name(&vm.label()) || is_base_fighter_name(&vm.name))
            .map(|vm| vm.model.hash())
            .collect();
        let lazer_joaat = viper_rt::hash::joaat("lazer") as u64;
        if !fighter_hashes.contains(&lazer_joaat) {
            fighter_hashes.push(lazer_joaat);
        }
        for v in g.vehicles() {
            let Ok(vh) = v.handle() else { continue };
            if Some(vh) == sc.active_lazer || Some(vh) == player_veh_h {
                continue;
            }
            if sc.targets.iter().any(|(h, _, _)| *h == vh)
                || sc.scramblers.iter().any(|sj| sj.handle == vh)
                || sc.counted_dead.contains(&vh)
            {
                continue;
            }
            let Ok(vp) = v.position() else { continue };
            if vp.distance(MILE_ZERO_BASE) > 1_250.0 {
                continue;
            }
            // Skip moving/airborne jets AND jets popped onto hangar rooftops (`vp.z > 8.5` when stationary).
            if vp.z > 8.5 || v.velocity().map(|vl| vl.length()).unwrap_or(0.0) > 4.0 {
                continue;
            }
            let is_fighter = v.model().ok().is_some_and(|m| fighter_hashes.contains(&m.hash()));
            if !is_fighter {
                continue;
            }
            // Keep destroyed Mile Zero spots empty if ambient jets try to respawn during the mission.
            if is_spot_near_any([vp.x, vp.y, vp.z], &st.skyfall.destroyed_jet_spots, 14.0) {
                let _ = v.delete();
                continue;
            }
            // Hard cap active base pool at 24 jets so we never pile up 32+ jets!
            if sc.targets.len() + sc.destroyed_count >= SKYFALL_MAX_BASE_POOL {
                continue;
            }
            let hp = v.health().map(|(h, _)| h).unwrap_or(1000.0);
            if v.is_alive() && hp > 0.0 {
                // v1.0.0-beta.25: Enable homing missile lock-on + mission persistence + seat a
                // stationary hostile military pilot (`ARMY`, mutual `Hate` vs `PLAYER`) AND freeze
                // the parked jet in place so it NEVER taxis away while remaining 100% lockable!
                ensure_hostile_target_pilot(g, &mut sc, &v, vh, vp, me_pos);
                let b = attach_hostile_jet_blip(g, &v, "Mile Zero Fighter");
                sc.targets.push((vh, b, false));
                sc.target_last_pos.push((vh, [vp.x, vp.y, vp.z]));
                // Hand off any matching static launch-time spot blip within 14 m to the live vehicle blip!
                handoff_spot_blips(g, &mut sc, [vp.x, vp.y, vp.z]);
            }
        }
        // Fallback guarantee: once inside 450 m, if fewer than `target_count` native jets are
        // present on the base aprons, spawn the remaining target Lazers on FREE verified apron
        // spots (never stacked on occupied/destroyed spots!) and mark them hostile + blipped!
        if dist_base <= 450.0 && !sc.targets_seeded {
            let pool_room = SKYFALL_MAX_BASE_POOL.saturating_sub(sc.targets.len() + sc.destroyed_count);
            let needed = if sc.targets.len() >= sc.target_count || sc.targets.len() >= SKYFALL_MAX_BASE_POOL {
                0
            } else {
                sc.target_count
                    .saturating_sub(sc.targets.len() + sc.destroyed_count)
                    .min(pool_room)
            };
            if needed == 0 {
                sc.targets_seeded = true;
            } else if let Some(lm) = resolve_vehicle_model(g, LAZER_MODELS) {
                let _ = g.request_model(lm);
                if g.is_model_loaded(lm).unwrap_or(false) {
                    let mut occupied: Vec<[f32; 3]> = sc.target_last_pos.iter().map(|(_, p)| *p).collect();
                    occupied.extend(st.skyfall.destroyed_jet_spots.iter().copied());
                    for ov in g.vehicles() {
                        if let Ok(op) = ov.position() {
                            if op.distance(MILE_ZERO_BASE) <= 1_250.0 {
                                occupied.push([op.x, op.y, op.z]);
                            }
                        }
                    }
                    let mut spawned = 0usize;
                    for &(ax, ay, az, ahdg) in MILE_ZERO_APRON_SPOTS {
                        if spawned >= needed {
                            break;
                        }
                        if is_spot_near_any([ax, ay, az], &occupied, 22.0) {
                            continue;
                        }
                        let gz = crate::resolve_ground_z(g, ax, ay, az + 8.0);
                        let sp = Vec3::new(ax, ay, gz + 0.4);
                        if let Ok(v) = g.spawn_vehicle(lm, sp, ahdg) {
                            let _ = v.set_engine_on(false, true, true);
                            if let Ok(vh) = v.handle() {
                                ensure_hostile_target_pilot(g, &mut sc, &v, vh, sp, me_pos);
                                let b = attach_hostile_jet_blip(g, &v, "Mile Zero Fighter");
                                sc.targets.push((vh, b, true));
                                sc.target_last_pos.push((vh, [ax, ay, gz + 0.4]));
                                occupied.push([ax, ay, gz + 0.4]);
                                handoff_spot_blips(g, &mut sc, [ax, ay, gz + 0.4]);
                                spawned += 1;
                            }
                        }
                    }
                    sc.targets_seeded = true;
                }
            }
            // Clear any leftover unbound static spot blips so only active targets stay blipped!
            if sc.targets_seeded {
                for (_, sblip, bound) in &mut sc.spot_blips {
                    *bound = true;
                    if let Some(sb) = sblip.take() {
                        let _ = g.remove_blip(sb);
                    }
                }
            }
        }
        // Lock `target_count` to the user's selected quota (default 12) so streaming jets never inflate it to 22!
        if sc.all_mode && sc.targets_seeded {
            sc.target_count = sc.target_count.clamp(1, SKYFALL_MAX_BASE_POOL);
        }
    }

    // Airborne defender waves: 2 waves of 2 scramblers (max 2 chasing at a time), spawned only
    // from unobstructed runway-facing spots and routed through a high climb-out gate first!
    if sc.stage == AirbaseStage::DestroyJets && dist_base <= 950.0 {
        let mut active_scramblers = Vec::with_capacity(sc.scramblers.len());
        let prev_scramblers = core::mem::take(&mut sc.scramblers);
        for mut sj in prev_scramblers {
            let Some(v) = g.vehicle_from_handle(sj.handle) else {
                if let Some(b) = sj.blip.take() {
                    let _ = g.remove_blip(b);
                }
                continue;
            };
            if !v.is_alive() {
                if let Some(b) = sj.blip.take() {
                    let _ = g.remove_blip(b);
                }
                if !sc.counted_dead.contains(&sj.handle) {
                    sc.counted_dead.push(sj.handle);
                    sc.destroyed_count = sc.destroyed_count.saturating_add(1);
                    let _ = crate::cs_subtitle(
                        g,
                        &format!(
                            "Defender splashed! Skyfall Targets Destroyed: {} / {}.",
                            sc.destroyed_count, sc.target_count
                        ),
                        3_200,
                    );
                }
                continue;
            }
            let _ = natives::set_vehicle_allow_homing_lockon(g, &v, true);
            if let (Some(pilot), Ok(vp)) = (sj.pilot.and_then(|ph| g.ped_from_handle(ph)), v.position()) {
                if sj.climbing {
                    if vp.distance(sj.climb_gate) <= 95.0 || vp.z >= sj.climb_gate.z - 25.0 {
                        sj.climbing = false;
                        sj.attack_started_ms = now;
                        sj.last_ai_ms = 0;
                    }
                } else if sj.break_until_ms > 0 {
                    if now >= sj.break_until_ms || vp.distance(sj.break_gate) <= 130.0 {
                        sj.break_until_ms = 0;
                        sj.attack_started_ms = now;
                        sj.last_ai_ms = 0;
                    }
                } else if now.saturating_sub(sj.attack_started_ms) >= 4_500 {
                    // Peel off cleanly to a distant 650 m break-away gate for 9 s so the player has breathing room.
                    let hdg = v.heading().unwrap_or(0.0) + 1.35;
                    let (bs, bc) = sin_cos(hdg);
                    sj.break_gate = Vec3::new(
                        me_pos.x - bs * 650.0,
                        me_pos.y + bc * 650.0,
                        (me_pos.z + 125.0).max(170.0),
                    );
                    sj.break_until_ms = now.saturating_add(9_000);
                    sj.last_ai_ms = 0;
                }
                if now.saturating_sub(sj.last_ai_ms) >= 2_500 {
                    sj.last_ai_ms = now;
                    let (goal, spd) = if sj.climbing {
                        (sj.climb_gate, 68.0)
                    } else if sj.break_until_ms > 0 {
                        (sj.break_gate, 74.0)
                    } else {
                        (me_pos + Vec3::new(0.0, 0.0, 25.0), 76.0)
                    };
                    let _ = natives::plane_mission_goto(g, &pilot, &v, goal, spd);
                }
            }
            active_scramblers.push(sj);
        }
        sc.scramblers = active_scramblers;

        let max_total_scramblers = SKYFALL_SCRAMBLER_WAVES * SKYFALL_SCRAMBLERS_PER_WAVE;
        // Unified targets & defenders: scramble ALREADY-PARKED blipped target jets off the runway
        // (ZERO frozen mid-air spawns!), keeping counter logic 100% consistent!
        if sc.scramblers.is_empty() && sc.scramblers_spawned < max_total_scramblers {
            let mut wave_spawned = 0usize;
            for &(vh, _, _) in &sc.targets {
                if wave_spawned >= SKYFALL_SCRAMBLERS_PER_WAVE || sc.scramblers_spawned >= max_total_scramblers {
                    break;
                }
                if sc.scramblers.iter().any(|sj| sj.handle == vh) {
                    continue;
                }
                let Some(v) = g.vehicle_from_handle(vh) else { continue };
                if !v.is_alive() {
                    continue;
                }
                let Ok(vp) = v.position() else { continue };
                let ahdg = v.heading().unwrap_or(0.0);
                let (s, c) = sin_cos(ahdg);
                let climb_gate = Vec3::new(vp.x - s * 450.0, vp.y + c * 450.0, vp.z + 140.0);
                let _ = natives::freeze_entity(g, vh, false);
                let _ = natives::set_vehicle_handbrake(g, &v, false);
                let _ = v.set_engine_on(true, true, false);
                let _ = natives::set_vehicle_allow_homing_lockon(g, &v, true);
                let pilot_h = v.driver().ok().flatten().and_then(|p| {
                    natives::configure_vehicle_gunner(g, &p, 75);
                    let _ = natives::plane_mission_goto(g, &p, &v, climb_gate, 62.0);
                    p.handle().ok()
                });
                let Some(pilot_h) = pilot_h else { continue };
                sc.scramblers.push(ScramblerJet {
                    handle: vh,
                    pilot: Some(pilot_h),
                    blip: None, // target blip is already attached on `sc.targets`!
                    climb_gate,
                    climbing: true,
                    attack_started_ms: 0,
                    break_until_ms: 0,
                    break_gate: climb_gate,
                    last_ai_ms: now,
                });
                sc.scramblers_spawned += 1;
                wave_spawned += 1;
            }
            if wave_spawned > 0 {
                let wave_no = (sc.scramblers_spawned + SKYFALL_SCRAMBLERS_PER_WAVE - 1) / SKYFALL_SCRAMBLERS_PER_WAVE;
                let _ = crate::cs_subtitle(
                    g,
                    &format!("Warning: Mile Zero scrambled defender wave {wave_no}/{SKYFALL_SCRAMBLER_WAVES}!"),
                    3_800,
                );
            }
        }
    }

    // v0.9.4: Check which tracked native Mile Zero fighters were genuinely destroyed
    // (`!is_alive()` OR `health <= 0.0`), never double-counting or counting far-away stream-outs!
    let near_base = dist_base <= MILE_ZERO_SCAN_RADIUS_M;
    let mut alive_targets = Vec::with_capacity(sc.targets.len());
    let mut newly_killed = 0usize;
    if sc.stage == AirbaseStage::DestroyJets {
        let lazer_joaat = viper_rt::hash::joaat("lazer") as u64;
        for v in g.vehicles() {
            let Ok(vh) = v.handle() else { continue };
            if Some(vh) == sc.active_lazer || sc.counted_dead.contains(&vh) {
                continue;
            }
            if v.model().ok().map(|m| m.hash()) != Some(lazer_joaat) {
                continue;
            }
            let Ok(vp) = v.position() else { continue };
            if vp.distance(MILE_ZERO_BASE) > 2_000.0 {
                continue;
            }
            let hp = v.health().map(|(h, _)| h).unwrap_or(1000.0);
            if !v.is_alive() || hp <= 0.0 {
                sc.counted_dead.push(vh);
                sc.destroyed_count = sc.destroyed_count.saturating_add(1);
                newly_killed += 1;
            } else if vp.z > 25.0
                && !sc.targets.iter().any(|(h, _, _)| *h == vh)
                && !sc.scramblers.iter().any(|sj| sj.handle == vh)
                && vp.distance(me_pos) > 450.0
            {
                // Suppress distant untracked vanilla scrambling Lazers so our runway defenders own the sky.
                let _ = v.delete();
            }
        }
    }
    let prev_targets = core::mem::take(&mut sc.targets);
    for (vh, mut blip, spawned_by_us) in prev_targets {
        if let Some(v) = g.vehicle_from_handle(vh) {
            let cur_pos = v.position().ok().map(|p| [p.x, p.y, p.z]);
            if let Some(cp) = cur_pos {
                if let Some(entry) = sc.target_last_pos.iter_mut().find(|(h, _)| *h == vh) {
                    entry.1 = cp;
                } else {
                    sc.target_last_pos.push((vh, cp));
                }
            }
            let hp = v.health().map(|(h, _)| h).unwrap_or(1000.0);
            if !is_skyfall_target_destroyed(true, v.is_alive(), hp, near_base) {
                if let Some(cp) = cur_pos {
                    let vp = Vec3::new(cp[0], cp[1], cp[2]);
                    if v.driver().ok().flatten().is_none() && vp.distance(me_pos) <= 750.0 {
                        ensure_hostile_target_pilot(g, &mut sc, &v, vh, vp, me_pos);
                    }
                }
                if blip.map_or(true, |b| !g.blip_exists(b)) {
                    blip = attach_hostile_jet_blip(g, &v, "Mile Zero Fighter");
                }
                alive_targets.push((vh, blip, spawned_by_us));
                continue;
            }
            // Confirmed destroyed!
            if let Some(b) = blip {
                let _ = g.remove_blip(b);
            }
            let _ = natives::freeze_entity(g, vh, false);
            if !sc.counted_dead.contains(&vh) {
                sc.counted_dead.push(vh);
                sc.destroyed_count = sc.destroyed_count.saturating_add(1);
                newly_killed += 1;
                // v1.0.0-beta.12: Record ONLY this specific destroyed jet's coordinates so ONLY
                // the jets you actually destroyed stop spawning on future revisits!
                let dead_pos = cur_pos.or_else(|| {
                    sc.target_last_pos.iter().find(|(h, _)| *h == vh).map(|(_, p)| *p)
                });
                if let Some(dp) = dead_pos {
                    record_destroyed_jet_spot(&mut st.skyfall.destroyed_jet_spots, dp);
                    for (sp, sblip, bound) in &mut sc.spot_blips {
                        if !*bound {
                            let dx = sp[0] - dp[0];
                            let dy = sp[1] - dp[1];
                            let dz = sp[2] - dp[2];
                            if (dx * dx + dy * dy + dz * dz) <= 14.0 * 14.0 {
                                *bound = true;
                                if let Some(sb) = sblip.take() {
                                    let _ = g.remove_blip(sb);
                                }
                            }
                        }
                    }
                }
            }
        } else {
            // Vehicle handle streamed out / despawned — remove stale blip without inflating kill count!
            if let Some(b) = blip {
                let _ = g.remove_blip(b);
            }
            let _ = natives::freeze_entity(g, vh, false);
        }
    }
    sc.targets = alive_targets;
    // Anti-softlock: if the player destroyed >= 3 native jets and Mile Zero has 0 alive jets left
    // for 6+ seconds, treat the base air wing as wiped out even if fewer than `target_count` spawned!
    if sc.stage == AirbaseStage::DestroyJets && near_base && sc.targets.is_empty() && sc.destroyed_count >= 3 {
        let since = *sc.empty_base_since_ms.get_or_insert(now);
        if now.saturating_sub(since) >= 6_000 {
            sc.target_count = sc.destroyed_count;
        }
    } else {
        sc.empty_base_since_ms = None;
    }

    // v1.0.0-beta.25: NEVER call `g.help_text(...)` in a 3-second loop (that flooded GTA VI's
    // feed queue with 60+ queued notifications that kept popping for 10+ minutes!). Only update an
    // instant non-queued subtitle on actual kill events!
    if newly_killed > 0 {
        sc.last_hud_ms = now;
        let _ = crate::cs_subtitle(
            g,
            &format!(
                "Base fighter splashed! Skyfall Targets Destroyed: {} / {}.",
                sc.destroyed_count, sc.target_count
            ),
            3_600,
        );
    }

    // Transition to Escape Airspace once target quota is met!
    if sc.stage == AirbaseStage::DestroyJets && sc.destroyed_count >= sc.target_count {
        sc.stage = AirbaseStage::EscapeAirspace;
        if let Some(b) = sc.base_blip.take() {
            let _ = g.remove_blip(b);
        }
        for (_, sblip, bound) in &mut sc.spot_blips {
            *bound = true;
            if let Some(sb) = sblip.take() {
                let _ = g.remove_blip(sb);
            }
        }
        let _ = crate::cs_subtitle(
            g,
            "Enough Mile Zero jets destroyed! Lose your wanted level to finish Part 1!",
            4_800,
        );
        let _ = crate::cs_notify(
            g,
            "Enough jets destroyed — escape and lose your wanted level!",
        );
    }

    // Complete Part 1 ONLY once wanted level is completely cleared (0 stars)!
    if sc.stage == AirbaseStage::EscapeAirspace {
        let wanted = me.wanted_level().unwrap_or(0);
        if wanted == 0 {
            let since = *sc.escape_clear_since_ms.get_or_insert(now);
            if now.saturating_sub(since) >= 2_000 {
                cleanup_airbase_scene(g, &mut sc);
                st.skyfall.part1_done = true;
                st.skyfall.base_jets_destroyed = true;
                // v1.0.0-beta.12: Keep suppression DISARMED right when Skyfall completes so ZERO
                // undamaged jets despawn in front of the player; arms automatically once > 800 m away!
                st.skyfall.suppression_armed = false;
                let pay = st.specialists.apply_payout_bonus(SKYFALL_PART1_SOLO_BONUS);
                st.dirty_cash = st.dirty_cash.saturating_add(pay as u64);
                st.rep = st.rep.saturating_add(650);
                st.successful_ops = st.successful_ops.saturating_add(1);
                let msg = format!(
                    "Part 1 COMPLETE! Mile Zero's air wing is grounded (+{} Dirty Cash). Part 2 (Senator Armstrong Private-Jet Kidnapping) is now unlocked!",
                    fmt_money(pay as u64)
                );
                st.push_log(format!("[SKYFALL] {msg}"));
                save_store(g, st);
                crate::cs_notify_or_defer(g, st, msg);
                return;
            }
        } else {
            sc.escape_clear_since_ms = None;
        }
    }

    st.skyfall_airbase = Some(sc);
}

pub(crate) fn cleanup_airbase_scene(g: &Game<'_>, sc: &mut AirbaseStrikeScene) {
    stop_active_flare_effects(g);
    if let Some(b) = sc.wingman_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(wh) = sc.wingman_pilot.take() {
        if let Some(p) = g.ped_from_handle(wh) {
            let _ = p.delete();
        }
    }
    if let Some(wvh) = sc.wingman_veh.take() {
        if let Some(v) = g.vehicle_from_handle(wvh) {
            let _ = v.delete();
        }
    }
    for sj in sc.scramblers.drain(..) {
        if let Some(b) = sj.blip {
            let _ = g.remove_blip(b);
        }
        if let Some(ph) = sj.pilot.and_then(|h| g.ped_from_handle(h)) {
            let _ = ph.delete();
        }
        if let Some(v) = g.vehicle_from_handle(sj.handle) {
            let _ = v.delete();
        }
    }
    if let Some(b) = sc.base_blip.take() {
        let _ = g.remove_blip(b);
    }
    for (_, b, _) in sc.spot_blips.drain(..) {
        if let Some(bl) = b {
            let _ = g.remove_blip(bl);
        }
    }
    let _ = natives::set_max_wanted_level(g, 5);
    sc.target_last_pos.clear();
    for ph in sc.target_pilots.drain(..) {
        if let Some(p) = g.ped_from_handle(ph) {
            let _ = p.delete();
        }
    }
    for (vh, b, spawned_by_us) in sc.targets.drain(..) {
        let _ = natives::freeze_entity(g, vh, false);
        if let Some(bl) = b {
            let _ = g.remove_blip(bl);
        }
        // v0.9.2: Cleanly delete our spawned mission jets on abort/reset so tarmac never accumulates 15+ clipping jets!
        if spawned_by_us {
            if let Some(v) = g.vehicle_from_handle(vh) {
                let _ = v.delete();
            }
        }
    }
}

/// v1.0.0-beta.14: Every-frame (`g.every(0)`) smooth flight controller for the live watchable
/// Dispatched Soldier Sortie! Advances along `skyfall_soldier_path.txt` (or smooth default
/// Wild Hog -> Mile Zero -> Attack Orbit -> RTB timeline) continuously whether the player is
/// flying wingman beside them OR across the map!
pub(crate) fn tick_soldier_sortie_fast(g: &Game<'_>, st: &mut ModState) {
    let Some(ref mut sc) = st.skyfall_soldier_sortie else { return };
    if sc.finished {
        return;
    }
    let now = g.now_ms();
    let dt_ms = now.saturating_sub(sc.last_frame_ms).clamp(1, 50);
    sc.last_frame_ms = now;
    let dt_s = (dt_ms as f32) * 0.001;
    sc.playback_t_ms += dt_ms as f32;

    let (target_pos, target_vel, target_hdg, finished) = if let Some(ref rec) = sc.recorded_path {
        if let Some((s, e)) = rec.sortie_full_range() {
            if let Some(pose) = flight_path::sample_segment_spline(&rec.samples, s, e, sc.playback_t_ms, false) {
                (pose.pos, pose.vel, pose.heading, pose.finished)
            } else {
                let (p, v, h, _) = evaluate_default_sortie_pose(sc.playback_t_ms, sc.total_dur_ms);
                (p, v, h, sc.playback_t_ms >= sc.total_dur_ms)
            }
        } else {
            let (p, v, h, _) = evaluate_default_sortie_pose(sc.playback_t_ms, sc.total_dur_ms);
            (p, v, h, sc.playback_t_ms >= sc.total_dur_ms)
        }
    } else {
        let (p, v, h, _) = evaluate_default_sortie_pose(sc.playback_t_ms, sc.total_dur_ms);
        (p, v, h, sc.playback_t_ms >= sc.total_dur_ms)
    };

    sc.sim_pos = target_pos;
    sc.sim_hdg = target_hdg;
    if finished {
        sc.finished = true;
    }

    if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
        if jet.is_alive() {
            if let Ok(jp) = jet.position() {
                // v1.0.0-beta.19: Zero-stutter physics steering — NEVER calls set_heading or set_position!
                flight_path::drive_aircraft_smooth_physics(
                    g,
                    &jet,
                    jp,
                    target_pos,
                    target_vel,
                    target_hdg,
                    false,
                    135.0,
                );
            }
        }
    }
}

/// v1.0.0-beta.14: 1 Hz manager for live Soldier Sortie — spawns/streams the soldier's P-996 LAZER
/// when player is within 1,200 m, updates map blip when far away, plays radio callouts, detonates
/// tracked Mile Zero jets during `attack_run` (recording `destroyed_jet_spots`!), and completes!
fn tick_soldier_sortie_scene(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Some(mut sc) = st.skyfall_soldier_sortie.take() else { return };
    let Ok(me) = g.player() else {
        st.skyfall_soldier_sortie = Some(sc);
        return;
    };
    let me_pos = me.position().unwrap_or(sc.sim_pos);
    let dist_me = me_pos.distance(sc.sim_pos);

    // 1. Spawn live P-996 LAZER + soldier pilot if player is within streaming range (< 1,200 m).
    if dist_me <= 1_200.0 && sc.jet.and_then(|h| g.vehicle_from_handle(h)).is_none() {
        if let Some(lm) = resolve_vehicle_model(g, LAZER_MODELS) {
            let _ = g.request_model(lm);
            let pm = Model::from_hash(sc.pilot_model_hash);
            let _ = g.request_model(pm);
            if g.is_model_loaded(lm).unwrap_or(false) {
                if let Ok(jet) = g.spawn_vehicle(lm, sc.sim_pos, sc.sim_hdg) {
                    let _ = jet.set_engine_on(true, true, false);
                    let _ = paint(st, &jet);
                    if let Ok(jh) = jet.handle() {
                        sc.jet = Some(jh);
                        if let Some(old_b) = sc.blip.take() {
                            let _ = g.remove_blip(old_b);
                        }
                        if let Ok(b) = g.add_blip_on_vehicle(BlipType::LOCATION, &jet) {
                            let _ = g.set_blip_style(b, BlipType::BLUE, true);
                            let _ = g.set_blip_name(b, &format!("Skyfall Sortie: {}", sc.pilot_name));
                            sc.blip = Some(b);
                        }
                        let use_pm = if g.is_model_loaded(pm).unwrap_or(false) {
                            pm
                        } else {
                            pick_loaded_pilot_model(g)
                        };
                        if let Ok(p) = g.spawn_ped(use_pm, sc.sim_pos + Vec3::new(0.0, 0.0, 2.0), sc.sim_hdg) {
                            crate::make_crew(g, &p);
                            natives::keep_calm(g, &p);
                            let _ = p.put_in_vehicle(&jet, Seat::Driver);
                            sc.pilot = p.handle().ok();
                        }
                    }
                }
            }
        }
    } else if dist_me > 1_200.0 {
        // Keep map blip tracking `sim_pos` across Leonida when player stays far away!
        if let Some(old_b) = sc.blip.take() {
            let _ = g.remove_blip(old_b);
        }
        if let Ok(b) = g.add_blip(BlipType::LOCATION, sc.sim_pos) {
            let _ = g.set_blip_style(b, BlipType::BLUE, true);
            let _ = g.set_blip_name(b, &format!("Skyfall Sortie: {}", sc.pilot_name));
            sc.blip = Some(b);
        }
    }

    // 2. Radio callouts & live Mile Zero airstrike hits during `attack_run` window!
    let in_attack = sc.playback_t_ms >= sc.attack_window_ms.0 && sc.playback_t_ms <= sc.attack_window_ms.1;
    if sc.radio_stage == 0 && sc.playback_t_ms >= 3_000.0 {
        sc.radio_stage = 1;
        let _ = crate::cs_subtitle(
            g,
            &format!("{}: Wheels up from Wild Hog — inbound to Mile Zero. Form up on my wing if you want a front-row seat!", sc.pilot_name),
            4_500,
        );
    } else if sc.radio_stage == 1 && in_attack {
        sc.radio_stage = 2;
        let _ = crate::cs_subtitle(
            g,
            &format!("{}: Feet dry over Mile Zero — rolling in hot on the parked Lazers!", sc.pilot_name),
            4_500,
        );
    } else if sc.radio_stage == 2 && sc.playback_t_ms > sc.attack_window_ms.1 {
        sc.radio_stage = 3;
        let _ = crate::cs_subtitle(
            g,
            &format!("{}: Targets splashed ({}/{})! Breaking off — RTB to Wild Hog!", sc.pilot_name, sc.targets_hit.max(sc.target_quota), sc.target_quota),
            4_500,
        );
    }

    // Actually blow up nearby native Mile Zero fighters during the attack run when streamed in!
    if in_attack && sc.targets_hit < sc.target_quota && now.saturating_sub(sc.last_strike_ms) >= 4_500 {
        sc.last_strike_ms = now;
        let player_veh_addr = me.vehicle().ok().flatten().map(|v| v.address());
        let sortie_jet_addr = sc.jet.and_then(|h| g.vehicle_from_handle(h)).map(|v| v.address());
        let mut fighter_hashes: Vec<u64> = g
            .vehicle_models()
            .iter()
            .filter(|vm| is_base_fighter_name(&vm.label()) || is_base_fighter_name(&vm.name))
            .map(|vm| vm.model.hash())
            .collect();
        let lazer_joaat = viper_rt::hash::joaat("lazer") as u64;
        if !fighter_hashes.contains(&lazer_joaat) {
            fighter_hashes.push(lazer_joaat);
        }
        let mut hit_live = false;
        for v in g.vehicles() {
            let addr = v.address();
            if Some(addr) == player_veh_addr || Some(addr) == sortie_jet_addr {
                continue;
            }
            if !v.is_alive() {
                continue;
            }
            let Ok(vp) = v.position() else { continue };
            if vp.distance(MILE_ZERO_BASE) > 1_250.0 {
                continue;
            }
            if v.model().ok().is_some_and(|m| fighter_hashes.contains(&m.hash())) {
                let _ = g.add_explosion(vp, EXPLOSION_PLANE, 2.8, true, false, 0.8);
                record_destroyed_jet_spot(&mut st.skyfall.destroyed_jet_spots, [vp.x, vp.y, vp.z]);
                sc.targets_hit += 1;
                hit_live = true;
                break;
            }
        }
        if !hit_live {
            // Player is out of streaming range — advance simulated strike count cleanly!
            sc.targets_hit += 1;
        }
    }

    // 3. Complete live sortie cleanly on RTB!
    if sc.finished {
        let pilot_name = sc.pilot_name.clone();
        cleanup_soldier_sortie_scene(g, &mut sc);
        // Clear pending game-clock sortie timer & release pilots back to Available!
        let ids = core::mem::take(&mut st.skyfall.jet_sortie_pilot_ids);
        st.skyfall.jet_sortie_end_min = 0;
        st.skyfall.jet_crew_sorties = st.skyfall.jet_crew_sorties.saturating_add(1);
        for sid in &ids {
            if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == *sid) {
                if matches!(s.status, SoldierStatus::OnMission { .. }) {
                    s.status = SoldierStatus::Available;
                }
                s.missions_done = s.missions_done.saturating_add(1);
            }
        }
        st.skyfall.part1_done = true;
        st.skyfall.base_jets_destroyed = true;
        st.skyfall.suppression_armed = false;
        let pay = st.specialists.apply_payout_bonus(SKYFALL_PART1_CREW_BONUS);
        st.dirty_cash = st.dirty_cash.saturating_add(pay as u64);
        st.rep = st.rep.saturating_add(400);
        st.successful_ops = st.successful_ops.saturating_add(1);
        let msg = format!(
            "Part 1 COMPLETE! {pilot_name} returned safely from Mile Zero (+{} Dirty Cash)! Part 2 (Senator Armstrong Kidnapping) is now open!",
            fmt_money(pay as u64)
        );
        st.push_log(format!("[SKYFALL] {msg}"));
        save_store(g, st);
        crate::cs_notify_or_defer(g, st, msg);
        return;
    }

    st.skyfall_soldier_sortie = Some(sc);
}

// -------------------------------------------------------------------------------------------------
// Part 2 Live Execution: Senator Armstrong Midair Private-Jet Kidnapping (Full Midair Version!)
// -------------------------------------------------------------------------------------------------

/// v1.0.0-beta.13: Every-frame (`g.every(0)`) smooth Hybrid Flight Autopilot for Skyfall Part 2!
/// - Zero 10 Hz jitter & zero teleport-into-air: uses real frame `dt`, Catmull-Rom spline playback
///   when `skyfall_flight_path.txt` is loaded (or smooth runway acceleration roll -> rotation ->
///   glideslope -> 280 m banked holding circle by default).
/// - Real Pilot AI traffic handling: proactive off-screen ATC clearance (450–900 m out), live
///   **ATC Go-Around** if the active VCIA runway is blocked in view (NO weird pop-despawning!),
///   and smooth **Taxiing Obstacle Yield** on the ramp!
pub(crate) fn tick_kidnap_jet_fast(g: &Game<'_>, st: &mut ModState) {
    let Some(ref mut sc) = st.skyfall_kidnap else { return };
    if !sc.jet_settled || sc.jet_detonated {
        return;
    }
    let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) else { return };
    let Ok(jp) = jet.position() else { return };
    let now = g.now_ms();
    let dt_ms = now.saturating_sub(sc.last_frame_ms).clamp(1, 50);
    sc.last_frame_ms = now;
    let dt_s = (dt_ms as f32) * 0.001;

    // Reset segment waypoint/playback state when advancing between major flight stages.
    if sc.playback_stage != sc.stage {
        sc.playback_stage = sc.stage;
        sc.playback_t_ms = 0.0;
        sc.roll_speed = 0.0;
        sc.go_around_active = false;
        sc.wp_idx = 0;
        sc.last_ai_wp_ms = 0;
    }

    // Suppress wanted heat and VCIA airport trespassing suspicion across ALL Part 2 stages.
    // Cleanly restored in `cleanup_kidnap_scene` on completion, failure, or abort.
    sc.vcia_clearance_active = true;
    let _ = natives::set_max_wanted_level(g, 0);
    if let Ok(me) = g.player() {
        let _ = natives::set_police_ignore_player(g, &me, true);
        let _ = natives::set_wanted_ignore_crimes(g, &me, true);
        if me.wanted_level().unwrap_or(0) > 0 {
            let _ = me.clear_wanted_level();
        }
    }

    let jet_addr = jet.address();
    let cur_hdg = jet.heading().unwrap_or(empire::AIRSTRIP_HEADING);

    // Helper: gather nearby non-self vehicles for live ATC Go-Around / Taxi Yield checks.
    let gather_obstacles = |radius_m: f32| -> Vec<Vec3> {
        let mut obs = Vec::new();
        for v in g.vehicles() {
            if v.address() == jet_addr {
                continue;
            }
            if let Ok(vp) = v.position() {
                if vp.distance(jp) <= radius_m {
                    obs.push(vp);
                }
            }
        }
        obs
    };

    let hag_now = natives::vehicle_height_above_ground(g, &jet).unwrap_or(0.0);
    let sync_gear = |gear_state: &mut i32, on_ground: bool, phase_id: u8| {
        let mut want = flight_path::desired_landing_gear_state(hag_now, on_ground, phase_id);
        // Ensure gear retracts cleanly once safely airborne outside landing approach.
        if !on_ground && hag_now >= 35.0 && phase_id != FlightPhase::LandingSequence.id() {
            want = 1; // Retracted
        }
        if want != *gear_state {
            *gear_state = want;
            let _ = natives::control_landing_gear(g, &jet, want);
        }
    };

    // v1.0.0-beta.22: Fluid zero-stutter physics steering — NEVER calls `set_heading` or `set_position`,
    // and keeps continuous `max_spd = 115.0` across ground/air (NO 115 -> 58 m/s touchdown wall slam!).
    let apply_spline_pose = |pose: flight_path::FlightPlaybackPose, gear_state: &mut i32| {
        flight_path::drive_aircraft_smooth_physics(
            g,
            &jet,
            jp,
            pose.pos,
            pose.vel,
            pose.heading,
            pose.on_ground,
            115.0,
        );
        sync_gear(gear_state, pose.on_ground, pose.phase_id);
    };

    match sc.stage {
        KidnapStage::BoardAndFlyToVcia => {
            let boss_in = g
                .player()
                .ok()
                .is_some_and(|m| m.vehicle().ok().flatten().is_some_and(|v| v.address() == jet_addr));
            if !boss_in {
                // Keep parked Private Jet 100% stationary with engines OFF until Boss boards!
                let _ = jet.set_engine_on(false, true, true);
                let _ = jet.set_velocity(Vec3::ZERO);
                return;
            }

            let vdx = sc.vcia_pos.x - jp.x;
            let vdy = sc.vcia_pos.y - jp.y;
            let flat_vcia = sqrt_f32(vdx * vdx + vdy * vdy);

            // 1. Proactive Off-Screen ATC Runway Clearance (450–900 m out — invisible to player!).
            if !sc.offscreen_atc_done && flat_vcia <= 900.0 && flat_vcia >= 450.0 {
                sc.offscreen_atc_done = true;
                for v in g.vehicles() {
                    if v.address() == jet_addr {
                        continue;
                    }
                    if let Ok(vp) = v.position() {
                        if vp.distance(sc.vcia_pos) <= 120.0 && vp.distance(jp) >= 420.0 {
                            let is_unoccupied = v.occupants().unwrap_or_default().is_empty();
                            if is_unoccupied {
                                let _ = v.delete();
                            } else {
                                // Nudge airborne/taxiing ambient traffic smoothly up and away off-screen.
                                let _ = v.set_velocity(Vec3::new(0.0, 0.0, 18.0));
                            }
                        }
                    }
                }
            }

            // 2. Live ATC Go-Around execution if active (climb +80 m & circle back — zero pop-despawn!).
            if sc.go_around_active {
                if now >= sc.go_around_until_ms {
                    sc.go_around_active = false;
                    // Re-enter recorded LandingSequence if present!
                    if let Some(ref rec) = sc.recorded_path {
                        if let (Some((start, _)), Some(kf)) =
                            (rec.leg1_range(), rec.keyframe(FlightPhase::LandingSequence))
                        {
                            let t0 = rec.samples[start].t_ms as f32;
                            sc.playback_t_ms = (kf.t_ms as f32 - t0).max(0.0);
                        }
                    }
                } else {
                    let target_hdg = cur_hdg + 0.35;
                    let (s, c) = sin_cos(cur_hdg);
                    flight_path::drive_aircraft_smooth_physics(
                        g,
                        &jet,
                        jp,
                        jp + Vec3::new(-s * 48.0, c * 48.0, 10.0),
                        Vec3::new(-s * 48.0, c * 48.0, 9.5),
                        target_hdg,
                        false,
                        60.0,
                    );
                    sync_gear(&mut sc.gear_state, false, FlightPhase::TakeoffStart.id());
                    return;
                }
            }

            // 3. v1.0.0-beta.28: Smooth Straight-Runway Takeoff + Seamless Forward-Only Closed-Loop
            //    Waypoint Flight along `deidarazika`'s exact recorded `leg1_wps` (ZERO `jp.z < 28 m`
            //    handoff cliff, ZERO unverified TASK_PLANE_MISSION dive/stall, ZERO midair reversing!).
            if !sc.leg1_wps.is_empty() {
                // Smooth monotonic runway roll + positive climb until safely at `hag >= 95 m` so
                // handing off to `plane_mission_goto` NEVER pitches down into the beach/runway!
                if sc.wp_idx == 0 && hag_now < 95.0 && flat_vcia > 400.0 {
                    let _ = natives::set_vehicle_handbrake(g, &jet, false);
                    let _ = jet.set_engine_on(true, true, false);
                    sc.roll_speed = (sc.roll_speed + 6.2 * dt_s).min(62.0);
                    let (s, c) = sin_cos(cur_hdg);
                    let vz = if hag_now >= 10.0 {
                        11.0
                    } else if sc.roll_speed >= 48.0 {
                        7.0
                    } else {
                        0.0
                    };
                    let _ = natives::set_vehicle_forward_speed(g, &jet, sc.roll_speed);
                    let _ = jet.set_velocity(Vec3::new(-s * sc.roll_speed, c * sc.roll_speed, vz));
                    sync_gear(&mut sc.gear_state, hag_now < 6.0, FlightPhase::TakeoffStart.id());
                    return;
                }
                // Advance past initial Wild Hog ground takeoff waypoints once airborne!
                let was_zero = sc.wp_idx == 0;
                while sc.wp_idx + 1 < sc.leg1_wps.len() && sc.leg1_wps[sc.wp_idx].on_ground && sc.leg1_wps[sc.wp_idx].phase_id == FlightPhase::TakeoffStart.id() {
                    sc.wp_idx += 1;
                }
                let (next_idx, finished) = flight_path::advance_forward_waypoint(
                    &sc.leg1_wps,
                    sc.wp_idx,
                    jp,
                    cur_hdg,
                    false,
                );
                sc.wp_idx = next_idx;
                if was_zero {
                    viper::log!(
                        "[skyfall] leg1 liftoff complete: jp=({:.1},{:.1},{:.1}) hag={:.1} spd={:.1} -> wp_idx={}/{}",
                        jp.x, jp.y, jp.z, hag_now, sc.roll_speed, sc.wp_idx, sc.leg1_wps.len()
                    );
                }
                if finished {
                    sc.leg1_finished = true;
                    let _ = jet.set_velocity(Vec3::ZERO);
                    return;
                }
                let wp = sc.leg1_wps[sc.wp_idx.min(sc.leg1_wps.len() - 1)];
                // Live ATC Go-Around check during LandingSequence (< 350 m from VCIA)!
                if wp.phase_id == FlightPhase::LandingSequence.id() && !wp.on_ground {
                    let obs = gather_obstacles(230.0);
                    if flight_path::should_trigger_go_around(jp, cur_hdg, sc.vcia_pos, &obs) {
                        sc.go_around_active = true;
                        sc.go_around_until_ms = now + 9_500;
                        if now.saturating_sub(sc.last_atc_callout_ms) >= 5_000 {
                            sc.last_atc_callout_ms = now;
                            let _ = crate::cs_subtitle(g, "Vega: Traffic on the active runway — executing go-around!", 4_200);
                        }
                        return;
                    }
                }
                // Keep mission Nimbus protected from accidental tree/building clips during flight.
                // Never call `leave_vehicle_with` mid-air here — that kicked the player into freefall!
                // Keep everyone safely seated until the intentional `StickyBombAndBailout` stage.
                let _ = jet.set_invincible(true);
                let used_native = sc.pilot.and_then(|ph| g.ped_from_handle(ph)).is_some_and(|pilot| {
                    if now.saturating_sub(sc.last_ai_wp_ms) < 2_500 {
                        return sc.native_plane_ai_ok;
                    }
                    sc.last_ai_wp_ms = now;
                    let ok = if wp.on_ground {
                        natives::drive_on_roads_flags(g, &pilot, &jet, wp.pos, wp.speed.clamp(8.0, 28.0), 12.0, natives::ROAD_DRIVING_SAFE).is_some()
                    } else if wp.phase_id == FlightPhase::LandingSequence.id() && jp.distance(sc.vcia_pos) <= 450.0 {
                        natives::plane_land(g, &pilot, &jet, wp.pos, sc.vcia_pos)
                            || natives::plane_mission_goto(g, &pilot, &jet, wp.pos, wp.speed.max(38.0))
                    } else {
                        natives::plane_mission_goto(g, &pilot, &jet, wp.pos, wp.speed.max(48.0))
                    };
                    sc.native_plane_ai_ok = ok;
                    ok
                });
                if !used_native {
                    flight_path::drive_forward_waypoint_flight(g, &jet, jp, cur_hdg, wp, jp.distance(sc.vcia_pos), 56.0, dt_s);
                }
                sync_gear(&mut sc.gear_state, wp.on_ground, wp.phase_id);
                return;
            }

            // 4. Default Zero-Jitter Smooth Hybrid Flight Mode (no recorded file yet):
            //    Smooth runway acceleration roll -> rotation at 42 m/s -> climb -> glideslope!
            let hag = natives::vehicle_height_above_ground(g, &jet).unwrap_or(0.0);
            if hag < 4.0 && flat_vcia > 350.0 && sc.roll_speed < 44.0 {
                // Realistic runway takeoff roll along runway heading (ZERO teleport-into-air!)
                let (next_spd, can_rotate) = flight_path::default_takeoff_roll_speed(sc.roll_speed, dt_s);
                sc.roll_speed = next_spd;
                let (s, c) = sin_cos(cur_hdg);
                let vz = if can_rotate { 6.5 } else { 0.0 };
                let _ = jet.set_engine_on(true, true, false);
                let _ = jet.set_velocity(Vec3::new(-s * next_spd, c * next_spd, vz));
                return;
            }

            // Live ATC Go-Around check on default VCIA final approach!
            if flat_vcia <= 350.0 && flat_vcia >= 25.0 && hag >= 6.0 {
                let obs = gather_obstacles(230.0);
                if flight_path::should_trigger_go_around(jp, cur_hdg, sc.vcia_pos, &obs) {
                    sc.go_around_active = true;
                    sc.go_around_until_ms = now + 9_500;
                    if now.saturating_sub(sc.last_atc_callout_ms) >= 5_000 {
                        sc.last_atc_callout_ms = now;
                        let _ = crate::cs_subtitle(
                            g,
                            "Vega: Traffic on the active runway — executing go-around!",
                            4_200,
                        );
                    }
                    return;
                }
            }

            if flat_vcia > 24.0 {
                let gz = engine::ground_z(Vec3::new(sc.vcia_pos.x, sc.vcia_pos.y, sc.vcia_pos.z + 30.0))
                    .unwrap_or(sc.vcia_pos.z);
                let dx = sc.vcia_pos.x - jp.x;
                let dy = sc.vcia_pos.y - jp.y;
                let target_z = if flat_vcia > 420.0 {
                    (gz + 175.0).max(jp.z)
                } else {
                    // Smooth ~6-degree glideslope down to runway surface
                    gz + 1.4 + (flat_vcia / 420.0) * 165.0
                };
                let target_spd = if flat_vcia > 320.0 {
                    58.0
                } else if flat_vcia > 120.0 {
                    34.0
                } else {
                    14.0
                };
                sc.roll_speed = sc.roll_speed + (target_spd - sc.roll_speed) * (2.2 * dt_s).min(1.0);
                let target_hdg = crate::heading_toward(jp, sc.vcia_pos);
                let vz = ((target_z - jp.z) * 0.45).clamp(-10.0, 12.0);
                let vel = Vec3::new((dx / flat_vcia) * sc.roll_speed, (dy / flat_vcia) * sc.roll_speed, vz);
                flight_path::drive_aircraft_smooth_physics(g, &jet, jp, jp + vel, vel, target_hdg, hag < 2.5, 65.0);
                let phase = if flat_vcia <= 420.0 { FlightPhase::LandingSequence.id() } else { FlightPhase::TakeoffStart.id() };
                sync_gear(&mut sc.gear_state, hag < 2.5, phase);
            } else {
                let _ = jet.set_velocity(Vec3::ZERO);
            }
        }
        KidnapStage::ClimbToDropZone => {
            if !sc.leg2_wps.is_empty() {
                if sc.wp_idx == 0 && hag_now < 10.0 {
                    let _ = natives::set_vehicle_handbrake(g, &jet, false);
                    let _ = jet.set_engine_on(true, true, false);
                    sc.roll_speed = (sc.roll_speed + 6.2 * dt_s).min(62.0);
                    let (s, c) = sin_cos(cur_hdg);
                    let vz = if sc.roll_speed >= 48.0 { 8.0 } else { 0.0 };
                    let _ = natives::set_vehicle_forward_speed(g, &jet, sc.roll_speed);
                    let _ = jet.set_velocity(Vec3::new(-s * sc.roll_speed, c * sc.roll_speed, vz));
                    sync_gear(&mut sc.gear_state, true, FlightPhase::TakeoffStartVcia.id());
                    return;
                }
                while sc.wp_idx + 1 < sc.leg2_wps.len() && sc.leg2_wps[sc.wp_idx].on_ground {
                    sc.wp_idx += 1;
                }
                let (next_idx, finished) = flight_path::advance_forward_waypoint(
                    &sc.leg2_wps,
                    sc.wp_idx,
                    jp,
                    cur_hdg,
                    false,
                );
                sc.wp_idx = next_idx;
                if finished {
                    sc.leg2_finished = true;
                }
                let wp = sc.leg2_wps[sc.wp_idx.min(sc.leg2_wps.len() - 1)];
                if let Ok(jh) = jet.handle() {
                    if sc.senator_boarded {
                        if let Some(sh) = sc.senator {
                            let _ = natives::attach_entity_to_entity(g, sh, jh, 0, CABIN_OFFSETS[3], Vec3::ZERO);
                        }
                    }
                }
                let used_native = sc.pilot.and_then(|ph| g.ped_from_handle(ph)).is_some_and(|pilot| {
                    if now.saturating_sub(sc.last_ai_wp_ms) < 2_500 {
                        return sc.native_plane_ai_ok;
                    }
                    sc.last_ai_wp_ms = now;
                    let ok = natives::plane_mission_goto(g, &pilot, &jet, wp.pos, wp.speed.max(52.0));
                    sc.native_plane_ai_ok = ok;
                    ok
                });
                if !used_native {
                    flight_path::drive_forward_waypoint_flight(g, &jet, jp, cur_hdg, wp, 999.0, 60.0, dt_s);
                }
                sync_gear(&mut sc.gear_state, false, FlightPhase::TakeoffStartVcia.id());
                return;
            }
            // Default smooth VCIA takeoff roll -> climb to 420 m AGL toward Drop Zone!
            let hag = natives::vehicle_height_above_ground(g, &jet).unwrap_or(0.0);
            if hag < 4.0 && sc.roll_speed < 44.0 {
                let (next_spd, can_rotate) = flight_path::default_takeoff_roll_speed(sc.roll_speed, dt_s);
                sc.roll_speed = next_spd;
                let (s, c) = sin_cos(cur_hdg);
                let vz = if can_rotate { 7.5 } else { 0.0 };
                let _ = jet.set_engine_on(true, true, false);
                let _ = jet.set_velocity(Vec3::new(-s * next_spd, c * next_spd, vz));
                return;
            }
            let gz = engine::ground_z(Vec3::new(jp.x, jp.y, jp.z + 60.0)).unwrap_or(10.0);
            let target_alt = gz + 420.0;
            let dx = sc.drop_zone.x - jp.x;
            let dy = sc.drop_zone.y - jp.y;
            let flat = sqrt_f32(dx * dx + dy * dy).max(1.0);
            let vz = ((target_alt - jp.z) * 0.45).clamp(-5.0, 16.0);
            let target_hdg = crate::heading_toward(jp, sc.drop_zone);
            sc.roll_speed = sc.roll_speed + (54.0 - sc.roll_speed) * (1.8 * dt_s).min(1.0);
            let vel = Vec3::new((dx / flat) * sc.roll_speed, (dy / flat) * sc.roll_speed, vz);
            flight_path::drive_aircraft_smooth_physics(g, &jet, jp, jp + vel, vel, target_hdg, false, 65.0);
            sync_gear(&mut sc.gear_state, false, FlightPhase::TakeoffStartVcia.id());
        }
        KidnapStage::MidairPitch | KidnapStage::StickyBombAndBailout => {
            // Level-flight autopilot over Wild Hog facing west (`-X` toward the ocean) during sticky bombs!
            if sc.stage == KidnapStage::StickyBombAndBailout && !sc.bailout_pushed {
                if !sc.player_detached_for_bombs {
                    // Explosives are pre-planted in the plane — keep Jason safely seated in the
                    // back-facing seat (no manual crouch/walk inside the bare-bones cabin)!
                    sc.player_detached_for_bombs = true;
                    let _ = crate::cs_subtitle(
                        g,
                        "Charges are pre-planted — over Wild Hog! Ready for bailout!",
                        3_800,
                    );
                }
                let level_alt = WILD_HOG_OVERHEAD_ALT;
                let (ws, wc) = sin_cos(WILD_HOG_WEST_HDG);
                let west_goal = Vec3::new(jp.x - ws * 900.0, jp.y + wc * 900.0, level_alt);
                let used_native = sc.pilot.and_then(|ph| g.ped_from_handle(ph)).is_some_and(|pilot| {
                    if now.saturating_sub(sc.last_level_ai_ms) < 2_500 {
                        return sc.native_plane_ai_ok;
                    }
                    sc.last_level_ai_ms = now;
                    let ok = natives::plane_mission_goto(g, &pilot, &jet, west_goal, 48.0);
                    sc.native_plane_ai_ok = ok;
                    ok
                });
                if !used_native {
                    let vz = ((level_alt - jp.z) * 0.45).clamp(-3.0, 3.0);
                    let vel = Vec3::new(-ws * 48.0, wc * 48.0, vz);
                    flight_path::drive_aircraft_smooth_physics(g, &jet, jp, jp + vel, vel, WILD_HOG_WEST_HDG, false, 52.0);
                }
                sync_gear(&mut sc.gear_state, false, FlightPhase::WideCirclePath.id());
                return;
            }
            if !sc.circle_wps.is_empty() {
                let total = sc.circle_wps.len();
                let (next_idx, _) = flight_path::advance_forward_waypoint(
                    &sc.circle_wps,
                    sc.wp_idx,
                    jp,
                    cur_hdg,
                    true,
                );
                sc.wp_idx = next_idx;
                let prog = ((sc.wp_idx as f32) / (total.saturating_sub(1).max(1) as f32)).clamp(0.0, 1.0);
                if prog > sc.wide_circle_progress {
                    sc.wide_circle_progress = prog;
                }
                let wp = sc.circle_wps[sc.wp_idx % total];
                let used_native = sc.pilot.and_then(|ph| g.ped_from_handle(ph)).is_some_and(|pilot| {
                    if now.saturating_sub(sc.last_ai_wp_ms) < 2_500 {
                        return sc.native_plane_ai_ok;
                    }
                    sc.last_ai_wp_ms = now;
                    let ok = natives::plane_mission_goto(g, &pilot, &jet, wp.pos, wp.speed.max(52.0));
                    sc.native_plane_ai_ok = ok;
                    ok
                });
                if !used_native {
                    flight_path::drive_forward_waypoint_flight(g, &jet, jp, cur_hdg, wp, 999.0, 62.0, dt_s);
                }
                sync_gear(&mut sc.gear_state, false, FlightPhase::WideCirclePath.id());
                return;
            }
            // Default smooth 280 m-radius wide holding circle at 420 m over the Drop Zone!
            let gz = engine::ground_z(Vec3::new(sc.drop_zone.x, sc.drop_zone.y, sc.drop_zone.z + 60.0))
                .unwrap_or(10.0);
            let target_alt = gz + 420.0;
            let target_hdg = cur_hdg + 0.25;
            let (s, c) = sin_cos(cur_hdg);
            let vz = ((target_alt - jp.z) * 0.35).clamp(-4.0, 4.0);
            let vel = Vec3::new(-s * 44.0, c * 44.0, vz);
            flight_path::drive_aircraft_smooth_physics(g, &jet, jp, jp + vel, vel, target_hdg, false, 55.0);
            sync_gear(&mut sc.gear_state, false, FlightPhase::WideCirclePath.id());
        }
        _ => {}
    }
}

fn tick_kidnap_jet_scene(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Some(mut sc) = st.skyfall_kidnap.take() else { return };
    let Ok(me) = g.player() else {
        st.skyfall_kidnap = Some(sc);
        return;
    };
    let Ok(me_pos) = me.position() else {
        st.skyfall_kidnap = Some(sc);
        return;
    };

    // v1.0.0-beta.1: Uniform WASTED fail guard — dying during Skyfall Part 2 immediately fails & cleans up (ZERO payout!).
    if !me.is_alive() {
        cleanup_kidnap_scene(g, &mut sc);
        crate::flush_op_notifications(g, st);
        st.push_log(String::from("[SKYFALL] Part 2 FAILED — player went down (WASTED). No payout."));
        save_store(g, st);
        let _ = crate::cs_notify(g, "Operation Skyfall Part 2 FAILED — you went down! No payout.");
        return;
    }

    // v0.9.5: Equip player parachute AT MOST ONCE (never spawn parachutes endlessly every tick!).
    if should_give_part2_parachute(sc.player_chute_given, chute::has_pack(&me)) {
        chute::give(&me);
        sc.player_chute_given = true;
    }

    // Suppress VCIA airport trespassing wanted level during VCIA clearance stages!
    if matches!(
        sc.stage,
        KidnapStage::BoardAndFlyToVcia | KidnapStage::VciaSenatorBoarding | KidnapStage::ClimbToDropZone
    ) && me_pos.distance(sc.vcia_pos) <= 450.0
    {
        if me.wanted_level().unwrap_or(0) <= 3 {
            let _ = me.clear_wanted_level();
        }
    }

    match sc.stage {
        // -----------------------------------------------------------------------------------------
        // STAGE 1: Spawn Garage Private Jet (`Nimbus`) with Vega + 2 cabin crew -> Boss boards -> VCIA
        // -----------------------------------------------------------------------------------------
        KidnapStage::BoardAndFlyToVcia => {
            let (airstrip_pos, airstrip_hdg) = part2_jet_spawn_pose_for(sc.recorded_path.as_ref());
            // v1.0.0-beta.22: Syndicate Pickup SUV driving Jason to Wild Hog Airstrip!
            let boss_in_jet_now = sc
                .jet
                .and_then(|h| g.vehicle_from_handle(h))
                .is_some_and(|jv| me.vehicle().ok().flatten().is_some_and(|v| v.address() == jv.address()));
            if sc.pickup_dispatched && !boss_in_jet_now {
                if sc.pickup_suv.is_none() {
                    let _ = g.request_model(sc.pickup_suv_model);
                    let _ = g.request_model(Model::from_hash(empire::SPECIALIST_CHAUFFEUR.model_hash));
                    if g.is_model_loaded(sc.pickup_suv_model).unwrap_or(false) {
                        let (sp, shdg) = empire::find_upstream_road_spawn(g, me_pos, now);
                        if let Ok(suv) = g.spawn_vehicle(sc.pickup_suv_model, sp, shdg) {
                            let _ = natives::on_ground_properly(g, &suv);
                            let _ = suv.set_engine_on(true, true, false);
                            let _ = natives::set_vehicle_doors_locked(g, &suv, 1);
                            let _ = natives::set_vehicle_doors_locked_for_player(g, &suv, false);
                            let _ = paint(st, &suv);
                            if let Ok(sh) = suv.handle() {
                                sc.pickup_suv = Some(sh);
                                sc.pickup_spawned_ms = now;
                                if let Ok(b) = g.add_blip_on_vehicle(BlipType::LOCATION, &suv) {
                                    let _ = g.set_blip_style(b, BlipType::FRIENDLY, true);
                                    let _ = g.set_blip_style(b, BlipType::GREEN, true);
                                    let _ = g.set_blip_name(b, "Syndicate SUV (To Wild Hog)");
                                    sc.pickup_blip = Some(b);
                                }
                            }
                        }
                    }
                } else if !sc.pickup_settled && now.saturating_sub(sc.pickup_spawned_ms) >= 350 {
                    if let Some(suv) = sc.pickup_suv.and_then(|h| g.vehicle_from_handle(h)) {
                        let sp = suv.position().unwrap_or(me_pos);
                        let dm = Model::from_hash(empire::SPECIALIST_CHAUFFEUR.model_hash);
                        let use_dm = if g.is_model_loaded(dm).unwrap_or(false) {
                            dm
                        } else {
                            pick_loaded_pilot_model(g)
                        };
                        if let Ok(drv) = g.spawn_ped(use_dm, sp + Vec3::new(1.5, 0.0, 0.5), 0.0) {
                            crate::make_crew(g, &drv);
                            natives::keep_calm(g, &drv);
                            empire::protect_driver_from_jack(&drv, true);
                            let _ = drv.put_in_vehicle(&suv, Seat::Driver);
                            let _ = natives::drive_on_roads_flags(
                                g,
                                &drv,
                                &suv,
                                me_pos,
                                20.0,
                                10.0,
                                natives::ROAD_DRIVING_PICKUP,
                            );
                            sc.pickup_driver = drv.handle().ok();
                        }
                        sc.pickup_settled = true;
                        sc.pickup_enroute_order_ms = now;
                        let _ = crate::cs_subtitle(
                            g,
                            "Syndicate SUV dispatched to pick you up and drive you to the Private Jet at Wild Hog Airstrip!",
                            4_200,
                        );
                    }
                } else if sc.pickup_settled {
                    if let Some(suv) = sc.pickup_suv.and_then(|h| g.vehicle_from_handle(h)) {
                        let sp = suv.position().unwrap_or(me_pos);
                        let in_suv = me.vehicle().ok().flatten().is_some_and(|v| v.address() == suv.address());
                        if !sc.pickup_boarded {
                            if in_suv {
                                sc.pickup_boarded = true;
                                sc.pickup_waiting = false;
                                empire::release_vehicle_full_stop(g, &suv);
                                if let Some(drv) = sc.pickup_driver.and_then(|h| g.ped_from_handle(h)) {
                                    let _ = natives::drive_on_roads_flags(
                                        g,
                                        &drv,
                                        &suv,
                                        WILD_HOG_SUV_APRON,
                                        28.0,
                                        14.0,
                                        natives::ROAD_DRIVING_PICKUP,
                                    );
                                }
                                sc.pickup_enroute_order_ms = now;
                                let _ = crate::cs_subtitle(
                                    g,
                                    "Chauffeur: Heading straight to Wild Hog Airstrip — Vega's warming up the Private Jet!",
                                    4_200,
                                );
                            } else if sp.distance(me_pos) <= 16.0 {
                                let first_wait = !sc.pickup_waiting;
                                sc.pickup_waiting = true;
                                let boarding_this = st.pending_board.is_some_and(|(h, _, _)| Some(h) == sc.pickup_suv);
                                if !boarding_this {
                                    empire::hold_vehicle_full_stop(g, &suv, sc.pickup_driver, true, first_wait);
                                }
                                if first_wait {
                                    let _ = crate::cs_subtitle(
                                        g,
                                        "Chauffeur: Pulled up, boss — hop in the SUV to ride to Wild Hog Airstrip!",
                                        4_200,
                                    );
                                }
                            } else if now.saturating_sub(sc.pickup_enroute_order_ms) >= 3_000 {
                                sc.pickup_enroute_order_ms = now;
                                empire::release_vehicle_full_stop(g, &suv);
                                if let Some(drv) = sc.pickup_driver.and_then(|h| g.ped_from_handle(h)) {
                                    let _ = natives::drive_on_roads_flags(
                                        g,
                                        &drv,
                                        &suv,
                                        me_pos,
                                        20.0,
                                        10.0,
                                        natives::ROAD_DRIVING_PICKUP,
                                    );
                                }
                            }
                        } else if !sc.pickup_arrived_wild_hog {
                            let dist_apron = sp.distance(WILD_HOG_SUV_APRON);
                            if dist_apron <= 36.0 {
                                sc.pickup_arrived_wild_hog = true;
                                empire::hold_vehicle_full_stop(g, &suv, sc.pickup_driver, true, true);
                                let _ = crate::cs_subtitle(
                                    g,
                                    "Chauffeur: We're at Wild Hog Airstrip, boss — Vega's got the Private Jet ready on the tarmac!",
                                    4_500,
                                );
                            } else if now.saturating_sub(sc.pickup_enroute_order_ms) >= 4_000 {
                                sc.pickup_enroute_order_ms = now;
                                let cruise_spd = if dist_apron <= 120.0 { 12.0 } else { 24.0 };
                                if let Some(drv) = sc.pickup_driver.and_then(|h| g.ped_from_handle(h)) {
                                    let _ = natives::drive_on_roads_flags(
                                        g,
                                        &drv,
                                        &suv,
                                        WILD_HOG_SUV_APRON,
                                        cruise_spd,
                                        14.0,
                                        natives::ROAD_DRIVING_SAFE,
                                    );
                                }
                            }
                        } else {
                            empire::hold_vehicle_full_stop(g, &suv, sc.pickup_driver, true, false);
                        }
                    }
                }
            } else if boss_in_jet_now && sc.pickup_blip.is_some() {
                if let Some(b) = sc.pickup_blip.take() {
                    let _ = g.remove_blip(b);
                }
            }
            // v1.0.0-beta.24: Pre-stream Private Jet model once within 900 m of Wild Hog, AND
            // verify the spawned jet handle is still alive (if streamed out / missing, clear any
            // stray vehicles within 25 m and respawn with mission persistence so it is ALWAYS waiting!).
            let dist_airstrip = me_pos.distance(airstrip_pos);
            if dist_airstrip <= 900.0 {
                let _ = g.request_model(sc.jet_model);
                let _ = g.request_model(Model::from_hash(empire::SPECIALIST_PILOT.model_hash));
            }
            let jet_alive = sc
                .jet
                .and_then(|h| g.vehicle_from_handle(h))
                .is_some_and(|v| v.is_alive());
            if !jet_alive && !sc.jet_detonated {
                sc.jet = None;
                sc.jet_settled = false;
                if dist_airstrip <= PART2_AIRSTRIP_SPAWN_RANGE_M {
                    if g.is_model_loaded(sc.jet_model).unwrap_or(false) {
                        // Clear any stray ambient vehicles blocking the exact spawn pad (never player's SUV!).
                        let suv_addr = sc
                            .pickup_suv
                            .and_then(|h| g.vehicle_from_handle(h))
                            .map(|v| v.address());
                        for v in g.vehicles() {
                            if Some(v.address()) == suv_addr {
                                continue;
                            }
                            if v.position().is_ok_and(|vp| vp.distance(airstrip_pos) <= 25.0)
                                && v.occupants().unwrap_or_default().is_empty()
                            {
                                let _ = v.delete();
                            }
                        }
                        let gz = crate::resolve_ground_z(
                            g,
                            airstrip_pos.x,
                            airstrip_pos.y,
                            airstrip_pos.z + 12.0,
                        );
                        // Avoid spawning on an elevated hangar raycast hit; rest wheels on Wild Hog runway (7.91 m fallback).
                        let safe_z = if gz > airstrip_pos.z + 3.0 { airstrip_pos.z } else { gz };
                        let sp = Vec3::new(airstrip_pos.x, airstrip_pos.y, safe_z + 0.25);
                        if let Ok(jet) = g.spawn_vehicle(sc.jet_model, sp, airstrip_hdg) {
                            let _ = natives::on_ground_properly(g, &jet);
                            let _ = natives::set_vehicle_door_open(g, &jet, 0, false, false);
                            let _ = jet.set_engine_on(false, true, true);
                            let _ = jet.set_velocity(Vec3::ZERO);
                            if let Ok(jh) = jet.handle() {
                                let _ = natives::set_entity_as_mission_entity(g, jh);
                                sc.jet = Some(jh);
                                sc.jet_spawned_ms = now;
                                sc.jet_settled = false;
                                empire::register_owned_vehicle(st, Some(jh));
                                if let Some(old_b) = sc.blip.take() {
                                    let _ = g.remove_blip(old_b);
                                }
                                if let Ok(b) = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &jet) {
                                    let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                                    let _ = g.set_blip_name(b, "Syndicate Private Jet");
                                    sc.blip = Some(b);
                                }
                            }
                        }
                    }
                }
            } else if !sc.jet_settled && now.saturating_sub(sc.jet_spawned_ms) >= 350 {
                if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
                    let _ = jet.repair();
                    empire::apply_owned_tracker_strip_quiet(g, &jet);
                    // v0.9.5: Keep ENGINES OFF and stationary on the Wild Hog tarmac until Boss boards!
                    empire::allow_native_aircraft_entry(g, &jet);
                    let _ = jet.set_engine_on(false, true, true);
                    let _ = jet.set_velocity(Vec3::ZERO);
                    let _ = natives::on_ground_properly(g, &jet);
                    let _ = paint(st, &jet);
                    let jp = jet.position().unwrap_or(me_pos);
                    let pm = pick_loaded_pilot_model(g);
                    if let Ok(pilot) = g.spawn_ped(pm, jp + Vec3::new(2.0, 0.0, 0.5), 0.0) {
                        crate::make_crew(g, &pilot);
                        natives::keep_calm(g, &pilot);
                        empire::protect_driver_from_jack(&pilot, true);
                        let _ = pilot.put_in_vehicle(&jet, Seat::Driver);
                        chute::give(&pilot);
                        sc.pilot = pilot.handle().ok();
                    }
                    // v1.0.0-beta.23: Physically occupy Co-Pilot cockpit `Seat::Passenger(0)` with
                    // a Syndicate Co-Pilot so Jason can NEVER end up in the cockpit, AND fill ALL
                    // remaining rear passenger cabin seats `2..(last - 1)` while ALWAYS keeping
                    // `Seat::Passenger(1)` (Rear Cabin) for Jason and `Seat::Passenger(last)` for
                    // Senator Armstrong!
                    let pass_seats = jet.passenger_seats().unwrap_or(8) as usize;
                    if pass_seats >= 3 {
                        if let Ok(cop) = g.spawn_ped(pm, jp + Vec3::new(2.0, 1.5, 0.5), 0.0) {
                            crate::make_crew(g, &cop);
                            natives::keep_calm(g, &cop);
                            empire::protect_driver_from_jack(&cop, true);
                            chute::give(&cop);
                            let _ = cop.put_in_vehicle(&jet, Seat::Passenger(0));
                            if let Ok(ch) = cop.handle() {
                                sc.crew.push(ch);
                            }
                        }
                    }
                    let crew_seats = skyfall_cabin_crew_seats(pass_seats);
                    for (i, &seat) in crew_seats.iter().enumerate() {
                        let cm = Model::from_hash(gang_model_hash(0x5F1A + i as u64));
                        let _ = g.request_model(cm);
                        let use_m = if g.is_model_loaded(cm).unwrap_or(false) { cm } else { pm };
                        if let Ok(cp) = g.spawn_ped(use_m, jp + Vec3::new(-2.0, i as f32, 0.5), 0.0) {
                            crate::make_crew(g, &cp);
                            natives::keep_calm(g, &cp);
                            chute::give(&cp);
                            let _ = cp.put_in_vehicle(&jet, seat);
                            if let Ok(ch) = cp.handle() {
                                sc.crew.push(ch);
                            }
                        }
                    }
                    sc.jet_settled = true;
                }
            } else if sc.jet_settled {
                if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
                    let boss_in = me.vehicle().ok().flatten().is_some_and(|v| v.address() == jet.address());
                    let jp = jet.position().unwrap_or(me_pos);
                    let jet_spd = jet
                        .velocity()
                        .map_or(99.0, |v| sqrt_f32(v.x * v.x + v.y * v.y + v.z * v.z));
                    let vcia_dist = jp.distance(sc.vcia_pos);
                    if boss_in && (sc.leg1_finished || vcia_dist <= 5.5 || (vcia_dist <= 18.0 && jet_spd <= 6.0)) {
                        // v1.0.0-beta.29: Hold cleanly parked at deidarazika's exact recorded VCIA parking spot!
                        let _ = jet.set_velocity(Vec3::ZERO);
                        let _ = natives::set_vehicle_handbrake(g, &jet, true);
                        sc.stage = KidnapStage::VciaSenatorBoarding;
                        sc.stage_ms = now;
                        let _ = crate::cs_subtitle(
                            g,
                            "Vega: Parked at VCIA VIP bay. Tower says Senator Armstrong's escort SUV is clearing the security gate now — sit tight in the cabin.",
                            5_500,
                        );
                    }
                }
            }
        }

        // -----------------------------------------------------------------------------------------
        // STAGE 2: Live Senator Armstrong Escort SUV Arrival & Boarding at VCIA Recorded Spot!
        // -----------------------------------------------------------------------------------------
        KidnapStage::VciaSenatorBoarding => {
            if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
                let jp = jet.position().unwrap_or(sc.vcia_pos);
                let jhdg = jet.heading().unwrap_or(sc.vcia_hdg);
                let _ = jet.set_velocity(Vec3::ZERO);
                let _ = natives::set_vehicle_handbrake(g, &jet, true);

                // Left-side boarding door & safe SUV stop spot (~11 m off left wing/door — ZERO collision!)
                let (js, jc) = sin_cos(jhdg);
                let fwd = Vec3::new(-js, jc, 0.0);
                let left = Vec3::new(-jc, -js, 0.0);
                let door_spot = Vec3::new(jp.x + left.x * 4.5 + fwd.x * 3.0, jp.y + left.y * 4.5 + fwd.y * 3.0, jp.z);
                let car_stop = Vec3::new(jp.x + left.x * 11.5 + fwd.x * 4.0, jp.y + left.y * 11.5 + fwd.y * 4.0, jp.z);
                let elapsed = now.saturating_sub(sc.stage_ms);

                // Phase A (0..12 s): Wait peacefully parked at the recorded VCIA bay while tower clears
                // the VIP motorcade, then spawn a real black executive SUV ~88 m away on the apron!
                if sc.senator_car.is_none() && sc.senator.is_none() && elapsed >= 12_000 {
                    let car_models = &["Baller ST-D", "Rebla GTS", "Granger", "Baller", "Schafter"];
                    let cm = resolve_vehicle_model(g, car_models).unwrap_or(sc.pickup_suv_model);
                    let _ = g.request_model(cm);
                    if g.is_model_loaded(cm).unwrap_or(false) {
                        let raw_spawn = Vec3::new(
                            car_stop.x + fwd.x * 78.0 + left.x * 38.0,
                            car_stop.y + fwd.y * 78.0 + left.y * 38.0,
                            jp.z,
                        );
                        let gz = crate::resolve_ground_z(g, raw_spawn.x, raw_spawn.y, jp.z + 20.0);
                        let sp = Vec3::new(raw_spawn.x, raw_spawn.y, gz.max(jp.z) + 0.6);
                        let shdg = crate::heading_toward(sp, car_stop);
                        if let Ok(car) = g.spawn_vehicle(cm, sp, shdg) {
                            let _ = car.repair();
                            let _ = car.set_engine_on(true, true, false);
                            let _ = natives::on_ground_properly(g, &car);
                            let _ = natives::set_vehicle_doors_locked(g, &car, 1);
                            let _ = car.set_tint(12, 12, 16); // Executive gloss black
                            sc.senator_car = car.handle().ok();

                            let dm = pick_loaded_pilot_model(g);
                            if let Ok(drv) = g.spawn_ped(dm, sp + Vec3::new(1.5, 0.0, 0.5), shdg) {
                                natives::keep_calm(g, &drv);
                                empire::protect_driver_from_jack(&drv, true);
                                let _ = drv.put_in_vehicle(&car, Seat::Driver);
                                sc.senator_driver = drv.handle().ok();
                                let _ = natives::drive_on_roads_flags(
                                    g,
                                    &drv,
                                    &car,
                                    car_stop,
                                    9.5,
                                    4.0,
                                    natives::ROAD_DRIVING_SAFE,
                                );
                                sc.senator_car_order_ms = now;
                            }

                            let sm = pick_loaded_senator_model(g);
                            let sen_res = g
                                .spawn_ped(sm, sp + Vec3::new(-1.5, 0.0, 0.5), shdg)
                                .or_else(|_| g.spawn_ped(dm, sp + Vec3::new(-1.5, 0.0, 0.5), shdg));
                            if let Ok(sen) = sen_res {
                                natives::keep_calm(g, &sen);
                                let _ = sen.set_health(2000);
                                chute::give(&sen);
                                let car_seat = if car.is_seat_free(Seat::Passenger(2)).unwrap_or(false) {
                                    Seat::Passenger(2)
                                } else if car.is_seat_free(Seat::Passenger(1)).unwrap_or(false) {
                                    Seat::Passenger(1)
                                } else {
                                    Seat::Passenger(0)
                                };
                                let _ = sen.put_in_vehicle(&car, car_seat);
                                if let Ok(sh) = sen.handle() {
                                    sc.senator = Some(sh);
                                    if let Ok(b) = g.add_blip_on_ped(BlipType::OBJECTIVE, &sen) {
                                        let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                                        let _ = g.set_blip_name(b, "Senator Armstrong");
                                        sc.senator_blip = Some(b);
                                    }
                                }
                            }
                            if let Ok(cb) = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &car) {
                                let _ = g.set_blip_style(cb, BlipType::YELLOW, true);
                                let _ = g.set_blip_name(cb, "Senator Escort SUV");
                                sc.senator_car_blip = Some(cb);
                            }
                            let _ = crate::cs_subtitle(
                                g,
                                "Vega: Eyes on the apron — Senator Armstrong's black escort SUV is rolling up to the jet now.",
                                4_800,
                            );
                        }
                    }
                } else if !sc.senator_boarded {
                    // Phase B: Drive escort SUV smoothly up to `car_stop` (~11.5 m beside left door) and stop!
                    if !sc.senator_car_arrived {
                        if let (Some(car), Some(drv)) = (
                            sc.senator_car.and_then(|h| g.vehicle_from_handle(h)),
                            sc.senator_driver.and_then(|h| g.ped_from_handle(h)),
                        ) {
                            let cp = car.position().unwrap_or(car_stop);
                            let cdist = cp.distance(car_stop);
                            if cdist <= 7.5 || elapsed >= 42_000 {
                                sc.senator_car_arrived = true;
                                sc.senator_car_arrived_ms = now;
                                empire::hold_vehicle_full_stop(g, &car, sc.senator_driver, true, true);
                                if let Some(b) = sc.senator_car_blip.take() {
                                    let _ = g.remove_blip(b);
                                }
                            } else if now.saturating_sub(sc.senator_car_order_ms) >= 3_500 {
                                sc.senator_car_order_ms = now;
                                let _ = natives::drive_on_roads_flags(
                                    g,
                                    &drv,
                                    &car,
                                    car_stop,
                                    9.5,
                                    4.0,
                                    natives::ROAD_DRIVING_SAFE,
                                );
                            }
                        } else {
                            sc.senator_car_arrived = true;
                            sc.senator_car_arrived_ms = now;
                            if let Some(b) = sc.senator_car_blip.take() {
                                let _ = g.remove_blip(b);
                            }
                        }
                    } else if sc.senator.is_none() {
                        // Safety fallback: if Senator Armstrong failed to spawn or streamed out,
                        // spawn him directly beside the jet door so Stage 2 can never softlock.
                        let sm = pick_loaded_senator_model(g);
                        let dm = pick_loaded_pilot_model(g);
                        if let Ok(sen) = g
                            .spawn_ped(sm, door_spot, jhdg)
                            .or_else(|_| g.spawn_ped(dm, door_spot, jhdg))
                        {
                            natives::keep_calm(g, &sen);
                            let _ = sen.set_health(2000);
                            chute::give(&sen);
                            if let Ok(sh) = sen.handle() {
                                sc.senator = Some(sh);
                                if let Ok(b) = g.add_blip_on_ped(BlipType::OBJECTIVE, &sen) {
                                    let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                                    let _ = g.set_blip_name(b, "Senator Armstrong");
                                    sc.senator_blip = Some(b);
                                }
                            }
                        } else {
                            sc.senator_boarded = true;
                            sc.senator_seated_ms = now;
                        }
                    } else if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
                        // Phase C: Senator Armstrong steps out of the escort SUV, speaks, walks to the
                        // Nimbus left door, and boards a free rear passenger cabin seat!
                        if !sc.senator_exited_car {
                            sc.senator_exited_car = true;
                            if let Some(car) = sc.senator_car.and_then(|h| g.vehicle_from_handle(h)) {
                                let _ = sen.leave_vehicle_with(&car, 0);
                            }
                            let speech_on = st.speech;
                            let mut talk = core::mem::take(&mut st.talk);
                            talk::say_coordinated_role(
                                g,
                                &mut talk,
                                speech_on,
                                &sen,
                                "Senator Armstrong",
                                "Finally! Do you people know how long I've been waiting at the VIP gate? Wheels up, pilot — I'm late for the Senate Finance dinner.",
                                SpeakerRole::Specialist,
                                Priority::High,
                                Mode::Auto,
                                true,
                            );
                            st.talk = talk;
                        }
                        let wait_after_car = now.saturating_sub(sc.senator_car_arrived_ms);
                        let in_jet = sen.vehicle().ok().flatten().is_some_and(|v| v.address() == jet.address());
                        let in_car = sc
                            .senator_car
                            .and_then(|h| g.vehicle_from_handle(h))
                            .is_some_and(|c| sen.vehicle().ok().flatten().is_some_and(|v| v.address() == c.address()));
                        let sdist = sen.position().map_or(0.0, |p| p.distance(door_spot));
                        if in_jet || (!in_car && sdist <= 3.8) || wait_after_car >= 14_000 {
                            if !in_jet {
                                let seat = pick_open_cabin_seat(&jet).unwrap_or(Seat::Passenger(3));
                                let _ = sen.put_in_vehicle(&jet, seat);
                            }
                            chute::give(&sen);
                            sc.senator_boarded = true;
                            sc.senator_seated_ms = now;
                            let _ = crate::cs_subtitle(
                                g,
                                "Vega: Senator's strapped in! Sealing cabin doors — spooling engines for VCIA departure!",
                                4_500,
                            );
                        } else if !in_car {
                            let seat = pick_open_cabin_seat(&jet).unwrap_or(Seat::Passenger(3));
                            if sdist <= 7.5 {
                                let _ = sen.enter_vehicle(&jet, seat, viper::Gait::Walk, Some(12_000));
                            } else {
                                let _ = sen.go_to(door_spot, viper::Gait::Walk);
                            }
                        }
                    }
                } else if now.saturating_sub(sc.senator_seated_ms) >= 3_000 {
                    // Doors sealed — release Nimbus handbrake and begin Leg 2 departure!
                    let _ = natives::set_vehicle_handbrake(g, &jet, false);
                    sc.stage = KidnapStage::ClimbToDropZone;
                    sc.stage_ms = now;
                    sc.wp_idx = 0;
                    if let Ok(db) = g.add_blip(BlipType::OBJECTIVE, sc.drop_zone) {
                        let _ = g.set_blip_style(db, BlipType::YELLOW, true);
                        let _ = g.set_blip_name(db, "Senator Drop Zone");
                        sc.drop_blip = Some(db);
                    }
                }
            }
        }

        // -----------------------------------------------------------------------------------------
        // STAGE 3: Smooth Climb to 420 m AGL over the chosen Drop Zone
        // -----------------------------------------------------------------------------------------
        KidnapStage::ClimbToDropZone => {
            if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
                let jp = jet.position().unwrap_or(me_pos);
                let gz = engine::ground_z(Vec3::new(jp.x, jp.y, jp.z + 60.0)).unwrap_or(10.0);
                let agl = jp.z - gz;
                let dx = sc.drop_zone.x - jp.x;
                let dy = sc.drop_zone.y - jp.y;
                let flat = sqrt_f32(dx * dx + dy * dy);
                let ready_for_pitch = if sc.recorded_path.is_some() {
                    sc.leg2_finished || now.saturating_sub(sc.stage_ms) >= 180_000
                } else {
                    (agl >= 310.0 && flat <= 480.0) || now.saturating_sub(sc.stage_ms) >= 45_000
                };
                if ready_for_pitch {
                    sc.stage = KidnapStage::MidairPitch;
                    sc.stage_ms = now;
                    sc.pitch_step = 0;
                    sc.wide_circle_progress = 0.0;
                    sc.wide_circle_callout_done = false;
                }
            }
        }

        // -----------------------------------------------------------------------------------------
        // STAGE 4: Midair Confrontation (Recording + C. Leek's Terabyte Hard Drive -> Cocky Refusal)
        // -----------------------------------------------------------------------------------------
        KidnapStage::MidairPitch => {
            let elapsed = now.saturating_sub(sc.stage_ms);
            let speech_on = st.speech;
            let mut talk = core::mem::take(&mut st.talk);
            if sc.pitch_step == 0 {
                sc.pitch_step = 1;
                if let Some(cp) = sc.crew.first().and_then(|h| g.ped_from_handle(*h)) {
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &cp,
                        "Syndicate Crew",
                        "Hate to ruin dinner, Senator — this isn't your charter. We're recording every word, and our hacker C. Leek has a full terabyte hard drive of dirt on you and your family. Kickbacks, offshore shells, and much worse.",
                        SpeakerRole::Crew,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                }
            } else if sc.pitch_step == 1 && elapsed >= 6_000 {
                sc.pitch_step = 2;
                if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &sen,
                        "Senator Armstrong",
                        "Ha! A recording and a hard drive? Spare me the amateur hour. I own half the Senate Appropriations Committee — land this plane right now before I have federal agents bury your whole crew!",
                        SpeakerRole::Specialist,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                }
            } else if sc.pitch_step == 2 {
                let jet_pos = sc
                    .jet
                    .and_then(|h| g.vehicle_from_handle(h))
                    .and_then(|v| v.position().ok())
                    .unwrap_or(me_pos);
                let dx = sc.drop_zone.x - jet_pos.x;
                let dy = sc.drop_zone.y - jet_pos.y;
                let flat_drop = sqrt_f32(dx * dx + dy * dy);
                if is_ready_for_wild_hog_bailout(
                    sc.recorded_path.is_some(),
                    sc.wide_circle_progress,
                    flat_drop,
                    elapsed,
                ) {
                    sc.pitch_step = 3;
                    sc.stage = KidnapStage::StickyBombAndBailout;
                    sc.stage_ms = now;
                    sc.bomb_armed_ms = now;
                    sc.last_beep_ms = now;
                    if let Some(cp) = sc.crew.first().and_then(|h| g.ped_from_handle(*h)) {
                        talk::say_coordinated_role(
                            g,
                            &mut talk,
                            speech_on,
                            &cp,
                            "Syndicate Crew",
                            "Plan B then, Senator. We're right over Wild Hog Airstrip and the sticky bomb's armed — hope you like skydiving! Boss, grab your chute and trigger detonation once we're clear!",
                            SpeakerRole::Crew,
                            Priority::High,
                            Mode::Auto,
                            true,
                        );
                    }
                    crate::cs_notify_or_defer(
                        g,
                        st,
                        String::from("OVER WILD HOG — STICKY BOMB ARMED! Crew is pushing Senator Armstrong out with a chute — jump & land on Wild Hog Airstrip!"),
                    );
                } else if !sc.wide_circle_callout_done && elapsed >= 14_000 {
                    sc.wide_circle_callout_done = true;
                    let _ = crate::cs_subtitle(
                        g,
                        "Vega: Sweeping the wide return circle back over Wild Hog Airstrip — standby for the drop zone!",
                        4_500,
                    );
                }
            }
            st.talk = talk;
        }

        // -----------------------------------------------------------------------------------------
        // STAGE 5: Sticky-Bomb Beeping, Panic, Forced Parachute Bailout & Midair Jet Detonation!
        // -----------------------------------------------------------------------------------------
        KidnapStage::StickyBombAndBailout => {
            let since_arm = now.saturating_sub(sc.bomb_armed_ms);
            if now.saturating_sub(sc.last_beep_ms) >= 2_500 && !sc.jet_detonated {
                sc.last_beep_ms = now;
                if since_arm < 4_000 {
                    if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
                        let speech_on = st.speech;
                        let mut talk = core::mem::take(&mut st.talk);
                        talk::say_coordinated_role(
                            g,
                            &mut talk,
                            speech_on,
                            &sen,
                            "Senator Armstrong",
                            "*BEEP... BEEP...* Wait — IS THAT C4?! Are you completely out of your minds?! Stop! Turn the plane around!!",
                            SpeakerRole::Specialist,
                            Priority::High,
                            Mode::Auto,
                            true,
                        );
                        st.talk = talk;
                    }
                } else {
                    let rem_s = if sc.bailout_pushed {
                        16u64.saturating_sub(now.saturating_sub(sc.bailout_pushed_ms) / 1_000)
                    } else {
                        16
                    };
                    let _ = crate::cs_subtitle(
                        g,
                        &format!("*BEEP! BEEP!* Cabin sticky bomb live ({rem_s}s backup) — jump & trigger Detonate Sticky Bomb!"),
                        2_200,
                    );
                }
            }

            // At 3.5 s after arming: crew forces Senator Armstrong out with chute & bails!
            if !sc.bailout_pushed && since_arm >= 3_500 {
                push_everyone_out_with_chutes(g, &mut sc, now);
            }

            // Restore normal gameplay parachute camera after ~2.6s exterior cinematic bailout shot.
            if sc.bailout_cam_active && now.saturating_sub(sc.bailout_pushed_ms) >= 2_600 {
                natives::restore_gameplay_cam(g);
                sc.bailout_cam_active = false;
            }

            // Check if Boss left the jet (and deploy chutes for airborne crew + Senator!).
            if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
                let boss_still_in = me.vehicle().ok().flatten().is_some_and(|v| v.address() == jet.address());
                if !boss_still_in {
                    sc.boss_bailed = true;
                }
            }
            guide_airborne_bailout_chutes(g, &mut sc, now);

            // Timed backup detonation (16 s after bailout push) so the sequence NEVER stalls!
            if should_detonate_kidnap_jet(
                sc.bomb_armed_ms > 0,
                sc.jet_detonated,
                false,
                sc.bailout_pushed_ms,
                now,
            ) {
                // If Boss still hasn't jumped before the backup timer fires, eject Boss safely with chute first!
                if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
                    if me.vehicle().ok().flatten().is_some_and(|v| v.address() == jet.address()) {
                        chute::give(&me);
                        let _ = me.leave_vehicle_with(&jet, 0x10);
                        sc.boss_bailed = true;
                    }
                }
                detonate_kidnap_jet_midair(g, &mut sc);
                sc.stage = KidnapStage::ParachuteAndSurrender;
                sc.stage_ms = now;
            }
        }

        // -----------------------------------------------------------------------------------------
        // STAGE 6: Guided Parachute Descent -> Senator Lands Alive & Terrified -> Caves In!
        // -----------------------------------------------------------------------------------------
        KidnapStage::ParachuteAndSurrender => {
            guide_airborne_bailout_chutes(g, &mut sc, now);
            let boss_gz = engine::ground_z(Vec3::new(me_pos.x, me_pos.y, me_pos.z + 20.0)).unwrap_or(me_pos.z);
            let boss_on_ground = (me_pos.z - boss_gz) <= 5.0;
            let elapsed = now.saturating_sub(sc.stage_ms);

            if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
                if let Ok(sp) = sen.position() {
                    let sgz = engine::ground_z(Vec3::new(sp.x, sp.y, sp.z + 25.0)).unwrap_or(sc.drop_zone.z);
                    let sagl = sp.z - sgz;
                    if sagl <= 4.5 || elapsed >= 26_000 {
                        if !sc.senator_landed {
                            sc.senator_landed = true;
                            if sagl > 6.0 || sp.distance(sc.drop_zone) > 120.0 {
                                let dgz = crate::resolve_ground_z(g, sc.drop_zone.x, sc.drop_zone.y, sc.drop_zone.z + 25.0);
                                let _ = sen.set_position(Vec3::new(sc.drop_zone.x, sc.drop_zone.y, dgz + 0.4));
                            }
                            let _ = sen.clear_tasks();
                            let _ = sen.set_health(200);
                        }
                    }
                }
            } else if elapsed >= 18_000 {
                sc.senator_landed = true;
            }

            let near_senator = sc
                .senator
                .and_then(|h| g.ped_from_handle(h))
                .and_then(|p| p.position().ok())
                .is_some_and(|sp| sp.distance(me_pos) <= 32.0);

            if sc.senator_landed && ((boss_on_ground && near_senator) || elapsed >= 30_000) {
                if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
                    let speech_on = st.speech;
                    let mut talk = core::mem::take(&mut st.talk);
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &sen,
                        "Senator Armstrong",
                        "Alright! ALRIGHT, I'm shaking — you blew up a ten-million-dollar jet! Lock away that flight recording and your hacker's terabyte drive! I'm on your payroll — 5-star federal shield, international routes, customs shield, whatever you want!",
                        SpeakerRole::Specialist,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                    st.talk = talk;
                }
                cleanup_kidnap_scene(g, &mut sc);
                st.skyfall.part2_done = true;
                specialists::unlock_and_hire_politician(st, st.clock.minutes);
                let pay = st.specialists.apply_payout_bonus(SKYFALL_PART2_REWARD_CASH);
                st.dirty_cash = st.dirty_cash.saturating_add(pay as u64);
                st.rep = st.rep.saturating_add(SKYFALL_PART2_REWARD_REP);
                st.successful_ops = st.successful_ops.saturating_add(1);
                let msg = format!(
                    "OPERATION SKYFALL COMPLETE! Senator Armstrong folded (+{} Dirty Cash) & joined Skilled Associates! 5-Star Federal Shield, International Ops, Customs Shield & No-Fly Interference ACTIVE!",
                    fmt_money(pay as u64)
                );
                st.push_log(format!("[SKYFALL] {msg}"));
                save_store(g, st);
                crate::cs_notify_or_defer(g, st, msg);
                return;
            }
        }
    }

    st.skyfall_kidnap = Some(sc);
}

fn push_everyone_out_with_chutes(g: &Game<'_>, sc: &mut KidnapJetScene, now: u64) {
    sc.bailout_pushed = true;
    sc.bailout_pushed_ms = now;
    let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) else { return };
    let jp = jet.position().unwrap_or(sc.drop_zone);
    let hdg = jet.heading().unwrap_or(0.0);
    let (s, c) = sin_cos(hdg);
    let right = Vec3::new(c, s, 0.0);

    // 1. Cut to exterior cinematic camera framing the side door over Wild Hog.
    {
        let cam_pos = local_offset_to_world(jp, hdg, Vec3::new(-16.0, -4.0, 3.5));
        if natives::create_exterior_cam(g, cam_pos, jp, 55.0) {
            sc.bailout_cam_active = true;
        }
    }
    // 2. Open cabin door before moving everyone out the exit offset.
    if !sc.bailout_door_opened {
        sc.bailout_door_opened = true;
        let _ = natives::set_vehicle_door_open(g, &jet, 0, false, false);
    }
    let door_world = local_offset_to_world(jp, hdg, JET_DOOR_EXIT_OFFSET);

    // 3. Eject player cleanly out the door with parachute equipped!
    if let Ok(me) = g.player() {
        if let Ok(mh) = me.handle() {
            let _ = natives::detach_entity(g, mh);
        }
        sc.cabin_attached = false;
        chute::give(&me);
        let _ = me.leave_vehicle_with(&jet, 0x10);
        if me.vehicle().ok().flatten().is_some() {
            let _ = me.leave_vehicle_warp(&jet);
            let _ = me.set_position(door_world + Vec3::new(-right.x * 3.0, -right.y * 3.0, -1.5));
        }
        let _ = natives::task_parachute(g, &me);
        sc.boss_bailed = true;
    }

    // Push Senator Armstrong out the cabin door with chute equipped & invincible during drop!
    if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
        if let Ok(sh) = sen.handle() {
            let _ = natives::detach_entity(g, sh);
        }
        chute::give(&sen);
        let _ = sen.set_health(2000);
        let _ = sen.leave_vehicle_with(&jet, 0x10);
        if sen.vehicle().ok().flatten().is_some() {
            let _ = sen.leave_vehicle_warp(&jet);
            let _ = sen.set_position(door_world + Vec3::new(right.x * 4.0, right.y * 4.0, -3.5));
        }
        let _ = natives::task_parachute(g, &sen);
        let _ = natives::open_parachute(g, &sen);
        sc.senator_chute_deployed = true;
    }
    // Crew bails right behind Senator with forced parachutes!
    for (i, &ch) in sc.crew.iter().enumerate() {
        let _ = natives::detach_entity(g, ch);
        if let Some(cp) = g.ped_from_handle(ch) {
            chute::give(&cp);
            let _ = cp.leave_vehicle_with(&jet, 0x10);
            if cp.vehicle().ok().flatten().is_some() {
                let _ = cp.leave_vehicle_warp(&jet);
                let side = if i % 2 == 0 { -9.0 } else { 11.0 };
                let _ = cp.set_position(Vec3::new(jp.x + right.x * side, jp.y + right.y * side, jp.z - 8.0));
            }
            let _ = natives::task_parachute(g, &cp);
            let _ = natives::open_parachute(g, &cp);
        }
    }
    // Pilot Vega bails last once passengers are clear!
    if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
        chute::give(&pilot);
        let _ = pilot.leave_vehicle_with(&jet, 0x10);
        if pilot.vehicle().ok().flatten().is_some() {
            let _ = pilot.leave_vehicle_warp(&jet);
            let _ = pilot.set_position(Vec3::new(jp.x - right.x * 12.0, jp.y - right.y * 12.0, jp.z - 10.0));
        }
        let _ = natives::task_parachute(g, &pilot);
        let _ = natives::open_parachute(g, &pilot);
    }
}

fn guide_airborne_bailout_chutes(g: &Game<'_>, sc: &mut KidnapJetScene, _now: u64) {
    // Keep Senator Armstrong's canopy open and gently guide him toward the Drop Zone!
    if let Some(sen) = sc.senator.and_then(|h| g.ped_from_handle(h)) {
        if sen.vehicle().ok().flatten().is_none() {
            if let Ok(sp) = sen.position() {
                let gz = engine::ground_z(Vec3::new(sp.x, sp.y, sp.z + 20.0)).unwrap_or(sc.drop_zone.z);
                if sp.z - gz > 10.0 {
                    if !chute::has_pack(&sen) {
                        chute::give(&sen);
                    }
                    let _ = sen.set_health(2000);
                    let (sky, st) = chute::state(&sen).unwrap_or((false, -1));
                    if st < 1 {
                        if sky && st == 0 {
                            let _ = natives::open_parachute(g, &sen);
                        } else {
                            let _ = natives::task_parachute(g, &sen);
                            let _ = natives::open_parachute(g, &sen);
                        }
                    }
                    sc.senator_chute_deployed = true;
                    // Gentle canopy drift toward Drop Zone so he lands right where the player expects!
                    let dx = sc.drop_zone.x - sp.x;
                    let dy = sc.drop_zone.y - sp.y;
                    let flat = sqrt_f32(dx * dx + dy * dy);
                    if flat > 20.0 {
                        let _ = sen.set_velocity(Vec3::new((dx / flat) * 14.0, (dy / flat) * 14.0, -7.5));
                    }
                }
            }
        }
    }
    // Keep crew chutes open AND gently guide them onto Wild Hog Airstrip beside the Senator!
    for (i, &ch) in sc.crew.iter().enumerate() {
        if let Some(cp) = g.ped_from_handle(ch) {
            if cp.vehicle().ok().flatten().is_none() {
                if let Ok(p) = cp.position() {
                    let gz = engine::ground_z(Vec3::new(p.x, p.y, p.z + 20.0)).unwrap_or(sc.drop_zone.z);
                    if p.z - gz > 12.0 {
                        let (sky, st) = chute::state(&cp).unwrap_or((false, -1));
                        if st < 1 {
                            if sky && st == 0 {
                                let _ = natives::open_parachute(g, &cp);
                            } else {
                                let _ = natives::task_parachute(g, &cp);
                            }
                        }
                        let offset_x = ((i as f32) - 2.0) * 6.0;
                        let offset_y = if i % 2 == 0 { 6.0 } else { -6.0 };
                        let dx = (sc.drop_zone.x + offset_x) - p.x;
                        let dy = (sc.drop_zone.y + offset_y) - p.y;
                        let flat = sqrt_f32(dx * dx + dy * dy);
                        if flat > 20.0 {
                            let _ = cp.set_velocity(Vec3::new((dx / flat) * 14.0, (dy / flat) * 14.0, -7.5));
                        }
                    }
                }
            }
        }
    }
}

fn detonate_kidnap_jet_midair(g: &Game<'_>, sc: &mut KidnapJetScene) {
    sc.jet_detonated = true;
    if let Some(jet) = sc.jet.and_then(|h| g.vehicle_from_handle(h)) {
        if let Ok(jp) = jet.position() {
            let _ = g.add_explosion(jp, EXPLOSION_STICKY_BOMB, 2.8, true, false, 1.0);
            let _ = g.add_explosion(jp + Vec3::new(3.5, 0.0, 0.5), EXPLOSION_PLANE, 3.0, true, false, 0.9);
            let _ = g.add_explosion(jp + Vec3::new(-3.5, 0.0, 0.5), EXPLOSION_PLANE, 2.6, true, false, 0.7);
            let _ = jet.set_engine_on(false, true, true);
            let _ = jet.set_velocity(Vec3::new(14.0, -10.0, -24.0));
            viper::log!(
                "crime-syndicate: skyfall part2 Private Jet DETONATED midair at ({:.0},{:.0},{:.0})!",
                jp.x, jp.y, jp.z
            );
        }
    }
    if let Some(b) = sc.blip.take() {
        let _ = g.remove_blip(b);
    }
}

pub(crate) fn cleanup_kidnap_scene(g: &Game<'_>, sc: &mut KidnapJetScene) {
    if sc.bailout_cam_active {
        natives::restore_gameplay_cam(g);
        sc.bailout_cam_active = false;
    }
    if sc.cabin_attached {
        sc.cabin_attached = false;
        if let Ok(me) = g.player() {
            if let Ok(mh) = me.handle() {
                let _ = natives::detach_entity(g, mh);
            }
        }
    }
    if sc.vcia_clearance_active {
        sc.vcia_clearance_active = false;
        if let Ok(me) = g.player() {
            let _ = natives::set_police_ignore_player(g, &me, false);
            let _ = natives::set_wanted_ignore_crimes(g, &me, false);
        }
        let _ = natives::set_max_wanted_level(g, 5);
    }
    if let Some(b) = sc.blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = sc.senator_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = sc.senator_car_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(drv) = sc.senator_driver.take().and_then(|h| g.ped_from_handle(h)) {
        let _ = drv.delete();
    }
    if let Some(car) = sc.senator_car.take().and_then(|h| g.vehicle_from_handle(h)) {
        let _ = car.delete();
    }
    if let Some(b) = sc.drop_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = sc.pickup_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(drv) = sc.pickup_driver.take().and_then(|h| g.ped_from_handle(h)) {
        let _ = drv.delete();
    }
    if let Some(suv) = sc.pickup_suv.take().and_then(|h| g.vehicle_from_handle(h)) {
        empire::release_vehicle_full_stop(g, &suv);
        let _ = suv.delete();
    }
}

// -------------------------------------------------------------------------------------------------
// Model & Seat Helpers
// -------------------------------------------------------------------------------------------------

fn resolve_vehicle_model(g: &Game<'_>, candidates: &[&str]) -> Option<Model> {
    let all = g.vehicle_models();
    for want in candidates {
        let wl = want.to_ascii_lowercase();
        if let Some(vm) = all.iter().find(|vm| vm.label().to_ascii_lowercase().contains(&wl) || vm.name.to_ascii_lowercase().contains(&wl)) {
            return Some(vm.model);
        }
    }
    None
}

fn pick_loaded_pilot_model(g: &Game<'_>) -> Model {
    let m1 = Model::from_hash(empire::SPECIALIST_PILOT.model_hash);
    if g.is_model_loaded(m1).unwrap_or(false) {
        return m1;
    }
    let m2 = Model::from_hash(empire::SPECIALIST_PILOT.fallback_model_hash);
    if g.is_model_loaded(m2).unwrap_or(false) {
        return m2;
    }
    m1
}

fn pick_loaded_senator_model(g: &Game<'_>) -> Model {
    for &name in SENATOR_PED_NAMES {
        if let Some(h) = viper::native_vehicle::model_hash_from_name(name) {
            let m = Model::from_hash(h);
            let _ = g.request_model(m);
            if g.is_model_loaded(m).unwrap_or(false) {
                return m;
            }
        }
    }
    for &mh in &SENATOR_PED_FALLBACKS {
        let m = Model::from_hash(mh);
        let _ = g.request_model(m);
        if g.is_model_loaded(m).unwrap_or(false) {
            return m;
        }
    }
    Model::from_hash(SENATOR_PED_FALLBACKS[0])
}

fn pick_open_cabin_seat(jet: &Vehicle<'_>) -> Option<Seat> {
    let max_p = jet.passenger_seats().unwrap_or(8).min(10) as u8;
    // Prefer rear passenger cabin seats (2..max_p) first so Senator NEVER steals Jason's
    // reserved Seat::Passenger(1) or co-pilot cockpit Seat::Passenger(0)!
    for idx in (2..max_p).rev() {
        let s = Seat::Passenger(idx);
        if jet.is_seat_free(s).unwrap_or(false) {
            return Some(s);
        }
    }
    for idx in (0..max_p.min(2)).rev() {
        let s = Seat::Passenger(idx);
        if jet.is_seat_free(s).unwrap_or(false) {
            return Some(s);
        }
    }
    Some(Seat::Passenger(max_p.saturating_sub(1)))
}

// -------------------------------------------------------------------------------------------------
// Host Unit Tests
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skyfall_requires_all_four_late_game_prerequisites_unless_debug_unlocked() {
        let mut st = ModState::default();
        assert!(!evaluate_skyfall_prereqs(&st).all_met());
        assert_eq!(evaluate_skyfall_prereqs(&st).met_count(), 0);

        st.heist.jet_owned = true;
        assert!(!evaluate_skyfall_prereqs(&st).all_met());
        st.specialists.soviet_hired = true;
        assert!(!evaluate_skyfall_prereqs(&st).all_met());
        st.specialists.hacker_hired = true;
        assert!(!evaluate_skyfall_prereqs(&st).all_met());
        assert_eq!(evaluate_skyfall_prereqs(&st).met_count(), 3);

        // 4th prerequisite: own Private Jet (Garage item 6)
        st.garage |= 1 << GARAGE_PRIVATE_JET_IDX;
        assert!(evaluate_skyfall_prereqs(&st).all_met());
        assert_eq!(evaluate_skyfall_prereqs(&st).met_count(), 4);

        // Debug unlock bypasses gate cleanly
        let mut st_dbg = ModState::default();
        st_dbg.skyfall.force_unlocked = true;
        assert!(evaluate_skyfall_prereqs(&st_dbg).all_met());
    }

    #[test]
    fn jet_crew_training_odds_and_high_stakes_lazer_loss_rule() {
        // Rookie 1 pilot starts risky (55% / 60% with Viktor), scales up with extra pilots & sorties
        let o1 = jet_crew_strike_odds(1, 0, true);
        let o2 = jet_crew_strike_odds(2, 0, true);
        let o3 = jet_crew_strike_odds(3, 2, true);
        assert!(o1 >= 55 && o1 <= 65, "rookie pilot should carry real failure risk: {o1}");
        assert!(o2 > o1 && o3 > o2 && o3 <= 92);

        // High-Stakes Lazer Rule ONLY revokes ownership DURING Part 1
        let mut st = ModState::default();
        st.heist.jet_owned = true;
        assert!(!apply_high_stakes_lazer_loss(&mut st, false));
        assert!(st.heist.jet_owned, "outside Part 1, Lazer must respawn normally!");

        assert!(apply_high_stakes_lazer_loss(&mut st, true));
        assert!(!st.heist.jet_owned, "losing Lazer during Part 1 MUST revoke ownership!");

        // Standing Jet Crew detection
        assert!(!has_jet_crew(&st));
        st.soldiers.push(Soldier {
            id: 1,
            codename: String::from("Maverick-01"),
            elite: true,
            combat: 9,
            stealth: 7,
            driving: 9,
            cut_pct: 14,
            model_hash: 0x1,
            look: Vec::new(),
            missions_done: 3,
            status: SoldierStatus::Available,
            elite_ops: ELITE_OP_JET_PILOT,
            pending_heist_cut: 0,
        });
        assert_eq!(count_jet_pilots(&st.soldiers), 1);
        assert!(has_jet_crew(&st));
    }

    #[test]
    fn skyfall_state_encode_decode_roundtrip_and_detonation_guard() {
        let mut s = SkyfallState::default();
        s.briefed = true;
        s.part1_route = AirbaseRoute::TrainJetCrew;
        s.part1_target_count = 8;
        s.part1_done = true;
        s.jet_crew_trained_count = 3;
        s.jet_crew_sorties = 2;
        s.prep_clearance = true;
        s.prep_explosives = true;
        s.vcia_spot = Some((-2450.5, -710.0, 12.2, 1.450));
        s.drop_zone = Some((1400.0, 920.5, 9.0));

        let enc = s.encode();
        let dec = SkyfallState::decode(&enc);
        assert_eq!(dec.briefed, true);
        assert_eq!(dec.part1_route, AirbaseRoute::TrainJetCrew);
        assert_eq!(dec.part1_target_count, 8);
        assert_eq!(dec.part1_done, true);
        assert_eq!(dec.jet_crew_trained_count, 3);
        assert_eq!(dec.jet_crew_sorties, 2);
        assert_eq!(dec.prep_clearance, true);
        assert_eq!(dec.prep_explosives, true);
        assert_eq!(dec.prep_schedule, false);
        assert!(dec.vcia_spot.is_some());
        assert!(dec.drop_zone.is_some());

        // Midair sticky-bomb detonation guard (manual + 16s timed backup)
        assert!(!should_detonate_kidnap_jet(false, false, true, 1_000, 2_000));
        assert!(should_detonate_kidnap_jet(true, false, true, 1_000, 2_000)); // manual trigger!
        assert!(!should_detonate_kidnap_jet(true, true, true, 1_000, 2_000)); // already blown
        assert!(!should_detonate_kidnap_jet(true, false, false, 10_000, 20_000)); // 10s < 16s
        assert!(should_detonate_kidnap_jet(true, false, false, 10_000, 26_000)); // 16s backup!

        // Fighter scanner name matching
        assert!(is_base_fighter_name("JoBuilt P-996 LAZER"));
        assert!(is_base_fighter_name("Mammoth Hydra"));
        assert!(!is_base_fighter_name("Buckingham Nimbus"));
    }

    #[test]
    fn v091_skyfall_target_hud_formats_clear_non_buried_progress() {
        let mid = format_skyfall_target_hud(2, 5, 3);
        assert!(mid.contains("2 / 5"));
        assert!(mid.contains("3 left"));
        let done = format_skyfall_target_hud(5, 5, 0);
        assert!(done.contains("All 5"));
        assert!(done.contains("Escape airspace"));
        // v0.9.2: Confirmed kills register when !alive or hp <= 0.0, NEVER on stream-out!
        assert!(!is_skyfall_target_destroyed(true, true, 900.0, true));
        assert!(is_skyfall_target_destroyed(true, false, 100.0, true));
        assert!(is_skyfall_target_destroyed(true, true, 0.0, true));
        assert!(!is_skyfall_target_destroyed(false, false, 0.0, false));
        assert!(!is_skyfall_target_destroyed(false, false, 0.0, true));
    }

    #[test]
    fn v1_beta12_scan_base_lazers_launch_blips_per_jet_suppression_and_arming_gate() {
        // 1. Scan Base Lazers deduplicates & merges across multiple passes (all 22 jets!).
        let mut scanned: Vec<[f32; 4]> = Vec::new();
        let pass1: Vec<[f32; 4]> = (0..14)
            .map(|i| [-6900.0 - (i as f32) * 18.0, -6600.0, 24.0, 1.55])
            .collect();
        let added1 = merge_scanned_base_lazers(&mut scanned, &pass1);
        assert_eq!(added1, 14);
        assert_eq!(scanned.len(), 14);

        // Second pass has 4 near-duplicates (< 8 m) + 8 new jets = 22 total!
        let mut pass2: Vec<[f32; 4]> = (0..4)
            .map(|i| [-6900.0 - (i as f32) * 18.0 + 2.0, -6600.0 + 1.5, 24.0, 1.55])
            .collect();
        for i in 14..22 {
            pass2.push([-6900.0 - (i as f32) * 18.0, -6600.0, 24.0, 0.25]);
        }
        let added2 = merge_scanned_base_lazers(&mut scanned, &pass2);
        assert_eq!(added2, 8);
        assert_eq!(scanned.len(), 22);

        // Export text contains all 22 pasteable coordinates.
        let txt = format_scanned_lazers_export(&scanned);
        assert!(txt.contains("Total saved: 22"));
        assert!(txt.contains("#22"));

        // 2. Immediate launch blips use all 22 scanned spots (falling back to 6 baked spots when empty).
        assert_eq!(launch_blip_spots(&[]).len(), MILE_ZERO_APRON_SPOTS.len());
        assert_eq!(launch_blip_spots(&scanned).len(), 22);

        // 3. Record ONLY the 6 destroyed jets (NEVER the other 16!).
        let mut destroyed: Vec<[f32; 3]> = Vec::new();
        for s in scanned.iter().take(6) {
            assert!(record_destroyed_jet_spot(&mut destroyed, [s[0], s[1], s[2]]));
        }
        // Duplicate kill coordinate within 8 m is ignored.
        assert!(!record_destroyed_jet_spot(&mut destroyed, [scanned[0][0] + 1.0, scanned[0][1], scanned[0][2]]));
        assert_eq!(destroyed.len(), 6);

        // 4. Leave-radius arming gate: ZERO jets despawn while player stays <= 800 m!
        let mut armed = false;
        assert!(!update_suppression_arming(&mut armed, true, 350.0));
        assert!(!armed);
        assert!(!update_suppression_arming(&mut armed, true, 800.0));
        assert!(!armed);
        for s in &scanned {
            assert!(
                !should_suppress_post_skyfall_base_jet(armed, &destroyed, [s[0], s[1], s[2]], true, false, false),
                "NO jet may despawn before player leaves > 800 m!"
            );
        }

        // Player leaves > 800 m -> suppression arms!
        assert!(update_suppression_arming(&mut armed, true, 850.0));
        assert!(armed);
        // Second check doesn't re-trigger newly-armed save.
        assert!(!update_suppression_arming(&mut armed, true, 900.0));

        // On revisit when armed: ONLY the 6 destroyed spots are suppressed; all 16 untouched jets survive!
        let suppressed_count = scanned
            .iter()
            .filter(|s| should_suppress_post_skyfall_base_jet(armed, &destroyed, [s[0], s[1], s[2]], true, false, false))
            .count();
        assert_eq!(suppressed_count, 6);
        // Player's own jet / occupied jet is NEVER suppressed even if parked on a destroyed spot!
        assert!(!should_suppress_post_skyfall_base_jet(
            armed,
            &destroyed,
            [scanned[0][0], scanned[0][1], scanned[0][2]],
            true,
            false,
            true
        ));
        assert!(!should_suppress_post_skyfall_base_jet(
            armed,
            &destroyed,
            [scanned[0][0], scanned[0][1], scanned[0][2]],
            true,
            true,
            false
        ));

        // 5. Save roundtrip & backward-compat migration from beta.10/11 (13 fields, legacy bit 8).
        let mut st = SkyfallState::default();
        st.part1_done = true;
        st.base_jets_destroyed = true;
        st.suppression_armed = true;
        st.scanned_base_lazers = scanned.clone();
        st.destroyed_jet_spots = destroyed.clone();
        let dec = SkyfallState::decode(&st.encode());
        assert_eq!(dec.scanned_base_lazers.len(), 22);
        assert_eq!(dec.destroyed_jet_spots.len(), 6);
        assert!(dec.suppression_armed);

        // Legacy beta.10/11 save string (only 13 pipe fields, bit 3 + bit 8 set):
        let legacy = "264|2|0|0|0|0||0||0|0||";
        let migrated = SkyfallState::decode(legacy);
        assert!(migrated.part1_done);
        assert!(migrated.base_jets_destroyed);
        assert!(!migrated.suppression_armed);
        assert!(migrated.destroyed_jet_spots.is_empty());
        // Migrated save does NOT wipe all 22 jets!
        assert!(!should_suppress_post_skyfall_base_jet(
            migrated.suppression_armed,
            &migrated.destroyed_jet_spots,
            [scanned[0][0], scanned[0][1], scanned[0][2]],
            true,
            false,
            false
        ));
    }

    #[test]
    fn v1_beta14_live_soldier_sortie_default_timeline_covers_takeoff_ingress_attack_and_rtb() {
        let dur = 120_000.0;
        let (p0, _, _, ph0) = evaluate_default_sortie_pose(2_000.0, dur);
        let (p1, _, _, ph1) = evaluate_default_sortie_pose(35_000.0, dur);
        let (p2, _, _, ph2) = evaluate_default_sortie_pose(70_000.0, dur);
        let (p3, _, _, ph3) = evaluate_default_sortie_pose(120_000.0, dur);
        assert_eq!(ph0, 1); // Takeoff
        assert_eq!(ph1, 2); // Ingress
        assert_eq!(ph2, 3); // Attack Run over Mile Zero!
        assert_eq!(ph3, 4); // Egress & RTB to Wild Hog
        assert!(p2.distance(MILE_ZERO_BASE) < 350.0, "attack orbit must be right over Mile Zero!");
        let wh = Vec3::new(empire::AIRSTRIP_PAD_LAZER.0, empire::AIRSTRIP_PAD_LAZER.1, empire::AIRSTRIP_PAD_LAZER.2);
        assert!(p0.distance(wh) < 300.0);
        assert!(p3.distance(wh) < 250.0);
        assert!(p1.distance(wh) > 500.0);
    }

    #[test]
    fn v1_beta17_baked_24_mile_zero_lazers_and_real_skyfall_flight_path() {
        // 1. All 24 verified Mile Zero Base Lazers are baked and immediately blipped on launch!
        assert_eq!(MILE_ZERO_APRON_SPOTS.len(), 11);
        assert_eq!(launch_blip_spots(&[]).len(), 11);

        // 2. Baked Skyfall Part 2 flight recording has all 6 keyframes & valid segments!
        let baked = crate::baked_skyfall_path::baked_skyfall_flight_recording();
        assert_eq!(baked.keyframes.len(), 6);
        assert!(baked.samples.len() >= 250 && baked.samples.len() <= 450);
        let (spawn_pos, _) = baked.initial_spawn_pose().expect("KF#0 initial_position");
        assert!((spawn_pos.x - (-7151.3)).abs() < 1.0);
        assert!(baked.leg1_range().is_some());
        assert!(baked.leg2_range().is_some());
        let (wc_s, wc_e) = baked.wide_circle_range().expect("KF#5 wide_circle_path");
        let pose = crate::flight_path::sample_segment_spline(&baked.samples, wc_s, wc_e, 15_000.0, true).unwrap();
        assert!(!pose.finished);
        assert!(pose.pos.z > 500.0);

        // v1.0.0-beta.19: Skyfall business jet ALWAYS reserves rear passenger cabin Seat::Passenger(1)
        // for Jason (NEVER co-pilot cockpit Seat::Passenger(0)!).
        assert_eq!(boss_cabin_seat(4), Seat::Passenger(1));
        assert_eq!(boss_cabin_seat(6), Seat::Passenger(1));
        assert_eq!(boss_cabin_seat(2), Seat::Passenger(1));
    }

    #[test]
    fn v1_beta20_skyfall_bigger_cabin_crew_and_wild_hog_bailout_gate() {
        // 1. Dynamically fills ALL remaining rear cabin seats (2..last) while keeping Seat::Passenger(1)
        //    reserved for Jason and the last seat reserved for Senator Armstrong!
        let seats_8 = skyfall_cabin_crew_seats(8);
        assert_eq!(seats_8.len(), 5);
        assert!(!seats_8.contains(&Seat::Passenger(0)));
        assert!(!seats_8.contains(&Seat::Passenger(1))); // Jason's seat
        assert!(!seats_8.contains(&Seat::Passenger(7))); // Senator's seat
        assert_eq!(seats_8[0], Seat::Passenger(2));
        assert_eq!(seats_8[4], Seat::Passenger(6));

        let seats_10 = skyfall_cabin_crew_seats(10);
        assert_eq!(seats_10.len(), 7);
        assert!(!seats_10.contains(&Seat::Passenger(1)));
        assert!(!seats_10.contains(&Seat::Passenger(9)));

        // 2. Default drop zone is Wild Hog Airstrip so Jason, crew & Senator all land there!
        assert_eq!(DEFAULT_DROP_ZONE, empire::AIRSTRIP);

        // 3. Parachute jump NEVER triggers early mid-circle — waits until full wide circle ends
        //    right over Wild Hog Airstrip!
        assert!(!is_ready_for_wild_hog_bailout(true, 0.15, 3200.0, 15_000));
        assert!(!is_ready_for_wild_hog_bailout(true, 0.50, 200.0, 80_000)); // Even passing near Wild Hog mid-circle!
        assert!(!is_ready_for_wild_hog_bailout(true, 0.96, 330.0, 8_000)); // Wait for dialogue (>= 12s)
        assert!(is_ready_for_wild_hog_bailout(true, 0.96, 335.0, 150_000)); // Right over Wild Hog at end of circle!
        assert!(is_ready_for_wild_hog_bailout(true, 0.98, 620.0, 160_000)); // Final overflight guarantee!
        // Unrecorded fallback waits until near Drop Zone (<= 420 m):
        assert!(!is_ready_for_wild_hog_bailout(false, 0.0, 1200.0, 20_000));
        assert!(is_ready_for_wild_hog_bailout(false, 0.0, 350.0, 20_000));

        // v1.0.0-beta.22: Pickup SUV dispatches when launching Part 2 away from Wild Hog on ground!
        assert!(should_dispatch_part2_pickup_suv(1200.0, 0.5));
        assert!(!should_dispatch_part2_pickup_suv(120.0, 0.5)); // Already at Wild Hog
        assert!(!should_dispatch_part2_pickup_suv(1200.0, 80.0)); // Airborne

        // v1.0.0-beta.22: Ground rollout preserves wheel-suspension Z & never clamps 65 m/s touchdown!
        let td = crate::flight_path::compute_smooth_flight_velocity(
            Vec3::new(0.0, 0.0, 8.2),
            Vec3::new(65.0, 0.0, -0.4),
            Vec3::new(10.0, 0.0, 5.9), // 2.3m below -> must NOT jam Z into tarmac!
            Vec3::new(65.8, 0.0, -0.2),
            true,
            115.0,
        );
        assert!(td.x > 64.0, "touchdown speed must not slam into a 58 m/s wall (got {})", td.x);
        assert!((td.z - (-0.4)).abs() < 0.01, "ground rollout must preserve natural wheel-suspension Z (got {})", td.z);

        // v1.0.0-beta.23: Hard anti-inversion upright envelope + zero lateral twitch on straight runway!
        let (yaw_straight, _, _) = crate::flight_path::compute_smooth_flight_torques(2.43, 2.44, 0.0, 0.0, 0.0, 0.0, true);
        assert_eq!(yaw_straight, 0.0, "straight runway takeoff must have ZERO lateral nose torque jitter!");
        let (_, _, righting_pos) = crate::flight_path::compute_smooth_flight_torques(0.0, 1.0, 0.0, 0.0, 0.85, 0.45, false);
        assert!(righting_pos < -15.0, "excessive right bank (>37 deg) must trigger strong counter-rolling righting torque!");
        let (_, _, righting_neg) = crate::flight_path::compute_smooth_flight_torques(0.0, -1.0, 0.0, 0.0, -0.85, -0.45, false);
        assert!(righting_neg > 15.0, "excessive left bank (<-37 deg) must trigger strong counter-rolling righting torque!");

        // v1.0.0-beta.24: Long-range OBJECTIVE blips for Skyfall Part 1 targets, safe lane-obeying
        // SUV driving flags (NO 0x200 wrong-way bit!), and zero-stall 350ms boarding watchdog!
        assert_eq!(SKYFALL_TARGET_BLIP_KIND, BlipType::OBJECTIVE);
        assert_eq!(crate::natives::ROAD_DRIVING_SAFE, 786_603);
        assert_eq!(crate::natives::ROAD_DRIVING_PICKUP & 0x200, 0, "SUV pickup must NEVER set wrong-way bit 0x200!");
        assert!(!crate::empire::should_fallback_pending_board(200, false, false));
        assert!(!crate::empire::should_fallback_pending_board(350, false, false), "must NOT teleport at 350ms — let real door-open anim play!");
        assert!(!crate::empire::should_fallback_pending_board(3_500, true, false), "active door-open anim must be allowed to finish!");
        assert!(crate::empire::should_fallback_pending_board(2_500, false, false), "stuck inactive task falls back at 2.5s!");
        assert!(crate::empire::should_fallback_pending_board(7_000, true, false), "absolute safety cap at 7.0s!");

        // v1.0.0-beta.27: Universal upstream road check (`dot(lane_dir, to_player) > 0.5`) + backseat preference!
        // Heading 0.0 faces +Y; player at (0, 50) is directly downstream -> upstream node at (0, 0) accepted!
        assert!(crate::empire::is_upstream_towards_player(Vec3::new(0.0, 0.0, 5.0), 0.0, Vec3::new(0.0, 50.0, 5.0)));
        // Node ahead of player pointing away (+Y from (0, 100) while player at (0, 50)) -> REJECTED!
        assert!(!crate::empire::is_upstream_towards_player(Vec3::new(0.0, 100.0, 5.0), 0.0, Vec3::new(0.0, 50.0, 5.0)));
        // 4-door SUV (3 passenger seats) ALWAYS picks rear-right curbside backseat Seat::Passenger(2)!
        assert_eq!(
            crate::empire::pick_boss_passenger_seat(3, false, false, |_| true),
            Some(Seat::Passenger(2))
        );
        // Prison Break Wild Hog SUV drop-off MUST sit ~20 m clear of the extraction chopper pad!
        let pad_sep = crate::heist::WILD_HOG_HELIPAD_SUV_DROP.distance(crate::heist::WILD_HOG_HELIPAD);
        assert!(
            (18.0..=26.0).contains(&pad_sep),
            "Prison Break SUV drop-off must be ~18-26m clear of WILD_HOG_HELIPAD (got {pad_sep:.1}m)"
        );
        // The Home widget renders a 1-tap Skip Trip whenever riding in ANY called SUV!
        let ui_html = include_str!("phone_ui.html");
        assert!(ui_html.contains("data-act=\"garage_skip\">Skip Trip"), "renderRidingBar must expose 1-tap Skip Trip!");
        assert!(ui_html.contains("if (s.riding) notes.push("), "the Home notification must show Skip Trip while riding!");

        // v1.0.0-beta.25: Notification dedupe & flood guard + closed-loop flight waypoint extraction!
        assert!(!crate::should_allow_feed_notify(0x1234, 0x1234, 10_000, 10_000, 13_000, true), "identical msg within 25s must be suppressed!");
        assert!(crate::should_allow_feed_notify(0x1234, 0x1234, 10_000, 10_000, 36_000, true), "identical msg after 25s allowed!");
        assert!(!crate::should_allow_feed_notify(0x5678, 0x1234, 10_000, 10_000, 10_500, false), "rapid non-urgent feed toast must be rate-limited!");
        let baked = crate::baked_skyfall_path::baked_skyfall_flight_recording();
        let (s1, e1) = baked.leg1_range().unwrap();
        let wps1 = crate::flight_path::extract_flight_waypoints(&baked.samples, s1, e1, 180.0, 35.0);
        assert!(wps1.len() >= 15 && wps1.len() <= 120, "leg1 waypoints should be compact & sequential (got {})", wps1.len());

        // v1.0.0-beta.28: Forward-only waypoint advancer skips passed waypoints behind the nose,
        // and forward cruise velocity NEVER stops or reverses even if a waypoint is behind!
        let fake_wps = [
            crate::flight_path::FlightWaypoint { pos: Vec3::new(0.0, -250.0, 60.0), speed: 65.0, on_ground: false, phase_id: 1 },
            crate::flight_path::FlightWaypoint { pos: Vec3::new(0.0, 400.0, 120.0), speed: 70.0, on_ground: false, phase_id: 1 },
        ];
        let (adv_idx, finished) = crate::flight_path::advance_forward_waypoint(
            &fake_wps,
            0,
            Vec3::new(0.0, 0.0, 40.0),
            0.0, // facing +Y; wp[0] at y=-250 is BEHIND!
            false,
        );
        assert!(!finished);
        assert_eq!(adv_idx, 1, "must skip passed waypoint behind the nose!");
        let v_fwd = crate::flight_path::compute_forward_cruise_velocity(
            Vec3::new(0.0, 0.0, 40.0),
            Vec3::new(0.0, 60.0, 5.0),
            0.0, // facing +Y
            Vec3::new(0.0, -250.0, 60.0), // even if target were straight behind!
            65.0,
            false,
            56.0,
            0.05,
        );
        assert!(v_fwd.y > 45.0, "airborne jet must NEVER stop or reverse in midair (got vy={:.1})", v_fwd.y);
        assert_eq!(boss_cabin_seat(7), Seat::Passenger(1), "7-passenger Nimbus must pick rear cabin Seat::Passenger(1)!");

        // v1.0.0-beta.29: VCIA taxiway speed limiter caps straight taxi <= 7 m/s, slows on turns, stops at park spot!
        let straight_taxi = crate::flight_path::compute_ground_taxi_speed(FlightPhase::Taxiing.id(), 28.0, 0.05, 80.0);
        assert!((5.0..=7.0).contains(&straight_taxi), "straight taxi must be realistic 5-7 m/s (got {straight_taxi:.1})");
        let turn_taxi = crate::flight_path::compute_ground_taxi_speed(FlightPhase::Taxiing.id(), 28.0, 0.50, 80.0);
        assert!(turn_taxi <= 3.5, "taxi turns must slow <= 3.5 m/s (got {turn_taxi:.1})");
        let parked = crate::flight_path::compute_ground_taxi_speed(FlightPhase::Taxiing.id(), 28.0, 0.0, 2.5);
        assert_eq!(parked, 0.0, "must come to dead 0 m/s stop at recorded VCIA parking spot!");
    }
}
