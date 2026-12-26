//! v0.6.0 / v0.6.4: SYNDICATE OS `Messages` Inbox + All 5 High-Profile Specialists (100% spoiler-free
//! until unlocked!):
//! 1. **The Hacker (`C. Leek`)** (unlocked on Yacht Heist win; -35% heist prep time, +10% payouts)
//! 2. **The Soviet Connection (`Viktor`)** (unlocked on Jet Heist win; -40% Elite training time,
//!    -35% Elite training cost, +8% heist odds, +5% regular op odds)
//! 3. **The Dirty Cop on Payroll (`Sgt. Kovacs`)** (18% chance on Armored Convoy Hits + Debug;
//!    Clear Wanted up to 6 stars with zero police LOS, passive Police Misinformation, +15% Prison Break)
//! 4. **The Accountant (`Elena Vance`)** (v0.6.4: unlocked on Leonida Reserve Bank Heist win;
//!    automatically launders Dirty Gang Cash into clean BuckMe/Safe cash at 5% cut + passive Front income)
//! 5. **The Lawyer (`Saul "Slick" Mercer`)** (v0.6.4: unlocked on Prison Break Heist win;
//!    automatically bails out jailed soldiers, slashes bail costs by 50%, cuts busted cash losses by 60%).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::query::Hits;
use viper::speech::{Mode, Priority};
use viper::{Blip, BlipType, Game, Model, Ped, Result, ScriptHandle, Vec3};
use viper_rt::hash::joaat;

use crate::empire;
use crate::natives;
use crate::talk::{self, SpeakerRole};
use crate::{fmt_money, is_ped_living, mix64, save_store, ModState};

pub(crate) const STORE_SPECIALISTS: &str = "syndicate.specialists";
pub(crate) const STORE_MESSAGES: &str = "syndicate.messages";
pub(crate) const STORE_DIRTY_CASH: &str = "syndicate.dirty_cash";
/// v0.6.7: Persisted dirty-money ledger (owed crew cuts, unpaid days, daily manual/manager vault cap).
pub(crate) const STORE_DIRTY_LEDGER: &str = "syndicate.dirty_ledger";
/// v0.6.8: Persisted weekly payroll, family payouts, fallen heist choices & Skilled Associates list.
pub(crate) const STORE_PAYROLL: &str = "syndicate.payroll";
/// v0.7.0: persisted Emergency Instant Launder daily cap (`"day:used"`).
pub(crate) const STORE_EMERGENCY_LAUNDER: &str = "syndicate.emg_launder";

/// v1.0.0-beta.35: every Papergram thread keeps `papergram::THREAD_CAP` messages; this caps the total.
pub(crate) const MAX_INBOX: usize = 240;

/// Retainer / bribe / service fees.
pub(crate) const COST_HIRE_HACKER: u32 = 250_000;
pub(crate) const COST_HIRE_SOVIET: u32 = 350_000;
pub(crate) const COST_BRIBE_DIRTY_COP: u32 = 150_000;
/// v0.7.1: Base per-star Clear Wanted fee (escalates by stars & recent uses via `compute_clear_wanted_cost`).
pub(crate) const COST_CLEAR_WANTED: u32 = 5_000;
/// v0.7.1: Hefty weekly hush-money bribe required to keep Sgt. Kovacs loyal (every 7 in-game days).
pub(crate) const DIRTY_COP_WEEKLY_BRIBE: u32 = 35_000;
/// v0.7.1: Grace window (12 in-game hours = 720 min) after Day 7 before Kovacs flips & drops 6 stars!
pub(crate) const DIRTY_COP_OVERDUE_GRACE_MIN: u64 = 720;
/// v0.6.7: Affordable early retainer right after the early Leonida Reserve Bank Heist.
pub(crate) const COST_HIRE_ACCOUNTANT: u32 = 85_000;
pub(crate) const COST_HIRE_LAWYER: u32 = 200_000;

/// v0.6.8: Tuned Dirty Money Economy & Laundering Pipeline constants:
/// - Early manual / manager vault laundering: `$10,000` boss net clean per in-game day.
/// - The Accountant (`Elena Vance`): `$96,000–$120,000 / day` (`$12K–$15K / 3h`, right inside `$80K–$120K/day`),
///   `10%` base cut (drops with owned Fronts down to `2%` floor), PLUS `+50%` Front Business Synergy!
/// - Emergency Instant Launder: steep `22%` fee (up to `$50K` clean per wash) to cover urgent payroll.
/// - Weekly Combined Payroll: Managers `$1,200/wk`, Specialists `$2,500/wk`, Active crew `$150/wk`.
pub(crate) const GAME_DAY_MIN: u64 = 1_440;
pub(crate) const WEEKLY_PAYROLL_MIN: u64 = 7 * GAME_DAY_MIN;
pub(crate) const VAULT_DAILY_BOSS_CAP: u64 = 10_000;
pub(crate) const MANUAL_LAUNDER_CUT_PCT: u32 = 15;
pub(crate) const MANAGER_LAUNDER_CUT_PCT: u8 = 15;
pub(crate) const EMERGENCY_LAUNDER_CUT_PCT: u8 = 22;
pub(crate) const EMERGENCY_LAUNDER_MAX_CLEAN: u64 = 50_000;
pub(crate) const ACCOUNTANT_LAUNDER_INTERVAL_MIN: u64 = 180; // every 3 in-game hours
pub(crate) const ACCOUNTANT_PASSIVE_INTERVAL_MIN: u64 = 720; // every 12 in-game hours
pub(crate) const ACCOUNTANT_LAUNDER_CUT_PCT: u32 = 10;
pub(crate) const ACCOUNTANT_DAILY_BOSS_BASE: u64 = 96_000; // $96K/day = $12K per 3h cycle
pub(crate) const ACCOUNTANT_DAILY_FRONTS_BONUS: u64 = 8_000; // +$8K/day per Fronts tier -> up to $120K/day ($15K/3h)
pub(crate) const ACCOUNTANT_FRONT_SYNERGY_PCT: u64 = 50; // +50% on every owned Front Business's 3h cycle!
pub(crate) const WEEKLY_SOLDIER_SALARY: u64 = 150;
pub(crate) const WEEKLY_MANAGER_SALARY: u64 = 1_200;
pub(crate) const WEEKLY_SPECIALIST_SALARY: u64 = 2_500;
pub(crate) const MAX_SKILLED_ASSOCIATES: usize = 16;
pub(crate) const UNPAID_CREW_WARN_DAYS: u32 = 3;
pub(crate) const UNPAID_CREW_WALKOUT_DAYS: u32 = 5;

/// v0.6.4: The Lawyer bail & busted-loss reduction percentages.
pub(crate) const LAWYER_BAIL_DISCOUNT_PCT: u32 = 50;
pub(crate) const LAWYER_BUSTED_REFUND_PCT: u32 = 60;

/// v0.8.0: Politician Skilled Associate ("Senator Armstrong") — unlocked by Operation Skyfall Part 2.
/// Paid recurring clean money ($50K / 7 in-game days); missing payroll past the 12h grace window
/// triggers an instant 6-star federal betrayal and revokes perks until you pay & re-threaten him!
pub(crate) const POLITICIAN_WEEKLY_PAYROLL: u32 = 50_000;
pub(crate) const POLITICIAN_OVERDUE_GRACE_MIN: u64 = 720; // 12 in-game hours
pub(crate) const POLITICIAN_OP_PAYOUT_BONUS_PCT: u64 = 25;
pub(crate) const POLITICIAN_OP_ODDS_BONUS: i32 = 12;
pub(crate) const POLITICIAN_HEIST_ODDS_BONUS: i32 = 10;
pub(crate) const POLITICIAN_LAUNDER_FEE_CUT_PCT: u8 = 3;
pub(crate) const POLITICIAN_CASUALTY_CUT_PCT: u32 = 35;

/// Dirty Cop trigger probability (%) on Armored Convoy Hit resolution.
pub(crate) const DIRTY_COP_CONVOY_CHANCE_PCT: u32 = 18;
/// Cooldown between manual Clear Wanted calls (ms).
pub(crate) const CLEAR_WANTED_COOLDOWN_MS: u64 = 45_000;
/// Passive Police Misinformation interval (ms).
pub(crate) const MISINFO_INTERVAL_MS: u64 = 35_000;
/// v0.8.0: Maximum autonomous Dirty Cop dispatch assists per in-game day (in addition to 1x/pursuit).
pub(crate) const MAX_MISINFO_PER_DAY: u8 = 2;
/// Radius within which living police officers AND overhead police helicopters are checked for LOS.
pub(crate) const POLICE_LOS_RADIUS_M: f32 = 240.0;
/// Prison Break bonus granted by having the Dirty Cop on payroll (persisted for v0.6.1).
pub(crate) const DIRTY_COP_PRISON_BREAK_BONUS_PCT: u8 = 15;

/// Verified GTA VI 1.0.2.1 ped model hashes for the Dirty Cop roadside cruiser encounter & ambush squad.
pub(crate) const DIRTY_COP_MODEL: u64 = 0xDFD6_736E_AE43_BE37;    // cs_dirtycop_01
pub(crate) const DIRTY_COP_FALLBACK: u64 = 0x38F7_2C47_5916_5F35; // s_m_m_dirtycops_00
pub(crate) const DIRTY_COP_SQUAD_MODELS: [u64; 4] = [
    0x38F7_2C47_5916_5F35, // s_m_m_dirtycops_00
    0xA818_DEF9_0575_E389, // s_m_m_dirtycops_01
    0x1790_F600_F07B_321B, // s_f_m_dirtycops_00
    0xE309_3586_4A8F_DB5A, // s_m_x_aa_armoredswat_00
];

/// v0.7.1: Curated LAND-VERIFIED isolated rural / back-road spots across Leonida (far from busy
/// Key Lento & Vice City avenues and clear of story safehouses!) where Sgt. Kovacs parks with 4
/// hidden officers behind cover.
pub(crate) const RURAL_DIRTY_COP_SPOTS: &[(&str, [f32; 3], f32)] = &[
    ("Keys Outskirts Highway Pull-Off", [-2609.0, -6326.3, 4.5], 0.9),
    ("West Coast Smuggler Dirt Spur", [-4536.2, -2379.9, 6.0], 2.1),
    ("North Leonida Winery Back-Road", [-3867.0, 5318.9, 22.0], 1.4),
    ("Lake Leonida Outpost Spur", [-2019.2, 7045.9, 18.0], 0.4),
    ("Wild Hog Airfield Back-Road", [-7151.3, 3476.8, 14.0], 2.6),
    ("Big Day Rural Highway Pull-Off", [-2787.2, 4520.0, 16.0], 1.1),
];

/// Pure selector picking an isolated rural back-road meeting spot (preferring the nearest spot
/// that is >= 350 m from the player so Kovacs is never spawned on a busy strip right beside you!).
pub(crate) fn pick_rural_dirty_cop_spot(player_pos: Vec3) -> (&'static str, Vec3, f32) {
    let mut best: Option<(&'static str, Vec3, f32, f32)> = None;
    for &(name, pos, hdg) in RURAL_DIRTY_COP_SPOTS {
        let v = Vec3::new(pos[0], pos[1], pos[2]);
        let d = v.distance(player_pos);
        // Strongly prefer spots >= 350 m away (genuine out-of-the-way rural meet).
        let score = if d >= 350.0 { d } else { d + 8_000.0 };
        if best.map_or(true, |b| score < b.3) {
            best = Some((name, v, hdg, score));
        }
    }
    let (name, v, hdg, _) = best.unwrap_or(("West Keys Empty Cove Back-Road", Vec3::new(-2895.0, -3420.0, 5.2), 0.8, 0.0));
    (name, v, hdg)
}

/// v0.7.1: Computes decayed recent Clear Wanted uses (decays by 1 per quiet in-game day).
pub(crate) fn effective_clear_wanted_uses(uses: u32, last_day: u64, cur_day: u64) -> u32 {
    if uses == 0 || last_day == 0 {
        return uses;
    }
    let quiet_days = cur_day.saturating_sub(last_day) as u32;
    uses.saturating_sub(quiet_days)
}

/// v0.7.1: Increasingly expensive Clear Wanted fee — scales with wanted stars (`$5K * stars`) AND
/// escalates `+50%` per recent call (capped at `5.0x`) so abusing Kovacs gets sharply pricier!
pub(crate) fn compute_clear_wanted_cost(wanted: u32, effective_uses: u32) -> u32 {
    let stars = wanted.clamp(1, 6);
    let base = COST_CLEAR_WANTED.saturating_mul(stars);
    // Multiplier in halves: 2/2 (1.0x), 3/2 (1.5x), 4/2 (2.0x), ..., capped at 10/2 (5.0x).
    let mult_halves = 2u32.saturating_add(effective_uses).min(10);
    base.saturating_mul(mult_halves) / 2
}

/// Current live Clear Wanted price shown on SYNDICATE OS & Classic Menu buttons.
pub(crate) fn next_clear_wanted_cost(st: &ModState, wanted_hint: u32) -> u32 {
    let cur_day = st.clock.minutes / GAME_DAY_MIN;
    let eff = effective_clear_wanted_uses(
        st.specialists.clear_wanted_uses,
        st.specialists.clear_wanted_last_day,
        cur_day,
    );
    compute_clear_wanted_cost(wanted_hint.max(1), eff)
}

const POLICE_CRUISER_NAMES: &[&str] = &["Police", "Interceptor", "Cruiser", "Buffalo", "Scout"];

// -------------------------------------------------------------------------------------------------
// Persisted Specialist & Inbox Data
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SpecialistsState {
    pub(crate) hacker_unlocked: bool,
    pub(crate) hacker_hired: bool,
    pub(crate) soviet_unlocked: bool,
    pub(crate) soviet_hired: bool,
    pub(crate) dirty_cop_unlocked: bool,
    pub(crate) dirty_cop_hired: bool,
    pub(crate) accountant_unlocked: bool,
    pub(crate) accountant_hired: bool,
    pub(crate) lawyer_unlocked: bool,
    pub(crate) lawyer_hired: bool,
    pub(crate) prison_break_bonus_pct: u8,
    pub(crate) last_launder_min: u64,
    pub(crate) last_passive_min: u64,
    /// v0.7.1: Sgt. Kovacs weekly bribe deadline (in-game minutes), warning stage (`0..=3`),
    /// flip flag & prior-hire counter (for second-deal dialogue!), plus escalating Clear Wanted counter.
    pub(crate) dirty_cop_bribe_due_min: u64,
    pub(crate) dirty_cop_warn_stage: u8,
    pub(crate) dirty_cop_flipped: bool,
    pub(crate) dirty_cop_times_hired: u8,
    pub(crate) clear_wanted_uses: u32,
    pub(crate) clear_wanted_last_day: u64,
    pub(crate) last_clear_wanted_ms: u64,
    pub(crate) last_misinfo_ms: u64,
    /// v0.7.1 / v0.8.0: Caps Sgt. Kovacs's passive bogus-sighting dispatch assist to AT MOST ONCE
    /// per wanted pursuit AND AT MOST `MAX_MISINFO_PER_DAY` (2) times per in-game day (and can be
    /// toggled completely off via `dirty_cop_passive_disabled` for manual-only calls!).
    pub(crate) misinfo_used_this_pursuit: bool,
    pub(crate) dirty_cop_passive_disabled: bool,
    pub(crate) misinfo_day: u64,
    pub(crate) misinfo_today: u8,
    /// v0.8.0: Politician Skilled Associate ("Senator Armstrong") — unlocked via Operation Skyfall!
    pub(crate) politician_unlocked: bool,
    pub(crate) politician_hired: bool,
    pub(crate) politician_flipped: bool,
    pub(crate) politician_payroll_due_min: u64,
    pub(crate) politician_warn_stage: u8,
}

impl SpecialistsState {
    pub(crate) fn encode(&self) -> String {
        let mut flags: u32 = 0;
        if self.hacker_unlocked { flags |= 1 << 0; }
        if self.hacker_hired { flags |= 1 << 1; }
        if self.soviet_unlocked { flags |= 1 << 2; }
        if self.soviet_hired { flags |= 1 << 3; }
        if self.dirty_cop_unlocked { flags |= 1 << 4; }
        if self.dirty_cop_hired { flags |= 1 << 5; }
        if self.accountant_unlocked { flags |= 1 << 6; }
        if self.accountant_hired { flags |= 1 << 7; }
        if self.lawyer_unlocked { flags |= 1 << 8; }
        if self.lawyer_hired { flags |= 1 << 9; }
        if self.dirty_cop_flipped { flags |= 1 << 10; }
        if self.politician_unlocked { flags |= 1 << 11; }
        if self.politician_hired { flags |= 1 << 12; }
        if self.politician_flipped { flags |= 1 << 13; }
        if self.dirty_cop_passive_disabled { flags |= 1 << 14; }
        format!(
            "{flags}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.prison_break_bonus_pct,
            self.last_launder_min,
            self.last_passive_min,
            self.dirty_cop_bribe_due_min,
            self.dirty_cop_warn_stage,
            self.dirty_cop_times_hired,
            self.clear_wanted_uses,
            self.clear_wanted_last_day,
            self.politician_payroll_due_min,
            self.politician_warn_stage,
            self.misinfo_day,
            self.misinfo_today,
        )
    }

    pub(crate) fn decode(s: &str) -> Self {
        let mut it = s.split('|');
        let flags = it.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let dirty_cop_hired = flags & (1 << 5) != 0;
        let pbb = it
            .next()
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(if dirty_cop_hired { DIRTY_COP_PRISON_BREAK_BONUS_PCT } else { 0 });
        let last_launder_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let last_passive_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let dirty_cop_bribe_due_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let dirty_cop_warn_stage = it.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
        let dirty_cop_times_hired = it
            .next()
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(if dirty_cop_hired { 1 } else { 0 });
        let clear_wanted_uses = it.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let clear_wanted_last_day = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let politician_payroll_due_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let politician_warn_stage = it.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
        let misinfo_day = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let misinfo_today = it.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
        Self {
            hacker_unlocked: flags & (1 << 0) != 0,
            hacker_hired: flags & (1 << 1) != 0,
            soviet_unlocked: flags & (1 << 2) != 0,
            soviet_hired: flags & (1 << 3) != 0,
            dirty_cop_unlocked: flags & (1 << 4) != 0,
            dirty_cop_hired,
            accountant_unlocked: flags & (1 << 6) != 0,
            accountant_hired: flags & (1 << 7) != 0,
            lawyer_unlocked: flags & (1 << 8) != 0,
            lawyer_hired: flags & (1 << 9) != 0,
            dirty_cop_flipped: flags & (1 << 10) != 0,
            prison_break_bonus_pct: if dirty_cop_hired { pbb.max(DIRTY_COP_PRISON_BREAK_BONUS_PCT) } else { pbb },
            last_launder_min,
            last_passive_min,
            dirty_cop_bribe_due_min,
            dirty_cop_warn_stage,
            dirty_cop_times_hired,
            clear_wanted_uses,
            clear_wanted_last_day,
            last_clear_wanted_ms: 0,
            last_misinfo_ms: 0,
            misinfo_used_this_pursuit: false,
            dirty_cop_passive_disabled: flags & (1 << 14) != 0,
            misinfo_day,
            misinfo_today,
            politician_unlocked: flags & (1 << 11) != 0,
            politician_hired: flags & (1 << 12) != 0,
            politician_flipped: flags & (1 << 13) != 0,
            politician_payroll_due_min,
            politician_warn_stage,
        }
    }

    pub(crate) fn hired_count(&self) -> usize {
        self.hacker_hired as usize
            + self.soviet_hired as usize
            + self.dirty_cop_hired as usize
            + self.accountant_hired as usize
            + self.lawyer_hired as usize
            + self.politician_hired as usize
    }

    /// True while Senator Armstrong is paid on clean-money payroll (all 4 Politician perks active!).
    pub(crate) fn politician_perks_active(&self) -> bool {
        self.politician_unlocked && self.politician_hired && !self.politician_flipped
    }

    /// The Hacker cuts heist prep durations by 35% (floor 360 game min = 6 h).
    pub(crate) fn apply_prep_duration(&self, base_min: u64) -> u64 {
        if self.hacker_hired && base_min > 0 {
            ((base_min * 65) / 100).max(360)
        } else {
            base_min
        }
    }

    /// The Hacker boosts payouts by +10%; Senator Armstrong (Politician) adds +25% International/Syndicate boost!
    pub(crate) fn apply_payout_bonus(&self, base_cash: u32) -> u32 {
        let mut pct: u64 = 100;
        if self.hacker_hired {
            pct += 10;
        }
        if self.politician_perks_active() {
            pct += POLITICIAN_OP_PAYOUT_BONUS_PCT;
        }
        ((base_cash as u64 * pct) / 100) as u32
    }

    /// Treasury & Customs Shield (Senator Armstrong): slashes laundering fees by -3% (floor 1%).
    pub(crate) fn apply_treasury_fee_cut(&self, cut_pct: u8) -> u8 {
        if self.politician_perks_active() {
            cut_pct.saturating_sub(POLITICIAN_LAUNDER_FEE_CUT_PCT).max(1)
        } else {
            cut_pct
        }
    }

    /// No-Fly Interference (Senator Armstrong): cuts High-Risk Op casualties by 35%.
    pub(crate) fn apply_no_fly_casualty_cut(&self, losses: usize) -> usize {
        if self.politician_perks_active() && losses > 0 {
            ((losses * (100 - POLITICIAN_CASUALTY_CUT_PCT as usize)) / 100).max(0)
        } else {
            losses
        }
    }

    /// The Soviet Connection mentors Elite training 40% faster & 35% cheaper (stacks with Elites!).
    pub(crate) fn apply_soviet_elite_training(&self, cost: u32, duration_min: u64) -> (u32, u64) {
        if !self.soviet_hired || cost == 0 {
            return (cost, duration_min);
        }
        let disc_cost = (((cost as u64 * 65) / 100 + 50) / 100 * 100).max(1_500) as u32;
        let fast_dur = ((duration_min * 60) / 100).max(240);
        (disc_cost, fast_dur)
    }

    /// Odds bonus for High-Risk Ops (+8% Soviet Connection, +10% Senator Armstrong No-Fly Interference).
    pub(crate) fn heist_odds_bonus(&self) -> i32 {
        (if self.soviet_hired { 8 } else { 0 })
            + (if self.politician_perks_active() { POLITICIAN_HEIST_ODDS_BONUS } else { 0 })
    }

    /// Odds bonus for regular operations (+5% Soviet Connection, +12% Senator Armstrong International Ops).
    pub(crate) fn regular_op_odds_bonus(&self) -> i32 {
        (if self.soviet_hired { 5 } else { 0 })
            + (if self.politician_perks_active() { POLITICIAN_OP_ODDS_BONUS } else { 0 })
    }
}

/// Inline action button attached to a SYNDICATE OS `Messages` inbox entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MsgAction {
    #[default]
    None,
    HireHacker,
    HireSoviet,
    TrackDirtyCop,
    BribeDirtyCop,
    ClearWanted,
    OpenHeists,
    HireAccountant,
    HireLawyer,
    PayKovacsBribe,
    PaySenatorPayroll,
    /// v1.0.0-beta.35: the unknown number's "Open Turbo" button.
    OpenGarage,
}

