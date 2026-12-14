//! v0.4.0: High-Risk Ops ("The Yacht Job" & "Military Jet Heist"), Manager SUV cruising briefing
//! with interactive Jason/Lucia dialogue, Owned Luxury Yacht (permanent ocean anchorage, blip,
//! parked Sea Sparrow, walkable deck armory pickups, Travel to Yacht, and persisted Spawn on Yacht),
//! and Owned Military Jet (`P-996 LAZER`) airfield rollout.

use alloc::format;
use alloc::string::String;
#[cfg(test)]
use alloc::vec;
use alloc::vec::Vec;

use viper::speech::{Mode, Priority};
use viper::{Blip, BlipType, DeathState, DrivingStyle, Game, Model, Result, ScriptHandle, Seat, Vec3};

use crate::boss::{self, Who};
use crate::empire::{self, paint, partner_ped, secure_vehicle, tune, VehicleClass, AIRSTRIP, AIRSTRIP_HEADING, GARAGE, PARTNER_BOARD_M};
use crate::favours;
use crate::natives;
use crate::talk;
use crate::{fmt_game_span, fmt_money, gang_model_hash, is_ped_living, mix64, save_store, ModState, Soldier, SoldierStatus, Upgrades};

// -------------------------------------------------------------------------------------------------
// Constants & Thresholds
// -------------------------------------------------------------------------------------------------

pub(crate) const STORE_HEIST: &str = "syndicate.heist";
pub(crate) const STORE_SUCCESSFUL_OPS: &str = "syndicate.successful_ops";

/// Unlock thresholds (deidarazika's spec).
pub(crate) const YACHT_MIN_SOLDIERS: usize = 25;
pub(crate) const YACHT_MIN_WINS: u32 = 10;
pub(crate) const JET_MIN_SOLDIERS: usize = 50;
pub(crate) const JET_MIN_WINS: u32 = 30;

/// Crew commitments and durations (game minutes).
pub(crate) const YACHT_CREW_REQUIRED: usize = 12;
pub(crate) const YACHT_DURATION_MIN: u64 = 480; // 8 game hours
pub(crate) const JET_CREW_REQUIRED: usize = 20;
pub(crate) const JET_DURATION_MIN: u64 = 720; // 12 game hours

/// v0.5.9: Persistent specialty-trained Elite team size per heist type (12 trained veterans).
pub(crate) const HEIST_ELITE_TEAM_SIZE: usize = 12;
/// Soldier specialty bitmask flags (`Soldier::elite_ops`).
pub(crate) const ELITE_OP_YACHT: u8 = 1 << 0;
pub(crate) const ELITE_OP_JET: u8 = 1 << 1;

/// v0.5.9: Realistic multi-day heist prep durations (game minutes; 1 game day = 1,440 min).
/// Selecting/purchasing Speedboat vs Sea Heli stays instant; training & bribing/intel take days!
pub(crate) const GAME_DAY_MIN: u64 = 1_440;
pub(crate) const PREP_YACHT_ELITE_MIN: u64 = 3 * GAME_DAY_MIN; // 3 in-game days for 12 fresh soldiers
pub(crate) const PREP_YACHT_BRIBE_MIN: u64 = 2 * GAME_DAY_MIN; // 2 in-game days
pub(crate) const PREP_JET_INSIDE_MAN_MIN: u64 = 2 * GAME_DAY_MIN; // 2 in-game days
pub(crate) const PREP_JET_ELITE_MIN: u64 = 4 * GAME_DAY_MIN; // 4 in-game days for 12 fresh soldiers
pub(crate) const PREP_JET_RADAR_JAM_MIN: u64 = 3 * GAME_DAY_MIN; // 3 in-game days

/// Prep costs.
pub(crate) const COST_APPROACH_SPEEDBOAT: u32 = 85_000;
pub(crate) const COST_APPROACH_SEA_HELI: u32 = 220_000;
pub(crate) const COST_YACHT_ELITE: u32 = 150_000;
pub(crate) const COST_YACHT_BRIBE: u32 = 120_000;

pub(crate) const COST_JET_INSIDE_MAN: u32 = 250_000;
pub(crate) const COST_JET_ELITE: u32 = 300_000;
pub(crate) const COST_JET_RADAR_JAM: u32 = 350_000;

/// Rewards on success.
pub(crate) const YACHT_REWARD_CASH: u32 = 1_250_000;
pub(crate) const YACHT_REWARD_REP: u32 = 500;
pub(crate) const JET_REWARD_CASH: u32 = 2_500_000;
pub(crate) const JET_REWARD_REP: u32 = 1_000;

/// Call-in cost for the owned Military Jet (`P-996 LAZER`).
pub(crate) const LAZER_CALL_COST: u32 = 10_000;

/// Verified deep open-ocean anchorage off Ocean Beach / Vice Beach (`wh=0.3`, `gz=None` across 200 m).
pub(crate) const YACHT_ANCHOR: Vec3 = Vec3::new(1950.0, -850.0, 0.3);
pub(crate) const YACHT_HEADING: f32 = 0.65;
const YACHT_STREAM_M: f32 = 360.0;
const YACHT_DESPAWN_M: f32 = 520.0;

/// Verified GTA VI vehicle models (preferred first, checked against live catalog).
/// Calder Marquis is a verified 4-seat luxury yacht (`0xbacefd457e065833`); larger cruisers
/// (CB69, Dibnah, Torlan, Cretacean, Sea Enchantress, Shasa) also checked.
pub(crate) const YACHT_MODELS: &[&str] = &[
    "Marquis",
    "CB69",
    "Dibnah",
    "Torlan",
    "Cretacean",
    "Sea Enchantress",
    "Shasa",
    "Yakuruna",
];
pub(crate) const SEA_HELI_MODELS: &[&str] = &["Sea Sparrow"];
pub(crate) const LAZER_MODELS: &[&str] = &["P-996 LAZER"];
/// Garage index of the gang's Luxury SUV (`Baller ST-D`, `Rebla GTS`, `Dubsta`, `Baller`) —
/// reused directly for Manager SUV briefings so the exact same 4-seat cabin Luxury SUV spawns
/// (never a Coast Guard / emergency Granger with exterior running-board seats!).
pub(crate) const LUXURY_SUV_GARAGE_IDX: usize = 2;
pub(crate) const MEETING_SUV_MODELS: &[&str] = &[
    "Baller ST-D",
    "Rebla GTS",
    "Dubsta",
    "Baller",
];

/// Deck armory stations scattered across the owned yacht deck (local offset in yacht frame:
/// right, forward, extra z; weapon name in GTA VI catalog; ammo; visual prop fallback).
pub(crate) struct DeckStation {
    pub(crate) label: &'static str,
    pub(crate) weapon_name: &'static str,
    pub(crate) fallback_weapon: &'static str,
    pub(crate) ammo: u32,
    pub(crate) prop_name: &'static str,
    pub(crate) local_xy: (f32, f32),
}

pub(crate) const DECK_STATIONS: [DeckStation; 4] = [
    DeckStation {
        label: "Assault Rifle (Duke 556)",
        weapon_name: "Duke 556",
        fallback_weapon: "Kozlov KZ-59",
        ammo: 300,
        prop_name: "w_ar_carbinerifle",
        local_xy: (-1.4, -2.5),
    },
    DeckStation {
        label: "SMG (AdB PD-90)",
        weapon_name: "AdB PD-90",
        fallback_weapon: "Vom Feuer VF5",
        ammo: 300,
        prop_name: "w_sb_smg",
        local_xy: (1.4, -2.5),
    },
    DeckStation {
        label: "Shotgun (Goodwin Comshot 12)",
        weapon_name: "Goodwin Comshot 12",
        fallback_weapon: "Goodwin LMG 6",
        ammo: 100,
        prop_name: "w_sg_pumpshotgun",
        local_xy: (-1.4, 2.0),
    },
    DeckStation {
        label: "Sniper & Grenades (Fairview FF-SR)",
        weapon_name: "Fairview FF-SR",
        fallback_weapon: "Fairview FF-50",
        ammo: 80,
        prop_name: "w_sr_sniperrifle",
        local_xy: (1.4, 2.0),
    },
];

// -------------------------------------------------------------------------------------------------
// Persisted Heist & Reward State
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HighRiskOp {
    Yacht,
    MilitaryJet,
}

impl HighRiskOp {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Yacht => "The Yacht Job",
            Self::MilitaryJet => "Military Jet Heist",
        }
    }

    pub(crate) fn short_label(self) -> &'static str {
        match self {
            Self::Yacht => "Yacht Job",
            Self::MilitaryJet => "Military Jet",
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::Yacht => 0,
            Self::MilitaryJet => 1,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::MilitaryJet,
            _ => Self::Yacht,
        }
    }

    pub(crate) fn elite_bit(self) -> u8 {
        match self {
            Self::Yacht => ELITE_OP_YACHT,
            Self::MilitaryJet => ELITE_OP_JET,
        }
    }

    pub(crate) fn specialty_label(self) -> &'static str {
        match self {
            Self::Yacht => "Yacht CQB",
            Self::MilitaryJet => "Air-Raid",
        }
    }
}

/// v0.5.9: Multi-day timed prep activities (training & bribes/intel; approach vehicle stays instant).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrepKind {
    YachtElite,
    YachtBribe,
    JetInsideMan,
    JetElite,
    JetRadarJam,
}

impl PrepKind {
    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::YachtElite => 0,
            Self::YachtBribe => 1,
            Self::JetInsideMan => 2,
            Self::JetElite => 3,
            Self::JetRadarJam => 4,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::YachtElite),
            1 => Some(Self::YachtBribe),
            2 => Some(Self::JetInsideMan),
            3 => Some(Self::JetElite),
            4 => Some(Self::JetRadarJam),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::YachtElite => "Yacht Elite CQB Training",
            Self::YachtBribe => "Harbor Patrol Bribe & Coastal Intel",
            Self::JetInsideMan => "Airfield Inside Man & Security Keycards",
            Self::JetElite => "Military Jet Elite Air-Raid Training",
            Self::JetRadarJam => "Radar Jammer & Extraction Chopper",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ActivePrep {
    pub(crate) kind: PrepKind,
    pub(crate) started_min: u64,
    pub(crate) complete_at_min: u64,
    pub(crate) trainee_ids: Vec<u32>,
}

/// v0.5.9: Proportional & mentor-accelerated Elite Soldier training quote for a heist type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EliteTrainingQuote {
    pub(crate) target: usize,
    pub(crate) existing: usize,
    pub(crate) need_train: usize,
    pub(crate) mentored: bool,
    pub(crate) cost: u32,
    pub(crate) duration_min: u64,
}

/// Counts living soldiers on the roster who already completed specialty training for `op`.
pub(crate) fn count_specialty_elites(soldiers: &[Soldier], op: HighRiskOp) -> usize {
    let bit = op.elite_bit();
    soldiers.iter().filter(|s| s.elite_ops & bit != 0).count()
}

