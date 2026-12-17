//! v1.0.0-beta.14: **Multi-Profile Flight Telemetry Recorder, Sequential Keyframes,
//! Catmull-Rom Spline Playback & Live ATC Go-Around / Taxi-Yield AI**.
//!
//! Supports 3 selectable profiles (same hotkeys: `Insert` Start/Stop & Save, `PageUp` Mark Next
//! Keyframe, `PageDown` Undo Last Keyframe):
//! 1. **Skyfall Jet** (`skyfall_flight_path.txt`, 6 phases)
//! 2. **Prison Break Chopper** (`prison_break_flight_path.txt`, 6 phases)
//! 3. **Skyfall Soldier Sortie** (`skyfall_soldier_path.txt`, 5 phases — works simultaneously
//!    while playtesting Skyfall Part 1!)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::Vec3;

use crate::heist::sin_cos;
use crate::sqrt_f32;

pub(crate) const SKYFALL_FLIGHT_PATH_FILE: &str = "skyfall_flight_path.txt";
pub(crate) const PRISON_BREAK_FLIGHT_PATH_FILE: &str = "prison_break_flight_path.txt";
pub(crate) const SKYFALL_SOLDIER_PATH_FILE: &str = "skyfall_soldier_path.txt";

pub(crate) const RECORDER_SAMPLE_INTERVAL_MS: u64 = 50; // 20 Hz
pub(crate) const RECORDER_MAX_SAMPLES: usize = 12_000; // 10 minutes at 20 Hz

/// Selectable telemetry recording profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum RecorderProfile {
    #[default]
    SkyfallJet = 0,
    PrisonBreakChopper = 1,
    SkyfallSoldierSortie = 2,
}

impl RecorderProfile {
    pub(crate) const ALL: [RecorderProfile; 3] = [
        Self::SkyfallJet,
        Self::PrisonBreakChopper,
        Self::SkyfallSoldierSortie,
    ];

    pub(crate) fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    pub(crate) fn id(self) -> u8 {
        self as u8
    }

    pub(crate) fn cycle_next(self) -> Self {
        match self {
            Self::SkyfallJet => Self::PrisonBreakChopper,
            Self::PrisonBreakChopper => Self::SkyfallSoldierSortie,
            Self::SkyfallSoldierSortie => Self::SkyfallJet,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::SkyfallJet => "Skyfall Jet",
            Self::PrisonBreakChopper => "Prison Break Chopper",
            Self::SkyfallSoldierSortie => "Skyfall Soldier Sortie",
        }
    }

    pub(crate) fn short_label(self) -> &'static str {
        match self {
            Self::SkyfallJet => "SKYFALL JET",
            Self::PrisonBreakChopper => "PRISON CHOPPER",
            Self::SkyfallSoldierSortie => "SOLDIER SORTIE",
        }
    }

    pub(crate) fn file_name(self) -> &'static str {
        match self {
            Self::SkyfallJet => SKYFALL_FLIGHT_PATH_FILE,
            Self::PrisonBreakChopper => PRISON_BREAK_FLIGHT_PATH_FILE,
            Self::SkyfallSoldierSortie => SKYFALL_SOLDIER_PATH_FILE,
        }
    }

    pub(crate) fn phase_names(self) -> &'static [&'static str] {
        match self {
            Self::SkyfallJet => &[
                "initial_position",
                "takeoff_start",
                "landing_sequence",
                "taxiing",
                "takeoff_start_vcia",
                "wide_circle_path",
            ],
            Self::PrisonBreakChopper => &[
                "wild_hog_pad",
                "outbound_takeoff",
                "prison_lz_approach",
                "prison_lz_touchdown",
                "escape_liftoff",
                "wild_hog_return_landing",
            ],
            Self::SkyfallSoldierSortie => &[
                "sortie_spawn",
                "sortie_takeoff",
                "strike_ingress",
                "attack_run",
                "egress_rtb",
            ],
        }
    }

    pub(crate) fn phase_count(self) -> u8 {
        self.phase_names().len() as u8
    }

    pub(crate) fn phase_name(self, phase_id: u8) -> Option<&'static str> {
        self.phase_names().get(phase_id as usize).copied()
    }
}

/// Exact 6 sequential keyframe phases for Operation Skyfall Part 2 (`RecorderProfile::SkyfallJet`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum FlightPhase {
    InitialPosition = 0,
    TakeoffStart = 1,
    LandingSequence = 2,
    Taxiing = 3,
    TakeoffStartVcia = 4,
    WideCirclePath = 5,
}

impl FlightPhase {
    pub(crate) fn id(self) -> u8 {
        self as u8
    }
}

/// Exact 6 sequential keyframe phases for Prison Break Chopper (`RecorderProfile::PrisonBreakChopper`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum PrisonBreakPhase {
    WildHogPad = 0,
    OutboundTakeoff = 1,
    PrisonLzApproach = 2,
    PrisonLzTouchdown = 3,
    EscapeLiftoff = 4,
    WildHogReturnLanding = 5,
}

impl PrisonBreakPhase {
    pub(crate) fn id(self) -> u8 {
        self as u8
    }
}

/// Exact 5 sequential keyframe phases for Skyfall Soldier Sortie (`RecorderProfile::SkyfallSoldierSortie`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum SoldierSortiePhase {
    SortieSpawn = 0,
    SortieTakeoff = 1,
    StrikeIngress = 2,
    AttackRun = 3,
    EgressRtb = 4,
}

