//! v1.0.0-beta.35: Papergram (SYNDICATE OS chats, design by deidarazika).
//!
//! - Every inbox message belongs to one contact thread (`THREADS`), each keeps its last
//!   `THREAD_CAP` messages (saved with the inbox). The phone gets thread summaries; only the open
//!   thread's messages are sent (`open_thread`), so the state push stays small.
//! - Two reply choices per chat (`replies`): a short line the boss "says" (saved as an outgoing
//!   message, role `ROLE_ME`) plus, for some, an existing phone action.
//! - Avatars: soldiers get a tile from the 16-soldier sheet matching their model's gender, picked by a
//!   stable hash of the soldier id; managers a tile from the 16-manager sheet by id. "Change face"
//!   saves an override (`syndicate.faces`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::specialists::{self, InboxMessage, MsgAction};
use crate::{mix64, ModState};

/// Contact threads, in a fixed order (the page addresses them by index).
pub(crate) const THREADS: [&str; 12] =
    ["managers", "squads", "urgent", "kovacs", "elena", "leek", "viktor", "mercer", "armstrong", "unknown", "other", "drivers"];
pub(crate) const T_MANAGERS: usize = 0;
pub(crate) const T_SQUADS: usize = 1;
pub(crate) const T_URGENT: usize = 2;
pub(crate) const T_UNKNOWN: usize = 9;
pub(crate) const T_OTHER: usize = 10;
pub(crate) const T_DRIVERS: usize = 11;
/// Shown names per thread.
pub(crate) const THREAD_NAMES: [&str; 12] = [
    "Managers",
    "Squads",
    "Operations Desk",
    "Sgt. Kovacs",
    "Elena Vance",
    "C. Leek",
    "Viktor",
    "Saul 'Slick' Mercer",
    "Sen. Armstrong",
    "Unknown number",
    "Syndicate",
    "Drivers",
];
/// Named Turbo drivers (matches `empire::specialist_for_garage_item` / `GARAGE` order).
pub(crate) const DRIVER_NAMES: [&str; 5] = ["Carmen", "Marco", "Rico", "Morales", "Vega"];
/// Each driver's favorite vehicle index in `empire::GARAGE`:
/// Carmen -> 0 (Caracara 4x4), Marco -> 2 (Baller ST-D), Rico -> 3 ('96 Infernus),
/// Morales -> 4 (Speeder 700 GT), Vega -> 5 (SuperVolito).
pub(crate) const DRIVER_FAV_GARAGE: [usize; 5] = [0, 2, 3, 4, 5];
pub(crate) const ROLE_DRIVER_BASE: u8 = 20;
pub(crate) const ACT_DRIVER_SUMMON: &str = "driver_summon";

pub(crate) fn driver_fav_garage_idx(drv: usize) -> usize {
    DRIVER_FAV_GARAGE[drv.min(DRIVER_FAV_GARAGE.len() - 1)]
}

/// All `empire::GARAGE` indices assigned to each driver (favorite first).
pub(crate) fn driver_garage_items(drv: usize) -> &'static [usize] {
    match drv {
        0 => &[0, 1, 11, 13, 14], // Carmen (fav: Caracara 4x4)
        1 => &[2],                // Marco (fav: Baller ST-D)
        2 => &[3, 7, 10, 12],     // Rico (fav: '96 Infernus)
        3 => &[4],                // Morales (fav: Speeder 700 GT)
        4 => &[5, 6, 8, 9],       // Vega (fav: SuperVolito)
        _ => &[],
    }
}

/// True when the player owns at least one vehicle assigned to `drv`.
pub(crate) fn driver_owned(garage_mask: u32, drv: usize) -> bool {
    driver_garage_items(drv).iter().any(|&i| crate::empire::garage_owned(garage_mask, i))
}

/// Returns the driver's favorite vehicle if owned, else their first owned assigned vehicle,
/// else `None` — prevents texting a driver from unexpectedly buying an unowned vehicle.
pub(crate) fn driver_owned_summon_idx(garage_mask: u32, drv: usize) -> Option<usize> {
    let fav = driver_fav_garage_idx(drv);
    if crate::empire::garage_owned(garage_mask, fav) {
        return Some(fav);
    }
    driver_garage_items(drv).iter().copied().find(|&i| crate::empire::garage_owned(garage_mask, i))
}

fn is_driver_role(role: u8) -> bool {
    (ROLE_DRIVER_BASE..ROLE_DRIVER_BASE + DRIVER_NAMES.len() as u8).contains(&role)
}
/// Messages kept per thread.
pub(crate) const THREAD_CAP: usize = 30;
/// Outgoing message (the boss's reply); `sender` holds the thread key.
pub(crate) const ROLE_ME: u8 = 3;
pub(crate) const UNKNOWN_SENDER: &str = "Unknown number";

/// v1.0.0-beta.43: crew messages from squad N > 0 use role `ROLE_SQUAD_BASE + N` (role 0 stays
/// Alpha, so old saves keep their history); the boss's squad replies use thread key "squads:N".
pub(crate) const ROLE_SQUAD_BASE: u8 = 10;

fn is_squad_role(role: u8) -> bool {
    (ROLE_SQUAD_BASE..ROLE_SQUAD_BASE + crate::MAX_SQUADS as u8).contains(&role)
}

/// Which thread a message belongs to.
pub(crate) fn thread_of(m: &InboxMessage) -> usize {
    if m.role == ROLE_ME {
        if m.sender.starts_with("squads:") {
            return T_SQUADS;
        }
        if m.sender.starts_with("drivers:") {
            return T_DRIVERS;
        }
        return THREADS.iter().position(|k| *k == m.sender).unwrap_or(T_OTHER);
    }
    if is_squad_role(m.role) {
        return T_SQUADS;
    }
    if is_driver_role(m.role) {
        return T_DRIVERS;
    }
    let s = m.sender.as_str();
    if s == "Operations Desk" {
        return T_URGENT;
    }
    if s == UNKNOWN_SENDER {
        return T_UNKNOWN;
    }
    match m.role {
        1 => return T_MANAGERS,
        0 => return T_SQUADS,
        _ => {}
    }
    let has = |n: &str| s.contains(n);
    if has("Kovacs") {
        3
    } else if has("Elena") || has("Accountant") {
        4
    } else if has("Leek") || has("Hacker") {
        5
    } else if has("Viktor") || has("Soviet") {
        6
    } else if has("Mercer") || has("Lawyer") {
        7
    } else if has("Armstrong") || has("Senator") {
        8
    } else if has("Manager") {
        T_MANAGERS
    } else {
        T_OTHER
    }
}

/// The squad (0 = Alpha) a Squads-thread message belongs to; 0 for every other thread.
pub(crate) fn squad_of(m: &InboxMessage) -> usize {
    if m.role == ROLE_ME {
        if let Some(n) = m.sender.strip_prefix("squads:").and_then(|n| n.parse::<usize>().ok()) {
            return n;
        }
        if let Some(n) = m.sender.strip_prefix("drivers:").and_then(|n| n.parse::<usize>().ok()) {
            return n;
        }
        return 0;
    }
    if is_squad_role(m.role) {
        return (m.role - ROLE_SQUAD_BASE) as usize;
    }
    if is_driver_role(m.role) {
        return (m.role - ROLE_DRIVER_BASE) as usize;
    }
    0
}

/// Role for a crew message from squad `sq`.
pub(crate) fn squad_role(sq: usize) -> u8 {
    if sq == 0 || sq >= crate::MAX_SQUADS {
        0
    } else {
        ROLE_SQUAD_BASE + sq as u8
    }
}

/// Role for a crew message sent by the soldier called `name` (their squad's role).
pub(crate) fn squad_role_for_soldier(st: &ModState, name: &str) -> u8 {
    squad_role(st.soldiers.iter().position(|s| s.codename == name).map_or(0, |i| i / crate::SQUAD_SIZE))
}

/// One conversation: a thread, and for Squads one squad's history.
fn in_conv(m: &InboxMessage, thread: usize, sq: usize) -> bool {
    thread_of(m) == thread && ((thread != T_SQUADS && thread != T_DRIVERS) || squad_of(m) == sq)
}

