//! v1.0.0-beta.13: **Skyfall Part 2 Flight Telemetry Recorder, Sequential Keyframes,
//! Catmull-Rom Spline Playback & Live ATC Go-Around / Taxi-Yield AI**.
//!
//! - Records player-flown aircraft telemetry at 20 Hz (`50 ms`, up to 12,000 samples = 10 min).
//! - Auto-advancing 6-phase keyframe workflow:
//!   1. `initial_position` (Wild Hog runway centerline spawn)
//!   2. `takeoff_start` (Wild Hog takeoff roll start)
//!   3. `landing_sequence` (VCIA final approach start)
//!   4. `taxiing` (VCIA touchdown rollout / taxi to VIP ramp)
//!   5. `takeoff_start_vcia` (VCIA departure roll start)
//!   6. `wide_circle_path` (Finale holding circle — loops seamlessly!)
//! - Exports & auto-loads `skyfall_flight_path.txt` in the mod directory.
//! - Pure Catmull-Rom spline evaluation + ATC corridor blocker / go-around / taxi-yield helpers
//!   (all host unit-tested!).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::Vec3;

use crate::heist::sin_cos;
use crate::sqrt_f32;

pub(crate) const SKYFALL_FLIGHT_PATH_FILE: &str = "skyfall_flight_path.txt";
pub(crate) const RECORDER_SAMPLE_INTERVAL_MS: u64 = 50; // 20 Hz
pub(crate) const RECORDER_MAX_SAMPLES: usize = 12_000; // 10 minutes at 20 Hz