/// Pure proportional cost & multi-day duration quote for training the `HEIST_ELITE_TEAM_SIZE` (12)
/// Elite soldiers for `op`. Surviving Elites (`existing >= 1`) mentor replacements for 30% lower
/// cost and 35% faster training time; 12+ surviving Elites need $0 and 0 min!
pub(crate) fn elite_training_quote(op: HighRiskOp, existing_elites: usize) -> EliteTrainingQuote {
    let (base_cost, base_dur) = match op {
        HighRiskOp::Yacht => (COST_YACHT_ELITE, PREP_YACHT_ELITE_MIN),
        HighRiskOp::MilitaryJet => (COST_JET_ELITE, PREP_JET_ELITE_MIN),
    };
    let target = HEIST_ELITE_TEAM_SIZE;
    let existing = existing_elites.min(target);
    let need_train = target.saturating_sub(existing);
    if need_train == 0 {
        return EliteTrainingQuote {
            target,
            existing,
            need_train: 0,
            mentored: true,
            cost: 0,
            duration_min: 0,
        };
    }
    let mentored = existing >= 1;
    let (cost, duration_min) = if !mentored {
        (base_cost, base_dur)
    } else {
        let raw_cost = (base_cost as u64 * need_train as u64) / target as u64;
        // 30% mentor discount, rounded to nearest $100, minimum $2,500.
        let disc = (raw_cost * 70) / 100;
        let rounded = ((disc + 50) / 100) * 100;
        let raw_dur = (base_dur * need_train as u64) / target as u64;
        // 35% mentor speedup, minimum 6 game hours (360 min).
        let fast_dur = ((raw_dur * 65) / 100).max(360);
        (rounded.max(2_500) as u32, fast_dur)
    };
    EliteTrainingQuote {
        target,
        existing,
        need_train,
        mentored,
        cost,
        duration_min,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum YachtApproach {
    #[default]
    None,
    Speedboat,
    SeaHeli,
}

impl YachtApproach {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::None => "Not picked",
            Self::Speedboat => "Speedboat (+10%)",
            Self::SeaHeli => "Sea Heli (+20%)",
        }
    }

    pub(crate) fn odds_bonus(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Speedboat => 10,
            Self::SeaHeli => 20,
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Speedboat => 1,
            Self::SeaHeli => 2,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Speedboat,
            2 => Self::SeaHeli,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ActiveHighRiskOp {
    pub(crate) op: HighRiskOp,
    pub(crate) soldier_ids: Vec<u32>,
    pub(crate) started_min: u64,
    pub(crate) complete_at_min: u64,
}

/// Persisted High-Risk Ops state (saved under `syndicate.heist`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HeistState {
    pub(crate) force_unlocked: bool,
    pub(crate) yacht_unlock_notified: bool,
    pub(crate) yacht_accepted: bool,
    pub(crate) yacht_approach: YachtApproach,
    pub(crate) yacht_elite_trained: bool,
    pub(crate) yacht_patrol_bribed: bool,
    pub(crate) yacht_owned: bool,
    pub(crate) yacht_spawn_point: bool,
    pub(crate) jet_unlock_notified: bool,
    pub(crate) jet_accepted: bool,
    pub(crate) jet_inside_man: bool,
    pub(crate) jet_elite_trained: bool,
    pub(crate) jet_radar_jammed: bool,
    pub(crate) jet_owned: bool,
    pub(crate) active_op: Option<ActiveHighRiskOp>,
    /// v0.5.9: multi-day timed heist preps (training & bribes/intel).
    pub(crate) active_preps: Vec<ActivePrep>,
}

impl HeistState {
    pub(crate) fn active_prep_for(&self, kind: PrepKind) -> Option<&ActivePrep> {
        self.active_preps.iter().find(|p| p.kind == kind)
    }

    pub(crate) fn encode(&self) -> String {
        let mut flags: u32 = 0;
        if self.force_unlocked { flags |= 1 << 0; }
        if self.yacht_unlock_notified { flags |= 1 << 1; }
        if self.yacht_accepted { flags |= 1 << 2; }
        if self.yacht_elite_trained { flags |= 1 << 3; }
        if self.yacht_patrol_bribed { flags |= 1 << 4; }
        if self.yacht_owned { flags |= 1 << 5; }
        if self.yacht_spawn_point { flags |= 1 << 6; }
        if self.jet_unlock_notified { flags |= 1 << 7; }
        if self.jet_accepted { flags |= 1 << 8; }
        if self.jet_inside_man { flags |= 1 << 9; }
        if self.jet_elite_trained { flags |= 1 << 10; }
        if self.jet_radar_jammed { flags |= 1 << 11; }
        if self.jet_owned { flags |= 1 << 12; }
        let act = match &self.active_op {
            Some(a) => {
                let ids: Vec<String> = a.soldier_ids.iter().map(|id| format!("{id}")).collect();
                format!("{}:{}:{}:{}", a.op.to_u8(), a.started_min, a.complete_at_min, ids.join(","))
            }
            None => String::new(),
        };
        let preps: Vec<String> = self
            .active_preps
            .iter()
            .map(|p| {
                let ids: Vec<String> = p.trainee_ids.iter().map(|id| format!("{id}")).collect();
                format!("{}:{}:{}:{}", p.kind.to_u8(), p.started_min, p.complete_at_min, ids.join(","))
            })
            .collect();
        format!("{flags}|{}|{act}|{}", self.yacht_approach.to_u8(), preps.join(";"))
    }

    pub(crate) fn decode(s: &str) -> Self {
        let mut parts = s.splitn(4, '|');
        let flags = parts.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let approach = parts.next().and_then(|v| v.parse::<u8>().ok()).map(YachtApproach::from_u8).unwrap_or_default();
        let active_op = parts.next().and_then(|raw| {
            if raw.is_empty() {
                return None;
            }
            let mut p = raw.splitn(4, ':');
            let op = HighRiskOp::from_u8(p.next()?.parse().ok()?);
            let started_min = p.next()?.parse().ok()?;
            let complete_at_min = p.next()?.parse().ok()?;
            let soldier_ids: Vec<u32> = p
                .next()
                .unwrap_or("")
                .split(',')
                .filter_map(|x| x.parse::<u32>().ok())
                .collect();
            if soldier_ids.is_empty() {
                return None;
            }
            Some(ActiveHighRiskOp {
                op,
                soldier_ids,
                started_min,
                complete_at_min,
            })
        });
        let active_preps: Vec<ActivePrep> = parts
            .next()
            .unwrap_or("")
            .split(';')
            .filter(|raw| !raw.is_empty())
            .filter_map(|raw| {
                let mut p = raw.splitn(4, ':');
                let kind = PrepKind::from_u8(p.next()?.parse().ok()?)?;
                let started_min = p.next()?.parse().ok()?;
                let complete_at_min = p.next()?.parse().ok()?;
                let trainee_ids: Vec<u32> = p
                    .next()
                    .unwrap_or("")
                    .split(',')
                    .filter_map(|x| x.parse::<u32>().ok())
                    .collect();
                Some(ActivePrep {
                    kind,
                    started_min,
                    complete_at_min,
                    trainee_ids,
                })
            })
            .collect();
        Self {
            force_unlocked: flags & (1 << 0) != 0,
            yacht_unlock_notified: flags & (1 << 1) != 0,
            yacht_accepted: flags & (1 << 2) != 0,
            yacht_approach: approach,
            yacht_elite_trained: flags & (1 << 3) != 0,
            yacht_patrol_bribed: flags & (1 << 4) != 0,
            yacht_owned: flags & (1 << 5) != 0,
            yacht_spawn_point: flags & (1 << 6) != 0,
            jet_unlock_notified: flags & (1 << 7) != 0,
            jet_accepted: flags & (1 << 8) != 0,
            jet_inside_man: flags & (1 << 9) != 0,
            jet_elite_trained: flags & (1 << 10) != 0,
            jet_radar_jammed: flags & (1 << 11) != 0,
            jet_owned: flags & (1 << 12) != 0,
            active_op,
            active_preps,
        }
    }

    pub(crate) fn prep_in_progress(&self, kind: PrepKind) -> Option<&ActivePrep> {
        self.active_preps.iter().find(|p| p.kind == kind)
    }

    pub(crate) fn yacht_preps_done(&self) -> usize {
        (self.yacht_approach != YachtApproach::None) as usize
            + self.yacht_elite_trained as usize
            + self.yacht_patrol_bribed as usize
    }

    pub(crate) fn jet_preps_done(&self) -> usize {
        self.jet_inside_man as usize + self.jet_elite_trained as usize + self.jet_radar_jammed as usize
    }

    pub(crate) fn yacht_ready_to_launch(&self) -> bool {
        !self.yacht_owned && self.yacht_accepted && self.yacht_preps_done() == 3 && self.active_op.is_none()
    }

    pub(crate) fn jet_ready_to_launch(&self) -> bool {
        !self.jet_owned && self.jet_accepted && self.jet_preps_done() == 3 && self.active_op.is_none()
    }
}

// -------------------------------------------------------------------------------------------------
// Pure Unlock, Seating, Odds & High-Risk Resolution Logic (Unit-Tested)
// -------------------------------------------------------------------------------------------------

pub(crate) fn is_yacht_unlocked(soldiers: usize, successful_ops: u32, force: bool) -> bool {
    force || (soldiers >= YACHT_MIN_SOLDIERS && successful_ops >= YACHT_MIN_WINS)
}

pub(crate) fn is_jet_unlocked(soldiers: usize, successful_ops: u32, force: bool) -> bool {
    force || (soldiers >= JET_MIN_SOLDIERS && successful_ops >= JET_MIN_WINS)
}

/// Cabin-only passenger seats occupied by managers inside the 4-seat Luxury SUV.
/// NEVER uses exterior running-board seats (`>= 3`) and ALWAYS keeps `Seat::Passenger(2)`
/// (rear-right) open inside the cabin for the player (and `Seat::Passenger(1)` open too when
/// Jason/Lucia's partner is nearby!).
/// - Solo: Driver (`-1`) + Manager #2 (`0`, front passenger) + Manager #3 (`1`, rear-left) ->
///   `Seat::Passenger(2)` (rear-right) open for the player!
/// - With Partner: Driver (`-1`) + Manager #2 (`0`, front passenger) ->
///   BOTH `Seat::Passenger(1)` & `Seat::Passenger(2)` open in the backseat for Boss & Partner!
pub(crate) fn meeting_manager_seats(partner_active: bool) -> &'static [u8] {
    if partner_active {
        &[0]
    } else {
        &[0, 1]
    }
}

/// Number of passenger managers seated beside the gang driver in the Luxury SUV cabin.
pub(crate) fn meeting_manager_count(partner_active: bool) -> usize {
    meeting_manager_seats(partner_active).len()
}

/// Success odds for The Yacht Job (genuinely high-risk: base 22%, max 80% — never guaranteed!).
pub(crate) fn yacht_odds(heist: &HeistState, upgrades: &Upgrades, morale: u8) -> u32 {
    let mut odds = 22i32;
    odds += heist.yacht_approach.odds_bonus();
    if heist.yacht_elite_trained {
        odds += 16;
    }
    if heist.yacht_patrol_bribed {
        odds += 14;
    }
    odds += (upgrades.armory as i32) * 2 + (upgrades.intel as i32) * 2;
    odds += favours::morale_odds_bonus(morale);
    odds.clamp(15, 80) as u32
}

/// Success odds for the Military Jet Heist (even higher risk: base 15%, max 78%).
pub(crate) fn jet_odds(heist: &HeistState, upgrades: &Upgrades, morale: u8) -> u32 {
    let mut odds = 15i32;
    if heist.jet_inside_man {
        odds += 15;
    }
    if heist.jet_elite_trained {
        odds += 18;
    }
    if heist.jet_radar_jammed {
        odds += 17;
    }
    odds += (upgrades.armory as i32) * 2 + (upgrades.intel as i32) * 2;
    odds += favours::morale_odds_bonus(morale);
    odds.clamp(12, 78) as u32
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HighRiskOutcome {
    pub(crate) succeeded: bool,
    pub(crate) roll: u32,
    pub(crate) odds: u32,
    pub(crate) kia_ids: Vec<u32>,
    pub(crate) jailed_ids: Vec<(u32, u32)>, // (soldier_id, bail_cost)
    pub(crate) cash_reward: u32,
    pub(crate) rep_reward: u32,
    pub(crate) morale_delta: i32,
}

/// Resolves a High-Risk Op with genuine casualty risk (even wins can lose soldiers; losses hurt!).
pub(crate) fn resolve_high_risk(
    op: HighRiskOp,
    odds: u32,
    squad: &[&Soldier],
    armory: u8,
    fund_on: bool,
    seed: u64,
) -> HighRiskOutcome {
    let roll = (mix64(seed ^ 0x4852_4F50) % 100) as u32;
    let succeeded = roll < odds;

    // Casualty targets: real danger on both wins and losses!
    let (kia_min, kia_max, jail_max) = match (op, succeeded) {
        (HighRiskOp::Yacht, true) => (0usize, 2usize, 1usize),
        (HighRiskOp::Yacht, false) => (2, 5, 3),
        (HighRiskOp::MilitaryJet, true) => (1, 4, 2),
        (HighRiskOp::MilitaryJet, false) => (4, 8, 4),
    };

    // Better armory slightly trims max casualties on a win, but never removes risk on high-risk ops.
    let eff_kia_max = if succeeded && armory >= 3 && kia_max > kia_min {
        kia_max - 1
    } else {
        kia_max
    };
    let span = eff_kia_max.saturating_sub(kia_min) + 1;
    let kia_count = (kia_min + (mix64(seed ^ 0xDEAD_1) as usize % span)).min(squad.len());
    let remain = squad.len().saturating_sub(kia_count);
    let jail_count = if jail_max == 0 || remain == 0 {
        0
    } else {
        (mix64(seed ^ 0xBA11_2) as usize % (jail_max + 1)).min(remain)
    };

    // Order candidates so lower-combat non-elite soldiers take hits first (with randomness);
    // specialty-trained Elites for this op have stronger survival training (still real risk!).
    let op_bit = op.elite_bit();
    let mut order: Vec<(usize, u32)> = squad
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let protect = (s.combat as u32) * 4
                + if s.elite { 14 } else { 0 }
                + if s.elite_ops & op_bit != 0 { 10 } else { 0 };
            let jitter = (mix64(seed ^ ((s.id as u64) << 17) ^ i as u64) % 35) as u32;
            (i, protect + jitter)
        })
        .collect();
    order.sort_by_key(|&(_, score)| score);

    let mut kia_ids = Vec::new();
    let mut jailed_ids = Vec::new();
    for (idx, &(si, _)) in order.iter().enumerate() {
        let sol = squad[si];
        if idx < kia_count {
            kia_ids.push(sol.id);
        } else if idx < kia_count + jail_count {
            let base_bail = if op == HighRiskOp::MilitaryJet { 12_000 } else { 7_500 };
            let bail = favours::bail_with_fund(base_bail, fund_on);
            jailed_ids.push((sol.id, bail));
        }
    }

    let (cash_reward, rep_reward, morale_delta) = match (op, succeeded) {
        (HighRiskOp::Yacht, true) => (YACHT_REWARD_CASH, YACHT_REWARD_REP, 12 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::Yacht, false) => (0, 0, -10 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::MilitaryJet, true) => (JET_REWARD_CASH, JET_REWARD_REP, 15 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::MilitaryJet, false) => (0, 0, -14 - (kia_ids.len() as i32) * 2),
    };

    HighRiskOutcome {
        succeeded,
        roll,
        odds,
        kia_ids,
        jailed_ids,
        cash_reward,
        rep_reward,
        morale_delta,
    }
}

// -------------------------------------------------------------------------------------------------
// Interactive Manager Briefing Dialogue (Jason & Lucia tailored)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MeetingStage {
    Loading,
    Seating,
    Approaching,
    WaitingForBoss,
    Cruising,
    PullingOver,
}

pub(crate) struct MeetingRuntime {
    pub(crate) op: HighRiskOp,
    pub(crate) stage: MeetingStage,
    pub(crate) model: Model,
    pub(crate) driver_model: Model,
    pub(crate) manager_models: Vec<Model>,
    pub(crate) vehicle: Option<ScriptHandle>,
    pub(crate) driver: Option<ScriptHandle>,
    pub(crate) managers: Vec<(String, ScriptHandle)>,
    pub(crate) manager_target_count: usize,
    pub(crate) blip: Option<Blip>,
    pub(crate) dest: Vec3,
    pub(crate) started_ms: u64,
    pub(crate) stage_ms: u64,
    pub(crate) last_order_ms: u64,
    pub(crate) beat: u8,
    pub(crate) beat_introduced: bool,
    /// v0.5.6: automatic multi-line spoken briefing cursor & timer so managers deliver the ENTIRE
    /// heist briefing line-by-line while cruising (not just 1 line!).
    pub(crate) brief_line_idx: usize,
    pub(crate) next_brief_line_ms: u64,
    pub(crate) partner_waited_ms: u64,
    pub(crate) wrong_way: empire::WrongWayWatch,
}

pub(crate) struct DialogueChoice {
    pub(crate) label: &'static str,
    pub(crate) boss_jason: &'static str,
    pub(crate) boss_lucia: &'static str,
    pub(crate) mgr_reply: &'static str,
    pub(crate) next_beat: u8,
    pub(crate) action: DialogueAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DialogueAction {
    Continue,
    AcceptOp,
    DeferOp,
}

/// v0.5.6 / v0.5.7: complete multi-line spoken heist briefing delivered automatically line-by-line
/// by the managers inside the Luxury SUV (target, preps, approach choices, crew/risk, payout &
/// reward, and a clear final call-to-action telling the boss to open their phone to give the order!).
pub(crate) fn full_briefing_lines(op: HighRiskOp) -> &'static [&'static str] {
    match op {
        HighRiskOp::Yacht => &[
            "Boss, a tech billionaire moored a luxury yacht off Ocean Beach. Vault, helipad, private deck — the whole deal.",
            "Here's what the heist takes: three preps before we hit the hull.",
            "First, stage an insertion craft — a fast Speedboat ($85K) or an amphibious Sea Helicopter ($220K, higher odds).",
            "Second, drill six veterans into an Elite CQB squad ($150K), and third, bribe Harbor Patrol ($120K) to blind their transponder.",
            "We commit twelve soldiers minimum. Expect heavy contractor resistance and real casualties if prep is light.",
            "Pull it off and we clear $1.25M plus permanent ownership of the Yacht, its Sea Sparrow, deck armory & spawn point.",
            "That's the whole play, boss. Open SYNDICATE OS on your phone and head to Heists to give the order whenever you're ready.",
        ],
        HighRiskOp::MilitaryJet => &[
            "Boss, our contact at Mile Zero Air Station spotted an unlocked P-996 LAZER fighter jet sitting on the tarmac.",
            "This is the highest-risk score we've ever run — it takes three heavy preps to survive base defenses.",
            "First, pay off an Airfield Inside Man ($250K) for hangar gate codes and patrol rosters.",
            "Second, train an Elite Air-Raid squad ($300K), and third, rig a military Radar Jammer & extraction chopper ($350K) to beat the SAM batteries.",
            "Twenty soldiers minimum go in. Even a win can cost lives if we skip prep.",
            "Pull it off and we take $2.5M plus permanent ownership of the P-996 LAZER at Wild Hog Airfield.",
            "That's the full run, boss. Open SYNDICATE OS on your phone and hit the Heists tab to give the order whenever you're ready.",
        ],
    }
}

