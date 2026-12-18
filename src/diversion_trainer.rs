//! v1.0.0-beta.15: **Diversion Combat Sandbox & Telemetry Trainer** (`diversion_ai_profile.txt`).
//!
//! Spawns the player directly into the pilot/driver seat of a Syndicate Diversion vehicle
//! (`Chopper`, `Car`, `Boat`, or `Jet`) with armed crew gunners + moving police targets so
//! playtesters can fly/drive real combat maneuvers, record telemetry, and distill tuned per-vehicle
//! AI parameters (`preferred_standoff_m`, `preferred_alt_offset_m`, `preferred_speed_mps`,
//! `orbit_side_bias`, `orbit_radius_m`, `evade_break_rate`) that automatically load into Crime
//! Syndicate's real Diversion AI!

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::{Blip, BlipType, Game, Model, Relationship, RelationshipGroup, Result, ScriptHandle, Seat, Vec3, Weapon};
use viper_rt::hash::joaat;

use crate::diversion::{
    self, DIVERSION_BOAT_MODELS, DIVERSION_CAR_MODELS, DIVERSION_NORMAL_HELI_MODELS,
    WEAPON_CARBINE_HASH,
};
use crate::flight_path::angle_diff;
use crate::heist::{sin_cos, LAZER_MODELS};
use crate::{cs_notify, empire, gang_model_hash, natives, sqrt_f32, ModState};

pub(crate) const DIVERSION_AI_PROFILE_FILE: &str = "diversion_ai_profile.txt";
/// v1.0.0-beta.18: Default wanted level applied during Chopper/Car/Boat Diversion Combat Sandbox.
pub(crate) const SANDBOX_WANTED_LEVEL: u32 = 3;
/// v1.0.0-beta.21: Jet Diversion Combat Sandbox uses a 4-star wanted level so native police
/// helicopters & military interceptors engage naturally!
pub(crate) const SANDBOX_JET_WANTED_LEVEL: u32 = 4;
/// GTA V / VI RAGE full-auto firing pattern (`FIRING_PATTERN_FULL_AUTO`).
const FIRING_PATTERN_FULL_AUTO: u32 = 0xC6EE_6B4C;
/// Vehicle door lock state `1` = unlocked (MUST be used while seating pilots!).
pub(crate) const DOOR_LOCK_UNLOCKED: i32 = 1;
/// Vehicle door lock state `4` = `VEHICLELOCK_LOCKED_PLAYER_INSIDE` (applied ONLY AFTER pilot
/// is confirmed seated inside `Seat::Driver` so airborne pilots cannot bail out!).
pub(crate) const DOOR_LOCK_KEEP_INSIDE: i32 = 4;

/// v1.0.0-beta.21: Returns the scenario wanted level (`4★` for Jet, `3★` for Chopper/Car/Boat).
pub(crate) fn sandbox_wanted_level(kind: DiversionKind) -> u32 {
    match kind {
        DiversionKind::Jet => SANDBOX_JET_WANTED_LEVEL,
        DiversionKind::Chopper | DiversionKind::Car | DiversionKind::Boat => SANDBOX_WANTED_LEVEL,
    }
}

/// Target vehicle class for Diversion Combat Sandbox targets & telemetry tracking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetRole {
    Chopper,
    Car,
    Boat,
    Jet,
}

impl TargetRole {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Chopper => "Chopper",
            Self::Car => "Cruiser",
            Self::Boat => "Patrol Boat",
            Self::Jet => "Jet",
        }
    }
}

/// v1.0.0-beta.21: Pure target roster per Diversion Sandbox scenario:
/// `(role, right_offset_m, forward_offset_m, z_offset_m, init_speed_mps)`.
/// - **Jet Diversion**: spawns BOTH real Police Helicopters (`Polmav`, 2x) AND hostile fighter
///   Jets (`Lazer`, 2x) so you record engagements against both!
/// - **Chopper Diversion**: real Police Helicopters (`Polmav`) ONLY.
/// - **Car / Boat Diversion**: real Police Cruisers / Patrol Boats.
pub(crate) fn sandbox_target_roster(kind: DiversionKind) -> &'static [(TargetRole, f32, f32, f32, f32)] {
    match kind {
        DiversionKind::Chopper => &[
            (TargetRole::Chopper, -28.0, 115.0, 4.0, 28.0),
            (TargetRole::Chopper, 30.0, 155.0, -4.0, 28.0),
            (TargetRole::Chopper, 0.0, 200.0, 10.0, 28.0),
        ],
        DiversionKind::Car => &[
            (TargetRole::Car, -5.0, 38.0, 0.0, 20.0),
            (TargetRole::Car, 5.0, 62.0, 0.0, 20.0),
            (TargetRole::Car, -4.0, 88.0, 0.0, 20.0),
        ],
        DiversionKind::Boat => &[
            (TargetRole::Boat, -20.0, 60.0, 0.0, 18.0),
            (TargetRole::Boat, 22.0, 95.0, 0.0, 18.0),
            (TargetRole::Boat, 0.0, 130.0, 0.0, 18.0),
        ],
        DiversionKind::Jet => &[
            (TargetRole::Chopper, -55.0, 190.0, -35.0, 32.0),
            (TargetRole::Chopper, 58.0, 245.0, -25.0, 32.0),
            (TargetRole::Jet, -42.0, 290.0, 12.0, 74.0),
            (TargetRole::Jet, 46.0, 360.0, -10.0, 74.0),
        ],
    }
}

/// v1.0.0-beta.21: Pure door-lock invariant — vehicle doors MUST stay UNLOCKED (`1`) until the
/// pilot is confirmed inside `Seat::Driver`, and ONLY THEN switch to `DOOR_LOCK_KEEP_INSIDE` (`4`)!
pub(crate) fn target_door_lock_for_state(pilot_confirmed_seated: bool) -> i32 {
    if pilot_confirmed_seated {
        DOOR_LOCK_KEEP_INSIDE
    } else {
        DOOR_LOCK_UNLOCKED
    }
}

const POLICE_HELI_MODELS: &[&str] = &["Polmav", "Police Maverick", "Maverick", "Buzzard"];
const POLICE_CAR_MODELS: &[&str] = &["Police", "Police2", "Police3", "Sheriff", "Buffalo", "Dominator GT"];
const POLICE_BOAT_MODELS: &[&str] = &["Predator", "Dinghy", "Speeder", "Jetmax"];
const POLICE_JET_MODELS: &[&str] = &["P-996 LAZER", "Lazer", "Hydra", "Besra"];
const POLICE_PED_NAMES: &[&str] = &["s_m_y_cop_01", "s_m_y_pilot_01", "s_m_y_swat_01"];

const SANDBOX_MARKERS: &[&str] = &["engage_start", "orbit_pass", "evade_break", "disengage"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum DiversionKind {
    Chopper = 0,
    Car = 1,
    Boat = 2,
    Jet = 3,
}

impl DiversionKind {
    pub(crate) fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Chopper),
            1 => Some(Self::Car),
            2 => Some(Self::Boat),
            3 => Some(Self::Jet),
            _ => None,
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Chopper => "chopper",
            Self::Car => "car",
            Self::Boat => "boat",
            Self::Jet => "jet",
        }
    }

    pub(crate) fn from_key(s: &str) -> Option<Self> {
        match s.trim() {
            "chopper" => Some(Self::Chopper),
            "car" => Some(Self::Car),
            "boat" => Some(Self::Boat),
            "jet" => Some(Self::Jet),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Chopper => "Chopper",
            Self::Car => "Car",
            Self::Boat => "Boat",
            Self::Jet => "Jet",
        }
    }
}

/// Distilled combat AI parameters for one diversion vehicle type (persisted in `diversion_ai_profile.txt`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DiversionAiParams {
    pub(crate) preferred_standoff_m: f32,
    pub(crate) preferred_alt_offset_m: f32,
    pub(crate) preferred_speed_mps: f32,
    /// `-1.0` = left broadside orbit, `+1.0` = right broadside orbit, `0.0` = weave.
    pub(crate) orbit_side_bias: f32,
    pub(crate) orbit_radius_m: f32,
    pub(crate) evade_break_rate: f32,
    pub(crate) sample_count: u32,
}