/// Keeps at most `THREAD_CAP` messages in `thread` (the inbox is newest first).
pub(crate) fn cap_thread(inbox: &mut Vec<InboxMessage>, thread: usize) {
    let mut seen = 0usize;
    inbox.retain(|m| {
        if thread_of(m) != thread {
            return true;
        }
        seen += 1;
        seen <= THREAD_CAP
    });
}

pub(crate) fn thread_unread(st: &ModState, thread: usize) -> usize {
    st.inbox.iter().filter(|m| m.unread && thread_of(m) == thread).count()
}

/// Marks one thread read; true when something changed.
pub(crate) fn mark_thread_read(st: &mut ModState, thread: usize) -> bool {
    let mut changed = false;
    for m in st.inbox.iter_mut().filter(|m| thread_of(m) == thread) {
        if m.unread {
            m.unread = false;
            changed = true;
        }
    }
    changed
}

/// The boss's reply, saved in the thread (Squads: in squad `sq`'s history).
pub(crate) fn push_reply(st: &mut ModState, thread: usize, sq: usize, text: &str) {
    let (hh, mm) = st.clock.last_hm.unwrap_or((12, 0));
    let id = st.next_msg_id.max(1);
    st.next_msg_id = id.saturating_add(1);
    st.inbox.insert(
        0,
        InboxMessage {
            id,
            sender: if thread == T_SQUADS && sq > 0 {
                format!("squads:{sq}")
            } else if thread == T_DRIVERS {
                format!("drivers:{}", sq.min(DRIVER_NAMES.len() - 1))
            } else {
                String::from(THREADS[thread.min(THREADS.len() - 1)])
            },
            role: ROLE_ME,
            time_str: format!("{hh:02}:{mm:02}"),
            body: String::from(text),
            unread: false,
            action: MsgAction::None,
            answer: false,
        },
    );
    cap_thread(&mut st.inbox, thread);
}

// ---------------------------------------------------------------------------------------------
// Replies (v1.0.0-beta.43, deidarazika's rules)
//
// - A reply is spent once the boss has said it: it comes back only when the contact writes again
//   (`awaiting_reply`). Replies used often (call backup, status report, clear stars, bail all,
//   the breakout choices) are `always` and only follow the situation (`offered`).
// - Every reply gets an answer from the contact, from the real game state (`answer`), unless the
//   action it ran already wrote one.
// - A message button shows only on the newest message carrying it, and a paid demand (or a reply
//   that settles it) takes it off until the next demand (`settle`).
// ---------------------------------------------------------------------------------------------

/// One reply choice: a line the boss "says", plus an existing phone action or "".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reply {
    pub(crate) text: &'static str,
    pub(crate) act: &'static str,
    /// Used often: stays after use. Every other reply is spent until the contact writes again.
    pub(crate) always: bool,
    /// Offered in the current situation (e.g. the pay line only while a demand is open).
    pub(crate) offered: bool,
    /// The message button this reply settles (taken off the thread's messages).
    pub(crate) settles: MsgAction,
}

const fn once(text: &'static str, act: &'static str) -> Reply {
    Reply { text, act, always: false, offered: true, settles: MsgAction::None }
}

const fn always(text: &'static str, act: &'static str) -> Reply {
    Reply { text, act, always: true, offered: true, settles: MsgAction::None }
}

/// Squads: the squad answers with its status (no phone action).
pub(crate) const ACT_SQUAD_STATUS: &str = "squad_status";
/// Operations Desk: strike crews break the Elites out one at a time (`heist::action_prison_auto`).
pub(crate) const ACT_PRISON_AUTO: &str = "prison_auto";
pub(crate) const ACT_PRISON_LEAD: &str = "prison_lead_live";

/// Soldiers held in the max-security pen (bail 0), the current Prison Break captive first.
pub(crate) fn pen_captives(st: &ModState) -> Vec<u32> {
    let mut v: Vec<u32> = st
        .soldiers
        .iter()
        .filter(|s| matches!(s.status, crate::SoldierStatus::Imprisoned { bail_cost: 0 }))
        .map(|s| s.id)
        .collect();
    if let Some(cid) = st.heist.prison_break_captive_id {
        if let Some(i) = v.iter().position(|&id| id == cid) {
            let c = v.remove(i);
            v.insert(0, c);
        }
    }
    v
}

/// Elites waiting for a breakout (at least 1 while a Prison Break is open).
pub(crate) fn pen_count(st: &ModState) -> usize {
    if !st.heist.prison_break_available {
        return 0;
    }
    pen_captives(st).len().max(1)
}

pub(crate) fn prison_strike_running(st: &ModState) -> bool {
    st.heist.active_op.as_ref().is_some_and(|a| a.op == crate::heist::HighRiskOp::PrisonBreak)
}

/// A breakout choice is being carried out (strike crews running, or the boss leading one).
pub(crate) fn prison_busy(st: &ModState) -> bool {
    st.prison_auto || prison_strike_running(st) || st.prison_break_scene.is_some()
}

/// The urgent Home notification: Elites are inside and no breakout choice is running.
pub(crate) fn urgent_note(st: &ModState) -> bool {
    pen_count(st) > 0 && !prison_busy(st)
}

fn open_demand(st: &ModState, thread: usize, act: MsgAction) -> bool {
    st.inbox.iter().any(|m| thread_of(m) == thread && m.action == act)
}

/// A message button still makes sense (no Hire button once hired, no bribe once on payroll).
pub(crate) fn action_still_valid(st: &ModState, act: MsgAction) -> bool {
    let sp = &st.specialists;
    match act {
        MsgAction::HireHacker => !sp.hacker_hired,
        MsgAction::HireSoviet => !sp.soviet_hired,
        MsgAction::HireAccountant => !sp.accountant_hired,
        MsgAction::HireLawyer => !sp.lawyer_hired,
        MsgAction::TrackDirtyCop | MsgAction::BribeDirtyCop => !sp.dirty_cop_hired,
        MsgAction::PayKovacsBribe | MsgAction::ClearWanted => sp.dirty_cop_hired,
        _ => true,
    }
}

/// Every reply choice of a thread, in a fixed order (the phone sends the index back).
/// Lines are drafts for deidarazika to edit.
pub(crate) fn replies(st: &ModState, thread: usize) -> Vec<Reply> {
    let sp = &st.specialists;
    match thread {
        T_MANAGERS => {
            let latest = st.inbox.iter().find(|m| thread_of(m) == T_MANAGERS).map(|m| m.body.as_str()).unwrap_or("");
            if latest.contains("Operation Skyfall") {
                alloc::vec![
                    once("We're hitting Mile Zero.", ""),
                    once("Brief me in person.", ""),
                    once("Hold off for now.", ""),
                ]
            } else if latest.contains("Operation Clear Sky") || latest.contains("Debt Ceiling") {
                alloc::vec![
                    once("Let's burn that satellite.", ""),
                    once("Send the SUV.", ""),
                    once("Not yet.", ""),
                ]
            } else {
                alloc::vec![once("Keep it clean.", ""), once("Send me the numbers.", "")]
            }
        }
        T_SQUADS => alloc::vec![always("Get over here.", "call_backup"), always("Status report.", ACT_SQUAD_STATUS)],
        T_URGENT => {
            let n = pen_count(st);
            let text = if n > 1 { "Send the boys to get them." } else { "Send the boys to go get him." };
            alloc::vec![
                Reply { offered: n > 0 && !st.prison_auto && !prison_strike_running(st), ..always(text, ACT_PRISON_AUTO) },
                Reply { offered: n > 0 && st.prison_break_scene.is_none(), ..always("Call my SUV. I'll do it myself.", ACT_PRISON_LEAD) },
            ]
        }
        3 if sp.dirty_cop_hired => {
            let due = open_demand(st, 3, MsgAction::PayKovacsBribe);
            alloc::vec![
                Reply { offered: due, settles: MsgAction::PayKovacsBribe, ..once("Relax, Kovacs. You'll get paid.", "") },
                always("Clear my stars right now.", "clear_wanted"),
                Reply { offered: !due, ..once("Keep your ears open, Sergeant.", "") },
            ]
        }
        3 => alloc::vec![once("I'll bring the money.", "track_dirty_cop"), once("Back off, Sergeant.", "")],
        4 if sp.accountant_hired => alloc::vec![once("Keep the books spotless.", ""), once("Move more into the fronts.", "")],
        4 => alloc::vec![once("You're hired.", "hire_accountant"), once("Not now.", "")],
        5 if sp.hacker_hired => alloc::vec![once("Good work, Leek.", ""), once("Dig up more dirt.", "")],
        5 => alloc::vec![once("You're hired.", "hire_hacker"), once("Not now.", "")],
        6 if sp.soviet_hired => alloc::vec![once("Train the elites.", ""), once("Keep the crew sharp.", "")],
        6 => alloc::vec![once("You're hired.", "hire_soviet"), once("Not now.", "")],
        7 if sp.lawyer_hired => alloc::vec![always("Get my boys out.", "bail_all"), once("Keep the retainers paid.", "")],
        7 => alloc::vec![once("You're hired.", "hire_lawyer"), once("Not now.", "")],
        8 => alloc::vec![
            Reply { offered: open_demand(st, 8, MsgAction::PaySenatorPayroll), ..once("Here's your check, Senator.", "pay_senator_payroll") },
            once("Keep the heat off me.", ""),
        ],
        T_UNKNOWN => alloc::vec![once("Who is this?", ""), once("What's in the garage?", "")],
        T_DRIVERS => alloc::vec![
            always("Bring your ride here.", ACT_DRIVER_SUMMON),
            always("Status?", ""),
            always("You busy?", ""),
            always("Good work out there.", ""),
            always("Keep the engine warm.", ""),
        ],
        _ => alloc::vec![once("Got it.", ""), once("Later.", "")],
    }
}