pub(crate) fn briefing_intro(op: HighRiskOp, beat: u8) -> &'static str {
    match (op, beat) {
        (HighRiskOp::Yacht, 0) => "Boss, a tech billionaire moored a luxury yacht off Ocean Beach. Vault, helipad, the works.",
        (HighRiskOp::Yacht, 1) => "We need to pick how we hit the hull: fast speedboat raid or drop straight in by sea helicopter.",
        (HighRiskOp::Yacht, 2) => "Three preps: approach craft, train an elite unit, and bribe Harbor Patrol to kill their transponder.",
        (HighRiskOp::Yacht, _) => "Twelve soldiers committed, real gunfire, real risk. You want us to open the Yacht Job board?",
        (HighRiskOp::MilitaryJet, 0) => "Boss, our contact at Mile Zero spotted an unlocked P-996 LAZER on the tarmac. Biggest score yet.",
        (HighRiskOp::MilitaryJet, 1) => "SAM batteries and base security mean we need an inside man, keycards, and a full radar jammer.",
        (HighRiskOp::MilitaryJet, 2) => "Twenty soldiers minimum, elite air-raid training, and expect losses even if we pull it off.",
        (HighRiskOp::MilitaryJet, _) => "If we pull it off, that fighter jet is ours at Wild Hog Airfield. Do we green-light the Military Jet?",
    }
}

