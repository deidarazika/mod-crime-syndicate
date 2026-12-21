//! Gamified in-game **Playtest Missions** QA runner for SYNDICATE OS (`v1.0.0-beta.30`).
//!
//! Embeds and parses `crime_syndicate_playtest_missions.txt` (~95 guided missions across
//! Tiers 1–5 + Bonus) in `no_std`, tracks persistent completion + QA Points across sessions,
//! picks random unfinished missions from the lowest incomplete tier, lets testers toggle
//! `PASS` / `ISSUE` / `SKIP` on every check question with D-Pad / Enter (zero typing!), and
//! exports a structured `=== PLAYTEST_MISSION_REPORT ===` block to BOTH `viper_crime_syndicate.log`
//! and a standalone `crime_syndicate_qa_<ID>.txt` mod file (zero extra PE imports, zero network).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::{Game, Result};

use crate::ModState;

/// Raw embedded mission specification (`crime_syndicate_playtest_missions.txt`).
pub(crate) const RAW_MISSIONS_TXT: &str = include_str!("../crime_syndicate_playtest_missions.txt");

/// Persistent progress filename stored in `mods\viper-crime-syndicate\`.
pub(crate) const PROGRESS_FILE: &str = "crime_syndicate_playtest_progress.txt";

/// Mod version string stamped into every exported QA report.
pub(crate) const MOD_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Tier 6 represents the `X-xx` Bonus missions at the bottom of the spec.
pub(crate) const TIER_BONUS: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheckAnswer {
    Unanswered,
    Pass,
    Issue,
    Skip,
}