impl DiversionAiParams {
    /// Safely clamps parameters to physically realistic bounds for `kind`.
    pub(crate) fn clamped(self, kind: DiversionKind) -> Self {
        let (min_d, max_d, min_spd, max_spd, min_alt, max_alt) = match kind {
            DiversionKind::Chopper => (22.0, 140.0, 18.0, 62.0, -25.0, 65.0),
            DiversionKind::Car => (12.0, 90.0, 14.0, 52.0, 0.0, 0.0),
            DiversionKind::Boat => (16.0, 110.0, 12.0, 36.0, 0.0, 0.0),
            DiversionKind::Jet => (65.0, 340.0, 55.0, 125.0, -60.0, 160.0),
        };
        let standoff = self.preferred_standoff_m.clamp(min_d, max_d);
        Self {
            preferred_standoff_m: standoff,
            preferred_alt_offset_m: self.preferred_alt_offset_m.clamp(min_alt, max_alt),
            preferred_speed_mps: self.preferred_speed_mps.clamp(min_spd, max_spd),
            orbit_side_bias: self.orbit_side_bias.clamp(-1.0, 1.0),
            orbit_radius_m: self.orbit_radius_m.clamp(min_d, max_d),
            evade_break_rate: self.evade_break_rate.clamp(0.15, 2.4),
            sample_count: self.sample_count,
        }
    }
}

/// Merged per-vehicle-type combat AI profiles (`diversion_ai_profile.txt`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct DiversionAiProfiles {
    pub(crate) chopper: Option<DiversionAiParams>,
    pub(crate) car: Option<DiversionAiParams>,
    pub(crate) boat: Option<DiversionAiParams>,
    pub(crate) jet: Option<DiversionAiParams>,
}

impl DiversionAiProfiles {
    pub(crate) fn get(&self, kind: DiversionKind) -> Option<DiversionAiParams> {
        match kind {
            DiversionKind::Chopper => self.chopper,
            DiversionKind::Car => self.car,
            DiversionKind::Boat => self.boat,
            DiversionKind::Jet => self.jet,
        }
    }

    pub(crate) fn set(&mut self, kind: DiversionKind, params: DiversionAiParams) {
        let p = params.clamped(kind);
        match kind {
            DiversionKind::Chopper => self.chopper = Some(p),
            DiversionKind::Car => self.car = Some(p),
            DiversionKind::Boat => self.boat = Some(p),
            DiversionKind::Jet => self.jet = Some(p),
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.chopper.is_some() as usize
            + self.car.is_some() as usize
            + self.boat.is_some() as usize
            + self.jet.is_some() as usize
    }

    pub(crate) fn serialize(&self) -> String {
        let mut out = String::from("# Crime Syndicate — Diversion Combat AI Profile v1\n");
        out.push_str("# Format: KIND|standoff_m|alt_offset_m|speed_mps|orbit_side_bias|orbit_radius_m|evade_break_rate|samples\n");
        for kind in [
            DiversionKind::Chopper,
            DiversionKind::Car,
            DiversionKind::Boat,
            DiversionKind::Jet,
        ] {
            if let Some(p) = self.get(kind) {
                out.push_str(&format!(
                    "{}|{:.2}|{:.2}|{:.2}|{:.3}|{:.2}|{:.3}|{}\n",
                    kind.key(),
                    p.preferred_standoff_m,
                    p.preferred_alt_offset_m,
                    p.preferred_speed_mps,
                    p.orbit_side_bias,
                    p.orbit_radius_m,
                    p.evade_break_rate,
                    p.sample_count
                ));
            }
        }
        out
    }

    pub(crate) fn deserialize(text: &str) -> Self {
        let mut out = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let p: Vec<&str> = line.split('|').collect();
            if p.len() < 8 {
                continue;
            }
            let Some(kind) = DiversionKind::from_key(p[0]) else { continue };
            let (Ok(st), Ok(alt), Ok(spd), Ok(bias), Ok(rad), Ok(brk), Ok(cnt)) = (
                p[1].parse::<f32>(),
                p[2].parse::<f32>(),
                p[3].parse::<f32>(),
                p[4].parse::<f32>(),
                p[5].parse::<f32>(),
                p[6].parse::<f32>(),
                p[7].parse::<u32>(),
            ) else {
                continue;
            };
            out.set(
                kind,
                DiversionAiParams {
                    preferred_standoff_m: st,
                    preferred_alt_offset_m: alt,
                    preferred_speed_mps: spd,
                    orbit_side_bias: bias,
                    orbit_radius_m: rad,
                    evade_break_rate: brk,
                    sample_count: cnt,
                },
            );
        }
        out
    }
}

/// One 10 Hz telemetry sample captured during a Diversion Combat Sandbox run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CombatSample {
    pub(crate) standoff_m: f32,
    pub(crate) alt_offset_m: f32,
    pub(crate) speed_mps: f32,
    /// Signed lateral broadside side (`-1.0` = target on left, `+1.0` = target on right).
    pub(crate) side_sign: f32,
    /// Absolute yaw turn rate in rad/s.
    pub(crate) yaw_rate_rad_s: f32,
}

fn median_f32(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        0.5 * (vals[mid - 1] + vals[mid])
    }
}

/// Pure distillation of recorded combat samples into tuned `DiversionAiParams`.
pub(crate) fn distill_combat_samples(kind: DiversionKind, samples: &[CombatSample]) -> Option<DiversionAiParams> {
    if samples.is_empty() {
        return None;
    }
    let mut dists: Vec<f32> = samples.iter().map(|s| s.standoff_m).collect();
    let mut alts: Vec<f32> = samples.iter().map(|s| s.alt_offset_m).collect();
    let mut spds: Vec<f32> = samples.iter().map(|s| s.speed_mps).collect();
    let mut yaws: Vec<f32> = samples.iter().map(|s| s.yaw_rate_rad_s.abs()).collect();

    let med_dist = median_f32(&mut dists);
    let med_alt = median_f32(&mut alts);
    let med_spd = median_f32(&mut spds);
    yaws.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let p90_idx = ((yaws.len() * 9) / 10).min(yaws.len() - 1);
    let break_rate = yaws[p90_idx];

    let bias_sum: f32 = samples.iter().map(|s| s.side_sign).sum();
    let orbit_side_bias = (bias_sum / (samples.len() as f32)).clamp(-1.0, 1.0);

    Some(
        DiversionAiParams {
            preferred_standoff_m: med_dist,
            preferred_alt_offset_m: med_alt,
            preferred_speed_mps: med_spd,
            orbit_side_bias,
            orbit_radius_m: med_dist,
            evade_break_rate: break_rate,
            sample_count: samples.len() as u32,
        }
        .clamped(kind),
    )
}

/// v1.0.0-beta.21: Bulletproof 4-stage state machine so Diversion Combat Sandbox ALWAYS:
/// 1. `LoadingModels`: streams player, target (including both Polmav + Lazer in Jet mode), and cop ped models.
/// 2. `SpawningAndSeating`: confirms player in `Seat::Driver`, seats side-gunners, spawns target
///    vehicles with UNLOCKED doors + zero launch drift, and spawns police pilots into `Seat::Driver`.
/// 3. `ConfirmingTargetPilots`: verifies EVERY target pilot is actually seated inside `Seat::Driver`
///    (retrying `put_in_vehicle` while unlocked!) BEFORE applying heading, initial forward speed,
///    landing gear/blades, `DOOR_LOCK_KEEP_INSIDE`, and the scenario wanted level (`4★` Jet / `3★` others).
/// 4. `Active`: ZERO AI/velocity overrides on targets (native wanted level drives them!), active
///    side-door gunners, and 10 Hz combat telemetry recording (tracking both choppers & jets in Jet mode!).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SandboxPhase {
    LoadingModels,
    SpawningAndSeating,
    ConfirmingTargetPilots,
    Active,
}

/// One spawned police target in the Diversion Combat Sandbox.
pub(crate) struct SandboxTarget {
    pub(crate) veh: ScriptHandle,
    pub(crate) pilot: Option<ScriptHandle>,
    pub(crate) blip: Option<Blip>,
    pub(crate) role: TargetRole,
    pub(crate) init_speed_mps: f32,
    /// `true` ONLY after pilot is confirmed inside `Seat::Driver`, initial heading + forward speed
    /// applied ONCE, and `DOOR_LOCK_KEEP_INSIDE` applied!
    pub(crate) launched: bool,
}

