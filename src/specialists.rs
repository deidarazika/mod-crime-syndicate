//! v0.6.0: SYNDICATE OS `Messages` Inbox + First 3 High-Profile Specialists:
//! 1. **The Hacker** (unlocked on Yacht Heist win; -35% heist prep time, +10% op/heist payouts)
//! 2. **The Soviet Connection** (unlocked on Jet Heist win; -40% Elite training time, -35% Elite
//!    training cost, +8% heist odds, +5% regular op odds)
//! 3. **The Dirty Cop on Payroll** (18% chance on Armored Convoy Hits + Debug trigger; roadside
//!    cruiser hush-money incident -> unlocks Clear Wanted Call up to 6 stars when zero cops have
//!    direct LOS, passive Police Misinformation, and +15% Prison Break bonus for v0.6.1!).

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

pub(crate) const MAX_INBOX: usize = 16;

/// Retainer / bribe / service fees.
pub(crate) const COST_HIRE_HACKER: u32 = 250_000;
pub(crate) const COST_HIRE_SOVIET: u32 = 350_000;
pub(crate) const COST_BRIBE_DIRTY_COP: u32 = 150_000;
pub(crate) const COST_CLEAR_WANTED: u32 = 5_000;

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
    pub(crate) prison_break_bonus_pct: u8,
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
        format!("{flags}|{}", self.prison_break_bonus_pct)
    }

    pub(crate) fn decode(s: &str) -> Self {
        let mut it = s.split('|');
        let flags = it.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let dirty_cop_hired = flags & (1 << 5) != 0;
        let pbb = it
            .next()
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(if dirty_cop_hired { DIRTY_COP_PRISON_BREAK_BONUS_PCT } else { 0 });
        Self {
            hacker_unlocked: flags & (1 << 0) != 0,
            hacker_hired: flags & (1 << 1) != 0,
            soviet_unlocked: flags & (1 << 2) != 0,
            soviet_hired: flags & (1 << 3) != 0,
            dirty_cop_unlocked: flags & (1 << 4) != 0,
            dirty_cop_hired,
            prison_break_bonus_pct: if dirty_cop_hired { pbb.max(DIRTY_COP_PRISON_BREAK_BONUS_PCT) } else { pbb },
            last_clear_wanted_ms: 0,
            last_misinfo_ms: 0,
        }
    }

    pub(crate) fn hired_count(&self) -> usize {
        self.hacker_hired as usize + self.soviet_hired as usize + self.dirty_cop_hired as usize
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

/// v0.6.2: Pure spoiler-free visibility flags `(hacker, soviet, dirty_cop)`.
/// Locked/unmet specialists stay 100% hidden until their unlock condition or emergent crisis fires.
/// Note: Dirty Cop stays hidden even when `force_unlocked` is set for heist testing — only a real
/// Convoy Hit incident or explicit Debug Dirty Cop trigger reveals Sgt. Kovacs!
pub(crate) fn visible_specialists(st: &ModState) -> (bool, bool, bool) {
    let sp = &st.specialists;
    let hacker = sp.hacker_unlocked || sp.hacker_hired || st.heist.yacht_owned || st.heist.force_unlocked;
    let soviet = sp.soviet_unlocked || sp.soviet_hired || st.heist.jet_owned || st.heist.force_unlocked;
    let cop = sp.dirty_cop_unlocked || sp.dirty_cop_hired || st.dirty_cop_encounter.is_some();
    (hacker, soviet, cop)
}

/// v0.6.2: Existing-save backfill called on `load_store`: if the player already beat the Yacht
/// Heist (`yacht_owned`) or Military Jet Heist (`jet_owned`) on an older save, immediately unlock
/// The Hacker / The Soviet Connection and deliver their intro message (idempotent, never touches
/// the emergent Dirty Cop).
pub(crate) fn reconcile_unlocked_specialists(st: &mut ModState) {
    if st.heist.yacht_owned && !st.specialists.hacker_unlocked {
        on_yacht_heist_won(st);
    }
    if st.heist.jet_owned && !st.specialists.soviet_unlocked {
        on_jet_heist_won(st);
    }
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
            prison_break_bonus_pct: 15,
            last_clear_wanted_ms: 0,
            last_misinfo_ms: 0,
        };
        let enc = s.encode();
        let dec = SpecialistsState::decode(&enc);
        assert_eq!(dec, s);
        assert_eq!(dec.hired_count(), 3);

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

        // Once emergent Dirty Cop unlocks, all 3 become visible.
        st.specialists.dirty_cop_unlocked = true;
        assert_eq!(visible_specialists(&st), (true, true, true));
    }
}