impl SoldierSortiePhase {
    pub(crate) fn id(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlightSample {
    pub(crate) t_ms: u32,
    pub(crate) pos: [f32; 3],
    pub(crate) vel: [f32; 3],
    /// `[pitch, roll, heading]` in radians.
    pub(crate) rot: [f32; 3],
    pub(crate) speed: f32,
    pub(crate) on_ground: bool,
    pub(crate) phase_id: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FlightKeyframe {
    pub(crate) phase_id: u8,
    pub(crate) phase_name: String,
    pub(crate) sample_idx: usize,
    pub(crate) t_ms: u32,
    pub(crate) pos: [f32; 3],
    /// `[pitch, roll, heading]` in radians.
    pub(crate) rot: [f32; 3],
    pub(crate) speed: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FlightRecording {
    pub(crate) profile: RecorderProfile,
    pub(crate) keyframes: Vec<FlightKeyframe>,
    pub(crate) samples: Vec<FlightSample>,
}

impl FlightRecording {
    pub(crate) fn keyframe_id(&self, phase_id: u8) -> Option<&FlightKeyframe> {
        self.keyframes.iter().find(|k| k.phase_id == phase_id)
    }

    pub(crate) fn keyframe(&self, phase: FlightPhase) -> Option<&FlightKeyframe> {
        self.keyframe_id(phase.id())
    }

    /// Skyfall Jet: Initial spawn pose `(pos, heading_rad)` if `initial_position` was marked.
    pub(crate) fn initial_spawn_pose(&self) -> Option<(Vec3, f32)> {
        let kf = self.keyframe_id(FlightPhase::InitialPosition.id())?;
        Some((Vec3::new(kf.pos[0], kf.pos[1], kf.pos[2]), kf.rot[2]))
    }

    /// Skyfall Jet: Leg 1 (`TakeoffStart` -> end of `Taxiing`).
    pub(crate) fn leg1_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self
            .keyframe_id(FlightPhase::TakeoffStart.id())
            .or_else(|| self.keyframe_id(FlightPhase::InitialPosition.id()))
            .map_or(0, |k| k.sample_idx)
            .min(self.samples.len() - 1);
        let end = self
            .keyframe_id(FlightPhase::TakeoffStartVcia.id())
            .map_or(self.samples.len() - 1, |k| k.sample_idx.saturating_sub(1))
            .max(start);
        (end > start).then_some((start, end))
    }

    /// Skyfall Jet: Leg 2 (`TakeoffStartVcia` -> `WideCirclePath`).
    pub(crate) fn leg2_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self
            .keyframe_id(FlightPhase::TakeoffStartVcia.id())?
            .sample_idx
            .min(self.samples.len() - 1);
        let end = self
            .keyframe_id(FlightPhase::WideCirclePath.id())
            .map_or(self.samples.len() - 1, |k| k.sample_idx)
            .max(start);
        (end > start).then_some((start, end))
    }

    /// Skyfall Jet: Endless `WideCirclePath` finale loop.
    pub(crate) fn wide_circle_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self
            .keyframe_id(FlightPhase::WideCirclePath.id())?
            .sample_idx
            .min(self.samples.len() - 1);
        let end = self.samples.len() - 1;
        (end > start).then_some((start, end))
    }

    /// Prison Break Chopper: Wild Hog staging pad pose (`wild_hog_pad`).
    pub(crate) fn prison_pad_pose(&self) -> Option<(Vec3, f32)> {
        let kf = self.keyframe_id(PrisonBreakPhase::WildHogPad.id())?;
        Some((Vec3::new(kf.pos[0], kf.pos[1], kf.pos[2]), kf.rot[2]))
    }

    /// Prison Break Chopper: Outbound leg (`outbound_takeoff` -> `prison_lz_touchdown`).
    pub(crate) fn prison_outbound_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self
            .keyframe_id(PrisonBreakPhase::OutboundTakeoff.id())
            .or_else(|| self.keyframe_id(PrisonBreakPhase::WildHogPad.id()))
            .map_or(0, |k| k.sample_idx)
            .min(self.samples.len() - 1);
        let end = self
            .keyframe_id(PrisonBreakPhase::PrisonLzTouchdown.id())
            .or_else(|| self.keyframe_id(PrisonBreakPhase::EscapeLiftoff.id()))
            .map_or(self.samples.len() - 1, |k| k.sample_idx)
            .min(self.samples.len() - 1)
            .max(start);
        (end > start).then_some((start, end))
    }

    /// Prison Break Chopper: Hot escape & return leg (`escape_liftoff` -> `wild_hog_return_landing` / end).
    pub(crate) fn prison_return_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self
            .keyframe_id(PrisonBreakPhase::EscapeLiftoff.id())?
            .sample_idx
            .min(self.samples.len() - 1);
        let end = self
            .keyframe_id(PrisonBreakPhase::WildHogReturnLanding.id())
            .map_or(self.samples.len() - 1, |k| k.sample_idx.max(self.samples.len() - 1))
            .min(self.samples.len() - 1);
        (end > start).then_some((start, end))
    }

    /// Skyfall Soldier Sortie: Launch pose (`sortie_spawn`).
    pub(crate) fn sortie_spawn_pose(&self) -> Option<(Vec3, f32)> {
        let kf = self.keyframe_id(SoldierSortiePhase::SortieSpawn.id())?;
        Some((Vec3::new(kf.pos[0], kf.pos[1], kf.pos[2]), kf.rot[2]))
    }

    /// Skyfall Soldier Sortie: Full flight range (`sortie_takeoff` or 0 -> end).
    pub(crate) fn sortie_full_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self
            .keyframe_id(SoldierSortiePhase::SortieTakeoff.id())
            .or_else(|| self.keyframe_id(SoldierSortiePhase::SortieSpawn.id()))
            .map_or(0, |k| k.sample_idx)
            .min(self.samples.len() - 1);
        let end = self.samples.len() - 1;
        (end > start).then_some((start, end))
    }

    /// Skyfall Soldier Sortie: `(attack_start_ms, attack_end_ms)` relative to `sortie_full_range().0`.
    pub(crate) fn sortie_attack_window_ms(&self) -> Option<(f32, f32)> {
        let (start, end) = self.sortie_full_range()?;
        let t0 = self.samples[start].t_ms as f32;
        let t_end = self.samples[end].t_ms as f32;
        let dur = (t_end - t0).max(1.0);
        let atk_s = self
            .keyframe_id(SoldierSortiePhase::AttackRun.id())
            .map_or(dur * 0.45, |k| ((k.t_ms as f32) - t0).clamp(0.0, dur));
        let atk_e = self
            .keyframe_id(SoldierSortiePhase::EgressRtb.id())
            .map_or((atk_s + dur * 0.28).min(dur), |k| ((k.t_ms as f32) - t0).clamp(atk_s + 1000.0, dur));
        Some((atk_s, atk_e))
    }

    /// Compact human-readable serialization for `*_flight_path.txt`.
    pub(crate) fn serialize(&self) -> String {
        let mut out = format!(
            "# Crime Syndicate — Flight Path v2 ({})\n",
            self.profile.label()
        );
        out.push_str(&format!("PROFILE|{}\n", self.profile.id()));
        out.push_str(&format!(
            "# Keyframes: {}/{} | Samples: {} (20 Hz)\n",
            self.keyframes.len(),
            self.profile.phase_count(),
            self.samples.len()
        ));
        for kf in &self.keyframes {
            out.push_str(&format!(
                "KF|{}|{}|{}|{}|{:.2}|{:.2}|{:.2}|{:.4}|{:.4}|{:.4}|{:.2}\n",
                kf.phase_id,
                kf.phase_name,
                kf.sample_idx,
                kf.t_ms,
                kf.pos[0],
                kf.pos[1],
                kf.pos[2],
                kf.rot[0],
                kf.rot[1],
                kf.rot[2],
                kf.speed
            ));
        }
        for s in &self.samples {
            out.push_str(&format!(
                "S|{}|{:.2}|{:.2}|{:.2}|{:.2}|{:.2}|{:.2}|{:.4}|{:.4}|{:.4}|{:.2}|{}|{}\n",
                s.t_ms,
                s.pos[0],
                s.pos[1],
                s.pos[2],
                s.vel[0],
                s.vel[1],
                s.vel[2],
                s.rot[0],
                s.rot[1],
                s.rot[2],
                s.speed,
                u8::from(s.on_ground),
                s.phase_id
            ));
        }
        out
    }

    /// Deserializes any profile's flight path file (backward-compatible with `beta.13` v1 files!).
    pub(crate) fn deserialize(text: &str) -> Option<Self> {
        let mut rec = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let p: Vec<&str> = line.split('|').collect();
            match p.first().copied() {
                Some("PROFILE") if p.len() >= 2 => {
                    if let Some(prof) = p[1].parse::<u8>().ok().and_then(RecorderProfile::from_u8) {
                        rec.profile = prof;
                    }
                }
                Some("KF") if p.len() >= 12 => {
                    let Ok(phase_id) = p[1].parse::<u8>() else { continue };
                    let phase_name = String::from(p[2]);
                    let Ok(sample_idx) = p[3].parse::<usize>() else { continue };
                    let Ok(t_ms) = p[4].parse::<u32>() else { continue };
                    let (Ok(x), Ok(y), Ok(z)) = (p[5].parse::<f32>(), p[6].parse::<f32>(), p[7].parse::<f32>()) else {
                        continue;
                    };
                    let (Ok(pitch), Ok(roll), Ok(hdg)) =
                        (p[8].parse::<f32>(), p[9].parse::<f32>(), p[10].parse::<f32>())
                    else {
                        continue;
                    };
                    let Ok(speed) = p[11].parse::<f32>() else { continue };
                    rec.keyframes.push(FlightKeyframe {
                        phase_id,
                        phase_name,
                        sample_idx,
                        t_ms,
                        pos: [x, y, z],
                        rot: [pitch, roll, hdg],
                        speed,
                    });
                }
                Some("S") if p.len() >= 14 => {
                    if rec.samples.len() >= RECORDER_MAX_SAMPLES {
                        break;
                    }
                    let Ok(t_ms) = p[1].parse::<u32>() else { continue };
                    let (Ok(x), Ok(y), Ok(z)) = (p[2].parse::<f32>(), p[3].parse::<f32>(), p[4].parse::<f32>()) else {
                        continue;
                    };
                    let (Ok(vx), Ok(vy), Ok(vz)) = (p[5].parse::<f32>(), p[6].parse::<f32>(), p[7].parse::<f32>()) else {
                        continue;
                    };
                    let (Ok(pitch), Ok(roll), Ok(hdg)) =
                        (p[8].parse::<f32>(), p[9].parse::<f32>(), p[10].parse::<f32>())
                    else {
                        continue;
                    };
                    let Ok(speed) = p[11].parse::<f32>() else { continue };
                    let on_ground = p[12] == "1";
                    let phase_id = p[13].parse::<u8>().unwrap_or(0);
                    rec.samples.push(FlightSample {
                        t_ms,
                        pos: [x, y, z],
                        vel: [vx, vy, vz],
                        rot: [pitch, roll, hdg],
                        speed,
                        on_ground,
                        phase_id,
                    });
                }
                _ => {}
            }
        }
        if rec.keyframes.is_empty() && rec.samples.is_empty() {
            None
        } else {
            Some(rec)
        }
    }
}

