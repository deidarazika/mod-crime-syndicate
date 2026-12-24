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
use crate::empire::{
    self, paint, partner_ped, secure_vehicle, tune, VehicleClass, AIRSTRIP, AIRSTRIP_HEADING,
    AIRSTRIP_PAD_LAZER, AIRSTRIP_PAD_PRISON_EXFIL, GARAGE, PARTNER_BOARD_M,
};
use crate::favours;
use crate::natives;
use crate::specialists::{self, SpecialistsState};
use crate::talk::{self, SpeakerRole};
use crate::{fmt_game_span, fmt_money, gang_model_hash, is_ped_living, mix64, save_store, ModState, Soldier, SoldierStatus, Upgrades};

// -------------------------------------------------------------------------------------------------
// Constants & Thresholds
// -------------------------------------------------------------------------------------------------

pub(crate) const STORE_HEIST: &str = "syndicate.heist";
pub(crate) const STORE_SUCCESSFUL_OPS: &str = "syndicate.successful_ops";

/// Unlock thresholds (v0.6.8: Reserve Bank Heist unlocking The Accountant = 12 soldiers & 5 ops!).
pub(crate) const BANK_MIN_SOLDIERS: usize = 12;
pub(crate) const BANK_MIN_WINS: u32 = 5;
pub(crate) const YACHT_MIN_SOLDIERS: usize = 25;
pub(crate) const YACHT_MIN_WINS: u32 = 10;
pub(crate) const JET_MIN_SOLDIERS: usize = 50;
pub(crate) const JET_MIN_WINS: u32 = 30;

/// Crew commitments and durations (game minutes).
pub(crate) const YACHT_CREW_REQUIRED: usize = 12;
pub(crate) const YACHT_DURATION_MIN: u64 = 480; // 8 game hours
pub(crate) const BANK_CREW_REQUIRED: usize = 8;
pub(crate) const BANK_DURATION_MIN: u64 = 480; // 8 game hours
pub(crate) const JET_CREW_REQUIRED: usize = 20;
pub(crate) const JET_DURATION_MIN: u64 = 720; // 12 game hours
pub(crate) const PRISON_CREW_REQUIRED: usize = 8;
pub(crate) const PRISON_DURATION_MIN: u64 = 360; // 6 game hours

/// v0.5.9 / v0.6.4 / v0.6.8: Persistent specialty-trained Elite team sizes (6 for Reserve Bank, 12 for Yacht/Jet).
pub(crate) const HEIST_ELITE_TEAM_SIZE: usize = 12;
pub(crate) const BANK_ELITE_TEAM_SIZE: usize = 6;
/// Soldier specialty bitmask flags (`Soldier::elite_ops`).
pub(crate) const ELITE_OP_YACHT: u8 = 1 << 0;
pub(crate) const ELITE_OP_JET: u8 = 1 << 1;
pub(crate) const ELITE_OP_BANK: u8 = 1 << 2;
pub(crate) const ELITE_OP_PRISON: u8 = 1 << 3;

/// v0.6.4: Scripted Elite Prison Capture threshold & chance after completing ops.
pub(crate) const ELITE_CAPTURE_MIN_OPS: u16 = 3;
/// v1.0.0-beta.43: halved from 16 (deidarazika: long breakout queues). Settings > Crew > Elite Arrests.
pub(crate) const ELITE_CAPTURE_CHANCE_PCT: u32 = 8;
/// Settings > Crew > Elite Arrests: Off / Rare / Normal / Often (percent per finished job).
pub(crate) const ELITE_ARREST_CHOICES: [(u8, &str); 4] = [(0, "Off"), (4, "Rare"), (8, "Normal"), (16, "Often")];
/// At most this many Elites wait in the state pen at once.
pub(crate) const PEN_MAX: usize = 3;
pub(crate) const STORE_PRISON_AUTO: &str = "syndicate.prison_auto";
pub(crate) const STORE_ELITE_ARREST: &str = "syndicate.elite_arrest_pct";

/// A saved arrest chance, kept to one of the choices (Normal otherwise).
pub(crate) fn elite_arrest_choice(pct: u8) -> u8 {
    if ELITE_ARREST_CHOICES.iter().any(|(p, _)| *p == pct) {
        pct
    } else {
        ELITE_CAPTURE_CHANCE_PCT as u8
    }
}

/// Verified Leonida State Penitentiary coordinates (`prison-compound-facts.md`).
pub(crate) const PRISON_COMPOUND: Vec3 = Vec3::new(-5155.0, 1690.0, 24.0);
pub(crate) const PRISON_YARD_CAPTIVE: Vec3 = Vec3::new(-5140.0, 1672.0, 24.6);
pub(crate) const PRISON_ESCAPE_RADIUS_M: f32 = 220.0;

/// v0.5.9 / v0.6.4: Realistic multi-day heist prep durations (game minutes; 1 game day = 1,440 min).
/// Selecting/purchasing Speedboat vs Sea Heli stays instant; training & bribing/intel take days!
pub(crate) const GAME_DAY_MIN: u64 = 1_440;
pub(crate) const PREP_YACHT_ELITE_MIN: u64 = 3 * GAME_DAY_MIN; // 3 in-game days for 12 fresh soldiers
pub(crate) const PREP_YACHT_BRIBE_MIN: u64 = 2 * GAME_DAY_MIN; // 2 in-game days
pub(crate) const PREP_BANK_INTEL_MIN: u64 = 720;               // 12 game hours (early Accountant heist)
pub(crate) const PREP_BANK_ELITE_MIN: u64 = GAME_DAY_MIN;      // 1 in-game day for 4 Vault Elites
pub(crate) const PREP_BANK_GETAWAY_MIN: u64 = 720;             // 12 game hours
pub(crate) const PREP_JET_INSIDE_MAN_MIN: u64 = 2 * GAME_DAY_MIN; // 2 in-game days
pub(crate) const PREP_JET_ELITE_MIN: u64 = 4 * GAME_DAY_MIN; // 4 in-game days for 12 fresh soldiers
pub(crate) const PREP_JET_RADAR_JAM_MIN: u64 = 3 * GAME_DAY_MIN; // 3 in-game days
pub(crate) const PREP_PRISON_HELI_MIN: u64 = 720;              // 12 game hours
pub(crate) const PREP_PRISON_INTEL_MIN: u64 = GAME_DAY_MIN;    // 1 in-game day

/// Prep costs.
pub(crate) const COST_APPROACH_SPEEDBOAT: u32 = 85_000;
pub(crate) const COST_APPROACH_SEA_HELI: u32 = 220_000;
pub(crate) const COST_YACHT_ELITE: u32 = 150_000;
pub(crate) const COST_YACHT_BRIBE: u32 = 120_000;

pub(crate) const COST_BANK_INTEL: u32 = 60_000;
pub(crate) const COST_BANK_ELITE: u32 = 75_000;
pub(crate) const COST_BANK_GETAWAY: u32 = 50_000;

pub(crate) const COST_JET_INSIDE_MAN: u32 = 250_000;
pub(crate) const COST_JET_ELITE: u32 = 300_000;
pub(crate) const COST_JET_RADAR_JAM: u32 = 350_000;

pub(crate) const COST_PRISON_HELI_RIG: u32 = 100_000;
pub(crate) const COST_PRISON_GUARD_INTEL: u32 = 85_000;

/// Rewards on success (all routed to Dirty Cash).
pub(crate) const YACHT_REWARD_CASH: u32 = 1_250_000;
pub(crate) const YACHT_REWARD_REP: u32 = 500;
pub(crate) const BANK_REWARD_CASH: u32 = 2_000_000;
pub(crate) const BANK_REWARD_REP: u32 = 400;
pub(crate) const JET_REWARD_CASH: u32 = 2_500_000;
pub(crate) const JET_REWARD_REP: u32 = 1_000;
pub(crate) const PRISON_REWARD_CASH: u32 = 450_000;
pub(crate) const PRISON_REWARD_REP: u32 = 400;

/// Call-in cost for the owned Military Jet (`P-996 LAZER`).
pub(crate) const LAZER_CALL_COST: u32 = 10_000;

/// Verified deep open-ocean anchorage off Ocean Beach / Vice Beach (`wh=0.3`, `gz=None` across 200 m).
pub(crate) const YACHT_ANCHOR: Vec3 = Vec3::new(1950.0, -850.0, 0.3);
pub(crate) const YACHT_HEADING: f32 = 0.65;
/// v1.0.0-beta.1: Water-surface clearance for the Yacht's moored Sea Sparrow so its pontoons float
/// cleanly above ocean swells instead of spawning half-submerged!
pub(crate) const YACHT_SEA_HELI_Z_OFFSET: f32 = 1.95;
const YACHT_STREAM_M: f32 = 360.0;
const YACHT_DESPAWN_M: f32 = 520.0;

/// Verified GTA VI vehicle models (preferred first, checked against live catalog).
/// v0.6.0: Calder CB69 superyacht (and Ocean Pearl variant) prioritized first!
pub(crate) const YACHT_MODELS: &[&str] = &[
    "CB69",
    "Ocean Pearl",
    "Dibnah",
    "Torlan",
    "Cretacean",
    "Sea Enchantress",
    "Shasa",
    "Yakuruna",
    "Marquis",
];
pub(crate) const SEA_HELI_MODELS: &[&str] = &["Sea Sparrow"];
pub(crate) const YACHT_BOAT_MODELS: &[&str] = &["Speeder 700 GT", "Speeder", "Squalo", "Longfin", "Jetmax", "Tropic", "Dinghy"];
pub(crate) const YACHT_JETSKI_MODELS: &[&str] = &["Seashark", "Blazer Aqua", "Jet Ski"];
pub(crate) const LAZER_MODELS: &[&str] = &["P-996 LAZER"];

/// v0.6.5: Strict ceiling caps above yacht center Z for downward deck raycasts so NPCs, armory
/// stations, and player warps NEVER land on top of the Calder CB69's flybridge roof!
pub(crate) const YACHT_MAX_LOWER_DECK_DZ: f32 = 3.25;
pub(crate) const YACHT_FALLBACK_LOWER_DZ: f32 = 1.95;

/// v0.6.5: Live-measured Calder CB69 walkable lower/aft/bow deck slots (10 soldiers across aft
/// lounge, stern & bow sun-deck, 3 aft party-deck dancers, 1 Yacht Captain at the main aft bridge
/// entry — ZERO midship water-drops and ZERO +4.84 m flybridge roof spawns!).
pub(crate) const YACHT_CAPTAIN_SLOT: (f32, f32) = (0.0, -3.5);
pub(crate) const YACHT_DANCER_SLOTS: [(f32, f32); 3] = [
    (-1.2, -5.2),
    (1.2, -5.2),
    (0.0, -6.7),
];
pub(crate) const YACHT_SOLDIER_SLOTS: [(f32, f32); 10] = [
    (-1.7, -4.3),
    (1.7, -4.3),
    (-1.9, -6.0),
    (1.9, -6.0),
    (-1.1, -7.4),
    (1.1, -7.4),
    (-1.4, 4.8),
    (1.4, 4.8),
    (-1.0, 6.8),
    (1.0, 6.8),
];

/// Lively yacht deck party banter spoken by crew soldiers when the boss is aboard the CB69!
const YACHT_PARTY_LINES: &[&str] = &[
    "Cheers to the boss! Best crew in Leonida!",
    "Turn that CB69 radio up — tonight's ours!",
    "Nothing beats open water on our own superyacht.",
    "Who needs Vice Beach clubs when we own the ocean?",
    "Pour another round for the boys on deck!",
    "Good view from the bow, boss. Living like kings.",
    "Drinks are cold and the ocean's calm — perfection.",
];

/// v0.6.5: Curated candidate GTA VI party animation dicts & clips (probed at runtime via
/// `DOES_ANIM_DICT_EXIST` + `HAS_ANIM_DICT_LOADED` so only live-verified clips play!).
pub(crate) const YACHT_DANCE_ANIMS: &[(&str, &str)] = &[
    ("anim@amb@nightclub@dancers@crowddance_facedj@", "hi_dance_facedj_09_v2_female^1"),
    ("anim@amb@nightclub@dancers@crowddance_facedj@", "hi_dance_facedj_09_v2_male^1"),
    ("anim@amb@nightclub@dancers@solomun_entourage@", "mi_dance_facedj_17_v1_female^1"),
    ("amb@world_human_partying@female@partying_beer@base", "base"),
    ("mini@strip_club@private_dance@part1", "priv_dance_p1"),
];
pub(crate) const YACHT_SOLDIER_ANIMS: &[(&str, &str)] = &[
    ("amb@world_human_drinking@beer@male@idle_a", "idle_a"),
    ("amb@world_human_smoking@male@male_a@base", "base"),
    ("amb@world_human_cheering@male_a", "base"),
    ("anim@mp_player_intcelebrationmale@slow_clap", "slow_clap"),
    ("anim@mp_player_intcelebrationmale@make_it_rain", "make_it_rain"),
    ("friends@frj@ig_1", "wave_a"),
    ("anim@mp_player_intincarsalutestd@ds@", "idle_a"),
];

/// Pure roof-guard helper clamping a raycast deck hit strictly below the CB69 flybridge roof!
pub(crate) fn clamp_yacht_deck_z(center_z: f32, hit_z: Option<f32>, max_dz: f32, fallback_dz: f32) -> f32 {
    match hit_z {
        Some(hz) if hz >= center_z - 0.3 && hz <= center_z + max_dz => hz + 0.9,
        _ => center_z + fallback_dz,
    }
}

/// Verified GTA VI 1.0.2.1 ped hashes for living yacht deck crew (dancers + yacht captain).
pub(crate) const YACHT_CAPTAIN_MODEL: u64 = 0x2DC8_B5A4_BD0C_556B;
pub(crate) const YACHT_CAPTAIN_FALLBACK: u64 = 0x5206_B59D_2760_907A; // s_m_x_aa_marinastaff_00
pub(crate) const YACHT_DANCER_MODELS: &[u64] = &[
    0x56B0_67BC_55B5_3E42, // Strip Club Dancers PG
    0xE40E_6405_A4E8_DE3C, // Dancer Nine1Nine Cuban
    0xFCEB_0D55_B80D_CC92, // Dancer Nine1Nine
    0x7591_E369_2BC9_A4F6, // cs_bar_dancer
];

/// v0.6.0: Boat Armory categories — pick 2 Big Arms + 1 Small Arm!
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BigArmCategory {
    Sniper = 0,
    AssaultRifle = 1,
    Shotgun = 2,
    SmgLmg = 3,
}

impl BigArmCategory {
    pub(crate) fn from_u8(v: u8) -> Self {
        match v % 4 {
            0 => Self::Sniper,
            1 => Self::AssaultRifle,
            2 => Self::Shotgun,
            _ => Self::SmgLmg,
        }
    }

    pub(crate) fn next(self) -> Self {
        Self::from_u8((self as u8 + 1) % 4)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Sniper => "Sniper Rifle",
            Self::AssaultRifle => "Assault Rifle",
            Self::Shotgun => "Shotgun",
            Self::SmgLmg => "SMG / LMG",
        }
    }

    pub(crate) fn weapon_candidates(self) -> &'static [&'static str] {
        match self {
            Self::Sniper => &["Fairview FF-SR", "Fairview FF-50", "Sniper", "Marksman"],
            Self::AssaultRifle => &["Duke 556", "Kozlov KZ-59", "Carbine", "Assault"],
            Self::Shotgun => &["Goodwin Comshot 12", "Assault Shotgun", "Pump", "Shotgun"],
            Self::SmgLmg => &["AdB PD-90", "Goodwin LMG 6", "Vom Feuer VF5", "SMG"],
        }
    }

    pub(crate) fn ammo(self) -> u32 {
        match self {
            Self::Sniper => 120,
            Self::AssaultRifle => 400,
            Self::Shotgun => 160,
            Self::SmgLmg => 450,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SmallArmVariant {
    HeavyPistol = 0,
    TacticalPistol = 1,
    Revolver = 2,
}

impl SmallArmVariant {
    pub(crate) fn from_u8(v: u8) -> Self {
        match v % 3 {
            0 => Self::HeavyPistol,
            1 => Self::TacticalPistol,
            _ => Self::Revolver,
        }
    }

    pub(crate) fn next(self) -> Self {
        Self::from_u8((self as u8 + 1) % 3)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::HeavyPistol => "Heavy Pistol",
            Self::TacticalPistol => "Tactical Sidearm",
            Self::Revolver => "Magnum Revolver",
        }
    }

    pub(crate) fn weapon_candidates(self) -> &'static [&'static str] {
        match self {
            Self::HeavyPistol => &["Heavy Pistol", "Combat Pistol", "AP Pistol", "Pistol"],
            Self::TacticalPistol => &["Tactical Pistol", "SNS Pistol", "Ceramic Pistol", "Pistol"],
            Self::Revolver => &["Revolver", "Marksman Pistol", "Double-Action", "Pistol"],
        }
    }
}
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
    pub(crate) prop_name: &'static str,
    pub(crate) local_xy: (f32, f32),
}

pub(crate) const DECK_STATIONS: [DeckStation; 4] = [
    DeckStation { prop_name: "w_ar_carbinerifle", local_xy: (-1.7, -4.4) },
    DeckStation { prop_name: "w_sb_smg", local_xy: (1.7, -4.4) },
    DeckStation { prop_name: "w_sg_pumpshotgun", local_xy: (-1.7, -6.6) },
    DeckStation { prop_name: "w_sr_sniperrifle", local_xy: (1.7, -6.6) },
];

// -------------------------------------------------------------------------------------------------
// Persisted Heist & Reward State
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HighRiskOp {
    Yacht,
    MilitaryJet,
    Bank,
    PrisonBreak,
    /// v0.8.0: Two-part blockbuster late-game heist (Mile Zero Airbase Strike + Senator Armstrong Midair Kidnapping).
    Skyfall,
    /// v0.9.0: High-altitude P-996 LAZER orbital data-center strike (Debt Wipe + High-Altitude Lazer + News Wire).
    DebtCeiling,
}

impl HighRiskOp {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Yacht => "The Yacht Job",
            Self::MilitaryJet => "Military Jet Heist",
            Self::Bank => "Leonida Reserve Bank Heist",
            Self::PrisonBreak => "Prison Break Heist",
            Self::Skyfall => "Operation Skyfall (Senator Armstrong)",
            Self::DebtCeiling => "Operation Clear Sky (Orbital Strike)",
        }
    }

    pub(crate) fn short_label(self) -> &'static str {
        match self {
            Self::Yacht => "Yacht Job",
            Self::MilitaryJet => "Military Jet",
            Self::Bank => "Bank Heist",
            Self::PrisonBreak => "Prison Break",
            Self::Skyfall => "Op. Skyfall",
            Self::DebtCeiling => "Clear Sky",
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::Yacht => 0,
            Self::MilitaryJet => 1,
            Self::Bank => 2,
            Self::PrisonBreak => 3,
            Self::Skyfall => 4,
            Self::DebtCeiling => 5,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::MilitaryJet,
            2 => Self::Bank,
            3 => Self::PrisonBreak,
            4 => Self::Skyfall,
            5 => Self::DebtCeiling,
            _ => Self::Yacht,
        }
    }

    pub(crate) fn elite_bit(self) -> u8 {
        match self {
            Self::Yacht => ELITE_OP_YACHT,
            Self::MilitaryJet => ELITE_OP_JET,
            Self::Bank => ELITE_OP_BANK,
            Self::PrisonBreak => ELITE_OP_PRISON,
            Self::Skyfall => crate::skyfall::ELITE_OP_JET_PILOT,
            Self::DebtCeiling => crate::skyfall::ELITE_OP_JET_PILOT,
        }
    }

    pub(crate) fn specialty_label(self) -> &'static str {
        match self {
            Self::Yacht => "Yacht CQB",
            Self::MilitaryJet => "Air-Raid",
            Self::Bank => "Vault-Breach",
            Self::PrisonBreak => "Penitentiary Extraction",
            Self::Skyfall => "Jet Crew",
            Self::DebtCeiling => "High-Altitude Lazer",
        }
    }
}

/// v0.5.9 / v0.6.4: Multi-day timed prep activities (training & bribes/intel; approach vehicle stays instant).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrepKind {
    YachtElite,
    YachtBribe,
    JetInsideMan,
    JetElite,
    JetRadarJam,
    BankVaultIntel,
    BankElite,
    BankGetaway,
    PrisonHeliRig,
    PrisonGuardIntel,
}

impl PrepKind {
    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::YachtElite => 0,
            Self::YachtBribe => 1,
            Self::JetInsideMan => 2,
            Self::JetElite => 3,
            Self::JetRadarJam => 4,
            Self::BankVaultIntel => 5,
            Self::BankElite => 6,
            Self::BankGetaway => 7,
            Self::PrisonHeliRig => 8,
            Self::PrisonGuardIntel => 9,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::YachtElite),
            1 => Some(Self::YachtBribe),
            2 => Some(Self::JetInsideMan),
            3 => Some(Self::JetElite),
            4 => Some(Self::JetRadarJam),
            5 => Some(Self::BankVaultIntel),
            6 => Some(Self::BankElite),
            7 => Some(Self::BankGetaway),
            8 => Some(Self::PrisonHeliRig),
            9 => Some(Self::PrisonGuardIntel),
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
            Self::BankVaultIntel => "Vault Blueprints & Thermal Drill Rig",
            Self::BankElite => "Bank Elite Vault-Breach Training",
            Self::BankGetaway => "Armored Getaway & Traffic Blackout",
            Self::PrisonHeliRig => "Prison Chopper Extraction Rig",
            Self::PrisonGuardIntel => "Penitentiary Guard Shift Intel",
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
        HighRiskOp::Bank => (COST_BANK_ELITE, PREP_BANK_ELITE_MIN),
        HighRiskOp::MilitaryJet => (COST_JET_ELITE, PREP_JET_ELITE_MIN),
        HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => (0, 0),
    };
    if base_cost == 0 {
        return EliteTrainingQuote {
            target: 0,
            existing: existing_elites,
            need_train: 0,
            mentored: false,
            cost: 0,
            duration_min: 0,
        };
    }
    let target = match op {
        HighRiskOp::Bank => BANK_ELITE_TEAM_SIZE,
        _ => HEIST_ELITE_TEAM_SIZE,
    };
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
    /// v0.6.8: Fixed total heist cut `(soldier_id, total_cut)` assigned when picking the squad.
    /// Half paid upfront (minus prep credit) in Dirty Cash; second half paid in Dirty Cash on win!
    pub(crate) crew_cuts: Vec<(u32, u64)>,
}

/// v0.6.8: Base cash reward for a High-Profile Heist (used to fix two-half crew cuts at launch).
pub(crate) const fn heist_base_reward(op: HighRiskOp) -> u64 {
    match op {
        HighRiskOp::Yacht => YACHT_REWARD_CASH as u64,
        HighRiskOp::Bank => BANK_REWARD_CASH as u64,
        HighRiskOp::MilitaryJet => JET_REWARD_CASH as u64,
        HighRiskOp::PrisonBreak => PRISON_REWARD_CASH as u64,
        HighRiskOp::Skyfall => crate::skyfall::SKYFALL_PART2_REWARD_CASH as u64,
        HighRiskOp::DebtCeiling => crate::debt_ceiling::DEBT_CEILING_REWARD_CLEAN,
    }
}

pub(crate) const fn heist_op_slot(op: HighRiskOp) -> usize {
    match op {
        HighRiskOp::Yacht => 0,
        HighRiskOp::MilitaryJet => 1,
        HighRiskOp::Bank => 2,
        HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => 3,
    }
}

/// v0.6.8: Fixes each selected squad member's total Big Heist cut proportionally by their `cut_pct`
/// out of a 30% crew pool (rounded to $100) so the player sees exact cuts on launch & soldier pages!
pub(crate) fn compute_heist_crew_cuts(op: HighRiskOp, squad: &[(u32, u8)]) -> Vec<(u32, u64)> {
    if squad.is_empty() {
        return Vec::new();
    }
    let crew_pool = (heist_base_reward(op) * 30) / 100;
    let weight_sum: u64 = squad.iter().map(|&(_, c)| (c as u64).max(5)).sum();
    squad
        .iter()
        .map(|&(id, c)| {
            let raw = (crew_pool * (c as u64).max(5)) / weight_sum.max(1);
            let rounded = ((raw + 50) / 100) * 100;
            (id, rounded.max(1_000))
        })
        .collect()
}

/// v0.6.8: Computes the Big Heist launch advance `(total_first_half, prep_credited, advance_due)`.
/// Money already spent on prep (bribes, training, equipment) counts toward the upfront first half
/// up to `total_first_half`, so the boss NEVER pays twice!
pub(crate) fn compute_heist_launch_advance(cuts: &[(u32, u64)], prep_spent: u64) -> (u64, u64, u64) {
    let first_half: u64 = cuts.iter().map(|&(_, c)| c / 2).sum();
    let prep_credit = prep_spent.min(first_half);
    let advance_due = first_half.saturating_sub(prep_credit);
    (first_half, prep_credit, advance_due)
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
    /// v0.6.0: persisted CB69 anchorage (x, y) — defaults to `YACHT_ANCHOR` off Ocean Beach.
    pub(crate) yacht_anchor_xy: Option<(i32, i32)>,
    /// v0.6.0 / v0.6.5: Yacht deck radio, selected station index & Scuba Gear toggles.
    pub(crate) yacht_radio_on: bool,
    pub(crate) yacht_radio_station: u8,
    pub(crate) yacht_scuba_on: bool,
    /// v0.6.0: Boat Armory custom loadout (2 Big Arms + 1 Small Arm).
    pub(crate) armory_big1: u8,
    pub(crate) armory_big2: u8,
    pub(crate) armory_small: u8,
    /// v0.6.4: Leonida Reserve Bank Heist (unlocks Specialist #4: The Accountant).
    pub(crate) bank_unlock_notified: bool,
    pub(crate) bank_accepted: bool,
    pub(crate) bank_vault_intel: bool,
    pub(crate) bank_elite_trained: bool,
    pub(crate) bank_getaway_ready: bool,
    pub(crate) bank_heist_done: bool,
    /// v0.6.4: Scripted Prison Break Heist (unlocks Specialist #5: The Lawyer).
    pub(crate) prison_break_available: bool,
    pub(crate) prison_break_heli_rig: bool,
    pub(crate) prison_break_guard_intel: bool,
    pub(crate) prison_break_done: bool,
    pub(crate) prison_break_captive_id: Option<u32>,
    pub(crate) prison_break_captive_name: String,
    /// v0.6.8: Money spent on prep per High-Profile Heist (`[Yacht, Jet, Bank, PrisonBreak]`),
    /// credited toward the squad's upfront first-half advance on launch!
    pub(crate) prep_spent: [u64; 4],
}

impl HeistState {
    pub(crate) fn anchor_vec(&self) -> Vec3 {
        match self.yacht_anchor_xy {
            Some((x, y)) => Vec3::new(x as f32, y as f32, YACHT_ANCHOR.z),
            None => YACHT_ANCHOR,
        }
    }

    pub(crate) fn big_arm_1(&self) -> BigArmCategory {
        // Default 0 encodes as AssaultRifle(1) when unset? Wait: keep explicit defaults via helper!
        BigArmCategory::from_u8(self.armory_big1)
    }

    pub(crate) fn big_arm_2(&self) -> BigArmCategory {
        BigArmCategory::from_u8(if self.armory_big1 == self.armory_big2 {
            (self.armory_big1 + 1) % 4
        } else {
            self.armory_big2
        })
    }