/// The contact wrote on their own (not an answer) since the boss last spoke, or nothing was said
/// yet: spent replies come back.
pub(crate) fn awaiting_reply(st: &ModState, thread: usize, sq: usize) -> bool {
    st.inbox.iter().find(|m| in_conv(m, thread, sq) && !m.answer).is_none_or(|m| m.role != ROLE_ME)
}

/// Whether a reply is on screen now.
pub(crate) fn reply_visible(st: &ModState, thread: usize, sq: usize, r: &Reply) -> bool {
    r.offered && (r.always || awaiting_reply(st, thread, sq))
}

/// Takes a message button off a thread (paid, or answered with a settling reply). The contact's
/// next demand brings it back.
pub(crate) fn settle(st: &mut ModState, thread: usize, act: MsgAction) {
    for m in st.inbox.iter_mut().filter(|m| thread_of(m) == thread && m.action == act) {
        m.action = MsgAction::None;
    }
}

/// What the answer needs to know from before the reply's action ran.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ReplyCtx {
    pub(crate) backup: usize,
    pub(crate) jailed: usize,
    pub(crate) last_id: u32,
}

impl ReplyCtx {
    pub(crate) fn capture(st: &ModState) -> Self {
        use crate::SoldierStatus as S;
        Self {
            backup: st.soldiers.iter().filter(|s| matches!(s.status, S::StreetBackup)).count(),
            jailed: st.soldiers.iter().filter(|s| matches!(s.status, S::Imprisoned { .. })).count(),
            last_id: st.inbox.first().map_or(0, |m| m.id),
        }
    }
}

/// The boss picks reply `choice`: saves the line and settles what it settles. Returns the phone
/// action to run (`""` none, the squad status is answered in `answer`), or `None` when that reply
/// is not on screen. Clears `npc_say` so the action can leave a contextual answer in it.
pub(crate) fn apply_reply(st: &mut ModState, thread: usize, choice: usize, sq: usize) -> Option<&'static str> {
    let r = *replies(st, thread).get(choice)?;
    if !reply_visible(st, thread, sq, &r) {
        return None;
    }
    st.npc_say = None;
    push_reply(st, thread, sq, r.text);
    if r.settles != MsgAction::None {
        settle(st, thread, r.settles);
    }
    Some(if r.act == ACT_SQUAD_STATUS { "" } else { r.act })
}

/// The sender name (and role) a thread's contact answers with.
fn contact(st: &ModState, thread: usize, sq: usize) -> (String, u8) {
    match thread {
        T_MANAGERS => (
            st.managers.first().map_or(String::from("Syndicate Manager"), |m| format!("Mgr {}", m.codename)),
            1,
        ),
        T_SQUADS => (String::from("Squad Leader"), squad_role(sq)),
        T_URGENT => (String::from("Operations Desk"), 1),
        3 => (String::from("Sgt. Kovacs"), 2),
        4 => (String::from("Elena Vance (Accountant)"), 2),
        5 => (String::from("C. Leek (Hacker)"), 2),
        6 => (String::from("Viktor (Soviet Connection)"), 2),
        7 => (String::from("Saul 'Slick' Mercer (Lawyer)"), 2),
        8 => (String::from("Senator Armstrong"), 2),
        T_UNKNOWN => (String::from(UNKNOWN_SENDER), 2),
        T_DRIVERS => {
            let d = sq.min(DRIVER_NAMES.len() - 1);
            (String::from(DRIVER_NAMES[d]), ROLE_DRIVER_BASE + d as u8)
        }
        _ => (String::from("Syndicate"), 2),
    }
}

/// The contact answers the boss's reply (after its action ran): the action's own contextual line
/// (`npc_say`), else nothing when the action already wrote in the thread, else a line from the
/// game state. Answers are read (the boss is looking at the chat).
pub(crate) fn answer(st: &mut ModState, thread: usize, choice: usize, sq: usize, ctx: &ReplyCtx) {
    // CS-ALWAYS-REPLY: never silently drop a reply even if the choice list shifted.
    let resolved_r = replies(st, thread).get(choice).copied().or_else(|| {
        st.inbox.iter().find(|m| in_conv(m, thread, sq) && m.role == ROLE_ME).and_then(|m| {
            let body = m.body.clone();
            replies(st, thread).into_iter().find(|r| r.text == body)
        })
    });
    // What the action wrote in this conversation is its answer (it does not reopen spent replies).
    let mut wrote = false;
    for m in st.inbox.iter_mut().take_while(|m| m.id > ctx.last_id) {
        if in_conv(m, thread, sq) && m.role != ROLE_ME {
            m.answer = true;
            m.unread = false;
            wrote = true;
        }
    }
    let mut lines: Vec<String> = if let Some(say) = st.npc_say.take() {
        alloc::vec![say]
    } else if wrote {
        Vec::new()
    } else if let Some(ref r) = resolved_r {
        default_answer(st, thread, sq, r, ctx)
    } else if thread == T_SQUADS {
        alloc::vec![squad_status(st, sq)]
    } else {
        alloc::vec![String::from("Copy, boss. On it.")]
    };
    if !wrote && lines.is_empty() {
        lines.push(if thread == T_SQUADS {
            squad_status(st, sq)
        } else {
            String::from("Copy, boss. On it.")
        });
    }
    let (who, role) = contact(st, thread, sq);
    let (hh, mm) = st.clock.last_hm.unwrap_or((12, 0));
    for line in lines {
        // Direct replies to the boss bypass specialists::push_inbox's 3-msg dedupe
        // so repeated questions (e.g. back-to-back "Status report.") are never left on read.
        let id = st.next_msg_id.max(1);
        st.next_msg_id = id.saturating_add(1);
        st.inbox.insert(
            0,
            InboxMessage {
                id,
                sender: who.clone(),
                role,
                time_str: format!("{hh:02}:{mm:02}"),
                body: line,
                unread: false,
                action: MsgAction::None,
                answer: true,
            },
        );
        let th = thread_of(&st.inbox[0]);
        cap_thread(&mut st.inbox, th);
        if st.inbox.len() > specialists::MAX_INBOX {
            st.inbox.truncate(specialists::MAX_INBOX);
        }
    }
}

/// v1.0.0-beta.44: a payment made with a Pay button: the boss's line goes in the chat and the
/// contact answers it. From a chat reply the reply is the boss's line, so only the answer is left
/// for `answer`.
pub(crate) fn paid_exchange(st: &mut ModState, thread: usize, boss: &str, reply: &str) {
    if st.replying {
        st.npc_say = Some(String::from(reply));
        return;
    }
    push_reply(st, thread, 0, boss);
    let (who, role) = contact(st, thread, 0);
    specialists::push_inbox(st, &who, role, String::from(reply), MsgAction::None);
    st.inbox[0].unread = false;
    st.inbox[0].answer = true;
}