/// Live in-game multi-profile sequential flight telemetry recorder state machine.
#[derive(Clone, Debug, Default)]
pub(crate) struct FlightRecorder {
    pub(crate) profile: RecorderProfile,
    pub(crate) active: bool,
    pub(crate) started_ms: u64,
    pub(crate) last_sample_ms: u64,
    pub(crate) last_hud_ms: u64,
    pub(crate) next_phase: u8,
    pub(crate) recording: FlightRecording,
    /// v1.0.0-beta.16: Instant in-place subtitle banner handle (replaced via `remove_subtitle` —
    /// ZERO queued feed notifications, ZERO per-second toast spam!).
    pub(crate) banner_sub: Option<viper::Subtitle>,
    pub(crate) last_banner_text: String,
    /// Instant flash message `(text, expires_ms)` shown immediately on `PageUp` / `PageDown` / `Insert`.
    pub(crate) flash_msg: Option<(String, u64)>,
}

impl FlightRecorder {
    pub(crate) fn cycle_profile(&mut self) -> RecorderProfile {
        if !self.active {
            self.profile = self.profile.cycle_next();
        }
        self.profile
    }

    pub(crate) fn set_profile(&mut self, profile: RecorderProfile) -> bool {
        if self.active {
            return false;
        }
        self.profile = profile;
        true
    }

    pub(crate) fn start(&mut self, now_ms: u64) {
        self.active = true;
        self.started_ms = now_ms;
        self.last_sample_ms = 0;
        self.last_hud_ms = 0;
        self.next_phase = 0;
        self.recording = FlightRecording {
            profile: self.profile,
            keyframes: Vec::new(),
            samples: Vec::new(),
        };
        self.last_banner_text.clear();
        self.flash_msg = None;
    }

    /// Sets an instant flash message (shown immediately on the in-place banner for `dur_ms`,
    /// replacing any prior flash immediately with zero queue!).
    pub(crate) fn set_flash(&mut self, msg: String, now_ms: u64, dur_ms: u64) {
        self.flash_msg = Some((msg, now_ms.saturating_add(dur_ms)));
    }

    /// Formats the instant in-place HUD banner text (steady-state OR snappy keyframe flash!).
    /// Notice: does NOT embed per-second ticking clocks so the banner stays rock-steady and
    /// only updates on real state/keyframe transitions — ZERO per-second toast spam!
    pub(crate) fn instant_banner_text(&self, now_ms: u64) -> String {
        let marked = self.recording.keyframes.len();
        let total = self.profile.phase_count();
        let next = self.next_phase_label();
        if let Some((ref flash, exp)) = self.flash_msg {
            if now_ms < exp {
                return format!(
                    "{flash}  |  KF {marked}/{total}  |  Next [PgUp]: {next}  |  [PgDn] Undo  |  [Ins] Save"
                );
            }
        }
        format!(
            "REC [{}]  |  KF {marked}/{total}  |  Next [PgUp]: {next}  |  [PgDn] Undo  |  [Ins] Save",
            self.profile.short_label()
        )
    }

    /// Immediately updates the in-place GTA VI subtitle banner if its text changed (or `force`),
    /// calling `remove_subtitle` on the previous line first so updates are 100% instant with ZERO
    /// notification queue lag!
    pub(crate) fn sync_instant_banner(&mut self, g: &viper::Game<'_>, now_ms: u64, force: bool) {
        if !self.active {
            if let Some(old) = self.banner_sub.take() {
                g.remove_subtitle(old);
            }
            self.last_banner_text.clear();
            return;
        }
        let text = self.instant_banner_text(now_ms);
        if !force && text == self.last_banner_text {
            return;
        }
        if let Some(old) = self.banner_sub.take() {
            g.remove_subtitle(old);
        }
        if let Ok(sub) = g.subtitle(&text, 60_000) {
            self.banner_sub = Some(sub);
            self.last_banner_text = text;
        }
    }

    pub(crate) fn clear_instant_banner(&mut self, g: &viper::Game<'_>) {
        if let Some(old) = self.banner_sub.take() {
            g.remove_subtitle(old);
        }
        self.last_banner_text.clear();
        self.flash_msg = None;
    }

    pub(crate) fn current_phase_id(&self) -> u8 {
        self.next_phase.saturating_sub(1).min(self.profile.phase_count().saturating_sub(1))
    }

