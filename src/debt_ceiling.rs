//! v0.9.0: **Operation Clear Sky** — Late-Game High-Altitude P-996 LAZER Orbital Strike,
//! Permanent High-Altitude Lazer Upgrade, Option A Starry Stratosphere FX, Leonida News Wire,
//! Friendlier City, Shop Cashback Rebates & Billionaire Hit-Squad Aftermath.
//!
//! Designed with `deidarazika`:
//! - **Unlock**: Requires Operation Skyfall completed + owned P-996 LAZER + Viktor (Soviet
//!   Connection) + C. Leek (Hacker) + Elena (Accountant), with Manager SUV briefing!
//! - **Preps**:
//!   1. **High-Altitude Lazer Upgrade** (`$280K`, 2 days): permanently lifts your Lazer's ceiling
//!      to ~2,350 m and equips faster, extended-range (`1,650 m`) custom lock-on & intercept
//!      missiles active ONLY in your upgraded Lazer (enemy Lazers stay strictly stock!).
//!   2. **Elena's Shell Company Loans** (`$120K`, 2.5 days): massive shell-company credit lines
//!      that stay locked until the orbital satellite is destroyed (zero penalty on failure).
//!   3. **Leek's Orbital Telemetry Window** (`$140K`, 1.5 days): calculates the satellite's pass.
//! - **3-Part Live Execution (Fly It Yourself)**:
//!   - **Part 1 — Low Dogfight Over Vice City (Hydra Rule)**: Stay below `320 m` while clearing
//!     4 enemy Lazers over downtown; climbing too early scrambles reinforcements.
//!   - **Part 2 — The Climb (Orbital Satellite Strike)**: Stock enemy Lazers stall out around
//!     ~850 m while you climb into the stratosphere. **Option A** smoothly blends a custom dark
//!     stratospheric `TimecycleModifier` + temporary night sky-clock shift above `900–2,100 m` so
//!     GTA VI's real stars emerge at peak altitude (restoring your exact original clock time on
//!     descent!). Viktor tells cosmonaut stories over radio (subtitles + bubbles) while Leek counts
//!     you down to lock onto the frozen placeholder orbital target and detonate it on cue!
//!   - **Part 3 — The Descent (Wild Hog Defense)**: 5 elite enemy jets (no altitude restriction) +
//!     a Tank Battalion heading for Wild Hog Airstrip on a 6-minute timer. Sgt. Kovacs is locked
//!     out ("too hot"). Can't land at Wild Hog until every jet is down, backed by long-range red
//!     blips, an urgent last-jet marker, and a stuck/out-of-bounds watchdog so it can NEVER
//!     soft-lock! Losing your Lazer during the op revokes ownership (same rule as Skyfall).
//! - **Rewards & Aftermath**:
//!   - Modest one-time clean-money loan payoff (`$3.5M` clean to Safe + `+1,800 Rep`),
//!   - Permanent High-Altitude Lazer (ceiling lift + faster/longer-range missiles),
//!   - Friendlier City (`CIVMALE`/`CIVFEMALE` Respect/Like + occasional friendly greeting bubbles),
//!   - Automatic 18% Leonida Shop Cashback rebate on regular shops (Fronts still beat regular deals),
//!   - Text-only **Leonida News Wire** on SYNDICATE OS reacting to all your major heists,
//!   - Occasional billionaire hit-squad ambushes (separate from wanted level) with Leek's ~45s
//!     early warning, Senator Armstrong Pay-and-Reassure (`$150K` clean), and clean hook state for
//!     a future "Kidnap or Kill the Billionaire" op!

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::controls::{self, Control};
use viper::files::{DataFile, DataFileKind};
use viper::speech::{Mode, Priority};
use viper::{Blip, BlipType, Game, Model, Relationship, RelationshipGroup, Result, ScriptHandle, Seat, Vec3, Vehicle};

use crate::empire::{self, AIRSTRIP};
use crate::heist::{sin_cos, GAME_DAY_MIN, LAZER_MODELS};
use crate::natives;
use crate::specialists;
use crate::talk::{self, SpeakerRole};
use crate::{fmt_game_span, fmt_money, gang_model_hash, save_store, sqrt_f32, ModState};

#[inline]
fn vec_len(v: Vec3) -> f32 {
    sqrt_f32(v.x * v.x + v.y * v.y + v.z * v.z)
}

// -------------------------------------------------------------------------------------------------
// Constants & Verified GTA VI Parameters
// -------------------------------------------------------------------------------------------------

pub(crate) const STORE_DEBT_CEILING: &str = "syndicate.debt_ceiling";

pub(crate) const COST_PREP_LAZER_UPGRADE: u32 = 280_000;
pub(crate) const DUR_PREP_LAZER_UPGRADE_MIN: u64 = 2 * GAME_DAY_MIN;
pub(crate) const COST_PREP_SHELL_LOANS: u32 = 120_000;
pub(crate) const DUR_PREP_SHELL_LOANS_MIN: u64 = 2 * GAME_DAY_MIN + 720;
pub(crate) const COST_PREP_TELEMETRY: u32 = 140_000;
pub(crate) const DUR_PREP_TELEMETRY_MIN: u64 = GAME_DAY_MIN + 720;

/// Modest one-time clean-money loan payoff on success (clean cash -> Safe).
pub(crate) const DEBT_CEILING_REWARD_CLEAN: u64 = 3_500_000;
pub(crate) const DEBT_CEILING_REWARD_REP: u32 = 1_800;
/// Clean-money reassurance payment for nervous Senator Armstrong after the debt wipe.
pub(crate) const ARMSTRONG_REASSURE_COST: u32 = 150_000;

/// Flight ceiling & Option A stratosphere thresholds (metres MSL).
pub(crate) const VANILLA_CEILING_GUARD_Z: f32 = 700.0;
pub(crate) const HIGH_ALT_LAZER_CEILING_Z: f32 = 2_350.0;
pub(crate) const STRATO_START_Z: f32 = 900.0;
pub(crate) const STRATO_NIGHT_START_Z: f32 = 1_100.0;
pub(crate) const STRATO_PEAK_Z: f32 = 2_100.0;
pub(crate) const SATELLITE_ALT_Z: f32 = 2_260.0;

/// Part 1 low-altitude dogfight ceiling (Hydra rule).
pub(crate) const PART1_HYDRA_CEILING_Z: f32 = 320.0;
/// Downtown Vice City skyline focal point for Part 1 dogfight.
pub(crate) const PART1_DOWNTOWN_CENTER: Vec3 = Vec3::new(400.0, -450.0, 180.0);

/// Custom upgraded-Lazer extended missile lock-on range (m) & fire cooldown (ms).
pub(crate) const UPGRADED_MISSILE_RANGE_M: f32 = 1_650.0;
pub(crate) const UPGRADED_MISSILE_COOLDOWN_MS: u64 = 1_400;
/// Weapon hash used for fast scripted ASAT / extended-range intercept missiles (`WEAPON_HOMINGLAUNCHER`).
const WEAPON_HOMING_MISSILE: u32 = 0x63AB_0442;
const EXPLOSION_PLANE: u32 = 8;
const EXPLOSION_STICKY_BOMB: u32 = 2;
const EXPLOSION_ROCKET: u32 = 4;

/// Part 3 Wild Hog defense timer (6 minutes real-time = 360,000 ms).
pub(crate) const PART3_DEFENSE_MS: u64 = 360_000;

/// Automatic Leonida regular-shop cashback percentage (Fronts still beat this!).
pub(crate) const SHOP_CASHBACK_PCT: u32 = 18;

/// Verified GTA VI TimecycleModifier XML (`references/timecycle-variables.md`) for Option A
/// stratospheric upper-atmosphere darkening.
const STRATO_TC_NAME: &str = "cs_debt_stratosphere";
const STRATO_TC_XML: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<timecycle_modifier_data version="1.000000">
  <modifier name="cs_debt_stratosphere" description="" groupApplyTag="final" localApplyIndex="0" userFlags="0">
    <postfx_exposure>-1.450000 0.000000</postfx_exposure>
    <postfx_contrast_amount>1.280000 0.000000</postfx_contrast_amount>
    <postfx_vignette_intensity>0.420000 0.000000</postfx_vignette_intensity>
    <postfx_vignette_inner_radius>0.550000 0.000000</postfx_vignette_inner_radius>
    <postfx_vignette_outer_radius>1.450000 0.000000</postfx_vignette_outer_radius>
  </modifier>
</timecycle_modifier_data>
"#;

const CTRL_FLY_THROTTLE_UP: Control = Control::named("INPUT_VEH_FLY_THROTTLE_UP");
const CTRL_FLY_ATTACK: Control = Control::named("INPUT_VEH_FLY_ATTACK");
const CTRL_VEH_ATTACK: Control = Control::named("INPUT_VEH_ATTACK");

const TANK_BATTALION_MODELS: &[&str] = &["Rhino", "APC", "Insurgent", "Barracks", "Crusader", "Mesa"];
const AMBUSH_SUV_MODELS: &[&str] = &["Baller ST-D", "Granger 3600LX", "Cavalcade", "Dubsta", "Baller"];

const FRIENDLY_CITY_GREETINGS: &[&str] = &[
    "Hey! My credit card debt just vanished overnight — best week ever!",
    "Good day! Whole city's smiling since the banks lost their records.",
    "Drinks are on me tonight — zero balance on every statement!",
    "Heard some billionaire's orbital servers blew up. Couldn't happen to a nicer guy.",
    "Looking sharp today! Leonida finally feels like it can breathe again.",
];

// -------------------------------------------------------------------------------------------------
// Persisted Operation Clear Sky State
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DebtCeilingState {
    pub(crate) force_unlocked: bool,
    pub(crate) unlock_notified: bool,
    pub(crate) briefed: bool,
    /// `0` = not started, `1` = in progress, `2` = done.
    pub(crate) prep_lazer_upgrade: u8,
    pub(crate) prep_lazer_done_min: u64,
    pub(crate) prep_shell_loans: u8,
    pub(crate) prep_loans_done_min: u64,
    pub(crate) prep_orbital_telemetry: u8,
    pub(crate) prep_telemetry_done_min: u64,
    /// Permanently true once Prep 1 finishes (even if you later redo Military Jet Heist!).
    pub(crate) lazer_upgraded: bool,
    pub(crate) completed: bool,
    pub(crate) clean_loan_payoff_paid: bool,
    pub(crate) friendly_city_active: bool,
    pub(crate) shop_discounts_active: bool,
    /// Aftermath: Armstrong gets nervous after the debt wipe until reassured with clean cash.
    pub(crate) armstrong_nervous: bool,
    pub(crate) armstrong_reassured: bool,
    /// Scheduled game minute for the billionaire's next hit-squad ambush (0 = none scheduled).
    pub(crate) next_ambush_min: u64,
    pub(crate) ambushes_survived: u32,
    /// Hook flag reserved for a future "Kidnap or Kill the Tech Billionaire" op.
    pub(crate) billionaire_op_hook_ready: bool,
}

impl DebtCeilingState {
    pub(crate) fn preps_done(&self) -> usize {
        (self.prep_lazer_upgrade == 2) as usize
            + (self.prep_shell_loans == 2) as usize
            + (self.prep_orbital_telemetry == 2) as usize
    }

    pub(crate) fn preps_ready(&self) -> bool {
        self.preps_done() == 3
    }