/// Pure helper returning the sandbox scenario spawn template `(player_models, target_models,
/// base_pos, heading, player_speed_mps, target_speed_mps, target_offsets)` for each `DiversionKind`.
pub(crate) fn sandbox_scenario_spec(
    kind: DiversionKind,
) -> (
    &'static [&'static str],
    &'static [&'static str],
    Vec3,
    f32,
    f32,
    f32,
    &'static [(f32, f32, f32)],
) {
    match kind {
        DiversionKind::Chopper => (
            DIVERSION_NORMAL_HELI_MODELS,
            POLICE_HELI_MODELS,
            Vec3::new(-1100.0, -1850.0, 125.0),
            0.0,
            28.0,
            25.0,
            &[(-28.0, 115.0, 4.0), (30.0, 155.0, -4.0), (0.0, 200.0, 10.0)],
        ),
        DiversionKind::Car => (
            DIVERSION_CAR_MODELS,
            POLICE_CAR_MODELS,
            Vec3::new(-150.0, -350.0, 12.0),
            0.0,
            20.0,
            19.0,
            &[(-5.0, 38.0, 0.0), (5.0, 62.0, 0.0), (-4.0, 88.0, 0.0)],
        ),
        DiversionKind::Boat => (
            DIVERSION_BOAT_MODELS,
            POLICE_BOAT_MODELS,
            // v1.0.0-beta.24: Verified deep open ocean off Ocean Beach (near YACHT_ANCHOR
            // `(1950, -850)` — previously `(-1050, -2100)` was a city street!).
            Vec3::new(2100.0, -900.0, 0.5),
            0.0,
            18.0,
            16.0,
            &[(-20.0, 60.0, 0.0), (22.0, 95.0, 0.0), (0.0, 130.0, 0.0)],
        ),
        DiversionKind::Jet => (
            LAZER_MODELS,
            POLICE_JET_MODELS,
            Vec3::new(-1100.0, -2200.0, 270.0),
            0.0,
            75.0,
            68.0,
            &[(-38.0, 240.0, 12.0), (42.0, 320.0, -10.0)],
        ),
    }
}

/// Active live Diversion Combat Sandbox session.
pub(crate) struct DiversionSandbox {
    pub(crate) kind: DiversionKind,
    pub(crate) phase: SandboxPhase,
    pub(crate) p_model: Model,
    pub(crate) p_fallback: Model,
    pub(crate) t_model: Model,
    /// Secondary target model (`Polmav` police heli for Jet Diversion mixed chopper+jet sandbox!).
    pub(crate) t_heli_model: Model,
    pub(crate) police_ped_model: Model,
    pub(crate) crew_model: Model,
    pub(crate) base_pos: Vec3,
    pub(crate) player_speed_mps: f32,
    pub(crate) player_veh: Option<ScriptHandle>,
    pub(crate) gunners: Vec<(ScriptHandle, Seat)>,
    pub(crate) targets: Vec<SandboxTarget>,
    pub(crate) target_hdg: f32,
    pub(crate) recording: bool,
    pub(crate) started_ms: u64,
    pub(crate) spawned_ms: u64,
    pub(crate) targets_spawned_ms: u64,
    pub(crate) last_volley_ms: u64,
    pub(crate) last_enemy_order_ms: u64,
    /// Currently locked hostile target handle for side-gunners (prevents task-thrashing!).
    pub(crate) gunner_target: Option<ScriptHandle>,
    pub(crate) wanted_applied: bool,
    pub(crate) last_sample_ms: u64,
    pub(crate) last_hdg: f32,
    /// Counts recorded against helicopters vs jets (for Jet Diversion mixed-target summary!).
    pub(crate) heli_samples: u32,
    pub(crate) jet_samples: u32,
    pub(crate) markers: Vec<(&'static str, usize)>,
    pub(crate) next_marker: usize,
    pub(crate) samples: Vec<CombatSample>,
    /// v1.0.0-beta.16: Instant in-place subtitle banner (ZERO queued feed notification spam!).
    pub(crate) banner_sub: Option<viper::Subtitle>,
    pub(crate) last_banner_text: String,
    pub(crate) flash_msg: Option<(String, u64)>,
}

impl DiversionSandbox {
    pub(crate) fn instant_banner_text(&self, now_ms: u64) -> String {
        if self.phase != SandboxPhase::Active {
            return format!(
                "SANDBOX [{}] Streaming vehicle & targets... hold tight!",
                self.kind.label()
            );
        }
        let next_m = SANDBOX_MARKERS
            .get(self.next_marker)
            .copied()
            .unwrap_or("done");
        if let Some((ref flash, exp)) = self.flash_msg {
            if now_ms < exp {
                return format!(
                    "{flash}  |  Next [PgUp]: {next_m}  |  [PgDn] Undo  |  [Ins] Save"
                );
            }
        }
        let rec_tag = if self.recording { "REC" } else { "PAUSED" };
        let side = self
            .samples
            .last()
            .map_or("--", |s| if s.side_sign >= 0.0 { "RIGHT" } else { "LEFT" });
        let pts_bucket = (self.samples.len() / 50) * 50;
        format!(
            "SANDBOX [{} LIVE]  |  Gunners: {}  |  Targets: {}  |  Side: {side}",
            self.kind.label(),
            self.gunners.len(),
            self.targets.len()
        )
    }

