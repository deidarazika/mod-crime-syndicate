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

use crate::empire::{gang_colour, SpecialistRole, VehicleClass};
use crate::mix64;

/// The style key every crew line uses (name tag in the gang colour).
pub(crate) const STYLE: &str = "crew";
/// v0.6.0: Distinct speech-bubble style keys per speaker role so Jason, Lucia, Crew, Managers,
/// and Specialists are immediately recognizable at a glance!
pub(crate) const STYLE_JASON: &str = "boss_jason";
pub(crate) const STYLE_LUCIA: &str = "boss_lucia";
pub(crate) const STYLE_MANAGER: &str = "manager";
pub(crate) const STYLE_SPECIALIST: &str = "specialist";

/// Distinct 24-bit RGB name-tag & accent colors per speaker role.
pub(crate) const COLOR_JASON: u32 = 0x38BDF8;      // Sky blue
pub(crate) const COLOR_LUCIA: u32 = 0xF43F5E;      // Rose crimson
pub(crate) const COLOR_CREW_DEFAULT: u32 = 0x34D399; // Emerald
pub(crate) const COLOR_MANAGER: u32 = 0xF59E0B;    // Amber gold
pub(crate) const COLOR_SPECIALIST: u32 = 0xC084FC; // Electric violet

/// The name tag colour with no gang colour picked (gold — preserved for `tag_colour(0)` compat).
const DEFAULT_TAG: u32 = 0xE8A33D;

/// v0.6.0: Distinct speaker role driving bubble color & icon in `viper::speech`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpeakerRole {
    Jason,
    Lucia,
    Crew,
    Manager,
    Specialist,
}

impl SpeakerRole {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 5] = [Self::Jason, Self::Lucia, Self::Crew, Self::Manager, Self::Specialist];

    pub(crate) fn style_key(self) -> &'static str {
        match self {
            Self::Jason => STYLE_JASON,
            Self::Lucia => STYLE_LUCIA,
            Self::Crew => STYLE,
            Self::Manager => STYLE_MANAGER,
            Self::Specialist => STYLE_SPECIALIST,
        }
    }

    #[cfg(test)]
    pub(crate) fn default_color(self) -> u32 {
        match self {
            Self::Jason => COLOR_JASON,
            Self::Lucia => COLOR_LUCIA,
            Self::Crew => COLOR_CREW_DEFAULT,
            Self::Manager => COLOR_MANAGER,
            Self::Specialist => COLOR_SPECIALIST,
        }
    }

    pub(crate) fn icon(self) -> char {
        match self {
            Self::Jason => '★',
            Self::Lucia => '♥',
            Self::Crew => '●',
            Self::Manager => '♦',
            Self::Specialist => '♠',
        }
    }
}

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

/// Maximum characters per single speech bubble chunk (88 chars + exact conservative 4-line pixel-width
/// check inside `viper::speech`'s 340px inner width × 4-line box at 20px DejaVu Sans so ZERO
/// phrases ever trigger "…" ellipsis truncation, while avoiding needless 2-bubble splits!).
pub(crate) const BUBBLE_MAX_CHARS: usize = 88;
/// Conservative inner pixel width for 4-line bubble wrap verification (actual `viper::speech` inner
/// width is `340.0 px`; using `308.0 px` gives a ~9.5% safety margin for Flash/Scaleform kerning
/// and bold/wide glyphs so `…` truncation can NEVER occur in-game!).
const BUBBLE_SAFE_PX: f32 = 308.0;
const BUBBLE_MAX_LINES: usize = 4;

/// Conservative DejaVu Sans glyph width estimate at `TEXT_PX = 20.0` (matches `viper::speech::layout`).
fn approx_char_px(c: char) -> f32 {
    match c {
        ' ' => 6.4,
        'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' | '`' => 6.0,
        'f' | 'j' | 'r' | 't' | 'I' | '(' | ')' | '[' | ']' | '-' => 8.2,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' | '–' => 17.8,
        'A'..='Z' | '$' | '&' | '#' => 14.5,
        '0'..='9' => 12.8,
        _ => 12.2,
    }
}

fn approx_word_px(w: &str) -> f32 {
    w.chars().map(approx_char_px).sum()
}

/// Returns how many wrapped lines `text` takes inside `BUBBLE_SAFE_PX` at 20px DejaVu Sans.
pub(crate) fn estimate_bubble_lines(text: &str) -> usize {
    let space_px = approx_char_px(' ');
    let mut lines = 0usize;
    let mut cur_w = 0.0f32;
    for word in text.split_whitespace() {
        let ww = approx_word_px(word);
        if cur_w == 0.0 {
            lines = 1;
            cur_w = ww;
        } else if cur_w + space_px + ww <= BUBBLE_SAFE_PX {
            cur_w += space_px + ww;
        } else {
            lines += 1;
            cur_w = ww;
        }
    }
    lines
}

/// Whether `text` fits cleanly inside one `viper::speech` 4-line bubble without `…` truncation.
pub(crate) fn fits_single_bubble(text: &str, max_chars: usize) -> bool {
    text.chars().count() <= max_chars && estimate_bubble_lines(text) <= BUBBLE_MAX_LINES
}
/// Pause (ms) between consecutive chunks in `talk`'s sequencer — strictly greater than
/// `viper::speech`'s `Limits::default().gap_ms` (350 ms) so each bubble has completely finished
/// and cleared before the next bubble + subtitle pair fires in 1:1 lockstep!
pub(crate) const SPEECH_BOARD_GAP_MS: u64 = 550;
/// v0.5.8: maximum distance (metres) a driver/pilot may be from the boss and still speak queued
/// ride/request lines — once shoved out or > 30 m away, their remaining lines are cancelled!
pub(crate) const DRIVER_TALK_MAX_M: f32 = 30.0;

/// v0.5.8: pure proximity & vehicle-occupancy gate for driver/pilot dialogue.
pub(crate) fn should_keep_driver_speech(alive: bool, in_expected_veh: bool, dist_m: f32) -> bool {
    alive && in_expected_veh && dist_m <= DRIVER_TALK_MAX_M
}

/// Queued speech-bubble chunk waiting for the current speaker's bubble to finish reading time.
#[derive(Clone, Debug)]
struct SpeechChunk {
    ped: ScriptHandle,
    name: String,
    text: String,
    role: SpeakerRole,
    prio: Priority,
    mode: Mode,
    also_subtitle: bool,
    /// When set, the speaker must still be alive, seated in this vehicle, and `<= DRIVER_TALK_MAX_M`
    /// from the player — otherwise all remaining chunks for this speaker are cancelled!
    veh: Option<ScriptHandle>,
    max_dist: Option<f32>,
}

/// Runtime speech state (cooldowns, coordinated multi-chunk bubble sequencer, and fight tracking).
/// v1.0.0-beta.2: Minimum cooldown before the exact same dialogue line can repeat (25 seconds).
pub(crate) const SPEECH_REPEAT_COOLDOWN_MS: u64 = 25_000;

/// v1.0.0-beta.5: Pure predicate determining whether speech bubbles should be suppressed right now
/// (cutscenes, Photo Mode / Pause Menu via `!owns_gameplay_pad`, active Phone UI, or ambient
/// chatter during an active police chase!).
pub(crate) fn should_suppress_speech(
    in_cutscene: bool,
    phone_open: bool,
    wanted: u32,
    is_ambient: bool,
) -> bool {
    in_cutscene || phone_open || (is_ambient && wanted > 0)
}

/// v1.0.0-beta.5: Extended suppression check including GTA VI Photo Mode / Pause Menu (`!owns_pad`).
pub(crate) fn should_suppress_speech_full(
    in_cutscene: bool,
    owns_gameplay_pad: bool,
    phone_open: bool,
    wanted: u32,
    is_ambient: bool,
) -> bool {
    !owns_gameplay_pad || should_suppress_speech(in_cutscene, phone_open, wanted, is_ambient)
}

fn hash_speech_line(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Default)]
pub(crate) struct Talk {
    last_callout_ms: u64,
    last_contact_ms: u64,
    last_down_ms: u64,
    last_reload_ms: u64,
    last_man_down_ms: u64,
    /// v1.0.0-beta.2: Recent spoken line hashes `(line_hash, spoken_ms)` to cap dialogue repeats!
    recent_lines: Vec<(u64, u64)>,
    /// v1.0.0-beta.2: True while SYNDICATE OS phone is open so bubbles never overlap the phone!
    pub(crate) phone_open: bool,
    /// Living enemies and crew at the last fight tick (None: a new fight).
    enemies: Option<usize>,
    crew: Option<usize>,
    /// Manager small talk: (manager id, last time).
    manager_chat: Vec<(u32, u64)>,
    /// v0.3.11 ride small talk: the last chat (ms), the lines of a story still to come (each with
    /// when it is due), and the recently told entries (no repeats until the pool is used up).
    ride_last_ms: u64,
    ride_queue: Vec<(u64, String, Priority)>,
    ride_told: Vec<u16>,
    /// v0.5.8: active driver & vehicle owning `ride_queue` so shoved-out/distant drivers stop talking.
    ride_speaker: Option<ScriptHandle>,
    ride_veh: Option<ScriptHandle>,
    /// v0.5.7: coordinated multi-chunk speech-bubble queue so long lines split cleanly across
    /// sequential bubbles and other NPCs never talk over or get ahead of the current speaker!
    seq_queue: Vec<SpeechChunk>,
    seq_busy_until_ms: u64,
    seq_active_ped: Option<ScriptHandle>,
    /// v0.3.12: the boss asked the driver to talk (the next chat comes now).
    pub(crate) chat_now: bool,
    /// v0.3.15: the boss's ask got a line out (the ride counts it as one of its asks). An ask
    /// whose line the speech queue refused is not counted (deidara zika: "no bubble, yet one ask
    /// gone").
    pub(crate) asked_said: bool,
    /// The last job's result for the chat: Some(true) a win, Some(false) a loss (losses: KIA).
    pub(crate) last_job: Option<(bool, u32)>,
    /// Lines sent (for the debug check).
    pub(crate) sent: u32,
    pub(crate) refused: u32,
}