pub(crate) fn briefing_choices(op: HighRiskOp, beat: u8) -> &'static [DialogueChoice] {
    match (op, beat) {
        (HighRiskOp::Yacht, 0) => &[
            DialogueChoice {
                label: "What's the payout and the catch?",
                boss_jason: "Talk numbers. What do we walk away with, and what's the catch?",
                boss_lucia: "Sounds rich. What's the take, and how ugly does it get?",
                mgr_reply: "$1.25M in the vault, the yacht's ours off Vice Beach with its Sea Sparrow — but patrols shoot to kill.",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Who's guarding that boat?",
                boss_jason: "Private security or feds? I don't send our people in blind.",
                boss_lucia: "Who's on that deck? Mercs? Coast Guard?",
                mgr_reply: "Ex-military contractors on deck plus Harbor Patrol sweeps. Twelve soldiers minimum.",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Skip ahead - how do we board?",
                boss_jason: "Save the sales pitch. How are we getting onto that deck?",
                boss_lucia: "Skip to the fun part. How do we get on board?",
                mgr_reply: "Straight to business. Two ways onto the water — boat or air.",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Yacht, 1) => &[
            DialogueChoice {
                label: "Speedboat raid (cheaper, lower profile)",
                boss_jason: "Fast boat at night. Cheaper, lower profile, harder to spot on radar.",
                boss_lucia: "A speedboat is cheaper and keeps us low under the chop.",
                mgr_reply: "Smart call — $85K setup, +10% odds. You can lock it in under High-Risk Ops.",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Sea Helicopter (pricier, better odds)",
                boss_jason: "Sea Sparrow drops our unit right over the stern. Worth the extra cash.",
                boss_lucia: "Sea helicopter — hit from above, grab the boat, fly straight off.",
                mgr_reply: "Costs $220K to rig, gives +20% odds — and leaves us air superiority over the deck.",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Can we hit from both angles?",
                boss_jason: "Why pick one? Split the crew, hit boat and air at once.",
                boss_lucia: "Why not both? Boats below, chopper up top?",
                mgr_reply: "Splits our twelve-man team too thin, boss. One clean insertion keeps people alive.",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Yacht, 2) => &[
            DialogueChoice {
                label: "Ask about Elite Squad training",
                boss_jason: "Our crew's tough, why pay extra to drill an elite unit?",
                boss_lucia: "Are our soldiers ready for deck-to-deck firefights?",
                mgr_reply: "$150K puts six veterans through CQB drills — makes them Elite and adds +16% odds.",
                next_beat: 3,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Ask about Harbor Patrol bribe",
                boss_jason: "Can we actually buy off Harbor Patrol without a setup?",
                boss_lucia: "Harbor Patrol takes bribes? Since when?",
                mgr_reply: "$120K to the right harbor master buys a 20-minute blackout and the yacht's transponder (+14% odds).",
                next_beat: 3,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Got it - let's talk final call",
                boss_jason: "Alright, I got the picture. Let's call it.",
                boss_lucia: "Okay, I'm with you. Let's make the call.",
                mgr_reply: "Your word, boss. Say go and we set up the High-Risk Ops board.",
                next_beat: 3,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Yacht, _) => &[
            DialogueChoice {
                label: "ACCEPT: Open The Yacht Job",
                boss_jason: "We're doing it. Open the board and pull over.",
                boss_lucia: "We're taking that yacht. Set it up and drop us off!",
                mgr_reply: "Yes boss! High-Risk Ops is live in your menu. Pulling over now.",
                next_beat: 3,
                action: DialogueAction::AcceptOp,
            },
            DialogueChoice {
                label: "MAYBE LATER: Drop me off (keep available)",
                boss_jason: "Not yet. Give me time to build cash and crew. Pull over.",
                boss_lucia: "Hold off for now. Keep the plan warm and drop us off.",
                mgr_reply: "No rush, boss. Call Meet up with Managers anytime you're ready.",
                next_beat: 3,
                action: DialogueAction::DeferOp,
            },
        ],
        (HighRiskOp::MilitaryJet, 0) => &[
            DialogueChoice {
                label: "How crazy is raiding Mile Zero?",
                boss_jason: "Stealing from the military is a death wish if we slip once.",
                boss_lucia: "A fighter jet?! Are you out of your mind — I love it. What's the risk?",
                mgr_reply: "Highest risk we've ever run. Even if we win we'll lose good people — but $2.5M and a P-996 LAZER.",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Where do we stash a fighter jet?",
                boss_jason: "Even if we fly it out, where the hell do we park a jet?",
                boss_lucia: "Where are we hiding a military jet without four stars?",
                mgr_reply: "Wild Hog Airfield, scrubbed tail numbers. Call it anytime for $10K once it's ours.",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::MilitaryJet, 1) => &[
            DialogueChoice {
                label: "Ask about the Inside Man & Keycards",
                boss_jason: "Who's the inside man? Better not be an undercover.",
                boss_lucia: "This mechanic at Mile Zero — can we trust him?",
                mgr_reply: "He's buried in gambling debt. $250K gets hangar gate codes and patrol rosters (+15% odds).",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Ask about the Radar Jammer",
                boss_jason: "SAMs will shred a jet before it clears the fence.",
                boss_lucia: "What stops the base from shooting our pilot out of the sky?",
                mgr_reply: "$350K buys a military radar jammer and extraction chopper for our ground team (+17% odds).",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::MilitaryJet, 2) => &[
            DialogueChoice {
                label: "Twenty soldiers is half the gang",
                boss_jason: "Twenty people on one raid. If it goes south, we bleed.",
                boss_lucia: "Twenty soldiers is huge. Train them right or don't send them.",
                mgr_reply: "$300K for Elite Air-Raid drills puts eight vets on point (+18% odds). Still never a safe job.",
                next_beat: 3,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Let's decide now",
                boss_jason: "Enough talk. Let's call it.",
                boss_lucia: "Alright, bottom line — let's decide.",
                mgr_reply: "Say the word, boss, and we open the Military Jet board.",
                next_beat: 3,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::MilitaryJet, _) => &[
            DialogueChoice {
                label: "ACCEPT: Open Military Jet Heist",
                boss_jason: "Do it. Open the Military Jet board and pull over.",
                boss_lucia: "We're stealing a fighter jet. Set it up and pull over!",
                mgr_reply: "Roger that, boss! Military Jet prep is open in High-Risk Ops. Pulling over.",
                next_beat: 3,
                action: DialogueAction::AcceptOp,
            },
            DialogueChoice {
                label: "MAYBE LATER: Drop me off (keep available)",
                boss_jason: "Not today. Keep the contact warm and pull over.",
                boss_lucia: "Let me think on it. Don't burn the contact — drop us off.",
                mgr_reply: "Understood, boss. Call Meet up with Managers whenever you're ready.",
                next_beat: 3,
                action: DialogueAction::DeferOp,
            },
        ],
    }
}

// -------------------------------------------------------------------------------------------------
// Owned Yacht & Military Jet World Runtimes (transient, never saved)
// -------------------------------------------------------------------------------------------------

pub(crate) struct YachtWorld {
    pub(crate) blip: Option<Blip>,
    pub(crate) yacht: Option<ScriptHandle>,
    pub(crate) yacht_model_label: String,
    pub(crate) yacht_spawned_ms: u64,
    pub(crate) yacht_settled: bool,
    pub(crate) deck_pos: Vec3,
    pub(crate) sea_heli: Option<ScriptHandle>,
    pub(crate) sea_heli_spawned_ms: u64,
    pub(crate) sea_heli_settled: bool,
    pub(crate) deck_props: Vec<(usize, ScriptHandle, Vec3)>, // (station_idx, obj_handle, world_pos)
    pub(crate) last_pickup_ms: [u64; 4],
    pub(crate) pending_teleport_ms: Option<u64>,
    pub(crate) player_frozen_for_tp: bool,
    pub(crate) startup_spawn_done: bool,
    pub(crate) was_dead: bool,
    pub(crate) last_respawn_tp_ms: u64,
}

impl Default for YachtWorld {
    fn default() -> Self {
        Self {
            blip: None,
            yacht: None,
            yacht_model_label: String::new(),
            yacht_spawned_ms: 0,
            yacht_settled: false,
            deck_pos: Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, 3.2),
            sea_heli: None,
            sea_heli_spawned_ms: 0,
            sea_heli_settled: false,
            deck_props: Vec::new(),
            last_pickup_ms: [0; 4],
            pending_teleport_ms: None,
            player_frozen_for_tp: false,
            startup_spawn_done: false,
            was_dead: false,
            last_respawn_tp_ms: 0,
        }
    }
}

#[derive(Default)]
pub(crate) struct LazerWorld {
    pub(crate) requested: bool,
    pub(crate) blip: Option<Blip>,
    pub(crate) vehicle: Option<ScriptHandle>,
    pub(crate) spawned_ms: u64,
    pub(crate) placed: bool,
    pub(crate) settled: bool,
    pub(crate) pending_travel_ms: Option<u64>,
}

// -------------------------------------------------------------------------------------------------
// Model Resolution Helpers
// -------------------------------------------------------------------------------------------------

fn find_model_by_names(g: &Game<'_>, names: &[&str]) -> Option<(Model, String)> {
    let all = g.vehicle_models();
    for want in names {
        if let Some(vm) = all
            .iter()
            .find(|vm| empire::catalog_matches(&vm.name, &vm.label(), want))
        {
            return Some((vm.model, vm.label()));
        }
    }
    // Fallback for military aircraft (e.g. P-996 LAZER) if filtered out by NOT_GANG_WORDS.
    for want in names {
        if let Some(vm) = all.iter().find(|vm| {
            let n = vm.name.to_ascii_lowercase();
            let l = vm.label().to_ascii_lowercase();
            let w = want.to_ascii_lowercase();
            n == w || l == w || l.ends_with(&format!(" {w}"))
        }) {
            return Some((vm.model, vm.label()));
        }
    }
    None
}

fn find_weapon_by_name(g: &Game<'_>, name: &str, fallback: &str) -> Option<viper::Weapon> {
    let list = g.weapons();
    list.iter()
        .find(|w| w.name.eq_ignore_ascii_case(name))
        .or_else(|| list.iter().find(|w| w.name.eq_ignore_ascii_case(fallback)))
        .map(|w| w.weapon)
}

fn rotate_local(center: Vec3, heading: f32, right: f32, forward: f32, dz: f32) -> Vec3 {
    // GTA heading 0 faces +Y (north), +heading rotates counter-clockwise:
    // forward = (-sin(h), cos(h)), right = (cos(h), sin(h)).
    let (s, c) = sin_cos(heading);
    Vec3::new(
        center.x + right * c - forward * s,
        center.y + right * s + forward * c,
        center.z + dz,
    )
}

fn sin_cos(rad: f32) -> (f32, f32) {
    // Pure no_std Taylor approximation (accurate to < 1e-4 on [-pi, pi]).
    let tau = core::f32::consts::TAU;
    let pi = core::f32::consts::PI;
    let mut x = rad % tau;
    if x > pi { x -= tau; }
    if x < -pi { x += tau; }
    let sin = if x.abs() > pi * 0.5 {
        let u = if x > 0.0 { pi - x } else { -pi - x };
        let u2 = u * u;
        u * (1.0 - u2 / 6.0 + u2 * u2 / 120.0 - u2 * u2 * u2 / 5040.0)
    } else {
        let x2 = x * x;
        x * (1.0 - x2 / 6.0 + x2 * x2 / 120.0 - x2 * x2 * x2 / 5040.0)
    };
    let mut y = x + pi * 0.5;
    if y > pi { y -= tau; }
    let cos = if y.abs() > pi * 0.5 {
        let u = if y > 0.0 { pi - y } else { -pi - y };
        let u2 = u * u;
        u * (1.0 - u2 / 6.0 + u2 * u2 / 120.0 - u2 * u2 * u2 / 5040.0)
    } else {
        let y2 = y * y;
        y * (1.0 - y2 / 6.0 + y2 * y2 / 120.0 - y2 * y2 * y2 / 5040.0)
    };
    (sin, cos)
}

// -------------------------------------------------------------------------------------------------
// Manager SUV Meetup & Cruising Briefing
// -------------------------------------------------------------------------------------------------

/// Starts a "Meet up with Managers" SUV pickup for `op`. Repeatable anytime!
pub(crate) fn start_manager_meeting(g: &Game<'_>, state: &core::cell::RefCell<ModState>, op: HighRiskOp) -> Result<()> {
    let me = g.player()?;
    let me_pos = me.position()?;
    let now = g.now_ms();
    let mut st = state.borrow_mut();

    let unlocked = match op {
        HighRiskOp::Yacht => is_yacht_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked),
        HighRiskOp::MilitaryJet => is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked),
    };
    if !unlocked {
        let msg = match op {
            HighRiskOp::Yacht => format!(
                "High-Risk Ops unlock at {} soldiers and {} successful ops (now {}/{} soldiers, {}/{} wins).",
                YACHT_MIN_SOLDIERS, YACHT_MIN_WINS, st.soldiers.len(), YACHT_MIN_SOLDIERS, st.successful_ops, YACHT_MIN_WINS
            ),
            HighRiskOp::MilitaryJet => format!(
                "Military Jet Heist unlocks at {} soldiers and {} successful ops (now {}/{} soldiers, {}/{} wins).",
                JET_MIN_SOLDIERS, JET_MIN_WINS, st.soldiers.len(), JET_MIN_SOLDIERS, st.successful_ops, JET_MIN_WINS
            ),
        };
        drop(st);
        return g.notify(&msg);
    }

    // Clean up any previous meeting SUV first.
    if let Some(old) = st.meeting.take() {
        cleanup_meeting(g, &old);
    }

    // Use the EXACT same Luxury SUV model as the gang's Garage (`GARAGE[2]`), never a Coast Guard SUV!
    let Some((model, label)) = empire::garage_model(g, &mut st, LUXURY_SUV_GARAGE_IDX)
        .or_else(|| find_model_by_names(g, MEETING_SUV_MODELS))
    else {
        drop(st);
        return g.notify("No gang Luxury SUV model found for the manager meetup.");
    };
    let _ = g.request_model(model);
    let driver_model = {
        let primary = Model::from_hash(empire::SPECIALIST_CHAUFFEUR.model_hash);
        if g.request_model(primary).is_ok() {
            primary
        } else {
            let fb = Model::from_hash(empire::SPECIALIST_CHAUFFEUR.fallback_model_hash);
            if g.request_model(fb).is_ok() { fb } else { Model::from_hash(gang_model_hash(now ^ 0xD123)) }
        }
    };
    let _ = g.request_model(driver_model);

    // Detect if Jason/Lucia's partner is active nearby so BOTH rear cabin seats stay free!
    let partner_near = partner_ped(g, st.partner_test).is_some_and(|p| {
        is_ped_living(&p) && p.position().is_ok_and(|q| q.distance(me_pos) <= 50.0)
    });
    let mgr_count = meeting_manager_count(partner_near);
    let mut manager_models = Vec::with_capacity(mgr_count);
    for idx in 0..mgr_count {
        let mm = Model::from_hash(gang_model_hash(now ^ ((idx as u64 + 1).wrapping_mul(0x9E37_79B9))));
        let _ = g.request_model(mm);
        manager_models.push(mm);
    }

    st.meeting = Some(MeetingRuntime {
        op,
        stage: MeetingStage::Loading,
        model,
        driver_model,
        manager_models,
        vehicle: None,
        driver: None,
        managers: Vec::new(),
        manager_target_count: mgr_count,
        blip: None,
        dest: me_pos,
        started_ms: now,
        stage_ms: now,
        last_order_ms: 0,
        beat: 0,
        beat_introduced: false,
        brief_line_idx: 0,
        next_brief_line_ms: 0,
        partner_waited_ms: 0,
        wrong_way: empire::WrongWayWatch::default(),
    });
    let crew_total = mgr_count + 1;
    st.push_log(format!("[HIGH-RISK] Called Manager Luxury SUV ({label}, {crew_total} crew) for {}", op.label()));
    drop(st);

    let partner_note = if partner_near { " (leaving both backseats for you & your partner)" } else { " (rear-right seat open for you)" };
    let msg = format!(
        "Your managers are pulling up in your Luxury SUV ({label}){partner_note} to discuss {}.",
        op.label()
    );
    let _ = g.subtitle(&msg, 6000);
    g.notify(&msg)
}

pub(crate) fn cleanup_meeting(g: &Game<'_>, m: &MeetingRuntime) {
    if let Some(b) = m.blip {
        let _ = g.remove_blip(b);
    }
    let boss_veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    for (_, h) in &m.managers {
        if let Some(p) = g.ped_from_handle(*h) {
            let _ = p.delete();
        }
    }
    if let Some(dh) = m.driver {
        if let Some(p) = g.ped_from_handle(dh) {
            let _ = p.delete();
        }
    }
    if let Some(vh) = m.vehicle {
        if let Some(v) = g.vehicle_from_handle(vh) {
            if Some(v.address()) != boss_veh {
                let _ = v.delete();
            }
        }
    }
}

/// Applies the player's interactive dialogue choice during the Manager SUV cruise.
pub(crate) fn choose_briefing_option(g: &Game<'_>, state: &core::cell::RefCell<ModState>, choice_idx: usize) -> Result<bool> {
    let mut st = state.borrow_mut();
    let (op, beat, speaker_mgr) = match st.meeting.as_ref() {
        Some(m) => (m.op, m.beat, m.managers.get(m.beat as usize % m.managers.len().max(1)).cloned()),
        None => return Ok(false),
    };
    let choices = briefing_choices(op, beat);
    let Some(ch) = choices.get(choice_idx) else {
        return Ok(false);
    };
    let speech_on = st.speech;
    let mut talk = core::mem::take(&mut st.talk);

    // 1. Jason or Lucia speaks their chosen line!
    let boss_line = match boss::who(g) {
        Some(Who::Lucia) => ch.boss_lucia,
        _ => ch.boss_jason,
    };
    if let Ok(me) = g.player() {
        let speaker = boss::who(g).map_or("Boss", Who::name);
        talk::say(g, &mut talk, speech_on, &me, speaker, boss_line, Priority::High, Mode::Auto);
    }

    // 2. Manager replies!
    if let Some((name, h)) = speaker_mgr {
        if let Some(mp) = g.ped_from_handle(h) {
            talk::say(g, &mut talk, speech_on, &mp, &name, ch.mgr_reply, Priority::High, Mode::Auto);
        } else {
            let _ = g.subtitle(&format!("{name}: {}", ch.mgr_reply), 6000);
        }
    } else {
        let _ = g.subtitle(ch.mgr_reply, 6000);
    }
    st.talk = talk;

    let now = g.now_ms();
    let mut accepted = false;
    match ch.action {
        DialogueAction::Continue => {
            if let Some(m) = st.meeting.as_mut() {
                m.beat = ch.next_beat;
                m.beat_introduced = false;
                m.stage_ms = now;
            }
        }
        DialogueAction::AcceptOp => {
            match op {
                HighRiskOp::Yacht => st.heist.yacht_accepted = true,
                HighRiskOp::MilitaryJet => st.heist.jet_accepted = true,
            }
            st.push_log(format!("[HIGH-RISK] Accepted {}! Prep board open.", op.label()));
            if let Some(m) = st.meeting.as_mut() {
                m.stage = MeetingStage::PullingOver;
                m.stage_ms = now;
            }
            save_store(g, &st);
            accepted = true;
        }
        DialogueAction::DeferOp => {
            st.push_log(format!("[HIGH-RISK] Deferred {} (can meet managers anytime).", op.label()));
            if let Some(m) = st.meeting.as_mut() {
                m.stage = MeetingStage::PullingOver;
                m.stage_ms = now;
            }
        }
    }
    drop(st);
    if accepted {
        let _ = g.notify(&format!("{} unlocked in High-Risk Ops! Complete the 3 preps to launch.", op.label()));
    } else if ch.action == DialogueAction::DeferOp {
        let _ = g.notify("No problem - Meet up with Managers stays available anytime.");
    }
    Ok(true)
}

/// 1 Hz tick advancing the Manager SUV pickup, auto-cruise (no waypoint needed!), and briefing bubbles.
pub(crate) fn tick_meeting(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let Some(mut m) = st.meeting.take() else { return };
    let mut keep = true;

    match m.stage {
        MeetingStage::Loading => {
            if g.is_model_loaded(m.model).unwrap_or(false) || now.saturating_sub(m.started_ms) > 4_000 {
                let (spot, heading) = empire::car_start(g, me_pos, now ^ 0x5576);
                match g.spawn_vehicle(m.model, spot, heading) {
                    Ok(v) => {
                        // Never touch vehicle properties/engine/ground on the spawn frame — wait for finalize!
                        if let Ok(vh) = v.handle() {
                            m.vehicle = Some(vh);
                        }
                        if let Ok(b) = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &v) {
                            let _ = g.set_blip_style(b, BlipType::GREEN, true);
                            let _ = g.set_blip_name(b, "Managers' SUV");
                            m.blip = Some(b);
                        }
                        // Keep ped models requested so they are streamed by Seating!
                        let _ = g.request_model(m.driver_model);
                        for &mm in &m.manager_models {
                            let _ = g.request_model(mm);
                        }
                        m.dest = spot;
                        m.stage = MeetingStage::Seating;
                        m.stage_ms = now;
                        viper::log!(
                            "crime-syndicate: manager SUV spawned at ({:.0},{:.0},{:.1}) heading {:.0}",
                            spot.x, spot.y, spot.z, heading.to_degrees()
                        );
                    }
                    Err(e) => {
                        viper::log!("crime-syndicate: manager SUV spawn failed: {e:?}");
                        if now.saturating_sub(m.started_ms) > 10_000 {
                            keep = false;
                        }
                    }
                }
            }
        }
        MeetingStage::Seating => {
            let peds_ready = g.is_model_loaded(m.driver_model).unwrap_or(false)
                && m.manager_models.iter().all(|&mm| g.is_model_loaded(mm).unwrap_or(false));
            let waited = now.saturating_sub(m.stage_ms);
            if waited >= 1_800 && (peds_ready || waited >= 5_000) {
                if let Some(v) = m.vehicle.and_then(|h| g.vehicle_from_handle(h)) {
                    let vp = v.position().unwrap_or(m.dest);
                    let vh_deg = v.heading().unwrap_or(0.0);
                    let _ = natives::on_ground_properly(g, &v);
                    secure_vehicle(g, &v, "manager-suv");
                    if st.garage_tuned {
                        tune(&v, "Manager SUV");
                    }
                    let _ = paint(st, &v);
                    let _ = v.set_engine_on(true, true, false);

                    // Spawn driver + managers using the exact requested models (fallback to driver_model).
                    if m.driver.is_none() {
                        if let Ok(drv) = g.spawn_ped(m.driver_model, vp + Vec3::new(2.0, 0.0, 0.0), vh_deg) {
                            empire::make_friendly(g, &drv);
                            natives::keep_calm(g, &drv);
                            natives::good_driver(g, &drv);
                            m.driver = drv.handle().ok();
                        }
                    }
                    if m.managers.is_empty() {
                        let male_fallbacks = ["Vance", "Delgado", "Mercer"];
                        let female_fallbacks = ["Elena", "Camila", "Valentina"];
                        for idx in 0..m.manager_target_count {
                            let mm = m.manager_models.get(idx).copied().unwrap_or(m.driver_model);
                            let spawned = g
                                .spawn_ped(mm, vp + Vec3::new(-2.0, idx as f32, 0.0), vh_deg)
                                .or_else(|_| g.spawn_ped(m.driver_model, vp + Vec3::new(-2.0, idx as f32, 0.0), vh_deg));
                            if let Ok(mp) = spawned {
                                let female = crate::ped_is_female(&mp);
                                let mgr_name = st
                                    .managers
                                    .get(idx)
                                    .map(|x| x.codename.clone())
                                    .unwrap_or_else(|| {
                                        let pool = if female { female_fallbacks } else { male_fallbacks };
                                        String::from(pool[idx % pool.len()])
                                    });
                                empire::make_friendly(g, &mp);
                                natives::keep_calm(g, &mp);
                                if let Ok(h) = mp.handle() {
                                    m.managers.push((mgr_name, h));
                                }
                            }
                        }
                    }
                    if let Some(drv) = m.driver.and_then(|h| g.ped_from_handle(h)) {
                        let _ = drv.put_in_vehicle(&v, Seat::Driver);
                    }
                    // Strictly cabin-only seats (0 = front passenger, 1 = rear-left when solo);
                    // NEVER use exterior seats (>= 3), and ALWAYS keep Seat::Passenger(2) (rear-right)
                    // open inside the cabin for Jason/Lucia (and Seat::Passenger(1) when partner is nearby)!
                    let cabin_seats = empire::rideable_seats(&v).min(3);
                    let partner_reserved = m.manager_target_count <= 1;
                    let seat_order = meeting_manager_seats(partner_reserved);
                    let mut seated_mgrs = 0usize;
                    for (slot_i, (_, mh)) in m.managers.iter().enumerate() {
                        if let Some(mp) = g.ped_from_handle(*mh) {
                            if let Some(&si) = seat_order.get(slot_i) {
                                if (si as u32) < cabin_seats && v.is_seat_free(Seat::Passenger(si)).unwrap_or(false) {
                                    if mp.put_in_vehicle(&v, Seat::Passenger(si)).is_ok() {
                                        seated_mgrs += 1;
                                    }
                                }
                            }
                        }
                    }
                    viper::log!(
                        "crime-syndicate: manager Luxury SUV seated {}/{} cabin managers in {:?} (cabin_seats={})",
                        seated_mgrs, m.managers.len(), seat_order, cabin_seats
                    );
                    if let Some(drv) = m.driver.and_then(|h| g.ped_from_handle(h)) {
                        let dest = natives::road_node_near(g, me_pos).map_or(me_pos, |(p, _)| p);
                        m.dest = me_pos;
                        let _ = natives::drive_on_roads_flags(g, &drv, &v, dest, 17.0, 8.0, natives::ROAD_DRIVING_PICKUP);
                        m.last_order_ms = now;
                        m.wrong_way.reset();
                    }
                    m.stage = MeetingStage::Approaching;
                    m.stage_ms = now;
                } else {
                    keep = false;
                }
            }
        }
        MeetingStage::Approaching => {
            let Some(v) = m.vehicle.and_then(|h| g.vehicle_from_handle(h)) else {
                cleanup_meeting(g, &m);
                return;
            };
            let vp = v.position().unwrap_or(me_pos);
            let boss_in = me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == v.address());
            let live = empire::live_pickup_decision(vp, m.dest, me_pos);
            if boss_in {
                m.stage = MeetingStage::Cruising;
                m.stage_ms = now;
                m.last_order_ms = 0;
            } else if live == empire::LivePickupAction::StopHere || now.saturating_sub(m.stage_ms) > 45_000 {
                if let Some(drv) = m.driver.and_then(|h| g.ped_from_handle(h)) {
                    let _ = natives::clear_tasks_in_seat(g, &drv);
                }
                if let Ok(vel) = v.velocity() {
                    if let Some(next) = empire::damp_braking_velocity(vel) {
                        let _ = v.set_velocity(next);
                    }
                }
                let on = st.speech;
                let mut talk = core::mem::take(&mut st.talk);
                talk::say_pulled_up(g, &mut talk, on, m.driver, m.started_ms);
                st.talk = talk;
                m.stage = MeetingStage::WaitingForBoss;
                m.stage_ms = now;
                crate::cs_notify_or_defer(g, st, "Your managers pulled up in the Luxury SUV. Climb in the back for the briefing.");
            } else {
                // v0.5.2/v0.5.6: continuous live player targeting + wrong-way watchdog!
                if let Some(drv) = m.driver.and_then(|h| g.ped_from_handle(h)) {
                    match m.wrong_way.step(vp, me_pos, now) {
                        empire::WrongWayAction::DirectOverride => {
                            viper::log!(
                                "crime-syndicate: manager SUV wrong-way/stall override at {:.0} m -> direct drive to player",
                                vp.distance(me_pos)
                            );
                            m.dest = me_pos;
                            m.last_order_ms = now;
                            let _ = drv.drive_to(&v, me_pos, 16.0, DrivingStyle(natives::ROAD_DRIVING_DIRECT), 6.0);
                        }
                        empire::WrongWayAction::RepositionAhead => {
                            let seat_order = meeting_manager_seats(m.manager_target_count <= 1);
                            let extra: Vec<(Seat, ScriptHandle)> = m
                                .managers
                                .iter()
                                .enumerate()
                                .filter_map(|(i, (_, h))| seat_order.get(i).map(|&si| (Seat::Passenger(si), *h)))
                                .collect();
                            if let Some(at) = empire::reposition_pickup_ahead(g, &v, &drv, &extra, me_pos, m.started_ms ^ now) {
                                viper::log!(
                                    "crime-syndicate: manager SUV drove away -> repositioned {:.0} m ahead facing player",
                                    at.distance(me_pos)
                                );
                                m.dest = me_pos;
                                m.last_order_ms = now;
                            }
                        }
                        empire::WrongWayAction::Ok => {
                            if (live == empire::LivePickupAction::Retarget && now.saturating_sub(m.last_order_ms) >= 1_500)
                                || now.saturating_sub(m.last_order_ms) >= 3_000
                            {
                                let dest = natives::road_node_near(g, me_pos)
                                    .map(|(p, _)| p)
                                    .filter(|p| p.distance(me_pos) <= 22.0 && (p.z - me_pos.z).abs() <= 4.0)
                                    .unwrap_or(me_pos);
                                m.dest = me_pos;
                                let _ = natives::drive_on_roads_flags(
                                    g,
                                    &drv,
                                    &v,
                                    dest,
                                    17.0,
                                    6.0,
                                    natives::ROAD_DRIVING_PICKUP,
                                );
                                m.last_order_ms = now;
                            }
                        }
                    }
                }
            }
        }
        MeetingStage::WaitingForBoss => {
            let Some(v) = m.vehicle.and_then(|h| g.vehicle_from_handle(h)) else {
                cleanup_meeting(g, &m);
                return;
            };
            let vp = v.position().unwrap_or(me_pos);
            let boss_in = me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == v.address());
            if boss_in {
                // Seat nearby partner cleanly in the backseat before cruising!
                let partner_out = partner_ped(g, st.partner_test).filter(|p| {
                    is_ped_living(p)
                        && p.vehicle().ok().flatten().is_none()
                        && p.position().is_ok_and(|q| q.distance(vp) <= PARTNER_BOARD_M)
                });
                if let Some(partner) = partner_out {
                    if m.partner_waited_ms == 0 {
                        m.partner_waited_ms = now;
                        for si in [2u8, 1, 0] {
                            if v.is_seat_free(Seat::Passenger(si)).unwrap_or(false) {
                                let _ = partner.enter_vehicle(&v, Seat::Passenger(si), viper::Gait::Run, None);
                                break;
                            }
                        }
                    } else if now.saturating_sub(m.partner_waited_ms) >= 5_000 {
                        for si in [2u8, 1, 0] {
                            if v.is_seat_free(Seat::Passenger(si)).unwrap_or(false) {
                                let _ = partner.put_in_vehicle(&v, Seat::Passenger(si));
                                break;
                            }
                        }
                        m.stage = MeetingStage::Cruising;
                        m.stage_ms = now;
                        m.last_order_ms = 0;
                    }
                } else {
                    m.stage = MeetingStage::Cruising;
                    m.stage_ms = now;
                    m.last_order_ms = 0;
                }
            } else if vp.distance(me_pos) > 200.0 || now.saturating_sub(m.stage_ms) > 180_000 {
                keep = false;
            }
        }
        MeetingStage::Cruising => {
            let Some(v) = m.vehicle.and_then(|h| g.vehicle_from_handle(h)) else {
                cleanup_meeting(g, &m);
                return;
            };
            let boss_in = me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == v.address());
            if boss_in {
                st.ride_stop_offer = Some(("Manager SUV", now + 1_500));
            }
            if !boss_in {
                // Boss stepped out early: keep meeting repeatable anytime!
                keep = false;
            } else {
                // Auto-cruise smoothly with NO waypoint required!
                if m.last_order_ms == 0 || (now.saturating_sub(m.last_order_ms) >= 8_000 && v.speed().unwrap_or(0.0) < 1.5) {
                    if let Some(drv) = m.driver.and_then(|h| g.ped_from_handle(h)) {
                        let _ = v.set_engine_on(true, true, false);
                        let _ = drv.cruise(&v, 15.0, DrivingStyle::NORMAL);
                        m.last_order_ms = now;
                    }
                }
                // v0.5.6 / v0.5.7: play the FULL multi-line heist briefing automatically via the
                // coordinated multi-chunk speech sequencer so long lines split into sequential
                // bubbles and Manager #2 NEVER talks over or gets ahead of Manager #1!
                let lines = full_briefing_lines(m.op);
                if m.brief_line_idx < lines.len() && !talk::is_speaking(&st.talk, now) && now >= m.next_brief_line_ms {
                    let line = lines[m.brief_line_idx];
                    let speech_on = st.speech;
                    let mut talk = core::mem::take(&mut st.talk);
                    let speaker = m.managers.get(m.brief_line_idx % m.managers.len().max(1)).cloned();
                    if let Some((name, h)) = speaker {
                        if let Some(mp) = g.ped_from_handle(h) {
                            talk::say_coordinated(g, &mut talk, speech_on, &mp, &name, line, Priority::High, Mode::Auto, true);
                        } else {
                            let _ = g.subtitle(&format!("{name}: {line}"), 5800);
                        }
                    } else {
                        let _ = g.subtitle(line, 5800);
                    }
                    st.talk = talk;
                    viper::log!(
                        "crime-syndicate: manager SUV briefing line {}/{}: {}",
                        m.brief_line_idx + 1,
                        lines.len(),
                        line
                    );
                    if m.brief_line_idx == 0 {
                        crate::cs_hint_notify(
                            g,
                            st,
                            crate::HINT_MEETING,
                            "Briefing started! Listen in — then open your phone (SYNDICATE OS -> Heists) to give the order.",
                        );
                    }
                    m.brief_line_idx += 1;
                    m.next_brief_line_ms = now + 800;
                    m.beat_introduced = true;
                } else if !m.beat_introduced && !talk::is_speaking(&st.talk, now) {
                    // After player selects an interactive reply beat, speak that beat's intro too.
                    m.beat_introduced = true;
                    let line = briefing_intro(m.op, m.beat);
                    let speech_on = st.speech;
                    let mut talk = core::mem::take(&mut st.talk);
                    let speaker = m.managers.get(m.beat as usize % m.managers.len().max(1)).cloned();
                    if let Some((name, h)) = speaker {
                        if let Some(mp) = g.ped_from_handle(h) {
                            talk::say_coordinated(g, &mut talk, speech_on, &mp, &name, line, Priority::High, Mode::Auto, true);
                        } else {
                            let _ = g.subtitle(&format!("{name}: {line}"), 6000);
                        }
                    } else {
                        let _ = g.subtitle(line, 6000);
                    }
                    st.talk = talk;
                }
            }
        }
        MeetingStage::PullingOver => {
            let Some(v) = m.vehicle.and_then(|h| g.vehicle_from_handle(h)) else {
                cleanup_meeting(g, &m);
                return;
            };
            if let Some(drv) = m.driver.and_then(|h| g.ped_from_handle(h)) {
                let _ = natives::clear_tasks_in_seat(g, &drv);
            }
            let spd = v.speed().unwrap_or(0.0);
            if spd > 1.0 {
                let vel = v.velocity().unwrap_or(Vec3::new(0.0, 0.0, 0.0));
                let _ = v.set_velocity(Vec3::new(vel.x * 0.5, vel.y * 0.5, vel.z));
            }
            let boss_in = me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == v.address());
            if !boss_in && now.saturating_sub(m.stage_ms) > 4_000 {
                keep = false;
            } else if now.saturating_sub(m.stage_ms) > 35_000 {
                keep = false;
            }
        }
    }

    if keep {
        st.meeting = Some(m);
    } else {
        cleanup_meeting(g, &m);
    }
}