impl MsgAction {
    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::HireHacker => 1,
            Self::HireSoviet => 2,
            Self::TrackDirtyCop => 3,
            Self::BribeDirtyCop => 4,
            Self::ClearWanted => 5,
            Self::OpenHeists => 6,
            Self::HireAccountant => 7,
            Self::HireLawyer => 8,
            Self::PayKovacsBribe => 9,
            Self::PaySenatorPayroll => 10,
            Self::OpenGarage => 11,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::HireHacker,
            2 => Self::HireSoviet,
            3 => Self::TrackDirtyCop,
            4 => Self::BribeDirtyCop,
            5 => Self::ClearWanted,
            6 => Self::OpenHeists,
            7 => Self::HireAccountant,
            8 => Self::HireLawyer,
            9 => Self::PayKovacsBribe,
            10 => Self::PaySenatorPayroll,
            11 => Self::OpenGarage,
            _ => Self::None,
        }
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::None => "",
            Self::HireHacker => "hire_hacker",
            Self::HireSoviet => "hire_soviet",
            Self::TrackDirtyCop => "track_dirty_cop",
            Self::BribeDirtyCop => "bribe_dirty_cop",
            Self::ClearWanted => "clear_wanted",
            Self::OpenHeists => "open_heists",
            Self::HireAccountant => "hire_accountant",
            Self::HireLawyer => "hire_lawyer",
            Self::PayKovacsBribe => "pay_kovacs_bribe",
            Self::PaySenatorPayroll => "pay_senator_payroll",
            Self::OpenGarage => "ui_open_turbo",
        }
    }

    pub(crate) fn button_label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::HireHacker => "Hire Hacker ($250K)",
            Self::HireSoviet => "Hire Viktor ($350K)",
            Self::TrackDirtyCop => "Set Waypoint",
            Self::BribeDirtyCop => "Pay Hush Money ($150K)",
            Self::ClearWanted => "Call Clear Wanted",
            Self::OpenHeists => "Open Heists",
            Self::HireAccountant => "Hire Elena ($85K)",
            Self::HireLawyer => "Hire Mercer ($200K)",
            Self::PayKovacsBribe => "Pay Weekly Bribe ($35K)",
            Self::PaySenatorPayroll => "Pay / Threaten Senator ($50K)",
            Self::OpenGarage => "Open Turbo",
        }
    }
}

/// One SMS / encrypted text inside SYNDICATE OS `Messages`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InboxMessage {
    pub(crate) id: u32,
    pub(crate) sender: String,
    /// 0 = Crew, 1 = Manager, 2 = Specialist.
    pub(crate) role: u8,
    pub(crate) time_str: String,
    pub(crate) body: String,
    pub(crate) unread: bool,
    pub(crate) action: MsgAction,
    /// v1.0.0-beta.43: the contact's answer to a boss reply (does not reopen spent replies).
    /// Saved as bit 2 of the unread field.
    pub(crate) answer: bool,
}

fn sanitize_field(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '|' | '\n' | '\r' | '\x1f' => ' ',
            _ => c,
        })
        .collect()
}

pub(crate) fn encode_messages(msgs: &[InboxMessage]) -> String {
    let mut out = String::new();
    for (i, m) in msgs.iter().take(MAX_INBOX).enumerate() {
        if i > 0 {
            out.push('\x1f');
        }
        out.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}",
            m.id,
            sanitize_field(&m.sender),
            m.role,
            sanitize_field(&m.time_str),
            u8::from(m.unread) | (u8::from(m.answer) << 1),
            m.action.to_u8(),
            sanitize_field(&m.body),
        ));
    }
    out
}

pub(crate) fn decode_messages(raw: &str) -> Vec<InboxMessage> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    raw.split('\x1f')
        .filter_map(|line| {
            let mut it = line.splitn(7, '|');
            let id = it.next()?.parse::<u32>().ok()?;
            let sender = String::from(it.next()?);
            let role = it.next()?.parse::<u8>().ok()?;
            let time_str = String::from(it.next()?);
            let flags = it.next()?.parse::<u8>().unwrap_or(0);
            let (unread, answer) = (flags & 1 != 0, flags & 2 != 0);
            let action = MsgAction::from_u8(it.next()?.parse::<u8>().ok()?);
            let body = String::from(it.next()?);
            Some(InboxMessage { id, sender, role, time_str, body, unread, action, answer })
        })
        .take(MAX_INBOX)
        .collect()
}

pub(crate) fn push_inbox(
    st: &mut ModState,
    sender: &str,
    role: u8,
    body: impl Into<String>,
    action: MsgAction,
) {
    let body_s = body.into();
    let probe = InboxMessage {
        id: 0,
        sender: String::from(sender),
        role,
        time_str: String::new(),
        body: body_s.clone(),
        unread: true,
        action,
        answer: false,
    };
    let probe_thread = crate::papergram::thread_of(&probe);
    let dup = st
        .inbox
        .iter()
        .filter(|m| crate::papergram::thread_of(m) == probe_thread)
        .take(3)
        .any(|m| m.sender == sender && m.body == body_s);
    if dup {
        return;
    }
    let (hh, mm) = st.clock.last_hm.unwrap_or((12, 0));
    let id = st.next_msg_id.max(1);
    st.next_msg_id = id.saturating_add(1);
    st.inbox.insert(
        0,
        InboxMessage {
            id,
            sender: String::from(sender),
            role,
            time_str: format!("{hh:02}:{mm:02}"),
            body: body_s,
            unread: true,
            action,
            answer: false,
        },
    );
    let thread = crate::papergram::thread_of(&st.inbox[0]);
    crate::papergram::cap_thread(&mut st.inbox, thread);
    if st.inbox.len() > MAX_INBOX {
        st.inbox.truncate(MAX_INBOX);
    }
}

pub(crate) fn unread_count(st: &ModState) -> usize {
    st.inbox.iter().filter(|m| m.unread).count()
}

pub(crate) fn mark_all_read(st: &mut ModState) -> bool {
    let mut changed = false;
    for m in &mut st.inbox {
        if m.unread {
            m.unread = false;
            changed = true;
        }
    }
    changed
}

// -------------------------------------------------------------------------------------------------
// Transient Dirty Cop Roadside Encounter
// -------------------------------------------------------------------------------------------------

pub(crate) struct DirtyCopEncounter {
    pub(crate) spot_name: &'static str,
    pub(crate) at: Vec3,
    pub(crate) heading: f32,
    pub(crate) cruiser: Option<ScriptHandle>,
    pub(crate) officer: Option<ScriptHandle>,
    /// v0.7.1: 4 hidden tactical backup officers crouching behind nearby trees/cover!
    pub(crate) ambush_squad: Vec<ScriptHandle>,
    pub(crate) ambush_hps: Vec<i32>,
    pub(crate) blip: Option<Blip>,
    pub(crate) spawned_ms: u64,
    pub(crate) settled: bool,
    pub(crate) confronted: bool,
    pub(crate) is_second_deal: bool,
    pub(crate) officer_start_hp: i32,
    pub(crate) aimed_ms: u64,
    pub(crate) aim_warned: bool,
    pub(crate) ambush_triggered: bool,
    pub(crate) ambush_triggered_ms: u64,
}

pub(crate) fn cleanup_dirty_cop(g: &Game<'_>, enc: &mut Option<DirtyCopEncounter>) {
    if let Some(e) = enc.take() {
        if let Some(b) = e.blip {
            let _ = g.remove_blip(b);
        }
        if let Some(oh) = e.officer {
            if let Some(p) = g.ped_from_handle(oh) {
                let _ = p.delete();
            }
        }
        for sh in e.ambush_squad {
            if let Some(p) = g.ped_from_handle(sh) {
                let _ = p.delete();
            }
        }
        if let Some(ch) = e.cruiser {
            if let Some(v) = g.vehicle_from_handle(ch) {
                let _ = v.delete();
            }
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Unlock Hooks & Hiring / Bribe Actions
// -------------------------------------------------------------------------------------------------

/// v0.6.4: Pure spoiler-free visibility flags for all 5 High-Profile Specialists.
/// Locked/unmet specialists stay 100% hidden until their heist win or emergent event unlocks them!
/// Note: Dirty Cop, Accountant, and Lawyer stay 100% hidden even when `force_unlocked` is toggled
/// for heist testing — ONLY completing their actual heist/incident reveals them!
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct VisibleSpecialists {
    pub(crate) hacker: bool,
    pub(crate) soviet: bool,
    pub(crate) dirty_cop: bool,
    pub(crate) accountant: bool,
    pub(crate) lawyer: bool,
    pub(crate) politician: bool,
}

impl VisibleSpecialists {
    pub(crate) fn count(self) -> usize {
        self.hacker as usize
            + self.soviet as usize
            + self.dirty_cop as usize
            + self.accountant as usize
            + self.lawyer as usize
            + self.politician as usize
    }
}

pub(crate) fn visible_specialists_all(st: &ModState) -> VisibleSpecialists {
    let sp = &st.specialists;
    VisibleSpecialists {
        hacker: sp.hacker_unlocked || sp.hacker_hired || st.heist.yacht_owned || st.heist.force_unlocked,
        soviet: sp.soviet_unlocked || sp.soviet_hired || st.heist.jet_owned || st.heist.force_unlocked,
        dirty_cop: sp.dirty_cop_unlocked || sp.dirty_cop_hired || st.dirty_cop_encounter.is_some(),
        accountant: sp.accountant_unlocked || sp.accountant_hired || st.heist.bank_heist_done,
        lawyer: sp.lawyer_unlocked || sp.lawyer_hired || st.heist.prison_break_done,
        politician: sp.politician_unlocked || sp.politician_hired || st.skyfall.part2_done,
    }
}

pub(crate) fn senator_payroll_due_label(st: &ModState) -> String {
    if st.specialists.politician_flipped || !st.specialists.politician_hired {
        return String::from("FLIPPED — Pay & Re-Threaten!");
    }
    let due = st.specialists.politician_payroll_due_min;
    if due == 0 || st.clock.minutes >= due {
        String::from("DUE NOW")
    } else {
        let rem_h = (due.saturating_sub(st.clock.minutes) / 60).max(1);
        if rem_h >= 24 {
            format!("{}d {}h", rem_h / 24, rem_h % 24)
        } else {
            format!("{rem_h}h")
        }
    }
}

/// v0.6.2 compatibility helper returning `(hacker, soviet, dirty_cop)`.
#[cfg(test)]
pub(crate) fn visible_specialists(st: &ModState) -> (bool, bool, bool) {
    let v = visible_specialists_all(st);
    (v.hacker, v.soviet, v.dirty_cop)
}

/// v0.6.2 / v0.6.4: Existing-save backfill called on `load_store`: unlocks any heist-earned
/// specialist whose heist is already completed on an older save (idempotent, never leaks locked ones).
pub(crate) fn reconcile_unlocked_specialists(st: &mut ModState) {
    if st.heist.yacht_owned && !st.specialists.hacker_unlocked {
        on_yacht_heist_won(st);
    }
    if st.heist.jet_owned && !st.specialists.soviet_unlocked {
        on_jet_heist_won(st);
    }
    if st.heist.bank_heist_done && !st.specialists.accountant_unlocked {
        on_bank_heist_won(st);
    }
    if st.specialists.accountant_unlocked || st.specialists.accountant_hired {
        clear_manager_laundering(st);
    }
    if st.heist.prison_break_done && !st.specialists.lawyer_unlocked {
        on_prison_break_won(st);
    }
    if st.skyfall.part2_done && !st.specialists.politician_unlocked {
        unlock_and_hire_politician(st, st.clock.minutes);
    }
}

/// v0.6.7: Clears any Manager assigned to `ManagerOrder::Laundering` once The Accountant is
/// unlocked or hired (returning them to `Idle` so Elena exclusively leads laundering).
pub(crate) fn clear_manager_laundering(st: &mut ModState) -> Vec<String> {
    let mut cleared = Vec::new();
    for m in &mut st.managers {
        if m.order == crate::ManagerOrder::Laundering {
            m.order = crate::ManagerOrder::Idle;
            cleared.push(m.codename.clone());
        }
    }
    cleared
}

/// Called on Leonida Reserve Bank Heist victory: unlocks Specialist #4 (The Accountant) spoiler-free!
pub(crate) fn on_bank_heist_won(st: &mut ModState) {
    if st.specialists.accountant_unlocked {
        return;
    }
    st.specialists.accountant_unlocked = true;
    st.auto_open_inbox = true;
    let cleared = clear_manager_laundering(st);
    push_inbox(
        st,
        "Elena Vance (Accountant)",
        2,
        "Saw your crew hit the Leonida Reserve, boss. Put me on retainer ($85K): I'll auto-launder up to $75K/day (10% cut, dropping with fronts), settle owed crew cuts automatically, AND boost every Front Business you buy by +50%.",
        MsgAction::HireAccountant,
    );
    st.push_log(String::from("[SPECIALIST] Unlocked The Accountant (Elena Vance) — check SYNDICATE OS > Crew > Messages ($85K)"));
    for name in cleared {
        st.push_log(format!("[VAULT] The Accountant unlocked — Manager {name} returned from Laundering to Idle"));
    }
}

/// Called on Prison Break Heist victory: unlocks Specialist #5 (The Lawyer) spoiler-free!
pub(crate) fn on_prison_break_won(st: &mut ModState) {
    if st.specialists.lawyer_unlocked {
        return;
    }
    st.specialists.lawyer_unlocked = true;
    st.auto_open_inbox = true;
    push_inbox(
        st,
        "Saul 'Slick' Mercer (Lawyer)",
        2,
        "Better call Mercer, boss. Airlifting your guy out of Leonida State Pen? Terrible optics! Hire me ($200K): I auto-bail your soldiers the second they get booked, slash bail bills 50%, and cut your busted cash losses by 60%.",
        MsgAction::HireLawyer,
    );
    st.push_log(String::from("[SPECIALIST] Unlocked The Lawyer (Saul 'Slick' Mercer) — check SYNDICATE OS > Crew > Messages ($200K)"));
}

/// Called on Yacht Heist victory: unlocks The Hacker (C. Leek) and sends an encrypted SMS.
pub(crate) fn on_yacht_heist_won(st: &mut ModState) {
    if st.specialists.hacker_unlocked {
        return;
    }
    st.specialists.hacker_unlocked = true;
    st.auto_open_inbox = true;
    push_inbox(
        st,
        "C. Leek (Hacker)",
        2,
        "Nice hit on that CB69. Yeah, I'm the guy who leaked the billionaire's whole manifest while your crew swept the deck. Put me on retainer ($250K): -35% heist prep times and +10% cut on every job.",
        MsgAction::HireHacker,
    );
    st.push_log(String::from("[SPECIALIST] Unlocked Leek (C. Leek — Hacker) — check SYNDICATE OS > Crew > Messages ($250K)"));
}

/// Called on Military Jet Heist victory: unlocks The Soviet Connection and posts an SMS.
pub(crate) fn on_jet_heist_won(st: &mut ModState) {
    if st.specialists.soviet_unlocked {
        return;
    }
    st.specialists.soviet_unlocked = true;
    st.auto_open_inbox = true;
    push_inbox(
        st,
        "Viktor (Soviet)",
        2,
        "A P-996 stolen straight off Mile Zero tarmac — reminds me of MiG-29 days. Hire me ($350K): I drill Elite squads 40% faster & 35% cheaper, +8% heist odds and +5% op odds.",
        MsgAction::HireSoviet,
    );
    st.push_log(String::from("[SPECIALIST] Unlocked The Soviet Connection — check SYNDICATE OS > Crew > Messages ($350K)"));
}

/// Pure roll checking whether an Armored Convoy Hit triggers the Dirty Cop incident.
pub(crate) fn should_trigger_dirty_cop_on_convoy(st: &SpecialistsState, active_encounter: bool, seed: u64) -> bool {
    if st.dirty_cop_hired || active_encounter {
        return false;
    }
    (mix64(seed ^ 0xC09_D177) % 100) < DIRTY_COP_CONVOY_CHANCE_PCT as u64
}

/// Starts the Dirty Cop isolated rural back-road encounter (from Convoy Hit 18% roll or Debug).
/// Supports BOTH first-time deals AND second-time re-hire deals after Kovacs flipped!
pub(crate) fn trigger_dirty_cop_incident(
    g: &Game<'_>,
    st: &mut ModState,
    soldier_name: &str,
) -> bool {
    if st.specialists.dirty_cop_hired {
        return false;
    }
    let Ok(me) = g.player() else { return false };
    let Ok(me_pos) = me.position() else { return false };
    cleanup_dirty_cop(g, &mut st.dirty_cop_encounter);

    // v0.7.1: Pick an isolated rural back-road spot far from busy Key Lento / Vice City streets!
    let (spot_name, rural_pos, mut heading) = pick_rural_dirty_cop_spot(me_pos);
    let mut spot = rural_pos;
    if let Some((node, h)) = natives::road_node_near(g, rural_pos) {
        if node.distance(rural_pos) <= 120.0 {
            spot = node;
            heading = h;
        }
    }
    let is_second_deal = st.specialists.dirty_cop_flipped || st.specialists.dirty_cop_times_hired > 0;

    // Pre-request cruiser, Sgt. Kovacs & all 4 hidden ambush officer models right away so they
    // stream in cleanly before the player arrives at the isolated back-road!
    if let Some(cm) = g
        .vehicle_models()
        .into_iter()
        .find(|vm| {
            let l = vm.label().to_ascii_lowercase();
            POLICE_CRUISER_NAMES.iter().any(|w| l.contains(&w.to_ascii_lowercase()))
        })
        .map(|vm| vm.model)
    {
        let _ = g.request_model(cm);
    }
    let _ = g.request_model(Model::from_hash(DIRTY_COP_MODEL));
    let _ = g.request_model(Model::from_hash(DIRTY_COP_FALLBACK));
    for &mh in &DIRTY_COP_SQUAD_MODELS {
        let _ = g.request_model(Model::from_hash(mh));
    }

    let blip = g.add_blip(BlipType::OBJECTIVE, spot).ok().map(|b| {
        let _ = g.set_blip_style(b, BlipType::YELLOW, true);
        let _ = g.set_blip_name(
            b,
            if is_second_deal {
                "Sgt. Kovacs (Second Deal — Rural Back-Road)"
            } else {
                "Dirty Cop (Isolated Back-Road)"
            },
        );
        b
    });
    st.specialists.dirty_cop_unlocked = true;
    st.auto_open_inbox = true;
    st.dirty_cop_encounter = Some(DirtyCopEncounter {
        spot_name,
        at: spot,
        heading,
        cruiser: None,
        officer: None,
        ambush_squad: Vec::new(),
        ambush_hps: Vec::new(),
        blip,
        spawned_ms: 0,
        settled: false,
        confronted: false,
        is_second_deal,
        officer_start_hp: 0,
        aimed_ms: 0,
        aim_warned: false,
        ambush_triggered: false,
        ambush_triggered_ms: 0,
    });

    let sms_body = if is_second_deal {
        format!(
            "BOSS! Sgt. Kovacs just hit our convoy truck again — says since you stiffed him last time, he's parked out on {spot_name} with armed backup. Wants {} to cut a second deal. Watch your back!",
            fmt_money(COST_BRIBE_DIRTY_COP as u64)
        )
    } else {
        format!(
            "BOSS! Cops pulled over our convoy truck! A crooked sergeant (Sgt. Kovacs) pocketed the manifest and told us to meet him alone on {spot_name} with {} — smells like a trap if you start shooting!",
            fmt_money(COST_BRIBE_DIRTY_COP as u64)
        )
    };
    let role = crate::papergram::squad_role_for_soldier(st, soldier_name);
    push_inbox(st, soldier_name, role, sms_body, MsgAction::TrackDirtyCop);
    st.push_log(format!(
        "[SPECIALIST] Dirty Cop {} at {spot_name} ({:.0},{:.0}) — {} hush money",
        if is_second_deal { "second-deal meet" } else { "back-road meet" },
        spot.x,
        spot.y,
        fmt_money(COST_BRIBE_DIRTY_COP as u64)
    ));
    let _ = g.set_waypoint(spot);
    true
}

pub(crate) fn hire_hacker(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.specialists.hacker_hired {
        drop(st);
        return crate::cs_notify(g, "Leek (C. Leek — Hacker) is already on permanent retainer.");
    }
    if !st.specialists.hacker_unlocked && !st.heist.force_unlocked {
        drop(st);
        return crate::cs_notify(g, "No contact available yet.");
    }
    if let Err(msg) = empire::spend(g, &mut st, COST_HIRE_HACKER) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.specialists.hacker_unlocked = true;
    st.specialists.hacker_hired = true;
    push_inbox(
        &mut st,
        "C. Leek (Hacker)",
        2,
        "Retainer cleared. Your prep timers are cut 35% and I'm skimming +10% extra out of every operation's wires.",
        MsgAction::None,
    );
    st.push_log(format!("[SPECIALIST] Hired Leek (C. Leek — Hacker) ({})", fmt_money(COST_HIRE_HACKER as u64)));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, "Hired Leek (C. Leek — Hacker)! Heist preps -35% time, all ops & heists +10% payout.")
}

pub(crate) fn hire_soviet(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.specialists.soviet_hired {
        drop(st);
        return crate::cs_notify(g, "Viktor (The Soviet Connection) is already on retainer.");
    }
    if !st.specialists.soviet_unlocked && !st.heist.force_unlocked {
        drop(st);
        return crate::cs_notify(g, "Complete the Military Jet Heist first to unlock The Soviet Connection.");
    }
    if let Err(msg) = empire::spend(g, &mut st, COST_HIRE_SOVIET) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.specialists.soviet_unlocked = true;
    st.specialists.soviet_hired = true;
    push_inbox(
        &mut st,
        "Viktor (Soviet)",
        2,
        "Da, boss. Send your green soldiers to my range: 40% faster, 35% cheaper, +8% heist odds and +5% on every regular hit.",
        MsgAction::None,
    );
    st.push_log(format!("[SPECIALIST] Hired The Soviet Connection ({})", fmt_money(COST_HIRE_SOVIET as u64)));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, "Hired Viktor (Soviet)! Elite training -40% time/-35% cost, +8% heist & +5% op odds.")
}

pub(crate) fn track_dirty_cop(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let at = state.borrow().dirty_cop_encounter.as_ref().map(|e| e.at);
    match at {
        Some(pos) => {
            let _ = g.set_waypoint(pos);
            crate::cs_notify(g, "Waypoint set to Sgt. Kovacs's cruiser. Walk up and pay the hush money.")
        }
        None => crate::cs_notify(g, "No active Dirty Cop roadside incident right now."),
    }
}

pub(crate) fn bribe_dirty_cop(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.specialists.dirty_cop_hired {
        drop(st);
        return crate::cs_notify(g, "Sgt. Kovacs (Dirty Cop) is already on your payroll.");
    }
    if !st.specialists.dirty_cop_unlocked && st.dirty_cop_encounter.is_none() && !st.heist.force_unlocked {
        drop(st);
        return crate::cs_notify(g, "The Dirty Cop appears during an Armored Convoy Hit incident (or via Debug).");
    }
    if let Some(ref enc) = st.dirty_cop_encounter {
        if enc.ambush_triggered {
            drop(st);
            return crate::cs_notify(g, "Too late — you blew the meet! Survive the ambush and wait for another convoy opening.");
        }
        let near = g
            .player()
            .ok()
            .and_then(|p| p.position().ok())
            .is_some_and(|p| p.distance(enc.at) <= 28.0);
        if !near && !st.heist.force_unlocked {
            let at = enc.at;
            drop(st);
            let _ = g.set_waypoint(at);
            return crate::cs_notify(g, "Meet Sgt. Kovacs out on the marked rural back-road first (waypoint set)!");
        }
    }
    if let Err(msg) = empire::spend(g, &mut st, COST_BRIBE_DIRTY_COP) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    let is_second = st.specialists.dirty_cop_flipped
        || st.specialists.dirty_cop_times_hired > 0
        || st.dirty_cop_encounter.as_ref().is_some_and(|e| e.is_second_deal);
    let now_min = st.clock.minutes;
    st.specialists.dirty_cop_unlocked = true;
    st.specialists.dirty_cop_hired = true;
    st.specialists.dirty_cop_flipped = false;
    st.specialists.dirty_cop_times_hired = st.specialists.dirty_cop_times_hired.saturating_add(1);
    st.specialists.dirty_cop_bribe_due_min = now_min.saturating_add(WEEKLY_PAYROLL_MIN);
    st.specialists.dirty_cop_warn_stage = 0;
    st.specialists.prison_break_bonus_pct = DIRTY_COP_PRISON_BREAK_BONUS_PCT;

    // Have Sgt. Kovacs deliver his realistic confirmation line before clearing the scene!
    if let Some(ref enc) = st.dirty_cop_encounter {
        if let Some(op) = enc.officer.and_then(|h| g.ped_from_handle(h)) {
            let line = if is_second {
                "Alright, we're square — for now. Same terms: $35K every week, zero late checks. Cross me a second time and we're done talking."
            } else {
                "Smart choice. Manifest is shredded. Keep my $35K weekly envelope coming on time, and I'll bury your APBs when cops lose eyes on you. Miss a payment and I burn everything."
            };
            let speech_on = st.speech;
            let mut talk = core::mem::take(&mut st.talk);
            talk::say_coordinated_role(
                g,
                &mut talk,
                speech_on,
                &op,
                "Sgt. Kovacs",
                line,
                SpeakerRole::Specialist,
                Priority::High,
                Mode::Auto,
                true,
            );
            st.talk = talk;
        }
    }
    cleanup_dirty_cop(g, &mut st.dirty_cop_encounter);

    let inbox_msg = if is_second {
        format!(
            "Second chance, no third. Pay my {} weekly bribe on time from Crew > Specialists or I drop 5 stars on your head again. Heat-clear calls escalate with use.",
            fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
        )
    } else {
        format!(
            "We have an arrangement. Call me to wipe up to 5 stars once cops lose LOS (starts at $5K/star, rises with use), plus misinformation and +15% Prison Break help. Pay my {} weekly bribe on time — don't make me flip.",
            fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
        )
    };
    push_inbox(&mut st, "Sgt. Kovacs", 2, inbox_msg, MsgAction::ClearWanted);
    let times_hired = st.specialists.dirty_cop_times_hired;
    st.push_log(format!(
        "[SPECIALIST] Sgt. Kovacs on payroll ({}, deal #{}; weekly bribe {}/wk due in 7d)",
        fmt_money(COST_BRIBE_DIRTY_COP as u64),
        times_hired,
        fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
    ));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        &format!(
            "Sgt. Kovacs is on payroll! Clear Wanted & Misinformation active — pay his {} weekly bribe on time or he flips!",
            fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
        ),
    )
}