fn money(v: u64) -> String {
    crate::fmt_money(v)
}

/// The contact's answer from the game state.
pub(crate) fn default_answer(st: &ModState, thread: usize, sq: usize, r: &Reply, ctx: &ReplyCtx) -> Vec<String> {
    use crate::SoldierStatus as S;
    let one = |s: &str| alloc::vec![String::from(s)];
    match (thread, r.text) {
        (T_MANAGERS, "We're hitting Mile Zero.") => one("Say less, boss. Lazer's fueled and Wild Hog is clear. Don't lose that bird."),
        (T_MANAGERS, "Brief me in person.") => one("SUV's rolling your way. Get in and we'll walk the flight plan."),
        (T_MANAGERS, "Hold off for now.") => one("Copy. We'll keep the runway quiet until you give the green light."),
        (T_MANAGERS, "Let's burn that satellite.") => one("Board's live. Viktor's standing by on the altitude upgrade and Leek has the lock."),
        (T_MANAGERS, "Send the SUV.") => one("On the way. Pick up the crew and we'll brief you on the orbital window."),
        (T_MANAGERS, "Not yet.") => one("Got it. Window holds — hit us when you're ready to fly."),
        (T_MANAGERS, "Keep it clean.") => match st.managers.iter().find(|m| m.standing_order == crate::StandingOrder::NoWitnesses) {
            Some(m) => alloc::vec![format!(
                "Clean, boss. Heads up: Mgr {} still has the No witnesses order on {}. Flip it in the manager card if you mean it.",
                m.codename,
                crate::squad_label(m.squad)
            )],
            None => one("Clean it is. In and out, nobody gets hurt that doesn't have to."),
        },
        (T_MANAGERS, _) => {
            let out = st.active_missions.len();
            let idle = st.soldiers.iter().filter(|s| matches!(s.status, S::Available)).count();
            alloc::vec![format!(
                "Numbers: {} wins on the books, {out} job{} out, {idle} soldiers idle. Dirty {}, clean {}. Rep {}.",
                st.successful_ops,
                if out == 1 { "" } else { "s" },
                money(st.dirty_cash),
                money(st.safe),
                st.rep
            )]
        }
        (T_SQUADS, "Status report.") => alloc::vec![squad_status(st, sq)],
        (T_SQUADS, _) => {
            let now = st.soldiers.iter().filter(|s| matches!(s.status, S::StreetBackup)).count();
            if now > ctx.backup {
                alloc::vec![format!("On our way, boss. {} rolling to you.", now - ctx.backup)]
            } else if now > 0 {
                alloc::vec![format!("We're already with you, boss. {now} on you, nobody else free.")]
            } else {
                one("Nobody's free right now, boss. Everyone's on a job or locked up.")
            }
        }
        (T_URGENT, "Call my SUV. I'll do it myself.") => {
            if st.prison_break_scene.is_some() {
                one("SUV's on its way to you. The chopper's fuelled and waiting at the pad.")
            } else {
                one("Can't get the SUV out to you right now. Get on solid ground and call it again.")
            }
        }
        (T_URGENT, _) => one("Copy, boss. Ops desk is on it."),
        (3, "Relax, Kovacs. You'll get paid.") => {
            let due = specialists::kovacs_bribe_due_label(st);
            if due.starts_with("OVERDUE") {
                alloc::vec![format!("Relax? You're late. {due}. My patience has a timer and it's running.")]
            } else {
                alloc::vec![format!("Words don't spend. Envelope's due {due}. Don't make me come collect.")]
            }
        }
        (3, "Keep your ears open, Sergeant.") => one("Always are. IA is asking about a crew that sounds a lot like yours. I'm steering them. For now."),
        (3, "I'll bring the money.") => one("Smart. Come alone, and keep your hands where I can see them."),
        (3, "Back off, Sergeant.") => one("Cute. The manifest is still in my pocket and the clock is still ticking."),
        (3, _) => one("Line's busy. Call me back."),
        (4, "Keep the books spotless.") => one("Spotless is my default. Every dollar has a story, and every story checks out."),
        (4, "Move more into the fronts.") => one("Fronts are running at what they can carry without flags. Buy another one and I'll route more through it."),
        (5, "Good work, Leek.") => one("I know. That manifest is still paying out. Say the word if you want more."),
        (5, "Dig up more dirt.") => one("Already in three inboxes you'd pay to read. Billionaires leave trails. Give me a few days."),
        (6, "Train the elites.") => one("My instructors are already on them. Faster and cheaper than anyone in Leonida. Send them over."),
        (6, "Keep the crew sharp.") => alloc::vec![
            String::from("Sharp? Your boys shoot like tourists. Fine. Range at dawn, vodka after."),
            String::from("And boss: give them better rifles. Talent does not stop bullets."),
        ],
        (7, "Get my boys out.") => {
            let now = st.soldiers.iter().filter(|s| matches!(s.status, S::Imprisoned { .. })).count();
            if ctx.jailed == 0 {
                one("Nobody's in a cell, boss. Let's keep it that way.")
            } else if now < ctx.jailed {
                alloc::vec![format!("Done. {} walking out the front door, paperwork's clean.", ctx.jailed - now)]
            } else if !crate::can_use_bail_all(st.clock.minutes / 1440, st.bail_all_last_day) {
                one("I already called in today's favours. Judges remember. Tomorrow.")
            } else {
                one("Can't post this one. Max security doesn't take bail; that's a breakout, not a hearing.")
            }
        }
        (7, _) => one("Paid retainers make judges forgetful. We're good."),
        (8, "Keep the heat off me.") => one("I don't keep heat off people. I decide who gets it. Wire on time and the feds forget your face."),
        (8, _) => one("Then send it. I don't take promises from men in your line of work."),
        (T_UNKNOWN, "Who is this?") => one("Someone who pays attention. You'll find out when it matters."),
        (T_UNKNOWN, _) => one("Go look. Bring a full tank."),
        (T_DRIVERS, "Bring your ride here.") => {
            let d = sq.min(DRIVER_NAMES.len() - 1);
            match driver_owned_summon_idx(st.garage, d) {
                None => one("No ride on the books for me yet, boss. Grab one in Turbo first."),
                Some(idx) if idx == driver_fav_garage_idx(d) => match d {
                    0 => one("Firing up the Caracara off the mudflats lift. Hold tight."),
                    1 => one("Baller ST-D is spotless. Taking the back route, boss."),
                    2 => one("'96 Infernus rolling now. Clean drop, no heat."),
                    3 => one("Speeder 700 GT's off the slipway. Stay dry."),
                    _ => one("Spooling the SuperVolito. No flight plan, just clearing the trees."),
                },
                Some(idx) => {
                    let lbl = crate::empire::GARAGE.get(idx).map_or("your ride", |it| it.label);
                    alloc::vec![format!("Bringing your {lbl} over now, boss. Sit tight.")]
                }
            }
        }
        (T_DRIVERS, "Status?") => match sq.min(DRIVER_NAMES.len() - 1) {
            0 => one("Wrenching at the mudflats shop. Torque's dialed, cash only."),
            1 => one("Watching the freight yard and black sedans. Route's clean."),
            2 => one("Checked the manifests, topped the tank. Ready to move."),
            3 => one("Patrolling the quiet coves. Harbor patrol's asleep."),
            _ => one("Storm window's open for forty minutes. Tank's topped."),
        },
        (T_DRIVERS, "You busy?") => match sq.min(DRIVER_NAMES.len() - 1) {
            0 => one("Just torquing down a rebuilt axle. Say the word and I roll."),
            1 => one("Nothing I can't hand off. Glass is clean, I'm on standby."),
            2 => one("Never too busy for a clean run. Drop the pin."),
            3 => one("Only dodging impound gossip. Ready when you are."),
            _ => one("Charter paperwork's in the bin. Keys are in the ignition."),
        },
        (T_DRIVERS, "Good work out there.") => match sq.min(DRIVER_NAMES.len() - 1) {
            0 => one("Respect the torque and she'll never leave you stranded."),
            1 => one("Clean work keeps us breathing, boss. Liberty taught me that."),
            2 => one("Appreciate it. Smooth lines, zero scratches."),
            3 => one("Been running these waters longer than the badge boys. Thanks."),
            _ => one("All in a day's unlicensed flying. Epaulettes stay sharp."),
        },
        (T_DRIVERS, "Keep the engine warm.") => match sq.min(DRIVER_NAMES.len() - 1) {
            0 => one("Lift's clear and the block's idling. Holler when."),
            1 => one("Three backup routes mapped. Staying idle."),
            2 => one("Always warm, boss. Just give me a clear lane."),
            3 => one("Bilge is dry and lines are loose. Standing by."),
            _ => one("Rotors tucked, checklist done. Ready to lift."),
        },
        (_, "Not now.") => one("Your call. My number doesn't change."),
        (_, "You're hired.") => one("When the money's real, so am I. Wire the retainer."),
        _ => one("Copy."),
    }
}