    pub(crate) fn next_phase_label(&self) -> &'static str {
        self.profile
            .phase_name(self.next_phase)
            .unwrap_or("ALL MARKED (Ins to Save)")
    }

    /// Appends a 20 Hz telemetry sample if `>= 50 ms` has elapsed since the previous sample.
    pub(crate) fn push_sample(
        &mut self,
        now_ms: u64,
        pos: [f32; 3],
        vel: [f32; 3],
        rot: [f32; 3],
        speed: f32,
        on_ground: bool,
    ) -> bool {
        if !self.active || self.recording.samples.len() >= RECORDER_MAX_SAMPLES {
            return false;
        }
        if self.last_sample_ms > 0 && now_ms.saturating_sub(self.last_sample_ms) < RECORDER_SAMPLE_INTERVAL_MS {
            return false;
        }
        self.last_sample_ms = now_ms;
        let t_ms = now_ms.saturating_sub(self.started_ms).min(u32::MAX as u64) as u32;
        self.recording.samples.push(FlightSample {
            t_ms,
            pos,
            vel,
            rot,
            speed,
            on_ground,
            phase_id: self.current_phase_id(),
        });
        true
    }

    /// Marks the next sequential keyframe for the active profile and auto-advances `next_phase`.
    pub(crate) fn mark_next_keyframe(
        &mut self,
        now_ms: u64,
        pos: [f32; 3],
        rot: [f32; 3],
        speed: f32,
    ) -> Option<FlightKeyframe> {
        if !self.active {
            return None;
        }
        let phase_name = self.profile.phase_name(self.next_phase)?;
        let phase_id = self.next_phase;
        let t_ms = now_ms.saturating_sub(self.started_ms).min(u32::MAX as u64) as u32;
        let sample_idx = self.recording.samples.len().saturating_sub(1);
        let kf = FlightKeyframe {
            phase_id,
            phase_name: String::from(phase_name),
            sample_idx,
            t_ms,
            pos,
            rot,
            speed,
        };
        self.recording.keyframes.push(kf.clone());
        self.next_phase = (self.next_phase + 1).min(self.profile.phase_count());
        Some(kf)
    }

    /// Undoes the most recent keyframe, steps back `next_phase` by 1, and trims trailing samples.
    pub(crate) fn undo_last_keyframe(&mut self) -> Option<FlightKeyframe> {
        if !self.active {
            return None;
        }
        let popped = self.recording.keyframes.pop()?;
        self.next_phase = popped.phase_id;
        let keep = (popped.sample_idx + 1).min(self.recording.samples.len());
        self.recording.samples.truncate(keep);
        Some(popped)
    }

    pub(crate) fn stop_and_take(&mut self) -> FlightRecording {
        self.active = false;
        self.next_phase = 0;
        let mut rec = core::mem::take(&mut self.recording);
        rec.profile = self.profile;
        rec
    }

    pub(crate) fn hud_line(&self, now_ms: u64) -> String {
        let secs = now_ms.saturating_sub(self.started_ms) / 1000;
        let mins = secs / 60;
        let rem = secs % 60;
        let marked = self.recording.keyframes.len();
        let total = self.profile.phase_count();
        let pts = self.recording.samples.len();
        format!(
            "REC [{}] {:02}:{:02} ({pts} pts) | KF {marked}/{total} | Next [PgUp]: {} | Undo [PgDn] | Save [Ins]",
            self.profile.short_label(),
            mins,
            rem,
            self.next_phase_label()
        )
    }
}

// -------------------------------------------------------------------------------------------------
// Catmull-Rom Spline Evaluation & Seamless Loop Wrap (Zero-Jitter Every-Frame Playback)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlightPlaybackPose {
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    pub(crate) heading: f32,
    pub(crate) speed: f32,
    pub(crate) on_ground: bool,
    pub(crate) phase_id: u8,
    pub(crate) finished: bool,
}

/// Shortest signed angular delta `b - a` wrapped into `[-PI, PI]` (no CRT `fmodf`).
pub(crate) fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = b - a;
    if d.is_finite() {
        while d > core::f32::consts::PI {
            d -= core::f32::consts::TAU;
        }
        while d < -core::f32::consts::PI {
            d += core::f32::consts::TAU;
        }
    } else {
        d = 0.0;
    }
    d
}

fn catmull_rom_1d(p0: f32, p1: f32, p2: f32, p3: f32, u: f32) -> f32 {
    let u2 = u * u;
    let u3 = u2 * u;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * u
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * u3)
}