impl CheckAnswer {
    pub(crate) fn cycle(self) -> Self {
        match self {
            Self::Unanswered => Self::Pass,
            Self::Pass => Self::Issue,
            Self::Issue => Self::Skip,
            Self::Skip => Self::Pass,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Unanswered => "OPEN",
            Self::Pass => "PASS",
            Self::Issue => "ISSUE",
            Self::Skip => "SKIP",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MissionStatus {
    Open,
    Pass,
    Issue,
    Skip,
}

impl MissionStatus {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Pass => "PASS",
            Self::Issue => "ISSUE",
            Self::Skip => "SKIP",
        }
    }

    pub(crate) fn from_code(s: &str) -> Option<Self> {
        match s.trim() {
            "PASS" => Some(Self::Pass),
            "ISSUE" => Some(Self::Issue),
            "SKIP" | "SKIPPED" => Some(Self::Skip),
            "OPEN" => Some(Self::Open),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaytestMission {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) tier: u8,
    pub(crate) difficulty: String,
    pub(crate) points: u32,
    pub(crate) setup: String,
    pub(crate) steps: String,
    pub(crate) checks: Vec<String>,
    pub(crate) note: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ActiveMissionSession {
    pub(crate) mission_idx: usize,
    pub(crate) mission_id: String,
    pub(crate) started_ms: u64,
    pub(crate) answers: Vec<CheckAnswer>,
    pub(crate) debug_shortcuts: Vec<String>,
    pub(crate) events: Vec<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct CompletedEntry {
    pub(crate) id: String,
    pub(crate) status: MissionStatus,
    pub(crate) points: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct PlaytestRunnerState {
    pub(crate) catalog: Vec<PlaytestMission>,
    pub(crate) loaded_progress: bool,
    pub(crate) completed: Vec<CompletedEntry>,
    pub(crate) active: Option<ActiveMissionSession>,
    pub(crate) selected_tier: u8,
    pub(crate) last_export_file: String,
    /// v1.0.0-beta.42: result of the last "Dump current vehicle" (shown in Developer tools).
    pub(crate) last_vehicle_dump: String,
    pub(crate) last_now_ms: u64,
}

impl Default for PlaytestRunnerState {
    fn default() -> Self {
        Self {
            catalog: Vec::new(),
            loaded_progress: false,
            completed: Vec::new(),
            active: None,
            selected_tier: 1,
            last_export_file: String::new(),
            last_vehicle_dump: String::new(),
            last_now_ms: 0,
        }
    }
}

impl PlaytestRunnerState {
    pub(crate) fn ensure_catalog(&mut self) {
        if self.catalog.is_empty() {
            self.catalog = parse_all_missions(RAW_MISSIONS_TXT);
        }
    }

    pub(crate) fn status_of(&self, id: &str) -> MissionStatus {
        self.completed
            .iter()
            .find(|c| c.id == id)
            .map_or(MissionStatus::Open, |c| c.status)
    }

    pub(crate) fn record_completion(&mut self, id: &str, status: MissionStatus, points: u32) {
        let awarded = match status {
            MissionStatus::Pass | MissionStatus::Issue => points,
            MissionStatus::Open | MissionStatus::Skip => 0,
        };
        if let Some(existing) = self.completed.iter_mut().find(|c| c.id == id) {
            existing.status = status;
            existing.points = awarded;
        } else {
            self.completed.push(CompletedEntry {
                id: String::from(id),
                status,
                points: awarded,
            });
        }
    }

    pub(crate) fn record_debug_shortcut(&mut self, name: &str) {
        if let Some(ref mut act) = self.active {
            if act.debug_shortcuts.len() < 16 && !act.debug_shortcuts.iter().any(|s| s == name) {
                act.debug_shortcuts.push(String::from(name));
            }
        }
    }

    pub(crate) fn record_event(&mut self, ev: &str) {
        if let Some(ref mut act) = self.active {
            if act.events.len() < 24 {
                act.events.push(String::from(ev));
            }
        }
    }
}

/// Parses every `[T1-01]`..`[T5-04]` & `[X-01]`..`[X-07]` mission from `crime_syndicate_playtest_missions.txt`.
pub(crate) fn parse_all_missions(raw: &str) -> Vec<PlaytestMission> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Field {
        None,
        Setup,
        Steps,
        Check,
        Note,
    }

    let mut out: Vec<PlaytestMission> = Vec::new();
    let mut cur: Option<PlaytestMission> = None;
    let mut field = Field::None;

    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();

        // Section / divider lines end the current mission cleanly.
        if trimmed.starts_with("####") || trimmed.starts_with("====") || trimmed.starts_with("--- ") {
            if let Some(m) = cur.take() {
                out.push(m);
            }
            field = Field::None;
            continue;
        }

        // Mission header: `[T1-01] OPEN, FLIP, CLOSE    QUICK, 10 pts` or `[X-01] ...`
        if let Some(m) = parse_mission_header(trimmed) {
            if let Some(prev) = cur.take() {
                out.push(prev);
            }
            cur = Some(m);
            field = Field::None;
            continue;
        }

        let Some(ref mut m) = cur else { continue };
        if trimmed.is_empty() {
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("SETUP:") {
            field = Field::Setup;
            append_line(&mut m.setup, rest.trim());
        } else if let Some(rest) = trimmed.strip_prefix("STEPS:") {
            field = Field::Steps;
            append_line(&mut m.steps, rest.trim());
        } else if let Some(rest) = trimmed.strip_prefix("CHECK:") {
            field = Field::Check;
            let body = rest.trim();
            if let Some(q) = body.strip_prefix("- ") {
                m.checks.push(String::from(q.trim()));
            } else if !body.is_empty() {
                m.checks.push(String::from(body));
            }
        } else if let Some(rest) = trimmed.strip_prefix("NOTE:") {
            field = Field::Note;
            append_line(&mut m.note, rest.trim());
        } else {
            match field {
                Field::Setup => append_line(&mut m.setup, trimmed),
                Field::Steps => append_line(&mut m.steps, trimmed),
                Field::Note => append_line(&mut m.note, trimmed),
                Field::Check => {
                    if let Some(q) = trimmed.strip_prefix("- ") {
                        m.checks.push(String::from(q.trim()));
                    } else if let Some(last) = m.checks.last_mut() {
                        last.push(' ');
                        last.push_str(trimmed);
                    }
                }
                Field::None => {}
            }
        }
    }

    if let Some(m) = cur.take() {
        out.push(m);
    }
    out
}

fn append_line(dst: &mut String, text: &str) {
    if text.is_empty() {
        return;
    }
    if !dst.is_empty() {
        dst.push(' ');
    }
    dst.push_str(text);
}

fn parse_mission_header(line: &str) -> Option<PlaytestMission> {
    if !line.starts_with('[') {
        return None;
    }
    let close = line.find(']')?;
    let id = line[1..close].trim();
    let tier = tier_from_id(id)?;
    let rest = line[close + 1..].trim();
    if rest.is_empty() {
        return None;
    }

    // Trailing difficulty + points: e.g. `QUICK, 10 pts`, `STANDARD, 20 pts`, `BIG, 40 pts`, `SESSION, 80 pts`
    let (title_part, difficulty, points) = if let Some(pts_idx) = rest.rfind(" pts") {
        let before_pts = rest[..pts_idx].trim_end();
        if let Some(comma) = before_pts.rfind(',') {
            let pts_str = before_pts[comma + 1..].trim();
            let pts = pts_str.parse::<u32>().unwrap_or(20);
            let before_comma = before_pts[..comma].trim_end();
            let diff_start = before_comma
                .rfind(|c: char| c.is_ascii_whitespace())
                .map_or(0, |i| i + 1);
            let diff = before_comma[diff_start..].trim();
            let title = before_comma[..diff_start].trim();
            (title, diff, pts)
        } else {
            (rest, "STANDARD", 20)
        }
    } else {
        (rest, "STANDARD", 20)
    };

    Some(PlaytestMission {
        id: String::from(id),
        title: String::from(title_part),
        tier,
        difficulty: String::from(difficulty),
        points,
        setup: String::new(),
        steps: String::new(),
        checks: Vec::new(),
        note: String::new(),
    })
}

pub(crate) fn tier_from_id(id: &str) -> Option<u8> {
    if let Some(rest) = id.strip_prefix('T') {
        let dash = rest.find('-')?;
        let n = rest[..dash].parse::<u8>().ok()?;
        if (1..=5).contains(&n) {
            return Some(n);
        }
    } else if id.starts_with("X-") {
        return Some(TIER_BONUS);
    }
    None
}

pub(crate) fn tier_label(tier: u8) -> &'static str {
    match tier {
        1 => "Tier 1: Foundation",
        2 => "Tier 2: Crew & Rides",
        3 => "Tier 3: Money & Ops",
        4 => "Tier 4: Major Heists",
        5 => "Tier 5: Endurance",
        _ => "Bonus Missions",
    }
}

/// Returns the lowest tier (`1..=6`) that still has at least one `[OPEN]` mission.
pub(crate) fn lowest_incomplete_tier(
    missions: &[PlaytestMission],
    completed: &[CompletedEntry],
) -> Option<u8> {
    for tier in 1..=TIER_BONUS {
        let has_open = missions.iter().any(|m| {
            m.tier == tier
                && !completed
                    .iter()
                    .any(|c| c.id == m.id && c.status != MissionStatus::Open)
        });
        if has_open {
            return Some(tier);
        }
    }
    None
}

/// Picks a pseudo-random uncompleted mission index from the lowest incomplete tier.
pub(crate) fn pick_random_next_mission(
    missions: &[PlaytestMission],
    completed: &[CompletedEntry],
    seed: u64,
) -> Option<usize> {
    let tier = lowest_incomplete_tier(missions, completed)?;
    let candidates: Vec<usize> = missions
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.tier == tier
                && !completed
                    .iter()
                    .any(|c| c.id == m.id && c.status != MissionStatus::Open)
        })
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    // SplitMix64-style hash so consecutive picks vary cleanly.
    let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    Some(candidates[(x as usize) % candidates.len()])
}

/// Tallies total earned QA Points across all completed missions (`Pass` & `Issue` award points).
pub(crate) fn total_qa_points(completed: &[CompletedEntry]) -> u32 {
    completed.iter().map(|c| c.points).sum()
}

/// Computes overall mission outcome (`PASS`, `ISSUE`, `PARTIAL`, or `SKIPPED`) from check answers.
pub(crate) fn summarize_mission_result(answers: &[CheckAnswer]) -> (&'static str, MissionStatus) {
    if answers.is_empty() {
        return ("PASS", MissionStatus::Pass);
    }
    let any_issue = answers.iter().any(|a| *a == CheckAnswer::Issue);
    let any_pass = answers.iter().any(|a| *a == CheckAnswer::Pass);
    let all_skip = answers.iter().all(|a| *a == CheckAnswer::Skip);
    let any_unanswered = answers.iter().any(|a| *a == CheckAnswer::Unanswered);

    if all_skip {
        ("SKIPPED", MissionStatus::Skip)
    } else if any_issue {
        ("ISSUE", MissionStatus::Issue)
    } else if any_pass && !any_unanswered {
        ("PASS", MissionStatus::Pass)
    } else if any_pass {
        ("PARTIAL", MissionStatus::Pass)
    } else {
        ("SKIPPED", MissionStatus::Skip)
    }
}

pub(crate) fn encode_progress(completed: &[CompletedEntry]) -> String {
    let mut out = String::from("# Crime Syndicate Playtest Mission Progress\n");
    for c in completed {
        out.push_str(&format!("{}|{}|{}\n", c.id, c.status.label(), c.points));
    }
    out
}

pub(crate) fn decode_progress(raw: &str) -> Vec<CompletedEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mut parts = t.split('|');
        let Some(id) = parts.next().map(str::trim) else { continue };
        let Some(st_str) = parts.next() else { continue };
        let Some(status) = MissionStatus::from_code(st_str) else { continue };
        let points = parts
            .next()
            .and_then(|p| p.trim().parse::<u32>().ok())
            .unwrap_or(0);
        if !id.is_empty() {
            out.push(CompletedEntry {
                id: String::from(id),
                status,
                points,
            });
        }
    }
    out
}

