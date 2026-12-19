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
pub(crate) const THREADS: [&str; 11] =
    ["managers", "squads", "urgent", "kovacs", "elena", "leek", "viktor", "mercer", "armstrong", "unknown", "other"];
pub(crate) const T_MANAGERS: usize = 0;
pub(crate) const T_SQUADS: usize = 1;
pub(crate) const T_URGENT: usize = 2;
pub(crate) const T_UNKNOWN: usize = 9;
pub(crate) const T_OTHER: usize = 10;
/// Shown names per thread.
pub(crate) const THREAD_NAMES: [&str; 11] = [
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
];
/// Messages kept per thread.
pub(crate) const THREAD_CAP: usize = 30;
/// Outgoing message (the boss's reply); `sender` holds the thread key.
pub(crate) const ROLE_ME: u8 = 3;
pub(crate) const UNKNOWN_SENDER: &str = "Unknown number";

/// Which thread a message belongs to.
pub(crate) fn thread_of(m: &InboxMessage) -> usize {
    if m.role == ROLE_ME {
        return THREADS.iter().position(|k| *k == m.sender).unwrap_or(T_OTHER);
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

/// The boss's reply, saved in the thread.
pub(crate) fn push_reply(st: &mut ModState, thread: usize, text: &str) {
    let (hh, mm) = st.clock.last_hm.unwrap_or((12, 0));
    let id = st.next_msg_id.max(1);
    st.next_msg_id = id.saturating_add(1);
    st.inbox.insert(
        0,
        InboxMessage {
            id,
            sender: String::from(THREADS[thread.min(T_OTHER)]),
            role: ROLE_ME,
            time_str: format!("{hh:02}:{mm:02}"),
            body: String::from(text),
            unread: false,
            action: MsgAction::None,
        },
    );
    cap_thread(&mut st.inbox, thread);
}

/// The two reply choices for a thread: (line, phone action or ""). Drafts for deidarazika to edit.
pub(crate) fn replies(st: &ModState, thread: usize) -> [(&'static str, &'static str); 2] {
    let sp = &st.specialists;
    match thread {
        T_MANAGERS => [("Keep it clean.", ""), ("Send me the numbers.", "")],
        T_SQUADS => [("Get over here.", "call_backup"), ("Hold position.", "")],
        T_URGENT => [("Send the boys to go get him.", "prison_launch"), ("Call my SUV. I'll do it myself.", "prison_lead_live")],
        3 if sp.dirty_cop_hired => [("Relax, Kovacs. You'll get paid.", "pay_kovacs_bribe"), ("Clear my stars right now.", "clear_wanted")],
        3 => [("I'll bring the money.", "track_dirty_cop"), ("Back off, Sergeant.", "")],
        4 if sp.accountant_hired => [("Keep the books spotless.", ""), ("Move more into the fronts.", "")],
        4 => [("You're hired.", "hire_accountant"), ("Not now.", "")],
        5 if sp.hacker_hired => [("Good work, Leek.", ""), ("Dig up more dirt.", "")],
        5 => [("You're hired.", "hire_hacker"), ("Not now.", "")],
        6 if sp.soviet_hired => [("Train the elites.", ""), ("Keep the crew sharp.", "")],
        6 => [("You're hired.", "hire_soviet"), ("Not now.", "")],
        7 if sp.lawyer_hired => [("Get my boys out.", "bail_all"), ("Keep the retainers paid.", "")],
        7 => [("You're hired.", "hire_lawyer"), ("Not now.", "")],
        8 => [("Here's your check, Senator.", "pay_senator_payroll"), ("Keep the heat off me.", "")],
        T_UNKNOWN => [("Who is this?", ""), ("What's in the garage?", "")],
        _ => [("Got it.", ""), ("Later.", "")],
    }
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
    // Oldest first for the chat view.
    let msgs: Vec<&InboxMessage> = st.inbox.iter().filter(|m| thread_of(m) == t).collect();
    for (i, m) in msgs.iter().rev().enumerate() {
        if i > 0 {
            j.push(',');
        }
        j.push_str(&format!(
            "{{\"id\":{},\"me\":{},\"from\":\"{}\",\"time\":\"{}\",\"body\":\"{}\",\"act\":\"{}\",\"btn\":\"{}\"}}",
            m.id,
            m.role == ROLE_ME,
            json_escape(&m.sender),
            json_escape(&m.time_str),
            json_escape(&m.body),
            m.action.code(),
            json_escape(m.action.button_label()),
        ));
    }
    j.push_str("],\"replies\":[");
    for (i, (line, act)) in replies(st, t).iter().enumerate() {
        if i > 0 {
            j.push(',');
        }
        j.push_str(&format!("{{\"t\":\"{}\",\"a\":\"{}\"}}", json_escape(line), act));
    }
    j.push_str("]}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(sender: &str, role: u8) -> InboxMessage {
        InboxMessage {
            id: 1,
            sender: String::from(sender),
            role,
            time_str: String::from("12:00"),
            body: String::from("x"),
            unread: true,
            action: MsgAction::None,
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
        push_reply(&mut st, 3, "Relax, Kovacs. You'll get paid.");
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