// -------------------------------------------------------------------------------------------------
// High-Risk Ops Prep Actions, Execution & Completion
// -------------------------------------------------------------------------------------------------

pub(crate) fn buy_yacht_approach(g: &Game<'_>, state: &core::cell::RefCell<ModState>, want: YachtApproach) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.heist.yacht_owned {
        drop(st);
        return g.notify("You already own the Luxury Yacht!");
    }
    if !st.heist.yacht_accepted {
        drop(st);
        return g.notify("Meet up with your managers first (Managers -> Meet up with Managers).");
    }
    let cost = match (st.heist.yacht_approach, want) {
        (cur, w) if cur == w => {
            drop(st);
            return g.notify("That approach vehicle is already staged.");
        }
        (YachtApproach::Speedboat, YachtApproach::SeaHeli) => COST_APPROACH_SEA_HELI - COST_APPROACH_SPEEDBOAT,
        (YachtApproach::SeaHeli, YachtApproach::Speedboat) => 0,
        (_, YachtApproach::Speedboat) => COST_APPROACH_SPEEDBOAT,
        (_, YachtApproach::SeaHeli) => COST_APPROACH_SEA_HELI,
        (_, YachtApproach::None) => return Ok(()),
    };
    if cost > 0 {
        if let Err(msg) = empire::spend(g, &mut st, cost) {
            drop(st);
            return g.notify(&msg);
        }
    }
    st.heist.yacht_approach = want;
    st.push_log(format!("[YACHT PREP] Approach staged: {} ({})", want.label(), fmt_money(cost as u64)));
    save_store(g, &st);
    drop(st);
    g.notify(&format!("Yacht Prep 1/3 complete: {} staged.", want.label()))
}

pub(crate) fn train_elite_squad(g: &Game<'_>, state: &core::cell::RefCell<ModState>, op: HighRiskOp) -> Result<()> {
    let mut st = state.borrow_mut();
    let (accepted, min_crew, prep_kind) = match op {
        HighRiskOp::Yacht => (st.heist.yacht_accepted, YACHT_CREW_REQUIRED, PrepKind::YachtElite),
        HighRiskOp::MilitaryJet => (st.heist.jet_accepted, JET_CREW_REQUIRED, PrepKind::JetElite),
    };
    if !accepted {
        drop(st);
        return crate::cs_notify(g, "Meet up with your managers first to green-light this op.");
    }
    let now_min = st.clock.minutes;
    if let Some(p) = st.heist.prep_in_progress(prep_kind) {
        let left = fmt_game_span(p.complete_at_min.saturating_sub(now_min));
        drop(st);
        return crate::cs_notify(g, &format!("{} already in progress ({left} left).", prep_kind.label()));
    }
    let existing = count_specialty_elites(&st.soldiers, op);
    let quote = elite_training_quote(op, existing);
    if quote.need_train == 0 {
        match op {
            HighRiskOp::Yacht => st.heist.yacht_elite_trained = true,
            HighRiskOp::MilitaryJet => st.heist.jet_elite_trained = true,
        }
        save_store(g, &st);
        drop(st);
        return crate::cs_notify(
            g,
            &format!(
                "All {} {} Elite specialists are already trained and ready ($0 retraining)!",
                quote.target,
                op.specialty_label()
            ),
        );
    }
    if st.soldiers.len() < min_crew {
        let have = st.soldiers.len();
        drop(st);
        return crate::cs_notify(
            g,
            &format!("Need at least {min_crew} soldiers in your crew to train an Elite Unit (have {have})."),
        );
    }
    let bit = op.elite_bit();
    let mut candidates: Vec<usize> = st
        .soldiers
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.status, SoldierStatus::Available) && (s.elite_ops & bit) == 0)
        .map(|(i, _)| i)
        .collect();
    if candidates.len() < quote.need_train {
        let have = candidates.len();
        drop(st);
        return crate::cs_notify(
            g,
            &format!(
                "Need {} Available untrained soldier(s) for {} training (have {have}; {} surviving Elite(s) already trained).",
                quote.need_train,
                op.specialty_label(),
                quote.existing
            ),
        );
    }
    if let Err(msg) = empire::spend(g, &mut st, quote.cost) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    // Pick the strongest available untrained soldiers to drill into specialty Elites.
    candidates.sort_by(|&a, &b| st.soldiers[b].combat.cmp(&st.soldiers[a].combat));
    let complete_at = now_min + quote.duration_min;
    let mut trainee_ids = Vec::with_capacity(quote.need_train);
    for i in candidates.into_iter().take(quote.need_train) {
        st.soldiers[i].status = SoldierStatus::OnMission { return_at_min: complete_at };
        trainee_ids.push(st.soldiers[i].id);
    }
    st.heist.active_preps.push(ActivePrep {
        kind: prep_kind,
        started_min: now_min,
        complete_at_min: complete_at,
        trainee_ids,
    });
    let mentor_tag = if quote.mentored {
        format!(" (mentored by {} surviving Elite(s) — faster & cheaper!)", quote.existing)
    } else {
        String::new()
    };
    let span = fmt_game_span(quote.duration_min);
    st.push_log(format!(
        "[HIGH-RISK] Drilling {} soldier(s) for {} ({}, ~{}){mentor_tag}",
        quote.need_train,
        op.specialty_label(),
        fmt_money(quote.cost as u64),
        span
    ));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        &format!(
            "{} started! {} soldier(s) drilling (~{}, {}){mentor_tag}",
            prep_kind.label(),
            quote.need_train,
            span,
            fmt_money(quote.cost as u64)
        ),
    )
}

pub(crate) fn buy_prep_step(g: &Game<'_>, state: &core::cell::RefCell<ModState>, op: HighRiskOp, step: u8) -> Result<()> {
    let mut st = state.borrow_mut();
    let (accepted, done, cost, dur_min, prep_kind) = match (op, step) {
        (HighRiskOp::Yacht, 3) => (st.heist.yacht_accepted, st.heist.yacht_patrol_bribed, COST_YACHT_BRIBE, PREP_YACHT_BRIBE_MIN, PrepKind::YachtBribe),
        (HighRiskOp::MilitaryJet, 1) => (st.heist.jet_accepted, st.heist.jet_inside_man, COST_JET_INSIDE_MAN, PREP_JET_INSIDE_MAN_MIN, PrepKind::JetInsideMan),
        (HighRiskOp::MilitaryJet, 3) => (st.heist.jet_accepted, st.heist.jet_radar_jammed, COST_JET_RADAR_JAM, PREP_JET_RADAR_JAM_MIN, PrepKind::JetRadarJam),
        _ => return Ok(()),
    };
    let title = prep_kind.label();
    if !accepted {
        drop(st);
        return crate::cs_notify(g, "Meet up with your managers first to green-light this op.");
    }
    if done {
        drop(st);
        return crate::cs_notify(g, &format!("{title} is already complete."));
    }
    let now_min = st.clock.minutes;
    if let Some(p) = st.heist.prep_in_progress(prep_kind) {
        let left = fmt_game_span(p.complete_at_min.saturating_sub(now_min));
        drop(st);
        return crate::cs_notify(g, &format!("{title} already underway ({left} left)."));
    }
    if let Err(msg) = empire::spend(g, &mut st, cost) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.heist.active_preps.push(ActivePrep {
        kind: prep_kind,
        started_min: now_min,
        complete_at_min: now_min + dur_min,
        trainee_ids: Vec::new(),
    });
    let span = fmt_game_span(dur_min);
    st.push_log(format!("[HIGH-RISK] Started {title} ({}, ~{span})", fmt_money(cost as u64)));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, &format!("{title} underway (~{span}, {}).", fmt_money(cost as u64)))
}