/// v0.7.1: Events emitted by Sgt. Kovacs's weekly bribe watchdog (`step_dirty_cop_weekly_bribe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DirtyCopBribeEvent {
    /// Day 5 (<= 2 days left): early heads-up.
    WarnDay5 { hours_left: u32 },
    /// Day 6 (<= 1 day left): stern final warning.
    WarnDay6 { hours_left: u32 },
    /// Day 7 (past due, inside 12h grace): urgent overdue notice.
    OverdueGrace,
    /// Past 12h grace: Kovacs FLIPS, revokes payroll, and calls instant 6-star heat!
    BetrayalFlip,
}

/// Pure testable state machine for Sgt. Kovacs's weekly `$35,000` bribe schedule.
pub(crate) fn step_dirty_cop_weekly_bribe(st: &mut ModState, now_min: u64) -> Option<DirtyCopBribeEvent> {
    if !st.specialists.dirty_cop_hired {
        return None;
    }
    // Backwards-compat for pre-v0.7.1 saves where Kovacs was already hired with due_min == 0:
    // give a fresh 7-day runway from current game clock!
    if st.specialists.dirty_cop_bribe_due_min == 0 {
        st.specialists.dirty_cop_bribe_due_min = now_min.saturating_add(WEEKLY_PAYROLL_MIN);
        st.specialists.dirty_cop_warn_stage = 0;
        return None;
    }
    let due = st.specialists.dirty_cop_bribe_due_min;
    if now_min >= due.saturating_add(DIRTY_COP_OVERDUE_GRACE_MIN) {
        // BETRAYAL FLIP! Revoke clear-wanted & inside perks, mark flipped for second-deal lines!
        st.specialists.dirty_cop_hired = false;
        st.specialists.dirty_cop_flipped = true;
        st.specialists.dirty_cop_warn_stage = 0;
        st.specialists.dirty_cop_bribe_due_min = 0;
        st.specialists.prison_break_bonus_pct = 0;
        return Some(DirtyCopBribeEvent::BetrayalFlip);
    }
    if now_min >= due {
        if st.specialists.dirty_cop_warn_stage < 3 {
            st.specialists.dirty_cop_warn_stage = 3;
            return Some(DirtyCopBribeEvent::OverdueGrace);
        }
        return None;
    }
    let rem = due.saturating_sub(now_min);
    let hours_left = ((rem + 59) / 60).max(1) as u32;
    if rem <= GAME_DAY_MIN && st.specialists.dirty_cop_warn_stage < 2 {
        st.specialists.dirty_cop_warn_stage = 2;
        return Some(DirtyCopBribeEvent::WarnDay6 { hours_left });
    }
    if rem <= 2 * GAME_DAY_MIN && st.specialists.dirty_cop_warn_stage < 1 {
        st.specialists.dirty_cop_warn_stage = 1;
        return Some(DirtyCopBribeEvent::WarnDay5 { hours_left });
    }
    None
}

/// Human-readable countdown for Sgt. Kovacs's next weekly bribe.
pub(crate) fn kovacs_bribe_due_label(st: &ModState) -> String {
    if !st.specialists.dirty_cop_hired {
        return String::from("Not hired");
    }
    let due = st.specialists.dirty_cop_bribe_due_min;
    if due == 0 {
        return String::from("in 7d");
    }
    let now = st.clock.minutes;
    if now >= due {
        let left = due.saturating_add(DIRTY_COP_OVERDUE_GRACE_MIN).saturating_sub(now);
        let h = ((left + 59) / 60).max(1);
        format!("OVERDUE! ({h}h left)")
    } else {
        let rem = due.saturating_sub(now);
        let d = rem / GAME_DAY_MIN;
        let h = (rem % GAME_DAY_MIN) / 60;
        if d > 0 {
            format!("in {d}d {h}h")
        } else {
            format!("in {}h", h.max(1))
        }
    }
}

/// v1.0.0-beta.43: Kovacs's answer after burying the stars (6 stars, repeat calls, the max rate).
pub(crate) fn clear_wanted_answer(wanted: u32, uses_before: u32, cost: u32, next: u32) -> String {
    let paid = fmt_money(cost as u64);
    if wanted >= 6 {
        format!("Six stars. That's feds, not county. Cost me favours I didn't have: {paid}. Don't make this a habit.")
    } else if 2 + uses_before >= 10 {
        format!("Done, {paid}. That's my top rate and you've hit it today. IA is counting my calls. Lay low.")
    } else if uses_before >= 2 {
        format!("Buried again ({paid}). Every call today costs more. Next one's about {}.", fmt_money(next as u64))
    } else {
        format!("Done. {wanted}-star APB buried, {paid} wired. Get off the main roads.")
    }
}

/// Manual action: pays Sgt. Kovacs's hefty `$35,000` weekly bribe (Clean Vault -> BuckMe -> Wallet)
/// and resets his 7-day timer & warnings.
pub(crate) fn action_pay_kovacs_bribe(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if !st.specialists.dirty_cop_hired {
        drop(st);
        return crate::cs_notify(g, "Sgt. Kovacs is not currently on payroll.");
    }
    if let Err(msg) = empire::spend_clean_only(g, &mut st, DIRTY_COP_WEEKLY_BRIBE) {
        st.npc_say = Some(String::from("Clean money. You know the rules. Dirty bills come back to both of us."));
        drop(st);
        return crate::cs_notify(
            g,
            &format!("Sgt. Kovacs demands CLEAN money for his weekly envelope ({msg})"),
        );
    }
    let now_min = st.clock.minutes;
    st.specialists.dirty_cop_bribe_due_min = now_min.saturating_add(WEEKLY_PAYROLL_MIN);
    st.specialists.dirty_cop_warn_stage = 0;
    // v1.0.0-beta.43: paid, so his pay buttons go until the next demand.
    crate::papergram::settle(&mut st, 3, MsgAction::PayKovacsBribe);
    crate::papergram::paid_exchange(
        &mut st,
        3,
        "Here's your money, Sergeant. All of it, clean.",
        "Envelope received. Your file stays buried another week.",
    );
    st.push_log(format!(
        "[SPECIALIST] Paid Sgt. Kovacs weekly bribe ({} clean) — good for 7 more days",
        fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
    ));
    save_store(g, &st);
    drop(st);
    let _ = crate::cs_subtitle(
        g,
        "Sgt. Kovacs: Envelope received. Your file stays buried for another week.",
        3_800,
    );
    crate::cs_notify(
        g,
        &format!(
            "Paid Sgt. Kovacs's {} weekly bribe! Next envelope due in 7 in-game days.",
            fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
        ),
    )
}

pub(crate) fn hire_accountant(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.specialists.accountant_hired {
        drop(st);
        return crate::cs_notify(g, "Elena Vance (The Accountant) is already on permanent retainer.");
    }
    if !st.specialists.accountant_unlocked && !st.heist.bank_heist_done {
        drop(st);
        return crate::cs_notify(g, "No contact available yet.");
    }
    if let Err(msg) = empire::spend(g, &mut st, COST_HIRE_ACCOUNTANT) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.specialists.accountant_unlocked = true;
    st.specialists.accountant_hired = true;
    st.specialists.last_launder_min = st.clock.minutes;
    st.specialists.last_passive_min = st.clock.minutes;
    let cleared = clear_manager_laundering(&mut st);
    push_inbox(
        &mut st,
        "Elena Vance (Accountant)",
        2,
        "Retainer wired. Your offshore shells are live: I'll auto-launder up to $75K/day into your Clean Vault (10% cut, less with fronts), settle crew cuts automatically, and boost every owned Front Business by +50%.",
        MsgAction::None,
    );
    st.push_log(format!(
        "[SPECIALIST] Hired The Accountant (Elena Vance) ({})",
        fmt_money(COST_HIRE_ACCOUNTANT as u64)
    ));
    for name in &cleared {
        st.push_log(format!("[VAULT] Manager {name} returned from Laundering to Idle (Elena now runs laundering)"));
    }
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, "Hired Elena Vance (The Accountant)! $75K+/day auto-laundering + +50% Front Business synergy active.")
}

pub(crate) fn hire_lawyer(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.specialists.lawyer_hired {
        drop(st);
        return crate::cs_notify(g, "Saul 'Slick' Mercer (The Lawyer) is already on permanent retainer.");
    }
    if !st.specialists.lawyer_unlocked && !st.heist.prison_break_done {
        drop(st);
        return crate::cs_notify(g, "No contact available yet.");
    }
    if let Err(msg) = empire::spend(g, &mut st, COST_HIRE_LAWYER) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.specialists.lawyer_unlocked = true;
    st.specialists.lawyer_hired = true;
    push_inbox(
        &mut st,
        "Saul 'Slick' Mercer (Lawyer)",
        2,
        "You're officially represented, boss. Any soldier booked by Leonida PD gets auto-bailed at 50% off, and if you ever get busted I'll claw back 60% of whatever they seize.",
        MsgAction::None,
    );
    st.push_log(format!(
        "[SPECIALIST] Hired The Lawyer (Saul 'Slick' Mercer) ({})",
        fmt_money(COST_HIRE_LAWYER as u64)
    ));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, "Hired Saul 'Slick' Mercer (The Lawyer)! Auto-bail (50% off) & -60% busted cash losses active.")
}

// -------------------------------------------------------------------------------------------------
// v0.6.7: Always-On Dirty Money Economy, Net-Cut Laundering & Crew Cut Settlement
// -------------------------------------------------------------------------------------------------

/// Result of a single net-cut laundering pass across Manual Vault, Manager, Accountant, or Fronts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LaunderOutcome {
    /// Total dirty cash removed from `st.dirty_cash`.
    pub(crate) gross_dirty: u64,
    /// Laundering fee taken by street launderer / manager / accountant / front shells.
    pub(crate) fee: u64,
    /// Owed crew cuts settled automatically from the laundered batch.
    pub(crate) paid_crew: u64,
    /// Clean cash delivered to the boss's Clean Vault (`st.safe`), guaranteed `<= boss_net_cap`.
    pub(crate) boss_clean: u64,
}

/// Pure net-cut laundering calculation used by EVERY laundering channel in Crime Syndicate:
/// - Clears accumulated `owed_crew` FIRST from the net laundered amount, so `boss_net_cap` is
///   strictly the boss's net clean take (never starved by crew cuts!).
/// - Example: with `$2,000` owed to crew, `$10,000` daily boss cap, and `15%` cut, the gross dirty
///   laundered is `$14,118` -> `$2,118` fee, `$2,000` settles crew cuts, **`$10,000` lands clean in
///   the boss's Clean Vault**!
pub(crate) fn launder_with_crew_settlement(
    dirty: &mut u64,
    owed_crew: &mut u64,
    boss_net_cap: u64,
    cut_pct: u8,
) -> LaunderOutcome {
    let keep_pct = (100u64).saturating_sub((cut_pct as u64).min(95)).max(5);
    let target_net = (*owed_crew).saturating_add(boss_net_cap);
    if *dirty == 0 || target_net == 0 {
        return LaunderOutcome::default();
    }
    // Ceiling division so boss_clean hits boss_net_cap cleanly when enough dirty cash is present.
    let mut gross = (*dirty).min(
        target_net
            .saturating_mul(100)
            .saturating_add(keep_pct - 1)
            / keep_pct,
    );
    let mut fee = (gross.saturating_mul(cut_pct as u64)) / 100;
    let mut net_clean = gross.saturating_sub(fee);
    // Guard against 1-dollar ceiling overshoot past target_net.
    if net_clean > target_net && gross > 1 {
        let g_alt = gross - 1;
        let f_alt = (g_alt.saturating_mul(cut_pct as u64)) / 100;
        let n_alt = g_alt.saturating_sub(f_alt);
        if n_alt >= target_net {
            gross = g_alt;
            fee = f_alt;
            net_clean = n_alt;
        } else {
            // Keep exact cap on boss_clean; extra $1 folds into laundering fee.
            let extra = net_clean - target_net;
            fee = fee.saturating_add(extra);
            net_clean = target_net;
        }
    }
    let paid_crew = net_clean.min(*owed_crew);
    let boss_clean = net_clean.saturating_sub(paid_crew);
    *dirty = (*dirty).saturating_sub(gross);
    *owed_crew = (*owed_crew).saturating_sub(paid_crew);
    LaunderOutcome {
        gross_dirty: gross,
        fee,
        paid_crew,
        boss_clean,
    }
}

/// Resets the daily `$10,000` manual/manager vault allowance whenever a new in-game day begins,
/// and returns remaining boss net allowance for today.
pub(crate) fn vault_daily_remaining(st: &mut ModState) -> u64 {
    let day = st.clock.minutes / GAME_DAY_MIN;
    if st.vault_launder_day != day {
        st.vault_launder_day = day;
        st.vault_launder_used = 0;
    }
    VAULT_DAILY_BOSS_CAP.saturating_sub(st.vault_launder_used)
}

/// Read-only remaining daily manual/manager vault allowance (for UI / JSON snapshots).
pub(crate) fn vault_daily_remaining_ro(st: &ModState) -> u64 {
    let day = st.clock.minutes / GAME_DAY_MIN;
    if st.vault_launder_day != day {
        VAULT_DAILY_BOSS_CAP
    } else {
        VAULT_DAILY_BOSS_CAP.saturating_sub(st.vault_launder_used)
    }
}