/// Evaluates a Catmull-Rom interpolated pose along `samples[start_idx..=end_idx]` at elapsed
/// `local_t_ms` (relative to `samples[start_idx].t_ms`).
pub(crate) fn sample_segment_spline(
    samples: &[FlightSample],
    start_idx: usize,
    end_idx: usize,
    local_t_ms: f32,
    loop_wrap: bool,
) -> Option<FlightPlaybackPose> {
    if samples.len() < 2 || start_idx >= end_idx || end_idx >= samples.len() {
        return None;
    }
    let slice = &samples[start_idx..=end_idx];
    let t0 = slice[0].t_ms as f32;
    let t_end = slice[slice.len() - 1].t_ms as f32;
    let dur = (t_end - t0).max(1.0);

    let (query_t, finished) = if loop_wrap {
        let mut wrapped = local_t_ms;
        if wrapped.is_finite() {
            let k = (wrapped / dur) as i64 as f32;
            wrapped -= k * dur;
            while wrapped < 0.0 {
                wrapped += dur;
            }
            while wrapped >= dur {
                wrapped -= dur;
            }
        } else {
            wrapped = 0.0;
        }
        (t0 + wrapped, false)
    } else if local_t_ms >= dur {
        let last = slice[slice.len() - 1];
        return Some(FlightPlaybackPose {
            pos: Vec3::new(last.pos[0], last.pos[1], last.pos[2]),
            vel: Vec3::new(last.vel[0], last.vel[1], last.vel[2]),
            heading: last.rot[2],
            speed: last.speed,
            on_ground: last.on_ground,
            phase_id: last.phase_id,
            finished: true,
        });
    } else {
        (t0 + local_t_ms.max(0.0), false)
    };

    let n = slice.len();
    let mut lo = 0usize;
    let mut hi = n - 2;
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if (slice[mid].t_ms as f32) <= query_t {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let i1 = lo;
    let i2 = (i1 + 1).min(n - 1);
    let i0 = if i1 > 0 {
        i1 - 1
    } else if loop_wrap {
        n - 2
    } else {
        0
    };
    let i3 = if i2 + 1 < n {
        i2 + 1
    } else if loop_wrap {
        1.min(n - 1)
    } else {
        n - 1
    };

    let s0 = slice[i0];
    let s1 = slice[i1];
    let s2 = slice[i2];
    let s3 = slice[i3];
    let seg_dt = ((s2.t_ms as f32) - (s1.t_ms as f32)).max(1.0);
    let u = ((query_t - (s1.t_ms as f32)) / seg_dt).clamp(0.0, 1.0);

    let pos = Vec3::new(
        catmull_rom_1d(s0.pos[0], s1.pos[0], s2.pos[0], s3.pos[0], u),
        catmull_rom_1d(s0.pos[1], s1.pos[1], s2.pos[1], s3.pos[1], u),
        catmull_rom_1d(s0.pos[2], s1.pos[2], s2.pos[2], s3.pos[2], u),
    );
    let vel = Vec3::new(
        s1.vel[0] + (s2.vel[0] - s1.vel[0]) * u,
        s1.vel[1] + (s2.vel[1] - s1.vel[1]) * u,
        s1.vel[2] + (s2.vel[2] - s1.vel[2]) * u,
    );
    let heading = s1.rot[2] + angle_diff(s1.rot[2], s2.rot[2]) * u;
    let speed = s1.speed + (s2.speed - s1.speed) * u;
    let on_ground = if u < 0.5 { s1.on_ground } else { s2.on_ground };
    let phase_id = if u < 0.5 { s1.phase_id } else { s2.phase_id };

    Some(FlightPlaybackPose {
        pos,
        vel,
        heading,
        speed,
        on_ground,
        phase_id,
        finished,
    })
}

// -------------------------------------------------------------------------------------------------
// Pure ATC Corridor Blocker, Go-Around & Taxi-Yield Helpers
// -------------------------------------------------------------------------------------------------

pub(crate) fn is_in_forward_corridor(
    origin: Vec3,
    heading: f32,
    target: Vec3,
    max_ahead_m: f32,
    half_width_m: f32,
    max_dz_m: f32,
) -> bool {
    let dx = target.x - origin.x;
    let dy = target.y - origin.y;
    let dz = (target.z - origin.z).abs();
    if dz > max_dz_m {
        return false;
    }
    let (s, c) = sin_cos(heading);
    let fwd = dx * (-s) + dy * c;
    let lat = (dx * c + dy * s).abs();
    fwd > 2.0 && fwd <= max_ahead_m && lat <= half_width_m
}

pub(crate) fn should_trigger_go_around(
    jet_pos: Vec3,
    jet_hdg: f32,
    vcia_pos: Vec3,
    obstacles: &[Vec3],
) -> bool {
    let flat_dx = vcia_pos.x - jet_pos.x;
    let flat_dy = vcia_pos.y - jet_pos.y;
    let dist_vcia = sqrt_f32(flat_dx * flat_dx + flat_dy * flat_dy);
    if dist_vcia > 350.0 || dist_vcia < 18.0 {
        return false;
    }
    obstacles
        .iter()
        .any(|&ob| is_in_forward_corridor(jet_pos, jet_hdg, ob, 220.0, 24.0, 18.0))
}

pub(crate) fn should_yield_taxi(jet_pos: Vec3, jet_hdg: f32, obstacles: &[Vec3]) -> bool {
    obstacles
        .iter()
        .any(|&ob| is_in_forward_corridor(jet_pos, jet_hdg, ob, 22.0, 9.0, 5.0))
}

pub(crate) fn default_takeoff_roll_speed(cur_speed: f32, dt_s: f32) -> (f32, bool) {
    let accel_mps2 = 9.5;
    let next_speed = (cur_speed + accel_mps2 * dt_s).min(56.0);
    let can_rotate = next_speed >= 42.0;
    (next_speed, can_rotate)
}

/// v1.0.0-beta.19: Pure landing-gear state selector (`1` = retract, `2` = deploy).
/// Retracts gear cleanly once airborne (`agl_m > 14.0`) outside `LandingSequence` / `Taxiing`,
/// and deploys gear on final approach, landing, and ground taxiing!
pub(crate) fn desired_landing_gear_state(agl_m: f32, on_ground: bool, phase_id: u8) -> i32 {
    if on_ground
        || agl_m <= 14.0
        || phase_id == FlightPhase::LandingSequence.id()
        || phase_id == FlightPhase::Taxiing.id()
        || phase_id == FlightPhase::InitialPosition.id()
    {
        2 // deploy
    } else {
        1 // retract
    }
}

/// v1.0.0-beta.23: Pure torque forces `(yaw_lateral_n, pitch_vertical_n, roll_wingtip_n)` for
/// zero-stutter physics-driven aircraft steering via `Entity::apply_force(Force::Force, ...)`
/// — **ZERO `set_heading(...)` and ZERO `set_position(...)` calls while moving/flying!**
/// Includes a hard **upright envelope & anti-inversion guard** (`|target_roll| <= 0.45 rad`,
/// `|target_pitch| <= 0.30 rad`, and strong counter-rolling righting torque whenever `|cur_roll| > 0.65`)
/// so torque overshoot can NEVER flip the aircraft upside down!
pub(crate) fn compute_smooth_flight_torques(
    cur_hdg: f32,
    target_hdg: f32,
    cur_pitch: f32,
    target_pitch: f32,
    cur_roll: f32,
    target_roll: f32,
    on_ground: bool,
) -> (f32, f32, f32) {
    let yaw_err = angle_diff(cur_hdg, target_hdg).clamp(-1.0, 1.0);
    // On ground, only gentle nosewheel steering when yaw_err is meaningful (> 0.04 rad) so
    // straight runway takeoff rolls have ZERO lateral twitch/stutter!
    let yaw_lateral = if on_ground {
        if yaw_err.abs() < 0.04 {
            0.0
        } else {
            (-yaw_err * 9.0).clamp(-14.0, 14.0)
        }
    } else {
        (-yaw_err * 11.0).clamp(-18.0, 18.0)
    };
    let clamped_pitch = target_pitch.clamp(-0.30, 0.30);
    let pitch_err = (clamped_pitch - cur_pitch).clamp(-0.45, 0.45);
    let pitch_vertical = if on_ground {
        0.0
    } else {
        (pitch_err * 10.0).clamp(-14.0, 14.0)
    };
    let roll_wingtip = if on_ground {
        0.0
    } else if cur_roll.abs() > 0.65 {
        // Hard anti-inversion righting torque: immediately level wings if bank exceeds ~37 deg!
        (-cur_roll * 28.0).clamp(-36.0, 36.0)
    } else {
        let clamped_roll = target_roll.clamp(-0.45, 0.45);
        let roll_err = (clamped_roll - cur_roll).clamp(-0.55, 0.55);
        (roll_err * 8.0).clamp(-12.0, 12.0)
    };
    (yaw_lateral, pitch_vertical, roll_wingtip)
}

/// v1.0.0-beta.23: Pure velocity calculation for:
/// - **Airborne flight**: responsive `kp = 1.15` path tracking (ZERO low-pass phase lag that caused
///   `beta.22` roll overshoot!) + continuous `max_spd` ceiling.
/// - **Ground runway roll (`on_ground && target_vel.z <= 0.5`)**: straight, jitter-free forward
///   runway speed preserving natural wheel-suspension Z (ZERO `err.z` tarmac jamming and ZERO
///   touchdown `58 m/s` speed wall!).
pub(crate) fn compute_smooth_flight_velocity(
    cur_pos: Vec3,
    cur_vel: Vec3,
    target_pos: Vec3,
    target_vel: Vec3,
    on_ground: bool,
    max_spd: f32,
) -> Vec3 {
    let err = Vec3::new(
        target_pos.x - cur_pos.x,
        target_pos.y - cur_pos.y,
        target_pos.z - cur_pos.z,
    );
    let rolling_on_wheels = on_ground && target_vel.z <= 0.5;
    let mut cmd = if rolling_on_wheels {
        // Straight-runway smooth roll: gentle bounded horizontal guidance + natural wheel Z!
        let kp = 0.65;
        let corr_xy = sqrt_f32(err.x * err.x + err.y * err.y) * kp;
        let scale = if corr_xy > 8.0 && corr_xy > 0.01 { 8.0 / corr_xy } else { 1.0 };
        Vec3::new(
            target_vel.x + err.x * kp * scale,
            target_vel.y + err.y * kp * scale,
            cur_vel.z.clamp(-2.0, 0.8),
        )
    } else {
        // Responsive airborne tracking (zero phase lag!) so jet stays locked on deidarazika's path!
        let kp = 1.15;
        Vec3::new(
            target_vel.x + err.x * kp,
            target_vel.y + err.y * kp,
            target_vel.z + (err.z * kp).clamp(-12.0, 14.0),
        )
    };
    let cmd_len = cmd.length();
    if cmd_len > max_spd && cmd_len > 0.01 {
        let s = max_spd / cmd_len;
        cmd = Vec3::new(cmd.x * s, cmd.y * s, cmd.z * s);
    }
    cmd
}

/// v1.0.0-beta.25: One sequential invisible 3D waypoint extracted from a recorded flight path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlightWaypoint {
    pub(crate) pos: Vec3,
    pub(crate) speed: f32,
    pub(crate) on_ground: bool,
    pub(crate) phase_id: u8,
}