/// v0.5.9: Debug helper (called by Finish Jobs Now) completing all in-progress multi-day preps!
pub(crate) fn complete_all_preps_now(st: &mut ModState) -> usize {
    let now_min = st.clock.minutes;
    let mut n = 0usize;
    for p in &mut st.heist.active_preps {
        p.complete_at_min = now_min;
        n += 1;
    }
    n
}

pub(crate) fn launch_high_risk_op(g: &Game<'_>, state: &core::cell::RefCell<ModState>, op: HighRiskOp) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.heist.active_op.is_some() {
        drop(st);
        return g.notify("A High-Risk Op is already underway!");
    }
    let (ready, need_crew, dur_min) = match op {
        HighRiskOp::Yacht => (st.heist.yacht_ready_to_launch(), YACHT_CREW_REQUIRED, YACHT_DURATION_MIN),
        HighRiskOp::MilitaryJet => (st.heist.jet_ready_to_launch(), JET_CREW_REQUIRED, JET_DURATION_MIN),
    };
    if !ready {
        drop(st);
        return g.notify("Finish the Manager Briefing and all 3 prep steps before launching.");
    }
    // Pick best available soldiers (specialty-trained Elites for this op FIRST, then Elites, then combat).
    let op_bit = op.elite_bit();
    let mut avail: Vec<usize> = st
        .soldiers
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.status, SoldierStatus::Available))
        .map(|(i, _)| i)
        .collect();
    if avail.len() < need_crew {
        let have = avail.len();
        drop(st);
        return crate::cs_notify(g, &format!("Need {need_crew} Available soldiers to launch {} (have {have}).", op.label()));
    }
    avail.sort_by(|&a, &b| {
        let sa = (st.soldiers[a].elite_ops & op_bit) != 0;
        let sb = (st.soldiers[b].elite_ops & op_bit) != 0;
        sb.cmp(&sa)
            .then_with(|| st.soldiers[b].elite.cmp(&st.soldiers[a].elite))
            .then_with(|| st.soldiers[b].combat.cmp(&st.soldiers[a].combat))
    });
    let chosen: Vec<usize> = avail.into_iter().take(need_crew).collect();
    let now_min = st.clock.minutes;
    let complete_at = now_min + dur_min;
    let mut ids = Vec::with_capacity(need_crew);
    for i in chosen {
        st.soldiers[i].status = SoldierStatus::OnMission { return_at_min: complete_at };
        ids.push(st.soldiers[i].id);
    }
    let odds = match op {
        HighRiskOp::Yacht => yacht_odds(&st.heist, &st.upgrades, st.morale),
        HighRiskOp::MilitaryJet => jet_odds(&st.heist, &st.upgrades, st.morale),
    };
    st.heist.active_op = Some(ActiveHighRiskOp {
        op,
        soldier_ids: ids,
        started_min: now_min,
        complete_at_min: complete_at,
    });
    st.push_log(format!(
        "[HIGH-RISK] Launched {} ({need_crew} crew, {odds}% odds, ~{})",
        op.label(),
        fmt_game_span(dur_min)
    ));
    save_store(g, &st);
    drop(st);
    g.notify(&format!(
        "{} launched! {need_crew} soldiers committed ({odds}% odds, ~{}). Expect heavy resistance.",
        op.label(),
        fmt_game_span(dur_min)
    ))
}

/// Checks unlock notifications and finishes any completed High-Risk Op (called from `on_tick`).
pub(crate) fn tick_high_risk_ops(g: &Game<'_>, state: &core::cell::RefCell<ModState>, now: u64) {
    let mut notify_lines: Vec<String> = Vec::new();
    {
        let mut st = state.borrow_mut();
        // 1. One-time unlock notifications when thresholds are first reached.
        if !st.heist.yacht_unlock_notified && is_yacht_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked) {
            st.heist.yacht_unlock_notified = true;
            st.push_log(String::from("[HIGH-RISK] Managers want to discuss The Yacht Job!"));
            save_store(g, &st);
            notify_lines.push(String::from(
                "Your managers want to discuss a major high-risk op (Luxury Yacht). Open Operations Managers -> Meet up with Managers!",
            ));
        }
        if !st.heist.jet_unlock_notified && is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked) {
            st.heist.jet_unlock_notified = true;
            st.push_log(String::from("[HIGH-RISK] Managers want to discuss the Military Jet Heist!"));
            save_store(g, &st);
            notify_lines.push(String::from(
                "Your managers have a massive target: stealing a Military Jet! Open Operations Managers -> Meet up with Managers!",
            ));
        }

        // 1b. v0.5.9: Complete any finished multi-day heist preps (Elite training, bribes, intel).
        let now_min = st.clock.minutes;
        let mut done_preps: Vec<ActivePrep> = Vec::new();
        let mut remain_preps: Vec<ActivePrep> = Vec::new();
        for p in core::mem::take(&mut st.heist.active_preps) {
            if now_min >= p.complete_at_min {
                done_preps.push(p);
            } else {
                remain_preps.push(p);
            }
        }
        st.heist.active_preps = remain_preps;
        for p in done_preps {
            match p.kind {
                PrepKind::YachtElite | PrepKind::JetElite => {
                    let op = if p.kind == PrepKind::YachtElite { HighRiskOp::Yacht } else { HighRiskOp::MilitaryJet };
                    let bit = op.elite_bit();
                    let mut graduated = 0usize;
                    for s in &mut st.soldiers {
                        if p.trainee_ids.contains(&s.id) {
                            s.elite = true;
                            s.elite_ops |= bit;
                            s.combat = s.combat.saturating_add(2).min(10);
                            s.stealth = s.stealth.saturating_add(1).min(10);
                            if matches!(s.status, SoldierStatus::OnMission { .. }) {
                                s.status = SoldierStatus::Available;
                            }
                            graduated += 1;
                        }
                    }
                    let total_spec = count_specialty_elites(&st.soldiers, op);
                    if total_spec >= HEIST_ELITE_TEAM_SIZE {
                        match op {
                            HighRiskOp::Yacht => st.heist.yacht_elite_trained = true,
                            HighRiskOp::MilitaryJet => st.heist.jet_elite_trained = true,
                        }
                    }
                    st.push_log(format!(
                        "[HIGH-RISK] {} complete: {graduated} soldier(s) graduated ({total_spec}/{} {} Elites ready)",
                        p.kind.label(),
                        HEIST_ELITE_TEAM_SIZE,
                        op.specialty_label()
                    ));
                    notify_lines.push(format!(
                        "{} complete! {graduated} soldier(s) are now permanent {} Elite Soldiers ({total_spec}/{}).",
                        p.kind.label(),
                        op.specialty_label(),
                        HEIST_ELITE_TEAM_SIZE
                    ));
                }
                PrepKind::YachtBribe => {
                    st.heist.yacht_patrol_bribed = true;
                    st.push_log(format!("[HIGH-RISK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} complete! Ready for The Yacht Job.", p.kind.label()));
                }
                PrepKind::JetInsideMan => {
                    st.heist.jet_inside_man = true;
                    st.push_log(format!("[HIGH-RISK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} complete!", p.kind.label()));
                }
                PrepKind::JetRadarJam => {
                    st.heist.jet_radar_jammed = true;
                    st.push_log(format!("[HIGH-RISK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} complete!", p.kind.label()));
                }
            }
            save_store(g, &st);
        }

        // 2. Check active High-Risk Op completion.
        let ready = st.heist.active_op.as_ref().is_some_and(|a| now_min >= a.complete_at_min);
        if ready {
            if let Some(act) = st.heist.active_op.take() {
                let squad: Vec<Soldier> = st
                    .soldiers
                    .iter()
                    .filter(|s| act.soldier_ids.contains(&s.id))
                    .cloned()
                    .collect();
                let squad_refs: Vec<&Soldier> = squad.iter().collect();
                let odds = match act.op {
                    HighRiskOp::Yacht => yacht_odds(&st.heist, &st.upgrades, st.morale),
                    HighRiskOp::MilitaryJet => jet_odds(&st.heist, &st.upgrades, st.morale),
                };
                let seed = now ^ (st.total_ops as u64).wrapping_mul(0x517C_C1B7) ^ act.started_min;
                let res = resolve_high_risk(act.op, odds, &squad_refs, st.upgrades.armory, st.fund_on, seed);
                st.total_ops = st.total_ops.saturating_add(1);
                favours::add_morale(&mut st, res.morale_delta);

                // Apply casualties (KIA + jailed) and free survivors.
                let mut kia_names: Vec<String> = Vec::new();
                for s in &squad {
                    if res.kia_ids.contains(&s.id) {
                        kia_names.push(s.codename.clone());
                        favours::mourn(&mut st, &s.codename, s.elite, s.missions_done);
                    }
                }
                st.soldiers.retain(|s| !res.kia_ids.contains(&s.id));
                for s in &mut st.soldiers {
                    if !act.soldier_ids.contains(&s.id) {
                        continue;
                    }
                    if let Some(&(_, bail)) = res.jailed_ids.iter().find(|&&(id, _)| id == s.id) {
                        s.status = SoldierStatus::Imprisoned { bail_cost: bail };
                    } else {
                        s.status = SoldierStatus::Available;
                        if res.succeeded {
                            s.missions_done = s.missions_done.saturating_add(1);
                        }
                    }
                }

                if res.succeeded {
                    st.successful_ops = st.successful_ops.saturating_add(1);
                    st.safe = st.safe.saturating_add(res.cash_reward as u64);
                    st.total_earned = st.total_earned.saturating_add(res.cash_reward as u64);
                    st.rep = st.rep.saturating_add(res.rep_reward);
                    match act.op {
                        HighRiskOp::Yacht => st.heist.yacht_owned = true,
                        HighRiskOp::MilitaryJet => st.heist.jet_owned = true,
                    }
                    let cas = if kia_names.is_empty() && res.jailed_ids.is_empty() {
                        String::from("Zero losses!")
                    } else {
                        format!("{} KIA, {} jailed.", kia_names.len(), res.jailed_ids.len())
                    };
                    let reward_name = match act.op {
                        HighRiskOp::Yacht => "OWNED LUXURY YACHT off Ocean Beach (map blip added!)",
                        HighRiskOp::MilitaryJet => "OWNED MILITARY JET (P-996 LAZER at Wild Hog Airfield!)",
                    };
                    st.push_log(format!(
                        "[HIGH-RISK WIN] {}: +{} Safe, +{} Rep, {reward_name} ({cas})",
                        act.op.label(),
                        fmt_money(res.cash_reward as u64),
                        res.rep_reward
                    ));
                    notify_lines.push(format!(
                        "{} SUCCEEDED! {} + {} to Safe! {cas}",
                        act.op.label(),
                        reward_name,
                        fmt_money(res.cash_reward as u64)
                    ));
                } else {
                    // Failure: permanent unlock stays, security preps reset for retry.
                    // Surviving specialty-trained Elites KEEP their training permanently! Only if
                    // casualties dropped surviving Elites below 12 do replacement slots need training.
                    let surviving_elites = count_specialty_elites(&st.soldiers, act.op);
                    match act.op {
                        HighRiskOp::Yacht => {
                            st.heist.yacht_patrol_bribed = false;
                            st.heist.yacht_elite_trained = surviving_elites >= HEIST_ELITE_TEAM_SIZE;
                        }
                        HighRiskOp::MilitaryJet => {
                            st.heist.jet_inside_man = false;
                            st.heist.jet_radar_jammed = false;
                            st.heist.jet_elite_trained = surviving_elites >= HEIST_ELITE_TEAM_SIZE;
                        }
                    }
                    let q = elite_training_quote(act.op, surviving_elites);
                    let elite_note = if q.need_train == 0 {
                        String::from("All 12 Elite specialists survived (no retraining needed).")
                    } else if q.mentored {
                        format!(
                            "{surviving_elites}/{} Elites survived — they can mentor {} replacement(s) faster & cheaper ({}).",
                            HEIST_ELITE_TEAM_SIZE,
                            q.need_train,
                            fmt_money(q.cost as u64)
                        )
                    } else {
                        String::from("Full Elite retraining required.")
                    };
                    st.push_log(format!(
                        "[HIGH-RISK FAIL] {} failed (roll {}/{}): {} KIA, {} jailed. {elite_note}",
                        act.op.label(),
                        res.roll,
                        res.odds,
                        kia_names.len(),
                        res.jailed_ids.len()
                    ));
                    notify_lines.push(format!(
                        "{} FAILED! {} soldier(s) KIA, {} jailed. {elite_note}",
                        act.op.label(),
                        kia_names.len(),
                        res.jailed_ids.len()
                    ));
                }
                save_store(g, &st);
            }
        }
        for msg in notify_lines {
            crate::cs_notify_or_defer(g, &mut st, msg);
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Owned Luxury Yacht World Management (Anchorage, Parked Sea Sparrow, Deck Armory, Travel & Spawn)
// -------------------------------------------------------------------------------------------------

/// Removes all spawned yacht entities & blip cleanly (called on unload).
pub(crate) fn cleanup_yacht_world(g: &Game<'_>, yw: &mut YachtWorld) {
    if yw.player_frozen_for_tp {
        yw.player_frozen_for_tp = false;
        if let Ok(h) = g.player().and_then(|p| p.handle()) {
            let _ = natives::freeze_entity(g, h, false);
        }
    }
    if let Some(b) = yw.blip.take() {
        let _ = g.remove_blip(b);
    }
    despawn_yacht_entities(g, yw);
}

fn despawn_yacht_entities(g: &Game<'_>, yw: &mut YachtWorld) {
    let boss_veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    for (_, oh, _) in yw.deck_props.drain(..) {
        if let Ok(e) = g.entity_from_handle(oh) {
            let _ = e.delete();
        }
    }
    if let Some(sh) = yw.sea_heli.take() {
        if let Some(v) = g.vehicle_from_handle(sh) {
            if Some(v.address()) != boss_veh {
                let _ = v.delete();
            }
        }
    }
    if let Some(yh) = yw.yacht.take() {
        if let Some(v) = g.vehicle_from_handle(yh) {
            if Some(v.address()) != boss_veh {
                let _ = v.delete();
            }
        }
    }
    yw.yacht_settled = false;
}

fn begin_ocean_warp_to_yacht(g: &Game<'_>, yw: &mut YachtWorld, now: u64) {
    // Use direct `set_position` + temporary freeze (NEVER `Ped::teleport`, whose no-ground
    // fallback rolls the player back to shore over deep open ocean!).
    yw.pending_teleport_ms = Some(now);
    if let Ok(me) = g.player() {
        let _ = me.clear_tasks();
        let hold = if yw.yacht_settled { yw.deck_pos } else { Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, 4.5) };
        let _ = me.set_position(hold);
        let _ = me.set_velocity(Vec3::new(0.0, 0.0, 0.0));
        if !yw.yacht_settled {
            if let Ok(h) = me.handle() {
                let _ = natives::freeze_entity(g, h, true);
                yw.player_frozen_for_tp = true;
            }
        }
    }
}

/// Requests travel straight onto the owned Luxury Yacht deck.
pub(crate) fn travel_to_yacht(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if !st.heist.yacht_owned {
        drop(st);
        return g.notify("Complete The Yacht Job in High-Risk Ops to unlock your Luxury Yacht.");
    }
    if let Some(old) = st.meeting.take() {
        cleanup_meeting(g, &old);
    }
    let now = g.now_ms();
    begin_ocean_warp_to_yacht(g, &mut st.yacht_world, now);
    drop(st);
    g.notify("Heading to your Syndicate Yacht off Ocean Beach...")
}