    pub(crate) fn encode(&self) -> String {
        let mut flags: u32 = 0;
        if self.force_unlocked { flags |= 1 << 0; }
        if self.unlock_notified { flags |= 1 << 1; }
        if self.briefed { flags |= 1 << 2; }
        if self.lazer_upgraded { flags |= 1 << 3; }
        if self.completed { flags |= 1 << 4; }
        if self.clean_loan_payoff_paid { flags |= 1 << 5; }
        if self.friendly_city_active { flags |= 1 << 6; }
        if self.shop_discounts_active { flags |= 1 << 7; }
        if self.armstrong_nervous { flags |= 1 << 8; }
        if self.armstrong_reassured { flags |= 1 << 9; }
        if self.billionaire_op_hook_ready { flags |= 1 << 10; }
        format!(
            "v1|{flags}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.prep_lazer_upgrade,
            self.prep_lazer_done_min,
            self.prep_shell_loans,
            self.prep_loans_done_min,
            self.prep_orbital_telemetry,
            self.prep_telemetry_done_min,
            self.next_ambush_min,
            self.ambushes_survived,
        )
    }

    pub(crate) fn decode(s: &str) -> Self {
        let mut it = s.split('|');
        let ver = it.next().unwrap_or("");
        if ver != "v1" {
            return Self::default();
        }
        let flags = it.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let prep_lazer_upgrade = it.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0).min(2);
        let prep_lazer_done_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let prep_shell_loans = it.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0).min(2);
        let prep_loans_done_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let prep_orbital_telemetry = it.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0).min(2);
        let prep_telemetry_done_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let next_ambush_min = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let ambushes_survived = it.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        Self {
            force_unlocked: flags & (1 << 0) != 0,
            unlock_notified: flags & (1 << 1) != 0,
            briefed: flags & (1 << 2) != 0,
            prep_lazer_upgrade,
            prep_lazer_done_min,
            prep_shell_loans,
            prep_loans_done_min,
            prep_orbital_telemetry,
            prep_telemetry_done_min,
            lazer_upgraded: flags & (1 << 3) != 0 || prep_lazer_upgrade == 2,
            completed: flags & (1 << 4) != 0,
            clean_loan_payoff_paid: flags & (1 << 5) != 0,
            friendly_city_active: flags & (1 << 6) != 0,
            shop_discounts_active: flags & (1 << 7) != 0,
            armstrong_nervous: flags & (1 << 8) != 0,
            armstrong_reassured: flags & (1 << 9) != 0,
            next_ambush_min,
            ambushes_survived,
            billionaire_op_hook_ready: flags & (1 << 10) != 0,
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Pure Prerequisite, Stratosphere, Watchdog, Cashback & News Helpers (Unit-Tested!)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DebtCeilingPrereqs {
    pub(crate) skyfall_done: bool,
    pub(crate) has_lazer: bool,
    pub(crate) has_viktor: bool,
    pub(crate) has_leek: bool,
    pub(crate) has_elena: bool,
    pub(crate) force_unlocked: bool,
}

impl DebtCeilingPrereqs {
    pub(crate) fn all_met(self) -> bool {
        self.force_unlocked
            || (self.skyfall_done && self.has_lazer && self.has_viktor && self.has_leek && self.has_elena)
    }

    pub(crate) fn met_count(self) -> usize {
        self.skyfall_done as usize
            + self.has_lazer as usize
            + self.has_viktor as usize
            + self.has_leek as usize
            + self.has_elena as usize
    }

    pub(crate) fn missing_summary(self) -> String {
        let mut miss = Vec::new();
        if !self.skyfall_done { miss.push("Operation Skyfall"); }
        if !self.has_lazer { miss.push("P-996 LAZER"); }
        if !self.has_viktor { miss.push("Viktor (Soviet)"); }
        if !self.has_leek { miss.push("C. Leek (Hacker)"); }
        if !self.has_elena { miss.push("Elena (Accountant)"); }
        miss.join(", ")
    }
}

pub(crate) fn evaluate_prereqs(st: &ModState) -> DebtCeilingPrereqs {
    DebtCeilingPrereqs {
        skyfall_done: st.skyfall.part2_done,
        has_lazer: st.heist.jet_owned,
        has_viktor: st.specialists.soviet_hired,
        has_leek: st.specialists.hacker_hired,
        has_elena: st.specialists.accountant_hired,
        force_unlocked: st.debt_ceiling.force_unlocked,
    }
}

/// Option A altitude-to-atmosphere curve:
/// Returns `(timecycle_strength, night_clock_blend)`, both in `0.0..=1.0`.
/// - Below `900 m`: `(0.0, 0.0)` — untouched daytime/current sky.
/// - `900..=2,100 m`: smooth timecycle darkening (`0.0 -> 0.92`) + smooth night sky-clock blend
///   starting at `1,100 m` (`0.0 -> 1.0`) so GTA VI's real stars come out at peak altitude!
pub(crate) fn stratosphere_curve(alt_z: f32) -> (f32, f32) {
    if alt_z <= STRATO_START_Z {
        return (0.0, 0.0);
    }
    let tc_t = ((alt_z - STRATO_START_Z) / (STRATO_PEAK_Z - STRATO_START_Z)).clamp(0.0, 1.0);
    let night_t = ((alt_z - STRATO_NIGHT_START_Z) / (STRATO_PEAK_Z - STRATO_NIGHT_START_Z)).clamp(0.0, 1.0);
    // Smoothstep for natural visual ramp without abrupt jumps.
    let tc_smooth = tc_t * tc_t * (3.0 - 2.0 * tc_t);
    let night_smooth = night_t * night_t * (3.0 - 2.0 * night_t);
    (tc_smooth * 0.92, night_smooth)
}

/// Smoothly interpolates `(orig_hour, orig_min)` along the shortest circular path toward `00:30`
/// (deep starry night) by `blend` (`0.0` = exact original time, `1.0` = `00:30`).
pub(crate) fn blend_clock_towards_night(orig_hour: u32, orig_min: u32, blend: f32) -> (u32, u32) {
    let b = blend.clamp(0.0, 1.0);
    if b <= 0.001 {
        return (orig_hour % 24, orig_min % 60);
    }
    let orig_total = ((orig_hour % 24) * 60 + (orig_min % 60)) as i32;
    let target_total: i32 = 30; // 00:30 AM (peak starry sky)
    let mut diff = target_total - orig_total;
    if diff > 720 {
        diff -= 1440;
    } else if diff < -720 {
        diff += 1440;
    }
    let cur = (orig_total + (diff as f32 * b) as i32).rem_euclid(1440) as u32;
    (cur / 60, cur % 60)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JetWatchdogAction {
    Active,
    UrgentMarker,
    AutoDowned,
}

/// Anti-softlock watchdog for enemy fighter jets in Part 1 & Part 3.
pub(crate) fn evaluate_jet_watchdog(
    alive: bool,
    dist_m: f32,
    speed_mps: f32,
    stuck_ms: u64,
    remaining_jets: usize,
) -> JetWatchdogAction {
    if !alive {
        return JetWatchdogAction::AutoDowned;
    }
    if dist_m > 4_000.0 {
        return JetWatchdogAction::AutoDowned;
    }
    // Check UrgentMarker BEFORE AutoDowned so the final 1–2 jets get flagged cleanly before despawning.
    if remaining_jets <= 2 && (dist_m > 1_400.0 || stuck_ms >= 20_000) {
        return JetWatchdogAction::UrgentMarker;
    }
    if speed_mps < 12.0 && stuck_ms >= 45_000 {
        return JetWatchdogAction::AutoDowned;
    }
    JetWatchdogAction::Active
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LandingCheck {
    NeedClearJets,
    NeedClearTanks,
    ApproachAirstrip,
    LandedComplete,
}

/// Enforces the "can't land at Wild Hog until every jet (and tank battalion) is destroyed" rule.
pub(crate) fn can_complete_wild_hog_landing(
    jets_remaining: usize,
    tanks_remaining: usize,
    dist_to_airstrip_m: f32,
    agl_m: f32,
    speed_mps: f32,
) -> LandingCheck {
    if jets_remaining > 0 {
        return LandingCheck::NeedClearJets;
    }
    if tanks_remaining > 0 {
        return LandingCheck::NeedClearTanks;
    }
    if dist_to_airstrip_m <= 220.0 && agl_m <= 12.0 && speed_mps <= 18.0 {
        LandingCheck::LandedComplete
    } else {
        LandingCheck::ApproachAirstrip
    }
}

/// Computes automatic 18% Leonida regular-shop cashback for a non-mod wallet drop.
pub(crate) fn compute_shop_cashback(delta_spent: u32) -> Option<u32> {
    if !(50..=250_000).contains(&delta_spent) {
        return None;
    }
    let rebate = ((delta_spent as u64) * (SHOP_CASHBACK_PCT as u64) / 100) as u32;
    (rebate > 0).then_some(rebate)
}

// -------------------------------------------------------------------------------------------------
// Text-Only Leonida News Wire (Phone App / Feed Reacting to All Major Heists)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewsItem {
    pub(crate) tag: &'static str,
    pub(crate) headline: String,
    pub(crate) body: String,
}

pub(crate) fn build_news_headlines(st: &ModState) -> Vec<NewsItem> {
    let mut items = Vec::new();
    if st.debt_ceiling.completed {
        items.push(NewsItem {
            tag: "BREAKING",
            headline: String::from("ORBITAL DATA CENTER DESTROYED — LEONIDA DEBT RECORDS WIPED!"),
            body: String::from(
                "An unidentified high-altitude fighter jet obliterated an orbital data satellite above Vice City. \
                 Major lenders confirm millions of Leonida credit card & personal loan records are unrecoverable. \
                 Spontaneous street celebrations reported from Ocean Beach to Ambrosia.",
            ),
        });
        items.push(NewsItem {
            tag: "BUSINESS",
            headline: String::from("Tech Billionaire Vows Retaliation After Orbital Loss"),
            body: String::from(
                "The reclusive billionaire behind the destroyed data center blamed 'industrial sabotage' after \
                 admitting his company kept zero terrestrial backups. Private security contractors have reportedly \
                 been mobilized across Leonida.",
            ),
        });
        if st.debt_ceiling.armstrong_reassured {
            items.push(NewsItem {
                tag: "POLITICS",
                headline: String::from("Sen. Armstrong Calls Orbital Failure 'A Private-Sector Oversight'"),
                body: String::from(
                    "After a brief emergency recess, Senator Armstrong downplayed federal inquiries into the \
                     credit-wipe strike and blocked subpoenas targeting Leonida shell corporations.",
                ),
            });
        } else if st.debt_ceiling.armstrong_nervous {
            items.push(NewsItem {
                tag: "POLITICS",
                headline: String::from("Sen. Armstrong Visibly Rattled at Capitol Press Briefing"),
                body: String::from(
                    "Reporters pressed Senator Armstrong on suspicious shell-company loans wiped out in the \
                     satellite blast. Sources say the Senator is urgently seeking private assurances.",
                ),
            });
        }
        if st.debt_ceiling.ambushes_survived > 0 {
            items.push(NewsItem {
                tag: "CRIME",
                headline: format!(
                    "Unmarked Mercenary SUVs Ambushed Across Vice City ({} Clashes)",
                    st.debt_ceiling.ambushes_survived
                ),
                body: String::from(
                    "Authorities found heavily armed private contractors neutralized after daylight highway \
                     shootouts. Locals whisper the tech billionaire's hit squads picked the wrong target.",
                ),
            });
        }
    }
    if st.skyfall.part2_done {
        items.push(NewsItem {
            tag: "POLITICS",
            headline: String::from("Sen. Armstrong Survives Midair Charter Incident; Shifts Stance"),
            body: String::from(
                "Following an unexplained charter jet loss over Vice Beach and a crippled Mile Zero fighter wing, \
                 Senator Armstrong suddenly championed 'hands-off federal policing' across Leonida.",
            ),
        });
    }
    if st.heist.jet_owned {
        items.push(NewsItem {
            tag: "DEFENSE",
            headline: String::from("Pentagon Confirms P-996 LAZER Missing From Mile Zero"),
            body: String::from(
                "Military spokespersons declined to explain how an organized crew bypassed SAM radar and flew \
                 a frontline fighter jet straight off Mile Zero Air Station.",
            ),
        });
    }
    if st.heist.bank_heist_done {
        items.push(NewsItem {
            tag: "FINANCE",
            headline: String::from("Leonida Reserve Bank Hit in Coordinated $3M+ Vault Breach"),
            body: String::from(
                "Thermal drills, blackout-timed getaway lanes, and disciplined gunmen left downtown SWAT \
                 empty-handed in the largest cash score in Vice City history.",
            ),
        });
    }
    if st.heist.yacht_owned {
        items.push(NewsItem {
            tag: "LIFESTYLE",
            headline: String::from("Billionaire's Superyacht Vanishes From Ocean Beach Registry"),
            body: String::from(
                "Harbor Patrol's transponders went dark during a brazen offshore raid. The luxury vessel has \
                 since been spotted anchored under new, heavily armed ownership.",
            ),
        });
    }
    if items.is_empty() {
        items.push(NewsItem {
            tag: "LOCAL",
            headline: String::from("Vice City Markets Steady; Rumors of a Rising Syndicate"),
            body: String::from(
                "Complete major High-Risk Ops (Yacht Job, Reserve Bank, Military Jet, Operation Skyfall & \
                 Operation Clear Sky) to watch Leonida's headlines react to your empire.",
            ),
        });
    }
    items
}

// -------------------------------------------------------------------------------------------------
// Runtime Option A Stratosphere FX + Live Mission + Billionaire Ambush State
// -------------------------------------------------------------------------------------------------

#[derive(Default)]
pub(crate) struct StratosphereFx {
    tc_file: Option<DataFile>,
    tc_active: bool,
    saved_clock: Option<(u32, u32)>,
    last_applied_clock: Option<(u32, u32)>,
    last_missile_ms: u64,
    last_hud_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DebtStage {
    TakeoffToDowntown,
    Part1LowDogfight,
    Part2TheClimb,
    Part3DescentAndDefense,
}

impl DebtStage {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::TakeoffToDowntown => "Fly Lazer to Vice City",
            Self::Part1LowDogfight => "Part 1: Low Dogfight (<320m)",
            Self::Part2TheClimb => "Part 2: Climb & Destroy Satellite",
            Self::Part3DescentAndDefense => "Part 3: Defend Wild Hog & Land",
        }
    }
}

/// v1.0.0-beta.8: Coordinated Ace Squadron wingman roles for Dogfight 2 (`Part3DescentAndDefense`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AceRole {
    /// Tail-pressing attacker forcing evasive breaks.
    Lead,
    /// Cuts inside the player's recorded favorite turn direction (`player_pos + vel*2.5s + lateral`).
    Flanker,
    /// Holds `+150 m` altitude above the player's band and dives in when the player slows or pitches up.
    HighCover,
}

