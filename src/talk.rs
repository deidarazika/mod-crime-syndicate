//! Crew speech (v0.3.6): drivers, pilots, soldiers and managers say short lines through VIper's
//! shared speech renderer (`viper::speech`): a bubble over the speaker's head while they are in
//! sight, the subtitle line otherwise. Every line goes through the shared queue (one line per ped
//! at a time, higher priority cuts in, repeats within 6 s dropped); the cooldowns here keep fights
//! and status chatter from flooding it. Menu: "Crew speech: On/Off".

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::speech::{self, Mode, Priority, SayOpts, Style};
use viper::{Game, Ped, ScriptHandle, Vec3};

use crate::empire::{gang_colour, VehicleClass};
use crate::mix64;

/// The style key every crew line uses (name tag in the gang colour).
pub(crate) const STYLE: &str = "crew";
/// The name tag colour with no gang colour picked (gold).
const DEFAULT_TAG: u32 = 0xE8A33D;

/// A driver greets the boss walking up within this distance (they hand over at 15 m).
pub(crate) const GREET_M: f32 = 28.0;
/// A soldier this close reports in person (a bubble); further, the report is a subtitle.
const REPORT_NEAR_M: f32 = 30.0;
/// A manager this close talks in person.
pub(crate) const MANAGER_NEAR_M: f32 = 20.0;
/// A manager standing this close starts a bit of small talk now and then.
const MANAGER_CHAT_M: f32 = 8.0;
const MANAGER_CHAT_GAP_MS: u64 = 90_000;

/// Fight callouts: at least this long between any two, and per kind.
const CALLOUT_GAP_MS: u64 = 3_500;
const CONTACT_GAP_MS: u64 = 25_000;
const DOWN_GAP_MS: u64 = 9_000;
const RELOAD_GAP_MS: u64 = 14_000;
const MAN_DOWN_GAP_MS: u64 = 6_000;

/// Runtime speech state (cooldowns and what was last seen in a fight).
#[derive(Default)]
pub(crate) struct Talk {
    last_callout_ms: u64,
    last_contact_ms: u64,
    last_down_ms: u64,
    last_reload_ms: u64,
    last_man_down_ms: u64,
    /// Living enemies and crew at the last fight tick (None: a new fight).
    enemies: Option<usize>,
    crew: Option<usize>,
    /// Manager small talk: (manager id, last time).
    manager_chat: Vec<(u32, u64)>,
    /// Lines sent (for the debug check).
    pub(crate) sent: u32,
    pub(crate) refused: u32,
}

impl Talk {
    /// A new led fight: forget what the last one looked like.
    pub(crate) fn new_fight(&mut self) {
        self.enemies = None;
        self.crew = None;
    }
}

// ---- Line pools ------------------------------------------------------------------------------

const DRIVER_NAMES: &[&str] = &["Manny", "Kiki", "Dre", "Lalo", "Benny", "Shay", "Tito", "Roz", "Junior", "Nico"];

const GREET_CAR: &[&str] = &[
    "Hey boss, where to?",
    "Ready when you are.",
    "Car's warm. Hop in, boss.",
    "Your ride, boss. Where we headed?",
    "Tank's full. Say the word.",
];
const GREET_HELI: &[&str] = &[
    "Hey boss, where to?",
    "Ready when you are.",
    "Rotors are turning. Climb in.",
    "Clear skies, boss. Where to?",
];
const GREET_BOAT: &[&str] = &["Hey boss, where to?", "Ready when you are.", "Water's calm. Climb aboard."];

const ARRIVE_CAR: &[&str] = &["Your ride's here, boss.", "Pulled up for you, boss.", "Made it. Traffic was hell."];
const ARRIVE_HELI: &[&str] = &["Bird's down, boss.", "Landed. She's ready when you are."];
const ARRIVE_BOAT: &[&str] = &["Boat's here, boss.", "Pulled in close for you."];

const HANDOVER: &[&str] = &["She's all yours, boss.", "Keys are in it. Drive safe.", "Take care of her, boss."];
const TAXI_START: &[&str] = &["Got it. Heading there now.", "Sit back, boss. I know the way.", "On our way."];
const TAXI_ARRIVE: &[&str] = &["Here we are, boss.", "This is the spot.", "End of the line, boss."];