/// Sends a called Speedboat / Sea Helicopter straight to the owned Yacht (or sets Yacht waypoint & guides).
pub(crate) fn route_to_yacht(g: &Game<'_>, state: &alloc::rc::Rc<core::cell::RefCell<ModState>>) -> Result<()> {
    let owned = state.borrow().heist.yacht_owned;
    if !owned {
        return g.notify("Complete The Yacht Job first to own the Luxury Yacht.");
    }
    let _ = g.set_waypoint(YACHT_ANCHOR);
    let has_water_or_heli = {
        let st = state.borrow();
        st.deliveries.iter().any(|d| matches!(GARAGE[d.item].class, VehicleClass::Boat | VehicleClass::Heli))
    };
    if has_water_or_heli {
        let me_in = g.player().is_ok_and(|p| p.vehicle().ok().flatten().is_some());
        if !me_in {
            let _ = empire::action_ride(g, state);
        }
        return g.notify("Yacht waypoint set! Your gang pilot/captain is taking you straight to the Syndicate Yacht.");
    }
    // If they own a Sea Helicopter or Speedboat, call it automatically with the Yacht waypoint already set!
    let auto_idx = {
        let st = state.borrow();
        let sea_heli = GARAGE.iter().position(|it| it.label == "Sea helicopter").filter(|&i| empire::garage_owned(st.garage, i));
        let boat = GARAGE.iter().position(|it| it.label == "Speedboat").filter(|&i| empire::garage_owned(st.garage, i));
        sea_heli.or(boat)
    };
    if let Some(idx) = auto_idx {
        let _ = empire::action_garage_row(g, state, idx);
        return g.notify("Yacht waypoint set and your gang craft is on the way! Climb aboard to head straight to the yacht.");
    }
    g.notify("Yacht waypoint set! Buy or call a Speedboat / Sea Helicopter, or use Travel to Yacht.")
}

/// Gives the full Yacht Deck Armory loadout immediately (used by menu button & deck armory stations).
pub(crate) fn arm_up_from_yacht_deck(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let mut given = 0usize;
    for stn in &DECK_STATIONS {
        if let Some(w) = find_weapon_by_name(g, stn.weapon_name, stn.fallback_weapon) {
            if g.give_weapon(&me, w, stn.ammo).is_ok() {
                given += 1;
            }
        }
    }
    if let Some(gren) = find_weapon_by_name(g, "Frag Grenade", "Flash Grenade") {
        let _ = g.give_weapon(&me, gren, 5);
    }
    g.notify(&format!("Yacht Deck Armory: armed with {given} weapons + grenades & full ammo."))
}

/// Finds the highest walkable deck surface on the yacht via downward vehicle raycasts.
fn probe_yacht_deck(g: &Game<'_>, center: Vec3, heading: f32) -> Vec3 {
    // Check stern/mid-deck points (behind cabin where open aft deck sits).
    for &(rx, fy) in &[(0.0f32, -2.5), (0.0, -4.0), (0.0, 0.0), (0.0, 2.5), (-1.5, -2.0), (1.5, -2.0)] {
        let pt = rotate_local(center, heading, rx, fy, 0.0);
        let from = Vec3::new(pt.x, pt.y, center.z + 12.0);
        let to = Vec3::new(pt.x, pt.y, center.z - 2.0);
        if let Ok(Some(hit)) = g.raycast(from, to, viper::query::Hits::VEHICLES, None) {
            if hit.position.z >= center.z - 0.5 && hit.position.z <= center.z + 8.0 {
                return Vec3::new(hit.position.x, hit.position.y, hit.position.z + 0.9);
            }
        }
    }
    Vec3::new(center.x, center.y, center.z + 2.6)
}

fn spawn_deck_armory_props(g: &Game<'_>, yw: &mut YachtWorld, center: Vec3, heading: f32) {
    for (_, oh, _) in yw.deck_props.drain(..) {
        if let Ok(e) = g.entity_from_handle(oh) {
            let _ = e.delete();
        }
    }
    // Try weapon prop model by name first, falling back to a loaded world object if needed.
    let loaded_fallback = g.object_models().into_iter().next();
    for (idx, stn) in DECK_STATIONS.iter().enumerate() {
        let base_pt = rotate_local(center, heading, stn.local_xy.0, stn.local_xy.1, 0.0);
        let hit_z = g
            .raycast(
                Vec3::new(base_pt.x, base_pt.y, center.z + 12.0),
                Vec3::new(base_pt.x, base_pt.y, center.z - 2.0),
                viper::query::Hits::VEHICLES,
                None,
            )
            .ok()
            .flatten()
            .map_or(yw.deck_pos.z - 0.75, |h| h.position.z + 0.12);
        let pos = Vec3::new(base_pt.x, base_pt.y, hit_z);
        let m = Model::from_hash(viper_rt::hash::joaat(stn.prop_name) as u64);
        let _ = g.request_model(m);
        let spawned = g
            .spawn_object(m, pos, heading + idx as f32 * 0.7)
            .or_else(|_| match loaded_fallback {
                Some(fb) => g.spawn_object(fb, pos, heading),
                None => Err(viper::Error::NotFound),
            });
        if let Ok(obj) = spawned {
            if let Ok(oh) = obj.handle() {
                let _ = natives::freeze_entity(g, oh, true);
                let _ = natives::set_entity_collision(g, oh, false);
                yw.deck_props.push((idx, oh, pos));
            }
        } else {
            // Even if prop model wasn't loaded yet, record the deck pickup zone so walk-up works!
            yw.deck_props.push((idx, ScriptHandle::NONE, pos));
        }
    }
    viper::log!("crime-syndicate: yacht deck armory placed {} station(s)", yw.deck_props.len());
}