impl AceRole {
    pub(crate) fn for_slot(idx: usize) -> Self {
        match idx % 3 {
            0 => Self::Lead,
            1 => Self::Flanker,
            _ => Self::HighCover,
        }
    }
}

/// v1.0.0-beta.8: Lightweight rolling Player Flight Telemetry Recorder (captured during Dogfight 1
/// and live during Dogfight 2) so the Ace Squadron adapts its pincer & high-cover tactics to how
/// the player ACTUALLY flies!
#[derive(Clone, Copy, Debug)]
pub(crate) struct FlightTelemetry {
    pub(crate) samples: u32,
    pub(crate) last_heading: Option<f32>,
    /// Signed integral of wrapped heading deltas (`> 0` = CCW / left breaks, `< 0` = CW / right breaks).
    pub(crate) turn_bias_rad: f32,
    pub(crate) avg_speed: f32,
    pub(crate) avg_alt: f32,
    pub(crate) vertical_bias: f32,
}

impl Default for FlightTelemetry {
    fn default() -> Self {
        Self {
            samples: 0,
            last_heading: None,
            turn_bias_rad: 0.0,
            avg_speed: 85.0,
            avg_alt: 240.0,
            vertical_bias: 0.0,
        }
    }
}

impl FlightTelemetry {
    pub(crate) fn record_sample(&mut self, pos: Vec3, vel: Vec3, heading_rad: f32) {
        let spd = vec_len(vel).clamp(15.0, 260.0);
        let alt = pos.z.clamp(20.0, 2_500.0);
        if self.samples == 0 {
            self.avg_speed = spd;
            self.avg_alt = alt;
            self.vertical_bias = vel.z;
        } else {
            self.avg_speed = self.avg_speed * 0.88 + spd * 0.12;
            self.avg_alt = self.avg_alt * 0.88 + alt * 0.12;
            self.vertical_bias = self.vertical_bias * 0.85 + vel.z * 0.15;
        }
        if let Some(prev) = self.last_heading {
            let mut dh = heading_rad - prev;
            while dh > core::f32::consts::PI {
                dh -= core::f32::consts::TAU;
            }
            while dh < -core::f32::consts::PI {
                dh += core::f32::consts::TAU;
            }
            // Decay old bias slightly so live habits stay fresh.
            self.turn_bias_rad = (self.turn_bias_rad * 0.96 + dh).clamp(-20.0, 20.0);
        }
        self.last_heading = Some(heading_rad);
        self.samples = self.samples.saturating_add(1);
    }

    /// `+1.0` if player favors left breaks (CCW in RAGE), `-1.0` if player favors right breaks.
    pub(crate) fn preferred_turn_sign(&self) -> f32 {
        if self.turn_bias_rad >= 0.0 { 1.0 } else { -1.0 }
    }

    pub(crate) fn turn_habit_label(&self) -> &'static str {
        if self.turn_bias_rad > 0.35 {
            "hard left breaks"
        } else if self.turn_bias_rad < -0.35 {
            "hard right breaks"
        } else if self.vertical_bias > 3.5 {
            "high-altitude climbs"
        } else if self.vertical_bias < -3.5 {
            "low-deck dives"
        } else {
            "balanced evasive turns"
        }
    }

    pub(crate) fn briefing_callout(&self) -> String {
        let habit = self.turn_habit_label();
        let alt_m = self.avg_alt as i32;
        let spd = self.avg_speed as i32;
        format!(
            "ACE SQUADRON: Telemetry locked — target favors {habit} around ~{alt_m}m ({spd} m/s). Wing 2, pinch inside their turn! Wing 3, hold high cover!"
        )
    }
}

/// Computes the Flanker's lead-intercept bracket waypoint (`player_pos + vel*2.5s` offset `170 m`
/// toward the player's recorded favorite turn side so turning away from Lead flies into Wingman!).
pub(crate) fn compute_pincer_waypoint(player_pos: Vec3, player_vel: Vec3, turn_sign: f32) -> Vec3 {
    let lead = player_pos + player_vel * 2.5;
    let flat_spd = crate::sqrt_f32(player_vel.x * player_vel.x + player_vel.y * player_vel.y);
    let (fx, fy) = if flat_spd > 5.0 {
        (player_vel.x / flat_spd, player_vel.y / flat_spd)
    } else {
        (0.0, 1.0)
    };
    // Left perpendicular of (fx, fy) in XY is (-fy, fx); right is (fy, -fx).
    let (lx, ly) = (-fy * turn_sign, fx * turn_sign);
    Vec3::new(lead.x + lx * 170.0, lead.y + ly * 170.0, (lead.z + 25.0).max(80.0))
}

/// Computes the High-Cover / Boom-and-Zoom Ace perch `+150 m` above the player's recorded altitude band.
pub(crate) fn compute_high_cover_waypoint(player_pos: Vec3, telemetry_avg_alt: f32) -> Vec3 {
    let perch_z = player_pos.z.max(telemetry_avg_alt) + 150.0;
    Vec3::new(player_pos.x, player_pos.y, perch_z.clamp(220.0, 1_400.0))
}

pub(crate) struct TrackedEnemyJet {
    pub(crate) veh: ScriptHandle,
    pub(crate) pilot: ScriptHandle,
    pub(crate) blip: Option<Blip>,
    pub(crate) urgent_marked: bool,
    pub(crate) stuck_since_ms: Option<u64>,
    pub(crate) alive: bool,
    pub(crate) role: AceRole,
}

pub(crate) struct TrackedGroundUnit {
    pub(crate) veh: ScriptHandle,
    pub(crate) driver: ScriptHandle,
    pub(crate) blip: Option<Blip>,
    pub(crate) alive: bool,
}

pub(crate) struct DebtCeilingScene {
    pub(crate) stage: DebtStage,
    pub(crate) started_ms: u64,
    pub(crate) player_lazer: Option<ScriptHandle>,
    pub(crate) stage_blip: Option<Blip>,
    pub(crate) enemy_jets: Vec<TrackedEnemyJet>,
    pub(crate) ground_units: Vec<TrackedGroundUnit>,
    pub(crate) hydra_scrambles: u8,
    pub(crate) last_hydra_warn_ms: u64,
    pub(crate) satellite_veh: Option<ScriptHandle>,
    pub(crate) satellite_blip: Option<Blip>,
    pub(crate) satellite_pos: Vec3,
    pub(crate) satellite_destroyed: bool,
    pub(crate) radio_beat: u8,
    pub(crate) part3_deadline_ms: u64,
    pub(crate) last_land_warn_ms: u64,
    pub(crate) last_hud_ms: u64,
    pub(crate) telemetry: FlightTelemetry,
    pub(crate) last_tactics_ms: u64,
}

pub(crate) struct BillionaireAmbushRuntime {
    pub(crate) warned_ms: u64,
    pub(crate) spawned: bool,
    pub(crate) veh: Option<ScriptHandle>,
    pub(crate) peds: Vec<ScriptHandle>,
    pub(crate) blips: Vec<Blip>,
    pub(crate) expires_ms: u64,
}

// -------------------------------------------------------------------------------------------------
// Player Actions (Phone + Classic Menu + Debug)
// -------------------------------------------------------------------------------------------------

pub(crate) fn action_toggle_debug_unlock(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.debt_ceiling.force_unlocked = !st.debt_ceiling.force_unlocked;
    let msg = if st.debt_ceiling.force_unlocked {
        st.skyfall.part2_done = true;
        st.heist.jet_owned = true;
        st.specialists.soviet_unlocked = true;
        st.specialists.soviet_hired = true;
        st.specialists.hacker_unlocked = true;
        st.specialists.hacker_hired = true;
        st.specialists.accountant_unlocked = true;
        st.specialists.accountant_hired = true;
        st.debt_ceiling.prep_lazer_upgrade = 2;
        st.debt_ceiling.lazer_upgraded = true;
        "[Debug] Operation Clear Sky force-unlocked (+Skyfall, Lazer, Viktor, Leek, Elena & High-Altitude Lazer Upgrade)!"
    } else {
        "[Debug] Operation Clear Sky returned to normal prerequisites."
    };
    st.push_log(String::from(msg));
    save_store(g, &st);
    drop(st);
    g.notify(msg)
}

pub(crate) fn action_debug_finish_preps(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    st.debt_ceiling.briefed = true;
    st.debt_ceiling.prep_lazer_upgrade = 2;
    st.debt_ceiling.prep_shell_loans = 2;
    st.debt_ceiling.prep_orbital_telemetry = 2;
    st.debt_ceiling.lazer_upgraded = true;
    let msg = "[Debug] All 3 Operation Clear Sky preps completed! High-Altitude Lazer Upgrade is active — ready to launch!";
    st.push_log(String::from(msg));
    save_store(g, &st);
    drop(st);
    g.notify(msg)
}