    pub(crate) fn sync_instant_banner(&mut self, g: &Game<'_>, now_ms: u64, force: bool) {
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
}

/// Loads `diversion_ai_profile.txt` into `ModState::diversion_ai` on startup.
pub(crate) fn load_diversion_ai_profiles(g: &Game<'_>, st: &mut ModState) {
    if let Ok(bytes) = g.read_mod_file(DIVERSION_AI_PROFILE_FILE) {
        if let Ok(text) = core::str::from_utf8(&bytes) {
            st.diversion_ai = DiversionAiProfiles::deserialize(text);
        }
    }
}

/// Cleans up every sandbox vehicle, ped, and blip immediately.
pub(crate) fn cleanup_sandbox(g: &Game<'_>, st: &mut ModState) {
    let Some(mut sb) = st.diversion_sandbox.take() else { return };
    if let Some(old) = sb.banner_sub.take() {
        g.remove_subtitle(old);
    }
    for tgt in sb.targets.drain(..) {
        if let Some(b) = tgt.blip {
            let _ = g.remove_blip(b);
        }
        if let Some(p) = tgt.pilot.and_then(|h| g.ped_from_handle(h)) {
            let _ = p.delete();
        }
        if let Some(v) = g.vehicle_from_handle(tgt.veh) {
            let _ = v.delete();
        }
    }
    for (gh, _) in sb.gunners.drain(..) {
        if let Some(p) = g.ped_from_handle(gh) {
            let _ = p.delete();
        }
    }
    if let Some(pv) = sb.player_veh.take().and_then(|h| g.vehicle_from_handle(h)) {
        // Leave player safely outside if dead, or release vehicle cleanly.
        if g.player().ok().is_some_and(|m| !m.is_alive()) {
            let _ = pv.delete();
        }
    }
    // v1.0.0-beta.18: Always clear the sandbox's 3-star wanted level cleanly on exit!
    if sb.wanted_applied {
        if let Ok(me) = g.player() {
            let _ = me.clear_wanted_level();
        }
    }
}

/// Pure helper deciding whether a gunner needs a fresh `fight()` order (ONLY when target changes
/// or dies — NEVER thrashing every tick and cancelling the firing animation!).
pub(crate) fn should_retarget_gunners<T: PartialEq>(
    current_lock: Option<T>,
    nearest_live: Option<T>,
) -> bool {
    nearest_live.is_some() && current_lock != nearest_live
}

pub(crate) fn action_cleanup_sandbox(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let had = {
        let mut st = state.borrow_mut();
        let h = st.diversion_sandbox.is_some();
        cleanup_sandbox(g, &mut st);
        h
    };
    cs_notify(
        g,
        if had {
            "Diversion Combat Sandbox cleaned up!"
        } else {
            "No active Diversion Combat Sandbox to clean up."
        },
    )
}

/// Launches one of the 4 instant Diversion Combat Sandbox scenarios (`Chopper`, `Car`, `Boat`, `Jet`).
/// v1.0.0-beta.17: Uses a bulletproof 3-stage streaming state machine (`LoadingModels` ->
/// `SpawningAndSeating` -> `Active`) so models are guaranteed loaded, the player is confirmed
/// seated in `Seat::Driver` with engines hot & moving police targets spawned, and telemetry
/// NEVER starts silently on foot!
pub(crate) fn action_start_sandbox(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    kind: DiversionKind,
) -> Result<()> {
    {
        let mut st = state.borrow_mut();
        cleanup_sandbox(g, &mut st);
    }
    let me = g.player()?;
    let now = g.now_ms();

    let (player_models, target_models, mut base_pos, mut hdg, p_spd, _t_spd, _) =
        sandbox_scenario_spec(kind);
    if kind == DiversionKind::Car {
        // Snap Car Diversion onto a real wide paved road near the player or Vice City highway!
        let anchor = me.position().unwrap_or(base_pos);
        if let Some((rp, rh)) = natives::road_node_near(g, anchor)
            .or_else(|| natives::road_node_near(g, base_pos))
        {
            base_pos = Vec3::new(rp.x, rp.y, rp.z + 0.6);
            hdg = rh;
        }
    }

    let Some((p_model, p_name)) = diversion::resolve_catalog_model(g, player_models) else {
        let _ = g.subtitle(
            &format!("Sandbox failed: no {} model found in vehicle catalog!", kind.label()),
            3_500,
        );
        return Ok(());
    };
    // Guaranteed fallback model from the same list (last entry) in case primary fails to stream.
    let p_fallback = diversion::resolve_catalog_model(g, &player_models[player_models.len().saturating_sub(2)..])
        .map(|(m, _)| m)
        .unwrap_or(p_model);
    let t_model = diversion::resolve_catalog_model(g, target_models)
        .map(|(m, _)| m)
        .unwrap_or(p_model);
    let t_heli_model = diversion::resolve_catalog_model(g, POLICE_HELI_MODELS)
        .map(|(m, _)| m)
        .unwrap_or(t_model);
    let crew_model = Model::from_hash(gang_model_hash(0xD1AE));
    let police_ped_model = POLICE_PED_NAMES
        .iter()
        .find_map(|&name| viper::native_vehicle::model_hash_from_name(name).map(Model::from_hash))
        .unwrap_or(crew_model);

    let _ = g.request_model(p_model);
    let _ = g.request_model(p_fallback);
    let _ = g.request_model(t_model);
    let _ = g.request_model(t_heli_model);
    let _ = g.request_model(police_ped_model);
    let _ = g.request_model(crew_model);
    viper::log!(
        "crime-syndicate: diversion sandbox [{}] streaming p_model={} (0x{:08X}), t_model=0x{:08X}, heli=0x{:08X} at ({:.0},{:.0},{:.1})",
        kind.label(),
        p_name,
        p_model.hash(),
        t_model.hash(),
        t_heli_model.hash(),
        base_pos.x,
        base_pos.y,
        base_pos.z
    );

    // Move player into streaming range of `base_pos` right away so the target area & vehicles stream cleanly!
    if me.position().map_or(true, |mp| mp.distance(base_pos) > 120.0) {
        let _ = me.set_position(Vec3::new(base_pos.x, base_pos.y, base_pos.z + 2.0));
    }

    {
        let mut st = state.borrow_mut();
        let mut sb = DiversionSandbox {
            kind,
            phase: SandboxPhase::LoadingModels,
            p_model,
            p_fallback,
            t_model,
            t_heli_model,
            police_ped_model,
            crew_model,
            base_pos,
            player_speed_mps: p_spd,
            player_veh: None,
            gunners: Vec::new(),
            targets: Vec::new(),
            target_hdg: hdg,
            recording: false, // Armed ONLY once player & all target pilots are confirmed seated!
            started_ms: now,
            spawned_ms: 0,
            targets_spawned_ms: 0,
            last_volley_ms: 0,
            last_enemy_order_ms: 0,
            gunner_target: None,
            wanted_applied: false,
            last_sample_ms: 0,
            last_hdg: hdg,
            heli_samples: 0,
            jet_samples: 0,
            markers: Vec::new(),
            next_marker: 0,
            samples: Vec::new(),
            banner_sub: None,
            last_banner_text: String::new(),
            flash_msg: None,
        };
        sb.sync_instant_banner(g, now, true);
        st.diversion_sandbox = Some(sb);
    }
    Ok(())
}

/// Stops & distills the active Diversion Sandbox recording into `diversion_ai_profile.txt`
/// (merging per-vehicle so recording Boat preserves Chopper/Car/Jet!) and immediately updates live AI!
pub(crate) fn action_sandbox_save_toggle(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let (kind, distilled, total_profiles, text) = {
        let mut st = state.borrow_mut();
        let Some(ref mut sb) = st.diversion_sandbox else {
            drop(st);
            return cs_notify(g, "No active Diversion Combat Sandbox.");
        };
        if !sb.recording {
            let now = g.now_ms();
            sb.recording = true;
            sb.samples.clear();
            sb.markers.clear();
            sb.next_marker = 0;
            let lbl = sb.kind.label();
            sb.flash_msg = Some((format!("REC RESTARTED [{lbl}]"), now + 1_500));
            sb.sync_instant_banner(g, now, true);
            return Ok(());
        }
        sb.recording = false;
        let kind = sb.kind;
        let distilled = distill_combat_samples(kind, &sb.samples);
        if let Some(old) = sb.banner_sub.take() {
            g.remove_subtitle(old);
        }
        sb.last_banner_text.clear();
        if let Some(params) = distilled {
            st.diversion_ai.set(kind, params);
        }
        let total = st.diversion_ai.count();
        let txt = st.diversion_ai.serialize();
        (kind, distilled, total, txt)
    };

    if let Some(p) = distilled {
        let wrote = g.write_mod_file(DIVERSION_AI_PROFILE_FILE, text.as_bytes()).is_ok();
        {
            let mut st = state.borrow_mut();
            st.push_log(format!(
                "[DIVERSION AI] Tuned {} ({} pts): dist={:.0}m alt={:+.0}m spd={:.0}m/s side={:+.2} -> {}",
                kind.label(),
                p.sample_count,
                p.preferred_standoff_m,
                p.preferred_alt_offset_m,
                p.preferred_speed_mps,
                p.orbit_side_bias,
                DIVERSION_AI_PROFILE_FILE
            ));
        }
        let _ = g.subtitle(
            &format!(
                "SAVED {} AI ({} pts: {:.0}m, {:+.0}m alt, {:.0}m/s, {}/4 saved -> {})!",
                kind.label(),
                p.sample_count,
                p.preferred_standoff_m,
                p.preferred_alt_offset_m,
                p.preferred_speed_mps,
                total_profiles,
                if wrote { DIVERSION_AI_PROFILE_FILE } else { "memory" }
            ),
            4_000,
        );
        Ok(())
    } else {
        let _ = g.subtitle("Not enough combat samples yet — fly/drive near targets first!", 2_600);
        Ok(())
    }
}

pub(crate) fn action_sandbox_mark(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    let Some(ref mut sb) = st.diversion_sandbox else { return Ok(()) };
    let idx = sb.next_marker.min(SANDBOX_MARKERS.len() - 1);
    let name = SANDBOX_MARKERS[idx];
    sb.markers.push((name, sb.samples.len()));
    sb.next_marker = (sb.next_marker + 1).min(SANDBOX_MARKERS.len());
    sb.flash_msg = Some((format!("MARKED: {name}"), now + 1_500));
    sb.sync_instant_banner(g, now, true);
    Ok(())
}

pub(crate) fn action_sandbox_undo(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    let Some(ref mut sb) = st.diversion_sandbox else { return Ok(()) };
    if let Some((name, _)) = sb.markers.pop() {
        sb.next_marker = sb.next_marker.saturating_sub(1);
        sb.flash_msg = Some((format!("UNDONE: {name}"), now + 1_400));
    } else {
        sb.flash_msg = Some((String::from("NOTHING TO UNDO"), now + 1_200));
    }
    sb.sync_instant_banner(g, now, true);
    Ok(())
}

/// Every-frame (`g.every(0)`) Diversion Sandbox state machine:
/// - `LoadingModels`: waits for vehicle/ped models to stream into memory (with 2 s fallback).
/// - `SpawningAndSeating`: spawns player's vehicle hot, places & verifies player in `Seat::Driver`,
///   seats 2 aggressive side-gunners, spawns 2-3 moving police targets on the exact same heading,
///   and ONLY THEN transitions to `Active` and arms telemetry recording!
/// - `Active`: keeps police targets moving forward smoothly, keeps side-gunners aggressively
///   engaging targets, samples 10 Hz combat telemetry, and syncs the zero-queue instant banner!
pub(crate) fn tick_sandbox_fast(g: &Game<'_>, st: &mut ModState) {
    let Some(mut sb) = st.diversion_sandbox.take() else { return };
    let Ok(me) = g.player() else {
        st.diversion_sandbox = Some(sb);
        return;
    };
    if !me.is_alive() {
        st.diversion_sandbox = Some(sb);
        cleanup_sandbox(g, st);
        return;
    }
    let now = g.now_ms();
    let (s, c) = sin_cos(sb.target_hdg);
    let fwd = Vec3::new(-s, c, 0.0);
    let right = Vec3::new(c, s, 0.0);

    match sb.phase {
        SandboxPhase::LoadingModels => {
            let _ = g.request_model(sb.p_model);
            let _ = g.request_model(sb.p_fallback);
            let _ = g.request_model(sb.t_model);
            let _ = g.request_model(sb.t_heli_model);
            let _ = g.request_model(sb.police_ped_model);
            let _ = g.request_model(sb.crew_model);

            // Keep player anchored near `base_pos` while streaming so world & vehicles load cleanly.
            if me.position().map_or(true, |mp| mp.distance(sb.base_pos) > 80.0) {
                let _ = me.set_position(Vec3::new(sb.base_pos.x, sb.base_pos.y, sb.base_pos.z + 2.0));
            }
            if sb.kind == DiversionKind::Chopper || sb.kind == DiversionKind::Jet {
                let _ = me.set_velocity(Vec3::ZERO);
            }

            let elapsed = now.saturating_sub(sb.started_ms);
            let primary_loaded = g.is_model_loaded(sb.p_model).unwrap_or(false);
            let fallback_loaded = elapsed >= 1_800 && g.is_model_loaded(sb.p_fallback).unwrap_or(false);
            if !primary_loaded && !fallback_loaded {
                if elapsed >= 5_000 {
                    viper::log!(
                        "crime-syndicate: diversion sandbox [{}] model load timed out (p=0x{:08X}, fb=0x{:08X})",
                        sb.kind.label(),
                        sb.p_model.hash(),
                        sb.p_fallback.hash()
                    );
                    if let Some(old) = sb.banner_sub.take() {
                        g.remove_subtitle(old);
                    }
                    let _ = g.subtitle(
                        &format!("Sandbox failed: {} vehicle model did not stream in time!", sb.kind.label()),
                        3_500,
                    );
                    return;
                }
                sb.sync_instant_banner(g, now, false);
                st.diversion_sandbox = Some(sb);
                return;
            }

            let spawn_m = if primary_loaded { sb.p_model } else { sb.p_fallback };
            // v1.0.0-beta.24: For Car Diversion, re-query `road_node_near` AFTER player arrived at
            // `base_pos` so road collision is loaded, and NEVER add `+15.0` fallback into midair!
            let spawn_pos = if sb.kind == DiversionKind::Car {
                if let Some((rp, rh)) = natives::road_node_near(g, sb.base_pos) {
                    sb.base_pos = Vec3::new(rp.x, rp.y, rp.z + 0.5);
                    sb.target_hdg = rh;
                    sb.base_pos
                } else {
                    let gz = viper_rt::engine::ground_z(Vec3::new(sb.base_pos.x, sb.base_pos.y, sb.base_pos.z + 40.0))
                        .unwrap_or(sb.base_pos.z);
                    Vec3::new(sb.base_pos.x, sb.base_pos.y, gz + 0.5)
                }
            } else if sb.kind == DiversionKind::Boat {
                let wz = g
                    .water_height(Vec3::new(sb.base_pos.x, sb.base_pos.y, 2.0))
                    .ok()
                    .flatten()
                    .unwrap_or(0.0);
                Vec3::new(sb.base_pos.x, sb.base_pos.y, wz + 0.5)
            } else {
                sb.base_pos
            };
            match g.spawn_vehicle(spawn_m, spawn_pos, sb.target_hdg) {
                Ok(pv) => {
                    let _ = pv.set_engine_on(true, true, false);
                    let _ = natives::set_vehicle_doors_locked(g, &pv, DOOR_LOCK_UNLOCKED);
                    if sb.kind == DiversionKind::Car {
                        let _ = natives::on_ground_properly(g, &pv);
                    } else if sb.kind == DiversionKind::Jet {
                        let _ = natives::control_landing_gear(g, &pv, 1);
                    } else if sb.kind == DiversionKind::Chopper {
                        let _ = natives::set_heli_blades_full_speed(g, &pv);
                    }
                    empire::paint(st, &pv);
                    let _ = me.put_in_vehicle(&pv, Seat::Driver);
                    let _ = natives::set_vehicle_forward_speed(g, &pv, sb.player_speed_mps);
                    let _ = pv.set_velocity(Vec3::new(
                        fwd.x * sb.player_speed_mps,
                        fwd.y * sb.player_speed_mps,
                        0.0,
                    ));
                    sb.player_veh = pv.handle().ok();
                    sb.spawned_ms = now;
                    sb.phase = SandboxPhase::SpawningAndSeating;
                    viper::log!(
                        "crime-syndicate: diversion sandbox [{}] spawned player vehicle 0x{:08X}",
                        sb.kind.label(),
                        spawn_m.hash()
                    );
                }
                Err(e) => {
                    viper::log!(
                        "crime-syndicate: diversion sandbox [{}] spawn_vehicle(0x{:08X}) FAILED: {:?}",
                        sb.kind.label(),
                        spawn_m.hash(),
                        e
                    );
                    if let Some(old) = sb.banner_sub.take() {
                        g.remove_subtitle(old);
                    }
                    let _ = g.subtitle(
                        &format!("Sandbox spawn failed for {} (model 0x{:08X})!", sb.kind.label(), spawn_m.hash()),
                        3_500,
                    );
                    return;
                }
            }
            st.diversion_sandbox = Some(sb);
            return;
        }

        SandboxPhase::SpawningAndSeating => {
            let Some(pv) = sb.player_veh.and_then(|h| g.vehicle_from_handle(h)) else {
                st.diversion_sandbox = Some(sb);
                cleanup_sandbox(g, st);
                return;
            };
            let _ = pv.set_engine_on(true, true, false);
            let seated = me
                .vehicle()
                .ok()
                .flatten()
                .is_some_and(|cv| cv.address() == pv.address());
            if !seated {
                let _ = me.put_in_vehicle(&pv, Seat::Driver);
                if now.saturating_sub(sb.spawned_ms) < 1_500 {
                    st.diversion_sandbox = Some(sb);
                    return;
                }
            }

            // Player confirmed in Seat::Driver! Keep `pv` stationary & unlocked while seating
            // BOTH side-door gunners AND enemy pilots so NOBODY spawns outside a moving chopper!
            let pv_pos = pv.position().unwrap_or(sb.base_pos);
            let _ = pv.set_heading(sb.target_hdg);
            let _ = pv.set_velocity(Vec3::ZERO);
            if sb.kind == DiversionKind::Jet {
                let _ = natives::control_landing_gear(g, &pv, 1);
            } else if sb.kind == DiversionKind::Chopper {
                let _ = natives::set_heli_blades_full_speed(g, &pv);
            }

            let cop_grp = RelationshipGroup::from_hash(joaat("COP"));
            let army_grp = RelationshipGroup::from_hash(joaat("ARMY"));
            let sec_grp = RelationshipGroup::from_hash(joaat("SECURITY_GUARD"));
            let syn_grp = RelationshipGroup::from_hash(joaat("SYNDICATE_CREW"));
            let _ = g.set_relationship_both(syn_grp, cop_grp, Relationship::Hate);
            let _ = g.set_relationship_both(syn_grp, army_grp, Relationship::Hate);
            let _ = g.set_relationship_both(syn_grp, sec_grp, Relationship::Hate);
            let _ = g.set_relationship_both(syn_grp, RelationshipGroup::PLAYER, Relationship::Companion);

            // Resolve a REAL GTA VI 1.0.2.1 driveby-compatible firearm from the live weapon catalog!
            let gunner_weapon = crate::heist::find_weapon_by_candidates(
                g,
                &["Carbine Rifle", "Assault Rifle", "Micro SMG", "SMG", "Compact Rifle", "Combat MG"],
            )
            .map(|(w, _)| w)
            .unwrap_or_else(|| Weapon::from_hash(WEAPON_CARBINE_HASH));

            let max_pass = pv.passenger_seats().unwrap_or(0) as usize;
            let gunner_seats: Vec<Seat> = match sb.kind {
                DiversionKind::Jet => Vec::new(),
                DiversionKind::Chopper => diversion::diversion_gunner_seats(max_pass),
                DiversionKind::Car | DiversionKind::Boat => {
                    (0..max_pass.min(3)).map(|i| Seat::Passenger(i as u8)).collect()
                }
            };
            for (i, seat) in gunner_seats.into_iter().enumerate() {
                let gm = Model::from_hash(gang_model_hash(0xD1AE + i as u64));
                let _ = g.request_model(gm);
                let use_m = if g.is_model_loaded(gm).unwrap_or(false) {
                    gm
                } else {
                    sb.crew_model
                };
                if let Ok(gp) = g.spawn_ped(use_m, pv_pos + Vec3::new(1.5, 0.0, 0.5), sb.target_hdg) {
                    empire::make_friendly(g, &gp);
                    natives::stop_calm(g, &gp);
                    natives::configure_vehicle_gunner(g, &gp, 90);
                    if let Some(grp) = natives::group_of(g, &gp) {
                        let g_crew = RelationshipGroup::from_hash(grp);
                        let _ = g.set_relationship_both(g_crew, cop_grp, Relationship::Hate);
                        let _ = g.set_relationship_both(g_crew, army_grp, Relationship::Hate);
                        let _ = g.set_relationship_both(g_crew, sec_grp, Relationship::Hate);
                    }
                    let _ = g.give_weapon(&gp, gunner_weapon, 9999);
                    let _ = gp.select_weapon(gunner_weapon);
                    let _ = natives::force_weapon_in_hand(g, &gp, gunner_weapon.hash() as u32);
                    let _ = gp.put_in_vehicle(&pv, seat);
                    if let Ok(gh) = gp.handle() {
                        sb.gunners.push((gh, seat));
                    }
                }
            }

            let use_t_model = if g.is_model_loaded(sb.t_model).unwrap_or(false) {
                sb.t_model
            } else {
                sb.p_model
            };
            let use_heli_model = if g.is_model_loaded(sb.t_heli_model).unwrap_or(false) {
                sb.t_heli_model
            } else {
                use_t_model
            };
            let use_cop_ped = if g.is_model_loaded(sb.police_ped_model).unwrap_or(false) {
                sb.police_ped_model
            } else {
                sb.crew_model
            };
            let roster = sandbox_target_roster(sb.kind);
            for (idx, &(role, rx, fy, dz, init_spd)) in roster.iter().enumerate() {
                let raw_tp = Vec3::new(
                    pv_pos.x + right.x * rx + fwd.x * fy,
                    pv_pos.y + right.y * rx + fwd.y * fy,
                    pv_pos.z + dz,
                );
                let tp = if role == TargetRole::Car {
                    natives::road_node_near(g, raw_tp)
                        .map(|(rp, _)| Vec3::new(rp.x, rp.y, rp.z + 0.5))
                        .unwrap_or_else(|| {
                            let gz = viper_rt::engine::ground_z(Vec3::new(raw_tp.x, raw_tp.y, raw_tp.z + 40.0))
                                .unwrap_or(pv_pos.z);
                            Vec3::new(raw_tp.x, raw_tp.y, gz + 0.5)
                        })
                } else if role == TargetRole::Boat {
                    let wz = g.water_height(Vec3::new(raw_tp.x, raw_tp.y, 2.0)).ok().flatten().unwrap_or(0.0);
                    Vec3::new(raw_tp.x, raw_tp.y, wz + 0.5)
                } else {
                    raw_tp
                };
                let spawn_tm = if role == TargetRole::Chopper {
                    use_heli_model
                } else {
                    use_t_model
                };
                if let Ok(tv) = g.spawn_vehicle(spawn_tm, tp, sb.target_hdg) {
                    let _ = tv.set_engine_on(true, true, false);
                    let _ = natives::set_vehicle_doors_locked(g, &tv, DOOR_LOCK_UNLOCKED);
                    let _ = tv.set_velocity(Vec3::ZERO);
                    if role == TargetRole::Car {
                        let _ = natives::on_ground_properly(g, &tv);
                    } else if role == TargetRole::Jet {
                        let _ = natives::control_landing_gear(g, &tv, 1);
                    } else if role == TargetRole::Chopper {
                        let _ = natives::set_heli_blades_full_speed(g, &tv);
                    }
                    let bl = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &tv).ok();
                    if let Some(b) = bl {
                        let _ = g.set_blip_style(b, BlipType::RED, true);
                        let _ = g.set_blip_name(b, &format!("Police {} #{}", role.label(), idx + 1));
                    }
                    let tp_h = g
                        .spawn_ped(use_cop_ped, tp + Vec3::new(0.0, 0.0, 1.0), sb.target_hdg)
                        .ok()
                        .and_then(|p| {
                            // v1.0.0-beta.24: NEVER call `keep_calm` (which blocks non-temp events!)
                            // on enemy police pilots! Configure them as hostile vehicle combatants!
                            let _ = p.set_relationship_group(cop_grp);
                            let _ = g.set_relationship_both(cop_grp, RelationshipGroup::PLAYER, Relationship::Hate);
                            natives::stop_calm(g, &p);
                            natives::configure_vehicle_gunner(g, &p, 65);
                            let _ = g.give_weapon(&p, Weapon::from_hash(WEAPON_CARBINE_HASH), 999);
                            let _ = p.put_in_vehicle(&tv, Seat::Driver);
                            p.handle().ok()
                        });
                    if let Ok(th) = tv.handle() {
                        sb.targets.push(SandboxTarget {
                            veh: th,
                            pilot: tp_h,
                            blip: bl,
                            role,
                            init_speed_mps: init_spd,
                            launched: false,
                        });
                    }
                }
            }

            sb.targets_spawned_ms = now;
            sb.phase = SandboxPhase::ConfirmingTargetPilots;
            sb.sync_instant_banner(g, now, false);
            st.diversion_sandbox = Some(sb);
            return;
        }

        SandboxPhase::ConfirmingTargetPilots => {
            let Some(pv) = sb.player_veh.and_then(|h| g.vehicle_from_handle(h)) else {
                st.diversion_sandbox = Some(sb);
                cleanup_sandbox(g, st);
                return;
            };
            // v1.0.0-beta.25: Verify BOTH friendly side-door gunners AND enemy pilots are seated
            // BEFORE applying forward cruise speed to `pv`!
            let timed_out = now.saturating_sub(sb.targets_spawned_ms) >= 1_500;
            let mut all_launched = true;
            for &(gh, seat) in &sb.gunners {
                if let Some(gp) = g.ped_from_handle(gh) {
                    let g_seated = gp
                        .vehicle()
                        .ok()
                        .flatten()
                        .is_some_and(|cv| cv.address() == pv.address());
                    if !g_seated && !timed_out {
                        let _ = pv.set_velocity(Vec3::ZERO);
                        let _ = natives::set_vehicle_doors_locked(g, &pv, DOOR_LOCK_UNLOCKED);
                        let _ = gp.put_in_vehicle(&pv, seat);
                        all_launched = false;
                    }
                }
            }
            if all_launched {
                let _ = pv.set_engine_on(true, true, false);
                let _ = natives::set_vehicle_forward_speed(g, &pv, sb.player_speed_mps);
                let _ = pv.set_velocity(Vec3::new(
                    fwd.x * sb.player_speed_mps,
                    fwd.y * sb.player_speed_mps,
                    0.0,
                ));
            }
            let mut first_cop_ped: Option<ScriptHandle> = None;

            for tgt in &mut sb.targets {
                if first_cop_ped.is_none() {
                    first_cop_ped = tgt.pilot;
                }
                if tgt.launched {
                    continue;
                }
                let Some(tv) = g.vehicle_from_handle(tgt.veh) else {
                    tgt.launched = true;
                    continue;
                };
                let seated = tgt
                    .pilot
                    .and_then(|ph| g.ped_from_handle(ph))
                    .is_some_and(|p| {
                        p.vehicle()
                            .ok()
                            .flatten()
                            .is_some_and(|cv| cv.address() == tv.address())
                    });
                if !seated && !timed_out {
                    // Keep vehicle stationary & doors unlocked while retrying pilot seating!
                    let _ = natives::set_vehicle_doors_locked(g, &tv, target_door_lock_for_state(false));
                    let _ = tv.set_velocity(Vec3::ZERO);
                    if let Some(p) = tgt.pilot.and_then(|ph| g.ped_from_handle(ph)) {
                        let _ = p.put_in_vehicle(&tv, Seat::Driver);
                    }
                    all_launched = false;
                    continue;
                }

                // Pilot CONFIRMED inside `Seat::Driver`! Apply matching heading + initial forward
                // speed ONCE, retract gear / spin blades, lock doors (`DOOR_LOCK_KEEP_INSIDE = 4`),
                // and issue active combat/pursuit AI so enemy units immediately bank, chase & fight!
                let _ = tv.set_engine_on(true, true, false);
                let _ = tv.set_heading(sb.target_hdg);
                if tgt.role == TargetRole::Jet {
                    let _ = natives::control_landing_gear(g, &tv, 1);
                } else if tgt.role == TargetRole::Chopper {
                    let _ = natives::set_heli_blades_full_speed(g, &tv);
                }
                let _ = natives::set_vehicle_forward_speed(g, &tv, tgt.init_speed_mps);
                let _ = tv.set_velocity(Vec3::new(
                    fwd.x * tgt.init_speed_mps,
                    fwd.y * tgt.init_speed_mps,
                    0.0,
                ));
                let _ = natives::set_vehicle_doors_locked(g, &tv, target_door_lock_for_state(true));
                if let Some(p) = tgt.pilot.and_then(|ph| g.ped_from_handle(ph)) {
                    let _ = p.fight(&me);
                    let pv_p = pv.position().unwrap_or(sb.base_pos);
                    match tgt.role {
                        TargetRole::Chopper => {
                            let _ = natives::heli_fly_intercept(g, &p, &tv, pv_p, 34.0, 35);
                        }
                        TargetRole::Car => {
                            let _ = natives::drive_on_roads_flags(
                                g,
                                &p,
                                &tv,
                                pv_p,
                                36.0,
                                10.0,
                                natives::ROAD_DRIVING_ESCAPE,
                            );
                        }
                        TargetRole::Boat => {
                            let _ = natives::boat_to(g, &p, &tv, pv_p, 24.0, 12.0);
                        }
                        TargetRole::Jet => {}
                    }
                }
                tgt.launched = true;
            }

            if !all_launched {
                st.diversion_sandbox = Some(sb);
                return;
            }

            // All target pilots confirmed seated & launched! Apply scenario wanted level
            // (`4★` for Jet, `3★` for Chopper/Car/Boat) so native police AI engages naturally!
            let stars = sandbox_wanted_level(sb.kind);
            let _ = me.set_wanted_level(stars);
            sb.wanted_applied = true;

            // Lock initial hostile target onto side-gunners ONCE (no thrashing!).
            if let Some(cop_h) = first_cop_ped {
                sb.gunner_target = Some(cop_h);
                if let Some(cop_p) = g.ped_from_handle(cop_h) {
                    for &(gh, _) in &sb.gunners {
                        if let Some(gp) = g.ped_from_handle(gh) {
                            let _ = gp.fight(&cop_p);
                        }
                    }
                }
            }

            sb.phase = SandboxPhase::Active;
            sb.recording = true;
            sb.last_volley_ms = now;
            sb.flash_msg = Some((
                format!(
                    "SANDBOX [{}] LIVE ({stars}★, {} gunners, {} police)!",
                    sb.kind.label(),
                    sb.gunners.len(),
                    sb.targets.len()
                ),
                now + 2_000,
            ));
            sb.sync_instant_banner(g, now, true);
            st.diversion_sandbox = Some(sb);
            return;
        }

        SandboxPhase::Active => {}
    }