/// v0.5.7 / v0.5.9 / v0.8.2: splits a long line into balanced, readable bubble-sized chunks
/// (`<= max_chars` each) at clean sentence, clause, or word boundaries — NEVER dropping words,
/// punctuation, or characters, NEVER splitting lines that already fit in a single bubble, and
/// NEVER stranding a tiny 1–2 word orphan on the final bubble when a balanced split exists!
pub(crate) fn split_speech_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return Vec::new();
    }
    // Collapse internal runs of whitespace into single spaces so word-boundary joins are exact.
    let mut norm = String::with_capacity(trimmed.len());
    let mut prev_ws = false;
    for c in trimmed.chars() {
        if c.is_whitespace() {
            if !prev_ws {
                norm.push(' ');
                prev_ws = true;
            }
        } else {
            norm.push(c);
            prev_ws = false;
        }
    }
    let norm = norm.trim();
    if fits_single_bubble(norm, max_chars) {
        return alloc::vec![String::from(norm)];
    }

    let mut out: Vec<String> = Vec::new();
    let mut rest = norm;
    while !rest.is_empty() {
        if fits_single_bubble(rest, max_chars) {
            out.push(String::from(rest));
            break;
        }
        let rest_chars = rest.chars().count();
        // Effective char cap for this chunk so `estimate_bubble_lines` ALSO stays <= 4 lines!
        let mut eff_max = max_chars.min(rest_chars.saturating_sub(1)).max(1);
        while eff_max > 16 {
            let b = rest.char_indices().nth(eff_max).map_or(rest.len(), |(i, _)| i);
            if estimate_bubble_lines(&rest[..b]) <= BUBBLE_MAX_LINES {
                break;
            }
            eff_max -= 4;
        }
        // Minimum number of chunks needed for `rest` and the balanced target length for this chunk.
        let chunks_needed = ((rest_chars + eff_max - 1) / eff_max).max(2);
        let ideal_chars = (rest_chars + chunks_needed - 1) / chunks_needed;
        // Never leave more than `(chunks_needed - 1) * eff_max` in the tail (which would add an
        // unnecessary extra bubble), and never exceed `eff_max` in the head.
        let max_tail_chars = (chunks_needed - 1) * eff_max;
        let min_chars = rest_chars.saturating_sub(max_tail_chars).max(1);
        let max_valid_chars = eff_max.min(rest_chars.saturating_sub(1));
        // Anti-orphan floor: when splitting into 2 bubbles, avoid leaving a tiny 1–2 word tail or
        // tiny head whenever a balanced split exists.
        let min_side_chars = if chunks_needed == 2 && rest_chars >= 24 {
            (rest_chars / 4).clamp(12, 24)
        } else {
            0
        };

        // Byte index of the `eff_max`-th character boundary (hard ceiling).
        let limit_byte = rest
            .char_indices()
            .nth(eff_max)
            .map_or(rest.len(), |(i, _)| i);
        let window = &rest[..limit_byte];

        // Collect all valid boundary candidates `(cut_byte, tier, head_chars, tail_chars)`:
        // Tier 0 = sentence end (`. `, `! `, `? `), Tier 1 = clause (`; `, `: `, `, `, ` — `, ` - `),
        // Tier 2 = plain word boundary (` `).
        let mut candidates: Vec<(usize, u8, usize, usize)> = Vec::new();
        let mut push_cand = |cut: usize, tier: u8| {
            if cut == 0 || cut > limit_byte || !rest.is_char_boundary(cut) {
                return;
            }
            let head_str = rest[..cut].trim();
            let tail_str = rest[cut..].trim_start();
            if head_str.is_empty() || tail_str.is_empty() {
                return;
            }
            let hc = head_str.chars().count();
            let tc = tail_str.chars().count();
            if hc >= min_chars
                && hc <= max_valid_chars
                && tc <= max_tail_chars
                && estimate_bubble_lines(head_str) <= BUBBLE_MAX_LINES
            {
                candidates.push((cut, tier, hc, tc));
            }
        };

        for sep in [". ", "! ", "? "] {
            let mut offset = 0;
            while let Some(pos) = window[offset..].find(sep) {
                let end = offset + pos + 1; // keep punctuation on chunk 1
                push_cand(end, 0);
                offset += pos + sep.len();
            }
        }
        for sep in ["; ", ": ", ", "] {
            let mut offset = 0;
            while let Some(pos) = window[offset..].find(sep) {
                let end = offset + pos + 1;
                push_cand(end, 1);
                offset += pos + sep.len();
            }
        }
        for sep in [" — ", " - "] {
            let mut offset = 0;
            while let Some(pos) = window[offset..].find(sep) {
                let end = offset + pos + sep.len() - 1; // keep dash intact at end of chunk 1
                push_cand(end, 1);
                offset += pos + sep.len();
            }
        }
        for (pos, ch) in window.char_indices() {
            if ch == ' ' {
                push_cand(pos, 2);
            }
        }
        if rest[limit_byte..].starts_with(' ') {
            push_cand(limit_byte, 2);
        }

        // Choose the best balanced candidate:
        // 1. Prefer candidates that satisfy the anti-orphan balance rule on BOTH sides (and at
        //    least 2 words on the final tail when `chunks_needed == 2` and `rest` has >= 4 words).
        // 2. Among eligible candidates, prefer lower tier (sentence > clause > word), then closest
        //    head length to `ideal_chars`.
        let multi_word_rest = rest.split_whitespace().count() >= 4;
        let is_balanced = |&(cut, _, hc, tc): &(usize, u8, usize, usize)| -> bool {
            if min_side_chars == 0 {
                return true;
            }
            if hc < min_side_chars || tc < min_side_chars {
                return false;
            }
            if multi_word_rest {
                let tail_words = rest[cut..].split_whitespace().count();
                if tail_words < 2 {
                    return false;
                }
            }
            true
        };

        let score = |&(_, tier, hc, _): &(usize, u8, usize, usize)| -> (u8, usize) {
            (tier, hc.abs_diff(ideal_chars))
        };

        let chosen = candidates
            .iter()
            .filter(|c| is_balanced(c))
            .min_by_key(|c| score(c))
            .or_else(|| candidates.iter().min_by_key(|c| score(c)))
            .map(|&(cut, _, _, _)| cut)
            .or_else(|| {
                // If `chunks_needed` was too tight for a word boundary (e.g. 175 chars with max 88),
                // fall back to the last clean word boundary inside `window` so we NEVER split a word!
                window.rfind(' ').filter(|&pos| pos > 0)
            });

        let cut = chosen.unwrap_or(limit_byte);
        let head = rest[..cut].trim();
        if !head.is_empty() {
            out.push(String::from(head));
        }
        rest = rest[cut..].trim_start();
    }
    out
}

/// v0.5.7 / v0.5.9 / v0.8.2: comfortable reading duration for one speech bubble chunk (ms).
/// Passed explicitly to BOTH `SayOpts::secs(...)` AND `g.subtitle(...)` so bubble and subtitle
/// have identical lifetimes!
pub(crate) fn chunk_read_ms(chunk: &str) -> u64 {
    let chars = chunk.chars().count() as u64;
    (1_600 + chars * 60).clamp(3_000, 6_800)
}

/// v0.5.9: pure 1:1 chunk timeline calculator returning `(emit_at_ms, duration_ms, chunk_text)`
/// for every chunk of `text`, spaced by `duration_ms + SPEECH_BOARD_GAP_MS`.
#[cfg(test)]
pub(crate) fn schedule_chunk_timeline(text: &str, start_ms: u64) -> Vec<(u64, u64, String)> {
    let mut t = start_ms;
    let mut out = Vec::new();
    for c in split_speech_chunks(text, BUBBLE_MAX_CHARS) {
        let dur = chunk_read_ms(&c);
        out.push((t, dur, c));
        t += dur + SPEECH_BOARD_GAP_MS;
    }
    out
}

/// Whether the coordinated speech-bubble sequencer is currently holding the floor for a speaker.
pub(crate) fn is_speaking(talk: &Talk, now: u64) -> bool {
    !talk.seq_queue.is_empty() || now < talk.seq_busy_until_ms
}

/// v0.5.8: immediately cancels ALL queued speech-bubble chunks and ride-story lines for `ped`
/// (e.g. when a driver is dismissed, shoved out of their vehicle, dies, or falls > 30 m behind).
pub(crate) fn cancel_speaker(talk: &mut Talk, ped: ScriptHandle) {
    talk.seq_queue.retain(|c| c.ped != ped);
    if talk.seq_active_ped == Some(ped) {
        talk.seq_active_ped = None;
        talk.seq_busy_until_ms = 0;
    }
    if talk.ride_speaker == Some(ped) {
        talk.ride_queue.clear();
        talk.ride_speaker = None;
        talk.ride_veh = None;
    }
}

/// Live check: is `ped_h` alive, still seated inside `expected_veh` (if specified), and within
/// `max_dist` metres of the player?
fn speaker_in_range(g: &Game<'_>, ped_h: ScriptHandle, expected_veh: Option<ScriptHandle>, max_dist: Option<f32>) -> bool {
    let Some(p) = g.ped_from_handle(ped_h) else {
        return false;
    };
    let alive = crate::is_ped_living(&p);
    let in_veh = match expected_veh {
        Some(vh) => g
            .vehicle_from_handle(vh)
            .is_some_and(|v| p.vehicle().ok().flatten().is_some_and(|cv| cv.address() == v.address())),
        None => true,
    };
    let dist_m = match max_dist {
        Some(_) => {
            let Ok(me) = g.player() else { return false };
            match (me.position().ok(), p.position().ok()) {
                (Some(a), Some(b)) => a.distance(b),
                _ => f32::MAX,
            }
        }
        None => 0.0,
    };
    match max_dist {
        Some(limit) => should_keep_driver_speech(alive, in_veh, dist_m) && dist_m <= limit,
        None => alive && in_veh,
    }
}

impl Talk {
    /// A new led fight: forget what the last one looked like.
    pub(crate) fn new_fight(&mut self) {
        self.enemies = None;
        self.crew = None;
    }
}

// ---- Line pools ------------------------------------------------------------------------------

/// v0.5.0: gender-matched driver/pilot name pools so female NPC models never get male names like "Lalo".
pub(crate) const MALE_DRIVER_NAMES: &[&str] = &[
    "Manny", "Dre", "Lalo", "Benny", "Tito", "Junior", "Nico", "Mateo", "Carlos", "Hector",
];
pub(crate) const FEMALE_DRIVER_NAMES: &[&str] = &[
    "Elena", "Sofia", "Camila", "Valentina", "Carmen", "Maya", "Kiki", "Roz", "Luciana", "Nadia",
];

const GREET_CAR: &[&str] = &[
    "Hey boss, where to?",
    "Ready when you are.",
    "Car's warm. Hop in, boss.",
    "Your ride, boss. Where we headed?",
    "Tank's full. Say the word.",
];
/// v1.0.0-beta.7: Alignment-reactive driver greetings (`Professional` = respected, `Psycho` = nervous/feared).
pub(crate) const GREET_CAR_PRO: &[&str] = &[
    "Good to see you, boss. Ride's clean and on schedule.",
    "Right on time, boss. Everything's squared away.",
    "Always a pleasure, boss. Where are we headed?",
];
pub(crate) const GREET_CAR_PSYCHO: &[&str] = &[
    "H-hey boss! Car's warmed up, didn't scratch a thing, I swear!",
    "Right here, boss — please, just tell me where to drive.",
    "Don't shoot, it's me! Doors unlocked, boss, ready whenever!",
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

const TROUBLE_WARN: &[&str] = &["Boss, it's getting hot here!", "Cops all over, boss. Hurry it up!", "I don't like this, boss!"];
const TROUBLE_LEAVE: &[&str] = &["I'm out, boss! Call me when it's calm!", "Too hot! I'm gone, boss!", "Sorry boss, can't stay!"];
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
pub(crate) const LEAD_READY_PRO: &[&str] = &[
    "Formation locked, boss. Clean angles.",
    "Disciplined and ready, boss. On your mark.",
    "Comms clear, boss. In and out like pros.",
];
pub(crate) const LEAD_READY_PSYCHO: &[&str] = &[
    "Say the word, boss — nobody walks out breathing!",
    "Whatever you want burned down, boss — just don't look at us like that!",
    "Safeties off! Let's leave 'em in pieces before the boss loses patience!",
];

const CONTACT: &[&str] = &["Contact!", "Here they come!", "Hostiles!", "They're shooting!"];
pub(crate) const CONTACT_PRO: &[&str] = &["Targets sighted — keep civilians clear!", "Contact front — clean bursts!", "Armed hostiles — stay tight!"];
pub(crate) const CONTACT_PSYCHO: &[&str] = &["FRESH MEAT! Tear 'em apart!", "Light 'em ALL up — leave zero witnesses!", "Kill 'em all before the boss gets mad!"];
const RELOAD: &[&str] = &["Reloading!", "Cover me, reloading!", "Changing mags!"];
const ENEMY_DOWN: &[&str] = &["Got one!", "He's down!", "One less!"];
pub(crate) const ENEMY_DOWN_PRO: &[&str] = &["Target neutralized.", "Hostile down — clean shot.", "One down, moving up."];
pub(crate) const ENEMY_DOWN_PSYCHO: &[&str] = &["Dropped him! Heh — boss is gonna love that!", "Painted the pavement with him!", "Down! Keep shooting or we're next!"];

pub(crate) fn greet_car_pool(tone: crate::natives::ProfileTone) -> &'static [&'static str] {
    match tone {
        crate::natives::ProfileTone::Professional => GREET_CAR_PRO,
        crate::natives::ProfileTone::Street => GREET_CAR,
        crate::natives::ProfileTone::Psycho => GREET_CAR_PSYCHO,
    }
}