/// v0.6.8: Pending decision for a soldier fallen on a Big Heist (Boss chooses Keep It vs Send to Family).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FallenCutChoice {
    pub(crate) soldier_name: String,
    pub(crate) amount: u64,
}

/// v0.6.8: Former soldier or manager who left over missed payroll (preserved in Skilled Associates for rehiring!).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormerAssociate {
    pub(crate) codename: String,
    pub(crate) is_manager: bool,
    pub(crate) elite: bool,
    pub(crate) combat: u8,
    pub(crate) stealth: u8,
    pub(crate) driving: u8,
    pub(crate) cut_pct: u8,
    pub(crate) model_hash: u64,
    pub(crate) missions_done: u16,
    pub(crate) elite_ops: u8,
    pub(crate) rehire_cost: u32,
}

/// Encodes v0.6.8 weekly payroll, family owed, fallen choices, laundered-today & skilled associates into `STORE_PAYROLL`.
pub(crate) fn encode_payroll(st: &ModState) -> String {
    let mut fallen_parts = Vec::with_capacity(st.pending_fallen_choices.len());
    for f in &st.pending_fallen_choices {
        let nm = crate::sanitize_field(&f.soldier_name).replace('|', "/").replace(';', "/").replace('~', "-");
        fallen_parts.push(format!("{nm}~{}", f.amount));
    }
    let mut assoc_parts = Vec::with_capacity(st.skilled_associates.len());
    for a in &st.skilled_associates {
        let nm = crate::sanitize_field(&a.codename).replace('|', "/").replace(';', "/").replace('~', "-");
        assoc_parts.push(format!(
            "{nm}~{}~{}~{}~{}~{}~{}~{:x}~{}~{}~{}",
            a.is_manager as u8,
            a.elite as u8,
            a.combat,
            a.stealth,
            a.driving,
            a.cut_pct,
            a.model_hash,
            a.missions_done,
            a.elite_ops,
            a.rehire_cost
        ));
    }
    format!(
        "p1|{}|{}|{}|{}|{}|{}|{}",
        st.last_payroll_min,
        st.missed_payroll_weeks,
        st.family_owed,
        st.laundered_today_day,
        st.laundered_today_total,
        fallen_parts.join(";"),
        assoc_parts.join(";"),
    )
}

pub(crate) fn decode_payroll(raw: &str, st: &mut ModState) {
    let parts: Vec<&str> = raw.trim().split('|').collect();
    if parts.first().copied() != Some("p1") || parts.len() < 6 {
        return;
    }
    st.last_payroll_min = parts[1].parse().unwrap_or(0);
    st.missed_payroll_weeks = parts[2].parse().unwrap_or(0);
    st.family_owed = parts[3].parse().unwrap_or(0);
    st.laundered_today_day = parts[4].parse().unwrap_or(0);
    st.laundered_today_total = parts[5].parse().unwrap_or(0);
    st.pending_fallen_choices.clear();
    if let Some(fraw) = parts.get(6) {
        for entry in fraw.split(';').filter(|s| !s.is_empty()).take(12) {
            if let Some((nm, amt)) = entry.split_once('~') {
                if let Ok(a) = amt.parse::<u64>() {
                    if a > 0 {
                        st.pending_fallen_choices.push(FallenCutChoice {
                            soldier_name: String::from(nm),
                            amount: a,
                        });
                    }
                }
            }
        }
    }
    st.skilled_associates.clear();
    if let Some(araw) = parts.get(7) {
        for entry in araw.split(';').filter(|s| !s.is_empty()).take(MAX_SKILLED_ASSOCIATES) {
            let f: Vec<&str> = entry.split('~').collect();
            if f.len() < 11 {
                continue;
            }
            st.skilled_associates.push(FormerAssociate {
                codename: String::from(f[0]),
                is_manager: f[1].parse::<u8>().unwrap_or(0) != 0,
                elite: f[2].parse::<u8>().unwrap_or(0) != 0,
                combat: f[3].parse().unwrap_or(5),
                stealth: f[4].parse().unwrap_or(5),
                driving: f[5].parse().unwrap_or(5),
                cut_pct: f[6].parse().unwrap_or(12),
                model_hash: u64::from_str_radix(f[7], 16).unwrap_or(0),
                missions_done: f[8].parse().unwrap_or(0),
                elite_ops: f[9].parse().unwrap_or(0),
                rehire_cost: f[10].parse().unwrap_or(2_500),
            });
        }
    }
}

/// Records `boss_clean` against today's total laundered display (for the Unified Money Panel).
pub(crate) fn record_laundered_today(st: &mut ModState, boss_clean: u64) {
    let day = st.clock.minutes / GAME_DAY_MIN;
    if st.laundered_today_day != day {
        st.laundered_today_day = day;
        st.laundered_today_total = 0;
    }
    st.laundered_today_total = st.laundered_today_total.saturating_add(boss_clean);
}

pub(crate) fn laundered_today_ro(st: &ModState) -> u64 {
    let day = st.clock.minutes / GAME_DAY_MIN;
    if st.laundered_today_day != day { 0 } else { st.laundered_today_total }
}

/// Combined daily boss-net laundering limit across Vault/Accountant + all owned Front Businesses & Vice Tower HQ.
pub(crate) fn total_daily_launder_limit(st: &ModState) -> u64 {
    let base = if st.specialists.accountant_hired {
        accountant_daily_boss_cap(st.upgrades.fronts)
    } else {
        VAULT_DAILY_BOSS_CAP
    };
    let fronts_daily = st
        .properties
        .effective_launder_batch(st.specialists.accountant_hired)
        .saturating_mul(8);
    base.saturating_add(fronts_daily)
}

/// Safe cushion kept in Clean Vault when auto-paying `family_owed` so the boss is NEVER left at $0:
/// `clean >= owed + max($25,000, owed * 50%)`.
pub(crate) fn family_owed_cushion(owed: u64) -> u64 {
    (owed / 2).max(25_000)
}

/// Pure auto-pay step for `st.family_owed` (fallen heist crew family payouts waiting on Clean Vault).
/// Returns `Some(paid_amount)` when Clean Vault comfortably exceeds `owed + cushion`.
pub(crate) fn step_family_owed_autopay(st: &mut ModState) -> Option<u64> {
    let owed = st.family_owed;
    if owed == 0 {
        return None;
    }
    let need = owed.saturating_add(family_owed_cushion(owed));
    if st.safe < need {
        return None;
    }
    st.safe = st.safe.saturating_sub(owed);
    st.family_owed = 0;
    Some(owed)
}

/// Boss decision for a fallen Big Heist soldier's unpaid second half (`Keep it` vs `Send to Family` in clean money).
pub(crate) fn action_decide_fallen_cut(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    idx: usize,
    send_to_family: bool,
) -> Result<()> {
    let mut st = state.borrow_mut();
    if idx >= st.pending_fallen_choices.len() {
        return Ok(());
    }
    let choice = st.pending_fallen_choices.remove(idx);
    let msg = if send_to_family {
        st.family_owed = st.family_owed.saturating_add(choice.amount);
        st.morale = st.morale.saturating_add(5).min(100);
        st.alignment = (st.alignment + 4).clamp(-100, 100);
        let auto_paid = step_family_owed_autopay(&mut st);
        if let Some(paid) = auto_paid {
            st.push_log(format!(
                "[FAMILY] Sent {} clean to {}'s family right away (+5 morale)",
                fmt_money(paid),
                choice.soldier_name
            ));
            format!(
                "Sent {} clean to {}'s family (+5 morale). The crew respects that.",
                fmt_money(paid),
                choice.soldier_name
            )
        } else {
            st.push_log(format!(
                "[FAMILY] Queued {} clean for {}'s family in Owed (auto-pays once Clean Vault has a safe cushion)",
                fmt_money(choice.amount),
                choice.soldier_name
            ));
            format!(
                "Queued {} clean for {}'s family in Owed (+5 morale; auto-pays once Clean Vault has a safe cushion).",
                fmt_money(choice.amount),
                choice.soldier_name
            )
        }
    } else {
        st.morale = st.morale.saturating_sub(2).max(10);
        st.alignment = (st.alignment - 3).clamp(-100, 100);
        st.push_log(format!(
            "[HEIST] Kept {}'s unpaid second half ({}) (-2 morale)",
            choice.soldier_name,
            fmt_money(choice.amount)
        ));
        format!(
            "Kept {}'s unpaid second half ({}) (-2 morale).",
            choice.soldier_name,
            fmt_money(choice.amount)
        )
    };
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, &msg)
}

/// v0.7.0: remaining Emergency Instant Launder boss-clean allowance for the current in-game day
/// (hard-capped at `EMERGENCY_LAUNDER_MAX_CLEAN` = `$50,000` clean per in-game day!).
pub(crate) fn emergency_launder_remaining(st: &ModState) -> u64 {
    let day = st.clock.minutes / GAME_DAY_MIN;
    if st.emergency_launder_day != day {
        EMERGENCY_LAUNDER_MAX_CLEAN
    } else {
        EMERGENCY_LAUNDER_MAX_CLEAN.saturating_sub(st.emergency_launder_used)
    }
}

pub(crate) fn encode_emergency_launder(day: u64, used: u64) -> String {
    format!("{day}:{used}")
}

pub(crate) fn decode_emergency_launder(raw: &str) -> (u64, u64) {
    let mut parts = raw.trim().split(':');
    let day = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let used = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    (day, used.min(EMERGENCY_LAUNDER_MAX_CLEAN))
}

/// Pure step for Emergency Instant Launder — strictly enforces the `$50,000/day` hard cap so
/// players cannot spam unlimited instant washes!
pub(crate) fn step_emergency_launder_pure(st: &mut ModState) -> core::result::Result<LaunderOutcome, &'static str> {
    if st.dirty_cash == 0 {
        return Err("No Dirty Cash in the Vault for Emergency Wash.");
    }
    let day = st.clock.minutes / GAME_DAY_MIN;
    if st.emergency_launder_day != day {
        st.emergency_launder_day = day;
        st.emergency_launder_used = 0;
    }
    let rem = EMERGENCY_LAUNDER_MAX_CLEAN.saturating_sub(st.emergency_launder_used);
    if rem == 0 {
        return Err("Emergency Wash daily limit reached ($50,000/day). Resets next in-game day.");
    }
    let out = {
        let s = &mut *st;
        launder_with_crew_settlement(
            &mut s.dirty_cash,
            &mut s.owed_crew_cuts,
            rem,
            EMERGENCY_LAUNDER_CUT_PCT,
        )
    };
    if out.gross_dirty == 0 {
        return Err("Not enough Dirty Cash to complete an Emergency Wash.");
    }
    st.emergency_launder_used = st
        .emergency_launder_used
        .saturating_add(out.boss_clean)
        .min(EMERGENCY_LAUNDER_MAX_CLEAN);
    st.safe = st.safe.saturating_add(out.boss_clean);
    st.properties.total_laundered = st.properties.total_laundered.saturating_add(out.gross_dirty);
    finalize_launder_ledger(st, out.boss_clean, false);
    Ok(out)
}

/// Emergency Instant Launder at a steep 22% fee (strictly capped at `$50K` clean per in-game day
/// so you can cover urgent weekly payroll without bypassing the daily laundering economy!).
pub(crate) fn action_emergency_launder(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    let out = match step_emergency_launder_pure(&mut st) {
        Ok(o) => o,
        Err(msg) => {
            drop(st);
            return crate::cs_notify(g, msg);
        }
    };
    let left_dirty = st.dirty_cash;
    let left_cap = emergency_launder_remaining(&st);
    st.push_log(format!(
        "[EMERGENCY WASH] {} dirty -> {} Clean Vault ({}% fee {}, {} left today)",
        fmt_money(out.gross_dirty),
        fmt_money(out.boss_clean),
        EMERGENCY_LAUNDER_CUT_PCT,
        fmt_money(out.fee),
        fmt_money(left_cap)
    ));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        &format!(
            "Emergency Wash ({}% fee): {} -> {} Clean Vault ({} daily limit left, {} dirty left).",
            EMERGENCY_LAUNDER_CUT_PCT,
            fmt_money(out.gross_dirty),
            fmt_money(out.boss_clean),
            fmt_money(left_cap),
            fmt_money(left_dirty)
        ),
    )
}

/// Computes the combined weekly clean payroll `(total_clean, soldiers_n, managers_n, specialists_n)`.
/// Kept deliberately small early so payroll never exceeds ~1/3–1/2 of daily launder capacity!
pub(crate) fn weekly_payroll_amount(st: &ModState) -> (u64, usize, usize, usize) {
    let s_n = st.soldiers.len();
    let m_n = st.managers.len();
    let sp = &st.specialists;
    let sp_n = (sp.hacker_hired as usize)
        + (sp.soviet_hired as usize)
        + (sp.dirty_cop_hired as usize)
        + (sp.accountant_hired as usize)
        + (sp.lawyer_hired as usize);
    let total = (s_n as u64) * WEEKLY_SOLDIER_SALARY
        + (m_n as u64) * WEEKLY_MANAGER_SALARY
        + (sp_n as u64) * WEEKLY_SPECIALIST_SALARY;
    (total, s_n, m_n, sp_n)
}

/// Advances `last_payroll_min` across sleep/time-skip jumps so sleeping never unfairly punishes payroll!
pub(crate) fn absorb_clock_skip_for_payroll(st: &mut ModState, skipped_min: u64) {
    if st.last_payroll_min > 0 {
        st.last_payroll_min = st.last_payroll_min.saturating_add(skipped_min);
    }
    if st.owed_crew_since_min > 0 {
        st.owed_crew_since_min = st.owed_crew_since_min.saturating_add(skipped_min);
    }
}

/// Pure result of a weekly payroll tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WeeklyPayrollEvent {
    Paid { total: u64, soldiers: usize, managers: usize, specialists: usize },
    MissedWarning { total: u64, weeks: u32 },
    MissedLoyaltyDrop { total: u64, weeks: u32, morale_drop: u8 },
    MissedLeft { total: u64, weeks: u32, who: String },
}

/// Pure weekly combined payroll tick (sleep/skip safe: advances at most 1 week per step, never stacks
/// multiple missed weeks from a single clock jump!).
pub(crate) fn step_weekly_payroll(st: &mut ModState, now_min: u64) -> Option<WeeklyPayrollEvent> {
    let (total, s_n, m_n, sp_n) = weekly_payroll_amount(st);
    if total == 0 {
        st.last_payroll_min = now_min;
        st.missed_payroll_weeks = 0;
        return None;
    }
    if st.last_payroll_min == 0 {
        st.last_payroll_min = now_min;
        return None;
    }
    if now_min.saturating_sub(st.last_payroll_min) < WEEKLY_PAYROLL_MIN {
        return None;
    }
    // Sleep / big time-skip guard: snap `last_payroll_min = now_min` so a single skip only counts 1 week!
    st.last_payroll_min = now_min;

    if st.safe >= total {
        st.safe = st.safe.saturating_sub(total);
        st.missed_payroll_weeks = 0;
        return Some(WeeklyPayrollEvent::Paid {
            total,
            soldiers: s_n,
            managers: m_n,
            specialists: sp_n,
        });
    }

    // Missed weekly payroll -> escalating consequences: Warning (wk 1) -> Loyalty/Morale drop (wk 2) -> Leave to Skilled Associates (wk 3+).
    st.missed_payroll_weeks = st.missed_payroll_weeks.saturating_add(1);
    let weeks = st.missed_payroll_weeks;
    if weeks == 1 {
        return Some(WeeklyPayrollEvent::MissedWarning { total, weeks });
    }
    if weeks == 2 {
        let before = st.morale;
        st.morale = st.morale.saturating_sub(8).max(10);
        return Some(WeeklyPayrollEvent::MissedLoyaltyDrop {
            total,
            weeks,
            morale_drop: before.saturating_sub(st.morale),
        });
    }

    // Week 3+: an idle soldier or manager leaves AND is saved in `skilled_associates` so they can be rehired!
    let before = st.morale;
    st.morale = st.morale.saturating_sub(6).max(10);
    let _ = before;
    if let Some(pos) = st
        .soldiers
        .iter()
        .position(|s| matches!(s.status, crate::SoldierStatus::Available))
    {
        let s = st.soldiers.remove(pos);
        let who = format!("Soldier {}", s.codename);
        if st.skilled_associates.len() < MAX_SKILLED_ASSOCIATES {
            st.skilled_associates.push(FormerAssociate {
                codename: s.codename,
                is_manager: false,
                elite: s.elite,
                combat: s.combat,
                stealth: s.stealth,
                driving: s.driving,
                cut_pct: s.cut_pct,
                model_hash: s.model_hash,
                missions_done: s.missions_done,
                elite_ops: s.elite_ops,
                rehire_cost: if s.elite { 5_000 } else { 2_500 },
            });
        }
        return Some(WeeklyPayrollEvent::MissedLeft { total, weeks, who });
    }
    if let Some(pos) = st
        .managers
        .iter()
        .position(|m| m.order == crate::ManagerOrder::Idle)
    {
        let m = st.managers.remove(pos);
        let who = format!("Manager {}", m.codename);
        if st.skilled_associates.len() < MAX_SKILLED_ASSOCIATES {
            st.skilled_associates.push(FormerAssociate {
                codename: m.codename,
                is_manager: true,
                elite: true,
                combat: 7,
                stealth: 7,
                driving: 7,
                cut_pct: m.cut_pct,
                model_hash: 0,
                missions_done: m.ops_managed,
                elite_ops: 0,
                rehire_cost: 6_000,
            });
        }
        return Some(WeeklyPayrollEvent::MissedLeft { total, weeks, who });
    }
    Some(WeeklyPayrollEvent::MissedLoyaltyDrop { total, weeks, morale_drop: 6 })
}

/// Rehires a former soldier or manager from `st.skilled_associates` (paid from Clean/Dirty/Wallet).
pub(crate) fn action_rehire_associate(g: &Game<'_>, state: &RefCell<ModState>, idx: usize) -> Result<()> {
    let mut st = state.borrow_mut();
    let Some(assoc) = st.skilled_associates.get(idx).cloned() else {
        return Ok(());
    };
    if let Err(msg) = empire::spend(g, &mut st, assoc.rehire_cost) {
        drop(st);
        return crate::cs_notify(g, &format!("Cannot rehire {}: {msg}", assoc.codename));
    }
    let assoc = st.skilled_associates.remove(idx);
    let id = st.next_id;
    st.next_id = st.next_id.saturating_add(1);
    let label = if assoc.is_manager {
        st.managers.push(crate::OperationsManager {
            id,
            codename: assoc.codename.clone(),
            cut_pct: assoc.cut_pct,
            order: crate::ManagerOrder::Idle,
            ready_at_min: 0,
            ops_managed: assoc.missions_done,
            squad: None,
            standing_order: crate::StandingOrder::CleanInAndOut,
        });
        format!("Manager {}", assoc.codename)
    } else {
        st.soldiers.push(crate::Soldier {
            id,
            codename: assoc.codename.clone(),
            elite: assoc.elite,
            combat: assoc.combat,
            stealth: assoc.stealth,
            driving: assoc.driving,
            cut_pct: assoc.cut_pct,
            model_hash: assoc.model_hash,
            look: Vec::new(),
            missions_done: assoc.missions_done,
            status: crate::SoldierStatus::Available,
            elite_ops: assoc.elite_ops,
            pending_heist_cut: 0,
        });
        format!("Soldier {}", assoc.codename)
    };
    st.push_log(format!("[REHIRE] {label} rejoined the Syndicate ({})", fmt_money(assoc.rehire_cost as u64)));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, &format!("{label} is back on the roster ({}).", fmt_money(assoc.rehire_cost as u64)))
}

/// Records `boss_clean` against today's `$10,000` early manual/manager vault allowance, updates
/// `laundered_today_total`, and resets unpaid crew timers if `st.owed_crew_cuts` just reached `0`.
pub(crate) fn finalize_launder_ledger(st: &mut ModState, boss_clean: u64, count_toward_vault_cap: bool) {
    record_laundered_today(st, boss_clean);
    if count_toward_vault_cap {
        let day = st.clock.minutes / GAME_DAY_MIN;
        if st.vault_launder_day != day {
            st.vault_launder_day = day;
            st.vault_launder_used = 0;
        }
        st.vault_launder_used = st.vault_launder_used.saturating_add(boss_clean).min(VAULT_DAILY_BOSS_CAP);
    }
    if st.owed_crew_cuts == 0 && st.owed_crew_since_min != 0 {
        st.owed_crew_since_min = 0;
        st.owed_last_warn_day = 0;
        st.morale = st.morale.saturating_add(2).min(100);
    }
}

/// Accountant daily boss-net laundering cap (`$75K/day` base + `+$15K/day` per Fronts upgrade tier).
pub(crate) fn accountant_daily_boss_cap(fronts_tier: u8) -> u64 {
    ACCOUNTANT_DAILY_BOSS_BASE + (fronts_tier.min(3) as u64) * ACCOUNTANT_DAILY_FRONTS_BONUS
}

/// Accountant per-3-hour-cycle boss-net laundering cap (`daily / 8`).
pub(crate) fn accountant_3h_boss_cap(fronts_tier: u8) -> u64 {
    accountant_daily_boss_cap(fronts_tier) / 8
}