/// v1.0.0-beta.25: Extracts clean sequential invisible waypoints from a recorded flight path
/// (`spacing_air_m` airborne, `spacing_ground_m` on ground) so the pilot AI flies naturally from
/// waypoint to waypoint (closed-loop!) instead of being dragged by an open-loop wall clock!
pub(crate) fn extract_flight_waypoints(
    samples: &[FlightSample],
    start: usize,
    end: usize,
    spacing_air_m: f32,
    spacing_ground_m: f32,
) -> Vec<FlightWaypoint> {
    if samples.is_empty() || start >= samples.len() || end >= samples.len() || end < start {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut last_pos: Option<Vec3> = None;
    for idx in start..=end {
        let s = &samples[idx];
        let p = Vec3::new(s.pos[0], s.pos[1], s.pos[2]);
        let spacing = if s.on_ground { spacing_ground_m } else { spacing_air_m };
        let keep = idx == start
            || idx == end
            || last_pos.is_none_or(|lp| lp.distance(p) >= spacing)
            || out.last().is_some_and(|prev: &FlightWaypoint| prev.phase_id != s.phase_id || prev.on_ground != s.on_ground);
        if keep {
            out.push(FlightWaypoint {
                pos: p,
                speed: s.speed,
                on_ground: s.on_ground,
                phase_id: s.phase_id,
            });
            last_pos = Some(p);
        }
    }
    out
}

/// v1.0.0-beta.25: Applies clean, balanced physics velocity guidance toward a closed-loop waypoint
/// WITHOUT unbalanced single-wingtip `apply_force_to_vehicle` (which caused net Z-force roll-spin
/// into the ocean!). Enforces a hard minimum airborne altitude floor so the jet can NEVER crash
/// into water!
pub(crate) fn drive_aircraft_smooth_physics(
    g: &viper::Game<'_>,
    v: &viper::Vehicle<'_>,
    cur_pos: Vec3,
    target_pos: Vec3,
    target_vel: Vec3,
    _target_hdg: f32,
    on_ground: bool,
    max_spd: f32,
) {
    let cur_vel = v.velocity().unwrap_or(target_vel);
    let mut safe_target = target_pos;
    if !on_ground {
        // Hard safety altitude floor when airborne (never dive into the ocean!).
        if safe_target.z < 35.0 && target_vel.z > -4.0 {
            safe_target.z = 35.0;
        }
    }
    let cmd = compute_smooth_flight_velocity(cur_pos, cur_vel, safe_target, target_vel, on_ground, max_spd);
    let _ = v.set_engine_on(true, true, false);
    if on_ground {
        let _ = crate::natives::set_vehicle_handbrake(g, v, false);
        let fwd_spd = sqrt_f32(cmd.x * cmd.x + cmd.y * cmd.y);
        let _ = crate::natives::set_vehicle_forward_speed(g, v, fwd_spd);
    }
    let _ = v.set_velocity(cmd);
}

/// v1.0.0-beta.28: Forward-only closed-loop waypoint advancer.
/// Advances `wp_idx` whenever the current waypoint is reached OR is **behind** the aircraft
/// (`dot(fwd, wp - pos) < 0` while airborne) — eliminating the `beta.26` post-liftoff bug where
/// lifting off past `wp[0]` caused `wp.pos - jp` to point straight backwards and reverse the jet!
/// Returns `(next_idx, finished_end)`.
pub(crate) fn advance_forward_waypoint(
    wps: &[FlightWaypoint],
    mut wp_idx: usize,
    cur_pos: Vec3,
    cur_hdg: f32,
    loop_path: bool,
) -> (usize, bool) {
    if wps.is_empty() {
        return (0, true);
    }
    let total = wps.len();
    let (s, c) = sin_cos(cur_hdg);
    let fwd_x = -s;
    let fwd_y = c;

    for _ in 0..total.min(12) {
        let idx = if loop_path { wp_idx % total } else { wp_idx.min(total - 1) };
        let wp = wps[idx];
        let dx = wp.pos.x - cur_pos.x;
        let dy = wp.pos.y - cur_pos.y;
        let flat_dist = sqrt_f32(dx * dx + dy * dy);
        let dist_3d = cur_pos.distance(wp.pos);
        let is_last = !loop_path && idx + 1 >= total;
        let cap_r = if wp.on_ground {
            if is_last {
                3.5
            } else if wp.phase_id == FlightPhase::Taxiing.id() {
                11.0
            } else {
                28.0
            }
        } else {
            165.0
        };

        if dist_3d <= cap_r {
            if is_last {
                return (idx, true);
            }
            wp_idx = if loop_path { (idx + 1) % total } else { idx + 1 };
            continue;
        }
        // If airborne and this waypoint is already BEHIND the nose (`dot < 0`) and reasonably
        // close (< 900 m), skip straight ahead to the next forward waypoint so we NEVER U-turn
        // or reverse in midair!
        if !wp.on_ground && !is_last && flat_dist < 900.0 {
            let dot_fwd = fwd_x * dx + fwd_y * dy;
            if dot_fwd < 0.0 {
                wp_idx = if loop_path { (idx + 1) % total } else { idx + 1 };
                continue;
            }
        }
        break;
    }
    let final_idx = if loop_path { wp_idx % total } else { wp_idx.min(total - 1) };
    (final_idx, false)
}

/// v1.0.0-beta.29: Pure realistic ground-taxi speed limiter for VCIA landing rollout & taxiway.
/// - `Taxiing` (`phase_id == 3`): caps straight taxi at `5.0..=7.0 m/s`, slows to `2.8..=4.5 m/s`
///   on turns (`|turn_err| > 0.35 rad`), ramps smoothly to `2.0..=5.0 m/s` within `16 m` of the
///   recorded parking spot, and comes to a dead `0.0 m/s` stop within `3.5 m`!
/// - `LandingSequence` runway rollout (`phase_id == 2`): smoothly decelerates `12.0..=48.0 m/s`.
pub(crate) fn compute_ground_taxi_speed(
    phase_id: u8,
    recorded_speed: f32,
    turn_err_rad: f32,
    dist_to_park_m: f32,
) -> f32 {
    if phase_id == FlightPhase::Taxiing.id() {
        if dist_to_park_m <= 3.5 {
            return 0.0;
        }
        let mut spd = recorded_speed.clamp(5.0, 7.0);
        if turn_err_rad.abs() > 0.35 {
            spd = spd.min(3.5);
        } else if turn_err_rad.abs() > 0.18 {
            spd = spd.min(5.0);
        }
        if dist_to_park_m < 16.0 {
            let t = ((dist_to_park_m - 3.5) / 12.5).clamp(0.0, 1.0);
            spd = spd.min(2.0 + 3.5 * t);
        }
        spd
    } else {
        // Runway landing rollout or departure roll: smooth deceleration down to taxi entry speed.
        recorded_speed.clamp(12.0, 48.0)
    }
}

/// v1.0.0-beta.28/29: Pure, mathematically non-reversing smooth flight velocity controller.
/// - **Airborne**: slews horizontal velocity smoothly toward `wp_pos` with a hard turn-rate cap
///   (`<= 0.55 rad` target lead per step) and hard minimum forward airspeed (`>= min_air_spd`,
///   at least `52 m/s`) — the jet can NEVER stall, stop, or fly backwards in midair!
/// - **Ground (`on_ground`)**: smooth VCIA landing rollout & slow safe taxiway (`<= 7.0 m/s`)
///   preserving natural wheel Z and stopping cleanly at the exact recorded parking spot.
pub(crate) fn compute_forward_cruise_velocity(
    cur_pos: Vec3,
    cur_vel: Vec3,
    cur_hdg: f32,
    wp_pos: Vec3,
    target_spd: f32,
    on_ground: bool,
    min_air_spd: f32,
    dt_s: f32,
) -> Vec3 {
    compute_forward_cruise_velocity_ex(
        cur_pos,
        cur_vel,
        cur_hdg,
        wp_pos,
        target_spd,
        on_ground,
        FlightPhase::LandingSequence.id(),
        999.0,
        min_air_spd,
        dt_s,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_forward_cruise_velocity_ex(
    cur_pos: Vec3,
    cur_vel: Vec3,
    cur_hdg: f32,
    wp_pos: Vec3,
    target_spd: f32,
    on_ground: bool,
    phase_id: u8,
    dist_to_park_m: f32,
    min_air_spd: f32,
    dt_s: f32,
) -> Vec3 {
    let dt = dt_s.clamp(0.01, 0.25);
    let dx = wp_pos.x - cur_pos.x;
    let dy = wp_pos.y - cur_pos.y;
    let flat_dist = sqrt_f32(dx * dx + dy * dy).max(1.0);
    let (s, c) = sin_cos(cur_hdg);
    let fwd_x = -s;
    let fwd_y = c;

    if on_ground {
        let wp_ang = crate::heading_toward(cur_pos, wp_pos);
        let turn_err = angle_diff(cur_hdg, wp_ang);
        let spd = compute_ground_taxi_speed(phase_id, target_spd, turn_err, dist_to_park_m);
        let des_x = (dx / flat_dist) * spd;
        let des_y = (dy / flat_dist) * spd;
        let alpha = (3.4 * dt).clamp(0.06, 0.40);
        return Vec3::new(
            cur_vel.x + (des_x - cur_vel.x) * alpha,
            cur_vel.y + (des_y - cur_vel.y) * alpha,
            cur_vel.z.clamp(-2.0, 0.8),
        );
    }

    // Current horizontal direction (use velocity when moving fast, else aircraft nose heading).
    let cur_hspd = sqrt_f32(cur_vel.x * cur_vel.x + cur_vel.y * cur_vel.y);
    let (cur_dir_x, cur_dir_y) = if cur_hspd >= 20.0 {
        (cur_vel.x / cur_hspd, cur_vel.y / cur_hspd)
    } else {
        (fwd_x, fwd_y)
    };
    let cur_ang = crate::heading_toward(Vec3::ZERO, Vec3::new(cur_dir_x, cur_dir_y, 0.0));
    let raw_ang = crate::heading_toward(cur_pos, wp_pos);
    // Clamp commanded turn lead to +/- 0.55 rad (~31 deg) so we always bank forward smoothly
    // and NEVER command a backwards velocity vector!
    let turn = angle_diff(cur_ang, raw_ang).clamp(-0.55, 0.55);
    let cmd_ang = cur_ang + turn;
    let (cs, cc) = sin_cos(cmd_ang);
    let spd = target_spd.clamp(min_air_spd.max(52.0), 96.0);
    let des_x = -cs * spd;
    let des_y = cc * spd;

    let safe_z = if wp_pos.z < 35.0 && flat_dist > 420.0 { 35.0 } else { wp_pos.z };
    let des_z = ((safe_z - cur_pos.z) * 0.42).clamp(-10.0, 16.0);

    let alpha = (2.4 * dt).clamp(0.04, 0.28);
    let mut vx = cur_vel.x + (des_x - cur_vel.x) * alpha;
    let mut vy = cur_vel.y + (des_y - cur_vel.y) * alpha;
    let vz = cur_vel.z + (des_z - cur_vel.z) * (alpha * 1.15).min(0.35);

    // Hard minimum forward airspeed floor so the aircraft can NEVER stop or stall in midair!
    let hspd = sqrt_f32(vx * vx + vy * vy);
    let floor = min_air_spd.max(52.0);
    if hspd < floor {
        if hspd > 1.0 {
            let scale = floor / hspd;
            vx *= scale;
            vy *= scale;
        } else {
            vx = -cs * floor;
            vy = cc * floor;
        }
    }
    Vec3::new(vx, vy, vz)
}

/// v1.0.0-beta.28/29: Drives an aircraft seamlessly from waypoint to waypoint with ZERO
/// `set_heading`, ZERO `set_position`, ZERO handoff cliffs, and slow safe VCIA taxiing!
#[allow(clippy::too_many_arguments)]
pub(crate) fn drive_forward_waypoint_flight(
    g: &viper::Game<'_>,
    v: &viper::Vehicle<'_>,
    cur_pos: Vec3,
    cur_hdg: f32,
    wp: FlightWaypoint,
    dist_to_park_m: f32,
    min_air_spd: f32,
    dt_s: f32,
) {
    let cur_vel = v.velocity().unwrap_or(Vec3::ZERO);
    let cmd = compute_forward_cruise_velocity_ex(
        cur_pos,
        cur_vel,
        cur_hdg,
        wp.pos,
        wp.speed,
        wp.on_ground,
        wp.phase_id,
        dist_to_park_m,
        min_air_spd,
        dt_s,
    );
    let _ = v.set_engine_on(true, true, false);
    if wp.on_ground {
        let _ = crate::natives::set_vehicle_handbrake(g, v, false);
        let fwd_spd = sqrt_f32(cmd.x * cmd.x + cmd.y * cmd.y);
        let _ = crate::natives::set_vehicle_forward_speed(g, v, fwd_spd);
    }
    let _ = v.set_velocity(cmd);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_recorder_profiles_advance_undo_and_roundtrip_separately() {
        for (prof, expected_count, expected_file) in [
            (RecorderProfile::SkyfallJet, 6u8, SKYFALL_FLIGHT_PATH_FILE),
            (RecorderProfile::PrisonBreakChopper, 6u8, PRISON_BREAK_FLIGHT_PATH_FILE),
            (RecorderProfile::SkyfallSoldierSortie, 5u8, SKYFALL_SOLDIER_PATH_FILE),
        ] {
            assert_eq!(prof.phase_count(), expected_count);
            assert_eq!(prof.file_name(), expected_file);

            let mut rec = FlightRecorder::default();
            assert!(rec.set_profile(prof));
            rec.start(10_000);
            // Cannot change profile mid-recording
            assert!(!rec.set_profile(prof.cycle_next()));

            for i in 0..expected_count {
                let t = 10_000 + (i as u64) * 1000;
                assert!(rec.push_sample(
                    t,
                    [i as f32 * 50.0, 0.0, 10.0 + i as f32 * 5.0],
                    [20.0, 0.0, 0.0],
                    [0.0, 0.0, 1.5],
                    20.0,
                    i == 0
                ));
                let kf = rec
                    .mark_next_keyframe(t, [i as f32 * 50.0, 0.0, 10.0], [0.0, 0.0, 1.5], 20.0)
                    .unwrap();
                assert_eq!(kf.phase_id, i);
                assert_eq!(kf.phase_name, prof.phase_name(i).unwrap());
            }
            // Undo last keyframe and re-mark cleanly
            let undone = rec.undo_last_keyframe().unwrap();
            assert_eq!(undone.phase_id, expected_count - 1);
            assert_eq!(rec.next_phase, expected_count - 1);
            let t_last = 10_000 + (expected_count as u64) * 1000;
            rec.push_sample(t_last, [500.0, 0.0, 12.0], [15.0, 0.0, 0.0], [0.0, 0.0, 1.5], 15.0, false);
            rec.mark_next_keyframe(t_last, [500.0, 0.0, 12.0], [0.0, 0.0, 1.5], 15.0).unwrap();
            assert_eq!(rec.next_phase, expected_count);

            let saved = rec.stop_and_take();
            let txt = saved.serialize();
            let dec = FlightRecording::deserialize(&txt).expect("roundtrip");
            assert_eq!(dec.profile, prof);
            assert_eq!(dec.keyframes.len(), expected_count as usize);
            assert_eq!(dec.samples.len(), saved.samples.len());
        }
    }

    #[test]
    fn prison_break_outbound_and_return_segment_split() {
        let mut rec = FlightRecorder::default();
        rec.set_profile(RecorderProfile::PrisonBreakChopper);
        rec.start(0);
        for i in 0..6u8 {
            let t = (i as u64) * 5_000;
            rec.push_sample(t, [i as f32 * 100.0, 0.0, 20.0], [25.0, 0.0, 0.0], [0.0, 0.0, 0.5], 25.0, i == 0 || i == 3 || i == 5);
            rec.mark_next_keyframe(t, [i as f32 * 100.0, 0.0, 20.0], [0.0, 0.0, 0.5], 25.0).unwrap();
        }
        rec.push_sample(30_000, [600.0, 0.0, 6.3], [0.0, 0.0, 0.0], [0.0, 0.0, 3.1], 0.0, true);
        let data = rec.stop_and_take();
        assert!(data.prison_pad_pose().is_some());
        let (out_s, out_e) = data.prison_outbound_range().unwrap();
        let (ret_s, ret_e) = data.prison_return_range().unwrap();
        // Outbound stops at prison_lz_touchdown (idx 3), return resumes at escape_liftoff (idx 4)!
        assert_eq!(out_s, 1);
        assert_eq!(out_e, 3);
        assert_eq!(ret_s, 4);
        assert_eq!(ret_e, 6);
    }

    #[test]
    fn catmull_rom_spline_and_wide_circle_loop_wrap_smoothly() {
        let samples = vec![
            FlightSample { t_ms: 0, pos: [0.0, 0.0, 420.0], vel: [40.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], speed: 40.0, on_ground: false, phase_id: 5 },
            FlightSample { t_ms: 1000, pos: [40.0, 10.0, 420.0], vel: [38.0, 12.0, 0.0], rot: [0.0, 0.2, 0.3], speed: 40.0, on_ground: false, phase_id: 5 },
            FlightSample { t_ms: 2000, pos: [70.0, 40.0, 420.0], vel: [20.0, 35.0, 0.0], rot: [0.0, 0.2, 0.8], speed: 40.0, on_ground: false, phase_id: 5 },
            FlightSample { t_ms: 3000, pos: [80.0, 80.0, 420.0], vel: [0.0, 40.0, 0.0], rot: [0.0, 0.2, 1.5], speed: 40.0, on_ground: false, phase_id: 5 },
        ];
        let p_mid = sample_segment_spline(&samples, 0, 3, 1500.0, false).unwrap();
        assert!(!p_mid.finished);
        assert!(p_mid.pos.x > 40.0 && p_mid.pos.x < 70.0);
        let p_end = sample_segment_spline(&samples, 0, 3, 4000.0, false).unwrap();
        assert!(p_end.finished);
        let p_wrap = sample_segment_spline(&samples, 0, 3, 4500.0, true).unwrap();
        assert!(!p_wrap.finished);
        assert!((p_wrap.pos.x - p_mid.pos.x).abs() < 2.5);
    }

    #[test]
    fn atc_go_around_and_taxi_yield_corridor_guards() {
        let jet = Vec3::new(0.0, 0.0, 20.0);
        let vcia = Vec3::new(0.0, 260.0, 12.0);
        assert!(!should_trigger_go_around(jet, 0.0, vcia, &[Vec3::new(90.0, 120.0, 12.0)]));
        assert!(should_trigger_go_around(jet, 0.0, vcia, &[Vec3::new(6.0, 140.0, 12.0)]));
        assert!(should_yield_taxi(jet, 0.0, &[Vec3::new(2.0, 14.0, 20.0)]));
        assert!(!should_yield_taxi(jet, 0.0, &[Vec3::new(2.0, 35.0, 20.0)]));
        let (s1, rot1) = default_takeoff_roll_speed(0.0, 0.016);
        assert!(s1 < 1.0 && !rot1);
        let (s2, rot2) = default_takeoff_roll_speed(43.0, 0.016);
        assert!(s2 > 43.0 && rot2);
    }

    #[test]
    fn v1_beta16_instant_banner_has_zero_per_second_churn_and_snappy_rapid_keyframes() {
        let mut rec = FlightRecorder::default();
        rec.set_profile(RecorderProfile::SkyfallJet);
        rec.start(10_000);

        // Steady-state banner text MUST stay identical across consecutive seconds (ZERO per-second spam!).
        let t1 = rec.instant_banner_text(12_000);
        let t2 = rec.instant_banner_text(13_000);
        let t3 = rec.instant_banner_text(25_000);
        assert_eq!(t1, t2);
        assert_eq!(t2, t3);
        assert!(t1.contains("KF 0/6"));
        assert!(t1.contains("initial_position"));

        // Rapid 5x PageUp presses within 2 seconds: every single press immediately updates banner!
        for i in 0..5u64 {
            let ts = 15_000 + i * 350;
            let kf = rec.mark_next_keyframe(ts, [0.0; 3], [0.0; 3], 0.0).unwrap();
            rec.set_flash(format!("MARKED #{}: {}", i + 1, kf.phase_name), ts, 1_600);
            let txt = rec.instant_banner_text(ts);
            assert!(txt.contains(&format!("MARKED #{}: {}", i + 1, kf.phase_name)));
            assert!(txt.contains(&format!("KF {}/6", i + 1)));
        }

        // After flash expires, banner settles cleanly back to steady status without ticking seconds.
        let settled = rec.instant_banner_text(20_000);
        assert!(settled.starts_with("REC [SKYFALL JET]"));
        assert!(settled.contains("KF 5/6"));
        assert!(settled.contains("wide_circle_path"));

        // Undo immediately flashes UNDONE and steps back to KF 4/6!
        let undone = rec.undo_last_keyframe().unwrap();
        rec.set_flash(format!("UNDONE: {}", undone.phase_name), 21_000, 1_500);
        let u_txt = rec.instant_banner_text(21_000);
        assert!(u_txt.contains("UNDONE: takeoff_start_vcia"));
        assert!(u_txt.contains("KF 4/6"));
    }

    #[test]
    fn v1_beta19_zero_stutter_torques_and_landing_gear_retract_deploy() {
        // Landing gear deploys on ground, low AGL, and LandingSequence/Taxiing; retracts airborne!
        assert_eq!(desired_landing_gear_state(2.0, true, FlightPhase::TakeoffStart.id()), 2);
        assert_eq!(desired_landing_gear_state(10.0, false, FlightPhase::TakeoffStart.id()), 2);
        assert_eq!(desired_landing_gear_state(45.0, false, FlightPhase::TakeoffStart.id()), 1);
        assert_eq!(desired_landing_gear_state(120.0, false, FlightPhase::LandingSequence.id()), 2);
        assert_eq!(desired_landing_gear_state(1.5, true, FlightPhase::Taxiing.id()), 2);
        assert_eq!(desired_landing_gear_state(400.0, false, FlightPhase::WideCirclePath.id()), 1);

        // Physics torque steering produces smooth bounded forces without set_heading/set_position!
        let (yaw_l, pitch_v, roll_w) = compute_smooth_flight_torques(0.0, 0.5, 0.0, 0.15, 0.0, -0.25, false);
        assert!(yaw_l < 0.0 && yaw_l.abs() <= 26.0);
        assert!(pitch_v > 0.0 && pitch_v.abs() <= 18.0);
        assert!(roll_w < 0.0 && roll_w.abs() <= 18.0);
    }
}