    // Active phase: ZERO AI overrides and ZERO velocity overrides on enemy police vehicles!
    // Native wanted-level police AI drives/flies them naturally while we track the nearest hostile
    // (including BOTH helicopters and jets in Jet mode!) for side-gunners & 10 Hz telemetry!
    let mut nearest_tgt: Option<(Vec3, Option<ScriptHandle>, TargetRole)> = None;
    let pv_pos = sb
        .player_veh
        .and_then(|h| g.vehicle_from_handle(h))
        .and_then(|v| v.position().ok())
        .or_else(|| me.position().ok())
        .unwrap_or(Vec3::ZERO);

    // Active phase: Refresh hostile pursuit orders every 3.0 s so script-spawned police units
    // actively intercept/engage (instead of flying straight forever!) while keeping ZERO velocity overrides!
    let refresh_enemies = now.saturating_sub(sb.last_enemy_order_ms) >= 3_000;
    if refresh_enemies {
        sb.last_enemy_order_ms = now;
    }
    for tgt in &sb.targets {
        if let Some(tv) = g.vehicle_from_handle(tgt.veh) {
            if tv.is_alive() {
                if refresh_enemies {
                    if let Some(p) = tgt.pilot.and_then(|ph| g.ped_from_handle(ph)) {
                        match tgt.role {
                            TargetRole::Chopper => {
                                let _ = natives::heli_fly_intercept(g, &p, &tv, pv_pos, 34.0, 35);
                            }
                            TargetRole::Car => {
                                let _ = natives::drive_on_roads_flags(
                                    g,
                                    &p,
                                    &tv,
                                    pv_pos,
                                    36.0,
                                    10.0,
                                    natives::ROAD_DRIVING_ESCAPE,
                                );
                            }
                            TargetRole::Boat => {
                                let _ = natives::boat_to(g, &p, &tv, pv_pos, 24.0, 12.0);
                            }
                            TargetRole::Jet => {
                                let _ = p.fight(&me);
                            }
                        }
                    }
                }
                if let Ok(tp) = tv.position() {
                    if nearest_tgt.is_none_or(|(b, _, _)| tp.distance(pv_pos) < b.distance(pv_pos)) {
                        nearest_tgt = Some((tp, tgt.pilot, tgt.role));
                    }
                }
            }
        }
    }