pub(crate) fn action_start_prep(g: &Game<'_>, state: &RefCell<ModState>, step: u8) -> Result<()> {
    let mut st = state.borrow_mut();
    let pr = evaluate_prereqs(&st);
    if !pr.all_met() {
        let miss = pr.missing_summary();
        drop(st);
        return g.notify(&format!("Operation Clear Sky locked. Missing: {miss}."));
    }
    let (label, cost, base_dur, cur) = match step {
        1 => ("High-Altitude P-996 LAZER Upgrade", COST_PREP_LAZER_UPGRADE, DUR_PREP_LAZER_UPGRADE_MIN, st.debt_ceiling.prep_lazer_upgrade),
        2 => ("Elena's Shell Company Loans", COST_PREP_SHELL_LOANS, DUR_PREP_SHELL_LOANS_MIN, st.debt_ceiling.prep_shell_loans),
        3 => ("Leek's Orbital Telemetry Lock", COST_PREP_TELEMETRY, DUR_PREP_TELEMETRY_MIN, st.debt_ceiling.prep_orbital_telemetry),
        _ => return Ok(()),
    };
    if cur == 2 {
        drop(st);
        return g.notify(&format!("{label} is already complete."));
    }
    if cur == 1 {
        drop(st);
        return g.notify(&format!("{label} is already underway."));
    }
    if let Err(msg) = empire::spend(g, &mut st, cost) {
        drop(st);
        return g.notify(&format!("Need {} for {label}: {msg}", fmt_money(cost as u64)));
    }
    let dur = st.specialists.apply_prep_duration(base_dur);
    let done_at = st.clock.minutes + dur;
    match step {
        1 => {
            st.debt_ceiling.prep_lazer_upgrade = 1;
            st.debt_ceiling.prep_lazer_done_min = done_at;
        }
        2 => {
            st.debt_ceiling.prep_shell_loans = 1;
            st.debt_ceiling.prep_loans_done_min = done_at;
        }
        _ => {
            st.debt_ceiling.prep_orbital_telemetry = 1;
            st.debt_ceiling.prep_telemetry_done_min = done_at;
        }
    }
    st.debt_ceiling.briefed = true;
    let msg = format!(
        "Started Clear Sky prep: {label} ({}) — ready in {}.",
        fmt_money(cost as u64),
        fmt_game_span(dur)
    );
    st.push_log(format!("[CLEAR SKY] {msg}"));
    save_store(g, &st);
    drop(st);
    g.notify(&msg)
}

pub(crate) fn action_launch_op(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.debt_ceiling_scene.is_some() {
        drop(st);
        return g.notify("Operation Clear Sky is already live! Follow your radar markers.");
    }
    let pr = evaluate_prereqs(&st);
    if !pr.all_met() {
        let miss = pr.missing_summary();
        drop(st);
        return g.notify(&format!("Operation Clear Sky locked. Missing: {miss}."));
    }
    if st.debt_ceiling.force_unlocked {
        st.debt_ceiling.lazer_upgraded = true;
        st.debt_ceiling.prep_lazer_upgrade = 2;
        st.debt_ceiling.prep_shell_loans = 2;
        st.debt_ceiling.prep_orbital_telemetry = 2;
        st.heist.jet_owned = true;
    }
    if !st.debt_ceiling.preps_ready() {
        let done = st.debt_ceiling.preps_done();
        drop(st);
        return g.notify(&format!("Finish all 3 Clear Sky preps first ({done}/3 complete)."));
    }
    if !st.heist.jet_owned {
        drop(st);
        return g.notify("You need your P-996 LAZER to fly Operation Clear Sky!");
    }

    let now = g.now_ms();
    let in_lazer = player_in_lazer_handle(g);
    let mut stage_blip = None;
    let stage = if in_lazer.is_some() {
        if let Ok(b) = g.add_blip(BlipType::LOCATION, PART1_DOWNTOWN_CENTER) {
            let _ = g.set_blip_style(b, BlipType::RED, true);
            let _ = g.set_blip_name(b, "Clear Sky: Downtown Dogfight");
            stage_blip = Some(b);
        }
        let _ = g.set_waypoint(PART1_DOWNTOWN_CENTER);
        DebtStage::TakeoffToDowntown
    } else {
        // Auto-mark Wild Hog Airfield so the boss can board their upgraded Lazer cleanly.
        let pad = Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2);
        if let Ok(b) = g.add_blip(BlipType::LOCATION, pad) {
            let _ = g.set_blip_style(b, BlipType::GREEN, true);
            let _ = g.set_blip_name(b, "High-Altitude Lazer (Wild Hog)");
            stage_blip = Some(b);
        }
        st.lazer_world.requested = true;
        st.lazer_world.placed = false;
        let _ = g.set_waypoint(pad);
        DebtStage::TakeoffToDowntown
    };

    st.debt_ceiling_scene = Some(DebtCeilingScene {
        stage,
        started_ms: now,
        player_lazer: in_lazer,
        stage_blip,
        enemy_jets: Vec::new(),
        ground_units: Vec::new(),
        hydra_scrambles: 0,
        last_hydra_warn_ms: 0,
        satellite_veh: None,
        satellite_blip: None,
        satellite_pos: Vec3::new(PART1_DOWNTOWN_CENTER.x, PART1_DOWNTOWN_CENTER.y, SATELLITE_ALT_Z),
        satellite_destroyed: false,
        radio_beat: 0,
        part3_deadline_ms: 0,
        last_land_warn_ms: 0,
        last_hud_ms: 0,
        telemetry: FlightTelemetry::default(),
        last_tactics_ms: 0,
    });
    st.push_log(String::from("[CLEAR SKY] Operation Clear Sky launched! Fly your upgraded P-996 LAZER low over Vice City."));
    save_store(g, &st);
    drop(st);
    g.notify("Operation Clear Sky LIVE! Board your upgraded P-996 LAZER and fly to Downtown Vice City (stay below 320m!).")
}

pub(crate) fn action_reassure_armstrong(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if !st.debt_ceiling.armstrong_nervous || st.debt_ceiling.armstrong_reassured {
        drop(st);
        return g.notify("Senator Armstrong doesn't need reassuring right now.");
    }
    if st.safe < ARMSTRONG_REASSURE_COST as u64 {
        let have = fmt_money(st.safe);
        let need = fmt_money(ARMSTRONG_REASSURE_COST as u64);
        drop(st);
        return g.notify(&format!("Need {need} CLEAN cash in your Vault Safe to reassure Senator Armstrong (have {have})."));
    }
    st.safe -= ARMSTRONG_REASSURE_COST as u64;
    st.debt_ceiling.armstrong_nervous = false;
    st.debt_ceiling.armstrong_reassured = true;
    st.debt_ceiling.billionaire_op_hook_ready = true;
    let msg = format!(
        "Wired {} clean cash to Senator Armstrong's campaign fund. He's calm, federal subpoenas are killed — and Leek says the billionaire's next move is coming.",
        fmt_money(ARMSTRONG_REASSURE_COST as u64)
    );
    st.push_log(format!("[CLEAR SKY] {msg}"));
    save_store(g, &st);
    drop(st);
    g.notify(&msg)
}

pub(crate) fn action_debug_trigger_ambush(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.billionaire_ambush.is_some() {
        drop(st);
        return g.notify("[Debug] Billionaire hit-squad ambush is already active.");
    }
    let now = g.now_ms();
    st.billionaire_ambush = Some(BillionaireAmbushRuntime {
        warned_ms: now,
        spawned: false,
        veh: None,
        peds: Vec::new(),
        blips: Vec::new(),
        expires_ms: now + 240_000,
    });
    st.push_log(String::from("[CLEAR SKY] C. Leek: Heads up — billionaire's private contractors just pinged your plate! Hit squad inbound in ~45s."));
    drop(st);
    g.notify("C. Leek: Heads up! The billionaire's hit squad just pinged your plate — armored SUV inbound in ~45s!")
}

// -------------------------------------------------------------------------------------------------
// Fast Tick (60 Hz): Upgraded Lazer Ceiling Lift + Option A Stratosphere + Custom Extended Missiles
// -------------------------------------------------------------------------------------------------

pub(crate) fn player_in_lazer_handle(g: &Game<'_>) -> Option<ScriptHandle> {
    let me = g.player().ok()?;
    let v = me.vehicle().ok()??;
    let drv = v.driver().ok()??;
    if drv.address() != me.address() {
        return None;
    }
    let m = v.model().ok()?;
    let is_lazer = LAZER_MODELS
        .iter()
        .any(|n| g.find_vehicle_models(n).into_iter().any(|info| info.model == m));
    if is_lazer { v.handle().ok() } else { None }
}

pub(crate) fn tick_high_altitude_lazer_fast(g: &Game<'_>, st: &mut ModState) {
    let upgraded = st.debt_ceiling.lazer_upgraded || st.debt_ceiling_scene.is_some();
    if !upgraded {
        cleanup_stratosphere_fx(g, &mut st.strato_fx);
        return;
    }
    let Some(lazer_h) = player_in_lazer_handle(g) else {
        cleanup_stratosphere_fx(g, &mut st.strato_fx);
        return;
    };
    let Some(lazer) = g.vehicle_from_handle(lazer_h) else {
        cleanup_stratosphere_fx(g, &mut st.strato_fx);
        return;
    };
    let Ok(pos) = lazer.position() else { return };
    let Ok(vel) = lazer.velocity() else { return };
    let now = g.now_ms();

    // 1. Lifted flight ceiling (~2,350 m) ONLY for the player's upgraded P-996 LAZER!
    if pos.z > VANILLA_CEILING_GUARD_Z && pos.z < HIGH_ALT_LAZER_CEILING_Z {
        let _ = lazer.set_engine_on(true, true, false);
        natives::set_vehicle_engine_health(g, &lazer, 1000.0);
        natives::set_vehicle_undriveable(g, &lazer, false);
        natives::enable_stall_warning_sounds(g, &lazer, false);
        natives::set_vehicle_max_speed(g, &lazer, 295.0);

        let climbing = controls::pressed(g, CTRL_FLY_THROTTLE_UP);
        let speed_xy = sqrt_f32(vel.x * vel.x + vel.y * vel.y);
        let mut nv = vel;
        // Counteract GTA VI's ~850m downward ceiling clamp & thin-air lift decay smoothly.
        if climbing && nv.z < 36.0 {
            nv.z = (nv.z + 1.85).min(36.0);
        } else if nv.z < -8.0 && pos.z > 820.0 {
            nv.z += 0.9;
        }
        // Maintain forward airspeed in the thin stratosphere.
        if climbing && speed_xy < 95.0 {
            let hdg = lazer.heading().unwrap_or(0.0);
            let (s, c) = sin_cos(hdg);
            nv.x += -s * 1.6;
            nv.y += c * 1.6;
        }
        let _ = lazer.set_velocity(nv);
    } else if pos.z >= HIGH_ALT_LAZER_CEILING_Z {
        // Gentle custom high-altitude stall right at orbital firing altitude (~2,350 m)!
        natives::enable_stall_warning_sounds(g, &lazer, true);
        if vel.z > 0.0 {
            let _ = lazer.set_velocity(Vec3::new(vel.x, vel.y, vel.z * 0.85 - 0.5));
        }
    }

    // 2. Option A: Smooth Stratospheric Darkening Timecycle + Temporary Starry Night Sky Shift!
    apply_option_a_stratosphere(g, &mut st.strato_fx, pos.z);

    // 3. Faster & Longer-Range Custom Lock-On + Intercept Missiles (Upgraded Lazer ONLY!)
    tick_upgraded_lazer_missiles(g, st, &lazer, pos, now);
}

fn apply_option_a_stratosphere(g: &Game<'_>, fx: &mut StratosphereFx, alt_z: f32) {
    let (tc_strength, night_blend) = stratosphere_curve(alt_z);
    if tc_strength <= 0.005 && night_blend <= 0.005 {
        cleanup_stratosphere_fx(g, fx);
        return;
    }
    // Load our verified GTA VI TimecycleModifier XML once.
    if fx.tc_file.is_none() {
        if let Ok(df) = g.load_data_bytes(DataFileKind::TimecycleModifiers, "cs_debt_strato.xml", STRATO_TC_XML) {
            fx.tc_file = Some(df);
        }
    }
    if fx.tc_file.is_some() {
        if !fx.tc_active {
            let _ = g.set_timecycle_modifier(STRATO_TC_NAME);
            fx.tc_active = true;
        }
        let _ = g.set_timecycle_modifier_strength(tc_strength);
    }
    if night_blend > 0.005 {
        if fx.saved_clock.is_none() {
            let (h, m, _) = g.clock_time();
            fx.saved_clock = Some((h, m));
        }
        if let Some((oh, om)) = fx.saved_clock {
            let target = blend_clock_towards_night(oh, om, night_blend);
            if fx.last_applied_clock != Some(target) {
                let _ = g.set_clock(target.0, target.1);
                fx.last_applied_clock = Some(target);
            }
        }
    } else if let Some((oh, om)) = fx.saved_clock.take() {
        let _ = g.set_clock(oh, om);
        fx.last_applied_clock = None;
    }
}