    pub(crate) fn small_arm(&self) -> SmallArmVariant {
        SmallArmVariant::from_u8(self.armory_small)
    }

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
        if self.yacht_radio_on { flags |= 1 << 13; }
        if self.yacht_scuba_on { flags |= 1 << 14; }
        if self.bank_unlock_notified { flags |= 1 << 15; }
        if self.bank_accepted { flags |= 1 << 16; }
        if self.bank_vault_intel { flags |= 1 << 17; }
        if self.bank_elite_trained { flags |= 1 << 18; }
        if self.bank_getaway_ready { flags |= 1 << 19; }
        if self.bank_heist_done { flags |= 1 << 20; }
        if self.prison_break_available { flags |= 1 << 21; }
        if self.prison_break_heli_rig { flags |= 1 << 22; }
        if self.prison_break_guard_intel { flags |= 1 << 23; }
        if self.prison_break_done { flags |= 1 << 24; }
        let act = match &self.active_op {
            Some(a) => {
                let ids: Vec<String> = a
                    .soldier_ids
                    .iter()
                    .map(|id| {
                        if let Some(&(_, cut)) = a.crew_cuts.iter().find(|&&(cid, _)| cid == *id) {
                            format!("{id}={cut}")
                        } else {
                            format!("{id}")
                        }
                    })
                    .collect();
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
        let (ax, ay) = self.yacht_anchor_xy.unwrap_or((YACHT_ANCHOR.x as i32, YACHT_ANCHOR.y as i32));
        let cap_id = self.prison_break_captive_id.unwrap_or(0);
        let cap_name: String = self
            .prison_break_captive_name
            .chars()
            .map(|c| match c {
                '|' | ':' | '\n' | '\r' => ' ',
                _ => c,
            })
            .collect();
        format!(
            "{flags}|{}|{act}|{}|{ax},{ay},{},{},{},{}|{cap_id}:{cap_name}|{},{},{},{}",
            self.yacht_approach.to_u8(),
            preps.join(";"),
            self.armory_big1,
            self.armory_big2,
            self.armory_small,
            self.yacht_radio_station,
            self.prep_spent[0],
            self.prep_spent[1],
            self.prep_spent[2],
            self.prep_spent[3],
        )
    }

    pub(crate) fn decode(s: &str) -> Self {
        let mut parts = s.splitn(7, '|');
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
            let mut soldier_ids: Vec<u32> = Vec::new();
            let mut crew_cuts: Vec<(u32, u64)> = Vec::new();
            for tok in p.next().unwrap_or("").split(',').filter(|t| !t.is_empty()) {
                if let Some((is, cs)) = tok.split_once('=') {
                    if let (Ok(id), Ok(cut)) = (is.parse::<u32>(), cs.parse::<u64>()) {
                        soldier_ids.push(id);
                        crew_cuts.push((id, cut));
                    }
                } else if let Ok(id) = tok.parse::<u32>() {
                    soldier_ids.push(id);
                }
            }
            if soldier_ids.is_empty() {
                return None;
            }
            Some(ActiveHighRiskOp {
                op,
                soldier_ids,
                started_min,
                complete_at_min,
                crew_cuts,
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
        let mut yacht_anchor_xy = None;
        let mut armory_big1 = BigArmCategory::AssaultRifle as u8;
        let mut armory_big2 = BigArmCategory::Sniper as u8;
        let mut armory_small = SmallArmVariant::HeavyPistol as u8;
        let mut yacht_radio_station = 0u8;
        if let Some(ext) = parts.next() {
            let mut ex = ext.split(',');
            if let (Some(ax), Some(ay)) = (
                ex.next().and_then(|v| v.parse::<i32>().ok()),
                ex.next().and_then(|v| v.parse::<i32>().ok()),
            ) {
                if ax != YACHT_ANCHOR.x as i32 || ay != YACHT_ANCHOR.y as i32 {
                    yacht_anchor_xy = Some((ax, ay));
                }
            }
            if let Some(b1) = ex.next().and_then(|v| v.parse::<u8>().ok()) {
                armory_big1 = b1 % 4;
            }
            if let Some(b2) = ex.next().and_then(|v| v.parse::<u8>().ok()) {
                armory_big2 = b2 % 4;
            }
            if let Some(sm) = ex.next().and_then(|v| v.parse::<u8>().ok()) {
                armory_small = sm % 3;
            }
            if let Some(rs) = ex.next().and_then(|v| v.parse::<u8>().ok()) {
                yacht_radio_station = rs;
            }
        }
        let mut prison_break_captive_id = None;
        let mut prison_break_captive_name = String::new();
        if let Some(pb) = parts.next() {
            let mut it = pb.splitn(2, ':');
            if let Some(id) = it.next().and_then(|v| v.parse::<u32>().ok()) {
                if id > 0 {
                    prison_break_captive_id = Some(id);
                }
            }
            if let Some(nm) = it.next() {
                prison_break_captive_name = String::from(nm);
            }
        }
        let mut prep_spent = [0u64; 4];
        if let Some(ps) = parts.next() {
            for (i, tok) in ps.split(',').take(4).enumerate() {
                prep_spent[i] = tok.parse::<u64>().unwrap_or(0);
            }
        }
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
            yacht_anchor_xy,
            yacht_radio_on: flags & (1 << 13) != 0,
            yacht_radio_station,
            yacht_scuba_on: flags & (1 << 14) != 0,
            armory_big1,
            armory_big2,
            armory_small,
            bank_unlock_notified: flags & (1 << 15) != 0,
            bank_accepted: flags & (1 << 16) != 0,
            bank_vault_intel: flags & (1 << 17) != 0,
            bank_elite_trained: flags & (1 << 18) != 0,
            bank_getaway_ready: flags & (1 << 19) != 0,
            bank_heist_done: flags & (1 << 20) != 0,
            prison_break_available: flags & (1 << 21) != 0,
            prison_break_heli_rig: flags & (1 << 22) != 0,
            prison_break_guard_intel: flags & (1 << 23) != 0,
            prison_break_done: flags & (1 << 24) != 0,
            prison_break_captive_id,
            prison_break_captive_name,
            prep_spent,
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

    pub(crate) fn bank_preps_done(&self) -> usize {
        self.bank_vault_intel as usize + self.bank_elite_trained as usize + self.bank_getaway_ready as usize
    }

    pub(crate) fn jet_preps_done(&self) -> usize {
        self.jet_inside_man as usize + self.jet_elite_trained as usize + self.jet_radar_jammed as usize
    }

    pub(crate) fn yacht_ready_to_launch(&self) -> bool {
        !self.yacht_owned && self.yacht_accepted && self.yacht_preps_done() == 3 && self.active_op.is_none()
    }

    pub(crate) fn bank_ready_to_launch(&self) -> bool {
        self.bank_accepted && self.bank_preps_done() == 3 && self.active_op.is_none()
    }

    pub(crate) fn jet_ready_to_launch(&self) -> bool {
        !self.jet_owned && self.jet_accepted && self.jet_preps_done() == 3 && self.active_op.is_none()
    }

    pub(crate) fn prison_ready_to_launch(&self) -> bool {
        self.prison_break_available && self.active_op.is_none()
    }
}

// -------------------------------------------------------------------------------------------------
// Pure Unlock, Seating, Odds & High-Risk Resolution Logic (Unit-Tested)
// -------------------------------------------------------------------------------------------------

pub(crate) fn is_yacht_unlocked(soldiers: usize, successful_ops: u32, force: bool) -> bool {
    force || (soldiers >= YACHT_MIN_SOLDIERS && successful_ops >= YACHT_MIN_WINS)
}

pub(crate) fn is_bank_unlocked(soldiers: usize, successful_ops: u32, force: bool) -> bool {
    force || (soldiers >= BANK_MIN_SOLDIERS && successful_ops >= BANK_MIN_WINS)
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

/// Success odds for The Yacht Job (genuinely high-risk: base 22%, max 80%, or 86% with Soviet).
pub(crate) fn yacht_odds(heist: &HeistState, upgrades: &Upgrades, morale: u8) -> u32 {
    yacht_odds_with(heist, upgrades, morale, &SpecialistsState::default())
}

pub(crate) fn yacht_odds_with(heist: &HeistState, upgrades: &Upgrades, morale: u8, specs: &SpecialistsState) -> u32 {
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
    odds += specs.heist_odds_bonus();
    let cap = if specs.soviet_hired { 86 } else { 80 };
    odds.clamp(15, cap) as u32
}

/// Success odds for the Military Jet Heist (even higher risk: base 15%, max 78%, or 84% with Soviet).
pub(crate) fn jet_odds(heist: &HeistState, upgrades: &Upgrades, morale: u8) -> u32 {
    jet_odds_with(heist, upgrades, morale, &SpecialistsState::default())
}

pub(crate) fn jet_odds_with(heist: &HeistState, upgrades: &Upgrades, morale: u8, specs: &SpecialistsState) -> u32 {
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
    odds += specs.heist_odds_bonus();
    let cap = if specs.soviet_hired { 84 } else { 78 };
    odds.clamp(12, cap) as u32
}

/// v0.6.4: Success odds for Leonida Reserve Bank Heist (base 18%, max 79%, or 85% with Soviet).
pub(crate) fn bank_odds_with(heist: &HeistState, upgrades: &Upgrades, morale: u8, specs: &SpecialistsState) -> u32 {
    let mut odds = 18i32;
    if heist.bank_vault_intel {
        odds += 16;
    }
    if heist.bank_elite_trained {
        odds += 18;
    }
    if heist.bank_getaway_ready {
        odds += 15;
    }
    odds += (upgrades.armory as i32) * 2 + (upgrades.intel as i32) * 2;
    odds += favours::morale_odds_bonus(morale);
    odds += specs.heist_odds_bonus();
    let cap = if specs.soviet_hired { 85 } else { 79 };
    odds.clamp(14, cap) as u32
}

/// v0.6.4: Success odds for Prison Break Heist — integrates Sgt. Kovacs's +15% Dirty Cop inside bonus!
pub(crate) fn prison_break_odds_with(heist: &HeistState, upgrades: &Upgrades, morale: u8, specs: &SpecialistsState) -> u32 {
    let mut odds = 38i32;
    if heist.prison_break_heli_rig {
        odds += 14;
    }
    if heist.prison_break_guard_intel {
        odds += 12;
    }
    if specs.dirty_cop_hired {
        odds += specs.prison_break_bonus_pct.max(specialists::DIRTY_COP_PRISON_BREAK_BONUS_PCT) as i32;
    }
    odds += (upgrades.armory as i32) * 2 + (upgrades.intel as i32) * 2;
    odds += favours::morale_odds_bonus(morale);
    odds += specs.heist_odds_bonus();
    odds.clamp(20, 88) as u32
}

/// v0.6.4: Pure check deciding whether a veteran Elite soldier (`>= 3` ops) gets captured & locked
/// inside Leonida State Penitentiary after an operation (triggering the Prison Break Heist!).
pub(crate) fn should_trigger_elite_prison_capture(st: &ModState, seed: u64) -> Option<u32> {
    // v1.0.0-beta.43: Elites queue up in the pen (up to `PEN_MAX`); not while the boss is inside.
    if st.prison_break_scene.is_some() || crate::papergram::pen_count(st) >= PEN_MAX || st.elite_arrest_pct == 0 {
        return None;
    }
    if st.heist.active_op.as_ref().is_some_and(|a| a.op == HighRiskOp::PrisonBreak) {
        return None;
    }
    let eligible: Vec<u32> = st
        .soldiers
        .iter()
        .filter(|s| {
            matches!(s.status, SoldierStatus::Available)
                && (s.elite || s.elite_ops != 0)
                && s.missions_done >= ELITE_CAPTURE_MIN_OPS
        })
        .map(|s| s.id)
        .collect();
    if eligible.is_empty() {
        return None;
    }
    let roll = mix64(seed ^ 0x9121_504B) % 100;
    if roll >= u64::from(st.elite_arrest_pct) {
        return None;
    }
    let pick = (mix64(seed ^ 0x5EED_B2EA) as usize) % eligible.len();
    Some(eligible[pick])
}

/// Locks the chosen Elite soldier in max-security at Leonida State Penitentiary (`bail_cost: 0`),
/// activates the Prison Break Heist, and delivers an urgent SMS in `Crew -> Inbox` (`auto_open_inbox`).
pub(crate) fn trigger_elite_prison_capture(st: &mut ModState, captive_id: u32) -> Option<String> {
    let idx = st.soldiers.iter().position(|s| s.id == captive_id)?;
    let name = st.soldiers[idx].codename.clone();
    st.soldiers[idx].status = SoldierStatus::Imprisoned { bail_cost: 0 };
    if st.heist.prison_break_available && st.heist.prison_break_captive_id.is_some() {
        // v1.0.0-beta.43: joins the breakout queue behind the current captive.
        let n = crate::papergram::pen_count(st);
        specialists::push_inbox(
            st,
            "Operations Desk",
            1,
            format!(
                "URGENT: Marshals grabbed your {} too. That's {n} of ours in Leonida State Penitentiary, no bail. Send the boys or lead it yourself.",
                format_elite_name(&name)
            ),
            specialists::MsgAction::OpenHeists,
        );
        crate::news::on_elite_arrest(st, &name);
        st.push_log(format!("[PRISON BREAK] {} also locked in Leonida State Penitentiary ({n} waiting).", format_elite_name(&name)));
        return Some(name);
    }
    st.heist.prison_break_available = true;
    st.heist.prison_break_captive_id = Some(captive_id);
    st.heist.prison_break_captive_name = name.clone();
    st.heist.prison_break_heli_rig = false;
    st.heist.prison_break_guard_intel = false;
    st.auto_open_inbox = true;
    specialists::push_inbox(
        st,
        "Operations Desk",
        1,
        format!(
            "URGENT: Federal marshals grabbed your {} and transferred them to Leonida State Penitentiary — NO cash bail! Open Heists to prep a Helicopter Prison Break or lead a live chopper drop-in right now!",
            format_elite_name(&name)
        ),
        specialists::MsgAction::OpenHeists,
    );
    crate::news::on_elite_arrest(st, &name);
    st.push_log(format!(
        "[PRISON BREAK] {} locked in Leonida State Penitentiary! Helicopter extraction heist unlocked.",
        format_elite_name(&name)
    ));
    Some(name)
}

/// Debug trigger for `@deidarazika` & headless tests: picks an existing Elite (or promotes/creates one)
/// and triggers the scripted Leonida State Penitentiary capture immediately.
pub(crate) fn debug_trigger_elite_prison_capture(st: &mut ModState) -> String {
    if st.heist.prison_break_available {
        return format!(
            "[Debug] Prison Break already active for {} — open Heists tab!",
            if st.heist.prison_break_captive_name.is_empty() {
                "captured Elite"
            } else {
                st.heist.prison_break_captive_name.as_str()
            }
        );
    }
    let pick_id = st
        .soldiers
        .iter()
        .find(|s| matches!(s.status, SoldierStatus::Available) && (s.elite || s.elite_ops != 0))
        .map(|s| s.id)
        .or_else(|| {
            if let Some(s) = st.soldiers.iter_mut().find(|s| matches!(s.status, SoldierStatus::Available)) {
                s.elite = true;
                s.missions_done = s.missions_done.max(ELITE_CAPTURE_MIN_OPS);
                Some(s.id)
            } else {
                None
            }
        })
        .unwrap_or_else(|| {
            let id = st.next_id.max(1);
            st.next_id = id + 1;
            st.soldiers.push(Soldier {
                id,
                codename: String::from("Vex-07"),
                elite: true,
                combat: 9,
                stealth: 8,
                driving: 7,
                cut_pct: 14,
                model_hash: gang_model_hash(id as u64 ^ 0x777),
                look: Vec::new(),
                missions_done: ELITE_CAPTURE_MIN_OPS,
                status: SoldierStatus::Available,
                elite_ops: ELITE_OP_YACHT,
                pending_heist_cut: 0,
            });
            id
        });
    match trigger_elite_prison_capture(st, pick_id) {
        Some(name) => format!(
            "[Debug] {} captured and locked in Leonida State Penitentiary! Check SYNDICATE OS > Crew > Messages & Heists tab.",
            format_elite_name(&name)
        ),
        None => String::from("[Debug] Could not trigger Prison Break capture."),
    }
}

/// v0.6.7: Always-on Dirty Money Economy — every syndicate heist cash reward lands in Dirty Cash.
pub(crate) fn credit_heist_payout(st: &mut ModState, amount: u64) -> &'static str {
    st.dirty_cash = st.dirty_cash.saturating_add(amount);
    "Dirty Cash"
}

/// Completes the Prison Break Heist (called by BOTH off-screen strike crew win AND live chopper drop-in!),
/// freeing the captured Elite, paying rewards, and unlocking Specialist #5 (The Lawyer)!
pub(crate) fn complete_prison_break_win(st: &mut ModState, cash_reward: u32, rep_reward: u32) -> (String, &'static str) {
    let captive_name = if let Some(cid) = st.heist.prison_break_captive_id.take() {
        if let Some(s) = st.soldiers.iter_mut().find(|s| s.id == cid) {
            s.status = SoldierStatus::Available;
            s.elite = true;
            s.elite_ops |= ELITE_OP_PRISON;
            s.combat = s.combat.saturating_add(1).min(10);
            s.missions_done = s.missions_done.saturating_add(1);
            s.codename.clone()
        } else {
            core::mem::take(&mut st.heist.prison_break_captive_name)
        }
    } else {
        core::mem::take(&mut st.heist.prison_break_captive_name)
    };
    st.heist.prison_break_captive_name.clear();
    st.heist.prison_break_available = false;
    st.heist.prison_break_heli_rig = false;
    st.heist.prison_break_guard_intel = false;
    st.heist.prison_break_done = true;
    // v1.0.0-beta.43: the next Elite in the pen becomes the captive (breakouts one at a time).
    if let Some(next) = st.soldiers.iter().find(|s| matches!(s.status, SoldierStatus::Imprisoned { bail_cost: 0 })) {
        st.heist.prison_break_captive_id = Some(next.id);
        st.heist.prison_break_captive_name = next.codename.clone();
        st.heist.prison_break_available = true;
    }

    st.successful_ops = st.successful_ops.saturating_add(1);
    let bucket = credit_heist_payout(st, cash_reward as u64);
    st.total_earned = st.total_earned.saturating_add(cash_reward as u64);
    st.rep = st.rep.saturating_add(rep_reward);
    specialists::on_prison_break_won(st);
    (
        if captive_name.is_empty() { String::from("your Elite") } else { captive_name },
        bucket,
    )
}

/// v0.6.0: Applies Soviet Connection (-40% time / -35% cost) & Hacker (-35% prep duration)
/// cleanly on top of the base / surviving-Elite-mentored training quote!
pub(crate) fn elite_training_quote_with(
    op: HighRiskOp,
    existing_elites: usize,
    specs: &SpecialistsState,
) -> EliteTrainingQuote {
    let mut q = elite_training_quote(op, existing_elites);
    if q.need_train == 0 {
        return q;
    }
    let (c, d) = specs.apply_soviet_elite_training(q.cost, q.duration_min);
    q.cost = c;
    q.duration_min = specs.apply_prep_duration(d);
    if specs.soviet_hired {
        q.mentored = true;
    }
    q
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
        (HighRiskOp::Bank, true) => (1, 3, 2),
        (HighRiskOp::Bank, false) => (3, 6, 4),
        (HighRiskOp::MilitaryJet, true) => (1, 4, 2),
        (HighRiskOp::MilitaryJet, false) => (4, 8, 4),
        (HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling, true) => (0, 2, 1),
        (HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling, false) => (1, 3, 2),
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
            let base_bail = match op {
                HighRiskOp::MilitaryJet => 12_000,
                HighRiskOp::Bank => 10_000,
                HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => 8_500,
                HighRiskOp::Yacht => 7_500,
            };
            let bail = favours::bail_with_fund(base_bail, fund_on);
            jailed_ids.push((sol.id, bail));
        }
    }

    let (cash_reward, rep_reward, morale_delta) = match (op, succeeded) {
        (HighRiskOp::Yacht, true) => (YACHT_REWARD_CASH, YACHT_REWARD_REP, 12 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::Yacht, false) => (0, 0, -10 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::Bank, true) => (BANK_REWARD_CASH, BANK_REWARD_REP, 14 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::Bank, false) => (0, 0, -12 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::MilitaryJet, true) => (JET_REWARD_CASH, JET_REWARD_REP, 15 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::MilitaryJet, false) => (0, 0, -14 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling, true) => (PRISON_REWARD_CASH, PRISON_REWARD_REP, 14 - (kia_ids.len() as i32) * 2),
        (HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling, false) => (0, 0, -8 - (kia_ids.len() as i32) * 2),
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
        HighRiskOp::Bank => &[
            "Boss, Leonida Reserve Bank downtown just took an armored Federal transfer. Two million sitting behind steel.",
            "Three multi-day preps get us through the vault without losing half the crew.",
            "First, pull Vault Blueprints & a Thermal Drill Rig ($60K base) to crack the main bullion door.",
            "Second, drill six Vault-Breach Elite soldiers ($75K base), and third, rig an Armored Getaway & Traffic Blackout ($50K base).",
            "Sixteen soldiers minimum hit the floor. Expect SWAT rapid response and real casualties.",
            "Pull it off and we haul $2M plus connect with high-level money movers who can scrub hot syndicate bills clean.",
            "That's the blueprint, boss. Open SYNDICATE OS on your phone and head to Heists to give the order whenever you're ready.",
        ],
        HighRiskOp::PrisonBreak => &[
            "Boss, the marshals threw our Elite straight into Leonida State Penitentiary — no cash bail allowed.",
            "We need a tight helicopter extraction straight into the yard before they transfer them out of state.",
            "Two fast preps raise our survival odds: rig a Prison Chopper Extraction Rig ($100K) and buy Guard Shift Intel ($85K).",
            "Eight soldiers minimum for the air assault — or you can lead the live chopper drop-in yourself right over the compound.",
            "Pull them out alive and we keep our veteran, boost crew morale, and earn serious legal firepower in Leonida.",
            "Every hour counts, boss. Open SYNDICATE OS on your phone and head to Heists to give the order right now.",
            "Open your phone and hit Heists to give the order whenever you're ready to break them out.",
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
        HighRiskOp::Skyfall => &[
            "Boss, we've got the Lazer, Viktor, C. Leek, and our Private Jet. We're ready for the ultimate move: owning a U.S. Senator.",
            "Part 1: Before we pull anything in Leonida airspace, we have to cripple Mile Zero Air Station's fighter wing.",
            "You have two routes: pay Viktor to train your soldiers in jet flight — giving us a permanent Jet Crew & Jet Diversion — or fly the Lazer yourself for a bigger cut.",
            "Warning: if your P-996 LAZER gets destroyed during Part 1, it's gone for good and you'll have to steal another!",
            "Part 2 is strictly hands-on: Pilot Vega flies you and crew in our Private Jet into VCIA under C. Leek's clearance to pick up Senator Armstrong.",
            "At 420 meters over your Drop Zone, we hit him with the flight recording and Leek's terabyte drive, arm a sticky bomb in the cabin, bail out on chutes, and blow the jet midair!",
            "That's Operation Skyfall, boss. Open SYNDICATE OS -> Heists to pick your Part 1 route and pin your VCIA apron & Drop Zone!",
        ],
        HighRiskOp::DebtCeiling => &[
            "Boss, the tech billionaire from the Yacht Job moved his credit & debt data centers into low orbit — with zero backups.",
            "C. Leek found the satellite. If we blow it out of the sky, half of Leonida's debt vanishes overnight — and so do Elena's shell loans.",
            "Three preps: Viktor upgrades your P-996 LAZER for stratospheric flight & long-range missiles, Elena opens shell loans, and Leek locks the pass.",
            "You fly this one yourself. Part 1: stay below 320m in a downtown Vice City dogfight — climb too early and more jets scramble.",
            "Part 2: once they're down, climb straight into the stars. Stock Lazers stall at 850m while you lock onto the satellite and fire.",
            "Part 3: dive back through elite jets and a tank battalion rushing Wild Hog. Clear every jet before landing — Kovacs can't touch this heat.",
            "Pull it off for $3.5M clean loan cash, a permanent High-Altitude Lazer, a friendlier city, and shop discounts across Leonida!",
        ],
    }
}

pub(crate) fn briefing_intro(op: HighRiskOp, beat: u8) -> &'static str {
    match (op, beat) {
        (HighRiskOp::Yacht, 0) => "Boss, a tech billionaire moored a luxury yacht off Ocean Beach. Vault, helipad, the works.",
        (HighRiskOp::Yacht, 1) => "We need to pick how we hit the hull: fast speedboat raid or drop straight in by sea helicopter.",
        (HighRiskOp::Yacht, 2) => "Three preps: approach craft, train an elite unit, and bribe Harbor Patrol to kill their transponder.",
        (HighRiskOp::Yacht, _) => "Twelve soldiers committed, real gunfire, real risk. You want us to open the Yacht Job board?",
        (HighRiskOp::Bank, 0) => "Boss, Leonida Reserve Bank is holding $2M in fresh reserve notes. Biggest cash score in Vice City.",
        (HighRiskOp::Bank, 1) => "We need thermal vault drills ($60K), six Vault-Breach Elites ($75K), and a traffic blackout ($50K).",
        (HighRiskOp::Bank, 2) => "Sixteen soldiers hit the lobby and vault. Expect heavy fire — and hot bills that need serious laundering.",
        (HighRiskOp::Bank, _) => "Pull it off for $2M and serious financial contacts. Ready to open the Reserve Bank board?",
        (HighRiskOp::PrisonBreak, 0) => "Our Elite is locked inside Leonida State Penitentiary with zero bail. Only a chopper gets them out.",
        (HighRiskOp::PrisonBreak, 1) => "Stage an extraction chopper rig and guard shift intel — eight soldiers or lead the drop-in yourself.",
        (HighRiskOp::PrisonBreak, 2) => "Penitentiary roofs are crawling with guards and towers. Hit fast and clear the fence at full throttle.",
        (HighRiskOp::PrisonBreak, _) => "Ready to green-light the Leonida State Penitentiary helicopter breakout?",
        (HighRiskOp::MilitaryJet, 0) => "Boss, our contact at Mile Zero spotted an unlocked P-996 LAZER on the tarmac. Biggest score yet.",
        (HighRiskOp::MilitaryJet, 1) => "SAM batteries and base security mean we need an inside man, keycards, and a full radar jammer.",
        (HighRiskOp::MilitaryJet, 2) => "Twenty soldiers minimum, elite air-raid training, and expect losses even if we pull it off.",
        (HighRiskOp::MilitaryJet, _) => "If we pull it off, that fighter jet is ours at Wild Hog Airfield. Do we green-light the Military Jet?",
        (HighRiskOp::Skyfall, 0) => "Boss, we've got every piece on the board. Time to put Senator Armstrong permanently on our payroll.",
        (HighRiskOp::Skyfall, 1) => "Part 1: Wipe out Mile Zero's fighters — Send a Soldier (trained pilot) or fly the Lazer yourself (lose the Lazer here and ownership is revoked!).",
        (HighRiskOp::Skyfall, 2) => "Part 2: Board our Private Jet to VCIA, snatch Senator Armstrong midair with a cabin sticky bomb & chutes, and make him fold at your Drop Zone!",
        (HighRiskOp::Skyfall, _) => "Pull off Operation Skyfall for $3M, 6-star immunity, and international ops. Ready to open the Skyfall board?",
        (HighRiskOp::DebtCeiling, 0) => "Boss, the Yacht Job billionaire put Leonida's debt servers in orbit with zero backups. Leek found the satellite.",
        (HighRiskOp::DebtCeiling, 1) => "Viktor upgrades your Lazer for the stratosphere & long-range missiles, and Elena lines up shell-company loans.",
        (HighRiskOp::DebtCeiling, 2) => "Low dogfight over Vice City, climb into the stars to kill the satellite, then defend Wild Hog & land!",
        (HighRiskOp::DebtCeiling, _) => "Pull it off for $3.5M clean, a permanent High-Altitude Lazer, friendlier locals & Leonida discounts. Open the board?",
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
        (HighRiskOp::Bank, 0) => &[
            DialogueChoice {
                label: "How much cash is in that vault?",
                boss_jason: "How much are we talking — and how hot are the serial numbers?",
                boss_lucia: "Give me the number. Is that vault worth SWAT breathing down our necks?",
                mgr_reply: "$3.2 million in reserve notes — hot money, sure, but word is an offshore accountant is watching our move.",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "What's the vault security like?",
                boss_jason: "Time locks, silent alarms, armored glass — how do we crack it?",
                boss_lucia: "How thick is that door? I'm not sitting in a lobby waiting on NOOSE.",
                mgr_reply: "Vault blueprints & thermal drill rig ($180K) cut breach time in half (+16% odds).",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Bank, 1) => &[
            DialogueChoice {
                label: "Ask about Vault-Breach Elites",
                boss_jason: "Twelve specialists is a big investment. Worth it?",
                boss_lucia: "Our crew can shoot, why drill twelve Vault-Breach Elites?",
                mgr_reply: "Controlled demolitions and crowd containment (+18% odds) — and surviving Elites keep their specialty forever.",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Ask about Armored Getaway",
                boss_jason: "Downtown bridges bottleneck fast once the alarm trips.",
                boss_lucia: "How do sixteen soldiers vanish out of downtown without getting boxed in?",
                mgr_reply: "$160K buys armored vans and a traffic-light blackout across six blocks (+15% odds).",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Bank, 2) => &[
            DialogueChoice {
                label: "What happens to the hot cash?",
                boss_jason: "Three million in hot bills paints a target on our backs.",
                boss_lucia: "Dirty cash spends fine on gang gear, right? What about our bank?",
                mgr_reply: "Spends straight on gang gear anytime — and pull this off, an elite accountant will clean it straight into BuckMe.",
                next_beat: 3,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Got it - let's decide",
                boss_jason: "Sounds solid. Let's make the call.",
                boss_lucia: "I'm ready. Let's call it.",
                mgr_reply: "Say go, boss, and we open the Leonida Reserve Bank board.",
                next_beat: 3,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Bank, _) => &[
            DialogueChoice {
                label: "ACCEPT: Open Reserve Bank Heist",
                boss_jason: "We're hitting the Reserve. Open the board and pull over.",
                boss_lucia: "Let's empty that vault. Open the board and drop us off!",
                mgr_reply: "Yes boss! Leonida Reserve Bank Heist is live in Heists. Pulling over now.",
                next_beat: 3,
                action: DialogueAction::AcceptOp,
            },
            DialogueChoice {
                label: "MAYBE LATER: Drop me off",
                boss_jason: "Not yet. Give me time to prep funds and crew. Pull over.",
                boss_lucia: "Hold off for now — keep the blueprints warm and pull over.",
                mgr_reply: "Got it, boss. Call Meet up with Managers whenever you want to hit the Reserve.",
                next_beat: 3,
                action: DialogueAction::DeferOp,
            },
        ],
        (HighRiskOp::Skyfall, 0) => &[
            DialogueChoice {
                label: "Why hit Mile Zero's jets first?",
                boss_jason: "Why pick a fight with Mile Zero before touching the Senator?",
                boss_lucia: "We really need to wipe out the base's fighters first?",
                mgr_reply: "If we snatch a sitting U.S. Senator over VCIA, Mile Zero scrambles Lazers in sixty seconds. Ground them first — via Viktor's Jet Crew or flying solo.",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "Tell me about the Jet Crew option",
                boss_jason: "Viktor can actually teach our people to fly a Lazer?",
                boss_lucia: "A permanent syndicate fighter squadron? Talk to me.",
                mgr_reply: "Costs serious money and days, and rookies can blow it at first — but trained pilots become a permanent Jet Crew & Jet Diversion forever!",
                next_beat: 1,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Skyfall, 1) => &[
            DialogueChoice {
                label: "What happens on the Private Jet?",
                boss_jason: "Walk me through the VCIA pickup and midair drop.",
                boss_lucia: "We're blowing up our own jet midair with a Senator inside?!",
                mgr_reply: "Vega flies our Nimbus into VCIA, Armstrong climbs aboard thinking it's his charter, we arm the cabin sticky bomb at 420 m, push him out with a chute, and blow the plane!",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
            DialogueChoice {
                label: "What do we get from Senator Armstrong?",
                boss_jason: "What's a terrified Senator worth on our payroll?",
                boss_lucia: "Make it worth a ten-million-dollar jet.",
                mgr_reply: "6-Star federal immunity, unlocked International Operations (+25% payouts), Customs laundering shield, and NOOSE air interference — just pay his $50K clean retainer!",
                next_beat: 2,
                action: DialogueAction::Continue,
            },
        ],
        (HighRiskOp::Skyfall, _) => &[
            DialogueChoice {
                label: "ACCEPT: Open Operation Skyfall",
                boss_jason: "Let's own Leonida from the top down. Open the Skyfall board and pull over.",
                boss_lucia: "A Senator jumping out of a burning jet? Sign me up — pull over!",
                mgr_reply: "Operation Skyfall board is live in Heists! Pick your Part 1 route and pin your VCIA apron & Drop Zone on SYNDICATE OS.",
                next_beat: 3,
                action: DialogueAction::AcceptOp,
            },
            DialogueChoice {
                label: "MAYBE LATER: Pull over",
                boss_jason: "Give me a bit to prep the crew first. Pull over.",
                boss_lucia: "Not just yet — keep the dossier warm and pull over.",
                mgr_reply: "No rush, boss. Call Meet up with Managers anytime to review Operation Skyfall.",
                next_beat: 3,
                action: DialogueAction::DeferOp,
            },
        ],
        (HighRiskOp::DebtCeiling, _) => &[
            DialogueChoice {
                label: "ACCEPT: Open Operation Clear Sky",
                boss_jason: "Wipe Leonida's debt from the edge of space? Tell Viktor to strip the Lazer's ceiling and pull over.",
                boss_lucia: "Blowing up a billionaire's satellite for the whole city? Open the Clear Sky board and pull over!",
                mgr_reply: "Operation Clear Sky is live in Heists! Start Viktor's Lazer Upgrade, Elena's Shell Loans & Leek's Telemetry.",
                next_beat: 3,
                action: DialogueAction::AcceptOp,
            },
            DialogueChoice {
                label: "MAYBE LATER: Pull over",
                boss_jason: "Let me check our bankroll first. Pull over.",
                boss_lucia: "Hold the orbital window for now — pull over.",
                mgr_reply: "Copy that, boss. Call the Manager SUV anytime to review Operation Clear Sky.",
                next_beat: 3,
                action: DialogueAction::DeferOp,
            },
        ],
        (HighRiskOp::PrisonBreak, _) => &[
            DialogueChoice {
                label: "ACCEPT: Green-light Prison Break",
                boss_jason: "We don't leave our people behind. Prep the chopper and pull over.",
                boss_lucia: "Nobody keeps my crew in Leonida Pen. Open the board and pull over!",
                mgr_reply: "On it, boss! Check Heists to launch the strike crew or lead the chopper drop-in yourself.",
                next_beat: 3,
                action: DialogueAction::AcceptOp,
            },
            DialogueChoice {
                label: "MAYBE LATER: Pull over",
                boss_jason: "Hold on, I need gear first. Pull over.",
                boss_lucia: "Give me five minutes to gear up. Pull over.",
                mgr_reply: "The Prison Break board stays ready in Heists whenever you're armed up.",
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

/// v0.6.0 / v0.6.5: Active Yacht + Fleet Convoy relocation.
/// When the Calder CB69 is spawned in-world, `sailing == true` and Capt. Briggs actively pilots the
/// CB69 across open water via `TASK_BOAT_MISSION`! Instant warp happens ONLY on `Skip Transit`!
#[derive(Clone, Debug)]
pub(crate) struct YachtTransit {
    pub(crate) target: Vec3,
    pub(crate) arrive_at_ms: u64,
    pub(crate) boss_aboard: bool,
    pub(crate) beach_pickup_xy: Option<(f32, f32)>,
    pub(crate) sailing: bool,
    pub(crate) last_sail_order_ms: u64,
    pub(crate) prev_yacht_pos: Option<Vec3>,
    pub(crate) stuck_since_ms: u64,
}

/// v0.6.0: Shore shuttle speedboat (Beach Auto-Pickup for boss OR Soldier Shore Shuttle).
pub(crate) struct YachtShuttle {
    pub(crate) boat: Option<ScriptHandle>,
    pub(crate) driver: Option<ScriptHandle>,
    pub(crate) passenger: Option<ScriptHandle>,
    pub(crate) blip: Option<Blip>,
    pub(crate) dest: Vec3,
    pub(crate) for_boss: bool,
    pub(crate) started_ms: u64,
    pub(crate) last_order_ms: u64,
    pub(crate) settled: bool,
}

/// Pure transit ETA for relocating the CB69 convoy (ms): 10 s minimum, ~40 m/s sea cruise, max 45 s.
pub(crate) fn yacht_transit_ms(dist_m: f32) -> u64 {
    let secs = (dist_m / 45.0).clamp(10.0, 45.0);
    (secs * 1000.0) as u64
}

/// Pure helper deciding whether a remote/local map waypoint `(ground_z, water_z)` is open water.
/// Distant ocean tiles (> ~150 m) return `water_z = None` AND `ground_z = None` because water grids
/// only stream near the player — treat `ground_z.is_none()` or `ground_z < 0.0` as open ocean!
pub(crate) fn is_open_water_point(ground_z: Option<f32>, water_z: Option<f32>) -> bool {
    match water_z {
        Some(w) => ground_z.is_none_or(|gz| gz < w - 0.8),
        None => ground_z.is_none_or(|gz| gz < 0.0),
    }
}

/// Pure destination solver: if the waypoint is on open water (`is_water`), anchor directly there;
/// if on land/beach (`!is_water`), push the CB69 anchor `115 m` offshore toward the current ocean
/// anchorage and return `Some((wx, wy))` for the automatic Beach Auto-Pickup speedboat!
pub(crate) fn compute_yacht_destination(
    wx: f32,
    wy: f32,
    is_water: bool,
    cur_anchor: (f32, f32),
) -> (Vec3, Option<(f32, f32)>) {
    if is_water {
        return (Vec3::new(wx, wy, YACHT_ANCHOR.z), None);
    }
    let dx = cur_anchor.0 - wx;
    let dy = cur_anchor.1 - wy;
    let d2 = dx * dx + dy * dy;
    let mut len = if d2 > 0.0 { d2 * 0.5 } else { 1.0 };
    if d2 > 0.0 {
        for _ in 0..10 {
            len = 0.5 * (len + d2 / len);
        }
    }
    let len = len.max(1.0);
    let ux = dx / len;
    let uy = dy / len;
    (
        Vec3::new(wx + ux * 115.0, wy + uy * 115.0, YACHT_ANCHOR.z),
        Some((wx, wy)),
    )
}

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
    /// v0.6.0: Fleet convoy vessels moored alongside the CB69 superyacht.
    pub(crate) moored_boat: Option<ScriptHandle>,
    pub(crate) moored_boat_spawned_ms: u64,
    pub(crate) moored_boat_settled: bool,
    pub(crate) moored_jetski: Option<ScriptHandle>,
    pub(crate) moored_jetski_spawned_ms: u64,
    pub(crate) moored_jetski_settled: bool,
    /// v0.6.0: Living yacht deck NPCs — up to 4 idle named soldiers, 2-3 nightclub dancers, & Captain!
    pub(crate) deck_crew: Vec<(u32, ScriptHandle)>,
    pub(crate) deck_dancers: Vec<ScriptHandle>,
    pub(crate) captain: Option<ScriptHandle>,
    pub(crate) deck_populated: bool,
    /// v0.6.0: Active convoy relocation & shore shuttle (Beach Auto-Pickup / Soldier Shore Shuttle).
    pub(crate) transit: Option<YachtTransit>,
    pub(crate) shuttle: Option<YachtShuttle>,
    pub(crate) last_beach_pickup_ms: u64,
    pub(crate) scuba_applied: bool,
    /// v0.6.5: Saved player outfit prior to equipping real GTA VI Scuba Gear (restored on OFF!).
    pub(crate) saved_pre_scuba: Option<crate::scuba::SavedPreScubaOutfit>,
    /// v0.6.5: Cached live GTA VI radio stations for the Yacht Deck Radio picker.
    pub(crate) radio_stations: Vec<viper::audio::RadioStation>,
    pub(crate) radio_applied: bool,
    /// v0.6.5: Verified GTA VI party animation clips `(dict_hash, clip_hash)` probed at runtime.
    pub(crate) anims_probed: bool,
    pub(crate) verified_dance_anims: Vec<(u32, u32)>,
    pub(crate) verified_soldier_anims: Vec<(u32, u32)>,
    pub(crate) last_party_anim_ms: u64,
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
            moored_boat: None,
            moored_boat_spawned_ms: 0,
            moored_boat_settled: false,
            moored_jetski: None,
            moored_jetski_spawned_ms: 0,
            moored_jetski_settled: false,
            deck_crew: Vec::new(),
            deck_dancers: Vec::new(),
            captain: None,
            deck_populated: false,
            transit: None,
            shuttle: None,
            last_beach_pickup_ms: 0,
            scuba_applied: false,
            saved_pre_scuba: None,
            radio_stations: Vec::new(),
            radio_applied: false,
            anims_probed: false,
            verified_dance_anims: Vec::new(),
            verified_soldier_anims: Vec::new(),
            last_party_anim_ms: 0,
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

pub(crate) fn sin_cos(rad: f32) -> (f32, f32) {
    // Pure no_std Taylor approximation (zero `fmodf` dependency, accurate to < 1e-4 on [-pi, pi]).
    let tau = core::f32::consts::TAU;
    let pi = core::f32::consts::PI;
    let k = (rad / tau) as i32 as f32;
    let mut x = rad - k * tau;
    while x > pi { x -= tau; }
    while x < -pi { x += tau; }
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
        HighRiskOp::Bank => is_bank_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked),
        HighRiskOp::MilitaryJet => is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked),
        HighRiskOp::PrisonBreak => st.heist.prison_break_available || st.heist.force_unlocked,
        HighRiskOp::Skyfall => crate::skyfall::evaluate_skyfall_prereqs(&st).all_met(),
        HighRiskOp::DebtCeiling => crate::debt_ceiling::evaluate_prereqs(&st).all_met(),
    };
    if !unlocked {
        let msg = match op {
            HighRiskOp::Yacht => format!(
                "High-Risk Ops unlock at {} soldiers and {} successful ops (now {}/{} soldiers, {}/{} wins).",
                YACHT_MIN_SOLDIERS, YACHT_MIN_WINS, st.soldiers.len(), YACHT_MIN_SOLDIERS, st.successful_ops, YACHT_MIN_WINS
            ),
            HighRiskOp::Bank => format!(
                "Leonida Reserve Bank Heist unlocks at {} soldiers and {} successful ops (now {}/{} soldiers, {}/{} wins).",
                BANK_MIN_SOLDIERS, BANK_MIN_WINS, st.soldiers.len(), BANK_MIN_SOLDIERS, st.successful_ops, BANK_MIN_WINS
            ),
            HighRiskOp::MilitaryJet => format!(
                "Military Jet Heist unlocks at {} soldiers and {} successful ops (now {}/{} soldiers, {}/{} wins).",
                JET_MIN_SOLDIERS, JET_MIN_WINS, st.soldiers.len(), JET_MIN_SOLDIERS, st.successful_ops, JET_MIN_WINS
            ),
            HighRiskOp::PrisonBreak => String::from("No Elite soldier is currently locked in Leonida State Penitentiary."),
            HighRiskOp::Skyfall => format!(
                "Operation Skyfall locked! {}",
                crate::skyfall::evaluate_skyfall_prereqs(&st).missing_summary()
            ),
            HighRiskOp::DebtCeiling => format!(
                "Operation Clear Sky locked! Missing: {}",
                crate::debt_ceiling::evaluate_prereqs(&st).missing_summary()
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

    // 1. Jason or Lucia speaks their chosen line in their distinct colour!
    let (boss_line, boss_role, speaker) = match boss::who(g) {
        Some(Who::Lucia) => (ch.boss_lucia, SpeakerRole::Lucia, "Lucia"),
        _ => (ch.boss_jason, SpeakerRole::Jason, "Jason"),
    };
    if let Ok(me) = g.player() {
        talk::say_role(g, &mut talk, speech_on, &me, speaker, boss_line, boss_role, Priority::High, Mode::Auto);
    }

    // 2. Manager replies in amber gold!
    if let Some((name, h)) = speaker_mgr {
        if let Some(mp) = g.ped_from_handle(h) {
            talk::say_role(g, &mut talk, speech_on, &mp, &name, ch.mgr_reply, SpeakerRole::Manager, Priority::High, Mode::Auto);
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
                HighRiskOp::Bank => st.heist.bank_accepted = true,
                HighRiskOp::MilitaryJet => st.heist.jet_accepted = true,
                HighRiskOp::PrisonBreak => {}
                HighRiskOp::Skyfall => st.skyfall.briefed = true,
                HighRiskOp::DebtCeiling => st.debt_ceiling.briefed = true,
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
    // v0.9.4: Never pull up an ambient Manager SUV meeting while a high-profile heist is live!
    if st.is_high_profile_heist_active() {
        return;
    }
    let Some(mut m) = st.meeting.take() else { return };
    let Ok(me) = g.player() else {
        st.meeting = Some(m);
        return;
    };
    let Ok(me_pos) = me.position() else {
        st.meeting = Some(m);
        return;
    };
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
                            crate::empire::register_owned_vehicle(st, Some(vh));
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
                            talk::say_coordinated_role(g, &mut talk, speech_on, &mp, &name, line, SpeakerRole::Manager, Priority::High, Mode::Auto, true);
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
                            talk::say_coordinated_role(g, &mut talk, speech_on, &mp, &name, line, SpeakerRole::Manager, Priority::High, Mode::Auto, true);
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
        st.heist.prep_spent[heist_op_slot(HighRiskOp::Yacht)] =
            st.heist.prep_spent[heist_op_slot(HighRiskOp::Yacht)].saturating_add(cost as u64);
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
        HighRiskOp::Bank => (st.heist.bank_accepted, BANK_CREW_REQUIRED, PrepKind::BankElite),
        HighRiskOp::MilitaryJet => (st.heist.jet_accepted, JET_CREW_REQUIRED, PrepKind::JetElite),
        HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => return Ok(()),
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
    let quote = elite_training_quote_with(op, existing, &st.specialists);
    if quote.need_train == 0 {
        match op {
            HighRiskOp::Yacht => st.heist.yacht_elite_trained = true,
            HighRiskOp::Bank => st.heist.bank_elite_trained = true,
            HighRiskOp::MilitaryJet => st.heist.jet_elite_trained = true,
            HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => {}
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
    let actual_cost = st.properties.discounted_cost(quote.cost);
    if let Err(msg) = empire::spend(g, &mut st, actual_cost) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.heist.prep_spent[heist_op_slot(op)] =
        st.heist.prep_spent[heist_op_slot(op)].saturating_add(actual_cost as u64);
    // Pick the strongest available untrained soldiers to drill into specialty Elites.
    candidates.sort_by(|&a, &b| st.soldiers[b].combat.cmp(&st.soldiers[a].combat));
    let actual_dur = st.properties.gym_adjusted_duration(quote.duration_min);
    let complete_at = now_min + actual_dur;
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
    let span = fmt_game_span(actual_dur);
    st.push_log(format!(
        "[HIGH-RISK] Drilling {} soldier(s) for {} ({}, ~{}){mentor_tag}",
        quote.need_train,
        op.specialty_label(),
        fmt_money(actual_cost as u64),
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
            fmt_money(actual_cost as u64)
        ),
    )
}

pub(crate) fn buy_prep_step(g: &Game<'_>, state: &core::cell::RefCell<ModState>, op: HighRiskOp, step: u8) -> Result<()> {
    let mut st = state.borrow_mut();
    let (accepted, done, cost, dur_min, prep_kind) = match (op, step) {
        (HighRiskOp::Yacht, 3) => (st.heist.yacht_accepted, st.heist.yacht_patrol_bribed, COST_YACHT_BRIBE, PREP_YACHT_BRIBE_MIN, PrepKind::YachtBribe),
        (HighRiskOp::Bank, 1) => (st.heist.bank_accepted, st.heist.bank_vault_intel, COST_BANK_INTEL, PREP_BANK_INTEL_MIN, PrepKind::BankVaultIntel),
        (HighRiskOp::Bank, 3) => (st.heist.bank_accepted, st.heist.bank_getaway_ready, COST_BANK_GETAWAY, PREP_BANK_GETAWAY_MIN, PrepKind::BankGetaway),
        (HighRiskOp::MilitaryJet, 1) => (st.heist.jet_accepted, st.heist.jet_inside_man, COST_JET_INSIDE_MAN, PREP_JET_INSIDE_MAN_MIN, PrepKind::JetInsideMan),
        (HighRiskOp::MilitaryJet, 3) => (st.heist.jet_accepted, st.heist.jet_radar_jammed, COST_JET_RADAR_JAM, PREP_JET_RADAR_JAM_MIN, PrepKind::JetRadarJam),
        (HighRiskOp::PrisonBreak, 1) => (st.heist.prison_break_available, st.heist.prison_break_heli_rig, COST_PRISON_HELI_RIG, PREP_PRISON_HELI_MIN, PrepKind::PrisonHeliRig),
        (HighRiskOp::PrisonBreak, 2) => (st.heist.prison_break_available, st.heist.prison_break_guard_intel, COST_PRISON_GUARD_INTEL, PREP_PRISON_INTEL_MIN, PrepKind::PrisonGuardIntel),
        (HighRiskOp::Skyfall | HighRiskOp::DebtCeiling, _) => return Ok(()),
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
    let actual_cost = st.properties.discounted_cost(cost);
    if let Err(msg) = empire::spend(g, &mut st, actual_cost) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.heist.prep_spent[heist_op_slot(op)] =
        st.heist.prep_spent[heist_op_slot(op)].saturating_add(actual_cost as u64);
    let dur_min = st.specialists.apply_prep_duration(dur_min);
    st.heist.active_preps.push(ActivePrep {
        kind: prep_kind,
        started_min: now_min,
        complete_at_min: now_min + dur_min,
        trainee_ids: Vec::new(),
    });
    let span = fmt_game_span(dur_min);
    st.push_log(format!("[HIGH-RISK] Started {title} ({}, ~{span})", fmt_money(actual_cost as u64)));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, &format!("{title} underway (~{span}, {}).", fmt_money(actual_cost as u64)))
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
        HighRiskOp::Bank => (st.heist.bank_ready_to_launch(), BANK_CREW_REQUIRED, BANK_DURATION_MIN),
        HighRiskOp::MilitaryJet => (st.heist.jet_ready_to_launch(), JET_CREW_REQUIRED, JET_DURATION_MIN),
        HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => (st.heist.prison_ready_to_launch(), PRISON_CREW_REQUIRED, PRISON_DURATION_MIN),
    };
    if !ready {
        drop(st);
        let msg = if op == HighRiskOp::PrisonBreak {
            "No active Prison Break right now."
        } else {
            "Finish the Manager Briefing and all 3 prep steps before launching."
        };
        return g.notify(msg);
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
    // v0.6.8: Fix each squad member's total Big Heist cut & charge 1st-half advance in Dirty Cash
    // (crediting prep already spent on this heist up to the advance amount so the boss never pays twice!).
    let squad_specs: Vec<(u32, u8)> = chosen
        .iter()
        .map(|&i| (st.soldiers[i].id, st.soldiers[i].cut_pct))
        .collect();
    let crew_cuts = compute_heist_crew_cuts(op, &squad_specs);
    let prep_spent = st.heist.prep_spent[heist_op_slot(op)];
    let (first_half, prep_credit, advance_due) = compute_heist_launch_advance(&crew_cuts, prep_spent);
    if advance_due > 0 {
        if let Err(msg) = empire::spend(g, &mut st, advance_due as u32) {
            drop(st);
            return crate::cs_notify(
                g,
                &format!(
                    "Need {} upfront advance (1st half {} minus {} prep credit) to launch {}: {msg}",
                    fmt_money(advance_due),
                    fmt_money(first_half),
                    fmt_money(prep_credit),
                    op.label()
                ),
            );
        }
    }
    let now_min = st.clock.minutes;
    let complete_at = now_min + dur_min;
    let mut ids = Vec::with_capacity(need_crew);
    for i in chosen {
        st.soldiers[i].status = SoldierStatus::OnMission { return_at_min: complete_at };
        ids.push(st.soldiers[i].id);
    }
    let odds = match op {
        HighRiskOp::Yacht => yacht_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
        HighRiskOp::Bank => bank_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
        HighRiskOp::MilitaryJet => jet_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
        HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => prison_break_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
    };
    st.heist.active_op = Some(ActiveHighRiskOp {
        op,
        soldier_ids: ids,
        started_min: now_min,
        complete_at_min: complete_at,
        crew_cuts,
    });
    st.push_log(format!(
        "[HIGH-RISK] Launched {} ({need_crew} crew, {odds}% odds, ~{}, 1st-half advance {} [prep credit {}])",
        op.label(),
        fmt_game_span(dur_min),
        fmt_money(advance_due),
        fmt_money(prep_credit)
    ));
    save_store(g, &st);
    drop(st);
    g.notify(&format!(
        "{} launched! {need_crew} crew ({odds}% odds, ~{}). 1st half paid ({} + {} prep credit); 2nd half pays on win.",
        op.label(),
        fmt_game_span(dur_min),
        fmt_money(advance_due),
        fmt_money(prep_credit)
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
        if !st.heist.bank_unlock_notified && is_bank_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked) {
            st.heist.bank_unlock_notified = true;
            st.push_log(String::from("[HIGH-RISK] Managers want to discuss the Leonida Reserve Bank Heist!"));
            save_store(g, &st);
            notify_lines.push(String::from(
                "Your managers lined up a $3.2M score: Leonida Reserve Bank Heist! Open Heists -> Meet Managers!",
            ));
        }
        if !st.heist.jet_unlock_notified
            && !st.heist.jet_owned
            && is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked)
        {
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
                PrepKind::YachtElite | PrepKind::BankElite | PrepKind::JetElite => {
                    let op = match p.kind {
                        PrepKind::YachtElite => HighRiskOp::Yacht,
                        PrepKind::BankElite => HighRiskOp::Bank,
                        _ => HighRiskOp::MilitaryJet,
                    };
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
                    let target_elites = match op {
                        HighRiskOp::Bank => BANK_ELITE_TEAM_SIZE,
                        _ => HEIST_ELITE_TEAM_SIZE,
                    };
                    if total_spec >= target_elites {
                        match op {
                            HighRiskOp::Yacht => st.heist.yacht_elite_trained = true,
                            HighRiskOp::Bank => st.heist.bank_elite_trained = true,
                            HighRiskOp::MilitaryJet => st.heist.jet_elite_trained = true,
                            HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => {}
                        }
                    }
                    st.push_log(format!(
                        "[HIGH-RISK] {} complete: {graduated} soldier(s) graduated ({total_spec}/{target_elites} {} Elites ready)",
                        p.kind.label(),
                        op.specialty_label()
                    ));
                    notify_lines.push(format!(
                        "{} complete! {graduated} soldier(s) are now permanent {} Elite Soldiers ({total_spec}/{target_elites}).",
                        p.kind.label(),
                        op.specialty_label(),
                    ));
                }
                PrepKind::YachtBribe => {
                    st.heist.yacht_patrol_bribed = true;
                    st.push_log(format!("[HIGH-RISK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} complete! Ready for The Yacht Job.", p.kind.label()));
                }
                PrepKind::BankVaultIntel => {
                    st.heist.bank_vault_intel = true;
                    st.push_log(format!("[HIGH-RISK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} complete! Vault thermal drills ready.", p.kind.label()));
                }
                PrepKind::BankGetaway => {
                    st.heist.bank_getaway_ready = true;
                    st.push_log(format!("[HIGH-RISK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} complete! Ready for Leonida Reserve Bank Heist.", p.kind.label()));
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
                PrepKind::PrisonHeliRig => {
                    st.heist.prison_break_heli_rig = true;
                    st.push_log(format!("[PRISON BREAK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} ready! (+14% Prison Break odds)", p.kind.label()));
                }
                PrepKind::PrisonGuardIntel => {
                    st.heist.prison_break_guard_intel = true;
                    st.push_log(format!("[PRISON BREAK] Completed {}", p.kind.label()));
                    notify_lines.push(format!("{} ready! (+12% Prison Break odds)", p.kind.label()));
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
                    HighRiskOp::Yacht => yacht_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
                    HighRiskOp::Bank => bank_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
                    HighRiskOp::MilitaryJet => jet_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
                    HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => prison_break_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists),
                };
                let seed = now ^ (st.total_ops as u64).wrapping_mul(0x517C_C1B7) ^ act.started_min;
                let mut res = resolve_high_risk(act.op, odds, &squad_refs, st.upgrades.armory, st.fund_on, seed);
                if st.specialists.politician_perks_active() && !res.kia_ids.is_empty() {
                    let keep = st.specialists.apply_no_fly_casualty_cut(res.kia_ids.len());
                    res.kia_ids.truncate(keep);
                }
                if res.succeeded {
                    res.cash_reward = st.specialists.apply_payout_bonus(res.cash_reward);
                }
                st.total_ops = st.total_ops.saturating_add(1);
                favours::add_morale(&mut st, res.morale_delta);

                // v0.6.8: Reset prep credit for this heist & settle two-half crew cuts!
                st.heist.prep_spent[heist_op_slot(act.op)] = 0;

                // Apply casualties (KIA + jailed) and free survivors.
                let mut kia_names: Vec<String> = Vec::new();
                for s in &squad {
                    if res.kia_ids.contains(&s.id) {
                        kia_names.push(s.codename.clone());
                        favours::mourn(&mut st, &s.codename, s.elite, s.missions_done);
                        // Fallen soldier on a Big Heist: boss chooses Keep It vs Send to Family (clean)!
                        if let Some(&(_, total_cut)) = act.crew_cuts.iter().find(|&&(cid, _)| cid == s.id) {
                            let second_half = total_cut.saturating_sub(total_cut / 2);
                            if second_half > 0 {
                                st.pending_fallen_choices.push(specialists::FallenCutChoice {
                                    soldier_name: s.codename.clone(),
                                    amount: second_half,
                                });
                            }
                        }
                    }
                }
                st.soldiers.retain(|s| !res.kia_ids.contains(&s.id));
                let mut paid_second_half_names: Vec<String> = Vec::new();
                let mut paid_second_half_total: u64 = 0;
                for s in &mut st.soldiers {
                    if !act.soldier_ids.contains(&s.id) {
                        continue;
                    }
                    let second_half = act
                        .crew_cuts
                        .iter()
                        .find(|&&(cid, _)| cid == s.id)
                        .map_or(0, |&(_, total_cut)| total_cut.saturating_sub(total_cut / 2));
                    if let Some(&(_, bail)) = res.jailed_ids.iter().find(|&&(id, _)| id == s.id) {
                        s.status = SoldierStatus::Imprisoned { bail_cost: bail };
                        // Jailed soldier receives their 2nd half in Dirty Cash once released or bailed out!
                        if res.succeeded && second_half > 0 {
                            s.pending_heist_cut = s.pending_heist_cut.saturating_add(second_half);
                        }
                    } else {
                        s.status = SoldierStatus::Available;
                        if res.succeeded {
                            s.missions_done = s.missions_done.saturating_add(1);
                            if second_half > 0 {
                                paid_second_half_total = paid_second_half_total.saturating_add(second_half);
                                paid_second_half_names.push(format!("{} {}", s.codename, fmt_money(second_half)));
                            }
                        }
                    }
                }

                crate::news::on_heist(&mut st, act.op.label(), res.succeeded);
                if res.succeeded {
                    let cas = if kia_names.is_empty() && res.jailed_ids.is_empty() {
                        String::from("Zero losses!")
                    } else {
                        format!("{} KIA, {} jailed.", kia_names.len(), res.jailed_ids.len())
                    };
                    if act.op == HighRiskOp::PrisonBreak && !st.heist.prison_break_available {
                        // v1.0.0-beta.43: the boss got the last one out himself while the crew rolled.
                        st.push_log(String::from("[PRISON BREAK] Strike crew found the cell empty: the boss already got everyone out."));
                    } else if act.op == HighRiskOp::PrisonBreak {
                        let (freed_name, bucket) = complete_prison_break_win(&mut st, res.cash_reward, res.rep_reward);
                        prison_desk_after_win(&mut st, &freed_name);
                        if paid_second_half_total > 0 {
                            let pay = st.dirty_cash.min(paid_second_half_total);
                            st.dirty_cash = st.dirty_cash.saturating_sub(pay);
                            st.push_log(format!(
                                "[HEIST 2ND HALF] Paid {} Dirty Cash in one payout: {}",
                                fmt_money(pay),
                                paid_second_half_names.join(", ")
                            ));
                        }
                        st.push_log(format!(
                            "[PRISON BREAK WIN] Extracted {}! +{} {bucket}, +{} Rep ({cas})",
                            format_elite_name(&freed_name),
                            fmt_money(res.cash_reward as u64),
                            res.rep_reward
                        ));
                        notify_lines.push(format!(
                            "PRISON BREAK SUCCEEDED! {} extracted safely + {} to {bucket}! {cas} Check SYNDICATE OS > Crew > Messages!",
                            format_elite_name(&freed_name),
                            fmt_money(res.cash_reward as u64)
                        ));
                    } else {
                        st.successful_ops = st.successful_ops.saturating_add(1);
                        let bucket = credit_heist_payout(&mut st, res.cash_reward as u64);
                        if paid_second_half_total > 0 {
                            let pay = st.dirty_cash.min(paid_second_half_total);
                            st.dirty_cash = st.dirty_cash.saturating_sub(pay);
                            st.push_log(format!(
                                "[HEIST 2ND HALF] Paid {} Dirty Cash in one payout: {}",
                                fmt_money(pay),
                                paid_second_half_names.join(", ")
                            ));
                        }
                        st.total_earned = st.total_earned.saturating_add(res.cash_reward as u64);
                        st.rep = st.rep.saturating_add(res.rep_reward);
                        let reward_name = match act.op {
                            HighRiskOp::Yacht => {
                                st.heist.yacht_owned = true;
                                specialists::on_yacht_heist_won(&mut st);
                                "OWNED LUXURY YACHT off Ocean Beach (map blip added!)"
                            }
                            HighRiskOp::Bank => {
                                st.heist.bank_heist_done = true;
                                // Bank Heist stays replayable: security preps reset, surviving Bank Elites keep training!
                                st.heist.bank_vault_intel = false;
                                st.heist.bank_getaway_ready = false;
                                st.heist.bank_elite_trained = count_specialty_elites(&st.soldiers, HighRiskOp::Bank) >= BANK_ELITE_TEAM_SIZE;
                                specialists::on_bank_heist_won(&mut st);
                                crate::papergram::on_bank_heist_won(&mut st);
                                "RESERVE VAULT EMPTIED — hire The Accountant right away in Crew > Messages!"
                            }
                            HighRiskOp::MilitaryJet => {
                                st.heist.jet_owned = true;
                                specialists::on_jet_heist_won(&mut st);
                                "OWNED MILITARY JET (P-996 LAZER at Wild Hog Airfield!)"
                            }
                            HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => unreachable!(),
                        };
                        st.push_log(format!(
                            "[HIGH-RISK WIN] {}: +{} {bucket}, +{} Rep, {reward_name} ({cas})",
                            act.op.label(),
                            fmt_money(res.cash_reward as u64),
                            res.rep_reward
                        ));
                        notify_lines.push(format!(
                            "{} SUCCEEDED! {} + {} to {bucket}! {cas}",
                            act.op.label(),
                            reward_name,
                            fmt_money(res.cash_reward as u64)
                        ));
                        // Organic emergent check: veteran Elite (>= 3 ops) may get arrested after a major op!
                        if let Some(cid) = should_trigger_elite_prison_capture(&st, seed ^ 0x51A7) {
                            if let Some(nm) = trigger_elite_prison_capture(&mut st, cid) {
                                notify_lines.push(format!(
                                    "URGENT SMS! Marshals locked {} in Leonida State Penitentiary — check SYNDICATE OS > Crew > Messages!",
                                    format_elite_name(&nm)
                                ));
                            }
                        }
                    }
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
                        HighRiskOp::Bank => {
                            st.heist.bank_vault_intel = false;
                            st.heist.bank_getaway_ready = false;
                            st.heist.bank_elite_trained = surviving_elites >= HEIST_ELITE_TEAM_SIZE;
                        }
                        HighRiskOp::MilitaryJet => {
                            st.heist.jet_inside_man = false;
                            st.heist.jet_radar_jammed = false;
                            st.heist.jet_elite_trained = surviving_elites >= HEIST_ELITE_TEAM_SIZE;
                        }
                        HighRiskOp::PrisonBreak | HighRiskOp::Skyfall | HighRiskOp::DebtCeiling => {
                            st.heist.prison_break_heli_rig = false;
                            st.heist.prison_break_guard_intel = false;
                        }
                    }
                    if act.op == HighRiskOp::PrisonBreak && st.heist.prison_break_available {
                        // v1.0.0-beta.43: the choice is over; the urgent notification comes back.
                        st.prison_auto = false;
                        let who = format_elite_name(&st.heist.prison_break_captive_name);
                        specialists::push_inbox(
                            &mut st,
                            "Operations Desk",
                            1,
                            format!("The breakout failed. {who} is still inside. Your call, boss."),
                            specialists::MsgAction::None,
                        );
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
    tick_prison_auto(g, state);
}

/// Operations Desk after a breakout frees someone: who is next, or everyone is home.
pub(crate) fn prison_desk_after_win(st: &mut ModState, freed: &str) {
    let freed = format_elite_name(freed);
    let body = if st.heist.prison_break_available {
        let next = format_elite_name(&st.heist.prison_break_captive_name);
        let n = crate::papergram::pen_count(st);
        if st.prison_auto {
            format!("{freed} is out. Next crew is moving for {next} ({n} still inside).")
        } else {
            format!("{freed} is out. {next} is still inside ({n} waiting).")
        }
    } else {
        st.prison_auto = false;
        format!("{freed} is out. Everyone's home, boss.")
    };
    specialists::push_inbox(st, "Operations Desk", 1, body, specialists::MsgAction::None);
}

/// "Send the boys": launches the next strike crew whenever the High-Risk slot is free, until the
/// pen is empty. A launch that cannot go (crew, cash) ends the choice.
fn tick_prison_auto(g: &Game<'_>, state: &core::cell::RefCell<ModState>) {
    let go = {
        let mut st = state.borrow_mut();
        if st.prison_auto && !st.heist.prison_break_available {
            st.prison_auto = false;
            save_store(g, &st);
        }
        st.prison_auto && st.heist.active_op.is_none() && st.prison_break_scene.is_none()
    };
    if !go {
        return;
    }
    let _ = launch_high_risk_op(g, state, HighRiskOp::PrisonBreak);
    let mut st = state.borrow_mut();
    if st.heist.active_op.is_none() {
        st.prison_auto = false;
        specialists::push_inbox(
            &mut st,
            "Operations Desk",
            1,
            "Couldn't send the next crew: not enough free soldiers or cash. Your call, boss.",
            specialists::MsgAction::None,
        );
        save_store(g, &st);
    }
}

/// The "Send the boys" reply: strike crews go one at a time until every Elite is out.
pub(crate) fn action_prison_auto(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let slot_busy = {
        let mut st = state.borrow_mut();
        if crate::papergram::pen_count(&st) == 0 {
            st.npc_say = Some(String::from("Nobody's inside right now, boss."));
            return Ok(());
        }
        st.prison_auto = true;
        save_store(g, &st);
        st.heist.active_op.as_ref().map(|a| a.op)
    };
    match slot_busy {
        Some(HighRiskOp::PrisonBreak) => {}
        Some(op) => {
            state.borrow_mut().npc_say =
                Some(format!("Crew's geared up. They move the minute {} wraps.", op.label()));
        }
        None => {
            let _ = launch_high_risk_op(g, state, HighRiskOp::PrisonBreak);
            let mut st = state.borrow_mut();
            if st.heist.active_op.is_some() {
                let who = format_elite_name(&st.heist.prison_break_captive_name);
                let n = crate::papergram::pen_count(&st);
                st.npc_say = Some(if n > 1 {
                    format!("Strike crew is rolling for {who}. The rest go one at a time after that ({n} inside).")
                } else {
                    format!("Strike crew is rolling for {who}. Sit tight.")
                });
            } else {
                st.prison_auto = false;
                st.npc_say = Some(String::from("Can't send anyone yet: we need more free soldiers or cash for the advance."));
            }
            save_store(g, &st);
        }
    }
    Ok(())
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
    if yw.saved_pre_scuba.is_some() {
        if let Ok(me) = g.player() {
            let _ = crate::scuba::remove_scuba_gear(g, &me, &mut yw.saved_pre_scuba);
        }
    }
    if let Some(b) = yw.blip.take() {
        let _ = g.remove_blip(b);
    }
    despawn_yacht_entities(g, yw);
}

fn cleanup_shuttle(g: &Game<'_>, shuttle: &mut Option<YachtShuttle>) {
    if let Some(sh) = shuttle.take() {
        if let Some(b) = sh.blip {
            let _ = g.remove_blip(b);
        }
        let boss_veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
        for ph in [sh.driver, sh.passenger].into_iter().flatten() {
            if let Some(p) = g.ped_from_handle(ph) {
                let _ = p.delete();
            }
        }
        if let Some(bh) = sh.boat {
            if let Some(v) = g.vehicle_from_handle(bh) {
                if Some(v.address()) != boss_veh {
                    let _ = v.delete();
                }
            }
        }
    }
}

fn despawn_yacht_entities(g: &Game<'_>, yw: &mut YachtWorld) {
    let boss_veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    for (_, oh, _) in yw.deck_props.drain(..) {
        if let Ok(e) = g.entity_from_handle(oh) {
            let _ = e.delete();
        }
    }
    for (_, ph) in yw.deck_crew.drain(..) {
        if let Some(p) = g.ped_from_handle(ph) {
            let _ = p.delete();
        }
    }
    for ph in yw.deck_dancers.drain(..) {
        if let Some(p) = g.ped_from_handle(ph) {
            let _ = p.delete();
        }
    }
    if let Some(ch) = yw.captain.take() {
        if let Some(p) = g.ped_from_handle(ch) {
            let _ = p.delete();
        }
    }
    for slot in [&mut yw.sea_heli, &mut yw.moored_boat, &mut yw.moored_jetski, &mut yw.yacht] {
        if let Some(vh) = slot.take() {
            if let Some(v) = g.vehicle_from_handle(vh) {
                if Some(v.address()) != boss_veh {
                    let _ = v.delete();
                }
            }
        }
    }
    cleanup_shuttle(g, &mut yw.shuttle);
    yw.yacht_settled = false;
    yw.sea_heli_settled = false;
    yw.moored_boat_settled = false;
    yw.moored_jetski_settled = false;
    yw.deck_populated = false;
    yw.radio_applied = false;
}

fn begin_ocean_warp_to_yacht(g: &Game<'_>, yw: &mut YachtWorld, anchor: Vec3, now: u64) {
    // v0.6.5: Hold player cleanly at sea level (`z = 1.2`) frozen until CB69 spawns & settles
    // (~1.0 s), preventing GTA VI's 3-second midair fall-through-world rollback!
    yw.pending_teleport_ms = Some(now);
    if let Ok(me) = g.player() {
        let _ = me.clear_tasks();
        let hold = if yw.yacht_settled { yw.deck_pos } else { Vec3::new(anchor.x, anchor.y, 1.2) };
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

/// Requests travel straight onto the owned Calder CB69 Superyacht deck.
pub(crate) fn travel_to_yacht(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if !st.heist.yacht_owned {
        drop(st);
        return crate::cs_notify(g, "Complete The Yacht Job in High-Risk Ops to unlock your Calder CB69 Superyacht.");
    }
    // v1.0.0-beta.2: Lock Yacht teleport during active high-profile heists so D-pad Up / Phone
    // can NEVER sequence-break a live mission!
    if st.is_high_profile_heist_active() {
        drop(st);
        return crate::cs_notify(g, "Yacht teleport is locked while a high-profile heist is active.");
    }
    if let Some(old) = st.meeting.take() {
        cleanup_meeting(g, &old);
    }
    let anchor = st.heist.anchor_vec();
    let now = g.now_ms();
    begin_ocean_warp_to_yacht(g, &mut st.yacht_world, anchor, now);
    drop(st);
    crate::cs_notify(g, "Heading to your Calder CB69 Superyacht...")
}

/// Sends a called Speedboat / Sea Helicopter straight to the owned Yacht (or sets Yacht waypoint & guides).
pub(crate) fn route_to_yacht(g: &Game<'_>, state: &alloc::rc::Rc<core::cell::RefCell<ModState>>) -> Result<()> {
    let (owned, anchor) = {
        let st = state.borrow();
        (st.heist.yacht_owned, st.heist.anchor_vec())
    };
    if !owned {
        return crate::cs_notify(g, "Complete The Yacht Job first to own the Calder CB69 Superyacht.");
    }
    let _ = g.set_waypoint(anchor);
    let has_water_or_heli = {
        let st = state.borrow();
        st.deliveries.iter().any(|d| matches!(GARAGE[d.item].class, VehicleClass::Boat | VehicleClass::Heli))
    };
    if has_water_or_heli {
        let me_in = g.player().is_ok_and(|p| p.vehicle().ok().flatten().is_some());
        if !me_in {
            let _ = empire::action_ride(g, state);
        }
        return crate::cs_notify(g, "Yacht waypoint set! Your gang pilot/captain is taking you straight to the CB69.");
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
        return crate::cs_notify(g, "Yacht waypoint set and your gang craft is on the way! Climb aboard to head straight to the yacht.");
    }
    crate::cs_notify(g, "Yacht waypoint set! Buy or call a Speedboat / Sea Helicopter, or use Travel to Yacht.")
}

/// v0.6.0: Relocates the Calder CB69 + full convoy (Sea Sparrow, Speedboat, Jet Ski) to the map
/// waypoint (works remotely while far away, auto-offsets offshore + triggers Beach Auto-Pickup when
/// marking a beach, and supports Skip Trip!).
pub(crate) fn relocate_yacht_to_waypoint(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let Some((wx, wy)) = g.waypoint() else {
        return crate::cs_notify(g, "Set a map waypoint on water or a beach first, then order Yacht Relocation.");
    };
    let mut st = state.borrow_mut();
    if !st.heist.yacht_owned {
        drop(st);
        return crate::cs_notify(g, "Complete The Yacht Job first to own the Calder CB69 Superyacht.");
    }
    let cur = st.heist.anchor_vec();
    let ground = viper_rt::engine::terrain_height(wx, wy);
    let water = g.water_height(Vec3::new(wx, wy, 5.0)).ok().flatten();
    let is_water = is_open_water_point(ground, water);
    let (target, beach_pickup_xy) = compute_yacht_destination(wx, wy, is_water, (cur.x, cur.y));
    let dist = cur.distance(target);
    let eta_ms = yacht_transit_ms(dist);
    let now = g.now_ms();
    let me_pos = g.player().ok().and_then(|p| p.position().ok()).unwrap_or(cur);
    let boss_aboard = me_pos.distance(cur) <= 35.0;

    // Captain acknowledges relocation in Specialist violet when aboard!
    if boss_aboard {
        if let Some(cp) = st.yacht_world.captain.and_then(|h| g.ped_from_handle(h)) {
            let speech_on = st.speech;
            let mut talk = core::mem::take(&mut st.talk);
            talk::say_coordinated_role(
                g,
                &mut talk,
                speech_on,
                &cp,
                "Capt. Briggs",
                "Weighing anchor, boss! Fleet convoy's moving with us — use Skip the Trip if you want to jump straight there.",
                SpeakerRole::Specialist,
                Priority::High,
                Mode::Auto,
                true,
            );
            st.talk = talk;
        }
    }

    // v0.6.5: When the Calder CB69 is currently spawned in-world, Capt. Briggs ACTUALLY weighs
    // anchor, takes the helm (`Seat::Driver`), and sails the CB69 across open water via
    // `TASK_BOAT_MISSION` (no teleporting! Instant warp happens ONLY if the player clicks Skip!).
    let mut sailing = false;
    let mut prev_yacht_pos = None;
    if let Some(yh) = st.yacht_world.yacht {
        if let Some(yacht) = g.vehicle_from_handle(yh) {
            let _ = natives::freeze_entity(g, yh, false);
            let _ = yacht.set_engine_on(true, true, false);
            prev_yacht_pos = yacht.position().ok();
            // Unfreeze moored convoy craft so they can sail alongside us!
            for &ch in [st.yacht_world.sea_heli, st.yacht_world.moored_boat, st.yacht_world.moored_jetski].iter().flatten() {
                let _ = natives::freeze_entity(g, ch, false);
            }
            if let Some(cap) = st.yacht_world.captain.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p)) {
                let _ = cap.clear_tasks();
                let _ = cap.put_in_vehicle(&yacht, Seat::Driver);
                crate::empire::protect_driver_from_jack(&cap, true);
                let _ = natives::boat_to(g, &cap, &yacht, target, 16.0, 24.0);
                sailing = true;
            }
        }
    }

    st.yacht_world.transit = Some(YachtTransit {
        target,
        arrive_at_ms: now + eta_ms,
        boss_aboard,
        beach_pickup_xy,
        sailing,
        last_sail_order_ms: now,
        prev_yacht_pos,
        stuck_since_ms: 0,
    });
    let mode_tag = if beach_pickup_xy.is_some() {
        "sailing offshore + beach pickup"
    } else if sailing {
        "Capt. Briggs sailing live"
    } else if boss_aboard {
        "with you aboard"
    } else {
        "remotely"
    };
    st.push_log(format!(
        "[YACHT] Relocating Calder CB69 convoy to ({:.0},{:.0}) ({mode_tag}, ETA {}s)",
        target.x,
        target.y,
        eta_ms / 1000
    ));
    drop(st);
    crate::cs_notify(
        g,
        &format!(
            "Capt. Briggs weighing anchor! CB69 sailing to waypoint ({mode_tag}). Use Skip Transit anytime to jump straight there!"
        ),
    )
}

/// v0.6.0 / v0.6.5: Instant Skip Trip — the ONLY path that teleports the CB69 while sailing!
pub(crate) fn skip_yacht_transit(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<bool> {
    let mut st = state.borrow_mut();
    let Some(tr) = st.yacht_world.transit.take() else {
        return Ok(false);
    };
    finish_yacht_transit(g, &mut st, tr, g.now_ms());
    save_store(g, &st);
    drop(st);
    let _ = crate::cs_notify(g, "Skipped yacht transit! Your Calder CB69 & fleet convoy are anchored at the new spot.");
    Ok(true)
}

fn finish_yacht_transit(g: &Game<'_>, st: &mut ModState, tr: YachtTransit, now: u64) {
    st.heist.yacht_anchor_xy = Some((tr.target.x as i32, tr.target.y as i32));
    despawn_yacht_entities(g, &mut st.yacht_world);
    if let Some(b) = st.yacht_world.blip.take() {
        let _ = g.remove_blip(b);
    }
    if tr.boss_aboard {
        begin_ocean_warp_to_yacht(g, &mut st.yacht_world, tr.target, now);
    } else if let Some((bx, by)) = tr.beach_pickup_xy {
        launch_yacht_shuttle(g, st, Vec3::new(bx, by, 1.5), true, None, now);
    }
    st.push_log(format!("[YACHT] Calder CB69 convoy anchored at ({:.0},{:.0})", tr.target.x, tr.target.y));
}

/// v0.6.5: Refreshes cached live GTA VI radio stations once and returns the currently selected station.
pub(crate) fn ensure_yacht_radio_stations(g: &Game<'_>, yw: &mut YachtWorld) {
    if yw.radio_stations.is_empty() {
        yw.radio_stations = viper::audio::radio_stations(g);
    }
}

/// Human-readable label for the selected Yacht Deck Radio station.
pub(crate) fn current_yacht_station_label(st: &ModState) -> String {
    if st.yacht_world.radio_stations.is_empty() {
        format!("Station #{}", st.heist.yacht_radio_station + 1)
    } else {
        let total = st.yacht_world.radio_stations.len();
        let idx = (st.heist.yacht_radio_station as usize) % total;
        format!("Station {} / {}", idx + 1, total)
    }
}

/// v0.6.5: Applies real GTA VI vehicle radio state (`SET_VEH_RADIO_ENABLED`, `SET_VEH_RADIO_LOUD`
/// exterior speakers, `TURN_VEHICLE_RADIO_ON`/`OFF`, and `SET_VEH_RADIO_STATION_HASH`) directly
/// onto the spawned Calder CB69 Superyacht!
pub(crate) fn apply_yacht_radio(g: &Game<'_>, st: &mut ModState) {
    ensure_yacht_radio_stations(g, &mut st.yacht_world);
    let Some(yh) = st.yacht_world.yacht else { return };
    let Some(v) = g.vehicle_from_handle(yh) else { return };
    if st.heist.yacht_radio_on {
        let _ = v.set_engine_on(true, true, false);
        let _ = natives::set_veh_radio_enabled(g, &v, true);
        let _ = natives::set_veh_radio_loud(g, &v, true);
        let _ = natives::turn_vehicle_radio_on(g, &v, true);
        if !st.yacht_world.radio_stations.is_empty() {
            let idx = (st.heist.yacht_radio_station as usize) % st.yacht_world.radio_stations.len();
            let stn = st.yacht_world.radio_stations[idx];
            let ok = natives::set_veh_radio_station_hash(g, &v, stn.hash());
            viper::log!(
                "crime-syndicate: yacht radio ON -> station {}/{} ({:#010x}) set={ok} is_on={}",
                idx + 1,
                st.yacht_world.radio_stations.len(),
                stn.hash(),
                natives::is_vehicle_radio_on(g, &v)
            );
        }
    } else {
        let _ = natives::turn_vehicle_radio_off(g, &v, true);
        let _ = natives::set_veh_radio_loud(g, &v, false);
    }
    st.yacht_world.radio_applied = true;
}

/// v0.6.0 / v0.6.5: Toggle real audible Yacht Deck Radio on/off (persisted).
pub(crate) fn toggle_yacht_radio(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.heist.yacht_radio_on = !st.heist.yacht_radio_on;
    let on = st.heist.yacht_radio_on;
    apply_yacht_radio(g, &mut st);
    let stn_lbl = current_yacht_station_label(&st);
    save_store(g, &st);
    drop(st);
    let _ = viper::audio::play_frontend(g, "NAV_UP_DOWN", "HUD_FRONTEND_DEFAULT_SOUNDSET");
    crate::cs_notify(
        g,
        &if on {
            format!("Yacht Deck Radio: ON ({stn_lbl}).")
        } else {
            String::from("Yacht Deck Radio: OFF.")
        },
    )
}

/// v0.6.5: Cycle the Yacht Deck Radio to the next real GTA VI radio station (turning radio ON!).
pub(crate) fn cycle_yacht_radio_station(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    ensure_yacht_radio_stations(g, &mut st.yacht_world);
    let count = st.yacht_world.radio_stations.len().max(1);
    st.heist.yacht_radio_station = ((st.heist.yacht_radio_station as usize + 1) % count) as u8;
    st.heist.yacht_radio_on = true;
    apply_yacht_radio(g, &mut st);
    let stn_lbl = current_yacht_station_label(&st);
    save_store(g, &st);
    drop(st);
    let _ = viper::audio::play_frontend(g, "NAV_UP_DOWN", "HUD_FRONTEND_DEFAULT_SOUNDSET");
    crate::cs_notify(g, &format!("Yacht Radio tuned to: {stn_lbl}"))
}

/// v0.6.0 / v0.6.5: Toggle REAL wearable GTA VI Scuba Gear (wetsuit/tank/goggles/flippers from
/// live clothing catalog + prior-outfit save/restore + underwater breath & drowning protection).
pub(crate) fn toggle_yacht_scuba(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.heist.yacht_scuba_on = !st.heist.yacht_scuba_on;
    let on = st.heist.yacht_scuba_on;
    st.yacht_world.scuba_applied = false;
    let msg = apply_scuba_state_with_outfit(g, &mut st.yacht_world, on);
    st.yacht_world.scuba_applied = true;
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, &msg)
}

pub(crate) fn apply_scuba_state_with_outfit(g: &Game<'_>, yw: &mut YachtWorld, on: bool) -> String {
    let Ok(me) = g.player() else {
        return if on {
            String::from("Yacht Scuba Gear armed.")
        } else {
            String::from("Yacht Scuba Gear stowed.")
        };
    };
    if on {
        let (pieces, desc) = crate::scuba::equip_scuba_gear(g, &me, &mut yw.saved_pre_scuba);
        if pieces > 0 {
            format!("Yacht Scuba Gear equipped ({desc}, {pieces} piece(s))! Full diving air active.")
        } else {
            String::from("Yacht Scuba Gear equipped! Extended underwater air & drowning protection active.")
        }
    } else {
        let restored = crate::scuba::remove_scuba_gear(g, &me, &mut yw.saved_pre_scuba);
        if restored {
            String::from("Yacht Scuba Gear stowed — original outfit & normal breath restored.")
        } else {
            String::from("Yacht Scuba Gear stowed (normal underwater breath restored).")
        }
    }
}

#[allow(dead_code)]
pub(crate) fn apply_scuba_state(g: &Game<'_>, on: bool) {
    if let Ok(me) = g.player() {
        let _ = natives::set_max_time_underwater(g, &me, if on { 1800.0 } else { 30.0 });
        let _ = me.set_proof(viper::DamageType::DROWNING, on);
    }
}

/// Resolves the first matching weapon from `g.weapons()` by case-insensitive substring candidates.
pub(crate) fn find_weapon_by_candidates(g: &Game<'_>, candidates: &[&str]) -> Option<(viper::Weapon, String)> {
    let list = g.weapons();
    for want in candidates {
        if let Some(w) = list.iter().find(|w| w.name.eq_ignore_ascii_case(want)) {
            return Some((w.weapon, w.name.clone()));
        }
    }
    for want in candidates {
        let wl = want.to_ascii_lowercase();
        if let Some(w) = list.iter().find(|w| w.name.to_ascii_lowercase().contains(&wl)) {
            return Some((w.weapon, w.name.clone()));
        }
    }
    None
}

/// v0.6.0: Equips the customized Boat Armory loadout (2 Big Arms + 1 Small Arm + grenades)!
pub(crate) fn arm_up_from_yacht_deck_custom(g: &Game<'_>, heist: &HeistState) -> Result<()> {
    let me = g.player()?;
    let b1 = heist.big_arm_1();
    let b2 = heist.big_arm_2();
    let sm = heist.small_arm();
    let mut picked: Vec<String> = Vec::new();
    for big in [b1, b2] {
        if let Some((w, nm)) = find_weapon_by_candidates(g, big.weapon_candidates()) {
            if g.give_weapon(&me, w, big.ammo()).is_ok() {
                picked.push(nm);
            }
        }
    }
    if let Some((w, nm)) = find_weapon_by_candidates(g, sm.weapon_candidates()) {
        if g.give_weapon(&me, w, 240).is_ok() {
            picked.push(nm);
        }
    }
    if let Some(gren) = find_weapon_by_name(g, "Frag Grenade", "Flash Grenade") {
        let _ = g.give_weapon(&me, gren, 8);
    }
    crate::cs_notify(
        g,
        &format!(
            "Boat Armory equipped ({} + {} + {}): {}",
            b1.label(),
            b2.label(),
            sm.label(),
            if picked.is_empty() { String::from("full ammo") } else { picked.join(", ") }
        ),
    )
}

/// v0.6.0: Launches a crew Speedboat shuttle (either Beach Auto-Pickup for boss or Soldier Shore Shuttle).
fn launch_yacht_shuttle(
    g: &Game<'_>,
    st: &mut ModState,
    dest: Vec3,
    for_boss: bool,
    passenger_model: Option<Model>,
    now: u64,
) {
    if st.yacht_world.shuttle.is_some() {
        return;
    }
    let anchor = st.heist.anchor_vec();
    let Some((bm, _)) = find_model_by_names(g, YACHT_BOAT_MODELS) else { return };
    let _ = g.request_model(bm);
    if !g.is_model_loaded(bm).unwrap_or(false) {
        return;
    }
    let start = if for_boss {
        rotate_local(anchor, YACHT_HEADING, -16.0, -8.0, 0.2)
    } else {
        rotate_local(anchor, YACHT_HEADING, -14.0, -6.0, 0.2)
    };
    let Ok(boat) = g.spawn_vehicle(bm, start, YACHT_HEADING) else { return };
    let Ok(bh) = boat.handle() else { return };
    crate::empire::register_owned_vehicle(st, Some(bh));
    // Never touch vehicle properties (`paint` / `secure_vehicle`) on the spawn frame — wait for settle!
    let drv_m = Model::from_hash(empire::SPECIALIST_CAPTAIN.model_hash);
    let _ = g.request_model(drv_m);
    let drv = g
        .spawn_ped(drv_m, start + Vec3::new(0.0, 0.0, 1.0), YACHT_HEADING)
        .or_else(|_| g.spawn_ped(Model::from_hash(gang_model_hash(now)), start + Vec3::new(0.0, 0.0, 1.0), YACHT_HEADING))
        .ok();
    let drv_h = drv.as_ref().and_then(|d| {
        crate::make_crew(g, d);
        natives::keep_calm(g, d);
        let _ = d.put_in_vehicle(&boat, Seat::Driver);
        d.handle().ok()
    });
    let pass_h = passenger_model.and_then(|pm| {
        let p = g.spawn_ped(pm, start + Vec3::new(0.0, 0.0, 1.2), YACHT_HEADING).ok()?;
        crate::make_crew(g, &p);
        natives::keep_calm(g, &p);
        let _ = p.put_in_vehicle(&boat, Seat::Passenger(0));
        p.handle().ok()
    });
    let blip = if for_boss {
        g.add_blip_on_vehicle(BlipType::FRIENDLY, &boat).ok().map(|b| {
            let _ = g.set_blip_style(b, BlipType::GREEN, true);
            let _ = g.set_blip_name(b, "Yacht Beach Shuttle");
            b
        })
    } else {
        None
    };
    st.yacht_world.shuttle = Some(YachtShuttle {
        boat: Some(bh),
        driver: drv_h,
        passenger: pass_h,
        blip,
        dest,
        for_boss,
        started_ms: now,
        last_order_ms: now,
        settled: false,
    });
    if for_boss {
        crate::cs_notify_or_defer(g, st, "Yacht Beach Auto-Pickup launched! Your crew speedboat is pulling up to shore.");
    }
}

/// v0.6.0: When a soldier currently lounging on the yacht deck is dispatched on a mission,
/// ferry them smoothly toward shore by Soldier Shore Shuttle instead of popping them out!
pub(crate) fn on_soldier_dispatched_from_yacht(g: &Game<'_>, st: &mut ModState, soldier_id: u32) {
    let Some(idx) = st.yacht_world.deck_crew.iter().position(|(id, _)| *id == soldier_id) else {
        return;
    };
    let (_, ph) = st.yacht_world.deck_crew.remove(idx);
    let model = g.ped_from_handle(ph).and_then(|p| p.model().ok());
    if let Some(p) = g.ped_from_handle(ph) {
        let _ = p.delete();
    }
    let anchor = st.heist.anchor_vec();
    let shore_dir = Vec3::new(anchor.x - 180.0, anchor.y, 0.5);
    launch_yacht_shuttle(g, st, shore_dir, false, model, g.now_ms());
}

/// v0.6.5: Probes the exact walkable surface Z at local `(rx, fy)` on the Calder CB69 hull while
/// starting strictly below `center.z + max_ceil_dz` so the ray NEVER hits the flybridge roof!
pub(crate) fn probe_yacht_surface(
    g: &Game<'_>,
    center: Vec3,
    heading: f32,
    rx: f32,
    fy: f32,
    max_ceil_dz: f32,
    fallback_dz: f32,
) -> Vec3 {
    let pt = rotate_local(center, heading, rx, fy, 0.0);
    let from = Vec3::new(pt.x, pt.y, center.z + max_ceil_dz);
    let to = Vec3::new(pt.x, pt.y, center.z - 1.5);
    let hit_z = g
        .raycast(from, to, viper::query::Hits::VEHICLES, None)
        .ok()
        .flatten()
        .map(|h| h.position.z);
    let z = clamp_yacht_deck_z(center.z, hit_z, max_ceil_dz, fallback_dz);
    Vec3::new(pt.x, pt.y, z)
}

/// v0.6.5: Probes candidate GTA VI party animation dicts once and requests every dict that exists
/// in this GTA VI build so dancers & soldiers play real looping party clips (no guessing!).
fn probe_yacht_party_anims(g: &Game<'_>, yw: &mut YachtWorld) {
    if yw.anims_probed {
        return;
    }
    yw.anims_probed = true;
    for &(dict, clip) in YACHT_DANCE_ANIMS {
        let dh = viper_rt::hash::joaat(dict);
        let ch = viper_rt::hash::joaat(clip);
        if natives::does_anim_dict_exist(g, dh) {
            natives::request_anim_dict(g, dh);
            yw.verified_dance_anims.push((dh, ch));
        }
    }
    for &(dict, clip) in YACHT_SOLDIER_ANIMS {
        let dh = viper_rt::hash::joaat(dict);
        let ch = viper_rt::hash::joaat(clip);
        if natives::does_anim_dict_exist(g, dh) {
            natives::request_anim_dict(g, dh);
            yw.verified_soldier_anims.push((dh, ch));
        }
    }
    viper::log!(
        "crime-syndicate: yacht party anim probe -> {} dance clip(s), {} soldier clip(s) verified in GTA VI",
        yw.verified_dance_anims.len(),
        yw.verified_soldier_anims.len()
    );
}

/// Starts a real looping GTA VI animation on a yacht NPC (or scenario fallback if dict still streaming).
fn start_yacht_npc_party_anim(
    g: &Game<'_>,
    p: &viper::Ped<'_>,
    anims: &[(u32, u32)],
    idx: usize,
    pos: Vec3,
) -> bool {
    if !anims.is_empty() {
        for off in 0..anims.len() {
            let (dh, ch) = anims[(idx + off) % anims.len()];
            if natives::has_anim_dict_loaded(g, dh) {
                return natives::play_scripted_anim(g, p, dh, ch, 1.0, true);
            } else {
                natives::request_anim_dict(g, dh);
            }
        }
    }
    natives::use_nearest_scenario(g, p, pos, 4.5, 0)
}

/// Keeps dancers moving/grooving on the aft party deck and soldiers mingling, looking around &
/// dropping celebratory party banter aboard the CB69 (plus looping scripted anims when loaded)!
fn tick_yacht_party_anims(g: &Game<'_>, st: &mut ModState, now: u64) {
    if !st.yacht_world.yacht_settled || st.yacht_world.transit.as_ref().is_some_and(|t| t.sailing) {
        return;
    }
    probe_yacht_party_anims(g, &mut st.yacht_world);
    if now.saturating_sub(st.yacht_world.last_party_anim_ms) < 5_000 {
        return;
    }
    st.yacht_world.last_party_anim_ms = now;
    let Some(yv) = st.yacht_world.yacht.and_then(|h| g.vehicle_from_handle(h)) else { return };
    let Ok(yp) = yv.position() else { return };
    let yhdg = yv.heading().unwrap_or(YACHT_HEADING);
    let phase = (now / 5_000) as usize;

    for (di, &dh) in st.yacht_world.deck_dancers.iter().enumerate() {
        if let Some(p) = g.ped_from_handle(dh).filter(|p| is_ped_living(p)) {
            if let Ok(pos) = p.position() {
                if !st.yacht_world.verified_dance_anims.is_empty() {
                    let _ = start_yacht_npc_party_anim(g, &p, &st.yacht_world.verified_dance_anims, di, pos);
                } else {
                    // Gently step & rotate around the aft party floor so dancers stay lively!
                    let (rx, fy) = YACHT_DANCER_SLOTS[(di + phase) % YACHT_DANCER_SLOTS.len()];
                    let step_pt = probe_yacht_surface(g, yp, yhdg, rx, fy, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
                    let _ = p.go_to(step_pt, viper::Gait::Walk);
                }
            }
        }
    }
    for (si, &(_, sh)) in st.yacht_world.deck_crew.iter().enumerate() {
        if let Some(p) = g.ped_from_handle(sh).filter(|p| is_ped_living(p)) {
            if let Ok(pos) = p.position() {
                if !st.yacht_world.verified_soldier_anims.is_empty() {
                    let _ = start_yacht_npc_party_anim(g, &p, &st.yacht_world.verified_soldier_anims, si, pos);
                } else if (si + phase) % 3 == 0 {
                    // Mingling: rotate a couple of soldiers between adjacent aft/bow lounge spots!
                    let zone_base = if si < 6 { 0 } else { 6 };
                    let zone_len = if si < 6 { 6 } else { 4 };
                    let next_slot = zone_base + ((si - zone_base + (phase % zone_len)) % zone_len);
                    let (rx, fy) = YACHT_SOLDIER_SLOTS[next_slot];
                    let mingle_pt = probe_yacht_surface(g, yp, yhdg, rx, fy, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
                    let _ = p.go_to(mingle_pt, viper::Gait::Walk);
                }
            }
        }
    }

    // Occasional lively party banter when the boss is right on deck (every ~20 s)!
    if phase % 4 == 1 && !st.yacht_world.deck_crew.is_empty() {
        let boss_on_deck = g
            .player()
            .ok()
            .and_then(|m| m.position().ok())
            .is_some_and(|mp| mp.distance(yp) <= 22.0);
        if boss_on_deck {
            let pick = (phase / 4) % st.yacht_world.deck_crew.len();
            let (sid, sh) = st.yacht_world.deck_crew[pick];
            if let Some(p) = g.ped_from_handle(sh).filter(|p| is_ped_living(p)) {
                let cname = st
                    .soldiers
                    .iter()
                    .find(|s| s.id == sid)
                    .map(|s| s.codename.clone())
                    .unwrap_or_else(|| String::from("Crew"));
                let line = YACHT_PARTY_LINES[(phase / 4) % YACHT_PARTY_LINES.len()];
                let speech_on = st.speech;
                let mut talk = core::mem::take(&mut st.talk);
                talk::say_coordinated_role(
                    g,
                    &mut talk,
                    speech_on,
                    &p,
                    &cname,
                    line,
                    SpeakerRole::Crew,
                    Priority::Normal,
                    Mode::Auto,
                    false,
                );
                st.talk = talk;
            }
        }
    }
}

/// v0.6.5: Populates the living Calder CB69 LOWER/AFT/BOW decks (ZERO roof spawns!) with
/// 8-10 idle named soldiers, 3 aft-deck dancers, and Capt. Briggs visibly stationed at the helm!
fn populate_yacht_deck(g: &Game<'_>, st: &mut ModState, center: Vec3, heading: f32, now: u64) {
    if st.yacht_world.deck_populated {
        return;
    }
    probe_yacht_party_anims(g, &mut st.yacht_world);

    // 1. Yacht Captain visibly stationed on the helm/bridge deck (NEVER flybridge roof!).
    if st.yacht_world.captain.is_none() {
        let cap_m = Model::from_hash(YACHT_CAPTAIN_MODEL);
        let cap_fb = Model::from_hash(YACHT_CAPTAIN_FALLBACK);
        let _ = g.request_model(cap_m);
        let _ = g.request_model(cap_fb);
        let chosen = if g.is_model_loaded(cap_m).unwrap_or(false) {
            Some(cap_m)
        } else if g.is_model_loaded(cap_fb).unwrap_or(false) {
            Some(cap_fb)
        } else {
            None
        };
        if let Some(cm) = chosen {
            let (rx, fy) = YACHT_CAPTAIN_SLOT;
            let cap_pos = probe_yacht_surface(g, center, heading, rx, fy, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
            if let Ok(cp) = g.spawn_ped(cm, cap_pos, heading) {
                crate::make_crew(g, &cp);
                natives::keep_calm(g, &cp);
                let _ = natives::use_nearest_scenario(g, &cp, cap_pos, 4.0, 0);
                st.yacht_world.captain = cp.handle().ok();
            }
        }
    }

    // 2. 3 Nightclub/bikini dancers on the lower aft party deck!
    for &mh in YACHT_DANCER_MODELS {
        let _ = g.request_model(Model::from_hash(mh));
    }
    while st.yacht_world.deck_dancers.len() < YACHT_DANCER_SLOTS.len() {
        let di = st.yacht_world.deck_dancers.len();
        let dm = Model::from_hash(YACHT_DANCER_MODELS[di % YACHT_DANCER_MODELS.len()]);
        let _ = g.request_model(dm);
        if !g.is_model_loaded(dm).unwrap_or(false) {
            break;
        }
        let (rx, fy) = YACHT_DANCER_SLOTS[di];
        let dp = probe_yacht_surface(g, center, heading, rx, fy, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
        if let Ok(p) = g.spawn_ped(dm, dp, heading + core::f32::consts::PI) {
            crate::make_crew(g, &p);
            natives::keep_calm(g, &p);
            let _ = start_yacht_npc_party_anim(g, &p, &st.yacht_world.verified_dance_anims, di, dp);
            if let Ok(h) = p.handle() {
                st.yacht_world.deck_dancers.push(h);
            } else {
                break;
            }
        } else {
            break;
        }
    }

    // 3. Up to 10 idle Available named soldiers across aft lounge, side walkways, and bow sun-deck!
    let idle_soldiers: Vec<(u32, u64)> = st
        .soldiers
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available))
        .take(YACHT_SOLDIER_SLOTS.len())
        .map(|s| (s.id, if s.model_hash != 0 { s.model_hash } else { gang_model_hash(s.id as u64) }))
        .collect();
    let want_crew = idle_soldiers.len();
    for (idx, (sid, mh)) in idle_soldiers.into_iter().enumerate() {
        if st.yacht_world.deck_crew.iter().any(|(id, _)| *id == sid) {
            continue;
        }
        let sm = Model::from_hash(mh);
        let _ = g.request_model(sm);
        if !g.is_model_loaded(sm).unwrap_or(false) {
            continue;
        }
        let (rx, fy) = YACHT_SOLDIER_SLOTS[idx % YACHT_SOLDIER_SLOTS.len()];
        let sp = probe_yacht_surface(g, center, heading, rx, fy, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
        let face = if fy < 0.0 { heading } else { heading + core::f32::consts::PI };
        if let Ok(p) = g.spawn_ped(sm, sp, face) {
            crate::make_crew(g, &p);
            natives::keep_calm(g, &p);
            let _ = start_yacht_npc_party_anim(g, &p, &st.yacht_world.verified_soldier_anims, idx, sp);
            if let Ok(h) = p.handle() {
                st.yacht_world.deck_crew.push((sid, h));
            }
        }
    }

    let all_done = st.yacht_world.captain.is_some()
        && st.yacht_world.deck_dancers.len() >= YACHT_DANCER_SLOTS.len()
        && st.yacht_world.deck_crew.len() >= want_crew;
    if all_done || now.saturating_sub(st.yacht_world.yacht_spawned_ms) >= 15_000 {
        st.yacht_world.deck_populated = true;
        viper::log!(
            "crime-syndicate: living CB69 lower/aft/bow decks populated (captain={}, dancers={}, soldiers={})",
            st.yacht_world.captain.is_some(),
            st.yacht_world.deck_dancers.len(),
            st.yacht_world.deck_crew.len()
        );
    }
}

/// v0.6.5: Finds the walkable LOWER aft party deck surface on the Calder CB69 strictly below the
/// flybridge roof (`center.z + YACHT_MAX_LOWER_DECK_DZ`), so Travel/Spawn NEVER lands on the roof!
fn probe_yacht_deck(g: &Game<'_>, center: Vec3, heading: f32) -> Vec3 {
    for &(rx, fy) in &[(0.0f32, -5.8), (0.0, -4.5), (-1.2, -5.5), (1.2, -5.5), (0.0, -7.2)] {
        let pt = rotate_local(center, heading, rx, fy, 0.0);
        let from = Vec3::new(pt.x, pt.y, center.z + YACHT_MAX_LOWER_DECK_DZ);
        let to = Vec3::new(pt.x, pt.y, center.z - 1.5);
        if let Ok(Some(hit)) = g.raycast(from, to, viper::query::Hits::VEHICLES, None) {
            if hit.position.z >= center.z - 0.3 && hit.position.z <= center.z + YACHT_MAX_LOWER_DECK_DZ {
                return Vec3::new(hit.position.x, hit.position.y, hit.position.z + 0.9);
            }
        }
    }
    let pt = rotate_local(center, heading, 0.0, -5.5, 0.0);
    Vec3::new(pt.x, pt.y, center.z + YACHT_FALLBACK_LOWER_DZ)
}

fn spawn_deck_armory_props(g: &Game<'_>, yw: &mut YachtWorld, center: Vec3, heading: f32) {
    for (_, oh, _) in yw.deck_props.drain(..) {
        if let Ok(e) = g.entity_from_handle(oh) {
            let _ = e.delete();
        }
    }
    let loaded_fallback = g.object_models().into_iter().next();
    for (idx, stn) in DECK_STATIONS.iter().enumerate() {
        let surf = probe_yacht_surface(
            g,
            center,
            heading,
            stn.local_xy.0,
            stn.local_xy.1,
            YACHT_MAX_LOWER_DECK_DZ,
            YACHT_FALLBACK_LOWER_DZ,
        );
        let pos = Vec3::new(surf.x, surf.y, surf.z - 0.78);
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
            yw.deck_props.push((idx, ScriptHandle::NONE, pos));
        }
    }
    viper::log!("crime-syndicate: yacht lower-deck armory placed {} station(s)", yw.deck_props.len());
}

/// v0.6.5: Drives the real Captain-piloted Calder CB69 across open water toward `tr.target`
/// without teleporting (keeping convoy craft alongside and deck NPCs aboard!). Returns `true`
/// once the CB69 arrives cleanly and re-anchors at the destination.
fn tick_yacht_sailing(g: &Game<'_>, st: &mut ModState, now: u64) -> bool {
    let Some(mut tr) = st.yacht_world.transit.take() else {
        return false;
    };
    if !tr.sailing {
        // Remote relocation (yacht not streamed in): complete cleanly on timer.
        if now >= tr.arrive_at_ms {
            finish_yacht_transit(g, st, tr, now);
            save_store(g, st);
            crate::cs_notify_or_defer(g, st, "Your Calder CB69 & fleet convoy have arrived at the new anchorage!");
            return true;
        }
        st.yacht_world.transit = Some(tr);
        return false;
    }

    let Some(yh) = st.yacht_world.yacht else {
        // Yacht streamed out mid-voyage -> fall back cleanly to remote timer.
        tr.sailing = false;
        st.yacht_world.transit = Some(tr);
        return false;
    };
    let Some(yacht) = g.vehicle_from_handle(yh) else {
        tr.sailing = false;
        st.yacht_world.transit = Some(tr);
        return false;
    };

    let Ok(vp) = yacht.position() else {
        st.yacht_world.transit = Some(tr);
        return false;
    };
    let flat_dx = tr.target.x - vp.x;
    let flat_dy = tr.target.y - vp.y;
    let dist_sq = flat_dx * flat_dx + flat_dy * flat_dy;

    // Update live map blip & anchor tracking as the CB69 sails!
    if let Some(b) = st.yacht_world.blip {
        let _ = g.remove_blip(b);
    }
    if let Ok(b) = g.add_blip(BlipType::LOCATION, vp) {
        let _ = g.set_blip_style(b, BlipType::GREEN, true);
        let _ = g.set_blip_name(b, "Syndicate CB69 (Sailing)");
        st.yacht_world.blip = Some(b);
    }

    // Arrived at destination anchorage! Re-anchor smoothly, return Captain to helm, re-moor convoy.
    if dist_sq <= 32.0 * 32.0 {
        let hdg = yacht.heading().unwrap_or(YACHT_HEADING);
        if let Some(cap) = st.yacht_world.captain.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p)) {
            let _ = natives::clear_tasks_in_seat(g, &cap);
            let _ = cap.leave_vehicle_warp(&yacht);
            let helm_pos = probe_yacht_surface(g, vp, hdg, YACHT_CAPTAIN_SLOT.0, YACHT_CAPTAIN_SLOT.1, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
            let _ = cap.set_position(helm_pos);
            let _ = cap.set_heading(hdg);
        }
        let _ = yacht.set_velocity(Vec3::new(0.0, 0.0, 0.0));
        let _ = natives::freeze_entity(g, yh, true);
        st.heist.yacht_anchor_xy = Some((vp.x as i32, vp.y as i32));
        st.yacht_world.deck_pos = probe_yacht_deck(g, vp, hdg);
        spawn_deck_armory_props(g, &mut st.yacht_world, vp, hdg);
        // Re-moor convoy craft cleanly alongside the anchored CB69!
        let wz = g.water_height(Vec3::new(vp.x, vp.y, 1.0)).ok().flatten().unwrap_or(0.0);
        if let Some(sh) = st.yacht_world.sea_heli {
            if let Some(hv) = g.vehicle_from_handle(sh) {
                let moor = rotate_local(Vec3::new(vp.x, vp.y, wz + 0.65), hdg, 16.0, -4.0, 0.0);
                let _ = hv.set_position(moor);
                let _ = hv.set_heading(hdg);
                let _ = hv.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                let _ = natives::freeze_entity(g, sh, true);
            }
        }
        if let Some(bh) = st.yacht_world.moored_boat {
            if let Some(bv) = g.vehicle_from_handle(bh) {
                let moor = rotate_local(Vec3::new(vp.x, vp.y, wz + 0.4), hdg, -14.0, -4.0, 0.0);
                let _ = bv.set_position(moor);
                let _ = bv.set_heading(hdg);
                let _ = bv.set_velocity(Vec3::new(0.0, 0.0, 0.0));
            }
        }
        if let Some(jh) = st.yacht_world.moored_jetski {
            if let Some(jv) = g.vehicle_from_handle(jh) {
                let moor = rotate_local(Vec3::new(vp.x, vp.y, wz + 0.4), hdg, -12.0, 5.0, 0.0);
                let _ = jv.set_position(moor);
                let _ = jv.set_heading(hdg);
                let _ = jv.set_velocity(Vec3::new(0.0, 0.0, 0.0));
            }
        }
        if let Some((bx, by)) = tr.beach_pickup_xy {
            launch_yacht_shuttle(g, st, Vec3::new(bx, by, 1.5), true, None, now);
        }
        st.yacht_world.radio_applied = false;
        apply_yacht_radio(g, st);
        save_store(g, st);
        viper::log!("crime-syndicate: Capt. Briggs sailed CB69 cleanly to ({:.0},{:.0}) and dropped anchor!", vp.x, vp.y);
        crate::cs_notify_or_defer(g, st, "Capt. Briggs dropped anchor! Your Calder CB69 & convoy have arrived.");
        return true;
    }

    // Keep Capt. Briggs at the wheel & re-issue `TASK_BOAT_MISSION` every 4.5 s!
    let _ = natives::freeze_entity(g, yh, false);
    if let Some(cap) = st.yacht_world.captain.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p)) {
        let cap_in = cap.vehicle().ok().flatten().is_some_and(|cv| cv.address() == yacht.address());
        if !cap_in {
            let _ = cap.put_in_vehicle(&yacht, Seat::Driver);
            crate::empire::protect_driver_from_jack(&cap, true);
        }
        if now.saturating_sub(tr.last_sail_order_ms) >= 4_500 {
            let _ = natives::boat_to(g, &cap, &yacht, tr.target, 16.0, 24.0);
            tr.last_sail_order_ms = now;
        }
    }

    // Reef/sandbar anti-stall helper: if CB69 moved < 1.2 m over 5 s while sailing, apply smooth
    // forward water propulsion toward `tr.target` (NO teleport!).
    let moved = tr.prev_yacht_pos.map_or(99.0, |prev| prev.distance(vp));
    if moved < 1.2 {
        if tr.stuck_since_ms == 0 {
            tr.stuck_since_ms = now;
        } else if now.saturating_sub(tr.stuck_since_ms) >= 4_000 {
            let dist = {
                let mut r = dist_sq * 0.5;
                if dist_sq > 0.0 {
                    for _ in 0..8 {
                        r = 0.5 * (r + dist_sq / r);
                    }
                }
                r.max(1.0)
            };
            let ux = flat_dx / dist;
            let uy = flat_dy / dist;
            let _ = yacht.set_velocity(Vec3::new(ux * 11.0, uy * 11.0, 0.0));
        }
    } else {
        tr.prev_yacht_pos = Some(vp);
        tr.stuck_since_ms = 0;
    }

    // Keep convoy vessels gliding alongside in formation while CB69 sails!
    let hdg = yacht.heading().unwrap_or(YACHT_HEADING);
    let yvel = yacht.velocity().unwrap_or(Vec3::new(0.0, 0.0, 0.0));
    let wz = g.water_height(Vec3::new(vp.x, vp.y, 1.0)).ok().flatten().unwrap_or(0.0);
    let boss_veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    for (slot, (rx, fy, dz)) in [
        (st.yacht_world.moored_boat, (-16.0f32, -5.0f32, 0.4f32)),
        (st.yacht_world.moored_jetski, (-13.0, 4.0, 0.4)),
        (st.yacht_world.sea_heli, (17.0, -5.0, YACHT_SEA_HELI_Z_OFFSET)),
    ] {
        if let Some(ch) = slot {
            if let Some(cv) = g.vehicle_from_handle(ch) {
                if Some(cv.address()) != boss_veh {
                    let want = rotate_local(Vec3::new(vp.x, vp.y, wz + dz), hdg, rx, fy, 0.0);
                    if let Ok(cp) = cv.position() {
                        let d = cp.distance(want);
                        if d > 24.0 {
                            let _ = cv.set_position(want);
                            let _ = cv.set_heading(hdg);
                        } else if d > 2.5 {
                            let to_x = (want.x - cp.x).clamp(-10.0, 10.0);
                            let to_y = (want.y - cp.y).clamp(-10.0, 10.0);
                            let _ = cv.set_velocity(Vec3::new(yvel.x + to_x * 0.6, yvel.y + to_y * 0.6, 0.0));
                        }
                    }
                }
            }
        }
    }

    // Keep deck NPCs safely aboard if a sharp turn nudges anyone overboard!
    for (di, &dh) in st.yacht_world.deck_dancers.iter().enumerate() {
        if let Some(p) = g.ped_from_handle(dh).filter(|p| is_ped_living(p)) {
            if p.position().is_ok_and(|q| q.distance(vp) > 13.5) {
                let (rx, fy) = YACHT_DANCER_SLOTS[di % YACHT_DANCER_SLOTS.len()];
                let dp = probe_yacht_surface(g, vp, hdg, rx, fy, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
                let _ = p.set_position(dp);
            }
        }
    }
    for (si, &(_, sh)) in st.yacht_world.deck_crew.iter().enumerate() {
        if let Some(p) = g.ped_from_handle(sh).filter(|p| is_ped_living(p)) {
            if p.position().is_ok_and(|q| q.distance(vp) > 14.5) {
                let (rx, fy) = YACHT_SOLDIER_SLOTS[si % YACHT_SOLDIER_SLOTS.len()];
                let sp = probe_yacht_surface(g, vp, hdg, rx, fy, YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
                let _ = p.set_position(sp);
            }
        }
    }

    st.yacht_world.deck_pos = probe_yacht_deck(g, vp, hdg);
    st.yacht_world.transit = Some(tr);
    false
}

/// 1 Hz tick maintaining the Owned Calder CB69 Superyacht, permanent blip, convoy fleet
/// (Sea Sparrow + Speedboat + Jet Ski), living deck (soldiers, dancers, Captain), Scuba Gear,
/// remote relocation / Beach Auto-Pickup / Soldier Shore Shuttle, and Spawn on Yacht!
pub(crate) fn tick_yacht_world(g: &Game<'_>, st: &mut ModState, now: u64) {
    if !st.heist.yacht_owned {
        if st.yacht_world.blip.is_some() || st.yacht_world.yacht.is_some() {
            cleanup_yacht_world(g, &mut st.yacht_world);
        }
        return;
    }

    // 0. Keep Scuba Gear active when toggled ON + cache live GTA VI radio stations.
    ensure_yacht_radio_stations(g, &mut st.yacht_world);
    if st.heist.yacht_scuba_on && !st.yacht_world.scuba_applied {
        let _ = apply_scuba_state_with_outfit(g, &mut st.yacht_world, true);
        st.yacht_world.scuba_applied = true;
    }

    // 0b. Advance real Captain-piloted CB69 sailing (or remote relocation timer when unstreamed)!
    if st.yacht_world.transit.is_some() {
        let _ = tick_yacht_sailing(g, st, now);
    }

    let anchor = st.heist.anchor_vec();

    // 1. Ensure permanent map blip exists at the current persisted anchorage.
    if st.yacht_world.blip.is_none_or(|b| !g.blip_exists(b)) {
        if let Ok(b) = g.add_blip(BlipType::LOCATION, anchor) {
            let _ = g.set_blip_style(b, BlipType::GREEN, true);
            let _ = g.set_blip_name(b, "Syndicate CB69 Yacht");
            st.yacht_world.blip = Some(b);
        }
    }

    let Ok(me) = g.player() else { return };
    let mut me_pos = me.position().unwrap_or(anchor);
    // v0.6.5: While waiting for the CB69 to stream & settle during Travel/Spawn-on-Yacht, keep the
    // player pinned at the anchorage if GTA VI's unstreamed-ocean check nudges them back to shore!
    if st.yacht_world.pending_teleport_ms.is_some() && !st.yacht_world.yacht_settled && me_pos.distance(anchor) > 80.0 {
        let hold = Vec3::new(anchor.x, anchor.y, 1.2);
        let _ = me.set_position(hold);
        let _ = me.set_velocity(Vec3::new(0.0, 0.0, 0.0));
        if let Ok(h) = me.handle() {
            let _ = natives::freeze_entity(g, h, true);
            st.yacht_world.player_frozen_for_tp = true;
        }
        me_pos = hold;
    }

    // 1b. Tick any active Beach Auto-Pickup / Soldier Shore Shuttle!
    if let Some(mut sh) = st.yacht_world.shuttle.take() {
        let mut keep = true;
        if let Some(bh) = sh.boat {
            if let Some(boat) = g.vehicle_from_handle(bh) {
                if !sh.settled && now.saturating_sub(sh.started_ms) >= 1_200 {
                    sh.settled = true;
                    secure_vehicle(g, &boat, "yacht-shuttle");
                    let _ = paint(st, &boat);
                    if let Some(drv) = sh.driver.and_then(|h| g.ped_from_handle(h)) {
                        let _ = natives::boat_to(g, &drv, &boat, sh.dest, 22.0, 10.0);
                        sh.last_order_ms = now;
                    }
                }
                let bp = boat.position().unwrap_or(sh.dest);
                let boss_in = me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == boat.address());
                if sh.for_boss {
                    if boss_in && now.saturating_sub(sh.last_order_ms) >= 2_500 {
                        // Ferry boss right back out to the CB69!
                        if let Some(drv) = sh.driver.and_then(|h| g.ped_from_handle(h)) {
                            let _ = natives::boat_to(g, &drv, &boat, anchor, 24.0, 14.0);
                            sh.last_order_ms = now;
                        }
                    } else if bp.distance(anchor) <= 22.0 && boss_in {
                        keep = false;
                    } else if now.saturating_sub(sh.started_ms) > 120_000 && !boss_in {
                        keep = false;
                    }
                } else if bp.distance(sh.dest) <= 18.0 || now.saturating_sub(sh.started_ms) > 45_000 {
                    keep = false;
                }
            } else {
                keep = false;
            }
        } else {
            keep = false;
        }
        if keep {
            st.yacht_world.shuttle = Some(sh);
        } else {
            let mut tmp = Some(sh);
            cleanup_shuttle(g, &mut tmp);
        }
    }

    // 2. Spawn on Yacht (startup after world loads ~5s, and on respawn after death!).
    if st.heist.yacht_spawn_point {
        if !st.yacht_world.startup_spawn_done && now >= 5_000 {
            st.yacht_world.startup_spawn_done = true;
            if me_pos.distance(anchor) > 60.0 {
                begin_ocean_warp_to_yacht(g, &mut st.yacht_world, anchor, now);
                let _ = crate::cs_notify(g, "Spawned on your Calder CB69 Superyacht.");
            }
        }
        let ds = me.death_state().unwrap_or(DeathState::Alive);
        let dead = ds != DeathState::Alive;
        if dead {
            st.yacht_world.was_dead = true;
        } else if st.yacht_world.was_dead && now.saturating_sub(st.yacht_world.last_respawn_tp_ms) > 10_000 {
            st.yacht_world.was_dead = false;
            st.yacht_world.last_respawn_tp_ms = now;
            begin_ocean_warp_to_yacht(g, &mut st.yacht_world, anchor, now);
            let _ = crate::cs_notify(g, "Respawned on your Calder CB69 Superyacht.");
        }
    } else {
        st.yacht_world.startup_spawn_done = true;
    }

    let dist = me_pos.distance(anchor);

    // 2b. Beach Auto-Pickup: walking on foot along a beach/shore within 65..350 m of anchored CB69
    //     launches a crew speedboat shuttle automatically (60 s cooldown)!
    if (65.0..=350.0).contains(&dist)
        && me.vehicle().ok().flatten().is_none()
        && st.yacht_world.shuttle.is_none()
        && now.saturating_sub(st.yacht_world.last_beach_pickup_ms) >= 60_000
    {
        let on_shore = me_pos.z <= 4.5
            && g.water_height(Vec3::new(me_pos.x, me_pos.y, 4.0))
                .ok()
                .flatten()
                .is_some();
        if on_shore {
            st.yacht_world.last_beach_pickup_ms = now;
            launch_yacht_shuttle(g, st, me_pos, true, None, now);
        }
    }

    // 3. Despawn cleanly when far away so pools stay light (never despawn mid-sailing!).
    if dist > YACHT_DESPAWN_M && st.yacht_world.transit.as_ref().is_none_or(|t| !t.sailing) {
        if st.yacht_world.yacht.is_some() || st.yacht_world.sea_heli.is_some() {
            despawn_yacht_entities(g, &mut st.yacht_world);
        }
        return;
    }

    // 4. Spawn Calder CB69 Superyacht when player approaches within YACHT_STREAM_M.
    if dist <= YACHT_STREAM_M {
        let yacht_alive = st.yacht_world.yacht.and_then(|h| g.vehicle_from_handle(h)).is_some();
        if !yacht_alive {
            if let Some((ym, ylabel)) = find_model_by_names(g, YACHT_MODELS) {
                let _ = g.request_model(ym);
                if g.is_model_loaded(ym).unwrap_or(false) {
                    let wz = g.water_height(Vec3::new(anchor.x, anchor.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    let spawn_pos = Vec3::new(anchor.x, anchor.y, wz + 0.3);
                    if let Ok(v) = g.spawn_vehicle(ym, spawn_pos, YACHT_HEADING) {
                        if let Ok(yh) = v.handle() {
                            st.yacht_world.yacht = Some(yh);
                            crate::empire::register_owned_vehicle(st, Some(yh));
                            st.yacht_world.yacht_model_label = ylabel.clone();
                            st.yacht_world.yacht_spawned_ms = now;
                            st.yacht_world.yacht_settled = false;
                            st.yacht_world.deck_populated = false;
                            viper::log!(
                                "crime-syndicate: owned superyacht spawned: {} ({:#x}) at ({:.1},{:.1},{:.2})",
                                ylabel, ym.hash(), spawn_pos.x, spawn_pos.y, spawn_pos.z
                            );
                        }
                    }
                }
            }
        }

        // 5. After 1.0s settle, secure & anchor CB69 solidly, measure lower deck, enable radio, spawn Deck Armory + living deck!
        if !st.yacht_world.yacht_settled && now.saturating_sub(st.yacht_world.yacht_spawned_ms) >= 1_000 {
            if let Some(yh) = st.yacht_world.yacht {
                if let Some(v) = g.vehicle_from_handle(yh) {
                    let vp = v.position().unwrap_or(anchor);
                    secure_vehicle(g, &v, "owned-yacht");
                    let _ = v.set_engine_on(st.heist.yacht_radio_on, true, false);
                    let _ = natives::freeze_entity(g, yh, true);
                    let _ = v.set_invincible(true);
                    let deck = probe_yacht_deck(g, vp, YACHT_HEADING);
                    st.yacht_world.deck_pos = deck;
                    st.yacht_world.yacht_settled = true;
                    apply_yacht_radio(g, st);
                    viper::log!(
                        "crime-syndicate: superyacht settled & anchored at ({:.1},{:.1},{:.2}), lower_deck=({:.1},{:.1},{:.2})",
                        vp.x, vp.y, vp.z, deck.x, deck.y, deck.z
                    );
                    spawn_deck_armory_props(g, &mut st.yacht_world, vp, YACHT_HEADING);
                    populate_yacht_deck(g, st, vp, YACHT_HEADING, now);
                }
            }
        }
        // Keep streaming & populating living CB69 deck NPCs across ticks until all slots spawn!
        if st.yacht_world.yacht_settled && !st.yacht_world.deck_populated {
            if let Some(vp) = st.yacht_world.yacht.and_then(|h| g.vehicle_from_handle(h)).and_then(|v| v.position().ok()) {
                populate_yacht_deck(g, st, vp, YACHT_HEADING, now);
            }
        }
        // Keep real Yacht Radio & lively party animations active on the settled CB69!
        if st.yacht_world.yacht_settled {
            if !st.yacht_world.radio_applied {
                apply_yacht_radio(g, st);
            }
            tick_yacht_party_anims(g, st, now);
        }

        // 6. Keep fleet convoy moored alongside the CB69: Sea Sparrow + Speedboat + Jet Ski!
        let boss_veh = me.vehicle().ok().flatten().map(|v| v.address());
        let heli_ok = st.yacht_world.sea_heli.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|hv| {
            if Some(hv.address()) == boss_veh {
                if let Some(sh) = st.yacht_world.sea_heli.take() {
                    let _ = natives::freeze_entity(g, sh, false);
                }
                return true;
            }
            hv.position().is_ok_and(|p| p.distance(anchor) < 90.0 && p.z > -3.0)
        });
        if st.yacht_world.yacht_settled && !heli_ok && st.yacht_world.sea_heli.is_none() {
            if let Some((hm, hlabel)) = find_model_by_names(g, SEA_HELI_MODELS) {
                let _ = g.request_model(hm);
                if g.is_model_loaded(hm).unwrap_or(false) {
                    let wz = g.water_height(Vec3::new(anchor.x, anchor.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    let heli_pos = rotate_local(Vec3::new(anchor.x, anchor.y, wz + YACHT_SEA_HELI_Z_OFFSET), YACHT_HEADING, 14.0, -5.0, 0.0);
                    if let Ok(hv) = g.spawn_vehicle(hm, heli_pos, YACHT_HEADING) {
                        if let Ok(hh) = hv.handle() {
                            st.yacht_world.sea_heli = Some(hh);
                            crate::empire::register_owned_vehicle(st, Some(hh));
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
                    let wz = g.water_height(Vec3::new(anchor.x, anchor.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    let moor = rotate_local(Vec3::new(anchor.x, anchor.y, wz + YACHT_SEA_HELI_Z_OFFSET), YACHT_HEADING, 16.0, -4.0, 0.0);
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
        // Moored Speedboat & Jet Ski alongside port side of CB69 (defer paint/secure until settled!).
        if st.yacht_world.yacht_settled && st.yacht_world.moored_boat.is_none() {
            if let Some((bm, _)) = find_model_by_names(g, YACHT_BOAT_MODELS) {
                let _ = g.request_model(bm);
                if g.is_model_loaded(bm).unwrap_or(false) {
                    let wz = g.water_height(Vec3::new(anchor.x, anchor.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    let bp = rotate_local(Vec3::new(anchor.x, anchor.y, wz + 0.4), YACHT_HEADING, -14.0, -4.0, 0.0);
                    if let Ok(bv) = g.spawn_vehicle(bm, bp, YACHT_HEADING) {
                        let bh = bv.handle().ok();
                        st.yacht_world.moored_boat = bh;
                        crate::empire::register_owned_vehicle(st, bh);
                        st.yacht_world.moored_boat_spawned_ms = now;
                        st.yacht_world.moored_boat_settled = false;
                    }
                }
            }
        } else if !st.yacht_world.moored_boat_settled
            && now.saturating_sub(st.yacht_world.moored_boat_spawned_ms) >= 1_500
        {
            if let Some(bv) = st.yacht_world.moored_boat.and_then(|h| g.vehicle_from_handle(h)) {
                secure_vehicle(g, &bv, "yacht-speedboat");
                let _ = paint(st, &bv);
                st.yacht_world.moored_boat_settled = true;
            }
        }
        if st.yacht_world.yacht_settled && st.yacht_world.moored_jetski.is_none() {
            if let Some((jm, _)) = find_model_by_names(g, YACHT_JETSKI_MODELS) {
                let _ = g.request_model(jm);
                if g.is_model_loaded(jm).unwrap_or(false) {
                    let wz = g.water_height(Vec3::new(anchor.x, anchor.y, 1.0)).ok().flatten().unwrap_or(0.0);
                    let jp = rotate_local(Vec3::new(anchor.x, anchor.y, wz + 0.4), YACHT_HEADING, -12.0, 5.0, 0.0);
                    if let Ok(jv) = g.spawn_vehicle(jm, jp, YACHT_HEADING) {
                        let jh = jv.handle().ok();
                        st.yacht_world.moored_jetski = jh;
                        crate::empire::register_owned_vehicle(st, jh);
                        st.yacht_world.moored_jetski_spawned_ms = now;
                        st.yacht_world.moored_jetski_settled = false;
                    }
                }
            }
        } else if !st.yacht_world.moored_jetski_settled
            && now.saturating_sub(st.yacht_world.moored_jetski_spawned_ms) >= 1_500
        {
            if let Some(jv) = st.yacht_world.moored_jetski.and_then(|h| g.vehicle_from_handle(h)) {
                secure_vehicle(g, &jv, "yacht-jetski");
                let _ = paint(st, &jv);
                st.yacht_world.moored_jetski_settled = true;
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
                    let _ = arm_up_from_yacht_deck_custom(g, &st.heist);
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
        return crate::cs_notify(g, "Complete the Military Jet Heist in High-Risk Ops to own the P-996 LAZER.");
    }
    if crate::debt_ceiling::player_in_lazer_handle(g).is_some() {
        drop(st);
        return crate::cs_notify(g, "You're already flying your P-996 LAZER! ($0 charged)");
    }
    let cost = if st.debug_free_calls { 0 } else { LAZER_CALL_COST };
    if cost > 0 {
        if let Err(msg) = empire::spend(g, &mut st, cost) {
            drop(st);
            return crate::cs_notify(g, &format!("Need {} to scramble your Military Jet: {msg}", fmt_money(cost as u64)));
        }
        save_store(g, &st);
    }
    let dest = Vec3::new(AIRSTRIP_PAD_LAZER.0, AIRSTRIP_PAD_LAZER.1, AIRSTRIP_PAD_LAZER.2);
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
    crate::cs_notify(g, &format!(
        "Your P-996 LAZER is ready at Wild Hog Airfield (green blip, waypoint set){fee_tag}."
    ))
}

pub(crate) fn travel_to_military_jet(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    {
        let st = state.borrow();
        if !st.heist.jet_owned {
            drop(st);
            return crate::cs_notify(g, "Complete the Military Jet Heist first to own the P-996 LAZER.");
        }
        if crate::debt_ceiling::player_in_lazer_handle(g).is_some() {
            drop(st);
            return crate::cs_notify(g, "You're already flying your P-996 LAZER! ($0 charged)");
        }
        if !st.lazer_world.requested {
            drop(st);
            call_military_jet(g, state)?;
        }
    }
    let now = g.now_ms();
    state.borrow_mut().lazer_world.pending_travel_ms = Some(now);
    let spot = Vec3::new(AIRSTRIP_PAD_LAZER.0 + 16.0, AIRSTRIP_PAD_LAZER.1 - 12.0, AIRSTRIP_PAD_LAZER.2 + 1.0);
    if let Ok(me) = g.player() {
        let _ = me.teleport(spot);
    }
    crate::cs_notify(g, "Heading to Wild Hog Airfield for your P-996 LAZER...")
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
    let dest = Vec3::new(AIRSTRIP_PAD_LAZER.0, AIRSTRIP_PAD_LAZER.1, AIRSTRIP_PAD_LAZER.2);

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
                    let canopy_ok = crate::natives::set_vehicle_door_open(g, &v, 0, false, false);
                    viper::log!("crime-syndicate: owned military jet canopy door_open(0, loose=false, instant=false) -> {canopy_ok}");
                    if let Ok(vh) = v.handle() {
                        st.lazer_world.vehicle = Some(vh);
                        crate::empire::register_owned_vehicle(st, Some(vh));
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
                crate::empire::apply_owned_tracker_strip_quiet(g, &v);
                secure_vehicle(g, &v, "owned-lazer");
                crate::empire::allow_native_aircraft_entry(g, &v);
                crate::empire::register_owned_vehicle(st, Some(vh));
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
// v0.6.4 / v0.7.1: Full Cinematic 5-Phase Live Prison Break Extraction
// -------------------------------------------------------------------------------------------------

pub(crate) const PRISON_HELI_MODELS: &[&str] = &["SuperVolito", "Volatus", "Swift", "Maverick"];
/// Leonida State Penitentiary cleared yard LZ (`v0.8.0`: scouted exact rotor-clear spot facing South `180°`).
pub(crate) const PRISON_YARD_LZ: Vec3 = Vec3::new(-5200.1, 1649.4, 22.7);
/// South touchdown heading (`180.0°` / `PI` rad) for clean rotor clearance in the prison yard.
pub(crate) const PRISON_YARD_HEADING_DEG: f32 = 180.0;
pub(crate) const PRISON_YARD_HEADING_RAD: f32 = core::f32::consts::PI;
/// v1.0.0-beta.9: Exact scouted Wild Hog Airstrip helipad coordinates & heading (`-2.0°` / `358.0°`).
/// Used for BOTH outbound extraction chopper staging and return landing!
pub(crate) const WILD_HOG_HELIPAD: Vec3 = Vec3::new(-7320.2, 3224.5, 6.3);
/// v1.0.0-beta.27: Safe Wild Hog runway drop-off spot (~20 m clear of the helipad) so the
/// Prison Break SUV (and Skip Trip!) NEVER parks on top of or collides with the extraction chopper.
pub(crate) const WILD_HOG_HELIPAD_SUV_DROP: Vec3 = Vec3::new(-7306.0, 3239.0, 6.3);
pub(crate) const WILD_HOG_HELIPAD_HEADING_DEG: f32 = 358.0;
pub(crate) const WILD_HOG_HELIPAD_HEADING_RAD: f32 = 358.0_f32 * core::f32::consts::PI / 180.0;
/// Radius around `WILD_HOG_HELIPAD` cleared of ambient helicopters before spawning or landing.
pub(crate) const AMBIENT_HELI_CLEAR_RADIUS_M: f32 = 45.0;
/// How long the post-Prison-Break pickup SUV holds a full stop waiting for the boss (2 minutes).
pub(crate) const POST_OP_SUV_WAIT_MS: u64 = 120_000;
/// Tight interior breach follow radius so squad soldiers follow the boss inside prison buildings.
pub(crate) const PRISON_INTERIOR_FOLLOW_M: f32 = 8.0;
/// Return extraction LZ = exact Wild Hog Airstrip Helipad (`-7320.2, 3224.5, 6.3`).
pub(crate) const PRISON_EXFIL_LZ: Vec3 = WILD_HOG_HELIPAD;
pub(crate) const PRISON_SPARE_RIFLE_HASH: u32 = crate::diversion::WEAPON_CARBINE_HASH;
pub(crate) const PRISON_SHOTGUN_HASH: u32 = 0x1D07_3A89; // WEAPON_PUMPSHOTGUN

/// Pure seat-reservation helper for the Prison Break extraction chopper.
/// Reserves: Pilot (`Seat::Driver`) + Boss (`1` passenger seat) + **Freed Captive (`1` reserved seat)**.
/// All remaining cabin passenger seats (capped to `1..=2` so 4-seat choppers stay 100% cabin-seated)
/// carry armed strike soldiers, ensuring there is ALWAYS an open seat for the prisoner we break out!
pub(crate) fn prison_break_strike_team_size(heli_cabin_passenger_seats: usize) -> usize {
    // Always reserve 2 passenger seats: 1 for player + 1 for the freed captive.
    heli_cabin_passenger_seats.saturating_sub(2).clamp(1, 2)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrisonBreakStage {
    /// Phase 1: Syndicate SUV rolls up and drops off the strike team (1 carrying 2 heavy firearms).
    SuvDropoff,
    /// Phase 2: Extraction chopper automatically flies in, lands nearby, and loads boss + strike team.
    ChopperPickup,
    /// Phase 3: Pilot flies directly to Leonida State Penitentiary and inserts the team inside the yard.
    FlightToPrison,
    /// Phase 4: Fight guards, reach captive, strike soldier hands over spare heavy rifle, captive follows
    /// reliably back to the waiting chopper!
    YardRescue,
    /// Phase 5a: Lift off from prison, lose the cops, and land safely outside the perimeter.
    EscapeChopper,
    /// Phase 5b: Safe landing debrief dialogue -> Syndicate SUV arrives, picks up captive + crew & departs!
    DebriefAndSuvPickup,
}

impl PrisonBreakStage {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::SuvDropoff => "SUV Pickup -> Wild Hog",
            Self::ChopperPickup => "Wild Hog Helipad",
            Self::FlightToPrison => "Flying to Prison",
            Self::YardRescue => "Prison Rescue",
            Self::EscapeChopper => "Chopper Escape",
            Self::DebriefAndSuvPickup => "Debrief & Waiting SUV",
        }
    }
}

pub(crate) struct PrisonBreakScene {
    pub(crate) stage: PrisonBreakStage,
    pub(crate) stage_ms: u64,
    pub(crate) last_order_ms: u64,
    // Phase 1 / Phase 5b SUV transport
    pub(crate) suv: Option<ScriptHandle>,
    pub(crate) suv_driver: Option<ScriptHandle>,
    pub(crate) suv_model: Model,
    pub(crate) suv_settled: bool,
    pub(crate) suv_spawned_ms: u64,
    pub(crate) suv_braking_ms: u64,
    pub(crate) suv_departing: bool,
    pub(crate) suv_pickup_boarded: bool,
    pub(crate) suv_pickup_boarded_ms: u64,
    /// v1.0.0-beta.9: True while SUV holds a rock-solid 0 m/s full stop waiting for Boss to board!
    pub(crate) suv_waiting_for_boss: bool,
    pub(crate) suv_boss_boarded: bool,
    pub(crate) suv_briefing_spoken: bool,
    // Phase 2..5 Extraction chopper + pilot
    pub(crate) heli: Option<ScriptHandle>,
    pub(crate) pilot: Option<ScriptHandle>,
    pub(crate) heli_model: Model,
    pub(crate) heli_spawned_ms: u64,
    pub(crate) heli_settled: bool,
    pub(crate) heli_landed: bool,
    pub(crate) heli_pickup_lz: Vec3,
    pub(crate) heli_climbed: bool,
    /// v0.8.0: Active no-fly airspace detour waypoints (avoiding VCIA & Mile Zero!) + yard landing
    /// timer (for clean fast touchdown + 15 s grouped parachute-drop fallback if obstructed!).
    pub(crate) detour_queue: Vec<Vec3>,
    pub(crate) yard_approach_ms: u64,
    pub(crate) yard_land_ordered: bool,
    pub(crate) yard_para_dropped: bool,
    pub(crate) enroute_dialogue_beat: u8,
    // Strike team + Freed captive
    pub(crate) strike_crew: Vec<ScriptHandle>,
    pub(crate) strike_blips: Vec<Blip>,
    pub(crate) strike_dead: Vec<bool>,
    pub(crate) fallen_names: Vec<String>,
    pub(crate) mourning_spoken: bool,
    pub(crate) reward_paid: bool,
    pub(crate) post_suv_invite_spoken: bool,
    pub(crate) strike_names: Vec<String>,
    pub(crate) strike_models: Vec<Model>,
    pub(crate) strike_stuck: Vec<(Option<(Vec3, u64)>, u64)>,
    pub(crate) strike_target_count: usize,
    pub(crate) captive: Option<ScriptHandle>,
    pub(crate) captive_name: String,
    pub(crate) captive_model: Model,
    pub(crate) captive_rescued: bool,
    pub(crate) captive_armed_by_crew: bool,
    pub(crate) captive_stuck_anchor: Option<(Vec3, u64)>,
    pub(crate) captive_last_climb_ms: u64,
    pub(crate) escape_clear_since_ms: Option<u64>,
    pub(crate) debrief_spoken: bool,
    pub(crate) blip: Option<Blip>,
    pub(crate) heli_blip: Option<Blip>,
    /// v0.8.0 / v0.9.1: Dedicated live entity blip on the captive soldier ped so
    /// the player can immediately spot and reach them inside the prison yard!
    pub(crate) captive_blip: Option<Blip>,
    /// v0.9.1: Auto-spawned friendly Diversion Chopper covering extraction takeoff!
    pub(crate) cover_heli: Option<ScriptHandle>,
    pub(crate) cover_pilot: Option<ScriptHandle>,
    pub(crate) cover_gunner: Option<ScriptHandle>,
    pub(crate) cover_gunner2: Option<ScriptHandle>,
    pub(crate) cover_blip: Option<Blip>,
    /// v1.0.0-beta.14: Auto-loaded player-recorded `prison_break_flight_path.txt` + every-frame
    /// smooth Catmull-Rom playback state for outbound (`FlightToPrison`) & return (`EscapeChopper`).
    pub(crate) recorded_path: Option<crate::flight_path::FlightRecording>,
    pub(crate) last_frame_ms: u64,
    pub(crate) playback_t_ms: f32,
    pub(crate) playback_stage: PrisonBreakStage,
    pub(crate) outbound_finished: bool,
    pub(crate) return_finished: bool,
}

pub(crate) fn cleanup_prison_break_scene(g: &Game<'_>, scene: &mut Option<PrisonBreakScene>) {
    if let Some(sc) = scene.take() {
        if let Some(b) = sc.blip {
            let _ = g.remove_blip(b);
        }
        if let Some(b) = sc.heli_blip {
            let _ = g.remove_blip(b);
        }
        if let Some(b) = sc.captive_blip {
            let _ = g.remove_blip(b);
        }
        if let Some(b) = sc.cover_blip {
            let _ = g.remove_blip(b);
        }
        for b in sc.strike_blips {
            let _ = g.remove_blip(b);
        }
        let boss_veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
        if let Some(ch) = sc.captive {
            if let Some(p) = g.ped_from_handle(ch) {
                let _ = p.delete();
            }
        }
        for gh in sc.strike_crew {
            if let Some(p) = g.ped_from_handle(gh) {
                let _ = p.delete();
            }
        }
        for h_opt in [sc.cover_gunner2, sc.cover_gunner, sc.cover_pilot, sc.pilot, sc.suv_driver] {
            if let Some(ph) = h_opt {
                if let Some(p) = g.ped_from_handle(ph) {
                    let _ = p.delete();
                }
            }
        }
        if let Some(ch) = sc.cover_heli {
            if let Some(v) = g.vehicle_from_handle(ch) {
                let _ = v.delete();
            }
        }
        if let Some(sh) = sc.suv {
            if let Some(v) = g.vehicle_from_handle(sh) {
                let _ = natives::freeze_entity(g, sh, false);
                if Some(v.address()) != boss_veh {
                    let _ = v.delete();
                }
            }
        }
        if let Some(hh) = sc.heli {
            if let Some(v) = g.vehicle_from_handle(hh) {
                let _ = natives::freeze_entity(g, hh, false);
                if Some(v.address()) != boss_veh {
                    let _ = v.delete();
                }
            }
        }
    }
}

/// Optional skip helper during `PrisonBreakStage::FlightToPrison` so players who want to jump straight
/// to final approach over the prison yard can do so without losing the full cinematic flow.
pub(crate) fn skip_prison_break_flight(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<bool> {
    let mut st = state.borrow_mut();
    let Some(ref mut sc) = st.prison_break_scene else { return Ok(false) };
    if sc.stage != PrisonBreakStage::FlightToPrison {
        return Ok(false);
    }
    let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) else { return Ok(false) };
    let approach = Vec3::new(PRISON_YARD_LZ.x, PRISON_YARD_LZ.y, PRISON_YARD_LZ.z + 22.0);
    let _ = hv.set_position(approach);
    let _ = hv.set_heading(PRISON_YARD_HEADING_RAD);
    let _ = hv.set_velocity(Vec3::ZERO);
    sc.detour_queue.clear();
    sc.heli_climbed = true;
    sc.last_order_ms = 0;
    drop(st);
    let _ = crate::cs_notify(g, "Skipped cruise — extraction chopper descending into Leonida State Penitentiary yard!");
    Ok(true)
}

/// Launches the full 5-phase playable cinematic Prison Break extraction RIGHT WHERE YOU STAND
/// (zero teleport!): SUV strike team drop-off -> auto extraction chopper pickup -> flight & yard
/// insertion -> rescue & spare-rifle hand-off + active following -> escape, debrief & SUV pickup!
pub(crate) fn launch_live_prison_break(g: &Game<'_>, state: &core::cell::RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if !st.heist.prison_break_available {
        if st.heist.force_unlocked {
            st.heist.prison_break_available = true;
            if st.heist.prison_break_captive_name.is_empty() {
                st.heist.prison_break_captive_name = String::from("Elite Captive");
            }
        } else {
            drop(st);
            return crate::cs_notify(g, "No Elite soldier is currently locked in Leonida State Penitentiary.");
        }
    }
    if let Some(ref sc) = st.prison_break_scene {
        let lbl = sc.stage.label();
        drop(st);
        return crate::cs_notify(g, &format!("Live Prison Break already active ({lbl})!"));
    }
    let me = g.player()?;
    let me_pos = me.position()?;
    // v0.9.2: Guard against launching SUV + Chopper Prison Break while airborne in a helicopter/plane!
    if let Ok(Some(pv)) = me.vehicle() {
        let agl = natives::vehicle_height_above_ground(g, &pv).unwrap_or(0.0);
        if agl > 15.0 {
            drop(st);
            return crate::cs_notify(
                g,
                "Land on solid ground before launching the SUV + Chopper Prison Break!",
            );
        }
    }

    let captive_name = if st.heist.prison_break_captive_name.is_empty() {
        String::from("Elite Captive")
    } else {
        st.heist.prison_break_captive_name.clone()
    };
    let captive_id = st.heist.prison_break_captive_id;
    let captive_hash = captive_id
        .and_then(|cid| st.soldiers.iter().find(|s| s.id == cid))
        .map(|s| if s.model_hash != 0 { s.model_hash } else { gang_model_hash(s.id as u64) })
        .unwrap_or_else(|| gang_model_hash(0x9121));
    let captive_model = Model::from_hash(captive_hash);
    let _ = g.request_model(captive_model);

    // Resolve Luxury SUV & 4-seat Extraction Chopper (preferring SuperVolito/Maverick/Swift with
    // cabin space for Pilot + Boss + Strike Team + 1 STRICTLY RESERVED seat for the freed prisoner!).
    let suv_model = empire::garage_model(g, &mut st, LUXURY_SUV_GARAGE_IDX)
        .or_else(|| find_model_by_names(g, &["Baller ST-D", "Rebla GTS", "Dubsta", "Baller"]))
        .map(|(m, _)| m)
        .unwrap_or_else(|| Model::from_hash(viper_rt::hash::joaat("baller") as u64));
    let heli_model = find_model_by_names(g, PRISON_HELI_MODELS)
        .map(|(m, _)| m)
        .unwrap_or_else(|| Model::from_hash(viper_rt::hash::joaat("supervolito") as u64));
    let _ = g.request_model(suv_model);
    let _ = g.request_model(heli_model);
    let pilot_m = Model::from_hash(empire::SPECIALIST_PILOT.model_hash);
    let drv_m = Model::from_hash(empire::SPECIALIST_CHAUFFEUR.model_hash);
    let _ = g.request_model(pilot_m);
    let _ = g.request_model(drv_m);

    // Reserve 1 passenger seat for Boss + 1 passenger seat for the freed captive (default 3 cabin
    // passenger seats -> 1 strike soldier; 4+ cabin passenger seats -> up to 2 strike soldiers).
    let strike_target_count = prison_break_strike_team_size(4); // 2 soldiers (trimmed to heli capacity on spawn!)
    let mut strike_names = Vec::new();
    let mut strike_models = Vec::new();
    for s in st
        .soldiers
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available) && Some(s.id) != captive_id)
        .take(strike_target_count)
    {
        let mh = if s.model_hash != 0 { s.model_hash } else { gang_model_hash(s.id as u64) };
        let m = Model::from_hash(mh);
        let _ = g.request_model(m);
        strike_names.push(s.codename.clone());
        strike_models.push(m);
    }
    while strike_models.len() < strike_target_count {
        let idx = strike_models.len() as u64;
        let m = Model::from_hash(gang_model_hash(0x57A1 + idx));
        let _ = g.request_model(m);
        strike_names.push(format!("Strike-{}", idx + 1));
        strike_models.push(m);
    }

    let now = g.now_ms();
    st.prison_break_scene = Some(PrisonBreakScene {
        stage: PrisonBreakStage::SuvDropoff,
        stage_ms: now,
        last_order_ms: 0,
        suv: None,
        suv_driver: None,
        suv_model,
        suv_settled: false,
        suv_spawned_ms: 0,
        suv_braking_ms: 0,
        suv_departing: false,
        suv_pickup_boarded: false,
        suv_pickup_boarded_ms: 0,
        suv_waiting_for_boss: false,
        suv_boss_boarded: false,
        suv_briefing_spoken: false,
        heli: None,
        pilot: None,
        heli_model,
        heli_spawned_ms: 0,
        heli_settled: false,
        heli_landed: false,
        heli_pickup_lz: WILD_HOG_HELIPAD,
        heli_climbed: false,
        detour_queue: Vec::new(),
        yard_approach_ms: 0,
        yard_land_ordered: false,
        yard_para_dropped: false,
        enroute_dialogue_beat: 0,
        strike_crew: Vec::new(),
        strike_blips: Vec::new(),
        strike_dead: Vec::new(),
        fallen_names: Vec::new(),
        mourning_spoken: false,
        reward_paid: false,
        post_suv_invite_spoken: false,
        strike_names,
        strike_models,
        strike_stuck: Vec::new(),
        strike_target_count,
        captive: None,
        captive_name: captive_name.clone(),
        captive_model,
        captive_rescued: false,
        captive_armed_by_crew: false,
        captive_stuck_anchor: None,
        captive_last_climb_ms: 0,
        escape_clear_since_ms: None,
        debrief_spoken: false,
        blip: None,
        heli_blip: None,
        captive_blip: None,
        cover_heli: None,
        cover_pilot: None,
        cover_gunner: None,
        cover_gunner2: None,
        cover_blip: None,
        recorded_path: g
            .read_mod_file(crate::flight_path::PRISON_BREAK_FLIGHT_PATH_FILE)
            .ok()
            .and_then(|b| core::str::from_utf8(&b).ok().and_then(crate::flight_path::FlightRecording::deserialize)),
        last_frame_ms: now,
        playback_t_ms: 0.0,
        playback_stage: PrisonBreakStage::SuvDropoff,
        outbound_finished: false,
        return_finished: false,
    });
    st.push_log(format!(
        "[PRISON BREAK] Cinematic extraction launched for {} — SUV strike team inbound!",
        format_elite_name(&captive_name)
    ));
    drop(st);

    // v1.0.0-beta.10: Do NOT grant the player's tactical vest on the street at launch — it is
    // issued seamlessly ONLY once the player boards the Strike Team SUV (so it never pops in!).
    if let Some((w, _)) = find_weapon_by_candidates(g, BigArmCategory::AssaultRifle.weapon_candidates()) {
        let _ = g.give_weapon(&me, w, 360);
    }
    crate::cs_notify(
        g,
        &format!(
            "PRISON BREAK LIVE! Your armored strike squad is rolling up in the SUV — hop in to gear up and roll to Wild Hog Helipad for {captive_name}!"
        ),
    )
}

/// v1.0.0-beta.14: Every-frame (`g.every(0)`) smooth Catmull-Rom flight playback for Prison Break's
/// extraction chopper whenever `prison_break_flight_path.txt` exists in the mod folder!
/// Flies outbound (`outbound_takeoff -> prison_lz_touchdown`) during `FlightToPrison` and return
/// (`escape_liftoff -> wild_hog_return_landing`) during `EscapeChopper`. No-op when unrecorded!
pub(crate) fn tick_prison_break_heli_fast(g: &Game<'_>, st: &mut ModState) {
    let Some(ref mut sc) = st.prison_break_scene else { return };
    let Some(ref rec) = sc.recorded_path else { return };
    let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) else { return };
    if !hv.is_alive() {
        return;
    }
    let range = match sc.stage {
        PrisonBreakStage::FlightToPrison => rec.prison_outbound_range(),
        PrisonBreakStage::EscapeChopper => rec.prison_return_range(),
        _ => None,
    };
    let Some((start, end)) = range else { return };

    let now = g.now_ms();
    if sc.playback_stage != sc.stage {
        sc.playback_stage = sc.stage;
        sc.playback_t_ms = 0.0;
        sc.last_frame_ms = now;
    }
    let dt_ms = now.saturating_sub(sc.last_frame_ms).clamp(1, 50);
    sc.last_frame_ms = now;
    let dt_s = (dt_ms as f32) * 0.001;

    let Ok(hpos) = hv.position() else { return };
    let cur_hdg = hv.heading().unwrap_or(0.0);

    let Some(pose) = crate::flight_path::sample_segment_spline(
        &rec.samples,
        start,
        end,
        sc.playback_t_ms,
        false,
    ) else {
        return;
    };
    sc.playback_t_ms += dt_ms as f32;

    // v1.0.0-beta.19: Zero-stutter physics steering — NEVER calls set_heading or set_position!
    crate::flight_path::drive_aircraft_smooth_physics(
        g,
        &hv,
        hpos,
        pose.pos,
        pose.vel,
        pose.heading,
        pose.on_ground,
        72.0,
    );

    if pose.finished {
        let _ = hv.set_velocity(Vec3::ZERO);
        if sc.stage == PrisonBreakStage::FlightToPrison {
            sc.outbound_finished = true;
        } else if sc.stage == PrisonBreakStage::EscapeChopper {
            sc.return_finished = true;
        }
    }
}

/// Helper: maintains reliable sprint-following + fence-climb / gate-warp recovery for any on-foot
/// Prison Break ally (freed captive or strike soldier) so nobody ever stalls behind prison gates!
fn keep_prison_ally_following(
    g: &Game<'_>,
    me: &viper::Ped<'_>,
    me_pos: Vec3,
    ally: &viper::Ped<'_>,
    offset: Vec3,
    stuck_anchor: &mut Option<(Vec3, u64)>,
    last_climb_ms: &mut u64,
    now: u64,
) {
    let Ok(apos) = ally.position() else { return };
    if ally.vehicle().ok().flatten().is_some() {
        *stuck_anchor = None;
        return;
    }
    let dist = apos.distance(me_pos);
    // Keep friendly relationship & never target the boss.
    if natives::in_combat(g, ally, Some(me)) {
        let _ = natives::clear_tasks_in_seat(g, ally);
    }
    // Check fence/wall stuck recovery (2 s TASK_CLIMB, 6.5 s safe catch-up behind boss).
    match crate::decide_stuck_follow_action(stuck_anchor, apos, dist, *last_climb_ms, now) {
        crate::StuckFollowAction::Climb => {
            *last_climb_ms = now;
            let _ = natives::task_climb(g, ally);
            return;
        }
        crate::StuckFollowAction::WarpBehindBoss => {
            let hdg = me.heading().unwrap_or(0.0);
            let (s, c) = sin_cos(hdg);
            let bx = me_pos.x + s * 2.5 + offset.x * 0.5;
            let by = me_pos.y - c * 2.5 + offset.y * 0.5;
            let bz = crate::resolve_ground_z(g, bx, by, me_pos.z + 3.0);
            let _ = ally.set_position(Vec3::new(bx, by, bz + 0.15));
            let _ = ally.follow(&me.entity(), offset, viper::Gait::Sprint, None);
            return;
        }
        crate::StuckFollowAction::None => {}
    }
    // If far (> 12 m) or follow task expired/inactive, immediately refresh follow!
    let follow_active = ally
        .task_of(viper::TaskKind::FOLLOW)
        .map(|t| t.status(g).is_active())
        .unwrap_or(false);
    let fighting = natives::in_combat(g, ally, None);
    if dist > 12.0 || (!follow_active && (!fighting || dist > 8.0)) {
        let _ = ally.follow(&me.entity(), offset, viper::Gait::Sprint, None);
    }
}

/// v0.9.1: Spawns the captive Elite inmate EARLY in the prison yard (well before touchdown) with
/// guaranteed fallback model, resolved ground Z, safe invulnerability while captive, and a
/// persistent green friendly map blip (`BlipType::LOCATION` + `FRIENDLY` + `GREEN`) so they are
/// ALWAYS waiting at the yard waypoint!
fn ensure_prison_captive_spawned(g: &Game<'_>, sc: &mut PrisonBreakScene, allow_fallback: bool) {
    if sc.captive.is_some() {
        return;
    }
    let _ = g.request_model(sc.captive_model);
    let chosen = if g.is_model_loaded(sc.captive_model).unwrap_or(false) {
        Some(sc.captive_model)
    } else if allow_fallback {
        sc.strike_models
            .iter()
            .copied()
            .find(|&m| g.is_model_loaded(m).unwrap_or(false))
    } else {
        None
    };
    let Some(cm) = chosen else { return };
    let cz = crate::resolve_ground_z(g, PRISON_YARD_CAPTIVE.x, PRISON_YARD_CAPTIVE.y, PRISON_YARD_CAPTIVE.z + 6.0);
    let cpos = Vec3::new(
        PRISON_YARD_CAPTIVE.x,
        PRISON_YARD_CAPTIVE.y,
        cz.max(PRISON_YARD_CAPTIVE.z - 2.0) + 0.15,
    );
    if let Ok(cp) = g.spawn_ped(cm, cpos, 1.0) {
        crate::make_crew(g, &cp);
        natives::keep_calm(g, &cp);
        let _ = cp.set_proof(viper::DamageType::BULLET, true);
        let _ = cp.set_proof(viper::DamageType::MELEE, true);
        let _ = cp.set_proof(viper::DamageType::EXPLOSION, true);
        sc.captive = cp.handle().ok();
        if sc.captive_blip.is_none() {
            if let Ok(cb) = g.add_blip_on_ped(BlipType::LOCATION, &cp) {
                let _ = g.set_blip_style(cb, BlipType::FRIENDLY, true);
                let _ = g.set_blip_style(cb, BlipType::GREEN, true);
                let _ = g.set_blip_name(cb, &format!("Captive Soldier ({})", sc.captive_name));
                sc.captive_blip = Some(cb);
            }
        }
    }
}

/// v1.0.0-beta.27: Unified upstream road-node spawner — ALWAYS spawns upstream driving forward
/// toward the player (`dot(lane_dir, to_player) > 0.5`), NEVER in water, NEVER clipping ground!
fn find_open_road_spawn(g: &Game<'_>, me_pos: Vec3, _hdg: f32) -> (Vec3, f32) {
    empire::find_upstream_road_spawn(g, me_pos, 0x5B01)
}

/// v1.0.0-beta.6: Resolves a real GTA VI 1.0.2.1 live-catalog big arm (Assault Rifle / Shotgun)
/// instead of a stale GTA V weapon hash so Prison Break strike crew & rescued captives ALWAYS
/// visibly hold and fire heavy rifles/shotguns!
fn resolve_prison_big_arm(g: &Game<'_>, secondary_shotgun: bool) -> viper::Weapon {
    if secondary_shotgun {
        if let Some((w, _)) = find_weapon_by_candidates(g, BigArmCategory::Shotgun.weapon_candidates()) {
            return w;
        }
    }
    if let Some((w, _)) = find_weapon_by_candidates(g, BigArmCategory::AssaultRifle.weapon_candidates()) {
        return w;
    }
    if let Some((w, _)) = find_weapon_by_candidates(g, BigArmCategory::Shotgun.weapon_candidates()) {
        return w;
    }
    viper::Weapon::from_hash(if secondary_shotgun { PRISON_SHOTGUN_HASH } else { PRISON_SPARE_RIFLE_HASH })
}

/// v1.0.0-beta.6: Sets mutual `Hate` between `RelationshipGroup::PLAYER` (our strike crew) and
/// Leonida law enforcement / prison guard / military groups so crew aggressively open fire on
/// prison guards & cops during the Prison Break yard shootout!
fn set_prison_hostile_relationships(g: &Game<'_>) {
    for grp_name in ["COP", "SECURITY_GUARD", "PRIVATE_SECURITY", "ARMY", "PRISONER"] {
        let grp = viper::RelationshipGroup::from_hash(viper_rt::hash::joaat(grp_name));
        let _ = g.set_relationship(viper::RelationshipGroup::PLAYER, grp, viper::Relationship::Hate);
    }
}

/// v1.0.0-beta.6: Triggers panic & scatter (`flee_from_point`) on any non-crew, non-captive,
/// non-player ambient NPCs standing inside the chopper landing zone (`radius_m <= 40 m`) so
/// bystanders run clear instead of standing idly under descending rotors!
fn panic_bystanders_near_lz(g: &Game<'_>, sc: &PrisonBreakScene, me: &viper::Ped<'_>, lz: Vec3) {
    let me_addr = me.address();
    let mut protected: Vec<usize> = Vec::with_capacity(10);
    protected.push(me_addr);
    for h_opt in [sc.suv_driver, sc.pilot, sc.captive, sc.cover_pilot, sc.cover_gunner, sc.cover_gunner2] {
        if let Some(p) = h_opt.and_then(|h| g.ped_from_handle(h)) {
            protected.push(p.address());
        }
    }
    for &sh in &sc.strike_crew {
        if let Some(p) = g.ped_from_handle(sh) {
            protected.push(p.address());
        }
    }
    for p in g.peds_near(lz, 40.0) {
        if !is_ped_living(&p) || protected.contains(&p.address()) {
            continue;
        }
        if p.vehicle().ok().flatten().is_some() {
            continue;
        }
        let _ = p.flee_from_point(lz);
    }
}

/// v1.0.0-beta.9: Pure predicate — should an ambient vehicle near `WILD_HOG_HELIPAD` be cleared
/// before spawning/landing our extraction chopper?
pub(crate) fn should_clear_ambient_pad_vehicle(
    dist_m: f32,
    is_protected: bool,
    is_occupied_by_player: bool,
) -> bool {
    !is_protected && !is_occupied_by_player && dist_m <= AMBIENT_HELI_CLEAR_RADIUS_M
}

/// v1.0.0-beta.9: Deletes any ambient helicopters/aircraft occupying `WILD_HOG_HELIPAD` before
/// our extraction chopper spawns or lands so the pad is 100% obstacle-free.
fn clear_ambient_helis_at_pad(
    g: &Game<'_>,
    pad: Vec3,
    keep_handles: &[Option<ScriptHandle>],
    player_veh_addr: Option<usize>,
) {
    let mut keep_addrs: Vec<usize> = Vec::with_capacity(keep_handles.len());
    for h_opt in keep_handles {
        if let Some(v) = h_opt.and_then(|h| g.vehicle_from_handle(h)) {
            keep_addrs.push(v.address());
        }
    }
    for v in g.vehicles() {
        let addr = v.address();
        let is_protected = keep_addrs.contains(&addr);
        let is_player_veh = player_veh_addr == Some(addr);
        let dist = v.position().map_or(f32::MAX, |p| p.distance(pad));
        if should_clear_ambient_pad_vehicle(dist, is_protected, is_player_veh) {
            let _ = v.delete();
        }
    }
}

/// v1.0.0-beta.9: Pure predicate — should a strike soldier actively sprint-follow the boss into
/// the prison interior (`> 8.0 m` tight breach tether)?
pub(crate) fn should_follow_inside_prison(dist_to_boss_m: f32) -> bool {
    dist_to_boss_m > PRISON_INTERIOR_FOLLOW_M
}

/// v1.0.0-beta.9: Alignment-reactive SUV briefing line spoken when the boss boards the SUV for
/// the drive to Wild Hog Helipad.
pub(crate) fn prison_suv_briefing_line(tone: crate::natives::ProfileTone, captive_name: &str) -> String {
    let cap = format_elite_name(captive_name);
    match tone {
        crate::natives::ProfileTone::Professional => format!(
            "Vests are on, rifles hot, boss. Taking you straight to Wild Hog Helipad — Vega's spinning up the bird to get {cap} out clean."
        ),
        crate::natives::ProfileTone::Street => format!(
            "Everybody's vested up and locked in, boss. Heading to Wild Hog Helipad now — Vega's got the chopper waiting to bust {cap} out!"
        ),
        crate::natives::ProfileTone::Psycho => format!(
            "Vests on, safeties off, boss — heading to Wild Hog Helipad right now! Say the word at the pen and we'll burn the yard down getting {cap} out!"
        ),
    }
}

/// v1.0.0-beta.9: Dedicated mourning dialogue for the return chopper flight / debrief when one or
/// more strike soldiers died during the Prison Break. Returns `(captive_line, crew_or_pilot_line)`.
pub(crate) fn prison_mourning_dialogue_lines(
    fallen: &[String],
    captive_name: &str,
    tone: crate::natives::ProfileTone,
) -> (String, String) {
    let who = if fallen.len() == 1 {
        fallen[0].clone()
    } else if fallen.len() >= 2 {
        format!("{} and {}", fallen[0], fallen[1])
    } else {
        String::from("our people")
    };
    let captive_line = format!(
        "Wait... {who} didn't make it? Damn it... they died getting me out of that yard. I'll never forget what they did for me, boss."
    );
    let crew_line = match tone {
        crate::natives::ProfileTone::Psycho => format!(
            "{who} went down taking guards with 'em, {captive_name}. We'll make Leonida pay twice over for every drop."
        ),
        _ => format!(
            "{who} held the line so we could bring you home, {captive_name}. We're pouring one out for them tonight."
        ),
    };
    (captive_line, crew_line)
}

/// v1.0.0-beta.9: Alignment-reactive `"You coming, boss?"` invite spoken by the post-op waiting SUV.
pub(crate) fn prison_post_suv_invite_line(tone: crate::natives::ProfileTone) -> &'static str {
    match tone {
        crate::natives::ProfileTone::Professional => {
            "You coming, boss? Hop in and drop a waypoint — I'll take you straight wherever you need."
        }
        crate::natives::ProfileTone::Street => {
            "You coming, boss? Jump in and mark the map — we'll drop you off before we head back."
        }
        crate::natives::ProfileTone::Psycho => {
            "Uh—you coming, boss? Engine's idling, doors unlocked — just hop in and point where to drive!"
        }
    }
}

/// v1.0.0-beta.9: Detects newly fallen strike soldiers, removes their living green squadmate blip,
/// replaces it with a red KIA marker, and records their name for return mourning dialogue!
fn update_dead_strike_blips(g: &Game<'_>, sc: &mut PrisonBreakScene) {
    while sc.strike_dead.len() < sc.strike_crew.len() {
        sc.strike_dead.push(false);
    }
    for i in 0..sc.strike_crew.len() {
        if sc.strike_dead[i] {
            continue;
        }
        let living = g.ped_from_handle(sc.strike_crew[i]).is_some_and(|p| is_ped_living(&p));
        if !living {
            sc.strike_dead[i] = true;
            let name = sc
                .strike_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("Strike-{}", i + 1));
            if !sc.fallen_names.contains(&name) {
                sc.fallen_names.push(name.clone());
            }
            if i < sc.strike_blips.len() {
                let old_b = sc.strike_blips[i];
                let _ = g.remove_blip(old_b);
                if let Some(p) = g.ped_from_handle(sc.strike_crew[i]) {
                    if let Ok(pos) = p.position() {
                        if let Ok(nb) = g.add_blip(BlipType::OBJECTIVE, pos) {
                            let _ = g.set_blip_style(nb, BlipType::RED, true);
                            let _ = g.set_blip_name(nb, &format!("KIA: {name}"));
                            sc.strike_blips[i] = nb;
                        }
                    }
                }
            }
        }
    }
}

/// v0.9.3 / v1.0.0-beta.6 / v1.0.0-beta.9: Arms a Prison Break strike soldier with real GTA VI
/// catalog heavy big arms (Assault Rifle + Shotgun) AND tactical body armor (`give_armour(2)`),
/// forces the weapon visibly into their right hand, clears `keep_calm`, and sets aggressive combat
/// attributes + hostile guard relationships!
fn arm_prison_strike_ped(g: &Game<'_>, sp: &viper::Ped<'_>, idx: usize) {
    let rifle = resolve_prison_big_arm(g, false);
    let shotgun = resolve_prison_big_arm(g, true);
    let _ = sp.give_armour(2);
    natives::stop_calm(g, sp);
    natives::fighter(g, sp);
    set_prison_hostile_relationships(g);
    let _ = g.give_weapon(sp, rifle, 480);
    let _ = g.give_weapon(sp, shotgun, 96);
    let primary = if idx % 2 == 1 { shotgun } else { rifle };
    let _ = sp.select_weapon(primary);
    let _ = natives::force_weapon_in_hand(g, sp, primary.hash());
    let _ = sp.set_combat_attribute(46, true); // BF_AlwaysFight
    let _ = sp.set_combat_attribute(5, true);  // BF_CanFightArmedPedsWhenNotArmed
    let _ = sp.set_combat_attribute(0, true);  // BF_CanUseCover
    let _ = sp.set_combat_attribute(42, true); // BF_MoveToLocationBeforeCoverSearch
    let _ = sp.set_accuracy(82);
}

/// v0.9.3: Pure atmospheric en-route crew dialogue beats during `FlightToPrison`.
pub(crate) fn prison_enroute_dialogue_line(beat: u8, captive_name: &str) -> Option<(bool, String)> {
    let cap = format_elite_name(captive_name);
    match beat {
        0 => Some((
            false,
            format!("Stay sharp, everybody. Nobody from this family rots in Leonida State — we're bringing {cap} home."),
        )),
        1 => Some((
            false,
            format!("Damn right. {cap} pulled me out of a Vice Beach crossfire last month — they'd be on this bird for any of us."),
        )),
        2 => Some((
            false,
            format!("Masks tight, carbines hot, safety off. Spare rifle's strapped for {cap} the second we hit the yard."),
        )),
        3 => Some((
            true,
            String::from("Ten seconds to the yard! Cover Chopper's rolling in overhead to draw tower fire — move fast on touchdown!"),
        )),
        _ => None,
    }
}

/// v0.9.3: Pure physics-guided smooth descent assist for Prison Break chopper landing at the
/// prison yard (ZERO teleports, ZERO heading snaps — gently nudges downward velocity only when
/// hovering lazily above the yard so touchdown finishes crisply in ~6–10 s!).
pub(crate) fn prison_heli_descent_nudge(
    flat_yard_m: f32,
    agl_m: f32,
    vel_z: f32,
    approach_elapsed_ms: u64,
) -> Option<f32> {
    if flat_yard_m <= 28.0 && agl_m > 3.5 && approach_elapsed_ms >= 3_000 && vel_z > -4.5 {
        let target_vz = if agl_m > 14.0 { -4.8 } else { -2.4 };
        Some((vel_z - 1.2).max(target_vz))
    } else {
        None
    }
}

/// v0.9.1 / v0.9.3: Spawns an automatic friendly Diversion Chopper with pilot + 2 armed cabin
/// gunners engaging prison guards & pursuing police! Uses safe ~85–95 m lateral + +52 m AGL
/// orbit when deployed over a landed yard heli (visible overhead & actively suppressing guards!),
/// or `>= 135 m` lateral offset if deployed mid-air while airborne.
fn spawn_prison_takeoff_diversion_chopper(
    g: &Game<'_>,
    sc: &mut PrisonBreakScene,
    around: Vec3,
    now: u64,
    heist_masks: bool,
    player_airborne: bool,
) {
    let sp = if player_airborne {
        Vec3::new(around.x + 135.0, around.y - 95.0, around.z + 55.0)
    } else {
        Vec3::new(around.x + 82.0, around.y - 52.0, around.z + 52.0)
    };
    let Ok(ch) = g.spawn_vehicle(sc.heli_model, sp, 0.8) else { return };
    let _ = ch.set_engine_on(true, true, false);
    natives::set_vehicle_engine_health(g, &ch, 3500.0);
    sc.cover_heli = ch.handle().ok();
    if let Ok(cb) = g.add_blip_on_vehicle(BlipType::LOCATION, &ch) {
        let _ = g.set_blip_style(cb, BlipType::FRIENDLY, true);
        let _ = g.set_blip_style(cb, BlipType::GREEN, true);
        let _ = g.set_blip_name(cb, "Syndicate Cover Chopper");
        sc.cover_blip = Some(cb);
    }
    let pm = sc
        .strike_models
        .first()
        .copied()
        .unwrap_or_else(|| Model::from_hash(empire::SPECIALIST_PILOT.model_hash));
    if let Ok(pilot) = g.spawn_ped(pm, sp + Vec3::new(0.0, 0.0, 3.0), 0.8) {
        crate::make_crew(g, &pilot);
        crate::masks::equip_robbery_mask(g, &pilot, now ^ 0xC07E_0001, heist_masks);
        let _ = pilot.put_in_vehicle(&ch, Seat::Driver);
        let _ = natives::heli_fly_intercept(g, &pilot, &ch, PRISON_COMPOUND + Vec3::new(0.0, 0.0, 52.0), 26.0, 38);
        sc.cover_pilot = pilot.handle().ok();
    }
    for (g_idx, seat) in [(0usize, Seat::Passenger(0)), (1usize, Seat::Passenger(1))] {
        if let Ok(gunner) = g.spawn_ped(pm, sp + Vec3::new(2.0 + g_idx as f32, 0.0, 3.0), 0.8) {
            crate::make_crew(g, &gunner);
            natives::fighter(g, &gunner);
            crate::masks::equip_robbery_mask(g, &gunner, now ^ (0xC07E_0002 + g_idx as u64), heist_masks);
            arm_prison_strike_ped(g, &gunner, g_idx);
            let _ = gunner.put_in_vehicle(&ch, seat);
            let _ = gunner.fight_nearby(PRISON_COMPOUND, 200.0);
            if g_idx == 0 {
                sc.cover_gunner = gunner.handle().ok();
            } else {
                sc.cover_gunner2 = gunner.handle().ok();
            }
        }
    }
}

/// v0.9.2: Formats an Elite soldier's display name without ever duplicating the `"Elite "` prefix
/// (since recruited Elite soldiers' codenames already start with `"Elite "`!).
pub(crate) fn format_elite_name(name: &str) -> String {
    if name.starts_with("Elite ") {
        String::from(name)
    } else {
        format!("Elite {name}")
    }
}

/// Pure Prison Break fail check: returns `Some(reason)` if the player died (`WASTED`), the
/// extraction chopper was destroyed mid-flight, or the captive died — preventing post-death
/// `wanted == 0` from ever falsely awarding a clean extraction victory!
pub(crate) fn prison_break_fail_reason(
    player_alive: bool,
    stage: PrisonBreakStage,
    heli_alive: Option<bool>,
    captive_alive: Option<bool>,
) -> Option<&'static str> {
    if !player_alive {
        return Some("You were killed during the breakout.");
    }
    if matches!(stage, PrisonBreakStage::FlightToPrison | PrisonBreakStage::EscapeChopper)
        && heli_alive == Some(false)
    {
        return Some("The extraction helicopter was destroyed.");
    }
    if matches!(stage, PrisonBreakStage::YardRescue | PrisonBreakStage::EscapeChopper)
        && captive_alive == Some(false)
    {
        return Some("The captive soldier was killed during the breakout.");
    }
    None
}

/// 1 Hz tick driving the full 5-phase cinematic Prison Break extraction sequence.
pub(crate) fn tick_prison_break_scene(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Some(mut sc) = st.prison_break_scene.take() else { return };
    let Ok(me) = g.player() else {
        st.prison_break_scene = Some(sc);
        return;
    };
    let Ok(me_pos) = me.position() else {
        st.prison_break_scene = Some(sc);
        return;
    };

    // v0.9.2 [CRITICAL B1]: Immediately fail & abort Prison Break if the player dies (`WASTED`),
    // the extraction chopper is destroyed mid-flight, or the captive is killed!
    let heli_alive = sc.heli.map(|h| g.vehicle_from_handle(h).is_some_and(|v| v.is_alive()));
    let captive_alive = sc.captive.map(|h| g.ped_from_handle(h).is_some_and(|p| p.is_alive()));
    if let Some(reason) = prison_break_fail_reason(me.is_alive(), sc.stage, heli_alive, captive_alive) {
        let mut opt = Some(sc);
        cleanup_prison_break_scene(g, &mut opt);
        let msg = format!(
            "PRISON BREAK FAILED: {reason} Your captive remains in Leonida State Penitentiary — retry anytime!"
        );
        st.push_log(format!("[PRISON BREAK] {msg}"));
        let _ = crate::cs_notify(g, &msg);
        return;
    }

    // Clean up departed drop-off SUV once it's far away.
    if sc.suv_departing && sc.stage != PrisonBreakStage::DebriefAndSuvPickup {
        if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
            if sv.position().is_ok_and(|p| p.distance(me_pos) >= 115.0)
                || now.saturating_sub(sc.stage_ms) >= 18_000
            {
                if let Some(dh) = sc.suv_driver.take() {
                    if let Some(p) = g.ped_from_handle(dh) {
                        let _ = p.delete();
                    }
                }
                if let Some(sh) = sc.suv.take() {
                    if let Some(v) = g.vehicle_from_handle(sh) {
                        let _ = v.delete();
                    }
                }
                sc.suv_departing = false;
            }
        }
    }

    // Keep extraction chopper pilot protected from carjacking & peaceful boarding active.
    if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
        empire::protect_driver_from_jack(&pilot, true);
    }

    match sc.stage {
        // -----------------------------------------------------------------------------------------
        // PHASE 1: Syndicate SUV rolls up and drops off the armed strike team (1 carrying 2 rifles)
        // -----------------------------------------------------------------------------------------
        PrisonBreakStage::SuvDropoff => {
            let elapsed = now.saturating_sub(sc.stage_ms);
            let drv_m = Model::from_hash(empire::SPECIALIST_CHAUFFEUR.model_hash);
            let fb_m = Model::from_hash(gang_model_hash(0x57A1));
            let _ = g.request_model(sc.suv_model);
            let _ = g.request_model(drv_m);
            let _ = g.request_model(fb_m);
            for &sm in &sc.strike_models {
                let _ = g.request_model(sm);
            }
            if sc.suv.is_none() {
                if g.is_model_loaded(sc.suv_model).unwrap_or(false) {
                    let hdg = me.heading().unwrap_or(0.0);
                    let (sp, shdg) = find_open_road_spawn(g, me_pos, hdg);
                    if let Ok(v) = g.spawn_vehicle(sc.suv_model, sp, shdg) {
                        if let Ok(vh) = v.handle() {
                            sc.suv = Some(vh);
                            sc.suv_spawned_ms = now;
                            sc.suv_settled = false;
                            empire::register_owned_vehicle(st, Some(vh));
                            if let Ok(b) = g.add_blip_on_vehicle(BlipType::CAR, &v) {
                                let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                                let _ = g.set_blip_name(b, "Strike Team SUV");
                                sc.blip = Some(b);
                            }
                        }
                    }
                }
            } else if !sc.suv_settled && now.saturating_sub(sc.suv_spawned_ms) >= 350 {
                // v0.8.0: Wait until at least one driver/strike ped model is ACTUALLY loaded before
                // settling the SUV so the driver & strike crew can NEVER silently fail to spawn!
                let any_ped_ready = g.is_model_loaded(drv_m).unwrap_or(false)
                    || g.is_model_loaded(fb_m).unwrap_or(false)
                    || sc.strike_models.iter().any(|&m| g.is_model_loaded(m).unwrap_or(false));
                if !any_ped_ready && elapsed < 10_000 {
                    st.prison_break_scene = Some(sc);
                    return;
                }
                if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
                    let _ = sv.repair();
                    empire::apply_owned_tracker_strip_quiet(g, &sv);
                    // v1.0.0-beta.27: Place SUV squarely on asphalt so it NEVER clips halfway through ground!
                    let _ = natives::on_ground_properly(g, &sv);
                    let _ = natives::set_vehicle_doors_locked(g, &sv, 1);
                    let _ = natives::set_vehicle_doors_locked_for_player(g, &sv, false);
                    let _ = sv.set_engine_on(true, true, false);
                    let _ = paint(st, &sv);
                    let sv_pos = sv.position().unwrap_or(me_pos);
                    let use_drv = if g.is_model_loaded(drv_m).unwrap_or(false) {
                        drv_m
                    } else if let Some(&m) = sc.strike_models.iter().find(|&&m| g.is_model_loaded(m).unwrap_or(false)) {
                        m
                    } else {
                        fb_m
                    };
                    if let Ok(drv) = g.spawn_ped(use_drv, sv_pos + Vec3::new(1.0, 0.0, 0.2), 0.0) {
                        crate::make_crew(g, &drv);
                        natives::keep_calm(g, &drv);
                        natives::good_driver(g, &drv);
                        empire::protect_driver_from_jack(&drv, true);
                        let _ = drv.put_in_vehicle(&sv, Seat::Driver);
                        sc.suv_driver = drv.handle().ok();
                        let _ = natives::drive_on_roads_flags(
                            g,
                            &drv,
                            &sv,
                            me_pos,
                            24.0,
                            14.0,
                            natives::ROAD_DRIVING_PICKUP,
                        );
                    }
                    // Seat >= 2 armed strike soldiers inside SUV cabin (soldier #0 packs Carbine + Shotgun).
                    let rifle = viper::Weapon::from_hash(PRISON_SPARE_RIFLE_HASH);
                    let shotgun = viper::Weapon::from_hash(PRISON_SHOTGUN_HASH);
                    let need_crew = sc.strike_target_count.max(2);
                    for i in 0..need_crew {
                        let pm = sc.strike_models.get(i).copied().unwrap_or(use_drv);
                        let use_pm = if g.is_model_loaded(pm).unwrap_or(false) { pm } else { use_drv };
                        if let Ok(sp) = g.spawn_ped(use_pm, sv_pos + Vec3::new(-1.0, i as f32, 0.2), 0.0) {
                            crate::make_crew(g, &sp);
                            natives::fighter(g, &sp);
                            crate::masks::equip_robbery_mask(g, &sp, now.wrapping_add(i as u64 * 31), st.heist_masks);
                            arm_prison_strike_ped(g, &sp, i);
                            // v1.0.0-beta.27: Seat strike crew in front-right Passenger(0) & rear-left
                            // Passenger(1) so rear-right curbside BACKSEAT Passenger(2) is ALWAYS wide
                            // open for Jason!
                            let _ = sp.put_in_vehicle(&sv, Seat::Passenger(i as u8));
                            if let Ok(sh) = sp.handle() {
                                sc.strike_crew.push(sh);
                                sc.strike_stuck.push((None, 0));
                            }
                        }
                    }
                    sc.suv_settled = true;
                    sc.last_order_ms = now;
                }
            } else if sc.suv_settled {
                let suv_dist = sc
                    .suv
                    .and_then(|h| g.vehicle_from_handle(h))
                    .and_then(|v| v.position().ok())
                    .map_or(f32::MAX, |p| p.distance(me_pos));
                let arrived = suv_dist <= 22.0;
                // v0.8.0: If the SUV gets jammed on traffic > 30 m away after 14 s, bring it cleanly
                // onto the road 22 m from the player so it ALWAYS visibly pulls up!
                if !arrived && elapsed >= 14_000 && elapsed < 20_000 && suv_dist > 30.0 {
                    if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
                        let hdg = me.heading().unwrap_or(0.0);
                        let (s, c) = sin_cos(hdg);
                        let near_probe = Vec3::new(me_pos.x - s * 22.0, me_pos.y + c * 22.0, me_pos.z);
                        let (np, nhdg) = natives::road_node_near(g, near_probe)
                            .filter(|(p, _)| (14.0..=30.0).contains(&p.distance(me_pos)))
                            .unwrap_or_else(|| {
                                let gz = crate::resolve_ground_z(g, near_probe.x, near_probe.y, me_pos.z + 6.0);
                                (Vec3::new(near_probe.x, near_probe.y, gz + 0.5), crate::heading_toward(near_probe, me_pos))
                            });
                        let _ = sv.set_position(np);
                        let _ = sv.set_heading(nhdg);
                        let _ = sv.set_velocity(Vec3::ZERO);
                        if let Some(drv) = sc.suv_driver.and_then(|h| g.ped_from_handle(h)) {
                            let _ = natives::drive_on_roads_flags(
                                g,
                                &drv,
                                &sv,
                                me_pos,
                                20.0,
                                12.0,
                                natives::ROAD_DRIVING_PICKUP,
                            );
                        }
                        sc.last_order_ms = now;
                    }
                }
                if !arrived && elapsed < 22_000 {
                    if now.saturating_sub(sc.last_order_ms) >= 3_000 {
                        if let (Some(sv), Some(drv)) = (
                            sc.suv.and_then(|h| g.vehicle_from_handle(h)),
                            sc.suv_driver.and_then(|h| g.ped_from_handle(h)),
                        ) {
                            let _ = natives::drive_on_roads_flags(
                                g,
                                &drv,
                                &sv,
                                me_pos,
                                24.0,
                                12.0,
                                natives::ROAD_DRIVING_PICKUP,
                            );
                            sc.last_order_ms = now;
                        }
                    }
                } else {
                    // v1.0.0-beta.9: New Prison Break Launch Structure:
                    // (1) SUV pulls up to Boss and holds a ROCK-SOLID 0 m/s full stop until Boss boards!
                    // (2) Once Boss boards, play alignment-reactive briefing dialogue and drive to
                    //     exact Wild Hog Helipad (-7320.2, 3224.5, 6.3, hdg -2 deg), clearing any
                    //     ambient helicopters on the pad and staging our extraction chopper hot!
                    let boss_in_suv = sc
                        .suv
                        .and_then(|h| g.vehicle_from_handle(h))
                        .is_some_and(|sv| me.vehicle().ok().flatten().is_some_and(|pv| pv.address() == sv.address()));

                    if !sc.suv_boss_boarded {
                        if boss_in_suv {
                            sc.suv_boss_boarded = true;
                            sc.suv_waiting_for_boss = false;
                            sc.last_order_ms = 0;
                            // v1.0.0-beta.10: Issue the player's tactical vest / body armor seamlessly
                            // INSIDE the SUV once boarded (never popping in on the street at launch!).
                            let _ = me.give_armour(2);
                            let _ = g.set_waypoint(WILD_HOG_HELIPAD_SUV_DROP);
                            if !sc.suv_briefing_spoken {
                                sc.suv_briefing_spoken = true;
                                let tone = crate::natives::read_profile_tone(g, st.alignment);
                                let line = prison_suv_briefing_line(tone, &sc.captive_name);
                                if let Some(drv) = sc.suv_driver.and_then(|h| g.ped_from_handle(h)) {
                                    let speech_on = st.speech;
                                    let mut talk = core::mem::take(&mut st.talk);
                                    talk::say_coordinated_role(
                                        g,
                                        &mut talk,
                                        speech_on,
                                        &drv,
                                        "Driver",
                                        &line,
                                        SpeakerRole::Crew,
                                        Priority::High,
                                        Mode::Auto,
                                        true,
                                    );
                                    st.talk = talk;
                                }
                            }
                            if let (Some(sv), Some(drv)) = (
                                sc.suv.and_then(|h| g.vehicle_from_handle(h)),
                                sc.suv_driver.and_then(|h| g.ped_from_handle(h)),
                            ) {
                                empire::release_vehicle_full_stop(g, &sv);
                                let _ = natives::clear_tasks_in_seat(g, &drv);
                                let _ = natives::drive_on_roads_flags(
                                    g,
                                    &drv,
                                    &sv,
                                    WILD_HOG_HELIPAD_SUV_DROP,
                                    30.0,
                                    14.0,
                                    natives::ROAD_DRIVING_FAST,
                                );
                                sc.last_order_ms = now;
                            }
                            crate::cs_notify_or_defer(
                                g,
                                st,
                                String::from("Driving to Wild Hog Airstrip Helipad — Vega is prepping the extraction chopper!"),
                            );
                        } else {
                            // Hold SUV at rock-solid 0 m/s full stop until Boss climbs inside!
                            if !sc.suv_waiting_for_boss {
                                sc.suv_waiting_for_boss = true;
                                if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
                                    empire::hold_vehicle_full_stop(g, &sv, sc.suv_driver, true, true);
                                    empire::secure_vehicle(g, &sv, "prison-suv-pickup");
                                }
                                if let Some(drv) = sc.suv_driver.and_then(|h| g.ped_from_handle(h)) {
                                    let speech_on = st.speech;
                                    let mut talk = core::mem::take(&mut st.talk);
                                    talk::say_coordinated_role(
                                        g,
                                        &mut talk,
                                        speech_on,
                                        &drv,
                                        "Driver",
                                        "Strike squad's ready in the back, boss. Hop in — taking you straight to Wild Hog Helipad!",
                                        SpeakerRole::Crew,
                                        Priority::High,
                                        Mode::Auto,
                                        true,
                                    );
                                    st.talk = talk;
                                }
                                crate::cs_notify_or_defer(
                                    g,
                                    st,
                                    String::from("Strike Team SUV pulled up and stopped! Board the SUV to roll to Wild Hog Helipad."),
                                );
                            }
                        }
                        st.prison_break_scene = Some(sc);
                        return;
                    }

                    // Boss is aboard the SUV: drive to WILD_HOG_HELIPAD_SUV_DROP (~20 m clear of the chopper on Wild Hog runway)!
                    let suv_pos = sc
                        .suv
                        .and_then(|h| g.vehicle_from_handle(h))
                        .and_then(|v| v.position().ok())
                        .unwrap_or(me_pos);
                    let dist_pad = suv_pos.distance(WILD_HOG_HELIPAD);
                    let dist_drop = suv_pos.distance(WILD_HOG_HELIPAD_SUV_DROP);

                    // Within 180 m of Wild Hog Helipad: clear ambient helis & spawn our chopper hot on the pad!
                    if dist_pad <= 180.0 && sc.heli.is_none() {
                        let _ = g.request_model(sc.heli_model);
                        if g.is_model_loaded(sc.heli_model).unwrap_or(false) {
                            let pv_addr = me.vehicle().ok().flatten().map(|v| v.address());
                            clear_ambient_helis_at_pad(g, WILD_HOG_HELIPAD, &[sc.suv, sc.heli], pv_addr);
                            if let Ok(hv) = g.spawn_vehicle(sc.heli_model, WILD_HOG_HELIPAD, WILD_HOG_HELIPAD_HEADING_RAD) {
                                let _ = hv.repair();
                                empire::apply_owned_tracker_strip_quiet(g, &hv);
                                let _ = hv.set_engine_on(true, true, false);
                                let _ = hv.set_velocity(Vec3::ZERO);
                                let _ = paint(st, &hv);
                                if let Ok(hh) = hv.handle() {
                                    sc.heli = Some(hh);
                                    sc.heli_spawned_ms = now;
                                    empire::register_owned_vehicle(st, Some(hh));
                                    if let Ok(hb) = g.add_blip_on_vehicle(BlipType::LOCATION, &hv) {
                                        let _ = g.set_blip_style(hb, BlipType::FRIENDLY, true);
                                        let _ = g.set_blip_style(hb, BlipType::GREEN, true);
                                        let _ = g.set_blip_name(hb, "Extraction Chopper (Wild Hog)");
                                        sc.heli_blip = Some(hb);
                                    }
                                }
                                let pm = Model::from_hash(empire::SPECIALIST_PILOT.model_hash);
                                let _ = g.request_model(pm);
                                let use_pm = if g.is_model_loaded(pm).unwrap_or(false) { pm } else { fb_m };
                                if let Ok(pilot) = g.spawn_ped(use_pm, WILD_HOG_HELIPAD + Vec3::new(0.0, 0.0, 2.0), WILD_HOG_HELIPAD_HEADING_RAD) {
                                    crate::make_crew(g, &pilot);
                                    natives::keep_calm(g, &pilot);
                                    empire::protect_driver_from_jack(&pilot, true);
                                    crate::masks::equip_robbery_mask(g, &pilot, now ^ 0x7E6A_0001, st.heist_masks);
                                    let _ = pilot.put_in_vehicle(&hv, Seat::Driver);
                                    sc.pilot = pilot.handle().ok();
                                }
                                sc.heli_settled = true;
                                sc.heli_landed = true;
                            }
                        }
                    }

                    if dist_drop > 18.0 && boss_in_suv {
                        if now.saturating_sub(sc.last_order_ms) >= 4_000 {
                            if let (Some(sv), Some(drv)) = (
                                sc.suv.and_then(|h| g.vehicle_from_handle(h)),
                                sc.suv_driver.and_then(|h| g.ped_from_handle(h)),
                            ) {
                                let _ = natives::drive_on_roads_flags(
                                    g,
                                    &drv,
                                    &sv,
                                    WILD_HOG_HELIPAD_SUV_DROP,
                                    30.0,
                                    14.0,
                                    natives::ROAD_DRIVING_FAST,
                                );
                                sc.last_order_ms = now;
                            }
                        }
                        st.prison_break_scene = Some(sc);
                        return;
                    }

                    // Arrived at Wild Hog Helipad (or boss stepped out near pad): stop SUV & unload strike squad!
                    if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
                        empire::hold_vehicle_full_stop(g, &sv, sc.suv_driver, true, true);
                        for (i, &sh) in sc.strike_crew.iter().enumerate() {
                            if let Some(sp) = g.ped_from_handle(sh) {
                                let _ = sp.leave_vehicle_with(&sv, 0);
                                if sp.vehicle().ok().flatten().is_some() {
                                    let _ = sp.leave_vehicle_warp(&sv);
                                }
                                arm_prison_strike_ped(g, &sp, i);
                                let cname = sc.strike_names.get(i).map_or("Strike Crew", |s| s.as_str());
                                if sc.strike_blips.len() <= i {
                                    if let Ok(cb) = g.add_blip_on_ped(BlipType::LOCATION, &sp) {
                                        let _ = g.set_blip_style(cb, BlipType::FRIENDLY, true);
                                        let _ = g.set_blip_style(cb, BlipType::GREEN, true);
                                        let _ = g.set_blip_name(cb, cname);
                                        sc.strike_blips.push(cb);
                                    }
                                }
                            }
                        }
                        if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                            for (i, &sh) in sc.strike_crew.iter().enumerate() {
                                if let Some(sp) = g.ped_from_handle(sh) {
                                    let _ = sp.enter_vehicle(&hv, Seat::Passenger((i + 2) as u8), viper::Gait::Sprint, Some(8_000));
                                }
                            }
                        }
                    }
                    if let Some(b) = sc.blip.take() {
                        let _ = g.remove_blip(b);
                    }
                    sc.heli_pickup_lz = WILD_HOG_HELIPAD;
                    sc.stage = PrisonBreakStage::ChopperPickup;
                    sc.stage_ms = now;
                    sc.last_order_ms = 0;
                    crate::cs_notify_or_defer(
                        g,
                        st,
                        String::from("Arrived at Wild Hog Helipad! Extraction chopper is hot on the pad — board to launch for the prison!"),
                    );
                }
            }
        }

        // -----------------------------------------------------------------------------------------
        // PHASE 2: Extraction chopper automatically arrives, lands nearby & loads Boss + Strike Team
        // -----------------------------------------------------------------------------------------
        PrisonBreakStage::ChopperPickup => {
            let elapsed = now.saturating_sub(sc.stage_ms);
            // Keep strike team following boss while waiting for chopper.
            for (i, &sh) in sc.strike_crew.iter().enumerate() {
                if let Some(sp) = g.ped_from_handle(sh) {
                    if is_ped_living(&sp) && !sc.heli_landed {
                        let off = Vec3::new(-1.8 + (i as f32) * 2.2, -2.0, 0.0);
                        let (anc, lc) = &mut sc.strike_stuck[i];
                        keep_prison_ally_following(g, &me, me_pos, &sp, off, anc, lc, now);
                    }
                }
            }

            if sc.heli.is_none() {
                let _ = g.request_model(sc.heli_model);
                let pm = Model::from_hash(empire::SPECIALIST_PILOT.model_hash);
                let _ = g.request_model(pm);
                if g.is_model_loaded(sc.heli_model).unwrap_or(false) {
                    // Spawn airborne 135 m away using 2-stage freeze-settle!
                    let lz = sc.heli_pickup_lz;
                    let air_sp = Vec3::new(lz.x + 115.0, lz.y - 65.0, lz.z + 48.0);
                    let hdg = crate::heading_toward(air_sp, lz);
                    if let Ok(hv) = g.spawn_vehicle(sc.heli_model, air_sp, hdg) {
                        if let Ok(hh) = hv.handle() {
                            let _ = natives::freeze_entity(g, hh, true);
                            let _ = hv.set_velocity(Vec3::ZERO);
                            sc.heli = Some(hh);
                            sc.heli_spawned_ms = now;
                            sc.heli_settled = false;
                            empire::register_owned_vehicle(st, Some(hh));
                            if let Ok(b) = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &hv) {
                                let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                                let _ = g.set_blip_name(b, "Extraction Chopper");
                                sc.heli_blip = Some(b);
                            }
                        }
                    }
                }
            } else if !sc.heli_settled && now.saturating_sub(sc.heli_spawned_ms) >= 300 {
                if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                    let _ = hv.repair();
                    empire::apply_owned_tracker_strip_quiet(g, &hv);
                    let _ = hv.set_engine_on(true, true, false);
                    let _ = paint(st, &hv);
                    // Trim strike team if chopper has fewer passenger seats so 1 seat ALWAYS stays
                    // reserved for the freed prisoner!
                    let pass_seats = hv.passenger_seats().unwrap_or(3) as usize;
                    let allowed_strike = prison_break_strike_team_size(pass_seats);
                    while sc.strike_crew.len() > allowed_strike {
                        if let Some(extra_h) = sc.strike_crew.pop() {
                            if let Some(p) = g.ped_from_handle(extra_h) {
                                let _ = p.delete();
                            }
                        }
                        let _ = sc.strike_stuck.pop();
                    }
                    let hv_pos = hv.position().unwrap_or(sc.heli_pickup_lz);
                    // v0.9.3: Prefer a mask-compatible crew model when `heist_masks` is ON so the
                    // extraction chopper pilot ALWAYS wears a visible robbery mask/balaclava!
                    let pm = if st.heist_masks {
                        sc.strike_models
                            .first()
                            .copied()
                            .filter(|&m| g.is_model_loaded(m).unwrap_or(false))
                            .unwrap_or_else(|| Model::from_hash(empire::SPECIALIST_PILOT.model_hash))
                    } else {
                        Model::from_hash(empire::SPECIALIST_PILOT.model_hash)
                    };
                    let use_pm = if g.is_model_loaded(pm).unwrap_or(false) {
                        pm
                    } else {
                        sc.strike_models.first().copied().unwrap_or(pm)
                    };
                    if let Ok(pilot) = g.spawn_ped(use_pm, hv_pos, 0.0) {
                        crate::make_crew(g, &pilot);
                        natives::keep_calm(g, &pilot);
                        empire::protect_driver_from_jack(&pilot, true);
                        crate::masks::equip_robbery_mask(g, &pilot, now ^ 0x5645_4741, st.heist_masks);
                        let _ = pilot.put_in_vehicle(&hv, Seat::Driver);
                        let _ = natives::heli_to(g, &pilot, &hv, sc.heli_pickup_lz, 28.0);
                        sc.pilot = pilot.handle().ok();
                    }
                    if let Some(hh) = sc.heli {
                        let _ = natives::freeze_entity(g, hh, false);
                    }
                    let _ = hv.set_engine_on(true, true, false);
                    let _ = hv.set_velocity(Vec3::new(0.0, 0.0, 2.0));
                    sc.heli_settled = true;
                    sc.last_order_ms = now;
                }
            } else if sc.heli_settled {
                if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                    let hpos = hv.position().unwrap_or(sc.heli_pickup_lz);
                    let gz = crate::resolve_ground_z(g, hpos.x, hpos.y, hpos.z + 5.0);
                    let agl = hpos.z - gz;
                    if !sc.heli_landed {
                        let d_lz = hpos.distance(sc.heli_pickup_lz);
                        if d_lz <= 50.0 {
                            panic_bystanders_near_lz(g, &sc, &me, sc.heli_pickup_lz);
                        }
                        let spd = hv.velocity().map(|v| crate::sqrt_f32(v.x * v.x + v.y * v.y + v.z * v.z)).unwrap_or(0.0);
                        // v0.9.1: ZERO ground-snap teleport! Wait for natural GTA VI helicopter touchdown (`agl <= 3.8`).
                        if d_lz <= 35.0 && agl <= 3.8 && spd <= 4.0 {
                            let _ = hv.set_engine_on(true, true, false);
                            if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
                                let _ = natives::clear_tasks_in_seat(g, &pilot);
                                let speech_on = st.speech;
                                let mut talk = core::mem::take(&mut st.talk);
                                talk::say_coordinated_role(
                                    g,
                                    &mut talk,
                                    speech_on,
                                    &pilot,
                                    "Vega",
                                    &format!(
                                        "Extraction bird is down! Climb aboard — keeping a seat open for {}.",
                                        sc.captive_name
                                    ),
                                    SpeakerRole::Specialist,
                                    Priority::High,
                                    Mode::Auto,
                                    true,
                                );
                                st.talk = talk;
                            }
                            sc.heli_landed = true;
                            sc.stage_ms = now;
                            // Task strike team to board Seats 2.. (leaving Seat 0 for Boss, Seat 1 for Captive!).
                            for (i, &sh) in sc.strike_crew.iter().enumerate() {
                                if let Some(sp) = g.ped_from_handle(sh) {
                                    let seat = Seat::Passenger((i + 2) as u8);
                                    let _ = sp.enter_vehicle(&hv, seat, viper::Gait::Sprint, Some(8_000));
                                }
                            }
                        } else if now.saturating_sub(sc.last_order_ms) >= 4_500 && elapsed < 60_000 {
                            if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
                                let _ = natives::heli_to(g, &pilot, &hv, sc.heli_pickup_lz, 20.0);
                                sc.last_order_ms = now;
                            }
                        }
                    } else {
                        // Landed & waiting for Boss + Strike Team to board!
                        // Auto-seat assist for strike crew after 6 s so nobody stalls outside.
                        if now.saturating_sub(sc.stage_ms) >= 6_000 {
                            for (i, &sh) in sc.strike_crew.iter().enumerate() {
                                if let Some(sp) = g.ped_from_handle(sh) {
                                    if is_ped_living(&sp) && sp.vehicle().ok().flatten().is_none() {
                                        let seat = Seat::Passenger((i + 2) as u8);
                                        if sp.put_in_vehicle(&hv, seat).is_err() {
                                            let _ = sp.put_in_vehicle(&hv, Seat::Passenger(1));
                                        }
                                    }
                                }
                            }
                        }
                        let boss_in = me.vehicle().ok().flatten().is_some_and(|pv| pv.address() == hv.address());
                        if boss_in {
                            // Seat any remaining strike soldier cleanly before lift-off!
                            for (i, &sh) in sc.strike_crew.iter().enumerate() {
                                if let Some(sp) = g.ped_from_handle(sh) {
                                    if is_ped_living(&sp) && sp.vehicle().ok().flatten().is_none() {
                                        let seat = Seat::Passenger((i + 2) as u8);
                                        if sp.put_in_vehicle(&hv, seat).is_err() {
                                            let _ = sp.put_in_vehicle(&hv, Seat::Passenger(1));
                                        }
                                    }
                                }
                            }
                            sc.stage = PrisonBreakStage::FlightToPrison;
                            sc.stage_ms = now;
                            sc.heli_landed = false;
                            sc.heli_climbed = false;
                            sc.last_order_ms = 0;
                            sc.yard_approach_ms = 0;
                            sc.yard_para_dropped = false;
                            // v0.8.0: Plan automatic no-fly detours around VCIA & Mile Zero Air Station!
                            let h_now = hv.position().unwrap_or(me_pos);
                            if let Some((wps, zone)) = empire::heli_plan_no_fly_detours(h_now, PRISON_YARD_LZ, 0) {
                                sc.detour_queue = wps;
                                crate::cs_notify_or_defer(
                                    g,
                                    st,
                                    format!("Vega: Routing around {zone} restricted airspace on approach to Leonida State Pen!"),
                                );
                            } else {
                                sc.detour_queue.clear();
                                crate::cs_notify_or_defer(
                                    g,
                                    st,
                                    format!("Lifting off for Leonida State Penitentiary to rescue {}!", sc.captive_name),
                                );
                            }
                            let _ = g.set_waypoint(PRISON_YARD_CAPTIVE);
                            if let Ok(b) = g.add_blip(BlipType::OBJECTIVE, PRISON_YARD_CAPTIVE) {
                                let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                                let _ = g.set_blip_name(b, &format!("Rescue {} (Prison)", sc.captive_name));
                                sc.blip = Some(b);
                            }
                        }
                    }
                }
            }
        }

        // -----------------------------------------------------------------------------------------
        // PHASE 3: Chopper navigates to Leonida State Penitentiary & inserts the squad in the yard
        // -----------------------------------------------------------------------------------------
        PrisonBreakStage::FlightToPrison => {
            let elapsed = now.saturating_sub(sc.stage_ms);
            if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                let hpos = hv.position().unwrap_or(me_pos);
                let gz = crate::resolve_ground_z(g, hpos.x, hpos.y, hpos.z + 5.0);
                let agl = hpos.z - gz;
                let d_yard = hpos.distance(PRISON_YARD_LZ);
                let pilot_driving = sc
                    .pilot
                    .and_then(|h| g.ped_from_handle(h))
                    .is_some_and(|p| p.vehicle().ok().flatten().is_some_and(|pv| pv.address() == hv.address()));

                // v0.9.3: Atmospheric en-route crew dialogue beats during the flight to Leonida State Pen!
                let should_beat = match sc.enroute_dialogue_beat {
                    0 => elapsed >= 8_000,
                    1 => elapsed >= 22_000,
                    2 => elapsed >= 38_000,
                    3 => d_yard <= 320.0,
                    _ => false,
                };
                if should_beat {
                    let beat = sc.enroute_dialogue_beat;
                    sc.enroute_dialogue_beat += 1;
                    if let Some((is_pilot, line)) = prison_enroute_dialogue_line(beat, &sc.captive_name) {
                        let speaker_ped = if is_pilot {
                            sc.pilot.and_then(|h| g.ped_from_handle(h))
                        } else {
                            sc.strike_crew
                                .get((beat as usize) % sc.strike_crew.len().max(1))
                                .and_then(|&h| g.ped_from_handle(h))
                                .or_else(|| sc.pilot.and_then(|h| g.ped_from_handle(h)))
                        };
                        let speaker_name = if is_pilot {
                            "Vega"
                        } else {
                            sc.strike_names
                                .get((beat as usize) % sc.strike_names.len().max(1))
                                .map_or("Strike-1", |s| s.as_str())
                        };
                        if let Some(sp) = speaker_ped {
                            let speech_on = st.speech;
                            let mut talk = core::mem::take(&mut st.talk);
                            talk::say_coordinated_role(
                                g,
                                &mut talk,
                                speech_on,
                                &sp,
                                speaker_name,
                                &line,
                                if is_pilot { SpeakerRole::Specialist } else { SpeakerRole::Crew },
                                Priority::Normal,
                                Mode::Auto,
                                true,
                            );
                            st.talk = talk;
                        }
                    }
                }

                // Pop completed no-fly detour waypoints (around VCIA / Mile Zero) once within 115 m flat!
                if let Some(&wp) = sc.detour_queue.first() {
                    let wx = hpos.x - wp.x;
                    let wy = hpos.y - wp.y;
                    let flat_wp = crate::sqrt_f32(wx * wx + wy * wy);
                    if flat_wp <= 115.0 {
                        sc.detour_queue.remove(0);
                        sc.last_order_ms = 0;
                    }
                }

                // v0.9.1 / v0.9.3: Pre-spawn captive inmate EARLY within 320 m (with fixed persistent green blip!).
                if d_yard <= 320.0 && sc.captive.is_none() {
                    ensure_prison_captive_spawned(g, &mut sc, true);
                }

                // Track when we first enter the prison landing approach zone (`<= 220 m`).
                let yx = hpos.x - PRISON_YARD_LZ.x;
                let yy = hpos.y - PRISON_YARD_LZ.y;
                let flat_yard = crate::sqrt_f32(yx * yx + yy * yy);
                // v1.0.0-beta.6: Panic & clear any ambient bystanders standing near the prison LZ as we descend!
                if flat_yard <= 65.0 {
                    panic_bystanders_near_lz(g, &sc, &me, PRISON_YARD_LZ);
                }
                if sc.detour_queue.is_empty() && flat_yard <= 220.0 && sc.yard_approach_ms == 0 {
                    sc.yard_approach_ms = now;
                }

                let using_rec_outbound = sc
                    .recorded_path
                    .as_ref()
                    .and_then(|r| r.prison_outbound_range())
                    .is_some();
                if pilot_driving && !using_rec_outbound {
                    if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
                        if sc.detour_queue.is_empty() && flat_yard <= 220.0 {
                            // v0.9.3: Transition early (at 220 m) into crisp native landing (`22 m/s`)
                            // so Vega commits to a fast, direct touchdown without circling!
                            if !sc.yard_land_ordered {
                                sc.yard_land_ordered = true;
                                let _ = natives::heli_to_heading(
                                    g,
                                    &pilot,
                                    &hv,
                                    PRISON_YARD_LZ,
                                    22.0,
                                    PRISON_YARD_HEADING_DEG,
                                );
                                sc.last_order_ms = now;
                            }
                            // v0.9.3: Smooth physics-guided descent assist if hovering lazily above the yard
                            // for > 3 s (ZERO teleports, ZERO heading snaps!).
                            if let Ok(vel) = hv.velocity() {
                                let app_ms = now.saturating_sub(sc.yard_approach_ms);
                                if let Some(new_vz) = prison_heli_descent_nudge(flat_yard, agl, vel.z, app_ms) {
                                    let _ = hv.set_velocity(Vec3::new(vel.x * 0.88, vel.y * 0.88, new_vz));
                                }
                            }
                        } else if now.saturating_sub(sc.last_order_ms) >= 2_500 {
                            // v0.9.3: Always fly FORWARD toward the next waypoint/prison on takeoff
                            // (never a stationary straight-up point that triggers a reverse loop!).
                            let target_xy = sc.detour_queue.first().copied().unwrap_or(PRISON_YARD_LZ);
                            if !sc.heli_climbed && agl < 28.0 && d_yard > 120.0 {
                                let bear = crate::heading_toward(hpos, target_xy);
                                let (sb, cb) = sin_cos(bear);
                                let fwd_climb = Vec3::new(hpos.x - sb * 120.0, hpos.y + cb * 120.0, gz + 62.0);
                                let _ = natives::heli_fly_alt(g, &pilot, &hv, fwd_climb, 34.0, 40);
                            } else if let Some(&detour_wp) = sc.detour_queue.first() {
                                sc.heli_climbed = true;
                                let wp_alt = Vec3::new(detour_wp.x, detour_wp.y, detour_wp.z.max(95.0));
                                let _ = natives::heli_fly_alt(g, &pilot, &hv, wp_alt, 48.0, 45);
                            } else {
                                sc.heli_climbed = true;
                                let cruise = Vec3::new(PRISON_YARD_LZ.x, PRISON_YARD_LZ.y, PRISON_YARD_LZ.z + 55.0);
                                let _ = natives::heli_fly_alt(g, &pilot, &hv, cruise, 48.0, 35);
                            }
                            sc.last_order_ms = now;
                        }
                    }
                }

                // Clean natural touchdown near the prison yard (or player jumped out over prison) — ZERO teleports!
                let spd = hv.velocity().map(|v| crate::sqrt_f32(v.x * v.x + v.y * v.y + v.z * v.z)).unwrap_or(0.0);
                let boss_on_foot_in_prison = me.vehicle().ok().flatten().is_none() && me_pos.distance(PRISON_COMPOUND) <= 180.0;
                if sc.outbound_finished || (flat_yard <= 55.0 && agl <= 4.0 && spd <= 4.5) || boss_on_foot_in_prison {
                    ensure_prison_captive_spawned(g, &mut sc, true);
                    let _ = hv.set_engine_on(true, true, false);
                    // v0.9.3 [Item #8]: Reinforce extraction chopper while parked in the yard + immediately
                    // deploy visible Cover Chopper overhead with 2 gunners to draw prison guard fire!
                    let _ = hv.repair();
                    natives::set_vehicle_engine_health(g, &hv, 5000.0);
                    if sc.cover_heli.is_none() {
                        spawn_prison_takeoff_diversion_chopper(g, &mut sc, PRISON_YARD_LZ, now, st.heist_masks, false);
                    }
                    if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
                        let _ = natives::clear_tasks_in_seat(g, &pilot);
                        let speech_on = st.speech;
                        let mut talk = core::mem::take(&mut st.talk);
                        talk::say_coordinated_role(
                            g,
                            &mut talk,
                            speech_on,
                            &pilot,
                            "Vega",
                            &format!("Touchdown in the yard! Cover Chopper is on station overhead — grab {}!", sc.captive_name),
                            SpeakerRole::Specialist,
                            Priority::High,
                            Mode::Auto,
                            true,
                        );
                        st.talk = talk;
                    }
                    // v0.9.2: Brief (~2.5s) ragdoll protection on yard touchdown so rotor-wash/dismount never
                    // slams the player to critical red health before the yard firefight begins.
                    let _ = me.set_can_ragdoll(false);
                    // Strike team dismounts with rifles visibly in hand to fight guards & follow boss!
                    for (i, &sh) in sc.strike_crew.iter().enumerate() {
                        if let Some(sp) = g.ped_from_handle(sh) {
                            if sp.vehicle().ok().flatten().is_some() {
                                let _ = sp.leave_vehicle_with(&hv, 0);
                            }
                            arm_prison_strike_ped(g, &sp, i);
                            let off = Vec3::new(-2.0 + (i as f32) * 2.4, -2.0, 0.0);
                            let _ = sp.follow(&me.entity(), off, viper::Gait::Sprint, None);
                        }
                    }
                    sc.stage = PrisonBreakStage::YardRescue;
                    sc.stage_ms = now;
                    crate::cs_notify_or_defer(
                        g,
                        st,
                        format!("Inserted in Leonida State Pen! Cover Chopper drawing fire overhead — reach {} (green blip)!", sc.captive_name),
                    );
                }
            }
        }

        // -----------------------------------------------------------------------------------------
        // PHASE 4: Rescue freed captive, spare heavy rifle hand-off, active following & fight out!
        // -----------------------------------------------------------------------------------------
        PrisonBreakStage::YardRescue => {
            // Re-enable normal ragdoll 2.5 s after yard touchdown.
            if now.saturating_sub(sc.stage_ms) >= 2_500 {
                let _ = me.set_can_ragdoll(true);
            }
            // Keep parked extraction chopper reinforced against guard small arms during the yard rescue!
            if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                if hv.is_alive() {
                    natives::set_vehicle_engine_health(g, &hv, 5000.0);
                }
            }
            // Guaranteed safety-net check if captive wasn't already spawned during approach.
            if sc.captive.is_none() {
                let allow_fb = now.saturating_sub(sc.stage_ms) >= 1_500;
                ensure_prison_captive_spawned(g, &mut sc, allow_fb);
            }

            // v0.9.3 / v1.0.0-beta.6 / v1.0.0-beta.9: Track fallen strike soldiers (swap green blip
            // to red KIA marker + record fallen name for mourning dialogue), keep living soldiers
            // tightly following Boss INSIDE the prison (`> 8.0 m` tether), and fight guards along the way!
            update_dead_strike_blips(g, &mut sc);
            set_prison_hostile_relationships(g);
            let mut friendly_addrs: Vec<usize> = Vec::with_capacity(10);
            friendly_addrs.push(me.address());
            for h_opt in [sc.suv_driver, sc.pilot, sc.captive, sc.cover_pilot, sc.cover_gunner, sc.cover_gunner2] {
                if let Some(p) = h_opt.and_then(|h| g.ped_from_handle(h)) {
                    friendly_addrs.push(p.address());
                }
            }
            for &sh in &sc.strike_crew {
                if let Some(p) = g.ped_from_handle(sh) {
                    friendly_addrs.push(p.address());
                }
            }
            let nearby_hostiles: Vec<viper::Ped<'_>> = g
                .peds_near(me_pos, 70.0)
                .into_iter()
                .filter(|p| {
                    is_ped_living(p)
                        && !friendly_addrs.contains(&p.address())
                        && natives::in_combat(g, p, None)
                })
                .collect();
            for (i, &sh) in sc.strike_crew.iter().enumerate() {
                if let Some(sp) = g.ped_from_handle(sh) {
                    if is_ped_living(&sp) {
                        if sp.vehicle().ok().flatten().is_some() {
                            if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                                let _ = sp.leave_vehicle_warp(&hv);
                            }
                            arm_prison_strike_ped(g, &sp, i);
                        }
                        natives::stop_calm(g, &sp);
                        let primary = resolve_prison_big_arm(g, i % 2 == 1);
                        let _ = natives::force_weapon_in_hand(g, &sp, primary.hash());
                        let dist_boss = sp.position().map_or(0.0, |p| p.distance(me_pos));
                        if should_follow_inside_prison(dist_boss) {
                            let off = Vec3::new(-1.6 + (i as f32) * 2.0, -2.0, 0.0);
                            let (anc, lc) = &mut sc.strike_stuck[i];
                            keep_prison_ally_following(g, &me, me_pos, &sp, off, anc, lc, now);
                        } else if !nearby_hostiles.is_empty() {
                            if !natives::in_combat(g, &sp, None) {
                                let tgt = &nearby_hostiles[i % nearby_hostiles.len()];
                                let _ = sp.fight(tgt);
                            }
                        } else if !natives::in_combat(g, &sp, None) {
                            let _ = sp.fight_nearby(me_pos, 55.0);
                        }
                    }
                }
            }

            if !sc.captive_rescued {
                if let Some(cp) = sc.captive.and_then(|h| g.ped_from_handle(h)) {
                    if cp.position().is_ok_and(|cpos| me_pos.distance(cpos) <= 14.0) {
                        sc.captive_rescued = true;
                        sc.captive_armed_by_crew = true;
                        // Hand-off moment: strike soldier #0 (carrying 2 big firearms) gives spare Carbine to captive!
                        natives::stop_calm(g, &cp);
                        crate::make_crew(g, &cp);
                        natives::fighter(g, &cp);
                        crate::masks::equip_robbery_mask(g, &cp, now ^ 0x4341_5054, st.heist_masks);
                        let rifle = resolve_prison_big_arm(g, false);
                        let _ = g.give_weapon(&cp, rifle, 320);
                        let _ = cp.select_weapon(rifle);
                        let _ = natives::force_weapon_in_hand(g, &cp, rifle.hash());
                        let _ = cp.follow(&me.entity(), Vec3::new(-1.8, -2.0, 0.0), viper::Gait::Sprint, None);

                        // Dialogue: strike soldier hands spare rifle -> captive thanks boss & follows!
                        let speech_on = st.speech;
                        let mut talk = core::mem::take(&mut st.talk);
                        if let Some(donor) = sc.strike_crew.first().and_then(|h| g.ped_from_handle(*h)) {
                            let dname = sc.strike_names.first().map_or("Strike-1", |s| s.as_str());
                            // Switch donor to their second big firearm (Shotgun) after handing over the spare Carbine!
                            let _ = donor.select_weapon(viper::Weapon::from_hash(PRISON_SHOTGUN_HASH));
                            talk::say_coordinated_role(
                                g,
                                &mut talk,
                                speech_on,
                                &donor,
                                dname,
                                &format!("Here, {} — take my spare carbine! Stay on the boss's six!", sc.captive_name),
                                SpeakerRole::Crew,
                                Priority::High,
                                Mode::Auto,
                                true,
                            );
                        }
                        talk::say_coordinated_role(
                            g,
                            &mut talk,
                            speech_on,
                            &cp,
                            &sc.captive_name,
                            "Feels good to hold iron again! Right behind you, boss — let's fight our way back to the chopper!",
                            SpeakerRole::Crew,
                            Priority::High,
                            Mode::Auto,
                            true,
                        );
                        st.talk = talk;

                        if let Some(b) = sc.blip.take() {
                            let _ = g.remove_blip(b);
                        }
                        if let Some(cb) = sc.captive_blip.take() {
                            let _ = g.remove_blip(cb);
                        }
                        crate::cs_notify_or_defer(
                            g,
                            st,
                            format!(
                                "{} is armed and following you! Fight back to the extraction chopper and lose the cops!",
                                sc.captive_name
                            ),
                        );
                    }
                }
            } else {
                // Freed captive is actively following the player! Refresh follow + climb/warp every tick!
                if let Some(cp) = sc.captive.and_then(|h| g.ped_from_handle(h)) {
                    if is_ped_living(&cp) {
                        keep_prison_ally_following(
                            g,
                            &me,
                            me_pos,
                            &cp,
                            Vec3::new(-1.8, -2.0, 0.0),
                            &mut sc.captive_stuck_anchor,
                            &mut sc.captive_last_climb_ms,
                            now,
                        );
                    }
                }

                // Check if Boss boarded the extraction chopper (or any helicopter/vehicle to extract)!
                if let Ok(Some(pv)) = me.vehicle() {
                    let is_heli = sc.heli.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|hv| hv.address() == pv.address());
                    // Seat freed captive into their RESERVED seat (Seat::Passenger(1), fallback 0)!
                    if let Some(cp) = sc.captive.and_then(|h| g.ped_from_handle(h)) {
                        if cp.vehicle().ok().flatten().is_none() {
                            if cp.put_in_vehicle(&pv, Seat::Passenger(1)).is_err() {
                                let _ = cp.put_in_vehicle(&pv, Seat::Passenger(0));
                            }
                        }
                    }
                    // Seat surviving strike team into remaining seats cleanly!
                    for (i, &sh) in sc.strike_crew.iter().enumerate() {
                        if let Some(sp) = g.ped_from_handle(sh) {
                            if is_ped_living(&sp) && sp.vehicle().ok().flatten().is_none() {
                                let _ = sp.put_in_vehicle(&pv, Seat::Passenger((i + 2) as u8));
                            }
                        }
                    }
                    if is_heli || me_pos.distance(PRISON_COMPOUND) >= 85.0 {
                        // v0.9.2: Ensure any living strike crew still standing on the tarmac are seated
                        // inside the extraction chopper before `"Everyone's aboard! Lifting off!"`!
                        if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                            for (i, &sh) in sc.strike_crew.iter().enumerate() {
                                if let Some(sp) = g.ped_from_handle(sh) {
                                    if is_ped_living(&sp) && sp.vehicle().ok().flatten().is_none() {
                                        let seat = Seat::Passenger((i + 2) as u8);
                                        if sp.put_in_vehicle(&hv, seat).is_err() {
                                            let _ = sp.put_in_vehicle(&hv, Seat::Passenger(1));
                                        }
                                    }
                                }
                            }
                            let _ = hv.repair();
                            natives::set_vehicle_engine_health(g, &hv, 5000.0);
                            natives::set_vehicle_undriveable(g, &hv, false);
                            let _ = hv.set_engine_on(true, true, false);
                        }
                        if sc.cover_heli.is_none() {
                            spawn_prison_takeoff_diversion_chopper(g, &mut sc, me_pos, now, st.heist_masks, true);
                        }
                        sc.stage = PrisonBreakStage::EscapeChopper;
                        sc.stage_ms = now;
                        sc.heli_climbed = false;
                        sc.heli_landed = false;
                        sc.last_order_ms = 0;
                        let _ = g.set_waypoint(PRISON_EXFIL_LZ);
                        crate::cs_notify_or_defer(
                            g,
                            st,
                            String::from("Everyone's aboard! Cover Chopper engaging police towers — lifting off for Wild Hog Airstrip!"),
                        );
                    }
                }
            }
        }

        // -----------------------------------------------------------------------------------------
        // PHASE 5a: Lift off vertically, shake the police pursuit, and land safely outside perimeter
        // -----------------------------------------------------------------------------------------
        PrisonBreakStage::EscapeChopper => {
            update_dead_strike_blips(g, &mut sc);
            let wanted = me.wanted_level().unwrap_or(0);
            let dist_prison = me_pos.distance(PRISON_COMPOUND);

            // v1.0.0-beta.9: If any squad soldier died during the prison assault, trigger return
            // mourning dialogue where the rescued prisoner & surviving crew mourn the fallen!
            if !sc.mourning_spoken && !sc.fallen_names.is_empty() && now.saturating_sub(sc.stage_ms) >= 5_500 {
                sc.mourning_spoken = true;
                let tone = crate::natives::read_profile_tone(g, st.alignment);
                let (cap_line, crew_line) = prison_mourning_dialogue_lines(&sc.fallen_names, &sc.captive_name, tone);
                let speech_on = st.speech;
                let mut talk = core::mem::take(&mut st.talk);
                if let Some(cp) = sc.captive.and_then(|h| g.ped_from_handle(h)) {
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &cp,
                        &sc.captive_name,
                        &cap_line,
                        SpeakerRole::Crew,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                }
                let survivor = sc
                    .strike_crew
                    .iter()
                    .enumerate()
                    .find_map(|(i, &h)| {
                        g.ped_from_handle(h)
                            .filter(|p| is_ped_living(p))
                            .map(|p| (sc.strike_names.get(i).map_or("Strike", |s| s.as_str()), p, SpeakerRole::Crew))
                    })
                    .or_else(|| {
                        sc.pilot
                            .and_then(|h| g.ped_from_handle(h))
                            .map(|p| ("Vega", p, SpeakerRole::Specialist))
                    });
                if let Some((sname, sp, srole)) = survivor {
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &sp,
                        sname,
                        &crew_line,
                        srole,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                }
                st.talk = talk;
            }

            // Track out-of-LOS evasion once far clear of the prison (> 600 m) so the chopper flight
            // reliably shakes remaining heat after 8 s clear of police LOS!
            if wanted > 0 && dist_prison >= 600.0 && !crate::specialists::has_police_los(g, &me, me_pos) {
                let since = *sc.escape_clear_since_ms.get_or_insert(now);
                if now.saturating_sub(since) >= 8_000 {
                    let _ = me.clear_wanted_level();
                }
            } else {
                sc.escape_clear_since_ms = None;
            }

            if let Some(hv) = sc.heli.and_then(|h| g.vehicle_from_handle(h)) {
                let hpos = hv.position().unwrap_or(me_pos);
                let gz = crate::resolve_ground_z(g, hpos.x, hpos.y, hpos.z + 5.0);
                let agl = hpos.z - gz;
                let pilot_driving = sc
                    .pilot
                    .and_then(|h| g.ped_from_handle(h))
                    .is_some_and(|p| p.vehicle().ok().flatten().is_some_and(|pv| pv.address() == hv.address()));

                if pilot_driving && now.saturating_sub(sc.last_order_ms) >= 2_500 {
                    if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
                        if !sc.heli_climbed && agl < 35.0 {
                            let climb_pt = Vec3::new(hpos.x, hpos.y, gz + 50.0);
                            let _ = natives::heli_fly_alt(g, &pilot, &hv, climb_pt, 24.0, 20);
                        } else {
                            sc.heli_climbed = true;
                            let d_exfil = hpos.distance(WILD_HOG_HELIPAD);
                            if d_exfil <= 180.0 {
                                let pv_addr = me.vehicle().ok().flatten().map(|v| v.address());
                                clear_ambient_helis_at_pad(g, WILD_HOG_HELIPAD, &[sc.heli, sc.suv], pv_addr);
                            }
                            if wanted > 0 || d_exfil > 160.0 {
                                let cruise = Vec3::new(WILD_HOG_HELIPAD.x, WILD_HOG_HELIPAD.y, WILD_HOG_HELIPAD.z + 65.0);
                                let _ = natives::heli_fly_alt(g, &pilot, &hv, cruise, 48.0, 30);
                            } else {
                                let _ = natives::heli_to_heading(
                                    g,
                                    &pilot,
                                    &hv,
                                    WILD_HOG_HELIPAD,
                                    16.0,
                                    WILD_HOG_HELIPAD_HEADING_DEG,
                                );
                            }
                        }
                        sc.last_order_ms = now;
                    }
                }
                // v0.9.4 / v1.0.0-beta.9: Precise dead-center descent onto WILD_HOG_HELIPAD
                // (-7320.2, 3224.5, 6.3, hdg -2 deg) with strong sideways drift damping!
                let using_rec_return = sc
                    .recorded_path
                    .as_ref()
                    .and_then(|r| r.prison_return_range())
                    .is_some();
                if pilot_driving && sc.heli_climbed && wanted == 0 && !using_rec_return {
                    let hdist_exfil = crate::sqrt_f32(
                        (hpos.x - WILD_HOG_HELIPAD.x) * (hpos.x - WILD_HOG_HELIPAD.x)
                            + (hpos.y - WILD_HOG_HELIPAD.y) * (hpos.y - WILD_HOG_HELIPAD.y),
                    );
                    if let Ok(vel) = hv.velocity() {
                        if let Some(new_vz) = prison_heli_descent_nudge(hdist_exfil, agl, vel.z, now.saturating_sub(sc.stage_ms)) {
                            let _ = hv.set_velocity(Vec3::new(vel.x * 0.72, vel.y * 0.72, new_vz));
                        }
                    }
                }

                // Transition to Debrief & SUV Pickup once safely landed with 0 stars far from prison (ZERO ground-snap teleport!).
                let spd = hv.velocity().map(|v| crate::sqrt_f32(v.x * v.x + v.y * v.y + v.z * v.z)).unwrap_or(0.0);
                let landed_clean = sc.return_finished
                    || (dist_prison >= PRISON_ESCAPE_RADIUS_M && wanted == 0 && agl <= 4.2 && spd <= 4.0);
                if landed_clean {
                    let _ = hv.set_velocity(Vec3::ZERO);
                    if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
                        let _ = natives::clear_tasks_in_seat(g, &pilot);
                    }
                    // Crew & freed captive step out onto the LZ for debrief!
                    if let Some(cp) = sc.captive.and_then(|h| g.ped_from_handle(h)) {
                        if cp.vehicle().ok().flatten().is_some() {
                            let _ = cp.leave_vehicle_warp(&hv);
                        }
                    }
                    for &sh in &sc.strike_crew {
                        if let Some(sp) = g.ped_from_handle(sh) {
                            if sp.vehicle().ok().flatten().is_some() {
                                let _ = sp.leave_vehicle_warp(&hv);
                            }
                        }
                    }
                    sc.suv = None;
                    sc.suv_driver = None;
                    sc.suv_settled = false;
                    sc.suv_departing = false;
                    sc.suv_pickup_boarded = false;
                    sc.stage = PrisonBreakStage::DebriefAndSuvPickup;
                    sc.stage_ms = now;
                    sc.last_order_ms = 0;
                }
            } else if dist_prison >= PRISON_ESCAPE_RADIUS_M && wanted == 0 {
                // Player extracted on foot / alternate vehicle & shook heat!
                sc.stage = PrisonBreakStage::DebriefAndSuvPickup;
                sc.stage_ms = now;
            }
        }

        // -----------------------------------------------------------------------------------------
        // PHASE 5b: Triumphant Debrief Dialogue + Syndicate SUV rolls up to pick up captive & crew!
        // -----------------------------------------------------------------------------------------
        PrisonBreakStage::DebriefAndSuvPickup => {
            let elapsed = now.saturating_sub(sc.stage_ms);
            if !sc.debrief_spoken {
                sc.debrief_spoken = true;
                let speech_on = st.speech;
                let mut talk = core::mem::take(&mut st.talk);
                if let Some(cp) = sc.captive.and_then(|h| g.ped_from_handle(h)) {
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &cp,
                        &sc.captive_name,
                        "Thought I was gonna rot in that yard, boss. I owe you and the squad my life!",
                        SpeakerRole::Crew,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                }
                if let Some(lead) = sc.strike_crew.first().and_then(|h| g.ped_from_handle(*h)) {
                    let lname = sc.strike_names.first().map_or("Strike-1", |s| s.as_str());
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &lead,
                        lname,
                        "That's how the syndicate rolls. SUV's pulling up now to get us all back to the safehouse.",
                        SpeakerRole::Crew,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                }
                if let Some(pilot) = sc.pilot.and_then(|h| g.ped_from_handle(h)) {
                    talk::say_coordinated_role(
                        g,
                        &mut talk,
                        speech_on,
                        &pilot,
                        "Vega",
                        "Clean extraction, boss. Taking the bird back to the hangar.",
                        SpeakerRole::Specialist,
                        Priority::High,
                        Mode::Auto,
                        true,
                    );
                }
                st.talk = talk;
                crate::cs_notify_or_defer(
                    g,
                    st,
                    format!(
                        "{} is safe! Syndicate SUV is rolling up to take the crew home.",
                        sc.captive_name
                    ),
                );
            }

            // v1.0.0-beta.9: Award Prison Break payout immediately on landing debrief so the player
            // doesn't have to wait 2 minutes while the pickup SUV idles for them!
            if !sc.reward_paid {
                sc.reward_paid = true;
                let reward = st.specialists.apply_payout_bonus(PRISON_REWARD_CASH);
                let (freed, bucket) = complete_prison_break_win(st, reward, PRISON_REWARD_REP);
                prison_desk_after_win(st, &freed);
                st.push_log(format!(
                    "[PRISON BREAK WIN] Full extraction succeeded for {}! +{} {bucket}, +{} Rep (fallen: {})",
                    format_elite_name(&freed),
                    fmt_money(reward as u64),
                    PRISON_REWARD_REP,
                    sc.fallen_names.len(),
                ));
                save_store(g, st);
                crate::cs_notify_or_defer(
                    g,
                    st,
                    format!(
                        "PRISON BREAK COMPLETE! {} is home safe (+{} {bucket}, +{} Rep)! SUV is pulling up if you want a ride to your waypoint.",
                        format_elite_name(&freed),
                        fmt_money(reward as u64),
                        PRISON_REWARD_REP
                    ),
                );
            }

            // Spawn Syndicate Pickup SUV to load freed captive + surviving strike team & wait 120s for Boss!
            if sc.suv.is_none() {
                let _ = g.request_model(sc.suv_model);
                if g.is_model_loaded(sc.suv_model).unwrap_or(false) {
                    let probe = me_pos + Vec3::new(55.0, -35.0, 0.0);
                    let (sp, shdg) = natives::road_node_near(g, probe)
                        .filter(|(p, _)| (20.0..=120.0).contains(&p.distance(me_pos)))
                        .unwrap_or_else(|| {
                            let gz = crate::resolve_ground_z(g, probe.x, probe.y, me_pos.z + 8.0);
                            (Vec3::new(probe.x, probe.y, gz + 0.5), crate::heading_toward(probe, me_pos))
                        });
                    if let Ok(v) = g.spawn_vehicle(sc.suv_model, sp, shdg) {
                        if let Ok(vh) = v.handle() {
                            sc.suv = Some(vh);
                            sc.suv_spawned_ms = now;
                            sc.suv_settled = false;
                            empire::register_owned_vehicle(st, Some(vh));
                        }
                    }
                }
            } else if !sc.suv_settled && now.saturating_sub(sc.suv_spawned_ms) >= 350 {
                if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
                    let _ = sv.repair();
                    empire::apply_owned_tracker_strip_quiet(g, &sv);
                    // v1.0.0-beta.27: Place SUV squarely on asphalt so it NEVER clips halfway through ground!
                    let _ = natives::on_ground_properly(g, &sv);
                    let _ = natives::set_vehicle_doors_locked(g, &sv, 1);
                    let _ = natives::set_vehicle_doors_locked_for_player(g, &sv, false);
                    let _ = sv.set_engine_on(true, true, false);
                    let _ = paint(st, &sv);
                    let sv_pos = sv.position().unwrap_or(me_pos);
                    let drv_m = Model::from_hash(empire::SPECIALIST_CHAUFFEUR.model_hash);
                    let use_drv = if g.is_model_loaded(drv_m).unwrap_or(false) {
                        drv_m
                    } else {
                        sc.captive_model
                    };
                    if let Ok(drv) = g.spawn_ped(use_drv, sv_pos, 0.0) {
                        crate::make_crew(g, &drv);
                        natives::keep_calm(g, &drv);
                        natives::good_driver(g, &drv);
                        let _ = drv.put_in_vehicle(&sv, Seat::Driver);
                        let _ = natives::drive_on_roads_flags(
                            g,
                            &drv,
                            &sv,
                            me_pos,
                            22.0,
                            14.0,
                            natives::ROAD_DRIVING_PICKUP,
                        );
                        sc.suv_driver = drv.handle().ok();
                    }
                    sc.suv_settled = true;
                }
            } else if sc.suv_settled && !sc.suv_pickup_boarded {
                let suv_near = sc
                    .suv
                    .and_then(|h| g.vehicle_from_handle(h))
                    .and_then(|v| v.position().ok())
                    .is_some_and(|p| p.distance(me_pos) <= 24.0);
                if suv_near || elapsed >= 12_000 {
                    if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
                        // v1.0.0-beta.9: Rock-solid 0 m/s full stop & hold for 120 s ("You coming, boss?")!
                        empire::hold_vehicle_full_stop(g, &sv, sc.suv_driver, true, true);
                        empire::secure_vehicle(g, &sv, "prison-post-suv");
                        if let Some(cp) = sc.captive.and_then(|h| g.ped_from_handle(h)) {
                            let _ = cp.put_in_vehicle(&sv, Seat::Passenger(1));
                        }
                        for (i, &sh) in sc.strike_crew.iter().enumerate() {
                            if let Some(sp) = g.ped_from_handle(sh) {
                                if is_ped_living(&sp) {
                                    let _ = sp.put_in_vehicle(&sv, Seat::Passenger((i + 2) as u8));
                                }
                            }
                        }
                    }
                    sc.suv_pickup_boarded = true;
                    sc.suv_pickup_boarded_ms = now;
                    sc.suv_waiting_for_boss = true;
                    if !sc.post_suv_invite_spoken {
                        sc.post_suv_invite_spoken = true;
                        let tone = crate::natives::read_profile_tone(g, st.alignment);
                        let invite = prison_post_suv_invite_line(tone);
                        if let Some(drv) = sc.suv_driver.and_then(|h| g.ped_from_handle(h)) {
                            let speech_on = st.speech;
                            let mut talk = core::mem::take(&mut st.talk);
                            talk::say_coordinated_role(
                                g,
                                &mut talk,
                                speech_on,
                                &drv,
                                "Driver",
                                invite,
                                SpeakerRole::Crew,
                                Priority::High,
                                Mode::Auto,
                                true,
                            );
                            st.talk = talk;
                        }
                    }
                }
            } else if sc.suv_pickup_boarded {
                // v1.0.0-beta.9: Waiting SUV stays at rock-solid 0 m/s for 120 seconds!
                // If Boss hops in -> seamless handoff to Chauffeur/Ride mode to map waypoint!
                let boss_in_post_suv = sc
                    .suv
                    .and_then(|h| g.vehicle_from_handle(h))
                    .is_some_and(|sv| me.vehicle().ok().flatten().is_some_and(|pv| pv.address() == sv.address()));
                let walked_away = sc
                    .suv
                    .and_then(|h| g.vehicle_from_handle(h))
                    .and_then(|v| v.position().ok())
                    .is_some_and(|p| p.distance(me_pos) > 120.0);
                if boss_in_post_suv {
                    if let (Some(suv_h), Some(drv_h)) = (sc.suv.take(), sc.suv_driver.take()) {
                        if let Some(sv) = g.vehicle_from_handle(suv_h) {
                            empire::release_vehicle_full_stop(g, &sv);
                        }
                        let sv_pos = g
                            .vehicle_from_handle(suv_h)
                            .and_then(|v| v.position().ok())
                            .unwrap_or(me_pos);
                        if let Some(drv) = g.ped_from_handle(drv_h) {
                            let _ = natives::clear_tasks_in_seat(g, &drv);
                        }
                        empire::adopt_suv_as_chauffeur_ride(st, suv_h, drv_h, sc.suv_model, sv_pos, now);
                        // Detach passengers so cleanup doesn't delete crew riding with you!
                        sc.captive = None;
                        sc.strike_crew.clear();
                    }
                    let mut tmp = Some(sc);
                    cleanup_prison_break_scene(g, &mut tmp);
                    crate::cs_notify_or_defer(
                        g,
                        st,
                        String::from("Set a map waypoint — your driver will drop you straight off!"),
                    );
                    return;
                } else if walked_away || now.saturating_sub(sc.suv_pickup_boarded_ms) >= POST_OP_SUV_WAIT_MS {
                    sc.suv_waiting_for_boss = false;
                    if let (Some(sv), Some(drv)) = (
                        sc.suv.and_then(|h| g.vehicle_from_handle(h)),
                        sc.suv_driver.and_then(|h| g.ped_from_handle(h)),
                    ) {
                        empire::release_vehicle_full_stop(g, &sv);
                        let _ = natives::clear_tasks_in_seat(g, &drv);
                        let _ = drv.cruise(&sv, 22.0, viper::DrivingStyle(natives::ROAD_DRIVING_FAST));
                    }
                    let mut tmp = Some(sc);
                    cleanup_prison_break_scene(g, &mut tmp);
                    return;
                }
            }
        }
    }

    st.prison_break_scene = Some(sc);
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
            pending_heist_cut: 0,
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
    fn prison_break_seat_reservation_always_leaves_open_seat_for_freed_captive() {
        // 3 cabin passenger seats (4-seat chopper): 1 Boss + 1 Reserved Captive + 1 Strike Soldier = 3!
        assert_eq!(prison_break_strike_team_size(3), 1);
        assert!(prison_break_strike_team_size(3) + 2 <= 3);
        // 4 cabin passenger seats (5-seat chopper): 1 Boss + 1 Reserved Captive + 2 Strike Soldiers = 4!
        assert_eq!(prison_break_strike_team_size(4), 2);
        assert!(prison_break_strike_team_size(4) + 2 <= 4);
        // 5+ passenger seats: capped cleanly to 2 strike soldiers (always >= 1 spare seat!).
        assert_eq!(prison_break_strike_team_size(5), 2);
        assert_eq!(PrisonBreakStage::SuvDropoff.label(), "SUV Pickup -> Wild Hog");
        assert_eq!(PrisonBreakStage::DebriefAndSuvPickup.label(), "Debrief & Waiting SUV");
    }

    #[test]
    fn full_briefing_has_multi_line_script_for_both_heists() {
        for op in [HighRiskOp::Yacht, HighRiskOp::Bank, HighRiskOp::MilitaryJet] {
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
                crew_cuts: vec![(1, 50_000), (2, 50_000), (3, 40_000), (4, 40_000)],
            }),
            active_preps: vec![ActivePrep {
                kind: PrepKind::YachtElite,
                started_min: 100,
                complete_at_min: 4420,
                trainee_ids: vec![7, 8, 9],
            }],
            yacht_anchor_xy: Some((2100, -1200)),
            yacht_radio_on: true,
            yacht_radio_station: 4,
            yacht_scuba_on: true,
            armory_big1: BigArmCategory::Shotgun as u8,
            armory_big2: BigArmCategory::Sniper as u8,
            armory_small: SmallArmVariant::Revolver as u8,
            bank_unlock_notified: true,
            bank_accepted: true,
            bank_vault_intel: true,
            bank_elite_trained: true,
            bank_getaway_ready: false,
            bank_heist_done: true,
            prison_break_available: true,
            prison_break_heli_rig: true,
            prison_break_guard_intel: false,
            prison_break_done: true,
            prison_break_captive_id: Some(42),
            prison_break_captive_name: String::from("Vex-07"),
            prep_spent: [85_000, 0, 185_000, 0],
        };
        let enc = orig.encode();
        let dec = HeistState::decode(&enc);
        assert_eq!(dec, orig);

        // Backwards-compatibility: v0.6.3 5-field save string decodes with all v0.6.4 fields defaulted!
        let legacy = HeistState::decode("39|2|||1950,-850,1,0,0");
        assert!(legacy.force_unlocked && legacy.yacht_owned);
        assert!(!legacy.bank_heist_done && !legacy.prison_break_available && !legacy.prison_break_done);
        assert_eq!(legacy.prison_break_captive_id, None);
    }