pub(crate) fn lead_ready_pool(tone: crate::natives::ProfileTone) -> &'static [&'static str] {
    match tone {
        crate::natives::ProfileTone::Professional => LEAD_READY_PRO,
        crate::natives::ProfileTone::Street => LEAD_READY,
        crate::natives::ProfileTone::Psycho => LEAD_READY_PSYCHO,
    }
}

pub(crate) fn contact_pool(tone: crate::natives::ProfileTone) -> &'static [&'static str] {
    match tone {
        crate::natives::ProfileTone::Professional => CONTACT_PRO,
        crate::natives::ProfileTone::Street => CONTACT,
        crate::natives::ProfileTone::Psycho => CONTACT_PSYCHO,
    }
}

pub(crate) fn enemy_down_pool(tone: crate::natives::ProfileTone) -> &'static [&'static str] {
    match tone {
        crate::natives::ProfileTone::Professional => ENEMY_DOWN_PRO,
        crate::natives::ProfileTone::Street => ENEMY_DOWN,
        crate::natives::ProfileTone::Psycho => ENEMY_DOWN_PSYCHO,
    }
}
const MAN_DOWN: &[&str] = &["Man down!", "We lost one!", "They got one of ours!"];
const CLEAR: &[&str] = &["Clear!", "All clear!", "Area's clear, boss!"];

const MANAGER_HELLO: &[&str] = &["You won't regret this, boss.", "I'll keep the money moving.", "Let's build something, boss."];
const MANAGER_IDLE: &[&str] = &["Quiet day, boss.", "Books are clean, boss.", "Crew's waiting on your word."];
const MANAGER_RECRUITER: &[&str] = &["Still looking for good people, boss.", "Found a few names. Checking them."];