    // Also detect any native 3★/4★ police peds/choppers/jets nearby (wider 600 m scan for Jet!).
    let cop_grp_h = joaat("COP");
    let army_grp_h = joaat("ARMY");
    let native_scan_m = if sb.kind == DiversionKind::Jet { 600.0 } else { 220.0 };
    let default_native_role = match sb.kind {
        DiversionKind::Chopper => TargetRole::Chopper,
        DiversionKind::Car => TargetRole::Car,
        DiversionKind::Boat => TargetRole::Boat,
        DiversionKind::Jet => TargetRole::Chopper,
    };
    if nearest_tgt.is_none_or(|(tp, _, _)| tp.distance(pv_pos) > 180.0) {
        for p in g.peds_near(pv_pos, native_scan_m) {
            if !crate::is_ped_living(&p) {
                continue;
            }
            if natives::group_of(g, &p).is_some_and(|grp| grp == cop_grp_h || grp == army_grp_h) {
                if let Ok(pp) = p.position() {
                    if nearest_tgt.is_none_or(|(b, _, _)| pp.distance(pv_pos) < b.distance(pv_pos)) {
                        let role = if sb.kind == DiversionKind::Jet {
                            // High-speed native air interceptors are jets; slower police air units are choppers!
                            let spd = p
                                .vehicle()
                                .ok()
                                .flatten()
                                .and_then(|v| v.speed().ok())
                                .unwrap_or(0.0);
                            if spd >= 50.0 {
                                TargetRole::Jet
                            } else {
                                TargetRole::Chopper
                            }
                        } else {
                            default_native_role
                        };
                        nearest_tgt = Some((pp, p.handle().ok(), role));
                    }
                }
            }
        }
    }