    #[test]
    fn bank_heist_and_prison_break_odds_dirty_cop_bonus_and_capture_event() {
        // v0.6.8: Reserve Bank Heist (unlocks The Accountant) = mid-size crew (12 soldiers, 5 wins, $2M Dirty Cash)!
        assert!(!is_bank_unlocked(11, 5, false));
        assert!(!is_bank_unlocked(12, 4, false));
        assert!(is_bank_unlocked(12, 5, false));
        assert!(is_bank_unlocked(0, 0, true));
        assert_eq!(BANK_REWARD_CASH, 2_000_000);
        assert_eq!(elite_training_quote(HighRiskOp::Bank, 0).target, BANK_ELITE_TEAM_SIZE);

        // Two-half Big Heist crew cuts & prep-spent advance credit!
        let cuts = compute_heist_crew_cuts(HighRiskOp::Bank, &[(1, 10), (2, 10), (3, 10), (4, 10)]);
        assert_eq!(cuts.len(), 4);
        let total_cuts: u64 = cuts.iter().map(|&(_, c)| c).sum();
        assert_eq!(total_cuts, 600_000); // 30% of $2M
        let (first_half, prep_credit, advance_due) = compute_heist_launch_advance(&cuts, 185_000);
        assert_eq!(first_half, 300_000);
        assert_eq!(prep_credit, 185_000);
        assert_eq!(advance_due, 115_000);
        // When prep spent exceeds first_half, advance_due is $0 (boss never pays twice!).
        let (_, credit_cap, due_zero) = compute_heist_launch_advance(&cuts, 500_000);
        assert_eq!(credit_cap, 300_000);
        assert_eq!(due_zero, 0);

        let mut h = HeistState::default();
        let u = Upgrades::default();
        let mut sp = SpecialistsState::default();
        let base_bank = bank_odds_with(&h, &u, 60, &sp);
        assert!(base_bank < 25, "unprepped bank odds must be risky: {base_bank}");
        h.bank_vault_intel = true;
        h.bank_elite_trained = true;
        h.bank_getaway_ready = true;
        let prepped_bank = bank_odds_with(&h, &u, 60, &sp);
        assert!(prepped_bank >= 65 && prepped_bank <= 79, "prepped bank odds={prepped_bank}");

        // Prison Break odds MUST incorporate Sgt. Kovacs's +15% Dirty Cop bonus!
        let pb_no_cop = prison_break_odds_with(&h, &u, 60, &sp);
        sp.dirty_cop_hired = true;
        sp.prison_break_bonus_pct = specialists::DIRTY_COP_PRISON_BREAK_BONUS_PCT;
        let pb_with_cop = prison_break_odds_with(&h, &u, 60, &sp);
        assert_eq!(pb_with_cop, pb_no_cop + 15, "Dirty Cop must add +15% to Prison Break odds");

        // Scripted Elite prison capture requires Elite with >= 3 ops, locks them with bail_cost=0,
        // arms auto_open_inbox, and completing Prison Break frees them & unlocks The Lawyer!
        let mut st = ModState::default();
        let mut vet = sample_soldier(9, 9, true);
        vet.missions_done = ELITE_CAPTURE_MIN_OPS;
        vet.elite_ops = ELITE_OP_BANK;
        st.soldiers.push(vet);
        let hits = (0..500u64)
            .filter(|&seed| should_trigger_elite_prison_capture(&st, seed) == Some(9))
            .count();
        assert!((15..=75).contains(&hits), "expected ~8% capture trigger rate, got {hits}/500");

        let cap_name = trigger_elite_prison_capture(&mut st, 9).expect("capture triggers");
        assert_eq!(cap_name, "S9");
        assert!(st.heist.prison_break_available);
        assert_eq!(st.heist.prison_break_captive_id, Some(9));
        assert!(st.auto_open_inbox);
        assert!(matches!(st.soldiers[0].status, SoldierStatus::Imprisoned { bail_cost: 0 }));

        // Winning Prison Break frees S9, awards Dirty Cash (always-on in v0.6.7), and unlocks The Lawyer!
        let (freed, bucket) = complete_prison_break_win(&mut st, PRISON_REWARD_CASH, PRISON_REWARD_REP);
        assert_eq!(freed, "S9");
        assert_eq!(bucket, "Dirty Cash");
        assert_eq!(st.dirty_cash, PRISON_REWARD_CASH as u64);
        assert!(!st.heist.prison_break_available);
        assert!(st.heist.prison_break_done);
        assert_eq!(st.soldiers[0].status, SoldierStatus::Available);
        assert_ne!(st.soldiers[0].elite_ops & ELITE_OP_PRISON, 0);
        assert!(st.specialists.lawyer_unlocked);
        assert!(st.inbox.iter().any(|m| m.action == specialists::MsgAction::HireLawyer));
    }