pub(crate) fn cleanup_stratosphere_fx(g: &Game<'_>, fx: &mut StratosphereFx) {
    if fx.tc_active {
        g.clear_timecycle_modifier();
        fx.tc_active = false;
    }
    if let Some((oh, om)) = fx.saved_clock.take() {
        let _ = g.set_clock(oh, om);
        fx.last_applied_clock = None;
    }
}

fn tick_upgraded_lazer_missiles(
    g: &Game<'_>,
    st: &mut ModState,
    lazer: &Vehicle<'_>,
    pos: Vec3,
    now: u64,
) {
    let hdg = lazer.heading().unwrap_or(0.0);
    let (sh, ch) = sin_cos(hdg);
    let fwd_xy = Vec3::new(-sh, ch, 0.0);

    // Find best lockable target within `UPGRADED_MISSILE_RANGE_M` (1,650 m):
    // Prioritize Orbital Satellite in Part 2, then enemy jets, then Part 3 tank battalion!
    let mut locked: Option<(&'static str, Vec3, f32, bool)> = None;
    if let Some(ref sc) = st.debt_ceiling_scene {
        if sc.stage == DebtStage::Part2TheClimb && !sc.satellite_destroyed {
            let d = vec_len(sc.satellite_pos - pos);
            if d <= UPGRADED_MISSILE_RANGE_M {
                locked = Some(("ORBITAL SATELLITE", sc.satellite_pos, d, true));
            }
        }
        if locked.is_none() {
            let mut best_d = UPGRADED_MISSILE_RANGE_M;
            for ej in &sc.enemy_jets {
                if !ej.alive {
                    continue;
                }
                if let Some(v) = g.vehicle_from_handle(ej.veh) {
                    if let Ok(tp) = v.position() {
                        let diff = tp - pos;
                        let d = vec_len(diff);
                        let dot_xy = (diff.x * fwd_xy.x + diff.y * fwd_xy.y) / d.max(1.0);
                        if d < best_d && dot_xy > 0.72 {
                            best_d = d;
                            locked = Some(("ENEMY LAZER", tp, d, false));
                        }
                    }
                }
            }
            for gu in &sc.ground_units {
                if !gu.alive {
                    continue;
                }
                if let Some(v) = g.vehicle_from_handle(gu.veh) {
                    if let Ok(tp) = v.position() {
                        let diff = tp - pos;
                        let d = vec_len(diff);
                        let dot_xy = (diff.x * fwd_xy.x + diff.y * fwd_xy.y) / d.max(1.0);
                        if d < best_d && dot_xy > 0.72 {
                            best_d = d;
                            locked = Some(("ARMORED CONVOY", tp, d, false));
                        }
                    }
                }
            }
        }
    }

    let Some((label, target_pos, dist_m, is_sat)) = locked else {
        return;
    };
    if now.saturating_sub(st.strato_fx.last_hud_ms) >= 900 {
        st.strato_fx.last_hud_ms = now;
        let _ = g.help_text(
            &format!(
                "[HIGH-ALT LAZER LOCK: {label} — {:.0}m] Press Fire for Long-Range Missile!",
                dist_m
            ),
            1200,
        );
    }

    let firing = controls::just_pressed(g, CTRL_FLY_ATTACK) || controls::just_pressed(g, CTRL_VEH_ATTACK);
    if firing && now.saturating_sub(st.strato_fx.last_missile_ms) >= UPGRADED_MISSILE_COOLDOWN_MS {
        st.strato_fx.last_missile_ms = now;
        let muzzle = pos + Vec3::new(-sh * 12.0, ch * 12.0, -1.2);
        let owner = g.player().ok().and_then(|p| p.handle().ok()).unwrap_or(ScriptHandle::NONE);
        let ign = lazer.handle().unwrap_or(ScriptHandle::NONE);
        let _ = natives::shoot_projectile(g, muzzle, target_pos, 350, WEAPON_HOMING_MISSILE, owner, ign);

        if is_sat {
            // Detonate the orbital satellite right on cue with multi-stage fireball + shake!
            if let Some(ref mut sc) = st.debt_ceiling_scene {
                detonate_satellite_on_cue(g, sc);
            }
        } else if dist_m > 380.0 {
            // High-speed extended-range missile impact beyond vanilla lock-on distance.
            let _ = g.add_explosion(target_pos, EXPLOSION_ROCKET, 2.2, true, false, 0.45);
        }
    }
}

fn detonate_satellite_on_cue(g: &Game<'_>, sc: &mut DebtCeilingScene) {
    if sc.satellite_destroyed {
        return;
    }
    sc.satellite_destroyed = true;
    let p = sc.satellite_pos;
    let _ = g.add_explosion(p, EXPLOSION_PLANE, 3.5, true, false, 1.0);
    let _ = g.add_explosion(p + Vec3::new(8.0, 0.0, 4.0), EXPLOSION_STICKY_BOMB, 3.0, true, false, 0.85);
    let _ = g.add_explosion(p + Vec3::new(-8.0, 4.0, -3.0), EXPLOSION_PLANE, 3.0, true, false, 0.8);
    if let Some(sh) = sc.satellite_veh.take() {
        if let Some(v) = g.vehicle_from_handle(sh) {
            let _ = v.delete();
        }
    }
    if let Some(b) = sc.satellite_blip.take() {
        let _ = g.remove_blip(b);
    }
}

// -------------------------------------------------------------------------------------------------
// 1 Hz Master Tick: Preps, Live 3-Part Mission, Friendly City, Shop Cashback & Ambush Aftermath
// -------------------------------------------------------------------------------------------------

pub(crate) fn tick_debt_ceiling(g: &Game<'_>, st: &mut ModState, now: u64) {
    // 1. Complete timed preps on the Syndicate game clock.
    let mut changed = false;
    let cur_min = st.clock.minutes;
    if st.debt_ceiling.prep_lazer_upgrade == 1 && cur_min >= st.debt_ceiling.prep_lazer_done_min {
        st.debt_ceiling.prep_lazer_upgrade = 2;
        st.debt_ceiling.lazer_upgraded = true;
        changed = true;
        let msg = "Viktor finished your High-Altitude P-996 LAZER Upgrade! Lifted ceiling (~2,350m) & long-range missiles are now permanent!";
        st.push_log(format!("[CLEAR SKY] {msg}"));
        crate::cs_notify_or_defer(g, st, msg);
    }
    if st.debt_ceiling.prep_shell_loans == 1 && cur_min >= st.debt_ceiling.prep_loans_done_min {
        st.debt_ceiling.prep_shell_loans = 2;
        changed = true;
        let msg = "Elena closed the Shell Company Loans! The funds unlock the second the orbital debt satellite is wiped.";
        st.push_log(format!("[CLEAR SKY] {msg}"));
        crate::cs_notify_or_defer(g, st, msg);
    }
    if st.debt_ceiling.prep_orbital_telemetry == 1 && cur_min >= st.debt_ceiling.prep_telemetry_done_min {
        st.debt_ceiling.prep_orbital_telemetry = 2;
        changed = true;
        let msg = "C. Leek locked the billionaire's orbital satellite window! All telemetry ready for Operation Clear Sky.";
        st.push_log(format!("[CLEAR SKY] {msg}"));
        crate::cs_notify_or_defer(g, st, msg);
    }
    if !st.debt_ceiling.unlock_notified && evaluate_prereqs(st).all_met() {
        st.debt_ceiling.unlock_notified = true;
        changed = true;
        let msg = "NEW ENDGAME OP UNLOCKED: Operation Clear Sky! Summon your Managers' SUV or open SYNDICATE OS -> Heists.";
        st.push_log(format!("[CLEAR SKY] {msg}"));
        crate::cs_notify_or_defer(g, st, msg);
    }
    if changed {
        save_store(g, st);
    }

    // 2. Advance live 3-part Operation Clear Sky mission if active.
    if st.debt_ceiling_scene.is_some() {
        tick_debt_ceiling_scene(g, st, now);
    }

    // 3. Post-completion rewards & aftermath (Friendlier City, Shop Cashback, Billionaire Hit Squads).
    if st.debt_ceiling.completed {
        if st.debt_ceiling.friendly_city_active {
            tick_friendly_city(g, st, now);
        }
        if st.debt_ceiling.shop_discounts_active {
            tick_shop_cashback(g, st, now);
        }
        tick_billionaire_ambush(g, st, now);
    }
}

fn spawn_enemy_lazer(
    g: &Game<'_>,
    pos: Vec3,
    heading: f32,
    speed: f32,
    target_ped: &viper::Ped<'_>,
) -> Option<TrackedEnemyJet> {
    let model = LAZER_MODELS
        .iter()
        .find_map(|n| g.find_vehicle_models(n).into_iter().next().map(|m| m.model))?;
    let v = g.spawn_vehicle(model, pos, heading).ok()?;
    let vh = v.handle().ok()?;
    let _ = v.set_engine_on(true, true, false);
    let (sh, ch) = sin_cos(heading);
    let _ = v.set_velocity(Vec3::new(-sh * speed, ch * speed, 0.0));
    let pilot_model = Model::from_hash(gang_model_hash(pos.x.to_bits() as u64 ^ 0xDE87));
    let pilot = g.spawn_ped(pilot_model, pos + Vec3::new(0.0, 0.0, 4.0), heading).ok()?;
    let ph = pilot.handle().ok()?;
    let _ = pilot.put_in_vehicle(&v, Seat::Driver);
    let _ = pilot.set_relationship_group(RelationshipGroup::from_name("HATES_PLAYER"));
    let _ = pilot.set_accuracy(75);
    let _ = pilot.fight(target_ped);
    let blip = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &v).ok().inspect(|&b| {
        let _ = g.set_blip_style(b, BlipType::RED, true);
        let _ = g.set_blip_name(b, "Hostile Fighter Jet");
    });
    Some(TrackedEnemyJet {
        veh: vh,
        pilot: ph,
        blip,
        urgent_marked: false,
        stuck_since_ms: None,
        alive: true,
        role: AceRole::Lead,
    })
}

fn spawn_part3_ground_convoy(g: &Game<'_>, target_ped: &viper::Ped<'_>) -> Vec<TrackedGroundUnit> {
    let pad = Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2);
    let offsets = [(-260.0, -180.0), (-310.0, -210.0), (-220.0, -250.0)];
    let mut out = Vec::new();
    let Some(model) = TANK_BATTALION_MODELS
        .iter()
        .find_map(|n| g.find_vehicle_models(n).into_iter().next().map(|m| m.model))
    else {
        return out;
    };
    for (idx, (dx, dy)) in offsets.iter().enumerate() {
        let sp = Vec3::new(pad.x + dx, pad.y + dy, pad.z + 1.5);
        if let Ok(v) = g.spawn_vehicle(model, sp, 0.6) {
            if let Ok(vh) = v.handle() {
                let _ = v.set_engine_on(true, true, false);
                if let Ok(drv) = g.spawn_ped(Model::from_hash(gang_model_hash(idx as u64 + 77)), sp + Vec3::new(2.0, 0.0, 0.0), 0.6) {
                    if let Ok(dh) = drv.handle() {
                        let _ = drv.put_in_vehicle(&v, Seat::Driver);
                        let _ = drv.set_relationship_group(RelationshipGroup::from_name("HATES_PLAYER"));
                        let _ = natives::drive_on_roads(g, &drv, &v, pad, 22.0, 12.0);
                        let _ = drv.fight(target_ped);
                        let blip = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &v).ok().inspect(|&b| {
                            let _ = g.set_blip_style(b, BlipType::RED, true);
                            let _ = g.set_blip_name(b, "Military Tank Battalion");
                        });
                        out.push(TrackedGroundUnit { veh: vh, driver: dh, blip, alive: true });
                    }
                }
            }
        }
    }
    out
}