/// 1 Hz tick maintaining the Owned Luxury Yacht, permanent blip, parked Sea Sparrow, deck armory
/// walk-up pickups, pending Travel to Yacht, and Spawn on Yacht (startup + respawn).
pub(crate) fn tick_yacht_world(g: &Game<'_>, st: &mut ModState, now: u64) {
    if !st.heist.yacht_owned {
        if st.yacht_world.blip.is_some() || st.yacht_world.yacht.is_some() {
            cleanup_yacht_world(g, &mut st.yacht_world);
        }
        return;
    }

    // 1. Ensure permanent map blip exists.
    if st.yacht_world.blip.is_none_or(|b| !g.blip_exists(b)) {
        if let Ok(b) = g.add_blip(BlipType::LOCATION, YACHT_ANCHOR) {
            let _ = g.set_blip_style(b, BlipType::GREEN, true);
            let _ = g.set_blip_name(b, "Syndicate Yacht");
            st.yacht_world.blip = Some(b);
        }
    }

    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };

    // 2. Spawn on Yacht (startup after world loads ~5s, and on respawn after death!).
    if st.heist.yacht_spawn_point {
        if !st.yacht_world.startup_spawn_done && now >= 5_000 {
            st.yacht_world.startup_spawn_done = true;
            if me_pos.distance(YACHT_ANCHOR) > 60.0 {
                begin_ocean_warp_to_yacht(g, &mut st.yacht_world, now);
                let _ = crate::cs_notify(g, "Spawned on your Syndicate Yacht.");
            }
        }
        let ds = me.death_state().unwrap_or(DeathState::Alive);
        let dead = ds != DeathState::Alive;
        if dead {
            st.yacht_world.was_dead = true;
        } else if st.yacht_world.was_dead && now.saturating_sub(st.yacht_world.last_respawn_tp_ms) > 10_000 {
            st.yacht_world.was_dead = false;
            st.yacht_world.last_respawn_tp_ms = now;
            begin_ocean_warp_to_yacht(g, &mut st.yacht_world, now);
            let _ = crate::cs_notify(g, "Respawned on your Syndicate Yacht.");
        }
    } else {
        st.yacht_world.startup_spawn_done = true;
    }

    let dist = me_pos.distance(YACHT_ANCHOR);

    // 3. Despawn cleanly when far away so pools stay light.
    if dist > YACHT_DESPAWN_M {
        if st.yacht_world.yacht.is_some() || st.yacht_world.sea_heli.is_some() {
            despawn_yacht_entities(g, &mut st.yacht_world);
        }
        return;
    }

    // 4. Spawn yacht when player approaches within YACHT_STREAM_M.
    if dist <= YACHT_STREAM_M {
        let yacht_alive = st.yacht_world.yacht.and_then(|h| g.vehicle_from_handle(h)).is_some();
        if !yacht_alive {
            if let Some((ym, ylabel)) = find_model_by_names(g, YACHT_MODELS) {
                let _ = g.request_model(ym);
                if g.is_model_loaded(ym).unwrap_or(false) {
                    let wz = g.water_height(Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    let spawn_pos = Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, wz + 0.3);
                    if let Ok(v) = g.spawn_vehicle(ym, spawn_pos, YACHT_HEADING) {
                        // Never touch engine/invincible/freeze on the spawn frame — wait for settle!
                        if let Ok(yh) = v.handle() {
                            st.yacht_world.yacht = Some(yh);
                            st.yacht_world.yacht_model_label = ylabel.clone();
                            st.yacht_world.yacht_spawned_ms = now;
                            st.yacht_world.yacht_settled = false;
                            viper::log!(
                                "crime-syndicate: owned yacht spawned: {} ({:#x}) at ({:.1},{:.1},{:.2})",
                                ylabel, ym.hash(), spawn_pos.x, spawn_pos.y, spawn_pos.z
                            );
                        }
                    }
                }
            }
        }

        // 5. After 1.8s settle, secure & freeze yacht solidly, measure deck surface, spawn Deck Armory!
        if !st.yacht_world.yacht_settled && now.saturating_sub(st.yacht_world.yacht_spawned_ms) >= 1_800 {
            if let Some(yh) = st.yacht_world.yacht {
                if let Some(v) = g.vehicle_from_handle(yh) {
                    let vp = v.position().unwrap_or(YACHT_ANCHOR);
                    secure_vehicle(g, &v, "owned-yacht");
                    let _ = v.set_engine_on(false, true, false);
                    let _ = natives::freeze_entity(g, yh, true);
                    let _ = v.set_invincible(true);
                    let deck = probe_yacht_deck(g, vp, YACHT_HEADING);
                    st.yacht_world.deck_pos = deck;
                    st.yacht_world.yacht_settled = true;
                    viper::log!(
                        "crime-syndicate: yacht settled & anchored at ({:.1},{:.1},{:.2}), deck=({:.1},{:.1},{:.2})",
                        vp.x, vp.y, vp.z, deck.x, deck.y, deck.z
                    );
                    spawn_deck_armory_props(g, &mut st.yacht_world, vp, YACHT_HEADING);
                }
            }
        }

        // 6. Keep parked Sea Helicopter (`Nagasaki Sea Sparrow`) moored right beside the yacht!
        let boss_veh = me.vehicle().ok().flatten().map(|v| v.address());
        let heli_ok = st.yacht_world.sea_heli.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|hv| {
            // If the player climbed in and flew away, detach it from yacht tracking cleanly!
            if Some(hv.address()) == boss_veh {
                if let Some(sh) = st.yacht_world.sea_heli.take() {
                    let _ = natives::freeze_entity(g, sh, false);
                }
                return true;
            }
            hv.position().is_ok_and(|p| p.distance(YACHT_ANCHOR) < 90.0 && p.z > -3.0)
        });
        if st.yacht_world.yacht_settled && !heli_ok && st.yacht_world.sea_heli.is_none() {
            if let Some((hm, hlabel)) = find_model_by_names(g, SEA_HELI_MODELS) {
                let _ = g.request_model(hm);
                if g.is_model_loaded(hm).unwrap_or(false) {
                    let wz = g.water_height(Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    // Park the amphibious Sea Sparrow cleanly alongside the starboard stern on the water!
                    let heli_pos = rotate_local(Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, wz + 0.8), YACHT_HEADING, 12.0, -5.0, 0.0);
                    if let Ok(hv) = g.spawn_vehicle(hm, heli_pos, YACHT_HEADING) {
                        if let Ok(hh) = hv.handle() {
                            st.yacht_world.sea_heli = Some(hh);
                            st.yacht_world.sea_heli_spawned_ms = now;
                            st.yacht_world.sea_heli_settled = false;
                            viper::log!(
                                "crime-syndicate: yacht parked sea heli spawned: {} ({:#x}) at ({:.1},{:.1},{:.2})",
                                hlabel, hm.hash(), heli_pos.x, heli_pos.y, heli_pos.z
                            );
                        }
                    }
                }
            }
        }
        if !st.yacht_world.sea_heli_settled && now.saturating_sub(st.yacht_world.sea_heli_spawned_ms) >= 1_800 {
            if let Some(sh) = st.yacht_world.sea_heli {
                if let Some(hv) = g.vehicle_from_handle(sh) {
                    let wz = g.water_height(Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    let moor = rotate_local(Vec3::new(YACHT_ANCHOR.x, YACHT_ANCHOR.y, wz + 0.65), YACHT_HEADING, 14.0, -4.0, 0.0);
                    let _ = hv.set_position(moor);
                    let _ = hv.set_heading(YACHT_HEADING);
                    let _ = hv.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                    secure_vehicle(g, &hv, "yacht-sea-heli");
                    let _ = hv.set_invincible(true);
                    let _ = natives::freeze_entity(g, sh, true);
                    let _ = paint(st, &hv);
                    st.yacht_world.sea_heli_settled = true;
                }
            }
        }

        // 7. Complete any pending Travel-to-Yacht / Spawn-on-Yacht landing once yacht deck is ready!
        if let Some(req_ms) = st.yacht_world.pending_teleport_ms {
            if st.yacht_world.yacht_settled || now.saturating_sub(req_ms) >= 6_000 {
                st.yacht_world.pending_teleport_ms = None;
                let deck = st.yacht_world.deck_pos;
                let _ = me.clear_tasks();
                let _ = me.set_position(deck);
                let _ = me.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                if st.yacht_world.player_frozen_for_tp {
                    st.yacht_world.player_frozen_for_tp = false;
                    if let Ok(h) = me.handle() {
                        let _ = natives::freeze_entity(g, h, false);
                    }
                }
                // Bring nearby partner onto the deck too!
                if let Some(partner) = partner_ped(g, st.partner_test) {
                    if is_ped_living(&partner) {
                        let _ = partner.set_position(deck + Vec3::new(1.5, 0.0, 0.2));
                    }
                }
                viper::log!("crime-syndicate: player placed on yacht deck at ({:.1},{:.1},{:.2})", deck.x, deck.y, deck.z);
            }
        }

        // 8. Walk-up Deck Armory pickups!
        if st.yacht_world.yacht_settled && me.vehicle().ok().flatten().is_none() {
            for &(idx, _, pos) in &st.yacht_world.deck_props {
                if me_pos.distance(pos) <= 2.3 && now.saturating_sub(st.yacht_world.last_pickup_ms[idx]) >= 15_000 {
                    st.yacht_world.last_pickup_ms[idx] = now;
                    let stn = &DECK_STATIONS[idx];
                    if let Some(w) = find_weapon_by_name(g, stn.weapon_name, stn.fallback_weapon) {
                        let _ = g.give_weapon(&me, w, stn.ammo);
                        if idx == 3 {
                            if let Some(gren) = find_weapon_by_name(g, "Frag Grenade", "Flash Grenade") {
                                let _ = g.give_weapon(&me, gren, 5);
                            }
                        }
                        let _ = crate::cs_notify(g, &format!("Yacht Deck Armory: picked up {}.", stn.label));
                    }
                }
            }
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Owned Military Jet (`P-996 LAZER`) Airfield Rollout & Travel
// -------------------------------------------------------------------------------------------------

pub(crate) fn call_military_jet(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if !st.heist.jet_owned {
        drop(st);
        return g.notify("Complete the Military Jet Heist in High-Risk Ops to own the P-996 LAZER.");
    }
    let cost = if st.debug_free_calls { 0 } else { LAZER_CALL_COST };
    if cost > 0 {
        if let Err(msg) = empire::spend(g, &mut st, cost) {
            drop(st);
            return g.notify(&format!("Need {} to scramble your Military Jet: {msg}", fmt_money(cost as u64)));
        }
        save_store(g, &st);
    }
    let dest = Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2);
    cleanup_lazer_world(g, &mut st.lazer_world);
    if let Ok(b) = g.add_blip(BlipType::LOCATION, dest) {
        let _ = g.set_blip_style(b, BlipType::GREEN, true);
        let _ = g.set_blip_name(b, "Syndicate Lazer");
        st.lazer_world.blip = Some(b);
    }
    st.lazer_world.requested = true;
    st.lazer_world.placed = false;
    let _ = g.set_waypoint(dest);
    let fee_tag = if cost > 0 { format!(" ({})", fmt_money(cost as u64)) } else { String::new() };
    st.push_log(format!("[HIGH-RISK] Scrambled Military Jet (P-996 LAZER) at Wild Hog Airfield{fee_tag}"));
    drop(st);
    g.notify(&format!(
        "Your P-996 LAZER is ready at Wild Hog Airfield (green blip, waypoint set){fee_tag}."
    ))
}

pub(crate) fn travel_to_military_jet(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    {
        let st = state.borrow();
        if !st.heist.jet_owned {
            drop(st);
            return g.notify("Complete the Military Jet Heist first to own the P-996 LAZER.");
        }
        if !st.lazer_world.requested {
            drop(st);
            call_military_jet(g, state)?;
        }
    }
    let now = g.now_ms();
    state.borrow_mut().lazer_world.pending_travel_ms = Some(now);
    let spot = Vec3::new(AIRSTRIP.0 + 16.0, AIRSTRIP.1 - 12.0, AIRSTRIP.2 + 1.0);
    if let Ok(me) = g.player() {
        let _ = me.teleport(spot);
    }
    g.notify("Heading to Wild Hog Airfield for your P-996 LAZER...")
}

pub(crate) fn cleanup_lazer_world(g: &Game<'_>, lw: &mut LazerWorld) {
    if let Some(b) = lw.blip.take() {
        let _ = g.remove_blip(b);
    }
    let boss_veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    if let Some(vh) = lw.vehicle.take() {
        if let Some(v) = g.vehicle_from_handle(vh) {
            if Some(v.address()) != boss_veh {
                let _ = v.delete();
            }
        }
    }
    lw.requested = false;
    lw.placed = false;
}

pub(crate) fn tick_lazer_world(g: &Game<'_>, st: &mut ModState, now: u64) {
    if !st.heist.jet_owned || !st.lazer_world.requested {
        return;
    }
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let dest = Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2);

    // If player climbed into the Lazer, remove its waiting blip.
    if let Some(vh) = st.lazer_world.vehicle {
        if let Some(v) = g.vehicle_from_handle(vh) {
            if me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == v.address()) {
                if let Some(b) = st.lazer_world.blip.take() {
                    let _ = g.remove_blip(b);
                }
                st.lazer_world.requested = false;
                return;
            }
        }
    }

    if !st.lazer_world.placed && me_pos.distance(dest) <= 300.0 {
        if let Some((lm, llabel)) = find_model_by_names(g, LAZER_MODELS) {
            let _ = g.request_model(lm);
            if g.is_model_loaded(lm).unwrap_or(false) {
                if let Ok(v) = g.spawn_vehicle(lm, dest + Vec3::new(0.0, 0.0, 1.0), AIRSTRIP_HEADING) {
                    if let Ok(vh) = v.handle() {
                        st.lazer_world.vehicle = Some(vh);
                        st.lazer_world.spawned_ms = now;
                        st.lazer_world.placed = true;
                        st.lazer_world.settled = false;
                        viper::log!(
                            "crime-syndicate: owned military jet spawned: {} ({:#x}) at ({:.1},{:.1},{:.1})",
                            llabel, lm.hash(), dest.x, dest.y, dest.z
                        );
                    }
                }
            }
        }
    }
    if st.lazer_world.placed && !st.lazer_world.settled && now.saturating_sub(st.lazer_world.spawned_ms) >= 1_800 {
        if let Some(vh) = st.lazer_world.vehicle {
            if let Some(v) = g.vehicle_from_handle(vh) {
                let _ = natives::on_ground_properly(g, &v);
                secure_vehicle(g, &v, "owned-lazer");
                if st.garage_tuned {
                    tune(&v, "P-996 LAZER");
                }
                let _ = paint(st, &v);
                st.lazer_world.settled = true;
            }
        }
    }

    if let Some(t) = st.lazer_world.pending_travel_ms {
        if st.lazer_world.placed || now.saturating_sub(t) > 5_000 {
            st.lazer_world.pending_travel_ms = None;
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Host Unit Tests
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_soldier(id: u32, combat: u8, elite: bool) -> Soldier {
        Soldier {
            id,
            codename: format!("S{id}"),
            elite,
            combat,
            stealth: 5,
            driving: 5,
            cut_pct: 5,
            model_hash: 0,
            look: Vec::new(),
            missions_done: 2,
            status: SoldierStatus::Available,
            elite_ops: 0,
        }
    }

    #[test]
    fn unlock_thresholds_and_debug_override() {
        assert!(!is_yacht_unlocked(24, 10, false));
        assert!(!is_yacht_unlocked(25, 9, false));
        assert!(is_yacht_unlocked(25, 10, false));
        assert!(is_yacht_unlocked(0, 0, true));

        assert!(!is_jet_unlocked(49, 30, false));
        assert!(!is_jet_unlocked(50, 29, false));
        assert!(is_jet_unlocked(50, 30, false));
        assert!(is_jet_unlocked(0, 0, true));
    }

    #[test]
    fn luxury_suv_meeting_seating_never_uses_exterior_seats() {
        // Solo: driver (-1) + managers in cabin seats 0 (front) & 1 (rear-left),
        // leaving seat 2 (rear-right) OPEN inside the 4-seat Luxury SUV cabin for the player!
        let solo = meeting_manager_seats(false);
        assert_eq!(solo, &[0, 1]);
        assert!(!solo.contains(&2), "seat 2 (rear-right) must remain open for player");
        assert!(solo.iter().all(|&s| s < 3), "never use exterior running-board seats (>= 3)");
        assert_eq!(meeting_manager_count(false), 2);

        // With partner: driver (-1) + manager in cabin seat 0 (front),
        // leaving BOTH backseats (1 & 2) open inside the cabin for Boss & Partner!
        let duo = meeting_manager_seats(true);
        assert_eq!(duo, &[0]);
        assert!(!duo.contains(&1) && !duo.contains(&2), "both backseats must remain open for boss + partner");
        assert!(duo.iter().all(|&s| s < 3));
        assert_eq!(meeting_manager_count(true), 1);

        // Luxury SUV index must point directly to Garage's Luxury SUV (not a Coast Guard Granger).
        assert_eq!(GARAGE[LUXURY_SUV_GARAGE_IDX].label, "Luxury SUV");
        assert!(!empire::catalog_matches("Granger 3600LX", "Declasse Coast Guard Granger 3600LX", "Granger 3600LX"));
        assert!(empire::catalog_matches("Baller ST-D", "Gallivanter Baller ST-D", "Baller ST-D"));
    }

    #[test]
    fn full_briefing_has_multi_line_script_for_both_heists() {
        for op in [HighRiskOp::Yacht, HighRiskOp::MilitaryJet] {
            let lines = full_briefing_lines(op);
            assert!(lines.len() >= 7, "{op:?} must deliver full multi-line briefing + phone CTA, got {}", lines.len());
            let joined = lines.join(" ").to_ascii_lowercase();
            assert!(joined.contains("prep"), "{op:?} briefing must explain preps");
            assert!(joined.contains("soldier"), "{op:?} briefing must explain crew size");
            let last = lines.last().unwrap().to_ascii_lowercase();
            assert!(
                last.contains("phone") && last.contains("order"),
                "{op:?} final line must tell player to open their phone to give the order: {last}"
            );
        }
    }

    #[test]
    fn heist_odds_scale_with_preps_and_never_hit_100() {
        let mut h = HeistState::default();
        let u = Upgrades::default();
        let base_y = yacht_odds(&h, &u, 60);
        assert!(base_y < 30, "unprepped yacht odds should be risky: {base_y}");

        h.yacht_approach = YachtApproach::Speedboat;
        let boat_y = yacht_odds(&h, &u, 60);
        h.yacht_approach = YachtApproach::SeaHeli;
        let heli_y = yacht_odds(&h, &u, 60);
        assert!(heli_y > boat_y && boat_y > base_y);

        h.yacht_elite_trained = true;
        h.yacht_patrol_bribed = true;
        let max_u = Upgrades { armory: 3, intel: 3, fronts: 3 };
        let top_y = yacht_odds(&h, &max_u, 100);
        assert!(top_y <= 80 && top_y >= 65, "max yacht odds should stay genuinely risky: {top_y}");

        h.jet_inside_man = true;
        h.jet_elite_trained = true;
        h.jet_radar_jammed = true;
        let top_j = jet_odds(&h, &max_u, 100);
        assert!(top_j <= 78 && top_j >= 60, "max jet odds should stay genuinely risky: {top_j}");
    }

    #[test]
    fn high_risk_resolution_produces_real_casualties_and_rewards() {
        let crew: Vec<Soldier> = (1..=20).map(|i| sample_soldier(i, 6, i <= 6)).collect();
        let refs: Vec<&Soldier> = crew.iter().collect();

        // Force a Jet win (odds 100 for deterministic test): still incurs >= 1 KIA!
        let win = resolve_high_risk(HighRiskOp::MilitaryJet, 100, &refs, 2, false, 42);
        assert!(win.succeeded);
        assert_eq!(win.cash_reward, JET_REWARD_CASH);
        assert!(!win.kia_ids.is_empty(), "military jet win must carry real casualty risk");

        // Force a Yacht loss (odds 0): incurs 2..=5 KIA and 0 cash!
        let loss = resolve_high_risk(HighRiskOp::Yacht, 0, &refs[..12], 1, false, 99);
        assert!(!loss.succeeded);
        assert_eq!(loss.cash_reward, 0);
        assert!((2..=5).contains(&loss.kia_ids.len()), "yacht loss KIA={}", loss.kia_ids.len());
    }

    #[test]
    fn heist_state_serialization_roundtrip() {
        let orig = HeistState {
            force_unlocked: true,
            yacht_unlock_notified: true,
            yacht_accepted: true,
            yacht_approach: YachtApproach::SeaHeli,
            yacht_elite_trained: true,
            yacht_patrol_bribed: false,
            yacht_owned: true,
            yacht_spawn_point: true,
            jet_unlock_notified: true,
            jet_accepted: true,
            jet_inside_man: true,
            jet_elite_trained: true,
            jet_radar_jammed: false,
            jet_owned: false,
            active_op: Some(ActiveHighRiskOp {
                op: HighRiskOp::MilitaryJet,
                soldier_ids: vec![1, 2, 3, 4],
                started_min: 500,
                complete_at_min: 1220,
            }),
            active_preps: vec![ActivePrep {
                kind: PrepKind::YachtElite,
                started_min: 100,
                complete_at_min: 4420,
                trainee_ids: vec![7, 8, 9],
            }],
        };
        let enc = orig.encode();
        let dec = HeistState::decode(&enc);
        assert_eq!(dec, orig);
    }

    #[test]
    fn elite_training_scales_proportionally_and_mentors_discount_replacements() {
        // 0 surviving elites -> full 12 soldiers, full base cost & 3 in-game days (Yacht).
        let q0 = elite_training_quote(HighRiskOp::Yacht, 0);
        assert_eq!(q0.need_train, 12);
        assert!(!q0.mentored);
        assert_eq!(q0.cost, COST_YACHT_ELITE);
        assert_eq!(q0.duration_min, PREP_YACHT_ELITE_MIN);

        // 11 surviving elites -> only 1 replacement needed, mentored (30% cheaper + 35% faster!).
        let q11 = elite_training_quote(HighRiskOp::Yacht, 11);
        assert_eq!(q11.need_train, 1);
        assert!(q11.mentored);
        assert!(q11.cost < COST_YACHT_ELITE / 12, "1 mentored replacement ({}) must cost less than 1/12 of base", q11.cost);
        assert!(q11.duration_min < PREP_YACHT_ELITE_MIN / 12 + 120);

        // 6 surviving elites -> 6 replacements cost less than half of full training and finish faster!
        let q6 = elite_training_quote(HighRiskOp::MilitaryJet, 6);
        assert_eq!(q6.need_train, 6);
        assert!(q6.mentored);
        assert!(q6.cost < COST_JET_ELITE / 2);
        assert!(q6.duration_min < PREP_JET_ELITE_MIN / 2);

        // 12 surviving elites -> $0 cost, 0 time (no retraining needed for the same heist type!).
        let q12 = elite_training_quote(HighRiskOp::Yacht, 12);
        assert_eq!(q12.need_train, 0);
        assert_eq!(q12.cost, 0);
        assert_eq!(q12.duration_min, 0);

        // Specialty bits are distinct: Yacht CQB Elites still need Air-Raid training for the Jet!
        let mut s = sample_soldier(1, 8, true);
        s.elite_ops = ELITE_OP_YACHT;
        assert_eq!(count_specialty_elites(&[s.clone()], HighRiskOp::Yacht), 1);
        assert_eq!(count_specialty_elites(&[s], HighRiskOp::MilitaryJet), 0);
    }

    #[test]
    fn dialogue_beats_valid_for_both_ops_and_leads() {
        for op in [HighRiskOp::Yacht, HighRiskOp::MilitaryJet] {
            for beat in 0..=3 {
                assert!(!briefing_intro(op, beat).is_empty());
                let ch = briefing_choices(op, beat);
                assert!(ch.len() >= 2);
                for c in ch {
                    assert!(!c.label.is_empty() && c.label.len() <= 52);
                    assert_ne!(c.boss_jason, c.boss_lucia);
                }
            }
            let final_ch = briefing_choices(op, 3);
            assert!(final_ch.iter().any(|c| c.action == DialogueAction::AcceptOp));
            assert!(final_ch.iter().any(|c| c.action == DialogueAction::DeferOp));
        }
    }
}