const REPORT_WIN: &[&str] = &[
    "Job's done, boss. Clean.",
    "We got it, boss. Money's coming.",
    "All done. Nobody followed us.",
    "Easy work, boss.",
];
const REPORT_FAIL: &[&str] = &["It went bad, boss. We pulled out.", "Cops were all over it, boss.", "We came back empty, boss."];
const REPORT_LOSSES: &[&str] = &["We lost people out there, boss.", "Bad day, boss. Not all of us made it."];
const REPORT_JAILED: &[&str] = &["Some of ours got pinched, boss.", "Cops grabbed a couple of ours, boss."];

const LEAD_WON: &[&str] = &["Good work, boss. Place is ours.", "That's how it's done.", "Nobody left standing, boss."];
const LEAD_LOST: &[&str] = &["We gotta go, boss!", "Pull back! Pull back!", "This is bad, boss. Move!"];
const LEAD_IDLE: &[&str] = &["Nothing's happening, boss. We're out.", "Waste of a day, boss."];
const LEAD_READY: &[&str] = &["Right behind you, boss.", "Say the word, boss.", "We're with you."];

const CONTACT: &[&str] = &["Contact!", "Here they come!", "Hostiles!", "They're shooting!"];
const RELOAD: &[&str] = &["Reloading!", "Cover me, reloading!", "Changing mags!"];
const ENEMY_DOWN: &[&str] = &["Got one!", "He's down!", "One less!"];
const MAN_DOWN: &[&str] = &["Man down!", "We lost one!", "They got one of ours!"];
const CLEAR: &[&str] = &["Clear!", "All clear!", "Area's clear, boss!"];

const MANAGER_HELLO: &[&str] = &["You won't regret this, boss.", "I'll keep the money moving.", "Let's build something, boss."];
const MANAGER_IDLE: &[&str] = &["Quiet day, boss.", "Books are clean, boss.", "Crew's waiting on your word."];
const MANAGER_RECRUITER: &[&str] = &["Still looking for good people, boss.", "Found a few names. Checking them."];