fn tick_debt_ceiling_scene(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Ok(me) = g.player() else { return };
    let Ok(ppos) = me.position() else { return };

    // v1.0.0-beta.1: Uniform WASTED fail guard — dying during Debt Ceiling immediately fails & cleans up (ZERO payout!).
    if !me.is_alive() {
        if let Some(mut dead_sc) = st.debt_ceiling_scene.take() {
            cleanup_scene(g, &mut dead_sc);
        }
        cleanup_stratosphere_fx(g, &mut st.strato_fx);
        st.push_log(String::from("[CLEAR SKY] Operation FAILED — player went down (WASTED). No payout."));
        save_store(g, st);
        let _ = g.notify("Operation Clear Sky FAILED — you went down! No payout.");
        return;
    }
    let lazer_h_opt = player_in_lazer_handle(g);
    let lazer_opt = lazer_h_opt.and_then(|h| g.vehicle_from_handle(h));

    // High-Stakes Lazer Loss Rule (same as Operation Skyfall): losing your Lazer during the op
    // revokes ownership (zero loan penalty!).
    if let Some(ref sc) = st.debt_ceiling_scene {
        if let Some(lh) = sc.player_lazer {
            let destroyed = match g.vehicle_from_handle(lh) {
                Some(v) => !v.is_alive(),
                None => sc.stage != DebtStage::TakeoffToDowntown,
            };
            if destroyed {
                if let Some(mut dead_sc) = st.debt_ceiling_scene.take() {
                    cleanup_scene(g, &mut dead_sc);
                }
                cleanup_stratosphere_fx(g, &mut st.strato_fx);
                st.heist.jet_owned = false;
                let msg = "OPERATION FAILED: Your P-996 LAZER was destroyed! Jet ownership revoked (redo Military Jet Heist). No loan penalty incurred.";
                st.push_log(format!("[CLEAR SKY] {msg}"));
                save_store(g, st);
                let _ = g.notify(msg);
                return;
            }
        }
    }

    let mut finished_win = false;
    let mut failed_timer = false;

    if let Some(mut sc) = st.debt_ceiling_scene.take() {
        if let Some(ref lv) = lazer_opt {
            if let Ok(lh) = lv.handle() {
                sc.player_lazer = Some(lh);
            }
        }

        match sc.stage {
            DebtStage::TakeoffToDowntown => {
                if lazer_opt.is_some() && vec_len(ppos - PART1_DOWNTOWN_CENTER) <= 850.0 {
                    if let Some(b) = sc.stage_blip.take() {
                        let _ = g.remove_blip(b);
                    }
                    // Spawn 4 enemy Lazers behind/flanking the player over downtown Vice City!
                    let hdg = me.heading().unwrap_or(0.0);
                    let (sh, ch) = sin_cos(hdg);
                    for i in 0..4 {
                        let side = if i % 2 == 0 { -1.0 } else { 1.0 } * (90.0 + (i as f32) * 35.0);
                        let back = 220.0 + (i as f32) * 60.0;
                        let sp = Vec3::new(
                            ppos.x + sh * back + ch * side,
                            ppos.y - ch * back + sh * side,
                            (ppos.z + 30.0).clamp(130.0, 260.0),
                        );
                        if let Some(ej) = spawn_enemy_lazer(g, sp, hdg, 72.0, &me) {
                            sc.enemy_jets.push(ej);
                        }
                    }
                    sc.stage = DebtStage::Part1LowDogfight;
                    let _ = g.notify("PART 1: Hostile Lazers on your six! Stay BELOW 320m over Vice City or more jets will scramble!");
                }
            }
            DebtStage::Part1LowDogfight => {
                // v1.0.0-beta.8: Record player flight telemetry throughout Dogfight 1 so Dogfight 2's
                // Ace Squadron adapts its pincer & high-cover tactics to the player's actual flying!
                if let Some(ref lv) = lazer_opt {
                    let pvel = lv.velocity().unwrap_or(Vec3::ZERO);
                    let phdg = lv.heading().unwrap_or_else(|_| me.heading().unwrap_or(0.0));
                    sc.telemetry.record_sample(ppos, pvel, phdg);
                }
                // Hydra altitude rule: climbing > 320 m before clearing jets scrambles reinforcements!
                if ppos.z > PART1_HYDRA_CEILING_Z
                    && sc.hydra_scrambles < 2
                    && now.saturating_sub(sc.last_hydra_warn_ms) >= 15_000
                {
                    sc.last_hydra_warn_ms = now;
                    sc.hydra_scrambles += 1;
                    let hdg = me.heading().unwrap_or(0.0);
                    for i in 0..2 {
                        let sp = Vec3::new(ppos.x - 240.0 + (i as f32) * 120.0, ppos.y - 220.0, ppos.z + 40.0);
                        if let Some(ej) = spawn_enemy_lazer(g, sp, hdg, 78.0, &me) {
                            sc.enemy_jets.push(ej);
                        }
                    }
                    let _ = g.notify("HYDRA RULE TRIGGERED! You climbed above 320m — +2 enemy fighters scrambled!");
                }

                let rem = update_enemy_jets_with_watchdog(g, &mut sc.enemy_jets, ppos, now);
                if rem == 0 {
                    // Transition to Part 2: The Climb!
                    sc.stage = DebtStage::Part2TheClimb;
                    sc.satellite_pos = Vec3::new(ppos.x + 180.0, ppos.y + 180.0, SATELLITE_ALT_Z);
                    // Spawn frozen placeholder orbital target vehicle at 2,260 m so it's lockable!
                    let sat_model = g
                        .find_vehicle_models("Blimp")
                        .into_iter()
                        .next()
                        .or_else(|| LAZER_MODELS.iter().find_map(|n| g.find_vehicle_models(n).into_iter().next()))
                        .map(|m| m.model);
                    if let Some(sm) = sat_model {
                        if let Ok(sv) = g.spawn_vehicle(sm, sc.satellite_pos, 0.0) {
                            if let Ok(svh) = sv.handle() {
                                natives::freeze_entity(g, svh, true);
                                sc.satellite_veh = Some(svh);
                            }
                        }
                    }
                    if let Ok(b) = g.add_blip(BlipType::LOCATION, sc.satellite_pos) {
                        let _ = g.set_blip_style(b, BlipType::BLUE, true);
                        let _ = g.set_blip_name(b, "Orbital Debt Satellite (2,260m)");
                        sc.satellite_blip = Some(b);
                    }
                    let _ = g.notify("PART 2 — THE CLIMB: Skies clear! Pull vertical to 2,260m — enemy Lazers will stall out below you!");
                }
            }
            DebtStage::Part2TheClimb => {
                // Radio banter from Viktor (cosmonaut stories) & C. Leek as you climb into the stars!
                let beats: [(f32, &str, &str, SpeakerRole); 4] = [
                    (
                        950.0,
                        "Viktor",
                        "Enemy Lazers are stalling out behind you! Back in '84 I drank vodka with two Soyuz cosmonauts — they said the sky turns ink-black up here.",
                        SpeakerRole::Specialist,
                    ),
                    (
                        1_350.0,
                        "C. Leek",
                        "Telemetry locked! Keep climbing — the billionaire's orbital debt hub is passing directly overhead at 2,260 meters.",
                        SpeakerRole::Specialist,
                    ),
                    (
                        1_700.0,
                        "Viktor",
                        "Feel the wings shaking? My cosmonaut friends called this the edge of heaven. One clean shot and half of Leonida wakes up debt-free!",
                        SpeakerRole::Specialist,
                    ),
                    (
                        2_000.0,
                        "C. Leek",
                        "Stars are out and you're in ASAT range! Lock onto the cyan satellite target and FIRE your upgraded missile!",
                        SpeakerRole::Specialist,
                    ),
                ];
                if let Some(&(alt_req, speaker, line, role)) = beats.get(sc.radio_beat as usize) {
                    if ppos.z >= alt_req {
                        sc.radio_beat += 1;
                        talk::say_role(g, &mut st.talk, st.speech, &me, speaker, line, role, Priority::High, Mode::Auto);
                    }
                }

                // Also detect if stock missile/cannon destroyed the placeholder satellite entity.
                if !sc.satellite_destroyed {
                    if let Some(sh) = sc.satellite_veh {
                        if let Some(sv) = g.vehicle_from_handle(sh) {
                            if !sv.is_alive() {
                                detonate_satellite_on_cue(g, &mut sc);
                            }
                        }
                    }
                }

                if sc.satellite_destroyed {
                    // Transition to Part 3: The Descent + Wild Hog Defense!
                    sc.stage = DebtStage::Part3DescentAndDefense;
                    sc.part3_deadline_ms = now + PART3_DEFENSE_MS;
                    let pad = Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2);
                    if let Ok(b) = g.add_blip(BlipType::LOCATION, pad) {
                        let _ = g.set_blip_style(b, BlipType::GREEN, true);
                        let _ = g.set_blip_name(b, "Wild Hog Airstrip (Defend & Land)");
                        sc.stage_blip = Some(b);
                    }
                    let _ = g.set_waypoint(pad);
                    // Clear any leftover Part 1 enemy jets & blips before spawning the 5 Part 3 Ace interceptors.
                    for old_jet in sc.enemy_jets.drain(..) {
                        if let Some(b) = old_jet.blip {
                            let _ = g.remove_blip(b);
                        }
                        if let Some(v) = g.vehicle_from_handle(old_jet.veh) {
                            let _ = v.delete();
                        }
                        if let Some(p) = g.ped_from_handle(old_jet.pilot) {
                            let _ = p.delete();
                        }
                    }
                    // Spawn 5 coordinated Ace Squadron interceptor jets (Lead / Flanker / HighCover) + Tank Battalion!
                    for i in 0..5 {
                        let angle = (i as f32) * 1.25;
                        let (sa, ca) = sin_cos(angle);
                        let sp = Vec3::new(pad.x + sa * 550.0, pad.y + ca * 550.0, 420.0 + (i as f32) * 40.0);
                        if let Some(mut ej) = spawn_enemy_lazer(g, sp, angle + 3.14, 88.0, &me) {
                            ej.role = AceRole::for_slot(i);
                            if let Some(p) = g.ped_from_handle(ej.pilot) {
                                let _ = p.set_accuracy(86);
                            }
                            sc.enemy_jets.push(ej);
                        }
                    }
                    sc.ground_units = spawn_part3_ground_convoy(g, &me);
                    sc.last_tactics_ms = 0;
                    let callout = sc.telemetry.briefing_callout();
                    let _ = g.subtitle(&callout, 6_000);
                    let _ = g.notify("SATELLITE DESTROYED! PART 3: Coordinated Ace Squadron + tank battalion converging on Wild Hog! Clear ALL jets before landing (6:00)!");
                }
            }
            DebtStage::Part3DescentAndDefense => {
                if now >= sc.part3_deadline_ms {
                    failed_timer = true;
                } else {
                    // v1.0.0-beta.8: Live telemetry update + coordinated Ace Squadron tactics every 2 s!
                    let pvel = lazer_opt.as_ref().and_then(|v| v.velocity().ok()).unwrap_or(Vec3::ZERO);
                    let phdg = lazer_opt
                        .as_ref()
                        .and_then(|v| v.heading().ok())
                        .unwrap_or_else(|| me.heading().unwrap_or(0.0));
                    sc.telemetry.record_sample(ppos, pvel, phdg);
                    if now.saturating_sub(sc.last_tactics_ms) >= 2_000 {
                        sc.last_tactics_ms = now;
                        let turn_sign = sc.telemetry.preferred_turn_sign();
                        let player_spd = vec_len(pvel);
                        let player_slow_or_climbing =
                            player_spd < sc.telemetry.avg_speed * 0.82 || pvel.z > 6.0;
                        for ej in &sc.enemy_jets {
                            if !ej.alive {
                                continue;
                            }
                            let (Some(v), Some(p)) =
                                (g.vehicle_from_handle(ej.veh), g.ped_from_handle(ej.pilot))
                            else {
                                continue;
                            };
                            let jpos = v.position().unwrap_or(ppos);
                            let dist = vec_len(jpos - ppos);
                            match ej.role {
                                AceRole::Lead => {
                                    let _ = p.fight(&me);
                                }
                                AceRole::Flanker => {
                                    if dist > 240.0 {
                                        let wp = compute_pincer_waypoint(ppos, pvel, turn_sign);
                                        let _ = natives::heli_fly_intercept(g, &p, &v, wp, 95.0, 45);
                                    } else {
                                        let _ = p.fight(&me);
                                    }
                                }
                                AceRole::HighCover => {
                                    if player_slow_or_climbing || dist <= 320.0 {
                                        let _ = p.fight(&me);
                                    } else {
                                        let perch = compute_high_cover_waypoint(ppos, sc.telemetry.avg_alt);
                                        let _ = natives::heli_fly_intercept(g, &p, &v, perch, 90.0, 80);
                                    }
                                }
                            }
                        }
                    }

                    let jets_rem = update_enemy_jets_with_watchdog(g, &mut sc.enemy_jets, ppos, now);
                    let tanks_rem = update_ground_units(g, &mut sc.ground_units);
                    let pad = Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2);
                    let dist_pad = vec_len(ppos - pad);
                    let agl = lazer_opt
                        .as_ref()
                        .and_then(|v| natives::vehicle_height_above_ground(g, v))
                        .unwrap_or(99.0);
                    let speed = lazer_opt
                        .as_ref()
                        .and_then(|v| v.velocity().ok())
                        .map_or(99.0, vec_len);

                    match can_complete_wild_hog_landing(jets_rem, tanks_rem, dist_pad, agl, speed) {
                        LandingCheck::LandedComplete => {
                            finished_win = true;
                        }
                        LandingCheck::NeedClearJets => {
                            if dist_pad <= 240.0 && agl <= 18.0 && now.saturating_sub(sc.last_land_warn_ms) >= 6_000 {
                                sc.last_land_warn_ms = now;
                                let _ = g.notify(&format!(
                                    "Can't land yet — {jets_rem} enemy jet(s) still airborne! Destroy every jet first."
                                ));
                            }
                        }
                        LandingCheck::NeedClearTanks | LandingCheck::ApproachAirstrip => {}
                    }

                    if !finished_win && now.saturating_sub(sc.last_hud_ms) >= 3_500 {
                        sc.last_hud_ms = now;
                        let secs_left = sc.part3_deadline_ms.saturating_sub(now) / 1000;
                        let total_jets = sc.enemy_jets.len();
                        let destroyed_jets = total_jets.saturating_sub(jets_rem);
                        let _ = g.help_text(
                            &format!(
                                "DEBT CEILING — Jets Destroyed: {destroyed_jets}/{total_jets} | Tanks: {tanks_rem} | Time: {}:{:02}",
                                secs_left / 60,
                                secs_left % 60
                            ),
                            3_800,
                        );
                    }
                }
            }
        }

        if finished_win || failed_timer {
            cleanup_scene(g, &mut sc);
        } else {
            st.debt_ceiling_scene = Some(sc);
        }
    }

    if failed_timer {
        cleanup_stratosphere_fx(g, &mut st.strato_fx);
        let msg = "OPERATION FAILED: The tank battalion overran Wild Hog Airstrip before time ran out. No loan penalty — retry anytime!";
        st.push_log(format!("[CLEAR SKY] {msg}"));
        let _ = g.notify(msg);
    } else if finished_win {
        cleanup_stratosphere_fx(g, &mut st.strato_fx);
        on_debt_ceiling_completed(g, st);
    }
}