/// Exact 6 sequential keyframe phases for Operation Skyfall Part 2.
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
    pub(crate) const ALL: [FlightPhase; 6] = [
        Self::InitialPosition,
        Self::TakeoffStart,
        Self::LandingSequence,
        Self::Taxiing,
        Self::TakeoffStartVcia,
        Self::WideCirclePath,
    ];

    pub(crate) fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    pub(crate) fn id(self) -> u8 {
        self as u8
    }

    pub(crate) fn key_name(self) -> &'static str {
        match self {
            Self::InitialPosition => "initial_position",
            Self::TakeoffStart => "takeoff_start",
            Self::LandingSequence => "landing_sequence",
            Self::Taxiing => "taxiing",
            Self::TakeoffStartVcia => "takeoff_start_vcia",
            Self::WideCirclePath => "wide_circle_path",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::InitialPosition => "Initial Position (Wild Hog Runway)",
            Self::TakeoffStart => "Takeoff Start (Wild Hog)",
            Self::LandingSequence => "Landing Sequence (VCIA Approach)",
            Self::Taxiing => "Taxiing (VCIA Ramp)",
            Self::TakeoffStartVcia => "Takeoff Start VCIA",
            Self::WideCirclePath => "Wide Circle Path (Finale Loop)",
        }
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlightKeyframe {
    pub(crate) phase: FlightPhase,
    pub(crate) sample_idx: usize,
    pub(crate) t_ms: u32,
    pub(crate) pos: [f32; 3],
    /// `[pitch, roll, heading]` in radians.
    pub(crate) rot: [f32; 3],
    pub(crate) speed: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FlightRecording {
    pub(crate) keyframes: Vec<FlightKeyframe>,
    pub(crate) samples: Vec<FlightSample>,
}

impl FlightRecording {
    pub(crate) fn keyframe(&self, phase: FlightPhase) -> Option<&FlightKeyframe> {
        self.keyframes.iter().find(|k| k.phase == phase)
    }

    /// Initial spawn pose `(pos, heading_rad)` if `initial_position` was marked.
    pub(crate) fn initial_spawn_pose(&self) -> Option<(Vec3, f32)> {
        let kf = self.keyframe(FlightPhase::InitialPosition)?;
        Some((Vec3::new(kf.pos[0], kf.pos[1], kf.pos[2]), kf.rot[2]))
    }

    /// Sample index range `(start, end_inclusive)` for Leg 1 (`TakeoffStart` -> end of `Taxiing` / start of `TakeoffStartVcia`).
    pub(crate) fn leg1_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self
            .keyframe(FlightPhase::TakeoffStart)
            .or_else(|| self.keyframe(FlightPhase::InitialPosition))
            .map_or(0, |k| k.sample_idx)
            .min(self.samples.len() - 1);
        let end = self
            .keyframe(FlightPhase::TakeoffStartVcia)
            .map_or(self.samples.len() - 1, |k| k.sample_idx.saturating_sub(1))
            .max(start);
        if end > start {
            Some((start, end))
        } else {
            None
        }
    }

    /// Sample index range `(start, end_inclusive)` for Leg 2 (`TakeoffStartVcia` -> `WideCirclePath`).
    pub(crate) fn leg2_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self.keyframe(FlightPhase::TakeoffStartVcia)?.sample_idx.min(self.samples.len() - 1);
        let end = self
            .keyframe(FlightPhase::WideCirclePath)
            .map_or(self.samples.len() - 1, |k| k.sample_idx)
            .max(start);
        if end > start {
            Some((start, end))
        } else {
            None
        }
    }

    /// Sample index range `(start, end_inclusive)` for the endless `WideCirclePath` finale loop.
    pub(crate) fn wide_circle_range(&self) -> Option<(usize, usize)> {
        if self.samples.len() < 2 {
            return None;
        }
        let start = self.keyframe(FlightPhase::WideCirclePath)?.sample_idx.min(self.samples.len() - 1);
        let end = self.samples.len() - 1;
        if end > start {
            Some((start, end))
        } else {
            None
        }
    }

    /// Compact human-readable serialization for `skyfall_flight_path.txt`.
    pub(crate) fn serialize(&self) -> String {
        let mut out = String::from("# Crime Syndicate — Skyfall Part 2 Flight Path v1\n");
        out.push_str(&format!(
            "# Keyframes: {} | Samples: {} (20 Hz)\n",
            self.keyframes.len(),
            self.samples.len()
        ));
        for kf in &self.keyframes {
            out.push_str(&format!(
                "KF|{}|{}|{}|{}|{:.2}|{:.2}|{:.2}|{:.4}|{:.4}|{:.4}|{:.2}\n",
                kf.phase.id(),
                kf.phase.key_name(),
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

    /// Deserializes `skyfall_flight_path.txt`. Returns `None` if no valid keyframes or samples exist.
    pub(crate) fn deserialize(text: &str) -> Option<Self> {
        let mut rec = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let p: Vec<&str> = line.split('|').collect();
            match p.first().copied() {
                Some("KF") if p.len() >= 12 => {
                    let Some(phase) = p[1].parse::<u8>().ok().and_then(FlightPhase::from_u8) else {
                        continue;
                    };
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
                        phase,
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

/// Live in-game 6-phase sequential flight telemetry recorder state machine.
#[derive(Clone, Debug, Default)]
pub(crate) struct FlightRecorder {
    pub(crate) active: bool,
    pub(crate) started_ms: u64,
    pub(crate) last_sample_ms: u64,
    pub(crate) last_hud_ms: u64,
    /// `0..=5` = next phase to mark on `PageUp`; `6` = all 6 marked (still recording loop!).
    pub(crate) next_phase: u8,
    pub(crate) recording: FlightRecording,
}

impl FlightRecorder {
    pub(crate) fn start(&mut self, now_ms: u64) {
        self.active = true;
        self.started_ms = now_ms;
        self.last_sample_ms = 0;
        self.last_hud_ms = 0;
        self.next_phase = 0;
        self.recording = FlightRecording::default();
    }

    pub(crate) fn current_phase_id(&self) -> u8 {
        self.next_phase.saturating_sub(1).min(5)
    }

    pub(crate) fn next_phase_label(&self) -> &'static str {
        FlightPhase::from_u8(self.next_phase).map_or("ALL 6 MARKED (fly loop -> Ins to Save)", |p| p.key_name())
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

    /// Marks the next sequential keyframe (`0..=5`) and auto-advances `next_phase`.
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
        let phase = FlightPhase::from_u8(self.next_phase)?;
        let t_ms = now_ms.saturating_sub(self.started_ms).min(u32::MAX as u64) as u32;
        let sample_idx = self.recording.samples.len().saturating_sub(1);
        let kf = FlightKeyframe {
            phase,
            sample_idx,
            t_ms,
            pos,
            rot,
            speed,
        };
        self.recording.keyframes.push(kf);
        self.next_phase = (self.next_phase + 1).min(6);
        Some(kf)
    }

    /// Undoes the most recent keyframe, steps back `next_phase` by 1, and trims trailing samples
    /// recorded after the undone keyframe so mistakes can be re-flown cleanly!
    pub(crate) fn undo_last_keyframe(&mut self) -> Option<FlightKeyframe> {
        if !self.active {
            return None;
        }
        let popped = self.recording.keyframes.pop()?;
        self.next_phase = popped.phase.id();
        // Keep samples up through the sample where the undone keyframe was placed.
        let keep = (popped.sample_idx + 1).min(self.recording.samples.len());
        self.recording.samples.truncate(keep);
        Some(popped)
    }

    pub(crate) fn stop_and_take(&mut self) -> FlightRecording {
        self.active = false;
        self.next_phase = 0;
        core::mem::take(&mut self.recording)
    }

    pub(crate) fn hud_line(&self, now_ms: u64) -> String {
        let secs = now_ms.saturating_sub(self.started_ms) / 1000;
        let mins = secs / 60;
        let rem = secs % 60;
        let marked = self.recording.keyframes.len();
        let pts = self.recording.samples.len();
        format!(
            "FLIGHT REC {:02}:{:02} ({pts} pts) | KF {marked}/6 | Next [PgUp]: {} | Undo [PgDn] | Save [Ins]",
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
/// `local_t_ms` (relative to `samples[start_idx].t_ms`). When `loop_wrap == true`, wraps
/// seamlessly around `WideCirclePath` forever!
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

    // Binary search for bracketing segment `[i, i + 1]` where `slice[i].t_ms <= query_t`.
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

/// Returns `true` if `target` lies inside the forward corridor ahead of `(origin, heading)`
/// within `0 < forward <= max_ahead_m`, `|lateral| <= half_width_m`, and `|dz| <= max_dz_m`.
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
    // GTA/RAGE forward = (-sin h, cos h), right = (cos h, sin h)
    let fwd = dx * (-s) + dy * c;
    let lat = (dx * c + dy * s).abs();
    fwd > 2.0 && fwd <= max_ahead_m && lat <= half_width_m
}

/// Evaluates whether the pilot should initiate an **ATC Go-Around** on VCIA final approach
/// (`< 350 m` from touchdown, any non-self aircraft/vehicle inside the 220 m × ±24 m runway corridor).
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

/// Evaluates whether the pilot should smoothly yield/brake while **taxiing** (`< 22 m` forward cone).
pub(crate) fn should_yield_taxi(jet_pos: Vec3, jet_hdg: f32, obstacles: &[Vec3]) -> bool {
    obstacles
        .iter()
        .any(|&ob| is_in_forward_corridor(jet_pos, jet_hdg, ob, 22.0, 9.0, 5.0))
}

/// Smooth runway takeoff roll velocity calculator for the default (non-recorded) flight mode:
/// accelerates smoothly from `0 m/s` along `runway_hdg` to `54 m/s`, rotating & climbing ONLY
/// once `speed >= 42 m/s` (eliminating instant teleport-into-air!).
pub(crate) fn default_takeoff_roll_speed(cur_speed: f32, dt_s: f32) -> (f32, bool) {
    let accel_mps2 = 9.5; // realistic private jet takeoff acceleration (~5.5 s to 52 m/s)
    let next_speed = (cur_speed + accel_mps2 * dt_s).min(56.0);
    let can_rotate = next_speed >= 42.0;
    (next_speed, can_rotate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequential_six_phase_keyframe_recorder_auto_advances_and_undoes() {
        let mut rec = FlightRecorder::default();
        rec.start(10_000);
        assert!(rec.active);
        assert_eq!(rec.next_phase, 0);
        assert_eq!(rec.next_phase_label(), "initial_position");

        // Push samples at 20 Hz and mark first 3 phases.
        assert!(rec.push_sample(10_000, [0.0, 0.0, 6.3], [0.0; 3], [0.0, 0.0, 2.43], 0.0, true));
        // Too soon (20 ms < 50 ms) -> skipped
        assert!(!rec.push_sample(10_020, [1.0, 0.0, 6.3], [0.0; 3], [0.0, 0.0, 2.43], 0.0, true));
        let k0 = rec.mark_next_keyframe(10_030, [0.0, 0.0, 6.3], [0.0, 0.0, 2.43], 0.0).unwrap();
        assert_eq!(k0.phase, FlightPhase::InitialPosition);
        assert_eq!(rec.next_phase, 1);

        assert!(rec.push_sample(10_060, [5.0, 0.0, 6.3], [10.0, 0.0, 0.0], [0.0, 0.0, 2.43], 10.0, true));
        let k1 = rec.mark_next_keyframe(10_060, [5.0, 0.0, 6.3], [0.0, 0.0, 2.43], 10.0).unwrap();
        assert_eq!(k1.phase, FlightPhase::TakeoffStart);
        assert_eq!(rec.next_phase, 2);

        // Extra samples after k1, then mark k2, then Undo k2!
        assert!(rec.push_sample(10_120, [20.0, 0.0, 40.0], [45.0, 0.0, 8.0], [0.1, 0.0, 2.43], 45.7, false));
        let k2 = rec.mark_next_keyframe(10_120, [20.0, 0.0, 40.0], [0.1, 0.0, 2.43], 45.7).unwrap();
        assert_eq!(k2.phase, FlightPhase::LandingSequence);
        assert!(rec.push_sample(10_180, [30.0, 0.0, 35.0], [40.0, 0.0, -3.0], [-0.05, 0.0, 2.43], 40.1, false));
        assert_eq!(rec.recording.samples.len(), 4);

        // Undo rewinds next_phase to LandingSequence (2) and trims trailing sample after k2!
        let undone = rec.undo_last_keyframe().unwrap();
        assert_eq!(undone.phase, FlightPhase::LandingSequence);
        assert_eq!(rec.next_phase, 2);
        assert_eq!(rec.recording.keyframes.len(), 2);
        assert_eq!(rec.recording.samples.len(), 3);

        // Finish all remaining phases 2..=5
        for expected in [
            FlightPhase::LandingSequence,
            FlightPhase::Taxiing,
            FlightPhase::TakeoffStartVcia,
            FlightPhase::WideCirclePath,
        ] {
            let t = 10_250 + (expected.id() as u64) * 100;
            rec.push_sample(t, [expected.id() as f32 * 100.0, 0.0, 12.0], [30.0, 0.0, 0.0], [0.0, 0.0, 1.5], 30.0, false);
            let k = rec.mark_next_keyframe(t, [expected.id() as f32 * 100.0, 0.0, 12.0], [0.0, 0.0, 1.5], 30.0).unwrap();
            assert_eq!(k.phase, expected);
        }
        assert_eq!(rec.next_phase, 6);
        assert!(rec.mark_next_keyframe(12_000, [0.0; 3], [0.0; 3], 0.0).is_none());

        // Roundtrip serialize/deserialize
        let data = rec.stop_and_take();
        let txt = data.serialize();
        let dec = FlightRecording::deserialize(&txt).expect("valid flight path");
        assert_eq!(dec.keyframes.len(), 6);
        assert_eq!(dec.samples.len(), data.samples.len());
        assert!(dec.initial_spawn_pose().is_some());
    }

    #[test]
    fn catmull_rom_spline_and_wide_circle_loop_wrap_smoothly() {
        let samples = vec![
            FlightSample { t_ms: 0, pos: [0.0, 0.0, 420.0], vel: [40.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], speed: 40.0, on_ground: false, phase_id: 5 },
            FlightSample { t_ms: 1000, pos: [40.0, 10.0, 420.0], vel: [38.0, 12.0, 0.0], rot: [0.0, 0.2, 0.3], speed: 40.0, on_ground: false, phase_id: 5 },
            FlightSample { t_ms: 2000, pos: [70.0, 40.0, 420.0], vel: [20.0, 35.0, 0.0], rot: [0.0, 0.2, 0.8], speed: 40.0, on_ground: false, phase_id: 5 },
            FlightSample { t_ms: 3000, pos: [80.0, 80.0, 420.0], vel: [0.0, 40.0, 0.0], rot: [0.0, 0.2, 1.5], speed: 40.0, on_ground: false, phase_id: 5 },
        ];
        // Midpoint interpolation
        let p_mid = sample_segment_spline(&samples, 0, 3, 1500.0, false).unwrap();
        assert!(!p_mid.finished);
        assert!(p_mid.pos.x > 40.0 && p_mid.pos.x < 70.0);
        assert!(p_mid.pos.y > 10.0 && p_mid.pos.y < 40.0);
        // Non-looping finishes at end
        let p_end = sample_segment_spline(&samples, 0, 3, 4000.0, false).unwrap();
        assert!(p_end.finished);
        // Looping wraps seamlessly past 3000 ms (4500 ms == 1500 ms!)
        let p_wrap = sample_segment_spline(&samples, 0, 3, 4500.0, true).unwrap();
        assert!(!p_wrap.finished);
        assert!((p_wrap.pos.x - p_mid.pos.x).abs() < 2.5);
    }

    #[test]
    fn atc_go_around_and_taxi_yield_corridor_guards() {
        // Heading = 0.0 -> forward is +Y (0, 1), right is +X (1, 0).
        let jet = Vec3::new(0.0, 0.0, 20.0);
        let vcia = Vec3::new(0.0, 260.0, 12.0);
        // Clear runway -> no go-around
        let far_side = [Vec3::new(90.0, 120.0, 12.0)];
        assert!(!should_trigger_go_around(jet, 0.0, vcia, &far_side));
        // Blocker right on runway centerline 140 m ahead -> triggers Go-Around!
        let blocker = [Vec3::new(6.0, 140.0, 12.0)];
        assert!(should_trigger_go_around(jet, 0.0, vcia, &blocker));

        // Taxiing yield: vehicle 14 m directly ahead triggers yield; 35 m ahead does not.
        assert!(should_yield_taxi(jet, 0.0, &[Vec3::new(2.0, 14.0, 20.0)]));
        assert!(!should_yield_taxi(jet, 0.0, &[Vec3::new(2.0, 35.0, 20.0)]));
        assert!(!should_yield_taxi(jet, 0.0, &[Vec3::new(20.0, 14.0, 20.0)]));

        // Default takeoff roll accelerates smoothly and only rotates once >= 42 m/s!
        let (s1, rot1) = default_takeoff_roll_speed(0.0, 0.016);
        assert!(s1 < 1.0 && !rot1);
        let (s2, rot2) = default_takeoff_roll_speed(43.0, 0.016);
        assert!(s2 > 43.0 && rot2);
    }
}