pub(crate) struct ReportContext<'a> {
    pub(crate) mod_version: &'a str,
    pub(crate) input_mode: &'a str,
    pub(crate) duration_sec: u64,
    pub(crate) coords: [f32; 3],
    pub(crate) wanted_level: i32,
    pub(crate) active_op: &'a str,
    pub(crate) total_points_after: u32,
}

/// Formats the structured `=== PLAYTEST_MISSION_REPORT ===` block for log & standalone `.txt` export.
pub(crate) fn format_mission_report(
    mission: &PlaytestMission,
    session: &ActiveMissionSession,
    ctx: &ReportContext<'_>,
) -> String {
    let (res_label, _) = summarize_mission_result(&session.answers);
    let mins = ctx.duration_sec / 60;
    let secs = ctx.duration_sec % 60;
    let shortcuts = if session.debug_shortcuts.is_empty() {
        String::from("none")
    } else {
        session.debug_shortcuts.join(", ")
    };

    let mut out = String::new();
    out.push_str("=== PLAYTEST_MISSION_REPORT ===\n");
    out.push_str(&format!("Mission ID: [{}] {}\n", mission.id, mission.title));
    out.push_str(&format!(
        "Tier: {} ({}, {} pts)\n",
        tier_label(mission.tier),
        mission.difficulty,
        mission.points
    ));
    out.push_str(&format!("Mod version: v{}\n", ctx.mod_version));
    out.push_str(&format!("Input: {}\n", ctx.input_mode));
    out.push_str(&format!("Duration: {:02}:{:02}\n", mins, secs));
    out.push_str(&format!(
        "Coords: ({:.1}, {:.1}, {:.1}) | Wanted: {}* | Active Op: {}\n",
        ctx.coords[0], ctx.coords[1], ctx.coords[2], ctx.wanted_level, ctx.active_op
    ));
    out.push_str(&format!("Debug shortcuts used: {}\n", shortcuts));
    out.push_str(&format!("Result: {}\n", res_label));
    out.push_str(&format!("QA Points Total: {} pts\n", ctx.total_points_after));
    out.push_str("Per question:\n");
    for (i, q) in mission.checks.iter().enumerate() {
        let ans = session
            .answers
            .get(i)
            .copied()
            .unwrap_or(CheckAnswer::Unanswered);
        out.push_str(&format!("  Q{}: [{}] {}\n", i + 1, ans.label(), q));
    }
    if !session.events.is_empty() {
        out.push_str("Session telemetry:\n");
        for ev in &session.events {
            out.push_str(&format!("  - {}\n", ev));
        }
    }
    out.push_str("Attach: mods\\viper-crime-syndicate\\viper_crime_syndicate.log\n");
    out.push_str("Perk Tiers (submission-gated — send your exported log to claim):\n");
    out.push_str("  - 150 pts: Name a Soldier / NPC (non-offensive custom name)\n");
    out.push_str("  - 350 pts: Custom Garage Vehicle (export via Dump current vehicle)\n");
    out.push_str("  - [Where to send your log: TBD]\n");
    out.push_str("=== END_PLAYTEST_MISSION_REPORT ===\n");
    out
}