/// Passive clean Front shell-company income generated by Elena Vance every 12 game hours.
pub(crate) fn accountant_passive_income(fronts_tier: u8) -> u64 {
    25_000 + (fronts_tier.min(3) as u64) * 20_000
}

/// Effective bail cost applying Family Fund (-50%) and The Lawyer (-50%, stacking, floor $500).
/// Max-security Prison Break captives (`base_bail == 0`) remain `0` (cannot be bailed by cash).
pub(crate) fn effective_bail_cost(base_bail: u32, fund_on: bool, lawyer_hired: bool) -> u32 {
    if base_bail == 0 {
        return 0;
    }
    let mut cost = crate::favours::bail_with_fund(base_bail, fund_on);
    if lawyer_hired {
        cost = ((cost as u64 * (100 - LAWYER_BAIL_DISCOUNT_PCT) as u64) / 100).max(500) as u32;
    }
    cost
}

/// Pure refund amount clawed back by The Lawyer when the player loses cash on being busted (60%).
pub(crate) fn compute_busted_refund(cash_before: u32, cash_after: u32, lawyer_hired: bool) -> u32 {
    if !lawyer_hired || cash_before <= cash_after {
        return 0;
    }
    let lost = (cash_before - cash_after) as u64;
    ((lost * LAWYER_BUSTED_REFUND_PCT as u64) / 100) as u32
}

/// Manual Gang Vault laundering action (always capped at `$10,000` boss net per in-game day;
/// clears `owed_crew_cuts` first and deposits clean cash strictly into the **Clean Vault `st.safe`**!).
pub(crate) fn action_launder_dirty_cash(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    action_launder_up_to(g, state, None)
}

/// v1.0.0-beta.36 WashApp: manual wash of at most `limit` dirty cash (None = as much as today's
/// allowance takes), same fee and crew-cut settlement as the full wash.
pub(crate) fn action_launder_up_to(g: &Game<'_>, state: &RefCell<ModState>, limit: Option<u64>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.dirty_cash == 0 {
        drop(st);
        return crate::cs_notify(g, "No Dirty Cash in the Vault to launder right now.");
    }
    let rem_cap = vault_daily_remaining(&mut st);
    let rem_cap = limit.map_or(rem_cap, |l| rem_cap.min(l.max(1)));
    if rem_cap == 0 && st.owed_crew_cuts == 0 {
        drop(st);
        return crate::cs_notify(
            g,
            &format!(
                "Daily manual Vault limit reached ({}/day). Wait for tomorrow, unlock The Accountant, or buy Front Businesses!",
                fmt_money(VAULT_DAILY_BOSS_CAP)
            ),
        );
    }
    let cut_pct = st.specialists.apply_treasury_fee_cut(
        st.properties
            .effective_launder_cut_pct(st.specialists.accountant_hired),
    );
    let out = {
        let s = &mut *st;
        launder_with_crew_settlement(&mut s.dirty_cash, &mut s.owed_crew_cuts, rem_cap, cut_pct)
    };
    if out.gross_dirty == 0 {
        drop(st);
        return Ok(());
    }
    st.safe = st.safe.saturating_add(out.boss_clean);
    st.properties.total_laundered = st.properties.total_laundered.saturating_add(out.gross_dirty);
    finalize_launder_ledger(&mut st, out.boss_clean, true);
    let left_dirty = st.dirty_cash;
    let left_today = vault_daily_remaining_ro(&st);
    let crew_note = if out.paid_crew > 0 {
        format!(", settled {} crew cuts", fmt_money(out.paid_crew))
    } else {
        String::new()
    };
    st.push_log(format!(
        "[VAULT] Manual wash {} dirty -> {} Clean Vault{crew_note} ({cut_pct}% cut {}, {}/day left)",
        fmt_money(out.gross_dirty),
        fmt_money(out.boss_clean),
        fmt_money(out.fee),
        fmt_money(left_today)
    ));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(
        g,
        &format!(
            "Laundered {} -> {} to Clean Vault{crew_note} ({cut_pct}% cut; {} daily allowance left, {} dirty left).",
            fmt_money(out.gross_dirty),
            fmt_money(out.boss_clean),
            fmt_money(left_today),
            fmt_money(left_dirty)
        ),
    )
}

/// Pure tick step for The Accountant's scheduled 3-hour auto-laundering & 12-hour passive Front income.
/// Returns `(outcome, cut_pct, passive_added)` — testable on host without a live Game!
pub(crate) fn step_accountant_schedule(st: &mut ModState, now_min: u64) -> (LaunderOutcome, u8, u64) {
    let base_cut = st.properties.effective_launder_cut_pct(true);
    let cut_pct = st.specialists.apply_treasury_fee_cut(base_cut);
    if !st.specialists.accountant_hired {
        return (LaunderOutcome::default(), cut_pct, 0);
    }
    let mut outcome = LaunderOutcome::default();
    let mut passive_added = 0u64;

    if st.specialists.last_launder_min == 0 {
        st.specialists.last_launder_min = now_min;
    }
    if st.specialists.last_passive_min == 0 {
        st.specialists.last_passive_min = now_min;
    }

    if st.dirty_cash > 0 && now_min.saturating_sub(st.specialists.last_launder_min) >= ACCOUNTANT_LAUNDER_INTERVAL_MIN {
        let cycles = ((now_min - st.specialists.last_launder_min) / ACCOUNTANT_LAUNDER_INTERVAL_MIN).min(8);
        st.specialists.last_launder_min = st
            .specialists
            .last_launder_min
            .saturating_add(cycles * ACCOUNTANT_LAUNDER_INTERVAL_MIN);
        let cap = accountant_3h_boss_cap(st.upgrades.fronts).saturating_mul(cycles);
        outcome = launder_with_crew_settlement(&mut st.dirty_cash, &mut st.owed_crew_cuts, cap, cut_pct);
        if outcome.gross_dirty > 0 {
            st.safe = st.safe.saturating_add(outcome.boss_clean);
            st.properties.total_laundered = st.properties.total_laundered.saturating_add(outcome.gross_dirty);
            finalize_launder_ledger(st, outcome.boss_clean, false);
        }
    }
    if now_min.saturating_sub(st.specialists.last_passive_min) >= ACCOUNTANT_PASSIVE_INTERVAL_MIN {
        let inc = accountant_passive_income(st.upgrades.fronts);
        st.safe = st.safe.saturating_add(inc);
        st.total_earned = st.total_earned.saturating_add(inc);
        st.specialists.last_passive_min = now_min;
        passive_added = inc;
    }
    (outcome, cut_pct, passive_added)
}

/// Pure daily watchdog for unpaid crew cuts (`st.owed_crew_cuts > 0`):
/// - At `>= 3` unpaid in-game days: drops morale `-5` / day and warns the boss to launder cash.
/// - At `>= 5` unpaid in-game days (and every 2 unpaid days thereafter): 1 idle soldier (or idle
///   manager if no idle soldiers) walks out over unpaid cuts!
/// Returns `Some((days_unpaid, morale_drop, walked_out_name))` when a daily penalty fires.
pub(crate) fn step_unpaid_crew_cuts(st: &mut ModState, now_min: u64) -> Option<(u32, u8, Option<String>)> {
    if st.owed_crew_cuts == 0 {
        st.owed_crew_since_min = 0;
        st.owed_last_warn_day = 0;
        return None;
    }
    if st.owed_crew_since_min == 0 {
        st.owed_crew_since_min = now_min;
        return None;
    }
    let days_unpaid = (now_min.saturating_sub(st.owed_crew_since_min) / GAME_DAY_MIN) as u32;
    if days_unpaid < UNPAID_CREW_WARN_DAYS || days_unpaid <= st.owed_last_warn_day {
        return None;
    }
    st.owed_last_warn_day = days_unpaid;
    let before_m = st.morale;
    st.morale = st.morale.saturating_sub(5).max(10);
    let drop = before_m.saturating_sub(st.morale);

    let mut walked: Option<String> = None;
    if days_unpaid >= UNPAID_CREW_WALKOUT_DAYS && (days_unpaid - UNPAID_CREW_WALKOUT_DAYS) % 2 == 0 {
        if let Some(pos) = st
            .soldiers
            .iter()
            .position(|s| matches!(s.status, crate::SoldierStatus::Available))
        {
            let s = st.soldiers.remove(pos);
            walked = Some(format!("Soldier {}", s.codename));
        } else if let Some(pos) = st
            .managers
            .iter()
            .position(|m| m.order == crate::ManagerOrder::Idle)
        {
            let m = st.managers.remove(pos);
            walked = Some(format!("Manager {}", m.codename));
        }
    }
    Some((days_unpaid, drop, walked))
}

/// Pure tick step for The Lawyer's automatic soldier bailout (pays from Clean Safe -> Dirty Cash).
/// Skips max-security Prison Break captives (`bail_cost == 0` or `id == prison_break_captive_id`).
/// Returns list of `(soldier_name, paid_cost)` auto-bailed.
pub(crate) fn step_lawyer_auto_bail_pure(st: &mut ModState) -> Vec<(String, u32)> {
    if !st.specialists.lawyer_hired {
        return Vec::new();
    }
    let captive_id = st.heist.prison_break_captive_id;
    let fund_on = st.fund_on;
    let mut freed = Vec::new();
    for s in &mut st.soldiers {
        let crate::SoldierStatus::Imprisoned { bail_cost } = s.status else { continue };
        if bail_cost == 0 || Some(s.id) == captive_id {
            continue;
        }
        let cost = effective_bail_cost(bail_cost, fund_on, true);
        let avail_funds = st.safe.saturating_add(st.dirty_cash);
        if avail_funds < cost as u64 {
            continue;
        }
        let from_dirty = st.dirty_cash.min(cost as u64);
        let from_safe = (cost as u64).saturating_sub(from_dirty);
        st.dirty_cash = st.dirty_cash.saturating_sub(from_dirty);
        st.safe = st.safe.saturating_sub(from_safe);
        s.status = crate::SoldierStatus::Available;
        // v0.6.8: If this soldier was jailed on a Big Heist, pay their held second half in Dirty Cash now!
        if s.pending_heist_cut > 0 {
            let pay = st.dirty_cash.min(s.pending_heist_cut);
            st.dirty_cash = st.dirty_cash.saturating_sub(pay);
            s.pending_heist_cut = 0;
        }
        freed.push((s.codename.clone(), cost));
    }
    freed
}

// -------------------------------------------------------------------------------------------------
// Police Line-of-Sight Check, Clear Wanted Call & Passive Misinformation
// -------------------------------------------------------------------------------------------------

/// Pure helper deciding if a Clear Wanted request is permitted.
pub(crate) fn can_clear_wanted(
    dirty_cop_hired: bool,
    wanted: u32,
    cop_has_los: bool,
    now_ms: u64,
    last_clear_ms: u64,
) -> core::result::Result<(), &'static str> {
    if !dirty_cop_hired {
        return Err("Put the Dirty Cop (Sgt. Kovacs) on payroll first.");
    }
    if wanted == 0 {
        return Err("You don't have a wanted level right now.");
    }
    if cop_has_los {
        return Err("Sgt. Kovacs: Cops have eyes on you! Break direct line of sight first, then call back.");
    }
    if last_clear_ms > 0 && now_ms.saturating_sub(last_clear_ms) < CLEAR_WANTED_COOLDOWN_MS {
        return Err("Sgt. Kovacs is still cooling off the dispatch channel — wait a moment.");
    }
    Ok(())
}

/// Checks if ANY living cop/SWAT/army ped OR pursuing police helicopter within `POLICE_LOS_RADIUS_M`
/// (240 m) has unobstructed `Hits::MAP | Hits::OBJECTS` line of sight to the player.
///
/// v0.8.0: Excludes `Hits::VEHICLES` so a police helicopter's own fuselage/windshield NEVER falsely
/// blocks its sightline down to the player, AND checks nearby police helicopters directly!
pub(crate) fn has_police_los(g: &Game<'_>, me: &Ped<'_>, me_pos: Vec3) -> bool {
    let cop_grp = joaat("COP");
    let army_grp = joaat("ARMY");
    let me_h = me.handle().ok();
    let me_eye = me_pos + Vec3::new(0.0, 0.0, 1.35);
    // Exclude Hits::VEHICLES so police choppers / cruisers never self-occlude their own sightline!
    let hits = Hits::MAP | Hits::OBJECTS;
    for p in g.peds_near(me_pos, POLICE_LOS_RADIUS_M) {
        if !is_ped_living(&p) || p.handle().ok() == me_h {
            continue;
        }
        let is_cop = natives::group_of(g, &p).is_some_and(|grp| grp == cop_grp || grp == army_grp);
        if !is_cop {
            continue;
        }
        let Ok(cp) = p.position() else { continue };
        let d = cp.distance(me_pos);
        if d <= 18.0 {
            return true;
        }
        let cop_eye = cp + Vec3::new(0.0, 0.0, 1.45);
        // If raycast returns None (no terrain/building/object between cop and player), cop sees us!
        let blocked = g.raycast(cop_eye, me_eye, hits, Some(&p.entity())).ok().flatten().is_some();
        if !blocked {
            return true;
        }
    }
    // Also check airborne/nearby police helicopters explicitly (up to 240 m) in case their pilot ped
    // wasn't returned by `peds_near` or is high overhead with a clear sightline!
    for v in g.nearby_vehicles(POLICE_LOS_RADIUS_M).unwrap_or_default() {
        if !v.is_alive() {
            continue;
        }
        let Ok(vp) = v.position() else { continue };
        let is_pol_heli = v.model().ok().is_some_and(|m| {
            g.vehicle_models().iter().any(|vm| {
                vm.model.hash() == m.hash() && {
                    let lbl = vm.label().to_ascii_lowercase();
                    lbl.contains("polmav") || lbl.contains("police") && (lbl.contains("heli") || lbl.contains("mav"))
                }
            })
        });
        if !is_pol_heli {
            continue;
        }
        let has_pilot = v.driver().ok().flatten().is_some_and(|p| is_ped_living(&p));
        if !has_pilot {
            continue;
        }
        let heli_eye = vp + Vec3::new(0.0, 0.0, -1.5);
        let blocked = g.raycast(heli_eye, me_eye, hits, None).ok().flatten().is_some();
        if !blocked {
            return true;
        }
    }
    false
}

/// v1.0.0-beta.1: Sgt. Kovacs is unavailable during Operation Debt Ceiling AND Operation Skyfall
/// raids (so he never shaves Skyfall's 4-star airbase defense heat or clears Debt Ceiling heat!).
pub(crate) fn blocks_kovacs_for_op(st: &ModState) -> bool {
    crate::debt_ceiling::blocks_kovacs(st)
        || st.skyfall_kidnap.is_some()
}

/// Manual Specialist call: clears up to 5 wanted stars for an ESCALATING fee when NO cop has direct LOS!
pub(crate) fn call_clear_wanted(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let me_pos = me.position()?;
    let wanted = me.wanted_level().unwrap_or(0);
    let now = g.now_ms();
    let cop_los = if wanted > 0 { has_police_los(g, &me, me_pos) } else { false };

    let mut st = state.borrow_mut();
    if blocks_kovacs_for_op(&st) {
        st.npc_say = Some(String::from("Not during this op. The federal air-defense grid is live and my badge doesn't reach that high."));
        drop(st);
        return crate::cs_notify(
            g,
            "Sgt. Kovacs: \"Federal air defense grid is active — I can't touch your stars during this op!\"",
        );
    }
    if let Err(msg) = can_clear_wanted(
        st.specialists.dirty_cop_hired,
        wanted,
        cop_los,
        now,
        st.specialists.last_clear_wanted_ms,
    ) {
        st.npc_say = Some(String::from(if wanted == 0 {
            "You're clean. Nothing on the board to bury. Don't burn my minutes."
        } else if cop_los {
            if wanted >= 6 {
                "Six stars and they're looking right at you? Nobody can bury that. Break line of sight, then call me."
            } else {
                "They've got eyes on you right now. I can't erase what they're looking at. Break line of sight, then call."
            }
        } else {
            "I just buried one. Dispatch notices when the board keeps going blank. Give it a minute."
        }));
        drop(st);
        return crate::cs_notify(g, msg);
    }
    let cur_day = st.clock.minutes / GAME_DAY_MIN;
    let eff_uses = effective_clear_wanted_uses(
        st.specialists.clear_wanted_uses,
        st.specialists.clear_wanted_last_day,
        cur_day,
    );
    let cost = compute_clear_wanted_cost(wanted, eff_uses);
    if let Err(msg) = empire::spend(g, &mut st, cost) {
        st.npc_say = Some(format!("{} or no deal. My pension doesn't take IOUs.", fmt_money(cost as u64)));
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.specialists.last_clear_wanted_ms = now;
    st.specialists.clear_wanted_uses = eff_uses.saturating_add(1);
    st.specialists.clear_wanted_last_day = cur_day;
    let next_est = compute_clear_wanted_cost(wanted, st.specialists.clear_wanted_uses);
    st.npc_say = Some(clear_wanted_answer(wanted, eff_uses, cost, next_est));
    st.push_log(format!(
        "[SPECIALIST] Sgt. Kovacs wiped {wanted}-star wanted level ({}; next same-level call ~{})",
        fmt_money(cost as u64),
        fmt_money(next_est as u64)
    ));
    save_store(g, &st);
    drop(st);

    let _ = me.clear_wanted_level();
    let _ = crate::cs_subtitle(
        g,
        &format!(
            "Sgt. Kovacs: APB buried ({} wired). Keep pushing your luck and my rate goes up again.",
            fmt_money(cost as u64)
        ),
        4_500,
    );
    crate::cs_notify(
        g,
        &format!(
            "Sgt. Kovacs cleared your {wanted}-star wanted level for {} (rate rises with repeat calls).",
            fmt_money(cost as u64)
        ),
    )
}

// -------------------------------------------------------------------------------------------------
// v0.8.0: Politician Skilled Associate ("Senator Armstrong") — Clean-Money Payroll, Perks,
//         6-Star Immunity, Betrayal Flip & Re-Threaten Loop (Flight Recording + Terabyte Hard Drive)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PoliticianPayrollEvent {
    WarnDay5 { hours_left: u64 },
    WarnDay6 { hours_left: u64 },
    OverdueGrace,
    BetrayalFlip,
}

/// Pure helper unlocking & immediately placing Senator Armstrong on clean-money payroll after
/// Operation Skyfall Part 2 succeeds (also starts his first 7-day clean-money payroll window).
pub(crate) fn unlock_and_hire_politician(st: &mut ModState, now_min: u64) {
    st.specialists.politician_unlocked = true;
    st.specialists.politician_hired = true;
    st.specialists.politician_flipped = false;
    st.specialists.politician_payroll_due_min = now_min.saturating_add(WEEKLY_PAYROLL_MIN);
    st.specialists.politician_warn_stage = 0;
    st.auto_open_inbox = true;
    push_inbox(
        st,
        "Senator Armstrong",
        2,
        "Directives are signed. Your heat stops at five stars, my channels and the customs shield are open, and air units will take the long way round. $50,000 clean, every week. You have your recording. I have the entire state. Don't confuse the two.",
        MsgAction::None,
    );
}

/// Pure weekly payroll timer for Senator Armstrong (7-day cycle, Day 5/6/7 warnings, 12h grace ->
/// BetrayalFlip revoking perks and dropping 6 stars!).
pub(crate) fn step_politician_weekly_payroll(st: &mut ModState, now_min: u64) -> Option<PoliticianPayrollEvent> {
    if !st.specialists.politician_unlocked || !st.specialists.politician_hired {
        return None;
    }
    if st.specialists.politician_payroll_due_min == 0 {
        st.specialists.politician_payroll_due_min = now_min.saturating_add(WEEKLY_PAYROLL_MIN);
        st.specialists.politician_warn_stage = 0;
        return None;
    }
    let due = st.specialists.politician_payroll_due_min;
    if now_min >= due.saturating_add(POLITICIAN_OVERDUE_GRACE_MIN) {
        st.specialists.politician_hired = false;
        st.specialists.politician_flipped = true;
        st.specialists.politician_warn_stage = 3;
        return Some(PoliticianPayrollEvent::BetrayalFlip);
    }
    if now_min >= due && st.specialists.politician_warn_stage < 3 {
        st.specialists.politician_warn_stage = 3;
        return Some(PoliticianPayrollEvent::OverdueGrace);
    }
    let rem = due.saturating_sub(now_min);
    if rem <= GAME_DAY_MIN && st.specialists.politician_warn_stage < 2 {
        st.specialists.politician_warn_stage = 2;
        return Some(PoliticianPayrollEvent::WarnDay6 { hours_left: (rem / 60).max(1) });
    }
    if rem <= 2 * GAME_DAY_MIN && st.specialists.politician_warn_stage < 1 {
        st.specialists.politician_warn_stage = 1;
        return Some(PoliticianPayrollEvent::WarnDay5 { hours_left: (rem / 60).max(1) });
    }
    None
}