    // v1.0.0-beta.18: Non-thrashing side-gunner targeting + proven visible side-door Carbine Rifle bursts!
    if let Some((tp, cop_h_opt, _)) = nearest_tgt {
        if should_retarget_gunners(sb.gunner_target, cop_h_opt) {
            sb.gunner_target = cop_h_opt;
            if let Some(cop_p) = cop_h_opt.and_then(|h| g.ped_from_handle(h)) {
                for &(gh, _) in &sb.gunners {
                    if let Some(gp) = g.ped_from_handle(gh) {
                        let _ = gp.fight(&cop_p);
                    }
                }
            }
        }
        if now.saturating_sub(sb.last_volley_ms) >= 350 && tp.distance(pv_pos) <= 350.0 {
            sb.last_volley_ms = now;
            let ignore_vh = sb.player_veh.unwrap_or(ScriptHandle::NONE);
            for (gidx, &(gh, _)) in sb.gunners.iter().enumerate() {
                if let Some(gunner) = g.ped_from_handle(gh) {
                    if let Ok(gp) = gunner.position() {
                        let _ = gunner.shoot_at_coord(tp, Some(1_200), FIRING_PATTERN_FULL_AUTO, true);
                        let dir = Vec3::new(tp.x - gp.x, tp.y - gp.y, tp.z - gp.z);
                        let len = sqrt_f32(dir.x * dir.x + dir.y * dir.y + dir.z * dir.z).max(1.0);
                        let side_sign = if gidx % 2 == 0 { 1.0f32 } else { -1.0f32 };
                        let from = Vec3::new(
                            gp.x + (dir.x / len) * 3.8 + (-dir.y / len) * side_sign * 1.6,
                            gp.y + (dir.y / len) * 3.8 + (dir.x / len) * side_sign * 1.6,
                            gp.z + (dir.z / len) * 3.8 + 0.3,
                        );
                        let _ = natives::shoot_projectile(g, from, tp, 42, WEAPON_CARBINE_HASH, gh, ignore_vh);
                    }
                }
            }
        }
    }

