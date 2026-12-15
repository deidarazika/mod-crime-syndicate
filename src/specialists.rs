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

pub(crate) const MAX_INBOX: usize = 16;

/// Retainer / bribe / service fees.
pub(crate) const COST_HIRE_HACKER: u32 = 250_000;
pub(crate) const COST_HIRE_SOVIET: u32 = 350_000;
pub(crate) const COST_BRIBE_DIRTY_COP: u32 = 150_000;
pub(crate) const COST_CLEAR_WANTED: u32 = 5_000;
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

/// Dirty Cop trigger probability (%) on Armored Convoy Hit resolution.
pub(crate) const DIRTY_COP_CONVOY_CHANCE_PCT: u32 = 18;
/// Cooldown between manual Clear Wanted calls (ms).
pub(crate) const CLEAR_WANTED_COOLDOWN_MS: u64 = 45_000;
/// Passive Police Misinformation interval (ms).
pub(crate) const MISINFO_INTERVAL_MS: u64 = 35_000;
/// Radius within which living police officers are checked for direct line-of-sight.
pub(crate) const POLICE_LOS_RADIUS_M: f32 = 85.0;
/// Prison Break bonus granted by having the Dirty Cop on payroll (persisted for v0.6.1).
pub(crate) const DIRTY_COP_PRISON_BREAK_BONUS_PCT: u8 = 15;

/// Verified GTA VI 1.0.2.1 ped model hashes for the Dirty Cop roadside cruiser encounter.
pub(crate) const DIRTY_COP_MODEL: u64 = 0xDFD6_736E_AE43_BE37;    // cs_dirtycop_01
pub(crate) const DIRTY_COP_FALLBACK: u64 = 0x38F7_2C47_5916_5F35; // s_m_m_dirtycops_00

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
    pub(crate) last_clear_wanted_ms: u64,
    pub(crate) last_misinfo_ms: u64,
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
        format!(
            "{flags}|{}|{}|{}",
            self.prison_break_bonus_pct, self.last_launder_min, self.last_passive_min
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
            prison_break_bonus_pct: if dirty_cop_hired { pbb.max(DIRTY_COP_PRISON_BREAK_BONUS_PCT) } else { pbb },
            last_launder_min,
            last_passive_min,
            last_clear_wanted_ms: 0,
            last_misinfo_ms: 0,
        }
    }

    pub(crate) fn hired_count(&self) -> usize {
        self.hacker_hired as usize
            + self.soviet_hired as usize
            + self.dirty_cop_hired as usize
            + self.accountant_hired as usize
            + self.lawyer_hired as usize
    }

    /// The Hacker cuts heist prep durations by 35% (floor 360 game min = 6 h).
    pub(crate) fn apply_prep_duration(&self, base_min: u64) -> u64 {
        if self.hacker_hired && base_min > 0 {
            ((base_min * 65) / 100).max(360)
        } else {
            base_min
        }
    }

    /// The Hacker boosts mission & heist payouts by +10%.
    pub(crate) fn apply_payout_bonus(&self, base_cash: u32) -> u32 {
        if self.hacker_hired {
            ((base_cash as u64 * 110) / 100) as u32
        } else {
            base_cash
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

    /// Odds bonus for High-Risk Ops (+8% with The Soviet Connection).
    pub(crate) fn heist_odds_bonus(&self) -> i32 {
        if self.soviet_hired { 8 } else { 0 }
    }

    /// Odds bonus for regular operations (+5% with The Soviet Connection).
    pub(crate) fn regular_op_odds_bonus(&self) -> i32 {
        if self.soviet_hired { 5 } else { 0 }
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
        }
    }

    pub(crate) fn button_label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::HireHacker => "Hire Hacker ($250K)",
            Self::HireSoviet => "Hire Viktor ($350K)",
            Self::TrackDirtyCop => "Set Waypoint",
            Self::BribeDirtyCop => "Pay Hush Money ($150K)",
            Self::ClearWanted => "Call Clear Wanted ($5K)",
            Self::OpenHeists => "Open Heists",
            Self::HireAccountant => "Hire Elena ($300K)",
            Self::HireLawyer => "Hire Mercer ($200K)",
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
            if m.unread { 1 } else { 0 },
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
            let unread = it.next()? == "1";
            let action = MsgAction::from_u8(it.next()?.parse::<u8>().ok()?);
            let body = String::from(it.next()?);
            Some(InboxMessage { id, sender, role, time_str, body, unread, action })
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
            body: body.into(),
            unread: true,
            action,
        },
    );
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
    pub(crate) at: Vec3,
    pub(crate) heading: f32,
    pub(crate) cruiser: Option<ScriptHandle>,
    pub(crate) officer: Option<ScriptHandle>,
    pub(crate) blip: Option<Blip>,
    pub(crate) spawned_ms: u64,
    pub(crate) settled: bool,
    pub(crate) confronted: bool,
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
}