/// Pure clean-money payroll payment OR Post-Betrayal Pay & Re-Threaten restore (no heist redo!).
/// Returns `Ok(was_flipped)` on success or `Err(msg)` if insufficient clean funds.
pub(crate) fn pay_or_threaten_senator_pure(st: &mut ModState, now_min: u64) -> core::result::Result<bool, String> {
    if !st.specialists.politician_unlocked {
        return Err(String::from("Senator Armstrong isn't on your roster yet — complete Operation Skyfall first."));
    }
    let cost = POLITICIAN_WEEKLY_PAYROLL as u64;
    if st.safe < cost {
        return Err(format!(
            "Senator Armstrong ONLY takes clean money! Need {} in Clean Vault (have {}). Launder Dirty Cash first.",
            fmt_money(cost),
            fmt_money(st.safe)
        ));
    }
    let was_flipped = st.specialists.politician_flipped || !st.specialists.politician_hired;
    st.safe = st.safe.saturating_sub(cost);
    st.specialists.politician_hired = true;
    st.specialists.politician_flipped = false;
    st.specialists.politician_warn_stage = 0;
    st.specialists.politician_payroll_due_min = now_min.saturating_add(WEEKLY_PAYROLL_MIN);
    Ok(was_flipped)
}

/// Live action: pays Senator Armstrong's clean-money retainer — or if he flipped over a missed
/// payment, pays him AND delivers the re-threaten confrontation explicitly referencing the midair
/// flight recording and C. Leek's terabyte hard drive of dirt on him and his family!
pub(crate) fn action_pay_or_threaten_senator(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    let now_min = st.clock.minutes;
    let was_flipped = match pay_or_threaten_senator_pure(&mut st, now_min) {
        Ok(f) => f,
        Err(msg) => {
            st.npc_say = Some(String::from(
                "A check that bounces is a confession. $50,000, clean, or I make one phone call and you find out how small Leonida is.",
            ));
            drop(st);
            return crate::cs_notify(g, &msg);
        }
    };
    if was_flipped {
        crate::papergram::paid_exchange(
            &mut st,
            8,
            "Fifty thousand, clean. Pull a stunt like that again and the cockpit recording plays on every network in America by morning.",
            "Fine. The task force stands down and the channels reopen. But hear me: I've buried men holding better leverage than a cockpit tape. Keep the wires clean and on time, and keep that drive in its vault.",
        );
        st.push_log(format!(
            "[POLITICIAN] Paid {} clean & re-threatened Senator Armstrong (flight recording + terabyte drive) — all 4 perks RESTORED!",
            fmt_money(POLITICIAN_WEEKLY_PAYROLL as u64)
        ));
    } else {
        crate::papergram::paid_exchange(
            &mut st,
            8,
            "Your fifty thousand, Senator. Clean, on time, and every wire on record. Remember who keeps the receipts.",
            "Received. Don't mistake this for friendship. The shield holds seven days, and so does my patience.",
        );
        st.push_log(format!(
            "[POLITICIAN] Wired {} clean weekly payroll to Senator Armstrong (good for 7 in-game days)",
            fmt_money(POLITICIAN_WEEKLY_PAYROLL as u64)
        ));
    }
    // v1.0.0-beta.43: paid, so his pay buttons go until the next demand.
    crate::papergram::settle(&mut st, 8, MsgAction::PaySenatorPayroll);
    save_store(g, &st);
    drop(st);

    if let Ok(me) = g.player() {
        // Restore 5-star max ceiling immediately once he's back under your thumb!
        let _ = g.set_max_wanted_level(5);
        if me.wanted_level().unwrap_or(0) >= 6 {
            let _ = me.set_wanted_level(5);
        }
    }

    if was_flipped {
        let _ = crate::cs_subtitle(
            g,
            "You: Nice stunt, Senator. One tap sends the private-jet flight recording AND Leek's terabyte hard drive of dirt on you and your family to every network in America. Take the $50K and fall back in line.",
            6_200,
        );
        crate::cs_notify(
            g,
            "Senator Armstrong folded! Paid $50K clean & threatened him with the flight recording + terabyte hard drive — ALL 4 Politician perks restored!",
        )
    } else {
        let _ = crate::cs_subtitle(
            g,
            "Senator Armstrong: Clean transfer cleared. 5-star federal shield, international routes & customs shield locked in for another 7 days.",
            4_500,
        );
        crate::cs_notify(
            g,
            &format!(
                "Paid Senator Armstrong's {} clean weekly retainer — perks active for 7 in-game days.",
                fmt_money(POLITICIAN_WEEKLY_PAYROLL as u64)
            ),
        )
    }
}

/// Active 6-Star Immunity enforcer: while Senator Armstrong is paid on payroll, caps GTA VI's
/// maximum wanted level at 5 and immediately steps any 6-star heat back down to 5!
pub(crate) fn enforce_politician_six_star_immunity(g: &Game<'_>, st: &ModState) {
    if !st.specialists.politician_perks_active() {
        return;
    }
    if g.max_wanted_level() > 5 {
        let _ = g.set_max_wanted_level(5);
    }
    if let Ok(me) = g.player() {
        if me.wanted_level().unwrap_or(0) >= 6 {
            let _ = me.set_wanted_level(5);
        }
    }
}

/// Pure helper evaluating whether Senator Armstrong's 6-Star Immunity caps `wanted` to 5.
pub(crate) fn cap_wanted_with_politician(sp: &SpecialistsState, wanted: u32) -> u32 {
    if sp.politician_perks_active() && wanted >= 6 {
        5
    } else {
        wanted
    }
}

// -------------------------------------------------------------------------------------------------
// 1 Hz Tick: Roadside Dirty Cop Encounter + Passive Police Misinformation
// -------------------------------------------------------------------------------------------------

/// Toggles Sgt. Kovacs's passive autonomous dispatch assist On/Off (manual Clear Wanted always works!).
pub(crate) fn action_toggle_dirty_cop_passive(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let enabled = {
        let mut st = state.borrow_mut();
        st.specialists.dirty_cop_passive_disabled = !st.specialists.dirty_cop_passive_disabled;
        let on = !st.specialists.dirty_cop_passive_disabled;
        save_store(g, &st);
        on
    };
    crate::cs_notify(
        g,
        if enabled {
            "Sgt. Kovacs Passive Dispatch Assist: ON (out of police LOS only, 3-4*, max 1/pursuit & 2/day)."
        } else {
            "Sgt. Kovacs Passive Dispatch Assist: OFF (manual Clear Wanted calls only)."
        },
    )
}

/// Returns how many autonomous Kovacs assists have been used today (`0..=MAX_MISINFO_PER_DAY`).
pub(crate) fn misinfo_uses_today(st: &ModState) -> u8 {
    let cur_day = st.clock.minutes / GAME_DAY_MIN;
    if st.specialists.misinfo_day == cur_day {
        st.specialists.misinfo_today
    } else {
        0
    }
}

/// v0.7.1 / v0.8.0: Pure guard capping Sgt. Kovacs's passive bogus-sighting dispatch assist to AT
/// MOST ONCE per wanted pursuit AND AT MOST `MAX_MISINFO_PER_DAY` (2) times per in-game day.
/// Returns `(should_fire, reset_used_flag)`:
/// - Whenever `wanted == 0`, resets `used_this_pursuit` so the next pursuit gets 1 assist.
/// - While `wanted` is `3..=4`, fires ONLY if hired (not flipped), passive assist enabled, not yet
///   used in this pursuit, daily count `< MAX_MISINFO_PER_DAY`, cooldown ready, and NO cop or
///   overhead police helicopter has direct line of sight!
/// - NEVER fires on 1–2 stars (let the player enjoy normal chases!) and NEVER fires on 5–6 stars!
pub(crate) fn eval_dirty_cop_misinfo(
    hired: bool,
    passive_on: bool,
    wanted: u32,
    used_this_pursuit: bool,
    used_today: u8,
    cooldown_ready: bool,
    has_los: bool,
) -> (bool, bool) {
    if wanted == 0 {
        return (false, used_this_pursuit);
    }
    let should_fire = hired
        && passive_on
        && !used_this_pursuit
        && used_today < MAX_MISINFO_PER_DAY
        && cooldown_ready
        && (3..=4).contains(&wanted)
        && !has_los;
    (should_fire, false)
}