pub(crate) fn load_progress_if_needed(g: &Game<'_>, st: &mut ModState) {
    st.playtest.ensure_catalog();
    if st.playtest.loaded_progress {
        return;
    }
    st.playtest.loaded_progress = true;
    if let Ok(bytes) = g.read_mod_file(PROGRESS_FILE) {
        if let Ok(text) = core::str::from_utf8(&bytes) {
            st.playtest.completed = decode_progress(text);
        }
    }
    if let Some(t) = lowest_incomplete_tier(&st.playtest.catalog, &st.playtest.completed) {
        st.playtest.selected_tier = t;
    }
}

pub(crate) fn save_progress(g: &Game<'_>, st: &ModState) {
    let encoded = encode_progress(&st.playtest.completed);
    let _ = g.write_mod_file(PROGRESS_FILE, encoded.as_bytes());
}

/// Starts a specific mission by catalog index.
pub(crate) fn action_start_mission(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    mission_idx: usize,
) -> Result<()> {
    let now = g.now_ms();
    let msg = {
        let mut st = state.borrow_mut();
        load_progress_if_needed(g, &mut st);
        let Some(m) = st.playtest.catalog.get(mission_idx).cloned() else {
            return Ok(());
        };
        let answers = alloc::vec![CheckAnswer::Unanswered; m.checks.len()];
        st.playtest.selected_tier = m.tier;
        st.playtest.active = Some(ActiveMissionSession {
            mission_idx,
            mission_id: m.id.clone(),
            started_ms: now,
            answers,
            debug_shortcuts: Vec::new(),
            events: Vec::new(),
        });
        format!("Playtest Mission [{}] {} started ({} pts)!", m.id, m.title, m.points)
    };
    viper::log!("crime-syndicate: [QA] {msg}");
    crate::cs_notify(g, &msg)
}