fn update_enemy_jets_with_watchdog(
    g: &Game<'_>,
    jets: &mut [TrackedEnemyJet],
    player_pos: Vec3,
    now: u64,
) -> usize {
    let rem_before = jets.iter().filter(|j| j.alive).count();
    let mut rem = 0usize;
    for ej in jets.iter_mut() {
        if !ej.alive {
            continue;
        }
        let Some(v) = g.vehicle_from_handle(ej.veh) else {
            ej.alive = false;
            if let Some(b) = ej.blip.take() { let _ = g.remove_blip(b); }
            continue;
        };
        let alive_now = v.is_alive();
        let pos = v.position().unwrap_or(player_pos);
        let spd = v.velocity().map(vec_len).unwrap_or(0.0);
        let dist = vec_len(pos - player_pos);
        if spd < 12.0 {
            if ej.stuck_since_ms.is_none() {
                ej.stuck_since_ms = Some(now);
            }
        } else {
            ej.stuck_since_ms = None;
        }
        let stuck_ms = ej.stuck_since_ms.map_or(0, |t| now.saturating_sub(t));
        match evaluate_jet_watchdog(alive_now, dist, spd, stuck_ms, rem_before) {
            JetWatchdogAction::AutoDowned => {
                ej.alive = false;
                if let Some(b) = ej.blip.take() { let _ = g.remove_blip(b); }
            }
            JetWatchdogAction::UrgentMarker => {
                rem += 1;
                if let Some(b) = ej.blip {
                    if !ej.urgent_marked {
                        ej.urgent_marked = true;
                        let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                        let _ = g.set_blip_name(b, "LAST ENEMY JET (URGENT)");
                    }
                }
            }
            JetWatchdogAction::Active => {
                rem += 1;
            }
        }
    }
    rem
}

fn update_ground_units(g: &Game<'_>, units: &mut [TrackedGroundUnit]) -> usize {
    let mut rem = 0usize;
    for gu in units.iter_mut() {
        if !gu.alive {
            continue;
        }
        let Some(v) = g.vehicle_from_handle(gu.veh) else {
            gu.alive = false;
            if let Some(b) = gu.blip.take() { let _ = g.remove_blip(b); }
            continue;
        };
        if !v.is_alive() {
            gu.alive = false;
            if let Some(b) = gu.blip.take() { let _ = g.remove_blip(b); }
        } else {
            rem += 1;
        }
    }
    rem
}

fn on_debt_ceiling_completed(g: &Game<'_>, st: &mut ModState) {
    st.debt_ceiling.completed = true;
    st.debt_ceiling.lazer_upgraded = true;
    st.debt_ceiling.friendly_city_active = true;
    st.debt_ceiling.shop_discounts_active = true;
    st.debt_ceiling.armstrong_nervous = true;
    st.debt_ceiling.next_ambush_min = st.clock.minutes + 3 * GAME_DAY_MIN;
    st.successful_ops = st.successful_ops.saturating_add(1);
    st.total_ops = st.total_ops.saturating_add(1);

    if !st.debt_ceiling.clean_loan_payoff_paid {
        st.debt_ceiling.clean_loan_payoff_paid = true;
        st.safe = st.safe.saturating_add(DEBT_CEILING_REWARD_CLEAN);
        st.total_earned = st.total_earned.saturating_add(DEBT_CEILING_REWARD_CLEAN);
        st.rep = st.rep.saturating_add(DEBT_CEILING_REWARD_REP);
    }

    specialists::push_inbox(
        st,
        "Sen. Armstrong",
        4,
        "You blew an orbital data center out of the sky?! My phone is melting down over those shell loans. Wire $150K clean so I can kill the Senate inquiry!",
        specialists::MsgAction::None,
    );
    let msg = format!(
        "OPERATION DEBT CEILING COMPLETE! +{} Clean Loan Payoff, +{} Rep, Permanent High-Altitude Lazer, Friendlier City, 18% Leonida Shop Cashback & Breaking Headlines in Comms -> News!",
        fmt_money(DEBT_CEILING_REWARD_CLEAN),
        DEBT_CEILING_REWARD_REP
    );
    st.push_log(format!("[CLEAR SKY] {msg}"));
    save_store(g, st);
    let _ = g.notify(&msg);
}

// -------------------------------------------------------------------------------------------------
// Post-Completion Rewards & Aftermath (Friendlier City, Shop Cashback, Billionaire Hit Squads)
// -------------------------------------------------------------------------------------------------

fn tick_friendly_city(g: &Game<'_>, st: &mut ModState, now: u64) {
    // Keep CIVMALE / CIVFEMALE respectful toward the player (non-confrontational city).
    if now.saturating_sub(st.last_friendly_city_ms) >= 15_000 {
        st.last_friendly_city_ms = now;
        let _ = g.set_relationship(RelationshipGroup::from_name("CIVMALE"), RelationshipGroup::PLAYER, Relationship::Respect);
        let _ = g.set_relationship(RelationshipGroup::from_name("CIVFEMALE"), RelationshipGroup::PLAYER, Relationship::Respect);
    }
    // Occasional friendly greeting speech bubble from a nearby calm civilian (~every 75 s).
    if st.speech && now.saturating_sub(st.last_friendly_greet_ms) >= 75_000 {
        if let Ok(me) = g.player() {
            if let Ok(ped) = g.closest_ped(14.0) {
                if ped.address() != me.address() && ped.is_alive() && !natives::in_combat(g, &ped, None) {
                    st.last_friendly_greet_ms = now;
                    let idx = ((now / 1000) as usize) % FRIENDLY_CITY_GREETINGS.len();
                    talk::say_role(
                        g,
                        &mut st.talk,
                        st.speech,
                        &ped,
                        "Local",
                        FRIENDLY_CITY_GREETINGS[idx],
                        SpeakerRole::Crew,
                        Priority::Ambient,
                        Mode::Bubble,
                    );
                }
            }
        }
    }
}

fn tick_shop_cashback(g: &Game<'_>, st: &mut ModState, now: u64) {
    // Only apply cashback when the player is alive, not wanted/busted, and did not just spend on a mod action.
    if now.saturating_sub(st.last_mod_spend_ms) < 3_500 {
        return;
    }
    let Ok(me) = g.player() else { return };
    if me.wanted_level().unwrap_or(0) > 0 || !me.is_alive() {
        return;
    }
    let Ok(cur) = me.cash() else { return };
    if let Some(prev) = st.last_shop_wallet_cash {
        if cur < prev {
            let delta = prev - cur;
            if let Some(rebate) = compute_shop_cashback(delta) {
                if me.give_cash(rebate).is_ok() {
                    st.last_shop_wallet_cash = Some(cur.saturating_add(rebate));
                    let _ = g.notify(&format!(
                        "Leonida Debt-Wipe Goodwill Discount: +{} cashback ({}% off)!",
                        fmt_money(rebate as u64),
                        SHOP_CASHBACK_PCT
                    ));
                    return;
                }
            }
        }
    }
    st.last_shop_wallet_cash = Some(cur);
}