    #[test]
    fn superyacht_cb69_priority_armory_and_beach_relocation() {
        assert_eq!(YACHT_MODELS[0], "CB69", "Calder CB69 superyacht must be preferred first");
        assert_eq!(YACHT_BOAT_MODELS[0], "Speeder 700 GT", "Yacht shuttle speedboat must prefer Speeder 700 GT");
        assert!(YACHT_SOLDIER_SLOTS.len() >= 8 && YACHT_SOLDIER_SLOTS.len() <= 10);
        assert!(YACHT_DANCER_SLOTS.len() >= 3 && YACHT_DANCER_SLOTS.len() <= 4);
        assert!(YACHT_SOLDIER_SLOTS.len() > YACHT_DANCER_SLOTS.len() * 2, "soldiers must outnumber dancers on CB69");

        // Roof-guard clamp: any hit on the flybridge roof (e.g. +6.5 m) is rejected in favor of
        // the lower deck fallback (+1.95 m), while real aft/bow hits (+1.4 m) get +0.9 m ped height!
        let roof_clamped = clamp_yacht_deck_z(0.3, Some(6.8), YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
        assert!((roof_clamped - (0.3 + YACHT_FALLBACK_LOWER_DZ)).abs() < 0.01);
        let aft_ok = clamp_yacht_deck_z(0.3, Some(1.6), YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
        assert!((aft_ok - 2.5).abs() < 0.01);
        let bow_ok = clamp_yacht_deck_z(0.3, Some(2.7), YACHT_MAX_LOWER_DECK_DZ, YACHT_FALLBACK_LOWER_DZ);
        assert!((bow_ok - 3.6).abs() < 0.01);
        assert!(is_open_water_point(None, Some(0.3)));
        assert!(is_open_water_point(Some(-12.0), Some(0.3)));
        assert!(is_open_water_point(None, None), "distant unstreamed ocean must be treated as open water, not beach!");
        assert!(!is_open_water_point(Some(4.5), None), "above-sea-level land with no water must be beach/land");
        assert!(!is_open_water_point(Some(2.0), Some(0.3)));

        let (water_pt, beach_none) = compute_yacht_destination(2400.0, -900.0, true, (1950.0, -850.0));
        assert!(beach_none.is_none());
        assert!((water_pt.x - 2400.0).abs() < 1.0);

        // Marking a beach pushes CB69 ~115 m offshore and triggers Beach Auto-Pickup!
        let (offshore, pickup) = compute_yacht_destination(1500.0, -850.0, false, (1950.0, -850.0));
        assert_eq!(pickup, Some((1500.0, -850.0)));
        assert!((offshore.x - 1615.0).abs() < 2.0, "expected 115 m offshore, got {}", offshore.x);
        assert!(yacht_transit_ms(500.0) >= 10_000 && yacht_transit_ms(5000.0) <= 45_000);

        // Boat Armory: 2 distinct Big Arms + 1 Small Arm.
        let mut h = HeistState::default();
        h.armory_big1 = BigArmCategory::Shotgun as u8;
        h.armory_big2 = BigArmCategory::Shotgun as u8;
        assert_ne!(h.big_arm_1(), h.big_arm_2());
        assert_eq!(h.small_arm(), SmallArmVariant::HeavyPistol);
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
        for op in [HighRiskOp::Yacht, HighRiskOp::Bank, HighRiskOp::MilitaryJet] {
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