    // 10 Hz combat telemetry sampling (tracks BOTH helicopters & jets in Jet Diversion!).
    if sb.recording && now.saturating_sub(sb.last_sample_ms) >= 100 && sb.samples.len() < 6_000 {
        let dt_s = ((now.saturating_sub(sb.last_sample_ms)).clamp(50, 500) as f32) * 0.001;
        sb.last_sample_ms = now;
        if let Some((tp, _, role)) = nearest_tgt {
            if let Some(pv) = sb.player_veh.and_then(|h| g.vehicle_from_handle(h)) {
                let hdg = pv.heading().unwrap_or(sb.last_hdg);
                let yaw_rate = angle_diff(sb.last_hdg, hdg).abs() / dt_s.max(0.05);
                sb.last_hdg = hdg;
                let spd = pv.speed().unwrap_or(0.0);
                let dx = tp.x - pv_pos.x;
                let dy = tp.y - pv_pos.y;
                let standoff = sqrt_f32(dx * dx + dy * dy);
                let alt_off = pv_pos.z - tp.z;
                let (ps, pc) = sin_cos(hdg);
                let side_dot = dx * pc + dy * ps;
                let side_sign = if side_dot >= 0.0 { 1.0 } else { -1.0 };
                match role {
                    TargetRole::Chopper => sb.heli_samples = sb.heli_samples.saturating_add(1),
                    TargetRole::Jet => sb.jet_samples = sb.jet_samples.saturating_add(1),
                    _ => {}
                }
                sb.samples.push(CombatSample {
                    standoff_m: standoff,
                    alt_offset_m: alt_off,
                    speed_mps: spd,
                    side_sign,
                    yaw_rate_rad_s: yaw_rate,
                });
            }
        }
    }

    sb.sync_instant_banner(g, now, false);
    st.diversion_sandbox = Some(sb);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_telemetry_distills_and_merges_per_vehicle_type() {
        let chopper_samples = vec![
            CombatSample { standoff_m: 44.0, alt_offset_m: 12.0, speed_mps: 30.0, side_sign: 1.0, yaw_rate_rad_s: 0.4 },
            CombatSample { standoff_m: 50.0, alt_offset_m: 16.0, speed_mps: 34.0, side_sign: 1.0, yaw_rate_rad_s: 0.8 },
            CombatSample { standoff_m: 48.0, alt_offset_m: 14.0, speed_mps: 32.0, side_sign: 1.0, yaw_rate_rad_s: 0.6 },
        ];
        let c = distill_combat_samples(DiversionKind::Chopper, &chopper_samples).unwrap();
        assert!((c.preferred_standoff_m - 48.0).abs() < 0.1);
        assert!((c.preferred_alt_offset_m - 14.0).abs() < 0.1);
        assert!((c.preferred_speed_mps - 32.0).abs() < 0.1);
        assert!(c.orbit_side_bias > 0.9);
        assert_eq!(c.sample_count, 3);

        let boat_samples = vec![
            CombatSample { standoff_m: 30.0, alt_offset_m: 5.0, speed_mps: 22.0, side_sign: -1.0, yaw_rate_rad_s: 0.5 },
            CombatSample { standoff_m: 34.0, alt_offset_m: 5.0, speed_mps: 24.0, side_sign: -1.0, yaw_rate_rad_s: 0.9 },
        ];
        let b = distill_combat_samples(DiversionKind::Boat, &boat_samples).unwrap();
        // Boat alt offset clamps cleanly to 0.0!
        assert_eq!(b.preferred_alt_offset_m, 0.0);
        assert!(b.orbit_side_bias < -0.9);

        // Per-vehicle merge preserves Chopper when Boat is saved!
        let mut profiles = DiversionAiProfiles::default();
        profiles.set(DiversionKind::Chopper, c);
        profiles.set(DiversionKind::Boat, b);
        assert_eq!(profiles.count(), 2);

        let txt = profiles.serialize();
        let dec = DiversionAiProfiles::deserialize(&txt);
        assert_eq!(dec.count(), 2);
        assert!((dec.chopper.unwrap().preferred_standoff_m - 48.0).abs() < 0.1);
        assert!((dec.boat.unwrap().preferred_speed_mps - 23.0).abs() < 0.1);
        assert!(dec.car.is_none());
        assert!(dec.jet.is_none());

        // Live airborne AI override applies recorded standoff, altitude, speed & broadside side!
        let base_dest = Vec3::new(0.0, 0.0, 60.0);
        let target = Vec3::new(100.0, 200.0, 80.0);
        let (tuned_dest, tuned_spd) = crate::diversion::apply_airborne_ai_profile(
            base_dest,
            56.0,
            Some(target),
            0.0,
            Some(c),
        );
        assert!((tuned_spd - 32.0).abs() < 0.1);
        assert!((tuned_dest.x - (100.0 + 48.0)).abs() < 0.5);
        assert!((tuned_dest.z - (80.0 + 14.0)).abs() < 0.5);

        // v1.0.0-beta.17: All 4 sandbox scenarios have non-empty player/target models, positive
        // forward launch speeds, and >= 2 moving police target offsets!
        for kind in [
            DiversionKind::Chopper,
            DiversionKind::Car,
            DiversionKind::Boat,
            DiversionKind::Jet,
        ] {
            let (pm, tm, pos, _, p_spd, t_spd, offs) = sandbox_scenario_spec(kind);
            assert!(!pm.is_empty() && !tm.is_empty());
            assert!(p_spd >= 18.0 && t_spd >= 16.0);
            assert!(offs.len() >= 2);
            if kind == DiversionKind::Chopper || kind == DiversionKind::Jet {
                assert!(pos.z >= 100.0, "airborne sandbox must start mid-air");
            }
        }

        // v1.0.0-beta.18: 3-star wanted level, door lock keep-inside, and non-thrashing gunner lock!
        assert_eq!(SANDBOX_WANTED_LEVEL, 3);
        assert_eq!(DOOR_LOCK_KEEP_INSIDE, 4);
        assert!(!should_retarget_gunners::<u32>(None, None));
        assert!(should_retarget_gunners(None, Some(42u32)));
        assert!(!should_retarget_gunners(Some(42u32), Some(42u32)));
        assert!(should_retarget_gunners(Some(42u32), Some(99u32)));

        // v1.0.0-beta.21: Jet Diversion uses 4★ wanted & spawns BOTH Police Helicopters + Jets;
        // Chopper Diversion spawns Police Helicopters ONLY; doors MUST stay UNLOCKED until pilot
        // is confirmed seated inside Seat::Driver!
        assert_eq!(sandbox_wanted_level(DiversionKind::Jet), 4);
        assert_eq!(sandbox_wanted_level(DiversionKind::Chopper), 3);
        assert_eq!(sandbox_wanted_level(DiversionKind::Car), 3);
        assert_eq!(sandbox_wanted_level(DiversionKind::Boat), 3);

        let jet_roster = sandbox_target_roster(DiversionKind::Jet);
        assert!(jet_roster.iter().any(|r| r.0 == TargetRole::Chopper), "Jet sandbox must include Police Helicopters!");
        assert!(jet_roster.iter().any(|r| r.0 == TargetRole::Jet), "Jet sandbox must include hostile Jets!");
        let chopper_roster = sandbox_target_roster(DiversionKind::Chopper);
        assert!(chopper_roster.iter().all(|r| r.0 == TargetRole::Chopper), "Chopper sandbox must be choppers only!");
        assert_eq!(target_door_lock_for_state(false), DOOR_LOCK_UNLOCKED);
        assert_eq!(target_door_lock_for_state(true), DOOR_LOCK_KEEP_INSIDE);

        // v1.0.0-beta.24: Boat Diversion spawns in verified deep open ocean off Ocean Beach (x > 1800),
        // NEVER on a Vice City street!
        let (_, _, boat_pos, _, _, _, _) = sandbox_scenario_spec(DiversionKind::Boat);
        assert!(boat_pos.x >= 1800.0 && boat_pos.y <= -700.0, "Boat sandbox must be in open ocean off Ocean Beach, got {:?}", boat_pos);
    }
}