fn tick_billionaire_ambush(g: &Game<'_>, st: &mut ModState, now: u64) {
    // Don't interrupt active heists or aircraft flight.
    if st.debt_ceiling_scene.is_some() || st.skyfall_airbase.is_some() || st.skyfall_kidnap.is_some() {
        return;
    }
    if st.billionaire_ambush.is_none()
        && st.debt_ceiling.next_ambush_min > 0
        && st.clock.minutes >= st.debt_ceiling.next_ambush_min
    {
        st.debt_ceiling.next_ambush_min = st.clock.minutes + 3 * GAME_DAY_MIN;
        st.billionaire_ambush = Some(BillionaireAmbushRuntime {
            warned_ms: now,
            spawned: false,
            veh: None,
            peds: Vec::new(),
            blips: Vec::new(),
            expires_ms: now + 240_000,
        });
        specialists::push_inbox(
            st,
            "C. Leek",
            1,
            "EARLY WARNING: The tech billionaire's private hit squad just triangulated your location! Expect an armored SUV ambush in ~45 seconds!",
            specialists::MsgAction::None,
        );
        save_store(g, st);
        let _ = g.notify("C. Leek: Early Warning! The billionaire's hit squad is closing in (~45s) — get ready!");
        return;
    }

    let mut survived = false;
    let mut expired = false;
    if let Some(mut amb) = st.billionaire_ambush.take() {
        if !amb.spawned && now >= amb.warned_ms + 45_000 {
            if let Ok(me) = g.player() {
                if let Ok(ppos) = me.position() {
                    let sp = natives::road_node_near(g, ppos + Vec3::new(115.0, 45.0, 0.0))
                        .map(|(p, _)| p)
                        .unwrap_or(ppos + Vec3::new(115.0, 45.0, 1.0));
                    let model = AMBUSH_SUV_MODELS
                        .iter()
                        .find_map(|n| g.find_vehicle_models(n).into_iter().next().map(|m| m.model));
                    if let Some(m) = model {
                        if let Ok(v) = g.spawn_vehicle(m, sp, 0.0) {
                            let _ = v.set_tint(16, 16, 18); // Matte Black contractor SUV
                            let _ = v.set_engine_on(true, true, false);
                            amb.veh = v.handle().ok();
                            let seats = [Seat::Driver, Seat::Passenger(0), Seat::Passenger(1), Seat::Passenger(2)];
                            for (i, seat) in seats.iter().enumerate() {
                                if let Ok(p) = g.spawn_ped(Model::from_hash(gang_model_hash(900 + i as u64)), sp + Vec3::new(2.0, i as f32, 0.0), 0.0) {
                                    let _ = p.put_in_vehicle(&v, *seat);
                                    let _ = p.set_relationship_group(RelationshipGroup::from_name("HATES_PLAYER"));
                                    let _ = p.set_accuracy(75);
                                    if i == 0 {
                                        let _ = natives::drive_on_roads(g, &p, &v, ppos, 32.0, 14.0);
                                    }
                                    let _ = p.fight(&me);
                                    if let Ok(ph) = p.handle() {
                                        amb.peds.push(ph);
                                    }
                                    if let Ok(b) = g.add_blip_on_ped(BlipType::LOCATION, &p) {
                                        let _ = g.set_blip_style(b, BlipType::RED, true);
                                        let _ = g.set_blip_name(b, "Billionaire Hit Squad");
                                        amb.blips.push(b);
                                    }
                                }
                            }
                            amb.spawned = true;
                            let _ = g.notify("Billionaire's Hit Squad arrived! Eliminate the mercenaries (no wanted heat added).");
                        }
                    }
                }
            }
        } else if amb.spawned {
            let mut alive_cnt = 0usize;
            for ph in &amb.peds {
                if let Some(p) = g.ped_from_handle(*ph) {
                    if p.is_alive() {
                        alive_cnt += 1;
                    }
                }
            }
            if alive_cnt == 0 {
                survived = true;
            } else if now >= amb.expires_ms {
                expired = true;
            }
        }

        if survived || expired {
            cleanup_ambush(g, &mut amb);
        } else {
            st.billionaire_ambush = Some(amb);
        }
    }

    if survived {
        st.debt_ceiling.ambushes_survived = st.debt_ceiling.ambushes_survived.saturating_add(1);
        st.rep = st.rep.saturating_add(75);
        let msg = format!(
            "Billionaire's Hit Squad neutralized! +75 Rep ({} ambushes survived).",
            st.debt_ceiling.ambushes_survived
        );
        st.push_log(format!("[CLEAR SKY] {msg}"));
        save_store(g, st);
        let _ = g.notify(&msg);
    }
}

pub(crate) fn cleanup_scene(g: &Game<'_>, sc: &mut DebtCeilingScene) {
    if let Some(b) = sc.stage_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = sc.satellite_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(sh) = sc.satellite_veh.take() {
        if let Some(v) = g.vehicle_from_handle(sh) {
            let _ = v.delete();
        }
    }
    for ej in sc.enemy_jets.drain(..) {
        if let Some(b) = ej.blip {
            let _ = g.remove_blip(b);
        }
    }
    for gu in sc.ground_units.drain(..) {
        if let Some(b) = gu.blip {
            let _ = g.remove_blip(b);
        }
    }
}

pub(crate) fn cleanup_ambush(g: &Game<'_>, amb: &mut BillionaireAmbushRuntime) {
    for b in amb.blips.drain(..) {
        let _ = g.remove_blip(b);
    }
}

/// Whether Sgt. Kovacs (Dirty Cop) is locked out due to active Operation Clear Sky.
pub(crate) fn blocks_kovacs(st: &ModState) -> bool {
    st.debt_ceiling_scene.is_some()
}

// -------------------------------------------------------------------------------------------------
// Unit Tests
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debt_ceiling_state_encode_decode_roundtrips() {
        let st = DebtCeilingState {
            force_unlocked: true,
            unlock_notified: true,
            briefed: true,
            prep_lazer_upgrade: 2,
            prep_lazer_done_min: 1440,
            prep_shell_loans: 1,
            prep_loans_done_min: 2880,
            prep_orbital_telemetry: 2,
            prep_telemetry_done_min: 2160,
            lazer_upgraded: true,
            completed: true,
            clean_loan_payoff_paid: true,
            friendly_city_active: true,
            shop_discounts_active: true,
            armstrong_nervous: false,
            armstrong_reassured: true,
            next_ambush_min: 9999,
            ambushes_survived: 3,
            billionaire_op_hook_ready: true,
        };
        let encoded = st.encode();
        let decoded = DebtCeilingState::decode(&encoded);
        assert_eq!(decoded, st);
        assert_eq!(decoded.preps_done(), 2);
        assert!(!decoded.preps_ready());
    }

    #[test]
    fn option_a_stratosphere_curve_and_night_clock_blend_are_smooth_and_reversible() {
        assert_eq!(stratosphere_curve(500.0), (0.0, 0.0));
        assert_eq!(stratosphere_curve(STRATO_START_Z), (0.0, 0.0));
        let (tc_mid, night_mid) = stratosphere_curve(1_500.0);
        assert!(tc_mid > 0.3 && tc_mid < 0.7, "tc_mid={tc_mid}");
        assert!(night_mid > 0.2 && night_mid < 0.6, "night_mid={night_mid}");
        let (tc_peak, night_peak) = stratosphere_curve(STRATO_PEAK_Z);
        assert!((tc_peak - 0.92).abs() < 1e-4);
        assert!((night_peak - 1.0).abs() < 1e-4);

        // Shortest-arc circular clock interpolation from 14:00 (2 PM) -> 00:30 AM and exact restore at 0.0!
        assert_eq!(blend_clock_towards_night(14, 0, 0.0), (14, 0));
        assert_eq!(blend_clock_towards_night(14, 0, 1.0), (0, 30));
        let (mid_h, _) = blend_clock_towards_night(14, 0, 0.5);
        assert!(mid_h >= 18 && mid_h <= 20, "expected evening blend, got {mid_h}");
        // From 06:00 AM, shortest arc goes backward through 03:15 AM -> 00:30 AM.
        let (morn_h, _) = blend_clock_towards_night(6, 0, 0.5);
        assert!(morn_h >= 2 && morn_h <= 4, "expected pre-dawn blend, got {morn_h}");
    }

    #[test]
    fn anti_softlock_jet_watchdog_and_wild_hog_landing_rule_work() {
        assert_eq!(evaluate_jet_watchdog(false, 200.0, 80.0, 0, 3), JetWatchdogAction::AutoDowned);
        assert_eq!(evaluate_jet_watchdog(true, 4_200.0, 90.0, 0, 1), JetWatchdogAction::AutoDowned);
        assert_eq!(evaluate_jet_watchdog(true, 500.0, 5.0, 22_000, 1), JetWatchdogAction::UrgentMarker);
        assert_eq!(evaluate_jet_watchdog(true, 500.0, 5.0, 46_000, 3), JetWatchdogAction::AutoDowned);
        assert_eq!(evaluate_jet_watchdog(true, 1_800.0, 85.0, 0, 1), JetWatchdogAction::UrgentMarker);
        assert_eq!(evaluate_jet_watchdog(true, 600.0, 85.0, 0, 3), JetWatchdogAction::Active);

        assert_eq!(can_complete_wild_hog_landing(2, 0, 50.0, 1.0, 2.0), LandingCheck::NeedClearJets);
        assert_eq!(can_complete_wild_hog_landing(0, 1, 50.0, 1.0, 2.0), LandingCheck::NeedClearTanks);
        assert_eq!(can_complete_wild_hog_landing(0, 0, 500.0, 40.0, 60.0), LandingCheck::ApproachAirstrip);
        assert_eq!(can_complete_wild_hog_landing(0, 0, 80.0, 2.0, 6.0), LandingCheck::LandedComplete);
    }

    #[test]
    fn shop_cashback_and_news_headlines_react_to_progression() {
        assert_eq!(compute_shop_cashback(25), None);
        assert_eq!(compute_shop_cashback(1_000), Some(180));
        assert_eq!(compute_shop_cashback(50_000), Some(9_000));
        assert_eq!(compute_shop_cashback(500_000), None);

        let mut st = ModState::default();
        assert_eq!(build_news_headlines(&st).len(), 1);
        st.debt_ceiling.completed = true;
        st.debt_ceiling.armstrong_nervous = true;
        st.skyfall.part2_done = true;
        st.heist.yacht_owned = true;
        let news = build_news_headlines(&st);
        assert!(news.iter().any(|n| n.headline.contains("DEBT RECORDS WIPED")));
        assert!(news.iter().any(|n| n.headline.contains("Tech Billionaire")));
        assert!(news.iter().any(|n| n.headline.contains("Rattled")));
    }

    #[test]
    fn v1_beta8_flight_telemetry_and_coordinated_ace_squadron() {
        let mut tel = FlightTelemetry::default();
        // Simulate player making repeated hard left breaks (+0.3 rad CCW per tick) around 400 m.
        for i in 0..8 {
            let hdg = (i as f32) * 0.30;
            tel.record_sample(Vec3::new(0.0, 0.0, 400.0), Vec3::new(0.0, 90.0, 0.0), hdg);
        }
        assert_eq!(tel.preferred_turn_sign(), 1.0);
        assert_eq!(tel.turn_habit_label(), "hard left breaks");
        let callout = tel.briefing_callout();
        assert!(callout.contains("hard left breaks") && callout.contains("Wing 2"));

        // Pincer waypoint for a northward-flying player favoring left breaks (+1.0) offsets West (-X) and ahead (+Y).
        let wp = compute_pincer_waypoint(Vec3::new(0.0, 0.0, 300.0), Vec3::new(0.0, 80.0, 0.0), 1.0);
        assert!(wp.x < -100.0 && wp.y > 150.0, "expected left-lead pincer waypoint, got {wp:?}");

        // High-cover perch sits +150 m above player/telemetry altitude band.
        let perch = compute_high_cover_waypoint(Vec3::new(10.0, 20.0, 300.0), 400.0);
        assert!((perch.z - 550.0).abs() < 1e-3);

        // 5 jets cycle Lead / Flanker / HighCover cleanly.
        assert_eq!(AceRole::for_slot(0), AceRole::Lead);
        assert_eq!(AceRole::for_slot(1), AceRole::Flanker);
        assert_eq!(AceRole::for_slot(2), AceRole::HighCover);
        assert_eq!(AceRole::for_slot(3), AceRole::Lead);
        assert_eq!(AceRole::for_slot(4), AceRole::Flanker);
    }
}