fn pick(pool: &[&'static str], seed: u64) -> &'static str {
    pool[(mix64(seed) % pool.len() as u64) as usize]
}

/// The name a driver or pilot goes by, matched to gender (stable for one delivery).
pub(crate) fn driver_name_for(seed: u64, female: bool) -> &'static str {
    let pool = if female { FEMALE_DRIVER_NAMES } else { MALE_DRIVER_NAMES };
    pick(pool, seed ^ 0xD71E)
}

/// Resolves the driver/pilot's name: recurring "Pequod"-style specialists always use their
/// dedicated name (`Vega`, `Rico`, `Marco`, `Morales`, `Carmen`), falling back to a gender-matched
/// name from the ped's actual rig!
pub(crate) fn driver_name_of(g: &Game<'_>, drv: Option<ScriptHandle>, seed: u64) -> &'static str {
    if let Some(spec) = crate::empire::specialist_for_ped(g, drv) {
        return spec.name;
    }
    let female = drv
        .and_then(|h| g.ped_from_handle(h))
        .is_some_and(|p| crate::ped_is_female(&p));
    driver_name_for(seed, female)
}

/// Default male fallback name for unit tests / no-ped contexts.
#[cfg(test)]
pub(crate) fn driver_name(seed: u64) -> &'static str {
    driver_name_for(seed, false)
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

static CREW_TAG_COLOR: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(COLOR_CREW_DEFAULT);

fn role_color_now(role: SpeakerRole) -> u32 {
    match role {
        SpeakerRole::Jason => COLOR_JASON,
        SpeakerRole::Lucia => COLOR_LUCIA,
        SpeakerRole::Crew => CREW_TAG_COLOR.load(core::sync::atomic::Ordering::Relaxed),
        SpeakerRole::Manager => COLOR_MANAGER,
        SpeakerRole::Specialist => COLOR_SPECIALIST,
    }
}

/// Defines (again) all 5 distinct speaker styles in `viper::speech` and updates the active Crew
/// tag color for our dedicated smooth rounded `speech_ui` renderer:
/// Jason (sky blue ★), Lucia (rose crimson ♥), Crew (gang colour / emerald ●),
/// Managers (amber gold ♦), and Specialists (violet ♠).
pub(crate) fn define(g: &Game<'_>, colour: u8) {
    let crew_col = if colour == 0 { COLOR_CREW_DEFAULT } else { tag_colour(colour) };
    CREW_TAG_COLOR.store(crew_col, core::sync::atomic::Ordering::Relaxed);
    speech::define_style(g, STYLE_JASON, Style::new(COLOR_JASON).icon(SpeakerRole::Jason.icon()));
    speech::define_style(g, STYLE_LUCIA, Style::new(COLOR_LUCIA).icon(SpeakerRole::Lucia.icon()));
    speech::define_style(g, STYLE, Style::new(crew_col).icon(SpeakerRole::Crew.icon()));
    speech::define_style(g, STYLE_MANAGER, Style::new(COLOR_MANAGER).icon(SpeakerRole::Manager.icon()));
    speech::define_style(g, STYLE_SPECIALIST, Style::new(COLOR_SPECIALIST).icon(SpeakerRole::Specialist.icon()));
}

/// Emits one already-sized speech chunk immediately to `viper::speech` and (optionally) to the
/// game subtitle bar with the **exact same `dur_ms`** (`SayOpts::secs`) so bubble and subtitle
/// appear, hold, and clear in strict 1:1 lockstep! Suppressed cleanly during cutscenes.
fn say_raw(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    ped: &Ped<'_>,
    name: &str,
    text: &str,
    role: SpeakerRole,
    prio: Priority,
    mode: Mode,
    also_subtitle: bool,
) -> bool {
    if g.cutscene_active() || !g.player().is_ok_and(|p| p.is_alive()) {
        return false;
    }
    // v0.9.2 / v1.0.0-beta.6: Clear any previous active bubble for this exact speaker before
    // emitting the new chunk so TWO simultaneous bubbles for the same speaker NEVER appear, and
    // route through our smooth rounded non-truncated `speech_ui` renderer (with `viper::speech`
    // fallback if needed)!
    let _ = speech::clear(g, ped);
    crate::speech_ui::clear_ped(ped);
    let dur_ms = chunk_read_ms(text);
    let dur_secs = dur_ms as f32 / 1000.0;
    if also_subtitle {
        let _ = g.subtitle(&format!("{name}: {text}"), dur_ms as u32);
    }
    if !on {
        return also_subtitle;
    }
    if mode != Mode::Subtitle
        && crate::speech_ui::push_bubble(
            g,
            ped,
            name,
            role.icon(),
            role_color_now(role),
            text,
            dur_ms,
            prio,
        )
    {
        talk.sent += 1;
        viper::log!("crime-syndicate: speech_ui [{name}/{:?}] ({dur_secs:.1}s) {text:?}", role);
        return true;
    }
    // When we already drive the game subtitle bar directly in 1:1 lockstep (`also_subtitle`),
    // keep `viper::speech` in `Mode::Bubble` so it never fights over the subtitle bar!
    let eff_mode = if also_subtitle && mode == Mode::Auto {
        Mode::Bubble
    } else {
        mode
    };
    let opts = SayOpts::new()
        .style(role.style_key())
        .name(name)
        .priority(prio)
        .mode(eff_mode)
        .secs(dur_secs);
    match speech::say(g, ped, text, opts) {
        Ok(()) => {
            talk.sent += 1;
            viper::log!("crime-syndicate: speech [{name}/{:?}] ({dur_secs:.1}s) {text:?}", role);
            true
        }
        Err(e) => {
            talk.refused += 1;
            viper::log!("crime-syndicate: speech [{name}/{:?}] {text:?} refused: {e:?}", role);
            false
        }
    }
}

/// v0.5.7 / v0.6.0: queues a line through the coordinated multi-chunk speech sequencer with an
/// explicit `SpeakerRole` so every character speaks in their own distinct bubble color!
pub(crate) fn say_coordinated_role(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    ped: &Ped<'_>,
    name: &str,
    text: &str,
    role: SpeakerRole,
    prio: Priority,
    mode: Mode,
    also_subtitle: bool,
) -> bool {
    say_coordinated_scoped_role(g, talk, on, ped, name, text, role, prio, mode, also_subtitle, None, None)
}

/// Backwards-compatible wrapper defaulting to `SpeakerRole::Crew`.
#[allow(dead_code)]
pub(crate) fn say_coordinated(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    ped: &Ped<'_>,
    name: &str,
    text: &str,
    prio: Priority,
    mode: Mode,
    also_subtitle: bool,
) -> bool {
    say_coordinated_role(g, talk, on, ped, name, text, SpeakerRole::Crew, prio, mode, also_subtitle)
}

/// v0.5.8 / v0.6.0: coordinated multi-chunk speech with explicit speaker role + optional
/// vehicle-occupancy & distance guard.
#[allow(clippy::too_many_arguments)]
pub(crate) fn say_coordinated_scoped_role(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    ped: &Ped<'_>,
    name: &str,
    text: &str,
    role: SpeakerRole,
    prio: Priority,
    mode: Mode,
    also_subtitle: bool,
    veh: Option<ScriptHandle>,
    max_dist: Option<f32>,
) -> bool {
    let chunks = split_speech_chunks(text, BUBBLE_MAX_CHARS);
    if chunks.is_empty() {
        return false;
    }
    let now = g.now_ms();
    let is_ambient = matches!(prio, Priority::Low | Priority::Normal);
    let (wanted, pad_ok) = match g.player() {
        Ok(me) => (
            me.wanted_level().unwrap_or(0),
            crate::empire::is_gameplay_pad_allowed(g, &me, now),
        ),
        Err(_) => (0, true),
    };
    if should_suppress_speech_full(g.cutscene_active(), pad_ok, talk.phone_open, wanted, is_ambient) {
        return false;
    }
    // v1.0.0-beta.2: Cap dialogue repeats so the exact same line never spams within 25 seconds!
    let line_h = hash_speech_line(text);
    talk.recent_lines.retain(|&(_, ts)| now.saturating_sub(ts) < SPEECH_REPEAT_COOLDOWN_MS);
    if is_ambient && talk.recent_lines.iter().any(|&(h, _)| h == line_h) {
        return false;
    }
    if talk.recent_lines.len() < 32 {
        talk.recent_lines.push((line_h, now));
    }
    let handle = ped.handle().unwrap_or(ScriptHandle::NONE);
    if (veh.is_some() || max_dist.is_some()) && !speaker_in_range(g, handle, veh, max_dist) {
        cancel_speaker(talk, handle);
        return false;
    }
    let busy = is_speaking(talk, now);

    if !busy {
        let first = &chunks[0];
        let ok = say_raw(g, talk, on, ped, name, first, role, prio, mode, also_subtitle);
        let dur = chunk_read_ms(first) + SPEECH_BOARD_GAP_MS;
        talk.seq_busy_until_ms = now + dur;
        talk.seq_active_ped = Some(handle);
        for chunk in chunks.into_iter().skip(1) {
            talk.seq_queue.push(SpeechChunk {
                ped: handle,
                name: String::from(name),
                text: chunk,
                role,
                prio,
                mode,
                also_subtitle,
                veh,
                max_dist,
            });
        }
        return ok;
    }

    // Hold behind the active speaker so nobody gets ahead of a multi-chunk line!
    if talk.seq_queue.len() < 24 {
        for chunk in chunks {
            talk.seq_queue.push(SpeechChunk {
                ped: handle,
                name: String::from(name),
                text: chunk,
                role,
                prio,
                mode,
                also_subtitle,
                veh,
                max_dist,
            });
        }
    }
    true
}

/// Backwards-compatible wrapper defaulting to `SpeakerRole::Crew`.
#[allow(dead_code)]
pub(crate) fn say_coordinated_scoped(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    ped: &Ped<'_>,
    name: &str,
    text: &str,
    prio: Priority,
    mode: Mode,
    also_subtitle: bool,
    veh: Option<ScriptHandle>,
    max_dist: Option<f32>,
) -> bool {
    say_coordinated_scoped_role(g, talk, on, ped, name, text, SpeakerRole::Crew, prio, mode, also_subtitle, veh, max_dist)
}

/// v0.5.7 / v0.5.9 / v0.6.0: advances the coordinated multi-chunk speech-bubble queue.
pub(crate) fn tick_speech_queue(g: &Game<'_>, talk: &mut Talk, on: bool, now: u64) {
    if g.cutscene_active() || talk.seq_queue.is_empty() || now < talk.seq_busy_until_ms {
        return;
    }
    while !talk.seq_queue.is_empty() {
        let next = talk.seq_queue.remove(0);
        if (next.veh.is_some() || next.max_dist.is_some())
            && !speaker_in_range(g, next.ped, next.veh, next.max_dist)
        {
            viper::log!(
                "crime-syndicate: cancelled queued driver dialogue for {} (removed or > {:.0} m away)",
                next.name,
                next.max_dist.unwrap_or(DRIVER_TALK_MAX_M)
            );
            cancel_speaker(talk, next.ped);
            continue;
        }
        let dur_ms = chunk_read_ms(&next.text);
        talk.seq_busy_until_ms = now + dur_ms + SPEECH_BOARD_GAP_MS;
        talk.seq_active_ped = Some(next.ped);
        if let Some(p) = g.ped_from_handle(next.ped) {
            let _ = say_raw(g, talk, on, &p, &next.name, &next.text, next.role, next.prio, next.mode, next.also_subtitle);
        } else if next.also_subtitle {
            let _ = g.subtitle(&format!("{}: {}", next.name, next.text), dur_ms as u32);
        }
        return;
    }
}

/// v0.6.0: Says `text` with an explicit `SpeakerRole` (distinct bubble color & icon).
pub(crate) fn say_role(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    ped: &Ped<'_>,
    name: &str,
    text: &str,
    role: SpeakerRole,
    prio: Priority,
    mode: Mode,
) -> bool {
    if !on {
        return false;
    }
    if !fits_single_bubble(text, BUBBLE_MAX_CHARS) || is_speaking(talk, g.now_ms()) {
        return say_coordinated_role(g, talk, on, ped, name, text, role, prio, mode, false);
    }
    say_raw(g, talk, on, ped, name, text, role, prio, mode, false)
}

/// Says `text` as crew member `name` (splitting long lines cleanly into coordinated sequential
/// bubbles whenever `text` exceeds `BUBBLE_MAX_CHARS`).
pub(crate) fn say(g: &Game<'_>, talk: &mut Talk, on: bool, ped: &Ped<'_>, name: &str, text: &str, prio: Priority, mode: Mode) -> bool {
    say_role(g, talk, on, ped, name, text, SpeakerRole::Crew, prio, mode)
}

fn driver_role(g: &Game<'_>, h: Option<ScriptHandle>) -> SpeakerRole {
    if crate::empire::specialist_for_ped(g, h).is_some() {
        SpeakerRole::Specialist
    } else {
        SpeakerRole::Crew
    }
}

fn say_handle(g: &Game<'_>, talk: &mut Talk, on: bool, h: Option<ScriptHandle>, name: &str, text: &str, prio: Priority) -> bool {
    let role = driver_role(g, h);
    match h.and_then(|h| g.ped_from_handle(h)) {
        Some(p) => say_role(g, talk, on, &p, name, text, role, prio, Mode::Auto),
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
    let line = if class == VehicleClass::Car {
        "Pulled up for you, boss."
    } else {
        pick(class_pool(class, ARRIVE_CAR, ARRIVE_HELI, ARRIVE_BOAT), seed ^ g.now_ms())
    };
    say_handle(g, talk, on, drv, driver_name_of(g, drv, seed), line, Priority::High);
}

/// v0.5.6 / v0.5.9: dedicated arrival line for both regular syndicate drivers and the Manager SUV
/// driver — emitted in 1:1 lockstep with subtitle and suppressed during cutscenes.
pub(crate) fn say_pulled_up(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64) {
    let name = driver_name_of(g, drv, seed);
    let role = driver_role(g, drv);
    if let Some(p) = drv.and_then(|h| g.ped_from_handle(h)) {
        say_coordinated_role(g, talk, on, &p, name, "Pulled up for you, boss.", role, Priority::High, Mode::Auto, true);
    } else {
        let _ = crate::cs_subtitle(g, &format!("{name}: Pulled up for you, boss."), 3_400);
    }
}

/// The boss walked up to the waiting vehicle.
pub(crate) fn driver_greet(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, class: VehicleClass, seed: u64) {
    let tone = crate::natives::read_profile_tone(g, 0);
    let line = pick(class_pool(class, greet_car_pool(tone), GREET_HELI, GREET_BOAT), seed ^ g.now_ms());
    say_handle(g, talk, on, drv, driver_name_of(g, drv, seed), line, Priority::Normal);
}

/// The driver hands the vehicle over to the boss who walked up.
pub(crate) fn driver_handover(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64) {
    say_handle(g, talk, on, drv, driver_name_of(g, drv, seed), pick(HANDOVER, seed ^ g.now_ms()), Priority::Low);
}

/// v0.3.12: trouble by the waiting vehicle: the driver warns, then leaves.
pub(crate) fn driver_trouble(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64, leaving: bool) {
    let pool = if leaving { TROUBLE_LEAVE } else { TROUBLE_WARN };
    say_handle(g, talk, on, drv, driver_name_of(g, drv, seed), pick(pool, seed ^ g.now_ms()), Priority::High);
}

/// A ride to the waypoint starts / arrives.
/// v0.3.15: the bail-out: no safe landing spot, and the moment to jump.
const PILOT_NO_LANDING: &[&str] = &["No safe landing spots, boss. You'll have to take the short way down.", "Can't put her down here, boss. Short way down it is."];
const PILOT_JUMP: &[&str] = &["This is it, boss. Time to jump!", "Chutes on. Go, go, go!"];

pub(crate) fn pilot_no_landing(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64) {
    say_handle(g, talk, on, drv, driver_name_of(g, drv, seed), pick(PILOT_NO_LANDING, seed ^ g.now_ms()), Priority::High);
}

pub(crate) fn pilot_jump(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64) {
    say_handle(g, talk, on, drv, driver_name_of(g, drv, seed), pick(PILOT_JUMP, seed ^ g.now_ms()), Priority::High);
}

pub(crate) fn driver_taxi(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, seed: u64, arrived: bool) {
    let pool = if arrived { TAXI_ARRIVE } else { TAXI_START };
    say_handle(g, talk, on, drv, driver_name_of(g, drv, seed), pick(pool, seed ^ g.now_ms()), Priority::Normal);
}

// ---- Ride small talk (v0.3.11) ---------------------------------------------------------------

/// The first chat comes this long into a ride, then one every `RIDE_CHAT_GAP_MS` (+ up to 20 s).
const RIDE_CHAT_FIRST_MS: u64 = 14_000;
const RIDE_CHAT_GAP_MS: u64 = 28_000;
/// The lines of one story follow each other this far apart.
const RIDE_STORY_LINE_MS: u64 = 5_500;

/// Who the chat fits: any vehicle, or only a car, a helicopter or a boat.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    Any,
    Car,
    Heli,
    Boat,
    /// Only when the gang is big (16+ soldiers) / small (under 6).
    BigGang,
    SmallGang,
    /// Only after the last job was a win / a loss (somebody died).
    AfterWin,
    AfterLoss,
    /// v0.4.0: boat captain reminiscing after taking the Yacht via Speedboat.
    YachtViaBoat,
    /// v0.4.0: heli pilot reminiscing after taking the Yacht via Sea Helicopter.
    YachtViaHeli,
    /// v0.4.0: heli pilot reminiscing after stealing the P-996 LAZER from Mile Zero.
    JetOwnedHeli,
    /// v0.5.8: signature banter & multi-part stories for each recurring Pequod-style specialist!
    Role(SpecialistRole),
}

/// The ride chat: one line, or a story of a few lines said one after another.
const RIDE_CHAT: &[(Fit, &[&str])] = &[
    // Small talk.
    (Fit::Any, &["Hot one today, boss.", "Even the pelicans look tired."]),
    (Fit::Any, &["You eat yet, boss?", "I know a Cuban place. Best sandwich in Leonida."]),
    // v0.3.12: "My cousin wants in" is a real request now (favours.rs).
    (Fit::Any, &["My nephew wants to be a cop.", "Sixteen. I told him finish school first. Then we'll talk."]),
    (Fit::Any, &["You hear about the gator at the mall?", "Walked in through the food court. Ate a pretzel."]),
    (Fit::Any, &["Radio's all commercials now.", "Lawyers, mattresses, lawyers."]),
    (Fit::Any, &["Rain later, I think.", "My knee says so, and my knee's never wrong."]),
    (Fit::Any, &["My mom thinks I sell insurance.", "In a way I do, right boss?"]),
    (Fit::Any, &["Saw a guy on a jet ski with a parrot.", "Parrot had sunglasses. Only in Vice City."]),
    (Fit::Any, &["You ever think about retiring, boss?", "Me neither. Who'd want to?"]),
    (Fit::Any, &["Quiet ride. I like quiet.", "Quiet means nobody's chasing us."]),
    (Fit::Any, &["Lot of cops out today.", "Don't worry. They're not looking for us."]),
    (Fit::Any, &["Got a new phone last week.", "Already dropped it in a pool. Twice."]),
    // Gang talk.
    (Fit::Any, &["Word on the street is people respect us now.", "Took a while. Worth it."]),
    (Fit::Any, &["The other crews talk about you, boss.", "Mostly they say don't cross you."]),
    (Fit::Any, &["We need more cars, boss.", "Half the crew's taking the bus. Embarrassing."]),
    (Fit::BigGang, &["Crew's getting big, boss.", "I don't even know half the names anymore."]),
    (Fit::BigGang, &["So many of us now.", "Rent on the safehouses must be crazy."]),
    (Fit::SmallGang, &["Small crew, but tight.", "Everybody knows everybody. That's good."]),
    (Fit::SmallGang, &["We could use more people, boss.", "Good ones. Not the loud ones."]),
    (Fit::AfterWin, &["That last job, boss? Clean.", "The boys haven't stopped talking about it."]),
    (Fit::AfterWin, &["Money's been good lately.", "My girl wants a pool now. A pool!"]),
    (Fit::AfterLoss, &["Sorry about the guys we lost.", "They knew the risk. Still hurts."]),
    (Fit::AfterLoss, &["Last job went bad, boss.", "We'll get even. Just say when."]),
    // Personal stories.
    (Fit::Any, &["My first car was a Faggio.", "Stole it. Gave it back. Stole it again."]),
    (Fit::Any, &["I did two years upstate, boss.", "Learned to cook in there. Real good rice."]),
    (Fit::Any, &["My abuela taught me to drive.", "Scariest woman in Little Cuba. Still is."]),
    (Fit::Any, &["I was a valet once, at a big hotel.", "Kept one car. They never noticed."]),
    // Tall tales.
    (Fit::Any, &["You know Big Tony?", "Says he fought a bear in Ambrosia.", "There are no bears in Ambrosia, boss."]),
    (Fit::Any, &["Guy I know swears he saw a UFO by the swamp.", "Then again, he swears a lot of things."]),
    (Fit::Any, &["Met a psychic once. Said I'd be rich.", "Then she took my wallet. So, half right."]),
    // Cars.
    (Fit::Car, &["This thing pulls, boss.", "Feel that? That's the upgrade."]),
    (Fit::Car, &["Traffic on the causeway is murder.", "I know a way around."]),
    (Fit::Car, &["I keep her clean for you, boss.", "Inside and out. No fingerprints, either."]),
    (Fit::Car, &["A cop waved at me yesterday.", "I waved back. Then I took the long way home."]),
    (Fit::Car, &["Love these roads at night.", "All neon and nobody around."]),
    (Fit::Car, &["Got pulled over once with a trunk full of cash.", "Cop just wanted directions. True story."]),
    // Helicopters.
    (Fit::Heli, &["Look at that view, boss.", "Whole city looks small from up here."]),
    (Fit::Heli, &["Learned to fly in the Keys.", "Crop dusting. Well, 'crops'."]),
    (Fit::Heli, &["Some wind today. Hold on.", "Just a little bump. All good."]),
    (Fit::Heli, &["My instructor said I'd never fly.", "Now he works for me. Kind of."]),
    (Fit::Heli, &["See the beach down there?", "Somebody's always topless at Vice Beach."]),
    (Fit::Heli, &["Once flew a guy who threw up on the controls.", "Still smells like it. Not this one, boss."]),
    (Fit::Heli, &["Saw a gator the size of a bus from up here.", "In the Grassrivers. I swear on my mother."]),
    // v0.3.11, the tester's ideas: UFOs, strange aircraft, trafficking runs, cartel strips.
    (Fit::Heli, &["Night flight over the Glades last month.", "Three lights, no sound. Followed me ten miles.", "Then gone. I don't fly that route anymore."]),
    (Fit::Heli, &["My cousin says he got abducted.", "Says they asked a lot of questions about Florida Man.", "Fair, honestly."]),
    (Fit::Heli, &["Saw a jet with no markings over the Keys.", "Black, flat, fast. Not ours, not the Navy's."]),
    (Fit::Heli, &["Ran product up the coast for two years.", "Low, no lights, under the radar. Good money, bad sleep."]),
    (Fit::Heli, &["Ever land on a cartel strip at night?", "Dirt, cows, and two flares for lights.", "Took the gear off. Walked away. Still counts."]),
    (Fit::Heli, &["A deal went bad once at a ranch strip.", "Rotors never stopped. Good thing, too."]),
    (Fit::Car, &["Ran street races on the causeway back in the day.", "Lost a bet once. Walked home from the Keys."]),
    (Fit::Car, &["Had the cops on me through the Grassrivers once.", "Off-road, mud to the doors. They gave up first."]),
    (Fit::Car, &["The Kingfishers tried to box me in last week.", "Two pickups. I went through a car wash. Lost them."]),
    (Fit::Car, &["Some kid in a tuner wanted to race at a light.", "I let him win. We had a trunk full, boss."]),
    // Boats.
    (Fit::Boat, &["Nothing like the open water, boss.", "No traffic, no cops. Just us."]),
    (Fit::Boat, &["Grew up on boats.", "My pop ran shrimp. And some other stuff."]),
    (Fit::Boat, &["Watch the spray, boss.", "Salt's murder on a good shirt."]),
    (Fit::Boat, &["Dolphins out there sometimes.", "They race the boat. They always win."]),
    (Fit::Boat, &[
        "I ever tell you about the kraken?",
        "Night run off the Keys. Saw it rip a cargo ship in half.",
        "Then it ate a container of coke. Swam in circles for an hour.",
        "Nobody believes me, boss.",
    ]),
    (Fit::Boat, &["Got caught in a storm once out past the reef.", "Waves like buildings. Made it home with one engine."]),
    (Fit::Boat, &["Coast guard's slow on Sundays.", "Good to know, right boss?"]),
    (Fit::Boat, &["We hit a cargo ship off Port Gellhorn once.", "Climbed the anchor chain at night.", "Crew was asleep. Captain wasn't. Long story."]),
    (Fit::Boat, &["Bales used to wash up on the Keys.", "Square grouper, we called it. Best fishing ever."]),
    (Fit::Boat, &["Saw a waterspout swallow a yacht once.", "Spat out a guy in a captain's hat. He was fine. Mad, but fine."]),
    (Fit::Boat, &["Old timers say there's a sub off the reef.", "Narco sub. Full of cash. Nobody's found it yet."]),
    // v0.4.0: High-Risk Ops reminiscence matching the insertion craft the boss picked!
    (Fit::YachtViaBoat, &[
        "Still can't believe we took that yacht by speedboat, boss.",
        "Half the hull was airborne over the wake. Best run ever.",
    ]),
    (Fit::YachtViaBoat, &[
        "Harbor Patrol still thinks their radar glitched that night.",
        "Low and fast under the chop. Nobody saw us coming.",
    ]),
    (Fit::YachtViaBoat, &[
        "Every captain on the dock talks about our yacht raid.",
        "Fast boat, midnight waves, billionaire out of a boat.",
    ]),
    (Fit::YachtViaHeli, &[
        "Dropping our crew on that yacht deck by Sea Sparrow?",
        "Still the cleanest air insert I've ever flown, boss.",
    ]),
    (Fit::YachtViaHeli, &[
        "You remember security's faces when we came over the stern?",
        "Rotors loud, zero warning. That yacht is ours for good.",
    ]),
    (Fit::YachtViaHeli, &[
        "Love seeing our yacht anchored off Ocean Beach from up here.",
        "Worth every dime we spent rigging that Sea Sparrow.",
    ]),
    (Fit::JetOwnedHeli, &[
        "Still wild we walked out of Mile Zero with a P-996 LAZER.",
        "Radar jammer had the whole base scrambling blind, boss.",
    ]),
    (Fit::JetOwnedHeli, &[
        "Our crew really stole a military jet and lived to brag.",
        "Wild Hog Airfield never had a bird like that before.",
    ]),
    // v0.5.8: Signature banter & expanded multi-part stories per recurring "Pequod"-style specialist!
    // AirPilot (Vega)
    (Fit::Role(SpecialistRole::AirPilot), &[
        "Vega on standby, boss. Callsigns change, my birds don't.",
        "You call for airlift, I'm already spooling the turbines.",
    ]),
    (Fit::Role(SpecialistRole::AirPilot), &[
        "Flew medevac out of Port Gellhorn before I joined you.",
        "Lost a tail rotor in a tropical squall once.",
        "Auto-rotated right onto a Waffle Shack parking lot.",
        "Manager still gives me free coffee when I buzz the sign.",
    ]),
    (Fit::Role(SpecialistRole::AirPilot), &[
        "ATC at VCIA knows my transponder by heart now.",
        "I swing wide of their tower, they pretend not to see me.",
        "Everybody goes home happy and nobody scrambles jets.",
    ]),
    (Fit::Role(SpecialistRole::AirPilot), &[
        "I keep spare chutes packed behind your seat, boss.",
        "Checked the ripcords myself this morning. Smooth as silk.",
    ]),
    // StreetWheelman (Rico — southern Brazil canon, rich from crime, wanted by feds back home)
    (Fit::Role(SpecialistRole::StreetWheelman), &[
        "Doors open. Don't slam it, partiu. Show me real pace.",
        "Clean lanes, steady RPM. Good night to drive for free, chefe.",
    ]),
    (Fit::Role(SpecialistRole::StreetWheelman), &[
        "Ran freight on wet southern BR roads. Fog, zero margin.",
        "Sealed a town center once. Burning truck at the police gate.",
        "Vault dust on the avenue. Ten clean sedans by sunrise.",
        "Left rich, ahead of a fed file. Bigger ceiling in Leonida.",
    ]),
    (Fit::Role(SpecialistRole::StreetWheelman), &[
        "Same scuffed race suit from back home. Habit, not rent, chefe.",
        "Low cap, dark shades. Keeps me off traffic cams past midnight.",
    ]),
    (Fit::Role(SpecialistRole::StreetWheelman), &[
        "Plates off, dash wiped, no toll tag. Leave it facing out.",
        "Passports, manifests, news choppers. That's what wakes me up.",
    ]),
    // Chauffeur (Marco)
    (Fit::Role(SpecialistRole::Chauffeur), &[
        "Marco at your service, boss. Fresh leather and cold water.",
        "Tinted glass is spotless. Nobody sees in, you see it all.",
    ]),
    (Fit::Role(SpecialistRole::Chauffeur), &[
        "Drove a crooked senator around Starfish Island for years.",
        "Heard every dirty deal in Leonida from the front seat.",
        "Never repeated a word. That's why I drive for you now.",
    ]),
    (Fit::Role(SpecialistRole::Chauffeur), &[
        "Kept the SUV stocked with spare mags under the armrest.",
        "Classy on the outside, ready for a firefight underneath.",
    ]),
    // BoatCaptain (Morales)
    (Fit::Role(SpecialistRole::BoatCaptain), &[
        "Captain Morales at the helm, boss. Bilge dry, tanks full.",
        "Tide's with us today. She'll plane in three seconds flat.",
    ]),
    (Fit::Role(SpecialistRole::BoatCaptain), &[
        "Thirty years running ferries and freight out of the Keys.",
        "Can read a sandbar in pitch black by the smell of the surf.",
        "Coast Guard cutter tried chasing me into Mangrove Creek.",
        "They ran aground. I waved and idled right out to open sea.",
    ]),
    (Fit::Role(SpecialistRole::BoatCaptain), &[
        "Rebuilt the twin outboards last night with race impellers.",
        "Hold onto your hat if you tell me to open her up, boss.",
    ]),
    // HeavyDriver (Carmen)
    (Fit::Role(SpecialistRole::HeavyDriver), &[
        "Carmen on the stick, boss. Welded the bullbar extra thick.",
        "Roadblock or mud pit, this rig chews straight through it.",
    ]),
    (Fit::Role(SpecialistRole::HeavyDriver), &[
        "Grew up turning wrenches in my dad's shop near Ambrosia.",
        "First truck I built had a salvaged V8 and tractor tires.",
        "Pulled a deputy's cruiser out of a canal with a tow chain.",
        "He tore up my speeding ticket right there on the hood.",
    ]),
    (Fit::Role(SpecialistRole::HeavyDriver), &[
        "Swapped the leaf springs and armored the oil pan, boss.",
        "You could jump a levee in this thing and not spill coffee.",
    ]),
];

/// What the ride chat may talk about.
pub(crate) struct RideContext {
    pub(crate) class: VehicleClass,
    pub(crate) crew: usize,
    pub(crate) yacht_via_boat: bool,
    pub(crate) yacht_via_heli: bool,
    pub(crate) jet_owned: bool,
    pub(crate) role: Option<SpecialistRole>,
    /// v0.7.0: active wanted level (`> 0` switches driver from casual chatter/requests to
    /// contextual police-chase dialogue!).
    pub(crate) wanted: u32,
}

/// v0.7.0: returns `true` when the driver should read the room and switch from casual
/// banter/personal requests to urgent police-chase lines.
pub(crate) fn is_police_chase(wanted: u32) -> bool {
    wanted > 0
}

/// v0.7.0: Contextual police-chase lines spoken ONLY while `wanted > 0` (replaces casual stories
/// and suppresses personal requests during active pursuits!).
const CHASE_CHAT: &[(Fit, &[&str])] = &[
    (Fit::Car, &["Hang on, boss — punching straight through their line!"]),
    (Fit::Car, &["Cruisers on our six! Keep your head down!"]),
    (Fit::Car, &["No brakes, no red lights — I'm getting us out of here!"]),
    (Fit::Car, &["They're boxing the intersection! Brace yourself!"]),
    (Fit::Car, &["Shots hitting the bodywork — hold tight, boss!"]),
    (Fit::Car, &["Call a Crew Diversion on your phone if we need to lose 'em!"]),
    (Fit::Car, &["Squeezing through the gap — don't worry about the paint!"]),
    (Fit::Role(SpecialistRole::StreetWheelman), &["Local patrol. Tranquilo. Watch the mirror fade in two blocks."]),
    (Fit::Role(SpecialistRole::StreetWheelman), &["Hold the grab handle. Keep your face off the glass — choppers love news clips."]),
    (Fit::Role(SpecialistRole::Chauffeur), &["Forgive the rough ride, boss — evasive maneuvers engaged!"]),
    (Fit::Role(SpecialistRole::HeavyDriver), &["Let 'em put up a barricade — this bullbar's hungry!"]),
    (Fit::Heli, &["Police chopper on radar — climbing out of their cone, boss!"]),
    (Fit::Heli, &["Taking fire from the ground! Pushing collective to max!"]),
    (Fit::Heli, &["Stay buckled, boss — banking hard to break their spotlight!"]),
    (Fit::Heli, &["Call an Aircraft Diversion if that chopper won't peel off!"]),
    (Fit::Role(SpecialistRole::AirPilot), &["Vega going evasive! Let's see Leonida PD keep up at redline!"]),
    (Fit::Boat, &["Harbor patrol on our stern — opening the throttles wide!"]),
    (Fit::Boat, &["Chop's getting heavy, hang on — cutting across their wake!"]),
    (Fit::Role(SpecialistRole::BoatCaptain), &["Morales on full throttle — no patrol boat catches us in open water!"]),
    (Fit::Any, &["Heat's hot, boss — stay low and I'll shake 'em!"]),
];

const CHASE_START_LINES: &[&str] = &[
    "Cops are on us! Floorin' it — hang on, boss!",
    "Sirens behind us! No more small talk, we're moving!",
    "Heat's lit up! Hold tight, I'm punching through!",
    "Leonida PD just clocked us — bracing for evasive driving!",
];

const CHASE_CLEAR_LINES: &[&str] = &[
    "Lost 'em! Clear streets ahead, boss.",
    "Sirens are gone — we're in the clear.",
    "Shook the heat. Breathing easy again, boss.",
    "Nobody on our tail anymore. Back to business.",
];

/// Brisker cadence between police-chase callouts (~16 s vs 35 s casual banter).
const CHASE_CHAT_GAP_MS: u64 = 16_000;

fn chase_pick(ctx: &RideContext, told: &[u16], seed: u64) -> Option<usize> {
    let fitting: Vec<usize> = (0..CHASE_CHAT.len())
        .filter(|i| fits(CHASE_CHAT[*i].0, ctx, None))
        .collect();
    let fresh: Vec<usize> = fitting
        .iter()
        .copied()
        .filter(|i| !told.contains(&(1000 + *i as u16)))
        .collect();
    let from = if fresh.is_empty() { &fitting } else { &fresh };
    (!from.is_empty()).then(|| from[(mix64(seed) % from.len() as u64) as usize])
}

/// Immediately drops any queued casual ride stories when a police chase erupts.
pub(crate) fn cancel_casual_ride_lines(talk: &mut Talk) {
    talk.ride_queue.clear();
}

/// Immediate tense callout when a chauffeured ride enters a police chase (`wanted` 0 -> >0).
pub(crate) fn ride_chase_callout(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    drv: Option<ScriptHandle>,
    veh: Option<ScriptHandle>,
    seed: u64,
    now: u64,
) {
    cancel_casual_ride_lines(talk);
    if !on {
        return;
    }
    let Some(drv_h) = drv else { return };
    if !speaker_in_range(g, drv_h, veh, Some(DRIVER_TALK_MAX_M)) {
        return;
    }
    talk.ride_last_ms = now;
    talk.ride_speaker = Some(drv_h);
    talk.ride_veh = veh;
    let name = driver_name_of(g, drv, seed);
    let role = driver_role(g, drv);
    let line = CHASE_START_LINES[(mix64(seed ^ now) % CHASE_START_LINES.len() as u64) as usize];
    if let Some(p) = g.ped_from_handle(drv_h) {
        let _ = say_coordinated_scoped_role(
            g,
            talk,
            true,
            &p,
            name,
            line,
            role,
            Priority::High,
            Mode::Auto,
            false,
            veh,
            Some(DRIVER_TALK_MAX_M),
        );
    }
}

/// Relief line once a chauffeured ride shakes off the cops (`wanted` >0 -> 0).
pub(crate) fn ride_chase_clear(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    drv: Option<ScriptHandle>,
    veh: Option<ScriptHandle>,
    seed: u64,
    now: u64,
) {
    if !on {
        return;
    }
    let Some(drv_h) = drv else { return };
    if !speaker_in_range(g, drv_h, veh, Some(DRIVER_TALK_MAX_M)) {
        return;
    }
    talk.ride_last_ms = now;
    let name = driver_name_of(g, drv, seed);
    let role = driver_role(g, drv);
    let line = CHASE_CLEAR_LINES[(mix64(seed ^ now ^ 0xC1EA) % CHASE_CLEAR_LINES.len() as u64) as usize];
    if let Some(p) = g.ped_from_handle(drv_h) {
        let _ = say_coordinated_scoped_role(
            g,
            talk,
            true,
            &p,
            name,
            line,
            role,
            Priority::Normal,
            Mode::Auto,
            false,
            veh,
            Some(DRIVER_TALK_MAX_M),
        );
    }
}

fn fits(fit: Fit, ctx: &RideContext, last_job: Option<(bool, u32)>) -> bool {
    match fit {
        Fit::Any => true,
        Fit::Car => !matches!(ctx.class, VehicleClass::Heli | VehicleClass::Boat | VehicleClass::Seaplane | VehicleClass::Plane),
        Fit::Heli => ctx.class == VehicleClass::Heli,
        Fit::Boat => matches!(ctx.class, VehicleClass::Boat | VehicleClass::Seaplane),
        Fit::BigGang => ctx.crew >= 16,
        Fit::SmallGang => ctx.crew < 6,
        Fit::AfterWin => last_job.is_some_and(|(won, _)| won),
        Fit::AfterLoss => last_job.is_some_and(|(won, kia)| !won && kia > 0),
        Fit::YachtViaBoat => matches!(ctx.class, VehicleClass::Boat | VehicleClass::Seaplane) && ctx.yacht_via_boat,
        Fit::YachtViaHeli => ctx.class == VehicleClass::Heli && ctx.yacht_via_heli,
        Fit::JetOwnedHeli => ctx.class == VehicleClass::Heli && ctx.jet_owned,
        Fit::Role(r) => ctx.role == Some(r),
    }
}

/// The entry of `RIDE_CHAT` to tell next: a fitting one not told lately (random among them).
fn ride_pick(ctx: &RideContext, last_job: Option<(bool, u32)>, told: &[u16], seed: u64) -> Option<usize> {
    let fitting: Vec<usize> = (0..RIDE_CHAT.len()).filter(|i| fits(RIDE_CHAT[*i].0, ctx, last_job)).collect();
    let fresh: Vec<usize> = fitting.iter().copied().filter(|i| !told.contains(&(*i as u16))).collect();
    let from = if fresh.is_empty() { &fitting } else { &fresh };
    (!from.is_empty()).then(|| from[(mix64(seed) % from.len() as u64) as usize])
}

/// Once a second during a ride: the driver or pilot makes small talk now and then (a line, or a
/// story told over a few lines), fitting the vehicle and how the gang is doing. Ambient priority:
/// never cuts into anything else, and off with Crew speech.
/// v0.5.8: tracks `veh` so if the driver is shoved out or > 30 m away, queued lines stop at once!
pub(crate) fn ride_chat(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    drv: Option<ScriptHandle>,
    veh: Option<ScriptHandle>,
    seed: u64,
    ride_started_ms: u64,
    ctx: &RideContext,
    now: u64,
) {
    if !on {
        talk.ride_queue.clear();
        return;
    }
    if is_police_chase(ctx.wanted) {
        let chase_due = talk.chat_now
            || (talk.ride_queue.is_empty() && now.saturating_sub(talk.ride_last_ms) >= CHASE_CHAT_GAP_MS);
        if ride_queue_step(g, talk, drv, veh, seed, now) || !chase_due {
            return;
        }
        let Some(drv_h) = drv else { return };
        if !speaker_in_range(g, drv_h, veh, Some(DRIVER_TALK_MAX_M)) {
            cancel_speaker(talk, drv_h);
            return;
        }
        talk.ride_last_ms = now;
        talk.ride_speaker = Some(drv_h);
        talk.ride_veh = veh;
        let _ = core::mem::take(&mut talk.chat_now);
        let Some(ci) = chase_pick(ctx, &talk.ride_told, seed ^ now) else { return };
        talk.ride_told.push(1000 + ci as u16);
        let name = driver_name_of(g, drv, seed);
        let role = driver_role(g, drv);
        let line = CHASE_CHAT[ci].1[0];
        if let Some(p) = g.ped_from_handle(drv_h) {
            let _ = say_coordinated_scoped_role(
                g,
                talk,
                true,
                &p,
                name,
                line,
                role,
                Priority::Normal,
                Mode::Auto,
                false,
                veh,
                Some(DRIVER_TALK_MAX_M),
            );
        }
        return;
    }
    if ride_queue_step(g, talk, drv, veh, seed, now) || !ride_slot_due(talk, seed, ride_started_ms, now) {
        return;
    }
    let Some(drv_h) = drv else { return };
    if !speaker_in_range(g, drv_h, veh, Some(DRIVER_TALK_MAX_M)) {
        cancel_speaker(talk, drv_h);
        return;
    }
    talk.ride_last_ms = now;
    talk.ride_speaker = Some(drv_h);
    talk.ride_veh = veh;
    let asked = core::mem::take(&mut talk.chat_now);
    let Some(i) = ride_pick(ctx, talk.last_job, &talk.ride_told, seed ^ now) else { return };
    talk.ride_told.push(i as u16);
    // Remember about two thirds of the pool, so a long session cycles through it all.
    let keep = (RIDE_CHAT.len() * 2 / 3).max(1);
    if talk.ride_told.len() > keep {
        talk.ride_told.remove(0);
    }
    let name = driver_name_of(g, drv, seed);
    let role = driver_role(g, drv);
    let lines = RIDE_CHAT[i].1;
    if asked {
        // Asked for: said at low priority (an ambient line is dropped when the driver spoke a
        // moment ago), and counted only once it is out.
        let said = g.ped_from_handle(drv_h).is_some_and(|p| {
            say_coordinated_scoped_role(g, talk, true, &p, name, lines[0], role, Priority::Low, Mode::Auto, false, veh, Some(DRIVER_TALK_MAX_M))
        });
        if !said {
            viper::log!("crime-syndicate: ask the driver: no line went out (not counted)");
            talk.ride_told.pop();
            return;
        }
        talk.asked_said = true;
    } else {
        say_ambient(g, talk, drv, name, lines[0], role);
    }
    for (k, l) in lines.iter().enumerate().skip(1) {
        // v0.3.12: the rest of a story at low priority: as ambient lines they were dropped ("the
        // ped talked lately": the first line), so stories stopped after their first line.
        talk.ride_queue.push((now + RIDE_STORY_LINE_MS * k as u64, String::from(*l), Priority::Low));
    }
}

/// A story still being told: its next line when due. True while one is being told.
/// v0.5.8: immediately drops all remaining queued lines if the driver died, left `veh`, or is > 30 m away!
fn ride_queue_step(g: &Game<'_>, talk: &mut Talk, drv: Option<ScriptHandle>, veh: Option<ScriptHandle>, seed: u64, now: u64) -> bool {
    let Some((due, _, _)) = talk.ride_queue.first() else { return false };
    let expected_veh = veh.or(talk.ride_veh);
    let active_drv = drv.or(talk.ride_speaker);
    let still_ok = active_drv.is_some_and(|h| speaker_in_range(g, h, expected_veh, Some(DRIVER_TALK_MAX_M)));
    if !still_ok {
        if let Some(h) = active_drv {
            viper::log!("crime-syndicate: dropped queued driver ride dialogue (driver removed or > 30 m away)");
            cancel_speaker(talk, h);
        } else {
            talk.ride_queue.clear();
        }
        return false;
    }
    if now >= *due && !is_speaking(talk, now) {
        let (_, line, prio) = talk.ride_queue.remove(0);
        let name = driver_name_of(g, active_drv, seed);
        let role = driver_role(g, active_drv);
        if prio == Priority::Ambient {
            say_ambient(g, talk, active_drv, name, &line, role);
        } else if let Some(p) = active_drv.and_then(|h| g.ped_from_handle(h)) {
            say_coordinated_scoped_role(g, talk, true, &p, name, &line, role, prio, Mode::Auto, false, expected_veh, Some(DRIVER_TALK_MAX_M));
        }
    }
    true
}

/// Whether the ride's next chat is due (nothing being told, the gap since the last one over).
pub(crate) fn ride_slot_due(talk: &Talk, seed: u64, ride_started_ms: u64, now: u64) -> bool {
    if !talk.ride_queue.is_empty() {
        return false;
    }
    if talk.chat_now {
        return true;
    }
    if now.saturating_sub(ride_started_ms) < RIDE_CHAT_FIRST_MS {
        return false;
    }
    let gap = RIDE_CHAT_GAP_MS + mix64(seed ^ talk.ride_last_ms) % 20_000;
    !(talk.ride_last_ms > ride_started_ms && now.saturating_sub(talk.ride_last_ms) < gap)
}

/// v0.3.12 / v0.5.8: the driver asks the boss for something (a crew request), scoped to `veh`
/// and `<= 30 m` so shoved-out drivers immediately stop talking.
pub(crate) fn ride_ask(
    g: &Game<'_>,
    talk: &mut Talk,
    on: bool,
    drv: Option<ScriptHandle>,
    veh: Option<ScriptHandle>,
    seed: u64,
    lines: Vec<String>,
    now: u64,
) {
    talk.ride_last_ms = now;
    talk.ride_speaker = drv;
    talk.ride_veh = veh;
    let asked = core::mem::take(&mut talk.chat_now);
    if !on {
        return;
    }
    let Some(drv_h) = drv else { return };
    if !speaker_in_range(g, drv_h, veh, Some(DRIVER_TALK_MAX_M)) {
        cancel_speaker(talk, drv_h);
        return;
    }
    let mut it = lines.into_iter();
    if let (Some(first), Some(p)) = (it.next(), g.ped_from_handle(drv_h)) {
        let name = driver_name_of(g, drv, seed);
        let role = driver_role(g, drv);
        let said = say_coordinated_scoped_role(g, talk, on, &p, name, &first, role, Priority::Normal, Mode::Auto, false, veh, Some(DRIVER_TALK_MAX_M));
        talk.asked_said |= asked && said;
    }
    for (k, l) in it.enumerate() {
        talk.ride_queue.push((now + RIDE_STORY_LINE_MS * (k as u64 + 1), l, Priority::Normal));
    }
}

/// v0.3.12: a request was answered (or dropped): what was still to be said of it goes.
pub(crate) fn drop_request_lines(talk: &mut Talk) {
    talk.ride_queue.retain(|(_, _, p)| *p < Priority::Normal);
}

/// The ride chat's story queue is told outside a ride too (a request's last line after arrival),
/// strictly guarded by driver living + seated in `veh` + `<= 30 m`.
pub(crate) fn ride_queue_tick(g: &Game<'_>, talk: &mut Talk, on: bool, drv: Option<ScriptHandle>, veh: Option<ScriptHandle>, seed: u64, now: u64) {
    if on {
        ride_queue_step(g, talk, drv, veh, seed, now);
    }
}

/// The ride ended: a story still being told stops.
pub(crate) fn ride_over(talk: &mut Talk) {
    // A request being asked is finished (the driver stays at the wheel: v0.3.12).
    talk.ride_queue.retain(|(_, _, p)| *p >= Priority::Normal);
}

fn say_ambient(g: &Game<'_>, talk: &mut Talk, h: Option<ScriptHandle>, name: &str, text: &str, role: SpeakerRole) {
    if g.cutscene_active() {
        return;
    }
    let Some(p) = h.and_then(|h| g.ped_from_handle(h)) else { return };
    let dur_ms = chunk_read_ms(text);
    if crate::speech_ui::push_bubble(
        g,
        &p,
        name,
        role.icon(),
        role_color_now(role),
        text,
        dur_ms,
        Priority::Ambient,
    ) {
        talk.sent += 1;
        viper::log!("crime-syndicate: speech_ui [{name}/{:?}] {text:?} (ride chat)", role);
        return;
    }
    let opts = SayOpts::new()
        .style(role.style_key())
        .name(name)
        .priority(Priority::Ambient)
        .secs(dur_ms as f32 / 1000.0);
    if speech::say(g, &p, text, opts).is_ok() {
        talk.sent += 1;
        viper::log!("crime-syndicate: speech [{name}/{:?}] {text:?} (ride chat)", role);
    }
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
        let tone = crate::natives::read_profile_tone(g, 0);
        say_handle(g, talk, on, Some(*h), name, pick(lead_ready_pool(tone), g.now_ms()), Priority::Normal);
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
    let tone = crate::natives::read_profile_tone(g, 0);
    if just_engaged || first || (free && now.saturating_sub(talk.last_contact_ms) >= CONTACT_GAP_MS && prev_enemies.is_some_and(|e| enemies > e)) {
        let (n, p) = speaker(2);
        if say(g, talk, on, p, n, pick(contact_pool(tone), seed), Priority::Normal, Mode::Auto) {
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
        if say(g, talk, on, p, n, pick(enemy_down_pool(tone), seed), Priority::Low, Mode::Auto) {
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
    say_role(g, talk, on, ped, name, pick(MANAGER_HELLO, g.now_ms()), SpeakerRole::Manager, Priority::Normal, Mode::Auto);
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
    say_role(g, talk, on, ped, name, &text, SpeakerRole::Manager, prio, Mode::Auto)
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
    let dur_ms = chunk_read_ms(&text);
    let ok = crate::speech_ui::push_bubble(
        g,
        ped,
        name,
        SpeakerRole::Manager.icon(),
        role_color_now(SpeakerRole::Manager),
        &text,
        dur_ms,
        Priority::Ambient,
    ) || speech::say(
        g,
        ped,
        &text,
        SayOpts::new().style(STYLE_MANAGER).name(name).priority(Priority::Ambient),
    )
    .is_ok();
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
    fn ride_chat_fits_and_never_repeats_soon() {
        for (_, lines) in RIDE_CHAT {
            assert!((1..=4).contains(&lines.len()));
            for l in *lines {
                assert!(l.len() <= 64 && l.is_ascii(), "{l}");
            }
        }
        let boat = RideContext { class: VehicleClass::Boat, crew: 3, yacht_via_boat: false, yacht_via_heli: false, jet_owned: false, role: Some(SpecialistRole::BoatCaptain), wanted: 0 };
        let heli = RideContext { class: VehicleClass::Heli, crew: 30, yacht_via_boat: false, yacht_via_heli: false, jet_owned: false, role: Some(SpecialistRole::AirPilot), wanted: 0 };
        // Boat-only and car-only chat never comes up in a helicopter.
        for s in 0..500u64 {
            let i = ride_pick(&heli, None, &[], s).unwrap();
            assert!(!matches!(RIDE_CHAT[i].0, Fit::Boat | Fit::Car | Fit::SmallGang | Fit::AfterWin | Fit::AfterLoss | Fit::YachtViaBoat | Fit::YachtViaHeli | Fit::JetOwnedHeli | Fit::Role(SpecialistRole::BoatCaptain | SpecialistRole::StreetWheelman | SpecialistRole::Chauffeur | SpecialistRole::HeavyDriver)));
        }
        // A whole fitting pool is told before anything comes again.
        let mut told: Vec<u16> = Vec::new();
        let fitting = (0..RIDE_CHAT.len()).filter(|i| fits(RIDE_CHAT[*i].0, &boat, Some((true, 0)))).count();
        assert!(fitting >= 30);
        for s in 0..fitting as u64 {
            let i = ride_pick(&boat, Some((true, 0)), &told, s * 7919).unwrap();
            assert!(!told.contains(&(i as u16)));
            told.push(i as u16);
        }
    }

    #[test]
    fn heist_reminiscence_lines_match_chosen_approach() {
        let boat_after_speedboat = RideContext { class: VehicleClass::Boat, crew: 25, yacht_via_boat: true, yacht_via_heli: false, jet_owned: false, role: Some(SpecialistRole::BoatCaptain), wanted: 0 };
        let heli_after_speedboat = RideContext { class: VehicleClass::Heli, crew: 25, yacht_via_boat: true, yacht_via_heli: false, jet_owned: false, role: Some(SpecialistRole::AirPilot), wanted: 0 };
        let heli_after_seaheli = RideContext { class: VehicleClass::Heli, crew: 50, yacht_via_boat: false, yacht_via_heli: true, jet_owned: true, role: Some(SpecialistRole::AirPilot), wanted: 0 };

        assert!(RIDE_CHAT.iter().any(|(f, _)| *f == Fit::YachtViaBoat && fits(*f, &boat_after_speedboat, None)));
        assert!(!RIDE_CHAT.iter().any(|(f, _)| *f == Fit::YachtViaBoat && fits(*f, &heli_after_speedboat, None)));
        assert!(!RIDE_CHAT.iter().any(|(f, _)| *f == Fit::YachtViaHeli && fits(*f, &heli_after_speedboat, None)));
        assert!(RIDE_CHAT.iter().any(|(f, _)| *f == Fit::YachtViaHeli && fits(*f, &heli_after_seaheli, None)));
        assert!(RIDE_CHAT.iter().any(|(f, _)| *f == Fit::JetOwnedHeli && fits(*f, &heli_after_seaheli, None)));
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
    fn gender_matched_driver_names_are_disjoint() {
        for name in FEMALE_DRIVER_NAMES {
            assert!(!MALE_DRIVER_NAMES.contains(name), "overlap on {name}");
        }
        for seed in 0..200u64 {
            let m = driver_name_for(seed, false);
            let f = driver_name_for(seed, true);
            assert!(MALE_DRIVER_NAMES.contains(&m));
            assert!(FEMALE_DRIVER_NAMES.contains(&f));
            assert_ne!(m, f);
        }
    }

    #[test]
    fn tag_colour_follows_the_gang_colour() {
        assert_eq!(tag_colour(0), DEFAULT_TAG);
        assert_eq!(tag_colour(1), 0xC8101E);
        // Black would vanish on the dark box: lifted to grey.
        assert_eq!(tag_colour(9), 0xB8B8C0);
    }

    #[test]
    fn multi_chunk_speech_splits_cleanly_without_cutoff_and_coordinates_timing() {
        // Short & medium lines (<= BUBBLE_MAX_CHARS) stay in 1 single bubble untouched.
        let short = split_speech_chunks("Pulled up for you, boss.", BUBBLE_MAX_CHARS);
        assert_eq!(short, vec!["Pulled up for you, boss."]);
        let medium = split_speech_chunks(
            "Here's what the heist takes: three preps before we hit the hull.",
            BUBBLE_MAX_CHARS,
        );
        assert_eq!(
            medium,
            vec!["Here's what the heist takes: three preps before we hit the hull."],
            "64-char SUV briefing line must fit in 1 bubble without stranding 'hull.'"
        );

        // Long briefing lines (> BUBBLE_MAX_CHARS) split cleanly into balanced <= BUBBLE_MAX_CHARS
        // chunks with ZERO lost words, ZERO dropped characters, and ZERO 1-word orphan bubbles!
        let samples = [
            "Second, drill twelve veterans into an Elite CQB squad ($150K), and third, bribe Harbor Patrol ($120K) to blind their transponder.",
            "That's the whole play, boss. Open SYNDICATE OS on your phone and head to Heists to give the order whenever you're ready.",
            "You have two routes: pay Viktor to train your soldiers in jet flight — giving us a permanent Jet Crew & Jet Diversion — or fly the Lazer yourself for a bigger cut.",
            "At 420 meters over your Drop Zone, we hit him with the flight recording and Leek's terabyte drive, arm a sticky bomb in the cabin, bail out on chutes, and blow the jet midair!",
        ];
        for sample in samples {
            let chunks = split_speech_chunks(sample, BUBBLE_MAX_CHARS);
            assert!(chunks.len() >= 2, "expected >= 2 chunks for {sample:?}");
            for c in &chunks {
                assert!(!c.is_empty());
                assert!(
                    c.chars().count() <= BUBBLE_MAX_CHARS,
                    "chunk too long ({} > {BUBBLE_MAX_CHARS}): {c:?}",
                    c.chars().count()
                );
                assert!(
                    c.split_whitespace().count() >= 2,
                    "single-word orphan bubble in {sample:?}: {chunks:?}"
                );
            }
            // Exact word-for-word preservation (ZERO lost words, punctuation, or dashes!).
            let expected_words: Vec<&str> = sample.split_whitespace().collect();
            let rejoined = chunks.join(" ");
            let actual_words: Vec<&str> = rejoined.split_whitespace().collect();
            assert_eq!(actual_words, expected_words, "lost or altered words in {sample:?}");

            // Exact 1:1 bubble <-> subtitle lockstep timeline: strictly non-overlapping with >= 550 ms gap.
            let tl = schedule_chunk_timeline(sample, 10_000);
            assert_eq!(tl.len(), chunks.len());
            for pair in tl.windows(2) {
                let (t0, d0, _) = &pair[0];
                let (t1, _, _) = &pair[1];
                assert!(*t1 >= *t0 + *d0 + SPEECH_BOARD_GAP_MS);
            }
        }

        // Every Manager SUV briefing line across ALL High-Risk Ops splits without single-word orphans.
        for op in [
            crate::heist::HighRiskOp::Yacht,
            crate::heist::HighRiskOp::Bank,
            crate::heist::HighRiskOp::PrisonBreak,
            crate::heist::HighRiskOp::MilitaryJet,
            crate::heist::HighRiskOp::Skyfall,
            crate::heist::HighRiskOp::DebtCeiling,
        ] {
            for line in crate::heist::full_briefing_lines(op) {
                let chunks = split_speech_chunks(line, BUBBLE_MAX_CHARS);
                if fits_single_bubble(line, BUBBLE_MAX_CHARS) {
                    assert_eq!(chunks.len(), 1, "line fitting in 1 bubble needlessly split: {line:?}");
                } else {
                    for c in &chunks {
                        assert!(c.chars().count() <= BUBBLE_MAX_CHARS);
                        assert!(
                            estimate_bubble_lines(c) <= BUBBLE_MAX_LINES,
                            "chunk would truncate with ellipsis ({} lines): {c:?}",
                            estimate_bubble_lines(c)
                        );
                        assert!(
                            c.split_whitespace().count() >= 2,
                            "orphan bubble on SUV briefing line {line:?}: {chunks:?}"
                        );
                    }
                }
            }
        }

        // Reading durations stay in comfortable 3.0–6.8 s range.
        assert_eq!(chunk_read_ms("Short line."), 3_000);

        // Sequencer coordination: `is_speaking` holds true while queue non-empty or before busy_until.
        let mut t = Talk::default();
        assert!(!is_speaking(&t, 1_000));
        t.seq_busy_until_ms = 5_000;
        assert!(is_speaking(&t, 4_999));
        assert!(!is_speaking(&t, 5_000));
    }

    #[test]
    fn driver_dialogue_cancels_when_driver_removed_or_too_far() {
        assert!(should_keep_driver_speech(true, true, 5.0));
        assert!(should_keep_driver_speech(true, true, DRIVER_TALK_MAX_M));
        assert!(!should_keep_driver_speech(true, true, DRIVER_TALK_MAX_M + 0.1));
        assert!(!should_keep_driver_speech(true, false, 3.0));
        assert!(!should_keep_driver_speech(false, true, 3.0));

        let mut t = Talk::default();
        let drv = ScriptHandle([101, 0]);
        let other = ScriptHandle([202, 0]);
        t.ride_speaker = Some(drv);
        t.ride_veh = Some(ScriptHandle([303, 0]));
        t.ride_queue.push((5_000, String::from("Still talking..."), Priority::Low));
        t.seq_active_ped = Some(drv);
        t.seq_busy_until_ms = 9_000;
        t.seq_queue.push(SpeechChunk {
            ped: drv,
            name: String::from("Rico"),
            text: String::from("Second chunk"),
            role: SpeakerRole::Specialist,
            prio: Priority::Low,
            mode: Mode::Auto,
            also_subtitle: false,
            veh: Some(ScriptHandle([303, 0])),
            max_dist: Some(DRIVER_TALK_MAX_M),
        });
        t.seq_queue.push(SpeechChunk {
            ped: other,
            name: String::from("Vance"),
            text: String::from("Manager line stays"),
            role: SpeakerRole::Manager,
            prio: Priority::Normal,
            mode: Mode::Auto,
            also_subtitle: false,
            veh: None,
            max_dist: None,
        });

        cancel_speaker(&mut t, drv);
        assert!(t.ride_queue.is_empty());
        assert_eq!(t.ride_speaker, None);
        assert_eq!(t.seq_busy_until_ms, 0);
        assert_eq!(t.seq_queue.len(), 1);
        assert_eq!(t.seq_queue[0].ped, other);
    }

    #[test]
    fn specialist_role_stories_exist_for_every_specialist() {
        for spec in crate::empire::ALL_SPECIALISTS {
            let count = RIDE_CHAT
                .iter()
                .filter(|(f, _)| *f == Fit::Role(spec.role))
                .count();
            assert!(count >= 3, "specialist {:?} ({}) needs >= 3 signature stories, got {count}", spec.role, spec.name);
        }
    }

    #[test]
    fn speaker_roles_have_distinct_colors_styles_and_valid_icons() {
        let mut keys = Vec::new();
        let mut colors = Vec::new();
        let mut icons = Vec::new();
        for role in SpeakerRole::ALL {
            assert!(!keys.contains(&role.style_key()), "duplicate style key for {role:?}");
            assert!(!colors.contains(&role.default_color()), "duplicate color for {role:?}");
            assert!(!icons.contains(&role.icon()), "duplicate icon for {role:?}");
            assert!(viper::speech::ICONS.contains(&role.icon()), "icon {:?} not in speech::ICONS", role.icon());
            keys.push(role.style_key());
            colors.push(role.default_color());
            icons.push(role.icon());
        }
    }

    #[test]
    fn police_chase_dialogue_gates_requests_and_covers_all_vehicle_classes() {
        assert!(!is_police_chase(0));
        assert!(is_police_chase(1));
        assert!(is_police_chase(5));
        for (cls, role) in [
            (VehicleClass::Car, Some(SpecialistRole::StreetWheelman)),
            (VehicleClass::Car, Some(SpecialistRole::Chauffeur)),
            (VehicleClass::Car, Some(SpecialistRole::HeavyDriver)),
            (VehicleClass::Heli, Some(SpecialistRole::AirPilot)),
            (VehicleClass::Boat, Some(SpecialistRole::BoatCaptain)),
        ] {
            let ctx = RideContext {
                class: cls,
                crew: 12,
                yacht_via_boat: false,
                yacht_via_heli: false,
                jet_owned: false,
                role,
                wanted: 3,
            };
            let idx = chase_pick(&ctx, &[], 42).expect("chase line must exist for every class/role");
            assert!(!CHASE_CHAT[idx].1[0].is_empty());
        }
    }
}