/// The squad leader's status report: members, where they are, current order.
pub(crate) fn squad_status(st: &ModState, sq: usize) -> String {
    use crate::SoldierStatus as S;
    let name = crate::SQUAD_NAMES.get(sq).copied().unwrap_or("Squad");
    let members = crate::squad_soldiers(&st.soldiers, sq as u8);
    if members.is_empty() {
        return format!("{name} Squad has no soldiers yet, boss.");
    }
    let n = |f: &dyn Fn(&S) -> bool| members.iter().filter(|s| f(&s.status)).count();
    let backup = n(&|s| matches!(s, S::StreetBackup));
    let home = n(&|s| matches!(s, S::Available));
    let op = n(&|s| matches!(s, S::OnMission { .. }));
    let jail = n(&|s| matches!(s, S::Imprisoned { .. }));
    let pen = n(&|s| matches!(s, S::Imprisoned { bail_cost: 0 }));
    let elites = members.iter().filter(|s| s.elite).count();
    let mut out = format!("{name} Squad, {} soldiers", members.len());
    if elites > 0 {
        out.push_str(&format!(" ({elites} elite)"));
    }
    out.push_str(". ");
    let mut where_: Vec<String> = Vec::new();
    if backup > 0 {
        where_.push(format!("{backup} with you{}", if st.hang_out { " (hanging out)" } else { "" }));
    }
    if home > 0 {
        where_.push(format!("{home} at the safehouse"));
    }
    if op > 0 {
        let mut targets: Vec<&str> = Vec::new();
        for job in &st.active_missions {
            if job.soldier_ids.iter().any(|id| members.iter().any(|s| s.id == *id)) && !targets.contains(&job.target_label.as_str()) {
                targets.push(job.target_label.as_str());
            }
        }
        if targets.is_empty() {
            where_.push(format!("{op} on a job"));
        } else {
            where_.push(format!("{op} on a job at {}", targets.join(", ")));
        }
    }
    if jail > 0 {
        where_.push(if pen > 0 { format!("{jail} locked up ({pen} in the state pen)") } else { format!("{jail} locked up") });
    }
    out.push_str(&format!("Location: {}. ", where_.join(", ")));
    match st.managers.iter().find(|m| m.squad == Some(sq as u8)) {
        Some(m) => out.push_str(&format!("Orders: {} under Mgr {} ({})", m.order.label(), m.codename, m.standing_order.label())),
        None => out.push_str("Orders: none, no manager on this squad. Waiting on you, boss"),
    }
    out.push('.');
    out
}

/// The unknown number's first texts, once the Reserve Bank is cleared.
pub(crate) fn on_bank_heist_won(st: &mut ModState) {
    if st.inbox.iter().any(|m| thread_of(m) == T_UNKNOWN) {
        return;
    }
    specialists::push_inbox(st, UNKNOWN_SENDER, 2, "You made the right call.", MsgAction::None);
    specialists::push_inbox(st, UNKNOWN_SENDER, 2, "Check your garage.", MsgAction::OpenGarage);
}

// ---------------------------------------------------------------------------------------------
// Avatars
// ---------------------------------------------------------------------------------------------

/// Tiles of the 16-soldier sheet (row-major) that show a woman; the rest are men.
pub(crate) const FEMALE_SOLDIER_TILES: [u8; 3] = [2, 9, 11];
const MALE_SOLDIER_TILES: [u8; 13] = [0, 1, 3, 4, 5, 6, 7, 8, 10, 12, 13, 14, 15];
pub(crate) const STORE_FACES: &str = "syndicate.faces";

/// The tile (0..16) shown for a soldier: a saved "change face" choice, else gender + stable hash.
pub(crate) fn soldier_face(st: &ModState, id: u32, female: bool) -> u8 {
    if let Some(&(_, t)) = st.face_soldiers.iter().find(|(sid, _)| *sid == id) {
        return t;
    }
    let pool: &[u8] = if female { &FEMALE_SOLDIER_TILES } else { &MALE_SOLDIER_TILES };
    pool[(mix64(u64::from(id) ^ 0x50_1D1E) % pool.len() as u64) as usize]
}

pub(crate) fn manager_face(st: &ModState, id: u32) -> u8 {
    if let Some(&(_, t)) = st.face_managers.iter().find(|(mid, _)| *mid == id) {
        return t;
    }
    (mix64(u64::from(id) ^ 0x3A_4A9E) % 16) as u8
}

/// "Change face": the next tile, saved.
pub(crate) fn next_soldier_face(st: &mut ModState, id: u32, female: bool) {
    let t = (soldier_face(st, id, female) + 1) % 16;
    st.face_soldiers.retain(|(sid, _)| *sid != id);
    st.face_soldiers.push((id, t));
}

pub(crate) fn next_manager_face(st: &mut ModState, id: u32) {
    let t = (manager_face(st, id) + 1) % 16;
    st.face_managers.retain(|(mid, _)| *mid != id);
    st.face_managers.push((id, t));
}

/// `s<id>:<tile>,m<id>:<tile>,...`
pub(crate) fn encode_faces(st: &ModState) -> String {
    let mut parts: Vec<String> = st.face_soldiers.iter().map(|(id, t)| format!("s{id}:{t}")).collect();
    parts.extend(st.face_managers.iter().map(|(id, t)| format!("m{id}:{t}")));
    parts.join(",")
}