/// Picks a random uncompleted mission from the lowest unfinished tier (`1 -> 5 -> Bonus`).
pub(crate) fn action_random_next(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let now = g.now_ms();
    let picked = {
        let mut st = state.borrow_mut();
        load_progress_if_needed(g, &mut st);
        let seed = now ^ ((st.playtest.completed.len() as u64).wrapping_mul(0x517C_C1B7));
        pick_random_next_mission(&st.playtest.catalog, &st.playtest.completed, seed)
    };
    if let Some(idx) = picked {
        action_start_mission(g, state, idx)
    } else {
        crate::cs_notify(g, "All Playtest Missions complete! Pick any mission from Browse by Tier to re-run.")
    }
}

pub(crate) fn action_select_tier(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    tier: u8,
) -> Result<()> {
    let mut st = state.borrow_mut();
    load_progress_if_needed(g, &mut st);
    st.playtest.selected_tier = tier.clamp(1, TIER_BONUS);
    Ok(())
}

pub(crate) fn action_toggle_check(
    _g: &Game<'_>,
    state: &RefCell<ModState>,
    q_idx: usize,
) -> Result<()> {
    let mut st = state.borrow_mut();
    if let Some(ref mut act) = st.playtest.active {
        if let Some(ans) = act.answers.get_mut(q_idx) {
            *ans = ans.cycle();
        }
    }
    Ok(())
}