pub(crate) fn tick_specialists(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };

    // 0. v0.6.8: The Accountant (Elena Vance) scheduled 3h auto-laundering -> logs cleanly to digest (zero spam!).
    if st.specialists.accountant_hired {
        let (out, cut_pct, passive) = step_accountant_schedule(st, st.clock.minutes);
        if out.gross_dirty > 0 {
            let crew_note = if out.paid_crew > 0 {
                format!(", settled {} crew cuts", fmt_money(out.paid_crew))
            } else {
                String::new()
            };
            st.push_log(format!(
                "[ACCOUNTANT] Elena auto-laundered {} -> {} Clean Vault{crew_note} ({cut_pct}% cut, {} dirty left)",
                fmt_money(out.gross_dirty),
                fmt_money(out.boss_clean),
                fmt_money(st.dirty_cash)
            ));
            save_store(g, st);
        }
        if passive > 0 {
            st.push_log(format!("[ACCOUNTANT] Elena's Front shells netted +{} clean to Vault", fmt_money(passive)));
            save_store(g, st);
        }
    }

    // 0a-family. v0.6.8: Auto-pay fallen heist crew family payouts once Clean Vault has a safe cushion!
    if let Some(paid) = step_family_owed_autopay(st) {
        st.push_log(format!(
            "[FAMILY] Auto-paid {} clean to fallen crew's family (Clean Vault {} remaining)",
            fmt_money(paid),
            fmt_money(st.safe)
        ));
        save_store(g, st);
        crate::cs_notify_or_defer(
            g,
            st,
            format!("Auto-paid {} clean to fallen crew's family (Clean Vault: {}).", fmt_money(paid), fmt_money(st.safe)),
        );
    }

    // 0a-weekly. v0.6.8: Combined Weekly Payroll (single digest line; escalating missed-pay consequences).
    if let Some(ev) = step_weekly_payroll(st, st.clock.minutes) {
        match ev {
            WeeklyPayrollEvent::Paid { total, soldiers, managers, specialists } => {
                st.push_log(format!(
                    "[PAYROLL] Weekly combined payroll paid: {} clean ({soldiers} crew, {managers} mgrs, {specialists} specialists)",
                    fmt_money(total)
                ));
            }
            WeeklyPayrollEvent::MissedWarning { total, weeks } => {
                let msg = format!(
                    "Weekly payroll missed ({} clean, wk {weeks}) — launder cash or use Emergency Wash (22%) before next week.",
                    fmt_money(total)
                );
                st.push_log(format!("[PAYROLL] {msg}"));
                crate::cs_notify_or_defer(g, st, msg);
            }
            WeeklyPayrollEvent::MissedLoyaltyDrop { total, weeks, morale_drop } => {
                let msg = format!(
                    "Weekly payroll missed {weeks} weeks ({} clean, morale -{morale_drop}) — pay soon or crew will leave!",
                    fmt_money(total)
                );
                st.push_log(format!("[PAYROLL] {msg}"));
                crate::cs_notify_or_defer(g, st, msg);
            }
            WeeklyPayrollEvent::MissedLeft { total, weeks, who } => {
                let msg = format!(
                    "{who} left over {weeks} missed payrolls ({} clean) — saved in Skilled Associates to rehire later!",
                    fmt_money(total)
                );
                st.push_log(format!("[PAYROLL] {msg}"));
                crate::cs_notify_or_defer(g, st, msg);
            }
        }
        save_store(g, st);
    }

    // 0a. v0.6.7: Daily watchdog for unpaid crew cuts (morale drop after 3 days, walkouts after 5+ days).
    if let Some((days, drop, walked)) = step_unpaid_crew_cuts(st, st.clock.minutes) {
        let owed = fmt_money(st.owed_crew_cuts);
        let msg = if let Some(who) = walked {
            st.push_log(format!("[PAYROLL] {who} walked out over {days}d unpaid crew cuts ({owed} owed)!"));
            format!("{who} walked out! Crew cuts ({owed}) unpaid for {days} days — launder Dirty Cash in the Vault to settle payroll!")
        } else {
            st.push_log(format!("[PAYROLL] Crew morale -{drop} over {days}d unpaid crew cuts ({owed} owed)"));
            format!("Crew cuts unpaid ({owed} for {days} days, morale -{drop}) — launder Dirty Cash in the Vault to settle payroll!")
        };
        save_store(g, st);
        crate::cs_notify_or_defer(g, st, msg);
    }

    // 0b. v0.6.4: The Lawyer (Saul 'Slick' Mercer) automatic soldier bailouts (50% off) & busted refund (60%)!
    if st.specialists.lawyer_hired {
        let freed = step_lawyer_auto_bail_pure(st);
        if !freed.is_empty() {
            for (name, cost) in &freed {
                st.push_log(format!("[LAWYER] Mercer auto-bailed {name} for {} (50% off)", fmt_money(*cost as u64)));
            }
            save_store(g, st);
            let total: u64 = freed.iter().map(|(_, c)| *c as u64).sum();
            crate::cs_notify_or_defer(
                g,
                st,
                format!(
                    "Saul 'Slick' Mercer auto-bailed {} soldier(s) for {} (50% lawyer discount).",
                    freed.len(),
                    fmt_money(total)
                ),
            );
        }
    }

    // Track wanted level & wallet cash to detect player getting busted and apply Mercer's 60% refund!
    let cur_wanted = me.wanted_level().unwrap_or(0);
    let cur_cash = me.cash().unwrap_or(0);
    if cur_wanted > 0 {
        st.wanted_seen_ms = now;
    }
    if let Some(prev_cash) = st.last_wallet_cash {
        let recently_wanted = st.last_wanted_level > 0 || (st.wanted_seen_ms > 0 && now.saturating_sub(st.wanted_seen_ms) <= 15_000);
        let not_mod_spend = now.saturating_sub(st.last_mod_spend_ms) > 3_000;
        if st.specialists.lawyer_hired && recently_wanted && cur_wanted == 0 && not_mod_spend && prev_cash >= cur_cash.saturating_add(50) {
            let refund = compute_busted_refund(prev_cash, cur_cash, true);
            if refund > 0 {
                st.wanted_seen_ms = 0;
                let got_wallet = me.give_cash(refund).is_ok();
                if !got_wallet {
                    st.safe = st.safe.saturating_add(refund as u64);
                }
                st.push_log(format!(
                    "[LAWYER] Mercer cut busted loss by 60% — clawed back {}!",
                    fmt_money(refund as u64)
                ));
                save_store(g, st);
                let where_s = if got_wallet { "wallet" } else { "Clean Safe" };
                let _ = crate::cs_subtitle(
                    g,
                    &format!("Saul Mercer: Emergency motion granted! Clawed back 60% ({}) into your {where_s}.", fmt_money(refund as u64)),
                    5_000,
                );
                crate::cs_notify_or_defer(
                    g,
                    st,
                    format!("The Lawyer cut your busted loss by 60%: {} refunded to your {where_s}!", fmt_money(refund as u64)),
                );
            }
        }
    }
    st.last_wanted_level = cur_wanted;
    st.last_wallet_cash = Some(me.cash().unwrap_or(cur_cash));

    // 1a. v0.7.1: Sgt. Kovacs hefty weekly bribe schedule, escalating Day 5/6/7 warnings & 6-star betrayal flip!
    if let Some(ev) = step_dirty_cop_weekly_bribe(st, st.clock.minutes) {
        match ev {
            DirtyCopBribeEvent::WarnDay5 { hours_left } => {
                let body = format!(
                    "Heads up: my {} weekly envelope is due in ~{hours_left}h. Don't make me chase you.",
                    fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
                );
                push_inbox(st, "Sgt. Kovacs", 2, body.clone(), MsgAction::PayKovacsBribe);
                st.push_log(format!("[DIRTY COP] {body}"));
                crate::cs_notify_or_defer(g, st, format!("Sgt. Kovacs: {body}"));
            }
            DirtyCopBribeEvent::WarnDay6 { hours_left } => {
                let body = format!(
                    "FINAL WARNING — {} due in ~{hours_left}h. Pay up from SYNDICATE OS or I hand your entire file to Federal Dispatch.",
                    fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
                );
                st.auto_open_inbox = true;
                push_inbox(st, "Sgt. Kovacs", 2, body.clone(), MsgAction::PayKovacsBribe);
                st.push_log(format!("[DIRTY COP] {body}"));
                crate::cs_notify_or_defer(g, st, format!("Sgt. Kovacs: {body}"));
            }
            DirtyCopBribeEvent::OverdueGrace => {
                let body = format!(
                    "OVERDUE! You've got 12 hours to wire my {} clean envelope or I burn your whole operation and drop 5 stars on you!",
                    fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
                );
                st.auto_open_inbox = true;
                push_inbox(st, "Sgt. Kovacs", 2, body.clone(), MsgAction::PayKovacsBribe);
                st.push_log(format!("[DIRTY COP] {body}"));
                crate::cs_notify_or_defer(g, st, format!("Sgt. Kovacs: {body}"));
            }
            DirtyCopBribeEvent::BetrayalFlip => {
                let body = "You stiffed me. Deal's off — I just dropped your name, plates, and safehouses straight to Federal Dispatch. Enjoy 5 stars.";
                st.auto_open_inbox = true;
                push_inbox(st, "Sgt. Kovacs", 2, body, MsgAction::None);
                st.push_log(String::from("[DIRTY COP BETRAYAL] Sgt. Kovacs flipped over unpaid weekly bribe — Clear Wanted revoked + 6-STAR APB!"));
                natives::trigger_six_star_wanted(g, &me);
                let _ = crate::cs_subtitle(g, &format!("Sgt. Kovacs: {body}"), 5_500);
                crate::cs_notify(
                    g,
                    "BETRAYAL! Sgt. Kovacs flipped over missed weekly bribe — Clear Wanted REVOKED + 5 STARS!",
                );
            }
        }
        save_store(g, st);
    }

    // 1b. v0.8.0: Senator Armstrong (Politician) weekly clean-money payroll, betrayal flip & 6-star immunity!
    if let Some(ev) = step_politician_weekly_payroll(st, st.clock.minutes) {
        match ev {
            PoliticianPayrollEvent::WarnDay5 { hours_left } => {
                let body = format!(
                    "Reminder from my chief of staff: my {} clean weekly retainer is due in ~{hours_left}h. Keep the transfers clean.",
                    fmt_money(POLITICIAN_WEEKLY_PAYROLL as u64)
                );
                push_inbox(st, "Senator Armstrong", 2, body.clone(), MsgAction::PaySenatorPayroll);
                st.push_log(format!("[POLITICIAN] {body}"));
                crate::cs_notify_or_defer(g, st, format!("Senator Armstrong: {body}"));
            }
            PoliticianPayrollEvent::WarnDay6 { hours_left } => {
                let body = format!(
                    "FINAL NOTICE — {} clean due in ~{hours_left}h. Miss my wire and I pull federal protection and put every agency in Leonida on your neck!",
                    fmt_money(POLITICIAN_WEEKLY_PAYROLL as u64)
                );
                st.auto_open_inbox = true;
                push_inbox(st, "Senator Armstrong", 2, body.clone(), MsgAction::PaySenatorPayroll);
                st.push_log(format!("[POLITICIAN] {body}"));
                crate::cs_notify_or_defer(g, st, format!("Senator Armstrong: {body}"));
            }
            PoliticianPayrollEvent::OverdueGrace => {
                let body = format!(
                    "OVERDUE! Wire my {} clean retainer within 12 hours or I cut the leash and call in a 5-star federal crackdown!",
                    fmt_money(POLITICIAN_WEEKLY_PAYROLL as u64)
                );
                st.auto_open_inbox = true;
                push_inbox(st, "Senator Armstrong", 2, body.clone(), MsgAction::PaySenatorPayroll);
                st.push_log(format!("[POLITICIAN] {body}"));
                crate::cs_notify_or_defer(g, st, format!("Senator Armstrong: {body}"));
            }
            PoliticianPayrollEvent::BetrayalFlip => {
                let body = "You missed my clean wire — big mistake! I just authorized a 5-star federal task force on your head and revoked every favor. Pay up AND remind me why I should play ball if you want protection back.";
                st.auto_open_inbox = true;
                push_inbox(st, "Senator Armstrong", 2, body, MsgAction::PaySenatorPayroll);
                st.push_log(String::from("[POLITICIAN BETRAYAL] Senator Armstrong flipped over missed clean payroll — perks REVOKED + instant 6 STARS!"));
                natives::trigger_six_star_wanted(g, &me);
                let _ = crate::cs_subtitle(g, &format!("Senator Armstrong: {body}"), 6_000);
                crate::cs_notify_or_defer(
                    g,
                    st,
                    String::from("BETRAYAL! Senator Armstrong revoked perks & dropped 6 STARS! Pay $50K clean & re-threaten him from Specialists/Inbox!"),
                );
            }
        }
        save_store(g, st);
    }
    enforce_politician_six_star_immunity(g, st);

    // 1. Passive Police Misinformation (v0.7.1 balanced): when Dirty Cop is on payroll & player has
    //    1-3 stars out of LOS, feed dispatch ONE bogus sighting per wanted pursuit (resets ONLY after
    //    wanted level returns to 0 so he never drains a pursuit all the way down for free!).
    //    PERF FIX: Only call expensive `has_police_los` (peds_near 240m + raycasts + nearby_vehicles)
    //    when Kovacs is eligible AND player is actively wanted (1..=3 stars) AND cooldown is ready!
    {
        let wanted = me.wanted_level().unwrap_or(0);
        let cur_day = st.clock.minutes / GAME_DAY_MIN;
        let used_today = misinfo_uses_today(st);
        let kovacs_active = st.specialists.dirty_cop_hired
            && !st.specialists.dirty_cop_flipped
            && !blocks_kovacs_for_op(st);
        let passive_on = !st.specialists.dirty_cop_passive_disabled;
        let cooldown_ready = now.saturating_sub(st.specialists.last_misinfo_ms) >= MISINFO_INTERVAL_MS;
        let need_los = kovacs_active
            && passive_on
            && (1..=3).contains(&wanted)
            && !st.specialists.misinfo_used_this_pursuit
            && cooldown_ready;
        let los = if need_los {
            has_police_los(g, &me, me_pos)
        } else {
            true
        };
        let (should_fire, reset_flag) = eval_dirty_cop_misinfo(
            kovacs_active,
            passive_on,
            wanted,
            st.specialists.misinfo_used_this_pursuit,
            used_today,
            cooldown_ready,
            los,
        );
        if reset_flag {
            st.specialists.misinfo_used_this_pursuit = false;
        }
        if should_fire {
            st.specialists.last_misinfo_ms = now;
            st.specialists.misinfo_used_this_pursuit = true;
            st.specialists.misinfo_day = cur_day;
            st.specialists.misinfo_today = used_today.saturating_add(1);
            // Shaves at most 1 star (floor 1 — NEVER auto-zeros a pursuit to 0!).
            let next_lvl = wanted.saturating_sub(1).max(1);
            let _ = me.set_wanted_level(next_lvl);
            save_store(g, st);
            st.push_log(format!(
                "[SPECIALIST] Police Misinformation (1x/pursuit): Sgt. Kovacs cut heat {wanted}* -> {next_lvl}*"
            ));
            let _ = crate::cs_subtitle(
                g,
                "Sgt. Kovacs: Fed dispatch one bogus sighting two districts over — that's all I can cover on this pursuit.",
                3_800,
            );
        }
    }

    // 2. Active Dirty Cop isolated back-road cruiser encounter + 4 hidden crouched ambush officers!
    let Some(mut enc) = st.dirty_cop_encounter.take() else { return };
    let dist = me_pos.distance(enc.at);
    let cop_grp = viper::RelationshipGroup::from_hash(joaat("COP"));
    if dist <= 300.0 {
        // Spawn parked police cruiser once player approaches.
        if enc.cruiser.is_none() {
            let cruiser_model = g
                .vehicle_models()
                .into_iter()
                .find(|vm| {
                    let l = vm.label().to_ascii_lowercase();
                    POLICE_CRUISER_NAMES.iter().any(|w| l.contains(&w.to_ascii_lowercase()))
                })
                .map(|vm| vm.model);
            if let Some(cm) = cruiser_model {
                let _ = g.request_model(cm);
                if g.is_model_loaded(cm).unwrap_or(false) {
                    if let Ok(v) = g.spawn_vehicle(cm, enc.at, enc.heading) {
                        enc.cruiser = v.handle().ok();
                        enc.spawned_ms = now;
                        enc.settled = false;
                    }
                }
            }
        }
        // Spawn Sgt. Kovacs beside the cruiser in the COP relationship group (NOT player's companion group!)
        // so attacking him triggers real combat & 6-star heat!
        if enc.officer.is_none() {
            let dm = Model::from_hash(DIRTY_COP_MODEL);
            let fb = Model::from_hash(DIRTY_COP_FALLBACK);
            let _ = g.request_model(dm);
            let _ = g.request_model(fb);
            for &mh in &DIRTY_COP_SQUAD_MODELS {
                let _ = g.request_model(Model::from_hash(mh));
            }
            let chosen = if g.is_model_loaded(dm).unwrap_or(false) {
                Some(dm)
            } else if g.is_model_loaded(fb).unwrap_or(false) {
                Some(fb)
            } else {
                DIRTY_COP_SQUAD_MODELS
                    .iter()
                    .map(|&mh| Model::from_hash(mh))
                    .find(|&m| g.is_model_loaded(m).unwrap_or(false))
            };
            if let Some(pm) = chosen {
                let gz = crate::resolve_ground_z(g, enc.at.x + 2.8, enc.at.y + 0.5, enc.at.z + 4.0);
                let off = Vec3::new(enc.at.x + 2.8, enc.at.y + 0.5, gz + 0.15);
                if let Ok(p) = g.spawn_ped(pm, off, enc.heading + 1.5) {
                    let _ = p.set_relationship_group(cop_grp);
                    natives::set_default_group(g, &p, joaat("COP"));
                    let rifle = viper::Weapon::from_hash(crate::diversion::WEAPON_CARBINE_HASH);
                    let _ = g.give_weapon(&p, rifle, 240);
                    natives::keep_calm(g, &p);
                    enc.officer_start_hp = p.health().unwrap_or(200);
                    enc.officer = p.handle().ok();
                }
            }
        }
        // Spawn 4 hidden ambush officers crouching behind nearby trees/brush 18–26 m around the meet!
        if enc.ambush_squad.is_empty() && enc.officer.is_some() {
            let mut ready_models = Vec::new();
            for &mh in &DIRTY_COP_SQUAD_MODELS {
                let m = Model::from_hash(mh);
                let _ = g.request_model(m);
                if g.is_model_loaded(m).unwrap_or(false) {
                    ready_models.push(m);
                }
            }
            if !ready_models.is_empty() {
                // Flanking semicircle offsets (19..25 m away behind roadside brush/trees).
                let offsets: [(f32, f32); 4] = [
                    (-19.5, 13.0),
                    (20.5, 14.5),
                    (-22.0, -14.0),
                    (18.5, -16.5),
                ];
                let rifle = viper::Weapon::from_hash(crate::diversion::WEAPON_CARBINE_HASH);
                for (i, &(ox, oy)) in offsets.iter().enumerate() {
                    let pm = ready_models[i % ready_models.len()];
                    let sx = enc.at.x + ox;
                    let sy = enc.at.y + oy;
                    let sz = crate::resolve_ground_z(g, sx, sy, enc.at.z + 8.0);
                    let pos = Vec3::new(sx, sy, sz + 0.15);
                    let face_hdg = crate::heading_toward(pos, enc.at);
                    if let Ok(sp) = g.spawn_ped(pm, pos, face_hdg) {
                        let _ = sp.set_relationship_group(cop_grp);
                        natives::set_default_group(g, &sp, joaat("COP"));
                        let _ = g.give_weapon(&sp, rifle, 320);
                        let _ = sp.select_weapon(rifle);
                        natives::keep_calm(g, &sp);
                        natives::task_crouch(g, &sp, 120_000);
                        let hp = sp.health().unwrap_or(200);
                        if let Ok(sh) = sp.handle() {
                            enc.ambush_squad.push(sh);
                            enc.ambush_hps.push(hp);
                        }
                    }
                }
                viper::log!(
                    "crime-syndicate: dirty cop ambush squad crouched in cover ({} officers at {})",
                    enc.ambush_squad.len(),
                    enc.spot_name
                );
            }
        }
        if !enc.settled && enc.cruiser.is_some() && now.saturating_sub(enc.spawned_ms) >= 1_500 {
            if let Some(v) = enc.cruiser.and_then(|h| g.vehicle_from_handle(h)) {
                let _ = natives::on_ground_properly(g, &v);
                let _ = v.set_engine_on(true, true, false);
                enc.settled = true;
            }
        }

        // Detect player betrayal / hostility (shooting/damaging Kovacs or any hidden officer, or aiming >= 2s)!
        if !enc.ambush_triggered {
            let officer_hurt_or_dead = match enc.officer {
                Some(oh) => match g.ped_from_handle(oh) {
                    Some(op) => {
                        let hp = op.health().unwrap_or(0);
                        !is_ped_living(&op) || (enc.officer_start_hp > 0 && hp < enc.officer_start_hp)
                    }
                    None => true,
                },
                None => false,
            };
            let squad_hurt = enc
                .ambush_squad
                .iter()
                .zip(enc.ambush_hps.iter())
                .any(|(&sh, &init_hp)| match g.ped_from_handle(sh) {
                    Some(sp) => !is_ped_living(&sp) || (init_hp > 0 && sp.health().unwrap_or(0) < init_hp),
                    None => false,
                });
            let mut aim_triggered = false;
            if dist <= 24.0 && g.is_aiming() {
                enc.aimed_ms = enc.aimed_ms.saturating_add(1_000);
                if enc.aimed_ms >= 1_000 && !enc.aim_warned {
                    enc.aim_warned = true;
                    if let Some(op) = enc.officer.and_then(|h| g.ped_from_handle(h)) {
                        let speech_on = st.speech;
                        let mut talk = core::mem::take(&mut st.talk);
                        talk::say_coordinated_role(
                            g,
                            &mut talk,
                            speech_on,
                            &op,
                            "Sgt. Kovacs",
                            "Drop that iron right now — I've got four rifles trained on your back from the treeline!",
                            SpeakerRole::Specialist,
                            Priority::High,
                            Mode::Auto,
                            true,
                        );
                        st.talk = talk;
                    }
                }
                if enc.aimed_ms >= 2_000 {
                    aim_triggered = true;
                }
            } else {
                enc.aimed_ms = 0;
            }

            if officer_hurt_or_dead || squad_hurt || aim_triggered {
                enc.ambush_triggered = true;
                enc.ambush_triggered_ms = now;
                natives::trigger_six_star_wanted(g, &me);
                if let Some(op) = enc.officer.and_then(|h| g.ped_from_handle(h)) {
                    if is_ped_living(&op) {
                        let speech_on = st.speech;
                        let mut talk = core::mem::take(&mut st.talk);
                        talk::say_coordinated_role(
                            g,
                            &mut talk,
                            speech_on,
                            &op,
                            "Sgt. Kovacs",
                            "You stupid son of a bitch! Light 'em up — all units, Code 99, Officer under fire!",
                            SpeakerRole::Specialist,
                            Priority::High,
                            Mode::Auto,
                            true,
                        );
                        st.talk = talk;
                        natives::stop_calm(g, &op);
                        natives::set_ped_can_be_targetted(g, &op, true);
                        natives::fighter(g, &op);
                        let _ = op.clear_tasks();
                        let _ = op.fight(&me);
                    }
                }
                for &sh in &enc.ambush_squad {
                    if let Some(sp) = g.ped_from_handle(sh) {
                        if is_ped_living(&sp) {
                            natives::stop_calm(g, &sp);
                            natives::fighter(g, &sp);
                            let _ = sp.clear_tasks();
                            let _ = sp.fight(&me);
                        }
                    }
                }
                st.push_log(format!(
                    "[DIRTY COP AMBUSH] Meet at {} went hot! Hidden squad opened fire + instant 5-star wanted level!",
                    enc.spot_name
                ));
                crate::cs_notify_or_defer(
                    g,
                    st,
                    String::from("AMBUSH! Sgt. Kovacs's hidden squad popped out of cover — instant 6 STARS!"),
                );
            }
        } else {
            // Once blown, clean up the encounter after 45 s or if player escapes > 260 m.
            if now.saturating_sub(enc.ambush_triggered_ms) >= 45_000 || dist >= 260.0 {
                let mut tmp = Some(enc);
                cleanup_dirty_cop(g, &mut tmp);
                return;
            }
        }

        // Guarded, realistic confrontation once Sgt. Kovacs is spawned and player walks within 12 m!
        if !enc.confronted && !enc.ambush_triggered && enc.officer.is_some() && dist <= 12.0 {
            enc.confronted = true;
            if let Some(op) = enc.officer.and_then(|h| g.ped_from_handle(h)) {
                let _ = op.face(&me.entity(), None);
                let line = if enc.is_second_deal {
                    "Look who came crawling back after stiffing me last time. You've got balls showing up out here. $150K up front — and this time my boys in the trees have rifles on your chest the whole talk."
                } else {
                    "Easy. Hands where I can see 'em. Your sloppy crew left a manifest in my cruiser. $150K buys my silence — and don't try anything cute out here, or every badge in Leonida will drop on your head in five seconds."
                };
                let speech_on = st.speech;
                let mut talk = core::mem::take(&mut st.talk);
                talk::say_coordinated_role(
                    g,
                    &mut talk,
                    speech_on,
                    &op,
                    "Sgt. Kovacs",
                    line,
                    SpeakerRole::Specialist,
                    Priority::High,
                    Mode::Auto,
                    true,
                );
                st.talk = talk;
            }
            push_inbox(
                st,
                "Sgt. Kovacs",
                2,
                format!(
                    "Wire {} hush money right now while my guys hold fire ({}). {} weekly envelope after that.",
                    fmt_money(COST_BRIBE_DIRTY_COP as u64),
                    enc.spot_name,
                    fmt_money(DIRTY_COP_WEEKLY_BRIBE as u64)
                ),
                MsgAction::BribeDirtyCop,
            );
            crate::cs_notify_or_defer(
                g,
                st,
                format!(
                    "Met Sgt. Kovacs ({})! Open SYNDICATE OS > Crew > Messages (or Specialists) to pay {} — don't draw a weapon!",
                    enc.spot_name,
                    fmt_money(COST_BRIBE_DIRTY_COP as u64)
                ),
            );
        }
    }
    st.dirty_cop_encounter = Some(enc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specialists_state_roundtrip_and_perks() {
        let s = SpecialistsState {
            hacker_unlocked: true,
            hacker_hired: true,
            soviet_unlocked: true,
            soviet_hired: true,
            dirty_cop_unlocked: true,
            dirty_cop_hired: true,
            accountant_unlocked: true,
            accountant_hired: true,
            lawyer_unlocked: true,
            lawyer_hired: true,
            prison_break_bonus_pct: 15,
            last_launder_min: 1440,
            last_passive_min: 2880,
            dirty_cop_bribe_due_min: 14_400,
            dirty_cop_warn_stage: 2,
            dirty_cop_flipped: false,
            dirty_cop_times_hired: 2,
            clear_wanted_uses: 3,
            clear_wanted_last_day: 9,
            last_clear_wanted_ms: 0,
            last_misinfo_ms: 0,
            misinfo_used_this_pursuit: false,
            ..SpecialistsState::default()
        };
        let enc = s.encode();
        let dec = SpecialistsState::decode(&enc);
        assert_eq!(dec, s);
        assert_eq!(dec.hired_count(), 5);

        // Backwards-compatibility: v0.6.3 2-field string (`flags|pbb`) decodes cleanly with new fields false/0.
        let legacy = SpecialistsState::decode("63|15");
        assert!(legacy.hacker_hired && legacy.soviet_hired && legacy.dirty_cop_hired);
        assert!(!legacy.accountant_unlocked && !legacy.accountant_hired);
        assert!(!legacy.lawyer_unlocked && !legacy.lawyer_hired);
        assert_eq!(legacy.prison_break_bonus_pct, 15);
        assert_eq!(legacy.last_launder_min, 0);

        // Hacker: -35% prep duration, +10% payout.
        assert_eq!(s.apply_prep_duration(2_880), 1_872);
        assert_eq!(s.apply_payout_bonus(100_000), 110_000);

        // Soviet Connection: -40% Elite training time, -35% Elite training cost, +8% heist / +5% regular.
        let (c, d) = s.apply_soviet_elite_training(150_000, 4_320);
        assert_eq!(c, 97_500);
        assert_eq!(d, 2_592);
        assert_eq!(s.heist_odds_bonus(), 8);
        assert_eq!(s.regular_op_odds_bonus(), 5);
        assert_eq!(s.prison_break_bonus_pct, DIRTY_COP_PRISON_BREAK_BONUS_PCT);
    }

    #[test]
    fn dirty_cop_clear_wanted_blocks_on_police_los_and_cooldown() {
        assert!(can_clear_wanted(false, 4, false, 100_000, 0).is_err());
        assert!(can_clear_wanted(true, 0, false, 100_000, 0).is_err());
        assert!(can_clear_wanted(true, 5, true, 100_000, 0).is_err(), "must block when any cop has LOS");
        assert!(can_clear_wanted(true, 6, false, 100_000, 0).is_ok(), "clears up to 6 stars out of LOS");
        assert!(can_clear_wanted(true, 3, false, 120_000, 100_000).is_err(), "respects cooldown");
        assert!(can_clear_wanted(true, 3, false, 150_000, 100_000).is_ok());
    }

    #[test]
    fn dirty_cop_weekly_bribe_warnings_betrayal_flip_and_escalating_clear_cost() {
        // 1. Rural back-road selector always chooses an isolated spot >= 350 m from busy Key Lento.
        let key_lento = Vec3::new(-2214.5, -5454.2, 5.0);
        let (spot_name, spot_pos, _) = pick_rural_dirty_cop_spot(key_lento);
        assert!(spot_pos.distance(key_lento) >= 350.0, "must pick isolated spot far from Key Lento: {spot_name}");

        // 2. Escalating Clear Wanted pricing scales with stars AND repeat uses, decaying over quiet days.
        assert_eq!(compute_clear_wanted_cost(1, 0), 5_000);
        assert_eq!(compute_clear_wanted_cost(2, 0), 10_000);
        assert_eq!(compute_clear_wanted_cost(2, 1), 15_000);
        assert_eq!(compute_clear_wanted_cost(2, 2), 20_000);
        assert_eq!(compute_clear_wanted_cost(6, 0), 30_000);
        assert_eq!(compute_clear_wanted_cost(6, 8), 150_000); // capped at 5x
        assert_eq!(effective_clear_wanted_uses(4, 10, 12), 2); // 2 quiet days -> decays by 2
        assert_eq!(effective_clear_wanted_uses(4, 10, 20), 0);

        // 3. Weekly bribe schedule: Day 5 warning -> Day 6 final warning -> Day 7 grace -> Betrayal Flip!
        let mut st = ModState::default();
        st.specialists.dirty_cop_hired = true;
        st.specialists.prison_break_bonus_pct = 15;
        st.specialists.dirty_cop_bribe_due_min = 7 * GAME_DAY_MIN;
        // Day 3: quiet.
        assert_eq!(step_dirty_cop_weekly_bribe(&mut st, 3 * GAME_DAY_MIN), None);
        // Day 5 (48h left): Warning 1.
        assert!(matches!(
            step_dirty_cop_weekly_bribe(&mut st, 5 * GAME_DAY_MIN),
            Some(DirtyCopBribeEvent::WarnDay5 { .. })
        ));
        assert_eq!(step_dirty_cop_weekly_bribe(&mut st, 5 * GAME_DAY_MIN + 60), None);
        // Day 6 (24h left): Final warning.
        assert!(matches!(
            step_dirty_cop_weekly_bribe(&mut st, 6 * GAME_DAY_MIN),
            Some(DirtyCopBribeEvent::WarnDay6 { .. })
        ));
        // Day 7 (0h left): Overdue grace.
        assert_eq!(
            step_dirty_cop_weekly_bribe(&mut st, 7 * GAME_DAY_MIN),
            Some(DirtyCopBribeEvent::OverdueGrace)
        );
        // 12h overdue: BETRAYAL FLIP! Revokes payroll & marks flipped for second-deal lines!
        assert_eq!(
            step_dirty_cop_weekly_bribe(&mut st, 7 * GAME_DAY_MIN + DIRTY_COP_OVERDUE_GRACE_MIN),
            Some(DirtyCopBribeEvent::BetrayalFlip)
        );
        assert!(!st.specialists.dirty_cop_hired);
        assert!(st.specialists.dirty_cop_flipped);
        assert_eq!(st.specialists.prison_break_bonus_pct, 0);
    }

    #[test]
    fn inbox_messages_encode_decode_and_unread_tracking() {
        let mut st = ModState::default();
        assert_eq!(unread_count(&st), 0);
        push_inbox(&mut st, "Zero (The Hacker)", 2, "Test message | with pipe", MsgAction::HireHacker);
        push_inbox(&mut st, "Sgt. Kovacs", 2, "Second message", MsgAction::ClearWanted);
        assert_eq!(unread_count(&st), 2);

        let enc = encode_messages(&st.inbox);
        let dec = decode_messages(&enc);
        assert_eq!(dec.len(), 2);
        assert_eq!(dec[0].sender, "Sgt. Kovacs");
        assert_eq!(dec[0].action, MsgAction::ClearWanted);
        assert_eq!(dec[1].action, MsgAction::HireHacker);

        assert!(mark_all_read(&mut st));
        assert_eq!(unread_count(&st), 0);
        assert!(!mark_all_read(&mut st));
    }

    #[test]
    fn dirty_cop_convoy_trigger_probability_and_dedupe() {
        let mut s = SpecialistsState::default();
        let hits = (0..1000u64)
            .filter(|&seed| should_trigger_dirty_cop_on_convoy(&s, false, seed))
            .count();
        assert!((120..=250).contains(&hits), "expected ~18% trigger rate, got {hits}/1000");
        assert!(!should_trigger_dirty_cop_on_convoy(&s, true, 7));
        s.dirty_cop_hired = true;
        assert!(!should_trigger_dirty_cop_on_convoy(&s, false, 7));
    }

    #[test]
    fn specialists_stay_hidden_until_unlocked_and_backfill_existing_heist_saves() {
        // Fresh save: ZERO specialists visible (no spoilers!).
        let mut st = ModState::default();
        assert_eq!(visible_specialists(&st), (false, false, false));

        // Even with heist debug unlock on, emergent Dirty Cop remains hidden until incident fires!
        st.heist.force_unlocked = true;
        assert_eq!(visible_specialists(&st), (true, true, false));
        st.heist.force_unlocked = false;

        // Existing save that already won Yacht + Jet heists on v0.5.x: backfill unlocks Hacker &
        // Soviet Connection with intro inbox texts, while Dirty Cop stays hidden!
        st.heist.yacht_owned = true;
        st.heist.jet_owned = true;
        reconcile_unlocked_specialists(&mut st);
        assert_eq!(visible_specialists(&st), (true, true, false));
        assert!(st.specialists.hacker_unlocked);
        assert!(st.specialists.soviet_unlocked);
        assert!(!st.specialists.dirty_cop_unlocked);
        assert!(st.auto_open_inbox, "urgent specialist intro should arm auto_open_inbox");
        assert_eq!(st.inbox.len(), 2);
        assert!(st.inbox.iter().any(|m| m.sender.contains("C. Leek") && m.body.contains("leaked the billionaire's whole manifest")));

        // Calling reconcile a second time is 100% idempotent (no duplicate inbox messages).
        reconcile_unlocked_specialists(&mut st);
        assert_eq!(st.inbox.len(), 2);

        // Once emergent Dirty Cop unlocks, all 3 become visible — Accountant & Lawyer STILL 100% hidden!
        st.specialists.dirty_cop_unlocked = true;
        assert_eq!(visible_specialists(&st), (true, true, true));
        let vis = visible_specialists_all(&st);
        assert!(!vis.accountant, "Accountant must stay 100% hidden until Bank Heist is won");
        assert!(!vis.lawyer, "Lawyer must stay 100% hidden until Prison Break is won");
    }

    #[test]
    fn accountant_and_lawyer_stay_hidden_even_under_force_unlock_and_unlock_on_heist_wins() {
        let mut st = ModState::default();
        st.heist.force_unlocked = true;
        let v = visible_specialists_all(&st);
        assert!(!v.accountant, "force_unlocked must NOT spoil The Accountant");
        assert!(!v.lawyer, "force_unlocked must NOT spoil The Lawyer");
        assert!(!v.dirty_cop, "force_unlocked must NOT spoil Dirty Cop");

        // Winning Bank Heist reveals ONLY The Accountant and arms auto_open_inbox!
        st.heist.bank_heist_done = true;
        on_bank_heist_won(&mut st);
        let v2 = visible_specialists_all(&st);
        assert!(v2.accountant);
        assert!(!v2.lawyer);
        assert!(st.auto_open_inbox);
        assert!(st.inbox.iter().any(|m| m.action == MsgAction::HireAccountant));

        // Winning Prison Break reveals The Lawyer with Saul-style SMS!
        st.auto_open_inbox = false;
        st.heist.prison_break_done = true;
        on_prison_break_won(&mut st);
        let v3 = visible_specialists_all(&st);
        assert!(v3.lawyer);
        assert!(st.auto_open_inbox);
        assert!(st.inbox.iter().any(|m| m.action == MsgAction::HireLawyer && m.sender.contains("Mercer")));
    }

    #[test]
    fn accountant_auto_laundering_net_cut_and_passive_front_income() {
        // Net-cut settlement: $2,000 owed crew cuts + $10,000 daily boss cap @ 15% cut
        // -> launders enough dirty cash to settle crew cuts FIRST and leave boss with exact $10,000 clean!
        let mut dirty = 25_000;
        let mut owed = 2_000;
        let o = launder_with_crew_settlement(&mut dirty, &mut owed, VAULT_DAILY_BOSS_CAP, 15);
        assert_eq!(o.paid_crew, 2_000);
        assert_eq!(o.boss_clean, 10_000);
        assert_eq!(owed, 0);
        assert_eq!(o.gross_dirty, o.fee + o.paid_crew + o.boss_clean);
        assert!(o.gross_dirty > 12_000 && dirty < 13_000);

        // Accountant capacity: $96K/day base -> $120K/day at Fronts Lv 3 ($12K–$15K/3h).
        assert_eq!(accountant_daily_boss_cap(0), 96_000);
        assert_eq!(accountant_daily_boss_cap(3), 120_000);
        assert_eq!(accountant_3h_boss_cap(0), 12_000);
        assert_eq!(accountant_3h_boss_cap(3), 15_000);

        let mut st = ModState::default();
        st.dirty_cash = 100_000;
        st.owed_crew_cuts = 3_000;
        st.owed_crew_since_min = 100;
        st.upgrades.fronts = 2; // $112K/day -> $14,000/3h boss net cap, passive $65K
        st.specialists.accountant_hired = true;
        st.specialists.last_launder_min = 100;
        st.specialists.last_passive_min = 100;

        // Before 180 min: nothing runs.
        let (o0, _, p0) = step_accountant_schedule(&mut st, 250);
        assert_eq!(o0.gross_dirty, 0);
        assert_eq!(p0, 0);

        // At +180 min: auto-launders settling $3,000 crew cuts + $14,000 boss clean to st.safe!
        let (o1, cut1, p1) = step_accountant_schedule(&mut st, 280);
        assert_eq!(cut1, 10);
        assert_eq!(o1.paid_crew, 3_000);
        assert_eq!(o1.boss_clean, 14_000);
        assert_eq!(st.owed_crew_cuts, 0);
        assert_eq!(st.owed_crew_since_min, 0);
        assert_eq!(st.safe, 14_000);
        assert_eq!(p1, 0);

        // At +720 min: also triggers passive Front shell income ($65K -> st.safe)!
        let (o2, _, p2) = step_accountant_schedule(&mut st, 820);
        assert!(o2.boss_clean > 0);
        assert_eq!(p2, 65_000);
        assert_eq!(st.safe, 14_000 + o2.boss_clean + 65_000);
    }

    #[test]
    fn weekly_payroll_escalation_skilled_associates_sleep_safety_and_family_cushion() {
        let mut st = ModState::default();
        st.morale = 60;
        st.safe = 0;
        st.last_payroll_min = 1_000;
        st.soldiers.push(crate::Soldier {
            id: 1,
            codename: String::from("Nova-01"),
            elite: true,
            combat: 8,
            stealth: 7,
            driving: 6,
            cut_pct: 12,
            model_hash: 0xAA,
            look: Vec::new(),
            missions_done: 4,
            status: crate::SoldierStatus::Available,
            elite_ops: crate::heist::ELITE_OP_BANK,
            pending_heist_cut: 0,
        });
        let (total, s_n, m_n, sp_n) = weekly_payroll_amount(&st);
        assert_eq!((total, s_n, m_n, sp_n), (150, 1, 0, 0));

        // Sleep safety: absorbing an 8h sleep pushes `last_payroll_min` forward!
        absorb_clock_skip_for_payroll(&mut st, 480);
        assert_eq!(st.last_payroll_min, 1_480);

        // Week 1 missed -> warning ONLY (zero morale loss, soldier stays!).
        let w1 = step_weekly_payroll(&mut st, 1_480 + WEEKLY_PAYROLL_MIN);
        assert!(matches!(w1, Some(WeeklyPayrollEvent::MissedWarning { weeks: 1, .. })));
        assert_eq!(st.morale, 60);
        assert_eq!(st.soldiers.len(), 1);

        // Week 2 missed -> loyalty/morale drop (-8), soldier still stays!
        let w2 = step_weekly_payroll(&mut st, 1_480 + 2 * WEEKLY_PAYROLL_MIN);
        assert!(matches!(w2, Some(WeeklyPayrollEvent::MissedLoyaltyDrop { weeks: 2, morale_drop: 8, .. })));
        assert_eq!(st.morale, 52);
        assert_eq!(st.soldiers.len(), 1);

        // Week 3 missed -> soldier leaves AND is preserved in Skilled Associates for rehiring!
        let w3 = step_weekly_payroll(&mut st, 1_480 + 3 * WEEKLY_PAYROLL_MIN);
        assert!(matches!(w3, Some(WeeklyPayrollEvent::MissedLeft { weeks: 3, .. })));
        assert!(st.soldiers.is_empty());
        assert_eq!(st.skilled_associates.len(), 1);
        assert_eq!(st.skilled_associates[0].codename, "Nova-01");
        assert_eq!(st.skilled_associates[0].elite_ops, crate::heist::ELITE_OP_BANK);

        // Family owed cushion auto-pay: $40K owed requires $40K + max($25K, $20K) = $65K Clean Vault!
        st.family_owed = 40_000;
        st.safe = 60_000;
        assert_eq!(step_family_owed_autopay(&mut st), None, "must not leave boss below safety cushion");
        st.safe = 65_000;
        assert_eq!(step_family_owed_autopay(&mut st), Some(40_000));
        assert_eq!(st.family_owed, 0);
        assert_eq!(st.safe, 25_000);

        // Payroll encode/decode roundtrip preserves skilled_associates & pending_fallen_choices!
        st.pending_fallen_choices.push(FallenCutChoice { soldier_name: String::from("Kilo-9"), amount: 18_500 });
        let enc = encode_payroll(&st);
        let mut st2 = ModState::default();
        decode_payroll(&enc, &mut st2);
        assert_eq!(st2.skilled_associates.len(), 1);
        assert_eq!(st2.skilled_associates[0].codename, "Nova-01");
        assert_eq!(st2.pending_fallen_choices.len(), 1);
        assert_eq!(st2.pending_fallen_choices[0].amount, 18_500);
    }

    #[test]
    fn unpaid_crew_cuts_warn_at_3_days_and_walk_out_at_5_days() {
        let mut st = ModState::default();
        st.morale = 60;
        st.owed_crew_cuts = 4_000;
        st.owed_crew_since_min = 100;
        st.soldiers.push(crate::Soldier {
            id: 1,
            codename: String::from("Vega-01"),
            elite: false,
            combat: 6,
            stealth: 5,
            driving: 5,
            cut_pct: 12,
            model_hash: 0x1,
            look: Vec::new(),
            missions_done: 1,
            status: crate::SoldierStatus::Available,
            elite_ops: 0,
            pending_heist_cut: 0,
        });

        // Day 2: no warning yet.
        assert_eq!(step_unpaid_crew_cuts(&mut st, 100 + 2 * GAME_DAY_MIN), None);
        // Day 3: morale warning (-5), nobody walks out yet.
        let r3 = step_unpaid_crew_cuts(&mut st, 100 + 3 * GAME_DAY_MIN);
        assert_eq!(r3, Some((3, 5, None)));
        assert_eq!(st.morale, 55);
        assert_eq!(st.soldiers.len(), 1);
        // Same day repeat: idempotent.
        assert_eq!(step_unpaid_crew_cuts(&mut st, 100 + 3 * GAME_DAY_MIN + 60), None);
        // Day 5: morale drop + soldier walks out!
        let r5 = step_unpaid_crew_cuts(&mut st, 100 + 5 * GAME_DAY_MIN);
        assert_eq!(r5, Some((5, 5, Some(String::from("Soldier Vega-01")))));
        assert!(st.soldiers.is_empty());
    }

    #[test]
    fn lawyer_auto_bail_discounts_and_busted_60pct_refund() {
        // 50% bail slash, stacking with Family Fund (50% * 50% = 25%, floor $500).
        assert_eq!(effective_bail_cost(10_000, false, false), 10_000);
        assert_eq!(effective_bail_cost(10_000, false, true), 5_000);
        assert_eq!(effective_bail_cost(10_000, true, true), 2_500);
        assert_eq!(effective_bail_cost(0, true, true), 0, "max-security Prison Break captive stays unbailable");

        // 60% reduction in busted cash losses.
        assert_eq!(compute_busted_refund(10_000, 0, false), 0);
        assert_eq!(compute_busted_refund(10_000, 0, true), 6_000);
        assert_eq!(compute_busted_refund(12_000, 2_000, true), 6_000);

        // Auto-bail frees regular jailed soldiers at 50% off while SKIPPING Prison Break captive!
        let mut st = ModState::default();
        st.safe = 20_000;
        st.specialists.lawyer_hired = true;
        st.heist.prison_break_captive_id = Some(2);
        st.soldiers.push(crate::Soldier {
            id: 1,
            codename: String::from("Rico-01"),
            elite: false,
            combat: 6,
            stealth: 5,
            driving: 5,
            cut_pct: 12,
            model_hash: 0x1,
            look: Vec::new(),
            missions_done: 2,
            status: crate::SoldierStatus::Imprisoned { bail_cost: 8_000 },
            elite_ops: 0,
            pending_heist_cut: 0,
        });
        st.soldiers.push(crate::Soldier {
            id: 2,
            codename: String::from("Vex-07"),
            elite: true,
            combat: 9,
            stealth: 8,
            driving: 7,
            cut_pct: 15,
            model_hash: 0x2,
            look: Vec::new(),
            missions_done: 5,
            status: crate::SoldierStatus::Imprisoned { bail_cost: 0 },
            elite_ops: crate::heist::ELITE_OP_YACHT,
            pending_heist_cut: 0,
        });
        let freed = step_lawyer_auto_bail_pure(&mut st);
        assert_eq!(freed, alloc::vec![(String::from("Rico-01"), 4_000)]);
        assert_eq!(st.safe, 16_000);
        assert_eq!(st.soldiers[0].status, crate::SoldierStatus::Available);
        assert!(matches!(st.soldiers[1].status, crate::SoldierStatus::Imprisoned { bail_cost: 0 }));
    }

    #[test]
    fn emergency_launder_enforces_hard_daily_limit_and_resets_next_day() {
        let mut st = ModState::default();
        st.clock.minutes = 10 * GAME_DAY_MIN + 120; // Day 10
        st.dirty_cash = 500_000;
        st.safe = 0;

        assert_eq!(emergency_launder_remaining(&st), EMERGENCY_LAUNDER_MAX_CLEAN);
        // First wash takes up to $50K clean (full daily cap)
        let out1 = step_emergency_launder_pure(&mut st).expect("first emergency wash should succeed");
        assert_eq!(out1.boss_clean, EMERGENCY_LAUNDER_MAX_CLEAN);
        assert_eq!(st.safe, EMERGENCY_LAUNDER_MAX_CLEAN);
        assert_eq!(emergency_launder_remaining(&st), 0);

        // Second wash on the SAME day MUST be refused cleanly without touching dirty_cash or safe!
        let dirty_before = st.dirty_cash;
        let safe_before = st.safe;
        assert!(step_emergency_launder_pure(&mut st).is_err());
        assert_eq!(st.dirty_cash, dirty_before);
        assert_eq!(st.safe, safe_before);

        // Next in-game day (Day 11) resets the $50K allowance cleanly!
        st.clock.minutes = 11 * GAME_DAY_MIN + 60;
        assert_eq!(emergency_launder_remaining(&st), EMERGENCY_LAUNDER_MAX_CLEAN);
        let out2 = step_emergency_launder_pure(&mut st).expect("next day emergency wash should succeed");
        assert_eq!(out2.boss_clean, EMERGENCY_LAUNDER_MAX_CLEAN);

        // Encode/decode roundtrip
        let enc = encode_emergency_launder(11, 35_000);
        assert_eq!(decode_emergency_launder(&enc), (11, 35_000));
    }

    #[test]
    fn dirty_cop_passive_misinfo_fires_at_most_once_per_wanted_pursuit() {
        // 3-star pursuit out of LOS -> fires ONCE (3* -> 2*)
        assert_eq!(eval_dirty_cop_misinfo(true, true, 3, false, 0, true, false), (true, false));
        // Still wanted (3*) after already firing -> MUST NOT fire a second time!
        assert_eq!(eval_dirty_cop_misinfo(true, true, 3, true, 1, true, false), (false, false));
        // Escaped to 0 stars -> resets flag cleanly
        assert_eq!(eval_dirty_cop_misinfo(true, true, 0, true, 1, true, false), (false, true));
        // New pursuit (4* out of LOS, 1/2 used today) -> fires once again (4* -> 3*)!
        assert_eq!(eval_dirty_cop_misinfo(true, true, 4, false, 1, true, false), (true, false));
        // Hit daily cap (2/2 today) -> MUST NOT fire again until next day!
        assert_eq!(eval_dirty_cop_misinfo(true, true, 3, false, MAX_MISINFO_PER_DAY, true, false), (false, false));
        // Passive assist toggled OFF -> MUST NOT fire!
        assert_eq!(eval_dirty_cop_misinfo(true, false, 3, false, 0, true, false), (false, false));
        // Never fires on 1-2* (let the player have a chase!), never fires if in police/heli LOS, not hired, or 5-6 stars!
        assert_eq!(eval_dirty_cop_misinfo(true, true, 1, false, 0, true, false), (false, false));
        assert_eq!(eval_dirty_cop_misinfo(true, true, 2, false, 0, true, false), (false, false));
        assert_eq!(eval_dirty_cop_misinfo(true, true, 3, false, 0, true, true), (false, false));
        assert_eq!(eval_dirty_cop_misinfo(false, true, 3, false, 0, true, false), (false, false));
        assert_eq!(eval_dirty_cop_misinfo(true, true, 5, false, 0, true, false), (false, false));
    }

    #[test]
    fn politician_senator_armstrong_perks_6star_immunity_betrayal_and_rethreaten() {
        let mut st = ModState::default();
        let t0 = 10 * GAME_DAY_MIN;
        st.safe = 120_000;
        st.dirty_cash = 500_000;

        // Hidden & inactive before Operation Skyfall Part 2
        assert!(!st.specialists.politician_unlocked);
        assert!(!st.specialists.politician_perks_active());
        assert_eq!(cap_wanted_with_politician(&st.specialists, 6), 6);

        // Unlock & hire after Part 2 -> all 4 perks active!
        unlock_and_hire_politician(&mut st, t0);
        assert!(st.specialists.politician_perks_active());
        assert_eq!(cap_wanted_with_politician(&st.specialists, 6), 5); // 6-star immunity
        assert_eq!(st.specialists.apply_payout_bonus(100_000), 125_000); // +25% International/Syndicate payout
        assert_eq!(st.specialists.regular_op_odds_bonus(), 12); // +12% op odds
        assert_eq!(st.specialists.heist_odds_bonus(), 10); // +10% heist odds
        assert_eq!(st.specialists.apply_treasury_fee_cut(10), 7); // -3% Treasury & Customs Shield
        assert_eq!(st.specialists.apply_no_fly_casualty_cut(10), 6); // -35% No-Fly Interference casualties

        // Encode/decode persistence roundtrip
        let enc = st.specialists.encode();
        let dec = SpecialistsState::decode(&enc);
        assert_eq!(dec.politician_unlocked, true);
        assert_eq!(dec.politician_hired, true);
        assert_eq!(dec.politician_flipped, false);
        assert_eq!(dec.politician_payroll_due_min, t0 + WEEKLY_PAYROLL_MIN);

        // Day 5 / Day 6 / Day 7 warnings -> overdue Betrayal Flip!
        assert!(matches!(
            step_politician_weekly_payroll(&mut st, t0 + 5 * GAME_DAY_MIN + 60),
            Some(PoliticianPayrollEvent::WarnDay5 { .. })
        ));
        assert!(matches!(
            step_politician_weekly_payroll(&mut st, t0 + 6 * GAME_DAY_MIN + 60),
            Some(PoliticianPayrollEvent::WarnDay6 { .. })
        ));
        assert_eq!(
            step_politician_weekly_payroll(&mut st, t0 + 7 * GAME_DAY_MIN),
            Some(PoliticianPayrollEvent::OverdueGrace)
        );
        assert_eq!(
            step_politician_weekly_payroll(&mut st, t0 + 7 * GAME_DAY_MIN + POLITICIAN_OVERDUE_GRACE_MIN),
            Some(PoliticianPayrollEvent::BetrayalFlip)
        );
        // Perks revoked + 6-star immunity dropped!
        assert!(!st.specialists.politician_perks_active());
        assert!(st.specialists.politician_flipped);
        assert_eq!(cap_wanted_with_politician(&st.specialists, 6), 6);

        // Clean-money ONLY gate: dirty cash cannot pay Senator Armstrong
        st.safe = 10_000;
        assert!(pay_or_threaten_senator_pure(&mut st, t0 + 8 * GAME_DAY_MIN).is_err());

        // Pay $50K clean & Re-Threaten -> immediately restores ALL 4 perks without redoing heist!
        st.safe = 75_000;
        let was_flipped = pay_or_threaten_senator_pure(&mut st, t0 + 8 * GAME_DAY_MIN).expect("re-threaten should succeed");
        assert!(was_flipped);
        assert!(st.specialists.politician_perks_active());
        assert!(!st.specialists.politician_flipped);
        assert_eq!(st.safe, 25_000);
        assert_eq!(cap_wanted_with_politician(&st.specialists, 6), 5);
    }
}