pub(crate) fn decode_faces(st: &mut ModState, raw: &str) {
    st.face_soldiers.clear();
    st.face_managers.clear();
    for part in raw.split(',') {
        let Some((key, tile)) = part.split_once(':') else { continue };
        let Ok(tile) = tile.trim().parse::<u8>() else { continue };
        let tile = tile % 16;
        if let Some(id) = key.strip_prefix('s').and_then(|v| v.parse::<u32>().ok()) {
            st.face_soldiers.push((id, tile));
        } else if let Some(id) = key.strip_prefix('m').and_then(|v| v.parse::<u32>().ok()) {
            st.face_managers.push((id, tile));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Phone state
// ---------------------------------------------------------------------------------------------

/// `,"threads":[...]` (summaries of every thread with messages) and `,"thread":{...}|null`.
pub(crate) fn push_json(j: &mut String, st: &ModState) {
    use viper::phone::json_escape;
    j.push_str(",\"threads\":[");
    let mut first = true;
    for t in 0..THREADS.len() {
        // The inbox is newest first: the first match is the thread's last message.
        let Some(last) = st.inbox.iter().find(|m| thread_of(m) == t) else { continue };
        if !first {
            j.push(',');
        }
        first = false;
        let preview = if last.role == ROLE_ME { format!("You: {}", last.body) } else { last.body.clone() };
        let preview: String = preview.chars().take(60).collect();
        j.push_str(&format!(
            "{{\"k\":{},\"name\":\"{}\",\"last\":\"{}\",\"time\":\"{}\",\"unread\":{},\"lastId\":{}}}",
            t,
            json_escape(THREAD_NAMES[t]),
            json_escape(&preview),
            json_escape(&last.time_str),
            thread_unread(st, t),
            last.id,
        ));
    }
    j.push(']');
    let Some(t) = st.open_thread else {
        j.push_str(",\"thread\":null");
        return;
    };
    j.push_str(&format!(",\"thread\":{{\"k\":{t},\"msgs\":["));
    // Newest first here: a message button shows only on the newest message carrying it.
    let msgs: Vec<&InboxMessage> = st.inbox.iter().filter(|m| thread_of(m) == t).collect();
    let mut shown: Vec<(usize, MsgAction)> = Vec::new();
    let acts: Vec<MsgAction> = msgs
        .iter()
        .map(|m| {
            let key = (squad_of(m), m.action);
            if m.role == ROLE_ME || m.action == MsgAction::None || !action_still_valid(st, m.action) || shown.contains(&key) {
                MsgAction::None
            } else {
                shown.push(key);
                m.action
            }
        })
        .collect();
    // Oldest first for the chat view.
    for (i, (m, act)) in msgs.iter().zip(acts.iter()).rev().enumerate() {
        if i > 0 {
            j.push(',');
        }
        j.push_str(&format!(
            "{{\"id\":{},\"me\":{},\"sq\":{},\"from\":\"{}\",\"time\":\"{}\",\"body\":\"{}\",\"act\":\"{}\",\"btn\":\"{}\"}}",
            m.id,
            m.role == ROLE_ME,
            squad_of(m),
            json_escape(&m.sender),
            json_escape(&m.time_str),
            json_escape(&m.body),
            act.code(),
            json_escape(act.button_label()),
        ));
    }
    j.push_str("],\"replies\":[");
    // Squads replies are all `always`, so one list serves every squad.
    let mut first = true;
    for (i, r) in replies(st, t).iter().enumerate() {
        if !reply_visible(st, t, 0, r) {
            continue;
        }
        if !first {
            j.push(',');
        }
        first = false;
        j.push_str(&format!("{{\"i\":{i},\"t\":\"{}\",\"a\":\"{}\"}}", json_escape(r.text), r.act));
    }
    j.push_str("]}");
}

#[cfg(test)]
mod drivers_chat_tests {
    use super::*;

    #[test]
    fn repeated_driver_replies_always_get_answer() {
        let mut st = ModState::default();
        for d in 0..DRIVER_NAMES.len() {
            let fav = driver_fav_garage_idx(d);
            assert_eq!(
                crate::empire::specialist_for_garage_item(fav).name,
                DRIVER_NAMES[d],
                "fav garage index mismatch for {}",
                DRIVER_NAMES[d]
            );
            for round in 1..=2 {
                let ctx = ReplyCtx::capture(&st);
                let act = apply_reply(&mut st, T_DRIVERS, 1, d).expect("Status? visible");
                assert_eq!(act, "");
                answer(&mut st, T_DRIVERS, 1, d, &ctx);
                let newest = st.inbox.first().expect("reply present");
                assert_ne!(newest.role, ROLE_ME, "driver {} round {} left on read", DRIVER_NAMES[d], round);
                assert_eq!(thread_of(newest), T_DRIVERS);
                assert_eq!(squad_of(newest), d);
                assert_eq!(newest.sender, DRIVER_NAMES[d]);
            }
            let summon_act = apply_reply(&mut st, T_DRIVERS, 0, d).expect("Bring your ride here. visible");
            assert_eq!(summon_act, ACT_DRIVER_SUMMON);
        }
    }
}

#[cfg(test)]
mod v3_driver_ownership_tests {
    use super::*;

    #[test]
    fn ownership_gating_prevents_accidental_buy() {
        assert_eq!(driver_owned_summon_idx(0, 0), None);
        assert!(!driver_owned(0, 0));
        let mask_alt = 1u32 << 1;
        assert!(driver_owned(mask_alt, 0));
        assert_eq!(driver_owned_summon_idx(mask_alt, 0), Some(1));
        assert!(!driver_owned(mask_alt, 2));
        let mask_both = (1u32 << 0) | (1u32 << 1);
        assert_eq!(driver_owned_summon_idx(mask_both, 0), Some(0));
        for d in 0..DRIVER_NAMES.len() {
            for &gidx in driver_garage_items(d) {
                assert_eq!(
                    crate::empire::specialist_for_garage_item(gidx).name,
                    DRIVER_NAMES[d]
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soldier(id: u32, status: crate::SoldierStatus, elite: bool) -> crate::Soldier {
        crate::Soldier {
            id,
            codename: format!("S{id}"),
            elite,
            combat: 5,
            stealth: 5,
            driving: 5,
            cut_pct: 5,
            model_hash: 0,
            look: Vec::new(),
            missions_done: 3,
            status,
            elite_ops: 0,
            pending_heist_cut: 0,
        }
    }

    fn shown(st: &ModState, thread: usize, sq: usize) -> Vec<&'static str> {
        replies(st, thread).into_iter().filter(|r| reply_visible(st, thread, sq, r)).map(|r| r.text).collect()
    }

    fn idx(st: &ModState, thread: usize, text: &str) -> usize {
        replies(st, thread).iter().position(|r| r.text == text).unwrap()
    }

    fn sent_buttons(st: &ModState) -> usize {
        let mut j = String::new();
        push_json(&mut j, st);
        j.matches("\"act\":\"pay_kovacs_bribe\"").count() + j.matches("\"act\":\"pay_senator_payroll\"").count()
    }

    #[test]
    fn b43_used_replies_hide_until_the_contact_writes_again_and_every_reply_is_answered() {
        let mut st = ModState::default();
        st.specialists.soviet_hired = true;
        specialists::push_inbox(&mut st, "Viktor (Soviet Connection)", 2, "Crew is soft.", MsgAction::None);
        assert_eq!(shown(&st, 6, 0), ["Train the elites.", "Keep the crew sharp."]);
        let i = idx(&st, 6, "Keep the crew sharp.");
        let ctx = ReplyCtx::capture(&st);
        assert_eq!(apply_reply(&mut st, 6, i, 0), Some(""));
        answer(&mut st, 6, i, 0, &ctx);
        // Viktor answers (two lines) and the line he answered stays spent.
        let viktor: Vec<&str> = st.inbox.iter().take(2).map(|m| m.body.as_str()).collect();
        assert!(viktor.iter().all(|b| !b.is_empty()));
        assert!(st.inbox.iter().take(2).all(|m| thread_of(m) == 6 && m.role != ROLE_ME && !m.unread));
        assert_eq!(st.inbox[2].role, ROLE_ME);
        assert!(!shown(&st, 6, 0).contains(&"Keep the crew sharp."), "his answer does not reopen it");
        // A spent reply cannot be sent twice in a row.
        let mut st2 = ModState::default();
        st2.specialists.soviet_hired = true;
        assert!(apply_reply(&mut st2, 6, i, 0).is_some());
        assert!(shown(&st2, 6, 0).is_empty(), "spent until Viktor writes");
        assert_eq!(apply_reply(&mut st2, 6, i, 0), None, "a hidden reply is refused");
        specialists::push_inbox(&mut st2, "Viktor (Soviet Connection)", 2, "Range is booked.", MsgAction::None);
        assert_eq!(shown(&st2, 6, 0).len(), 2, "the contact writing again brings them back");
    }

    #[test]
    fn b43_kovacs_pay_button_only_on_the_newest_demand_and_settled_by_relax() {
        let mut st = ModState::default();
        st.specialists.dirty_cop_hired = true;
        for _ in 0..3 {
            specialists::push_inbox(&mut st, "Sgt. Kovacs", 2, "Envelope due.", MsgAction::PayKovacsBribe);
        }
        st.open_thread = Some(3);
        assert_eq!(sent_buttons(&st), 1, "only the newest demand carries the pay button");
        assert_eq!(shown(&st, 3, 0), ["Relax, Kovacs. You'll get paid.", "Clear my stars right now."]);
        let i = idx(&st, 3, "Relax, Kovacs. You'll get paid.");
        let ctx = ReplyCtx::capture(&st);
        apply_reply(&mut st, 3, i, 0).unwrap();
        answer(&mut st, 3, i, 0, &ctx);
        assert_eq!(sent_buttons(&st), 0, "relax settles the demand");
        assert_eq!(shown(&st, 3, 0), ["Clear my stars right now."], "clear stars is always there");
        // Clear stars stays after use; the action's contextual line is his answer.
        let c = idx(&st, 3, "Clear my stars right now.");
        let ctx = ReplyCtx::capture(&st);
        assert_eq!(apply_reply(&mut st, 3, c, 0), Some("clear_wanted"));
        st.npc_say = Some(String::from("They've got eyes on you."));
        answer(&mut st, 3, c, 0, &ctx);
        assert_eq!(st.inbox[0].body, "They've got eyes on you.");
        assert!(shown(&st, 3, 0).contains(&"Clear my stars right now."));
        // His next demand brings the button (and the pay line) back.
        specialists::push_inbox(&mut st, "Sgt. Kovacs", 2, "FINAL WARNING.", MsgAction::PayKovacsBribe);
        assert_eq!(sent_buttons(&st), 1);
        assert!(shown(&st, 3, 0).contains(&"Relax, Kovacs. You'll get paid."));
    }

    #[test]
    fn b43_senator_pay_button_settles_when_paid() {
        let mut st = ModState::default();
        st.specialists.politician_unlocked = true;
        st.specialists.politician_hired = true;
        specialists::push_inbox(&mut st, "Senator Armstrong", 2, "Due in 30h.", MsgAction::PaySenatorPayroll);
        specialists::push_inbox(&mut st, "Senator Armstrong", 2, "FINAL NOTICE.", MsgAction::PaySenatorPayroll);
        st.open_thread = Some(8);
        assert_eq!(sent_buttons(&st), 1);
        settle(&mut st, 8, MsgAction::PaySenatorPayroll);
        assert_eq!(sent_buttons(&st), 0);
        assert_eq!(shown(&st, 8, 0), ["Keep the heat off me."], "no check line without a demand");
    }

    #[test]
    fn b43_each_squad_keeps_its_own_history_and_status_report() {
        let mut st = ModState::default();
        for id in 1..=20u32 {
            st.soldiers.push(soldier(id, crate::SoldierStatus::Available, id == 1));
        }
        st.soldiers[17].status = crate::SoldierStatus::StreetBackup;
        let s = idx(&st, T_SQUADS, "Status report.");
        for sq in [0usize, 1] {
            let ctx = ReplyCtx::capture(&st);
            assert_eq!(apply_reply(&mut st, T_SQUADS, s, sq), Some(""));
            answer(&mut st, T_SQUADS, s, sq, &ctx);
        }
        let alpha: Vec<&InboxMessage> = st.inbox.iter().filter(|m| thread_of(m) == T_SQUADS && squad_of(m) == 0).collect();
        let bravo: Vec<&InboxMessage> = st.inbox.iter().filter(|m| thread_of(m) == T_SQUADS && squad_of(m) == 1).collect();
        assert_eq!(alpha.len(), 2);
        assert_eq!(bravo.len(), 2);
        assert!(alpha[0].body.starts_with("Alpha Squad, 16 soldiers (1 elite)"), "{}", alpha[0].body);
        assert!(bravo[0].body.starts_with("Bravo Squad, 4 soldiers"), "{}", bravo[0].body);
        assert!(bravo[0].body.contains("1 with you") && bravo[0].body.contains("3 at the safehouse"));
        assert!(bravo[0].body.contains("Orders: none"));
        // Both survive save/load and the phone tags each message with its squad.
        let dec = specialists::decode_messages(&specialists::encode_messages(&st.inbox));
        assert_eq!(dec.iter().filter(|m| squad_of(m) == 1).count(), 2);
        st.open_thread = Some(T_SQUADS);
        let mut j = String::new();
        push_json(&mut j, &st);
        assert!(j.contains("\"sq\":1") && j.contains("\"sq\":0"));
        assert!(replies(&st, T_SQUADS).iter().all(|r| r.always), "squad replies serve every squad");
        assert!(!replies(&st, T_SQUADS).iter().any(|r| r.text.contains("Hold")));
        // Crew messages route by the soldier's squad.
        assert_eq!(squad_role_for_soldier(&st, "S18"), ROLE_SQUAD_BASE + 1);
        assert_eq!(squad_role_for_soldier(&st, "S3"), 0);
    }

    #[test]
    fn b43_pen_queue_breaks_out_one_at_a_time_and_kovacs_answers_by_context() {
        use crate::heist;
        let mut st = ModState::default();
        for id in 1..=4u32 {
            st.soldiers.push(soldier(id, crate::SoldierStatus::Available, true));
        }
        assert_eq!(st.elite_arrest_pct, 8, "elite arrests halved to 8%");
        assert!(heist::trigger_elite_prison_capture(&mut st, 1).is_some());
        assert!(heist::trigger_elite_prison_capture(&mut st, 2).is_some());
        assert_eq!(st.heist.prison_break_captive_id, Some(1), "the first captive stays current");
        assert_eq!(pen_count(&st), 2);
        assert!(st.inbox[0].body.contains("2 of ours"), "{}", st.inbox[0].body);
        assert_eq!(shown(&st, T_URGENT, 0)[0], "Send the boys to get them.");
        st.elite_arrest_pct = 0;
        assert!((0..300u64).all(|seed| heist::should_trigger_elite_prison_capture(&st, seed).is_none()), "Off means off");
        st.elite_arrest_pct = 16;
        assert!(heist::trigger_elite_prison_capture(&mut st, 3).is_some());
        assert!((0..300u64).all(|seed| heist::should_trigger_elite_prison_capture(&st, seed).is_none()), "pen is full at 3");
        st.prison_auto = true;
        heist::complete_prison_break_win(&mut st, 0, 0);
        assert_eq!(st.heist.prison_break_captive_id, Some(2), "next captive promoted");
        heist::prison_desk_after_win(&mut st, "S1");
        assert!(st.inbox[0].body.contains("Next crew is moving"), "{}", st.inbox[0].body);
        heist::complete_prison_break_win(&mut st, 0, 0);
        heist::complete_prison_break_win(&mut st, 0, 0);
        assert!(!st.heist.prison_break_available);
        heist::prison_desk_after_win(&mut st, "S3");
        assert!(st.inbox[0].body.contains("Everyone's home"));
        assert!(!st.prison_auto, "the choice is over");
        assert!(!urgent_note(&st));
        assert!(specialists::clear_wanted_answer(6, 0, 30_000, 45_000).contains("Six stars"));
        assert!(specialists::clear_wanted_answer(3, 8, 75_000, 75_000).contains("top rate"));
        assert!(specialists::clear_wanted_answer(2, 0, 10_000, 15_000).contains("2-star APB buried"));
    }

    #[test]
    fn b44_every_squad_has_its_own_history_and_the_sent_line_comes_first() {
        let mut st = ModState::default();
        for id in 1..=(crate::SQUAD_SIZE * crate::MAX_SQUADS) as u32 {
            st.soldiers.push(soldier(id, crate::SoldierStatus::Available, false));
        }
        let s = idx(&st, T_SQUADS, "Status report.");
        for sq in 0..crate::MAX_SQUADS {
            let ctx = ReplyCtx::capture(&st);
            apply_reply(&mut st, T_SQUADS, s, sq).unwrap();
            answer(&mut st, T_SQUADS, s, sq, &ctx);
        }
        let dec = specialists::decode_messages(&specialists::encode_messages(&st.inbox));
        for sq in 0..crate::MAX_SQUADS {
            // Newest first: [leader's answer, the boss's "Status report."]
            let conv: Vec<&InboxMessage> = dec.iter().filter(|m| thread_of(m) == T_SQUADS && squad_of(m) == sq).collect();
            assert_eq!(conv.len(), 2, "squad {sq}");
            assert_eq!(conv[1].role, ROLE_ME);
            assert_eq!(conv[1].body, "Status report.");
            assert!(conv[0].id > conv[1].id, "the sent line comes first");
            assert!(conv[0].body.starts_with(crate::SQUAD_NAMES[sq]), "{}", conv[0].body);
        }
    }

    #[test]
    fn b44_pay_button_sends_the_boss_line_and_the_contact_answers() {
        let mut st = ModState::default();
        specialists::push_inbox(&mut st, "Sgt. Kovacs", 2, "Envelope due.", MsgAction::PayKovacsBribe);
        paid_exchange(&mut st, 3, "Here's your money, Sergeant. All of it, clean.", "Envelope received.");
        assert_eq!(st.inbox[1].role, ROLE_ME);
        assert_eq!(st.inbox[1].body, "Here's your money, Sergeant. All of it, clean.");
        assert_eq!(st.inbox[0].sender, "Sgt. Kovacs");
        assert_eq!(thread_of(&st.inbox[0]), 3);
        // From a chat reply only the answer is queued (the reply is the boss's line).
        let n = st.inbox.len();
        st.replying = true;
        paid_exchange(&mut st, 8, "x", "Received.");
        assert_eq!(st.inbox.len(), n);
        assert_eq!(st.npc_say.as_deref(), Some("Received."));
    }

    #[test]
    fn b43_breakout_choices_and_urgent_notification() {
        let mut st = ModState::default();
        for id in 1..=3u32 {
            st.soldiers.push(soldier(id, crate::SoldierStatus::Imprisoned { bail_cost: 0 }, true));
        }
        st.heist.prison_break_available = true;
        st.heist.prison_break_captive_id = Some(2);
        assert_eq!(pen_captives(&st), [2, 1, 3]);
        assert!(urgent_note(&st));
        assert_eq!(shown(&st, T_URGENT, 0), ["Send the boys to get them.", "Call my SUV. I'll do it myself."]);
        // Sending the boys: the notification leaves, the send line goes, leading stays possible.
        st.prison_auto = true;
        assert!(!urgent_note(&st));
        assert_eq!(shown(&st, T_URGENT, 0), ["Call my SUV. I'll do it myself."]);
        // Chain done (everyone out) -> nothing to show.
        st.prison_auto = false;
        st.heist.prison_break_available = false;
        assert!(!urgent_note(&st));
        assert!(shown(&st, T_URGENT, 0).is_empty());
        // One captive: singular line.
        st.heist.prison_break_available = true;
        st.soldiers.truncate(1);
        st.heist.prison_break_captive_id = Some(1);
        assert_eq!(shown(&st, T_URGENT, 0)[0], "Send the boys to go get him.");
    }

    fn msg(sender: &str, role: u8) -> InboxMessage {
        InboxMessage {
            id: 1,
            sender: String::from(sender),
            role,
            time_str: String::from("12:00"),
            body: String::from("x"),
            unread: true,
            action: MsgAction::None,
            answer: false,
        }
    }

    #[test]
    fn threads_route_every_sender() {
        assert_eq!(thread_of(&msg("Sgt. Kovacs", 2)), 3);
        assert_eq!(thread_of(&msg("Senator Armstrong", 2)), 8);
        assert_eq!(thread_of(&msg("Sen. Armstrong", 2)), 8);
        assert_eq!(thread_of(&msg("C. Leek (Hacker)", 2)), 5);
        assert_eq!(thread_of(&msg("Zero (The Hacker)", 2)), 5);
        assert_eq!(thread_of(&msg("Viktor (Soviet Connection)", 2)), 6);
        assert_eq!(thread_of(&msg("Elena Vance (Accountant)", 2)), 4);
        assert_eq!(thread_of(&msg("Saul 'Slick' Mercer (Lawyer)", 2)), 7);
        assert_eq!(thread_of(&msg("Operations Desk", 1)), T_URGENT);
        assert_eq!(thread_of(&msg("Syndicate Manager", 2)), T_MANAGERS);
        assert_eq!(thread_of(&msg("Viper #4", 0)), T_SQUADS);
        assert_eq!(thread_of(&msg(UNKNOWN_SENDER, 2)), T_UNKNOWN);
        assert_eq!(thread_of(&msg("kovacs", ROLE_ME)), 3);
    }

    #[test]
    fn thread_cap_keeps_the_newest_30_per_thread_and_only_the_open_thread_is_sent() {
        let mut st = ModState::default();
        for i in 0..45 {
            specialists::push_inbox(&mut st, "Sgt. Kovacs", 2, format!("k{i}"), MsgAction::None);
            specialists::push_inbox(&mut st, "Viktor (Soviet)", 2, format!("v{i}"), MsgAction::None);
        }
        push_reply(&mut st, 3, 0, "Relax, Kovacs. You'll get paid.");
        assert_eq!(st.inbox.iter().filter(|m| thread_of(m) == 3).count(), THREAD_CAP);
        assert_eq!(st.inbox.iter().filter(|m| thread_of(m) == 6).count(), THREAD_CAP);
        let enc = specialists::encode_messages(&st.inbox);
        let dec = specialists::decode_messages(&enc);
        assert_eq!(dec.len(), st.inbox.len(), "all threads survive save/load");
        assert_eq!(dec[0].role, ROLE_ME);
        let mut j = String::new();
        push_json(&mut j, &st);
        assert!(j.contains("\"thread\":null"));
        assert!(!j.contains("\"body\":\"v44\""), "closed threads send only a preview, not their messages");
        st.open_thread = Some(6);
        let mut j = String::new();
        push_json(&mut j, &st);
        assert!(j.contains("\"body\":\"v44\""));
        assert!(!j.contains("\"body\":\"k44\""));
        assert!(mark_thread_read(&mut st, 6));
        assert_eq!(thread_unread(&st, 6), 0);
        assert!(thread_unread(&st, 3) > 0);
    }

    #[test]
    fn faces_are_stable_match_gender_and_overrides_persist() {
        let mut st = ModState::default();
        for id in 1..200u32 {
            assert!(FEMALE_SOLDIER_TILES.contains(&soldier_face(&st, id, true)));
            assert!(!FEMALE_SOLDIER_TILES.contains(&soldier_face(&st, id, false)));
            assert_eq!(soldier_face(&st, id, false), soldier_face(&st, id, false));
        }
        let before = soldier_face(&st, 7, false);
        next_soldier_face(&mut st, 7, false);
        next_manager_face(&mut st, 3);
        let raw = encode_faces(&st);
        let mut st2 = ModState::default();
        decode_faces(&mut st2, &raw);
        assert_eq!(soldier_face(&st2, 7, false), (before + 1) % 16);
        assert_eq!(manager_face(&st2, 3), manager_face(&st, 3));
    }

    #[test]
    fn unknown_number_texts_once() {
        let mut st = ModState::default();
        on_bank_heist_won(&mut st);
        on_bank_heist_won(&mut st);
        assert_eq!(st.inbox.iter().filter(|m| thread_of(m) == T_UNKNOWN).count(), 2);
    }
}

#[cfg(test)]
mod always_reply_tests {
    use super::*;

    #[test]
    fn repeated_status_report_always_gets_reply() {
        let mut st = ModState::default();
        let status_idx = replies(&st, T_SQUADS)
            .iter()
            .position(|r| r.text == "Status report.")
            .expect("Status report reply missing");

        for round in 1..=2 {
            let ctx = ReplyCtx::capture(&st);
            let act = apply_reply(&mut st, T_SQUADS, status_idx, 0);
            assert!(act.is_some(), "round {round}: apply_reply dropped Status report");
            answer(&mut st, T_SQUADS, status_idx, 0, &ctx);
            let newest = st.inbox.first().expect("inbox empty after reply");
            assert_ne!(newest.role, ROLE_ME, "round {round}: left on read (newest is boss msg)");
            assert!(!newest.body.trim().is_empty(), "round {round}: empty reply body");
        }
    }

    #[test]
    fn out_of_range_choice_still_gets_reply() {
        let mut st = ModState::default();
        let ctx = ReplyCtx::capture(&st);
        answer(&mut st, T_SQUADS, 999, 0, &ctx);
        let newest = st.inbox.first().expect("inbox empty after fallback answer");
        assert_ne!(newest.role, ROLE_ME);
        assert!(!newest.body.trim().is_empty());
    }

    #[test]
    fn urgent_default_answer_is_non_empty() {
        let st = ModState::default();
        let ctx = ReplyCtx::capture(&st);
        let r = always("Send the boys to get them.", "prison_send");
        let lines = default_answer(&st, T_URGENT, 0, &r, &ctx);
        assert!(!lines.is_empty(), "T_URGENT fallback returned empty Vec");
    }
}