fn pick(pool: &[&'static str], seed: u64) -> &'static str {
    pool[(mix64(seed) % pool.len() as u64) as usize]
}

/// The name a driver or pilot goes by (stable for one delivery).
pub(crate) fn driver_name(seed: u64) -> &'static str {
    pick(DRIVER_NAMES, seed ^ 0xD71E)
}

// ---- Style and sending -----------------------------------------------------------------------

/// The name tag colour: the gang colour, lifted when it would not read on the dark box.
pub(crate) fn tag_colour(colour: u8) -> u32 {
    match gang_colour(colour) {
        None => DEFAULT_TAG,
        Some((r, g, b)) => {
            let lum = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000;
            if lum < 60 {
                0xB8B8C0
            } else {
                ((r as u32) << 16) | ((g as u32) << 8) | b as u32
            }
        }
    }
}

/// Defines (again) the "crew" style in the gang colour.
pub(crate) fn define(g: &Game<'_>, colour: u8) {
    speech::define_style(g, STYLE, Style::new(tag_colour(colour)).icon('★'));
}

/// Says `text` as crew member `name` (the shared queue decides when). Ok when the line went out.
pub(crate) fn say(g: &Game<'_>, talk: &mut Talk, on: bool, ped: &Ped<'_>, name: &str, text: &str, prio: Priority, mode: Mode) -> bool {
    if !on {
        return false;
    }
    let opts = SayOpts::new().style(STYLE).name(name).priority(prio).mode(mode);
    match speech::say(g, ped, text, opts) {
        Ok(()) => {
            talk.sent += 1;
            viper::log!("crime-syndicate: speech [{name}] {text:?}");
            true
        }
        Err(e) => {
            talk.refused += 1;
            viper::log!("crime-syndicate: speech [{name}] {text:?} refused: {e:?}");
            false
        }
    }
}

fn say_handle(g: &Game<'_>, talk: &mut Talk, on: bool, h: Option<ScriptHandle>, name: &str, text: &str, prio: Priority) -> bool {
    match h.and_then(|h| g.ped_from_handle(h)) {
        Some(p) => say(g, talk, on, &p, name, text, prio, Mode::Auto),
        None => false,
    }
}

// ---- Drivers and pilots ----------------------------------------------------------------------

fn class_pool<'a>(class: VehicleClass, car: &'a [&'static str], heli: &'a [&'static str], boat: &'a [&'static str]) -> &'a [&'static str] {
    match class {
        VehicleClass::Heli => heli,
        VehicleClass::Boat | VehicleClass::Seaplane => boat,
        _ => car,
    }
}

/// The driver or pilot pulled up (the vehicle is here and waiting).
pub(crate) fn driver_arrived(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, class: VehicleClass, seed: u64) {
    let line = pick(class_pool(class, ARRIVE_CAR, ARRIVE_HELI, ARRIVE_BOAT), seed ^ g.now_ms());
    say_handle(g, talk, on, drv, driver_name(seed), line, Priority::Normal);
}

/// The boss walked up to the waiting vehicle.
pub(crate) fn driver_greet(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, class: VehicleClass, seed: u64) {
    let line = pick(class_pool(class, GREET_CAR, GREET_HELI, GREET_BOAT), seed ^ g.now_ms());
    say_handle(g, talk, on, drv, driver_name(seed), line, Priority::Normal);
}

/// The driver hands the vehicle over to the boss who walked up.
pub(crate) fn driver_handover(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64) {
    say_handle(g, talk, on, drv, driver_name(seed), pick(HANDOVER, seed ^ g.now_ms()), Priority::Low);
}

/// A ride to the waypoint starts / arrives.
pub(crate) fn driver_taxi(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64, arrived: bool) {
    let pool = if arrived { TAXI_ARRIVE } else { TAXI_START };
    say_handle(g, talk, on, drv, driver_name(seed), pick(pool, seed ^ g.now_ms()), Priority::Normal);
}

// ---- Soldiers --------------------------------------------------------------------------------

/// How an off-screen job ended, for the squad leader's report.
pub(crate) enum Report {
    Won,
    Failed { jailed: usize, kia: usize },
}

/// The squad leader reports a job that ran off screen: nobody is in the world, so it is the
/// subtitle line with the leader's name. Ok when the line went out.
pub(crate) fn job_report(g: &Game<'_>, talk: &mut Talk, on: bool, leader: &str, report: Report) -> bool {
    let Ok(me) = g.player() else { return false };
    let seed = g.now_ms() ^ leader.len() as u64;
    let line = match report {
        Report::Won => pick(REPORT_WIN, seed),
        Report::Failed { kia, .. } if kia > 0 => pick(REPORT_LOSSES, seed),
        Report::Failed { jailed, .. } if jailed > 0 => pick(REPORT_JAILED, seed),
        Report::Failed { .. } => pick(REPORT_FAIL, seed),
    };
    say(g, talk, on, &me, leader, line, Priority::Normal, Mode::Subtitle)
}

/// The crew follows the boss into a real gang base.
pub(crate) fn lead_ready(g: &Game<'_>, talk: &mut Talk, on: bool, crew: &[(String, ScriptHandle)]) {
    if let Some((name, h)) = crew.first() {
        say_handle(g, talk, on, Some(*h), name, pick(LEAD_READY, g.now_ms()), Priority::Normal);
    }
}

/// How a led fight ended, for the callouts and the leader's report.
pub(crate) enum LeadEnd {
    Won,
    Lost,
    Idle,
}

/// The end of a led fight: "Clear!" from one soldier, then the leader's line: in person when a
/// living soldier is close to the boss, the subtitle line otherwise. Ok when the report went out.
pub(crate) fn lead_over(g: &Game<'_>, talk: &mut Talk, on: bool, crew: &[(String, ScriptHandle)], me_pos: Vec3, end: LeadEnd) -> bool {
    let living: Vec<(&String, Ped<'_>)> = crew
        .iter()
        .filter_map(|(n, h)| g.ped_from_handle(*h).filter(|p| crate::is_ped_living(p)).map(|p| (n, p)))
        .collect();
    let near: Vec<&(&String, Ped<'_>)> = living
        .iter()
        .filter(|(_, p)| p.position().is_ok_and(|q| q.distance(me_pos) <= REPORT_NEAR_M))
        .collect();
    let seed = g.now_ms();
    if matches!(end, LeadEnd::Won) {
        if let Some((n, p)) = near.last() {
            say(g, talk, on, p, n, pick(CLEAR, seed), Priority::Normal, Mode::Auto);
        }
    }
    let line = match end {
        LeadEnd::Won => pick(LEAD_WON, seed ^ 1),
        LeadEnd::Lost => pick(LEAD_LOST, seed ^ 1),
        LeadEnd::Idle => pick(LEAD_IDLE, seed ^ 1),
    };
    match near.first() {
        Some((n, p)) => say(g, talk, on, p, n, line, Priority::Normal, Mode::Auto),
        None => {
            let Ok(me) = g.player() else { return false };
            let name = crew.first().map_or("Crew", |(n, _)| n.as_str());
            say(g, talk, on, &me, name, line, Priority::Normal, Mode::Subtitle)
        }
    }
}

/// One second of a led fight: callouts from the squad, each with its own cooldown.
/// `crew` are the soldiers alive and in the world; `enemies` how many enemies are standing.
pub(crate) fn fight_tick(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    crew: &[(&str, Ped<'_>)],
    enemies: usize,
    engaged: bool,
    just_engaged: bool,
    now: u64,
) {
    let prev_enemies = talk.enemies.replace(enemies);
    let prev_crew = talk.crew.replace(crew.len());
    if !on || crew.is_empty() || !engaged {
        return;
    }
    let seed = now;
    let speaker = |i: u64| &crew[(mix64(seed ^ i) % crew.len() as u64) as usize];
    let free = now.saturating_sub(talk.last_callout_ms) >= CALLOUT_GAP_MS;

    // Losing one of ours cuts in over everything else.
    if prev_crew.is_some_and(|c| crew.len() < c) && now.saturating_sub(talk.last_man_down_ms) >= MAN_DOWN_GAP_MS {
        let (n, p) = speaker(1);
        if say(g, talk, on, p, n, pick(MAN_DOWN, seed), Priority::High, Mode::Auto) {
            talk.last_man_down_ms = now;
            talk.last_callout_ms = now;
        }
        return;
    }
    // The fight starts (placed guards: the first tick), or more of them turn up.
    let first = prev_enemies.is_none();
    if just_engaged || first || (free && now.saturating_sub(talk.last_contact_ms) >= CONTACT_GAP_MS && prev_enemies.is_some_and(|e| enemies > e)) {
        let (n, p) = speaker(2);
        if say(g, talk, on, p, n, pick(CONTACT, seed), Priority::Normal, Mode::Auto) {
            talk.last_contact_ms = now;
            talk.last_callout_ms = now;
        }
        return;
    }
    if !free {
        return;
    }
    if enemies > 0 && prev_enemies.is_some_and(|e| enemies < e) && now.saturating_sub(talk.last_down_ms) >= DOWN_GAP_MS {
        let (n, p) = speaker(3);
        if say(g, talk, on, p, n, pick(ENEMY_DOWN, seed), Priority::Low, Mode::Auto) {
            talk.last_down_ms = now;
            talk.last_callout_ms = now;
        }
        return;
    }
    if now.saturating_sub(talk.last_reload_ms) >= RELOAD_GAP_MS {
        // An empty clip in a fight: they are reloading.
        if let Some((n, p)) = crew.iter().find(|(_, p)| p.clip_in_hand().is_ok_and(|c| c == 0) && p.weapon_in_hand().is_ok_and(|w| w.is_some())) {
            if say(g, talk, on, p, n, pick(RELOAD, seed), Priority::Low, Mode::Auto) {
                talk.last_reload_ms = now;
                talk.last_callout_ms = now;
            }
        }
    }
}

// ---- Managers --------------------------------------------------------------------------------

/// A manager's ped, when it is alive and within `reach` m of the boss.
pub(crate) fn manager_near<'g>(g: &'g Game<'_>, peds: &[(u32, ScriptHandle)], id: u32, reach: f32) -> Option<Ped<'g>> {
    let me = g.player().ok()?.position().ok()?;
    let h = peds.iter().find(|(m, _)| *m == id)?.1;
    g.ped_from_handle(h)
        .filter(|p| crate::is_ped_living(p))
        .filter(|p| p.position().is_ok_and(|q| q.distance(me) <= reach))
}

/// The NPC just recruited as a manager says hello.
pub(crate) fn manager_hello(g: &Game<'_>, talk: &mut Talk, on: bool, ped: &Ped<'_>, name: &str) {
    say(g, talk, on, ped, name, pick(MANAGER_HELLO, g.now_ms()), Priority::Normal, Mode::Auto);
}

/// What a manager has to tell the boss in person.
pub(crate) enum ManagerNews<'a> {
    Dispatched { n: usize, job: &'a str },
    Done { job: &'a str },
    Failed { job: &'a str, jailed: &'a [String], kia: &'a [String] },
    Recruited { who: &'a str },
}

/// News a manager would only post in the crew chat, said face to face when they are close.
/// Bad news ("boss, can we talk?") is High priority.
pub(crate) fn manager_news(g: &Game<'_>, talk: &mut Talk, on: bool, ped: &Ped<'_>, name: &str, news: ManagerNews<'_>) -> bool {
    let job_l = |j: &str| j.to_ascii_lowercase();
    let (text, prio) = match news {
        ManagerNews::Dispatched { n, job } => (
            if n == 1 { format!("Sending one of ours on a {}, boss.", job_l(job)) } else { format!("Sending {n} of ours on a {}, boss.", job_l(job)) },
            Priority::Low,
        ),
        ManagerNews::Done { job } => (format!("The {} came through, boss.", job_l(job)), Priority::Normal),
        ManagerNews::Failed { job, jailed, kia } => (
            if let Some(k) = kia.first() {
                format!("Boss, can we talk? We lost {k} on the {}.", job_l(job))
            } else if let Some(j) = jailed.first() {
                let who = j.split(" (").next().unwrap_or(j);
                format!("Boss, can we talk? {who} got locked up.")
            } else {
                format!("Boss, can we talk? The {} went bad.", job_l(job))
            },
            Priority::High,
        ),
        ManagerNews::Recruited { who } => (format!("Brought in someone new: {who}."), Priority::Low),
    };
    say(g, talk, on, ped, name, &text, prio, Mode::Auto)
}

/// Small talk from a manager standing right by the boss (ambient: the player can turn it off,
/// and it never interrupts).
pub(crate) fn manager_chat(g: &Game<'_>, talk: &mut Talk, on: bool, ped: &Ped<'_>, id: u32, name: &str, running: Option<&str>, recruiter: bool, now: u64) {
    if !on {
        return;
    }
    let Some(me) = g.player().ok().and_then(|p| p.position().ok()) else { return };
    if !ped.position().is_ok_and(|q| q.distance(me) <= MANAGER_CHAT_M) {
        return;
    }
    let last = talk.manager_chat.iter().find(|(m, _)| *m == id).map_or(0, |(_, t)| *t);
    if last != 0 && now.saturating_sub(last) < MANAGER_CHAT_GAP_MS {
        return;
    }
    let text = match (running, recruiter) {
        (Some(job), _) => format!("Got a crew out on a {} right now.", job.to_ascii_lowercase()),
        (None, true) => String::from(pick(MANAGER_RECRUITER, now)),
        (None, false) => String::from(pick(MANAGER_IDLE, now)),
    };
    let opts = SayOpts::new().style(STYLE).name(name).priority(Priority::Ambient);
    let ok = speech::say(g, ped, &text, opts).is_ok();
    talk.manager_chat.retain(|(m, _)| *m != id);
    talk.manager_chat.push((id, now));
    if ok {
        talk.sent += 1;
        viper::log!("crime-syndicate: speech [{name}] {text:?} (ambient)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pools_are_short_and_fit_a_bubble() {
        let pools: &[&[&str]] = &[
            GREET_CAR, GREET_HELI, GREET_BOAT, ARRIVE_CAR, ARRIVE_HELI, ARRIVE_BOAT, HANDOVER, TAXI_START, TAXI_ARRIVE,
            REPORT_WIN, REPORT_FAIL, REPORT_LOSSES, REPORT_JAILED, LEAD_WON, LEAD_LOST, LEAD_IDLE, LEAD_READY, CONTACT,
            RELOAD, ENEMY_DOWN, MAN_DOWN, CLEAR, MANAGER_HELLO, MANAGER_IDLE, MANAGER_RECRUITER,
        ];
        for p in pools {
            assert!((2..=6).contains(&p.len()));
            for l in *p {
                assert!(l.len() <= 40, "{l}");
                assert!(l.is_ascii(), "{l}");
            }
        }
        assert!(GREET_CAR.contains(&"Hey boss, where to?") && GREET_CAR.contains(&"Ready when you are."));
    }

    #[test]
    fn picks_vary_and_names_are_stable() {
        let mut seen = Vec::new();
        for s in 0..64u64 {
            let l = pick(GREET_CAR, s);
            if !seen.contains(&l) {
                seen.push(l);
            }
        }
        assert_eq!(seen.len(), GREET_CAR.len());
        assert_eq!(driver_name(42), driver_name(42));
    }

    #[test]
    fn tag_colour_follows_the_gang_colour() {
        assert_eq!(tag_colour(0), DEFAULT_TAG);
        assert_eq!(tag_colour(1), 0xC8101E);
        // Black would vanish on the dark box: lifted to grey.
        assert_eq!(tag_colour(9), 0xB8B8C0);
    }
}