impl VisibleSpecialists {
    pub(crate) fn count(self) -> usize {
        self.hacker as usize
            + self.soviet as usize
            + self.dirty_cop as usize
            + self.accountant as usize
            + self.lawyer as usize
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

/// Starts the Dirty Cop roadside cruiser encounter (either from Convoy Hit 18% roll or Debug trigger).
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

    // Pick a roadside spot 160–260 m away (fallback 90 m ahead if no road node found).
    let mut spot = me_pos + Vec3::new(140.0, 60.0, 0.0);
    let mut heading = 0.0f32;
    for angle_i in 0..8 {
        let ang = angle_i as f32 * (core::f32::consts::TAU / 8.0) + 0.35;
        let (sa, ca) = crate::heist::sin_cos(ang);
        let probe = Vec3::new(
            me_pos.x + ca * 210.0,
            me_pos.y + sa * 210.0,
            me_pos.z,
        );
        if let Some((node, h)) = natives::road_node_near(g, probe) {
            let d = node.distance(me_pos);
            if (90.0..=360.0).contains(&d) {
                spot = node;
                heading = h;
                break;
            }
        }
    }

    let blip = g.add_blip(BlipType::OBJECTIVE, spot).ok().map(|b| {
        let _ = g.set_blip_style(b, BlipType::YELLOW, true);
        let _ = g.set_blip_name(b, "Dirty Cop (Convoy Incident)");
        b
    });
    st.specialists.dirty_cop_unlocked = true;
    st.auto_open_inbox = true;
    st.dirty_cop_encounter = Some(DirtyCopEncounter {
        at: spot,
        heading,
        cruiser: None,
        officer: None,
        blip,
        spawned_ms: 0,
        settled: false,
        confronted: false,
    });

    push_inbox(
        st,
        soldier_name,
        0,
        format!(
            "BOSS! Cops pulled over our convoy truck! One crooked sergeant (Sgt. Kovacs) has the manifest and says he won't file it if you bring {} to his cruiser right now!",
            fmt_money(COST_BRIBE_DIRTY_COP as u64)
        ),
        MsgAction::TrackDirtyCop,
    );
    st.push_log(format!(
        "[SPECIALIST] Dirty Cop incident! {soldier_name} texted from ({:.0},{:.0}) — pay {} hush money",
        spot.x, spot.y, fmt_money(COST_BRIBE_DIRTY_COP as u64)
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
        return crate::cs_notify(g, "Sgt. Kovacs (Dirty Cop) is already permanently on your payroll.");
    }
    if !st.specialists.dirty_cop_unlocked && st.dirty_cop_encounter.is_none() && !st.heist.force_unlocked {
        drop(st);
        return crate::cs_notify(g, "The Dirty Cop appears during an Armored Convoy Hit incident (or via Debug).");
    }
    // If the roadside encounter is active, require being nearby (<= 25 m) unless force-unlocked.
    if let Some(ref enc) = st.dirty_cop_encounter {
        let near = g
            .player()
            .ok()
            .and_then(|p| p.position().ok())
            .is_some_and(|p| p.distance(enc.at) <= 25.0);
        if !near && !st.heist.force_unlocked {
            let at = enc.at;
            drop(st);
            let _ = g.set_waypoint(at);
            return crate::cs_notify(g, "Meet Sgt. Kovacs at the marked police cruiser first (waypoint set)!");
        }
    }
    if let Err(msg) = empire::spend(g, &mut st, COST_BRIBE_DIRTY_COP) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.specialists.dirty_cop_unlocked = true;
    st.specialists.dirty_cop_hired = true;
    st.specialists.prison_break_bonus_pct = DIRTY_COP_PRISON_BREAK_BONUS_PCT;

    // Have Sgt. Kovacs deliver his confirmation line in Specialist violet before clearing the scene!
    if let Some(ref enc) = st.dirty_cop_encounter {
        if let Some(op) = enc.officer.and_then(|h| g.ped_from_handle(h)) {
            let speech_on = st.speech;
            let mut talk = core::mem::take(&mut st.talk);
            talk::say_coordinated_role(
                g,
                &mut talk,
                speech_on,
                &op,
                "Sgt. Kovacs",
                "Pleasure doing business, boss. Evidence is shredded. Break line of sight and call me anytime to wipe your wanted level.",
                SpeakerRole::Specialist,
                Priority::High,
                Mode::Auto,
                true,
            );
            st.talk = talk;
        }
    }
    cleanup_dirty_cop(g, &mut st.dirty_cop_encounter);

    push_inbox(
        &mut st,
        "Sgt. Kovacs",
        2,
        "I'm on payroll. Call me anytime to clear up to 6 stars ($5K — just break police line of sight first). I'll also feed dispatch bad leads and hold +15% inside help for prison breaks.",
        MsgAction::ClearWanted,
    );
    st.push_log(format!(
        "[SPECIALIST] Sgt. Kovacs (Dirty Cop) on permanent payroll ({})! Clear Wanted + Misinformation + +15% Prison Break",
        fmt_money(COST_BRIBE_DIRTY_COP as u64)
    ));
    save_store(g, &st);
    drop(st);
    crate::cs_notify(g, "Sgt. Kovacs is on payroll! Clear Wanted Call, Police Misinformation & +15% Prison Break unlocked.")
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
    let mut st = state.borrow_mut();
    if st.dirty_cash == 0 {
        drop(st);
        return crate::cs_notify(g, "No Dirty Cash in the Vault to launder right now.");
    }
    let rem_cap = vault_daily_remaining(&mut st);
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
    let cut_pct = st
        .properties
        .effective_launder_cut_pct(st.specialists.accountant_hired);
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
    let cut_pct = st.properties.effective_launder_cut_pct(true);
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

/// Checks if ANY living cop/SWAT/army ped within `POLICE_LOS_RADIUS_M` has unobstructed line of sight
/// to the player (`g.peds_near` + `g.raycast`).
pub(crate) fn has_police_los(g: &Game<'_>, me: &Ped<'_>, me_pos: Vec3) -> bool {
    let cop_grp = joaat("COP");
    let army_grp = joaat("ARMY");
    let me_h = me.handle().ok();
    let me_eye = me_pos + Vec3::new(0.0, 0.0, 1.35);
    let hits = Hits::MAP | Hits::VEHICLES | Hits::OBJECTS;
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
        if d <= 12.0 {
            return true;
        }
        let cop_eye = cp + Vec3::new(0.0, 0.0, 1.45);
        // If raycast returns None (nothing solid blocking between cop eye and player eye), cop sees us!
        let blocked = g.raycast(cop_eye, me_eye, hits, Some(&p.entity())).ok().flatten().is_some();
        if !blocked {
            return true;
        }
    }
    false
}

/// Manual Specialist call: clears up to 6 wanted stars for `$5,000` when NO cop has direct LOS!
pub(crate) fn call_clear_wanted(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let me_pos = me.position()?;
    let wanted = me.wanted_level().unwrap_or(0);
    let now = g.now_ms();
    let cop_los = if wanted > 0 { has_police_los(g, &me, me_pos) } else { false };

    let mut st = state.borrow_mut();
    if let Err(msg) = can_clear_wanted(
        st.specialists.dirty_cop_hired,
        wanted,
        cop_los,
        now,
        st.specialists.last_clear_wanted_ms,
    ) {
        drop(st);
        return crate::cs_notify(g, msg);
    }
    if let Err(msg) = empire::spend(g, &mut st, COST_CLEAR_WANTED) {
        drop(st);
        return crate::cs_notify(g, &msg);
    }
    st.specialists.last_clear_wanted_ms = now;
    st.push_log(format!(
        "[SPECIALIST] Sgt. Kovacs wiped {wanted}-star wanted level ({})",
        fmt_money(COST_CLEAR_WANTED as u64)
    ));
    save_store(g, &st);
    drop(st);

    let _ = me.clear_wanted_level();
    let _ = crate::cs_subtitle(g, "Sgt. Kovacs: APB killed and units rerouted across town. You're clean, boss.", 4_200);
    crate::cs_notify(g, &format!("Sgt. Kovacs cleared your {wanted}-star wanted level ({}).", fmt_money(COST_CLEAR_WANTED as u64)))
}

// -------------------------------------------------------------------------------------------------
// 1 Hz Tick: Roadside Dirty Cop Encounter + Passive Police Misinformation
// -------------------------------------------------------------------------------------------------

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

    // 1. Passive Police Misinformation: when Dirty Cop is on payroll & player has 1-3 stars out of LOS,
    //    periodically shave 1 star by feeding dispatch bogus sightings!
    if st.specialists.dirty_cop_hired
        && now.saturating_sub(st.specialists.last_misinfo_ms) >= MISINFO_INTERVAL_MS
    {
        let wanted = me.wanted_level().unwrap_or(0);
        if (1..=3).contains(&wanted) && !has_police_los(g, &me, me_pos) {
            st.specialists.last_misinfo_ms = now;
            let next_lvl = wanted.saturating_sub(1);
            if next_lvl == 0 {
                let _ = me.clear_wanted_level();
            } else {
                let _ = me.set_wanted_level(next_lvl);
            }
            st.push_log(format!(
                "[SPECIALIST] Police Misinformation: Sgt. Kovacs cut heat {wanted}* -> {next_lvl}*"
            ));
            let _ = crate::cs_subtitle(
                g,
                "Sgt. Kovacs: Fed dispatch a bogus sighting two districts over. Heat's dropping.",
                3_600,
            );
        }
    }

    // 2. Active Dirty Cop roadside cruiser encounter.
    let Some(mut enc) = st.dirty_cop_encounter.take() else { return };
    let dist = me_pos.distance(enc.at);
    if dist <= 160.0 {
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
        // Spawn lone Dirty Cop beside the cruiser.
        if enc.officer.is_none() {
            let dm = Model::from_hash(DIRTY_COP_MODEL);
            let fb = Model::from_hash(DIRTY_COP_FALLBACK);
            let _ = g.request_model(dm);
            let _ = g.request_model(fb);
            let chosen = if g.is_model_loaded(dm).unwrap_or(false) {
                Some(dm)
            } else if g.is_model_loaded(fb).unwrap_or(false) {
                Some(fb)
            } else {
                None
            };
            if let Some(pm) = chosen {
                let off = enc.at + Vec3::new(2.8, 0.5, 0.2);
                if let Ok(p) = g.spawn_ped(pm, off, enc.heading + 1.5) {
                    crate::make_crew(g, &p);
                    natives::keep_calm(g, &p);
                    enc.officer = p.handle().ok();
                }
            }
        }
        if !enc.settled && enc.cruiser.is_some() && now.saturating_sub(enc.spawned_ms) >= 1_500 {
            if let Some(v) = enc.cruiser.and_then(|h| g.vehicle_from_handle(h)) {
                let _ = natives::on_ground_properly(g, &v);
                let _ = v.set_engine_on(true, true, false);
                enc.settled = true;
            }
        }
        // Confrontation when walking within 10 m of Sgt. Kovacs!
        if !enc.confronted && dist <= 10.0 {
            enc.confronted = true;
            if let Some(op) = enc.officer.and_then(|h| g.ped_from_handle(h)) {
                let speech_on = st.speech;
                let mut talk = core::mem::take(&mut st.talk);
                talk::say_coordinated_role(
                    g,
                    &mut talk,
                    speech_on,
                    &op,
                    "Sgt. Kovacs",
                    "Your crew dropped the ball, boss. $150K puts me on your payroll for good — no report, clean heat, and I owe you inside help.",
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
                    "Standing right here by the cruiser. Tap below to wire {} hush money and put me on permanent payroll.",
                    fmt_money(COST_BRIBE_DIRTY_COP as u64)
                ),
                MsgAction::BribeDirtyCop,
            );
            crate::cs_notify_or_defer(
                g,
                st,
                format!(
                    "Met Sgt. Kovacs! Open SYNDICATE OS > Msgs (or Specialists menu) to pay {} hush money.",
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
            last_clear_wanted_ms: 0,
            last_misinfo_ms: 0,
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
}
