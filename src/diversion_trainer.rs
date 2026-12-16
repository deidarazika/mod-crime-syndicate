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

const POLICE_HELI_MODELS: &[&str] = &["Polmav", "Maverick", "Buzzard", "Swift"];
const POLICE_CAR_MODELS: &[&str] = &["Police", "Police2", "Police3", "Sheriff", "Buffalo", "Dominator GT"];
const POLICE_BOAT_MODELS: &[&str] = &["Predator", "Dinghy", "Speeder", "Jetmax"];
const POLICE_JET_MODELS: &[&str] = &["P-996 LAZER", "Lazer", "Hydra", "Besra"];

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

/// Active live Diversion Combat Sandbox session.
pub(crate) struct DiversionSandbox {
    pub(crate) kind: DiversionKind,
    pub(crate) player_veh: Option<ScriptHandle>,
    pub(crate) gunners: Vec<ScriptHandle>,
    pub(crate) targets: Vec<(ScriptHandle, Option<ScriptHandle>, Option<Blip>)>,
    pub(crate) target_speed_mps: f32,
    pub(crate) target_hdg: f32,
    pub(crate) recording: bool,
    pub(crate) started_ms: u64,
    pub(crate) last_sample_ms: u64,
    pub(crate) last_hud_ms: u64,
    pub(crate) last_hdg: f32,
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
            "SANDBOX [{} {rec_tag}]  |  Side:{side}  |  {pts_bucket}+ pts  |  Next [PgUp]: {next_m}  |  [Ins] Save",
            self.kind.label()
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
    for (vh, ph, bl) in sb.targets.drain(..) {
        if let Some(b) = bl {
            let _ = g.remove_blip(b);
        }
        if let Some(p) = ph.and_then(|h| g.ped_from_handle(h)) {
            let _ = p.delete();
        }
        if let Some(v) = g.vehicle_from_handle(vh) {
            let _ = v.delete();
        }
    }
    for gh in sb.gunners.drain(..) {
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

/// Launches one of the 4 instant Diversion Combat Sandbox scenarios (`Chopper`, `Car`, `Boat`, `Jet`),
/// spawning the player moving in the vehicle with armed crew gunners + 2 moving police targets, and
/// automatically arming combat telemetry recording!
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

    let (player_models, target_models, base_pos, hdg, p_spd, t_spd, offsets): (
        &[&str],
        &[&str],
        Vec3,
        f32,
        f32,
        f32,
        [(f32, f32, f32); 2],
    ) = match kind {
        DiversionKind::Chopper => (
            DIVERSION_NORMAL_HELI_MODELS,
            POLICE_HELI_MODELS,
            Vec3::new(-1100.0, -1850.0, 118.0),
            0.0,
            28.0,
            25.0,
            [(-22.0, 120.0, 6.0), (26.0, 165.0, -4.0)],
        ),
        DiversionKind::Car => {
            let road = natives::road_node_near(g, Vec3::new(-150.0, -350.0, 12.0))
                .unwrap_or((Vec3::new(-150.0, -350.0, 12.0), 0.0));
            (
                DIVERSION_CAR_MODELS,
                POLICE_CAR_MODELS,
                Vec3::new(road.0.x, road.0.y, road.0.z + 0.6),
                road.1,
                22.0,
                21.0,
                [(-4.0, 42.0, 0.0), (4.0, 72.0, 0.0)],
            )
        }
        DiversionKind::Boat => (
            DIVERSION_BOAT_MODELS,
            POLICE_BOAT_MODELS,
            Vec3::new(-1050.0, -2100.0, 1.4),
            0.0,
            18.0,
            16.0,
            [(-18.0, 65.0, 0.0), (22.0, 105.0, 0.0)],
        ),
        DiversionKind::Jet => (
            LAZER_MODELS,
            POLICE_JET_MODELS,
            Vec3::new(-1100.0, -2200.0, 270.0),
            0.0,
            75.0,
            68.0,
            [(-35.0, 250.0, 12.0), (40.0, 340.0, -10.0)],
        ),
    };

    let Some((p_model, _)) = diversion::resolve_catalog_model(g, player_models) else {
        return cs_notify(g, &format!("Could not find a {} model in vehicle catalog.", kind.label()));
    };
    let t_model = diversion::resolve_catalog_model(g, target_models)
        .map(|(m, _)| m)
        .unwrap_or(p_model);
    let _ = g.request_model(p_model);
    let _ = g.request_model(t_model);
    let crew_m = Model::from_hash(gang_model_hash(0xD1AE));
    let _ = g.request_model(crew_m);

    // Spawn player's diversion vehicle hot & moving!
    let (s, c) = sin_cos(hdg);
    let fwd = Vec3::new(-s, c, 0.0);
    let right = Vec3::new(c, s, 0.0);

    let pv = g.spawn_vehicle(p_model, base_pos, hdg)?;
    let _ = pv.set_engine_on(true, true, false);
    {
        let st = state.borrow();
        empire::paint(&st, &pv);
    }
    let _ = me.put_in_vehicle(&pv, Seat::Driver);
    let _ = pv.set_velocity(Vec3::new(fwd.x * p_spd, fwd.y * p_spd, 0.0));
    let pv_h = pv.handle().ok();

    // Seat 2 armed Syndicate crew gunners on Chopper / Car / Boat!
    let mut gunners = Vec::new();
    let max_pass = pv.passenger_seats().unwrap_or(0) as usize;
    let gunner_seats: Vec<Seat> = match kind {
        DiversionKind::Jet => Vec::new(),
        DiversionKind::Chopper => diversion::diversion_gunner_seats(max_pass),
        DiversionKind::Car | DiversionKind::Boat => (0..max_pass.min(2)).map(|i| Seat::Passenger(i as u8)).collect(),
    };
    let cop_grp = RelationshipGroup::from_hash(joaat("COP"));
    let syn_grp = RelationshipGroup::from_hash(joaat("SYNDICATE_CREW"));
    let _ = g.set_relationship_both(syn_grp, cop_grp, Relationship::Hate);
    let _ = g.set_relationship_both(syn_grp, RelationshipGroup::PLAYER, Relationship::Companion);

    for (i, seat) in gunner_seats.into_iter().enumerate() {
        let gm = Model::from_hash(gang_model_hash(0xD1AE + i as u64));
        let _ = g.request_model(gm);
        let use_m = if g.is_model_loaded(gm).unwrap_or(false) { gm } else { crew_m };
        if let Ok(gp) = g.spawn_ped(use_m, base_pos + Vec3::new(1.5, 0.0, 0.5), hdg) {
            crate::make_crew(g, &gp);
            let _ = gp.set_relationship_group(syn_grp);
            let _ = g.give_weapon(&gp, Weapon::from_hash(WEAPON_CARBINE_HASH), 999);
            let _ = natives::force_weapon_in_hand(g, &gp, WEAPON_CARBINE_HASH);
            natives::fighter(g, &gp);
            let _ = gp.put_in_vehicle(&pv, seat);
            if let Ok(gh) = gp.handle() {
                gunners.push(gh);
            }
        }
    }

    // Spawn 2 moving police target vehicles ahead!
    let mut targets = Vec::new();
    for (idx, (rx, fy, dz)) in offsets.into_iter().enumerate() {
        let tp = Vec3::new(
            base_pos.x + right.x * rx + fwd.x * fy,
            base_pos.y + right.y * rx + fwd.y * fy,
            base_pos.z + dz,
        );
        if let Ok(tv) = g.spawn_vehicle(t_model, tp, hdg) {
            let _ = tv.set_engine_on(true, true, false);
            let _ = tv.set_velocity(Vec3::new(fwd.x * t_spd, fwd.y * t_spd, 0.0));
            let bl = g.add_blip_on_vehicle(BlipType::LOCATION, &tv).ok();
            if let Some(b) = bl {
                let _ = g.set_blip_style(b, BlipType::ENEMY, true);
                let _ = g.set_blip_style(b, BlipType::RED, true);
                let _ = g.set_blip_name(b, &format!("Target {} #{}", kind.label(), idx + 1));
            }
            let tp_h = g.spawn_ped(crew_m, tp + Vec3::new(0.0, 0.0, 1.5), hdg).ok().and_then(|p| {
                let _ = p.set_relationship_group(cop_grp);
                let _ = p.put_in_vehicle(&tv, Seat::Driver);
                p.handle().ok()
            });
            if let Ok(th) = tv.handle() {
                targets.push((th, tp_h, bl));
            }
        }
    }

    {
        let mut st = state.borrow_mut();
        let mut sb = DiversionSandbox {
            kind,
            player_veh: pv_h,
            gunners,
            targets,
            target_speed_mps: t_spd,
            target_hdg: hdg,
            recording: true,
            started_ms: now,
            last_sample_ms: 0,
            last_hud_ms: 0,
            last_hdg: hdg,
            markers: Vec::new(),
            next_marker: 0,
            samples: Vec::new(),
            banner_sub: None,
            last_banner_text: String::new(),
            flash_msg: Some((format!("SANDBOX [{}] LIVE!", kind.label()), now + 1_800)),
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

/// Every-frame (`g.every(0)`) Diversion Sandbox stepper: keeps target police vehicles moving
/// smoothly forward, samples 10 Hz combat telemetry, and displays a compact live HUD!
pub(crate) fn tick_sandbox_fast(g: &Game<'_>, st: &mut ModState) {
    let Some(ref mut sb) = st.diversion_sandbox else { return };
    let Ok(me) = g.player() else { return };
    if !me.is_alive() {
        cleanup_sandbox(g, st);
        return;
    }
    let now = g.now_ms();
    let (s, c) = sin_cos(sb.target_hdg);
    let fwd = Vec3::new(-s, c, 0.0);

    // Keep living target police vehicles cruising smoothly forward!
    let mut nearest_tgt: Option<Vec3> = None;
    let pv_pos = sb
        .player_veh
        .and_then(|h| g.vehicle_from_handle(h))
        .and_then(|v| v.position().ok())
        .or_else(|| me.position().ok())
        .unwrap_or(Vec3::ZERO);

    for (vh, _, _) in &sb.targets {
        if let Some(tv) = g.vehicle_from_handle(*vh) {
            if tv.is_alive() {
                let _ = tv.set_engine_on(true, true, false);
                let _ = tv.set_velocity(Vec3::new(fwd.x * sb.target_speed_mps, fwd.y * sb.target_speed_mps, 0.0));
                if let Ok(tp) = tv.position() {
                    if nearest_tgt.is_none_or(|b| tp.distance(pv_pos) < b.distance(pv_pos)) {
                        nearest_tgt = Some(tp);
                    }
                }
            }
        }
    }

    // 10 Hz combat telemetry sampling!
    if sb.recording && now.saturating_sub(sb.last_sample_ms) >= 100 && sb.samples.len() < 6_000 {
        let dt_s = ((now.saturating_sub(sb.last_sample_ms)).clamp(50, 500) as f32) * 0.001;
        sb.last_sample_ms = now;
        if let Some(tp) = nearest_tgt {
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
                // Positive right-dot means target is on our RIGHT door gunner's side!
                let side_dot = dx * pc + dy * ps;
                let side_sign = if side_dot >= 0.0 { 1.0 } else { -1.0 };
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

    // v1.0.0-beta.16: Sync instant in-place subtitle banner ONLY when state/side/milestone changes (ZERO per-second toast spam!).
    sb.sync_instant_banner(g, now, false);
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
    }
}