/// v1.0.0-beta.41 TestFright report form: answer one check directly (1 = PASS, 2 = ISSUE, 3 = SKIP).
pub(crate) fn action_set_check(state: &RefCell<ModState>, q_idx: usize, answer: u32) -> Result<()> {
    let mut st = state.borrow_mut();
    if let Some(ref mut act) = st.playtest.active {
        if let Some(ans) = act.answers.get_mut(q_idx) {
            *ans = match answer {
                1 => CheckAnswer::Pass,
                2 => CheckAnswer::Issue,
                3 => CheckAnswer::Skip,
                _ => CheckAnswer::Unanswered,
            };
        }
    }
    Ok(())
}

pub(crate) fn action_abandon_mission(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let id = {
        let mut st = state.borrow_mut();
        st.playtest.active.take().map(|a| a.mission_id)
    };
    if let Some(id) = id {
        crate::cs_notify(g, &format!("Abandoned Playtest Mission [{id}]."))
    } else {
        Ok(())
    }
}

pub(crate) fn action_skip_mission(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if let Some(ref mut act) = st.playtest.active {
        for a in &mut act.answers {
            *a = CheckAnswer::Skip;
        }
    }
    drop(st);
    action_finish_and_export(g, state)
}

/// Finishes the active mission, saves progress + QA Points, appends the formatted report to
/// `viper_crime_syndicate.log`, and writes standalone `crime_syndicate_qa_<ID>.txt`.
pub(crate) fn action_finish_and_export(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let now = g.now_ms();
    let coords = g
        .player()
        .ok()
        .and_then(|p| p.position().ok())
        .map_or([0.0, 0.0, 0.0], |v| [v.x, v.y, v.z]);
    let wanted = g
        .player()
        .ok()
        .and_then(|p| p.wanted_level().ok())
        .unwrap_or(0) as i32;

    let (mission, session, active_op, total_pts, file_name) = {
        let mut st = state.borrow_mut();
        load_progress_if_needed(g, &mut st);
        let Some(act) = st.playtest.active.take() else {
            return Ok(());
        };
        let Some(m) = st.playtest.catalog.get(act.mission_idx).cloned() else {
            return Ok(());
        };
        let (_, status) = summarize_mission_result(&act.answers);
        st.playtest.record_completion(&m.id, status, m.points);
        let total = total_qa_points(&st.playtest.completed);
        let op_name = if st.prison_break_scene.is_some() {
            "Prison Break"
        } else if st.skyfall_kidnap.is_some() {
            "Skyfall Part 2"
        } else if st.skyfall_airbase.is_some() {
            "Skyfall Part 1"
        } else if st.debt_ceiling_scene.is_some() {
            "Clear Sky"
        } else if st.heist.active_op.is_some() {
            "Syndicate Op"
        } else {
            "Free Roam"
        };
        let fname = format!("crime_syndicate_qa_{}.txt", m.id.replace('-', "_"));
        st.playtest.last_export_file = fname.clone();
        save_progress(g, &st);
        (m, act, op_name, total, fname)
    };

    let duration_sec = now.saturating_sub(session.started_ms) / 1_000;
    let ctx = ReportContext {
        mod_version: MOD_VERSION,
        input_mode: "Controller / Keyboard",
        duration_sec,
        coords,
        wanted_level: wanted,
        active_op,
        total_points_after: total_pts,
    };
    let report = format_mission_report(&mission, &session, &ctx);
    viper::log!("\n{report}");
    let wrote = g.write_mod_file(&file_name, report.as_bytes()).is_ok();
    let (res_label, _) = summarize_mission_result(&session.answers);
    let toast = if wrote {
        format!(
            "QA [{}] {res_label}! Total: {total_pts} pts — report saved to mods\\viper-crime-syndicate\\{file_name} & logged!",
            mission.id
        )
    } else {
        format!(
            "QA [{}] {res_label}! Total: {total_pts} pts — report logged to viper_crime_syndicate.log!",
            mission.id
        )
    };
    crate::cs_notify(g, &toast)
}

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push(' '),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// Appends `"qa":{...}` JSON state for SYNDICATE OS's `Playtest Missions` app.
pub(crate) fn append_playtest_json(j: &mut String, st: &ModState, now_ms: u64) {
    let catalog = &st.playtest.catalog;
    let total_missions = catalog.len();
    let done_count = st
        .playtest
        .completed
        .iter()
        .filter(|c| c.status != MissionStatus::Open)
        .count();
    let pts = total_qa_points(&st.playtest.completed);
    let next_tier = lowest_incomplete_tier(catalog, &st.playtest.completed).unwrap_or(1);
    let sel_tier = st.playtest.selected_tier.clamp(1, TIER_BONUS);

    j.push_str(",\"qa\":{");
    j.push_str(&format!(
        "\"points\":{},\"done\":{},\"total\":{},\"nextTier\":{},\"selTier\":{},\"lastExport\":\"{}\",\"lastVehDump\":\"{}\"",
        pts,
        done_count,
        total_missions,
        next_tier,
        sel_tier,
        json_esc(&st.playtest.last_export_file),
        json_esc(&st.playtest.last_vehicle_dump),
    ));

    // Active mission payload (if any)
    j.push_str(",\"active\":");
    if let Some(ref act) = st.playtest.active {
        if let Some(m) = catalog.get(act.mission_idx) {
            let elapsed_sec = now_ms.saturating_sub(act.started_ms) / 1_000;
            j.push_str(&format!(
                "{{\"idx\":{},\"id\":\"{}\",\"title\":\"{}\",\"tier\":{},\"tierLabel\":\"{}\",\"diff\":\"{}\",\"pts\":{},\"sec\":{},\"setup\":\"{}\",\"steps\":\"{}\",\"note\":\"{}\",\"checks\":[",
                act.mission_idx,
                json_esc(&m.id),
                json_esc(&m.title),
                m.tier,
                json_esc(tier_label(m.tier)),
                json_esc(&m.difficulty),
                m.points,
                elapsed_sec,
                json_esc(&m.setup),
                json_esc(&m.steps),
                json_esc(&m.note),
            ));
            for (qi, q) in m.checks.iter().enumerate() {
                if qi > 0 {
                    j.push(',');
                }
                let ans = act.answers.get(qi).copied().unwrap_or(CheckAnswer::Unanswered);
                j.push_str(&format!(
                    "{{\"q\":\"{}\",\"a\":\"{}\"}}",
                    json_esc(q),
                    ans.label(),
                ));
            }
            j.push_str("]}");
        } else {
            j.push_str("null");
        }
    } else {
        j.push_str("null");
    }

    // Selected tier mission list
    j.push_str(",\"tierMissions\":[");
    let mut first = true;
    for (idx, m) in catalog.iter().enumerate() {
        if m.tier != sel_tier {
            continue;
        }
        if !first {
            j.push(',');
        }
        first = false;
        let status = st.playtest.status_of(&m.id).label();
        j.push_str(&format!(
            "{{\"idx\":{},\"id\":\"{}\",\"title\":\"{}\",\"pts\":{},\"st\":\"{}\"}}",
            idx,
            json_esc(&m.id),
            json_esc(&m.title),
            m.points,
            status,
        ));
    }
    j.push_str("]}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_95_playtest_missions_cleanly() {
        let missions = parse_all_missions(RAW_MISSIONS_TXT);
        assert!(
            missions.len() >= 70 && missions.len() <= 105,
            "expected ~95 missions from crime_syndicate_playtest_missions.txt, got {}",
            missions.len()
        );
        assert_eq!(missions.first().unwrap().id, "T1-01");
        assert_eq!(missions.last().unwrap().id, "X-07");

        // Verify all 6 tiers (1..5 + Bonus) are populated and every mission has steps & checks.
        for t in 1..=TIER_BONUS {
            let count = missions.iter().filter(|m| m.tier == t).count();
            assert!(count >= 4, "tier {t} should have >= 4 missions (got {count})");
        }
        for m in &missions {
            assert!(!m.title.is_empty(), "empty title on {}", m.id);
            assert!(m.points >= 10, "invalid points on {}: {}", m.id, m.points);
            assert!(!m.steps.is_empty(), "empty steps on {}", m.id);
            assert!(!m.checks.is_empty(), "no check questions on {}", m.id);
        }
    }

    #[test]
    fn lowest_tier_random_selector_and_points_tally() {
        let missions = parse_all_missions(RAW_MISSIONS_TXT);
        let mut completed: Vec<CompletedEntry> = Vec::new();
        assert_eq!(lowest_incomplete_tier(&missions, &completed), Some(1));

        let pick1 = pick_random_next_mission(&missions, &completed, 12345).unwrap();
        assert_eq!(missions[pick1].tier, 1);

        // Complete all Tier 1 missions -> lowest incomplete must advance to Tier 2!
        for m in missions.iter().filter(|m| m.tier == 1) {
            completed.push(CompletedEntry {
                id: m.id.clone(),
                status: MissionStatus::Pass,
                points: m.points,
            });
        }
        assert_eq!(lowest_incomplete_tier(&missions, &completed), Some(2));
        let pick2 = pick_random_next_mission(&missions, &completed, 99999).unwrap();
        assert_eq!(missions[pick2].tier, 2);

        let expected_t1_pts: u32 = missions.iter().filter(|m| m.tier == 1).map(|m| m.points).sum();
        assert_eq!(total_qa_points(&completed), expected_t1_pts);

        // Progress encode/decode round-trip
        let enc = encode_progress(&completed);
        let dec = decode_progress(&enc);
        assert_eq!(dec.len(), completed.len());
        assert_eq!(dec[0].id, completed[0].id);
        assert_eq!(dec[0].status, MissionStatus::Pass);
        assert_eq!(dec[0].points, completed[0].points);
    }

    #[test]
    fn formats_structured_playtest_mission_report() {
        let missions = parse_all_missions(RAW_MISSIONS_TXT);
        let m = &missions[0]; // T1-01
        let session = ActiveMissionSession {
            mission_idx: 0,
            mission_id: m.id.clone(),
            started_ms: 10_000,
            answers: alloc::vec![
                CheckAnswer::Pass,
                CheckAnswer::Pass,
                CheckAnswer::Issue,
                CheckAnswer::Skip,
            ],
            debug_shortcuts: alloc::vec![String::from("Free Vehicle Calls")],
            events: alloc::vec![String::from("Opened SYNDICATE OS")],
        };
        let ctx = ReportContext {
            mod_version: "1.0.0-beta.30",
            input_mode: "Controller / Keyboard",
            duration_sec: 125,
            coords: [-7151.3, 3476.8, 6.3],
            wanted_level: 0,
            active_op: "Free Roam",
            total_points_after: 10,
        };
        let rep = format_mission_report(m, &session, &ctx);
        assert!(rep.contains("=== PLAYTEST_MISSION_REPORT ==="));
        assert!(rep.contains("Mission ID: [T1-01] OPEN, FLIP, CLOSE"));
        assert!(rep.contains("Duration: 02:05"));
        assert!(rep.contains("Result: ISSUE"));
        assert!(rep.contains("Q1: [PASS]"));
        assert!(rep.contains("Q3: [ISSUE]"));
        assert!(rep.contains("Q4: [SKIP]"));
        assert!(rep.contains("Debug shortcuts used: Free Vehicle Calls"));
        assert!(rep.contains("QA Points Total: 10 pts"));
        assert!(rep.contains("=== END_PLAYTEST_MISSION_REPORT ==="));
    }
}
