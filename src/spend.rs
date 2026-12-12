//! v0.3.8: Spend Millions. The jobs pay out a lot, so the money buys safety, status, a visible
//! trophy or the end of a problem, never more money:
//!
//! - **Security detail** (4 tiers): hired bodyguards who follow the boss, ride along and fight
//!   for them (the backup follower code). Trained tiers add their own aimed shots through the
//!   weapon (`Ped::fire_round_at`), the Perimeter team takes posts around the boss when they
//!   stop, and Overwatch sends an armed helicopter when a threat appears: it hovers over the
//!   boss and its gunner aims (`Ped::aim_at`) and fires at whoever attacks them.
//! - **The Tower** (3 tiers): a downtown high-rise. Owned means a permanent map blip, a waypoint
//!   on request, no wanted level inside its area, morale while the boss is there; the Helipad tier
//!   keeps a gang helicopter with its pilot on the roof; the Boss Floor tier posts guards at the
//!   door and the managers come to meet the boss there.
//! - **Family fund**: a monthly program that scales with the crew. It raises the morale floor,
//!   halves the betrayal chance and pays half of every bail.
//! - **Funerals** for fallen veterans and an **all-night party**: morale.
//!
//! Morale (0-100) is new in this version: jobs, losses, bills and the things above move it; it
//! adds or takes up to 5 points of job odds, and at low morale a soldier may walk off after a job.
//! Upkeep is billed every game week from the Syndicate Safe, then the wallet; an unpaid bill stands
//! the security detail down and switches the Tower's and the fund's perks off until it is paid.

use super::*;

use crate::empire::{approx_cos, approx_sin, backup_weapon, garage_model, spend as pay, Delivery, DeliveryStage};
use crate::natives;
use viper::speech::{Mode, Priority};

pub(crate) const DAY_MIN: u64 = 24 * 60;
pub(crate) const WEEK_MIN: u64 = 7 * DAY_MIN;

// -------------------------------------------------------------------------------------------------
// Security detail (pure)
// -------------------------------------------------------------------------------------------------

pub(crate) struct SecurityTier {
    pub(crate) name: &'static str,
    /// Price of buying this tier (from the one below).
    pub(crate) price: u32,
    /// Upkeep per game week while the detail is on duty.
    pub(crate) weekly: u32,
    pub(crate) guards: usize,
    /// Training: accuracy, toughness and how often they put their own aimed shots in.
    pub(crate) skill: u8,
    pub(crate) blurb: &'static str,
}

pub(crate) const SECURITY: [SecurityTier; 4] = [
    SecurityTier {
        name: "Bodyguards",
        price: 250_000,
        weekly: 15_000,
        guards: 2,
        skill: 1,
        blurb: "2 armed bodyguards follow you, ride with you and fight for you.",
    },
    SecurityTier {
        name: "Close protection",
        price: 750_000,
        weekly: 40_000,
        guards: 3,
        skill: 2,
        blurb: "3 trained guards: tougher, better shots, and they fire aimed rounds of their own.",
    },
    SecurityTier {
        name: "Perimeter team",
        price: 2_000_000,
        weekly: 90_000,
        guards: 4,
        skill: 3,
        blurb: "4 elite guards. When you stop they take posts around you, facing out.",
    },
    SecurityTier {
        name: "Overwatch",
        price: 5_000_000,
        weekly: 200_000,
        guards: 4,
        skill: 3,
        blurb: "Perimeter team plus an armed helicopter: when you're attacked or wanted (2+ stars) it flies in, hovers over you and its gunner engages.",
    },
];

pub(crate) fn security_tier(tier: u8) -> Option<&'static SecurityTier> {
    (tier as usize).checked_sub(1).and_then(|i| SECURITY.get(i))
}

pub(crate) fn security_name(tier: u8) -> &'static str {
    security_tier(tier).map_or("None", |t| t.name)
}

/// The guards' accuracy (percent) for a training level.
pub(crate) fn guard_accuracy(skill: u8) -> u32 {
    45 + skill as u32 * 13
}

/// The guards' health for a training level (a street soldier has the game's 200).
pub(crate) fn guard_health(skill: u8) -> i32 {
    200 + skill as i32 * 100
}

/// Milliseconds between a trained guard's own aimed rounds while fighting (None: untrained).
pub(crate) fn guard_shot_gap_ms(skill: u8) -> Option<u64> {
    match skill {
        0 | 1 => None,
        2 => Some(900),
        _ => Some(550),
    }
}

// -------------------------------------------------------------------------------------------------
// The Tower (pure)
// -------------------------------------------------------------------------------------------------

pub(crate) struct TowerTier {
    pub(crate) name: &'static str,
    pub(crate) price: u32,
    pub(crate) weekly: u32,
    pub(crate) blurb: &'static str,
}

pub(crate) const TOWER: [TowerTier; 3] = [
    TowerTier {
        name: "Penthouse",
        price: 3_000_000,
        weekly: 60_000,
        blurb: "Your HQ: a map blip, no wanted level in its area, morale while you're there, and an elevator to the roof.",
    },
    TowerTier {
        name: "Helipad",
        price: 2_000_000,
        weekly: 40_000,
        blurb: "A gang helicopter and its pilot wait on the roof. Get in the back with a waypoint set and they fly you there.",
    },
    TowerTier {
        name: "Boss Floor",
        price: 4_000_000,
        weekly: 80_000,
        blurb: "Guards at the door, your managers meet you there, more morale per hour and +10 on the morale floor.",
    },
];

pub(crate) const TOWER_MAX: u8 = TOWER.len() as u8;

pub(crate) fn tower_name(tier: u8) -> &'static str {
    (tier as usize).checked_sub(1).and_then(|i| TOWER.get(i)).map_or("Not owned", |t| t.name)
}

/// Weekly upkeep of every Tower tier owned (they add up).
pub(crate) fn tower_weekly(tier: u8) -> u32 {
    TOWER.iter().take(tier as usize).map(|t| t.weekly).sum()
}

/// Where the Tower stands (measured in game, see `TOWER_SITE`).
pub(crate) struct TowerSite {
    pub(crate) name: &'static str,
    /// The street door, on the ground (x, y, z) and the way out of it.
    pub(crate) door: (f32, f32, f32),
    pub(crate) door_heading: f32,
    /// The middle of the flat roof where the helicopter waits.
    pub(crate) pad: (f32, f32, f32),
    /// The roof spot the elevator lets the boss out at (a few metres from the pad).
    pub(crate) roof_exit: (f32, f32, f32),
    /// Flat radius of "inside the Tower's area" around the door.
    pub(crate) radius: f32,
}

pub(crate) const TOWER_SITE: TowerSite = TowerSite {
    name: "Syndicate Tower",
    door: (0.0, 0.0, 0.0),
    door_heading: 0.0,
    pad: (0.0, 0.0, 0.0),
    roof_exit: (0.0, 0.0, 0.0),
    radius: 70.0,
};

/// Whether `(x, y)` is in the Tower's area (flat distance from the door, or under the roof).
pub(crate) fn in_tower_area(site: &TowerSite, x: f32, y: f32) -> bool {
    let near = |c: (f32, f32, f32)| {
        let (dx, dy) = (x - c.0, y - c.1);
        dx * dx + dy * dy <= site.radius * site.radius
    };
    near(site.door) || near(site.pad)
}

// -------------------------------------------------------------------------------------------------
// Family fund, morale, betrayal, funerals, parties (pure)
// -------------------------------------------------------------------------------------------------

/// The family fund's monthly cost for a crew of `crew`: healthcare, housing and a legal fund.
pub(crate) fn family_fund_monthly(crew: usize) -> u32 {
    25_000 + 4_000 * crew as u32
}

/// Billed weekly: a quarter of the month.
pub(crate) fn family_fund_weekly(crew: usize) -> u32 {
    family_fund_monthly(crew) / 4
}

pub(crate) const MORALE_START: u8 = 60;
/// Where morale drifts back to, a few points a day.
pub(crate) const MORALE_REST: u8 = 55;
const MORALE_DRIFT_PER_DAY: u8 = 3;

/// Morale never falls below this.
pub(crate) fn morale_floor(h: &Holdings) -> u8 {
    let mut f = 10;
    if h.fund_active() {
        f += 35;
    }
    if h.tower >= 3 && h.unpaid == 0 {
        f += 10;
    }
    f
}

/// Job odds from morale: -5 at 0, 0 at 50, +5 at 100 (percentage points).
pub(crate) fn morale_odds_bonus(morale: u8) -> i32 {
    (morale.min(100) as i32 - 50) / 10
}

/// Chance (percent) that a soldier walks off after a job: none from 60 morale up, then a point
/// per 4 below (15% at 0). The family fund halves it.
pub(crate) fn betrayal_chance_pct(morale: u8, fund: bool) -> u32 {
    let base = (60i32 - morale.min(100) as i32).max(0) as u32 / 4;
    if fund {
        base / 2
    } else {
        base
    }
}

/// Bail with the family fund's legal fund (half).
pub(crate) fn bail_with_fund(cost: u32, fund: bool) -> u32 {
    if fund {
        cost / 2
    } else {
        cost
    }
}

/// Morale moved by `delta`, kept between the floor and 100.
pub(crate) fn morale_after(morale: u8, delta: i32, floor: u8) -> u8 {
    (morale as i32 + delta).clamp(floor.min(100) as i32, 100) as u8
}

/// A day's drift toward `MORALE_REST` (then the floor).
pub(crate) fn morale_drift(morale: u8, floor: u8) -> u8 {
    let m = if morale > MORALE_REST {
        morale.saturating_sub(MORALE_DRIFT_PER_DAY).max(MORALE_REST)
    } else {
        morale.saturating_add(MORALE_DRIFT_PER_DAY).min(MORALE_REST)
    };
    m.max(floor).min(100)
}

/// A soldier is mourned with a funeral when they were a veteran: elite or 3+ jobs.
pub(crate) fn is_veteran(elite: bool, missions_done: u16) -> bool {
    elite || missions_done >= 3
}

pub(crate) const FUNERALS: [(&str, u32, i32); 3] = [
    ("Simple burial", 50_000, 8),
    ("Church service", 150_000, 15),
    ("Procession", 400_000, 25),
];

/// The all-night party: price for a crew of `crew`, morale +30, once a game day.
pub(crate) fn party_price(crew: usize) -> u32 {
    100_000 + 5_000 * crew as u32
}
pub(crate) const PARTY_MORALE: i32 = 30;

/// Morale per game hour at the Tower (more with the Boss Floor).
pub(crate) fn tower_morale_per_hour(tier: u8) -> i32 {
    match tier {
        0 => 0,
        1 | 2 => 2,
        _ => 4,
    }
}

// -------------------------------------------------------------------------------------------------
// What's owned (saved)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Holdings {
    pub(crate) security: u8,
    pub(crate) security_on: bool,
    pub(crate) tower: u8,
    pub(crate) fund_on: bool,
    pub(crate) morale: u8,
    /// Game minute of the next weekly bill (0: nothing billed yet).
    pub(crate) next_bill_min: u64,
    /// Overdue bills. While any are unpaid the services stand down.
    pub(crate) unpaid: u32,
    pub(crate) last_party_min: u64,
    /// Game minute the last daily drift ran.
    pub(crate) last_day_min: u64,
    /// Fallen veterans waiting for a funeral (oldest first, at most 6).
    pub(crate) fallen: Vec<String>,
}

impl Default for Holdings {
    fn default() -> Self {
        Self {
            security: 0,
            security_on: true,
            tower: 0,
            fund_on: false,
            morale: MORALE_START,
            next_bill_min: 0,
            unpaid: 0,
            last_party_min: 0,
            last_day_min: 0,
            fallen: Vec::new(),
        }
    }
}

const MAX_FALLEN: usize = 6;

impl Holdings {
    pub(crate) fn security_active(&self) -> bool {
        self.security > 0 && self.security_on && self.unpaid == 0
    }

    pub(crate) fn tower_active(&self) -> bool {
        self.tower > 0 && self.unpaid == 0
    }

    pub(crate) fn fund_active(&self) -> bool {
        self.fund_on && self.unpaid == 0
    }

    /// This week's bill for a crew of `crew`.
    pub(crate) fn weekly_bill(&self, crew: usize) -> u32 {
        let sec = if self.security > 0 && self.security_on { security_tier(self.security).map_or(0, |t| t.weekly) } else { 0 };
        let fund = if self.fund_on { family_fund_weekly(crew) } else { 0 };
        sec + tower_weekly(self.tower) + fund
    }

    pub(crate) fn add_morale(&mut self, delta: i32) {
        self.morale = morale_after(self.morale, delta, morale_floor(self));
    }

    pub(crate) fn mourn(&mut self, name: &str) {
        self.fallen.push(String::from(name));
        if self.fallen.len() > MAX_FALLEN {
            self.fallen.remove(0);
        }
    }

    pub(crate) fn encode(&self) -> String {
        let fallen: Vec<String> = self.fallen.iter().map(|n| sanitize_field(n).replace(',', " ")).collect();
        format!(
            "1|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.security,
            self.security_on as u8,
            self.tower,
            self.fund_on as u8,
            self.morale,
            self.next_bill_min,
            self.unpaid,
            self.last_party_min,
            self.last_day_min,
            fallen.join(",")
        )
    }

    pub(crate) fn decode(raw: &str) -> Self {
        let mut h = Self::default();
        let f: Vec<&str> = raw.trim().split('|').collect();
        if f.first() != Some(&"1") {
            return h;
        }
        let num = |i: usize| f.get(i).and_then(|v| v.trim().parse::<u64>().ok());
        h.security = num(1).unwrap_or(0).min(SECURITY.len() as u64) as u8;
        h.security_on = num(2).map_or(true, |v| v != 0);
        h.tower = num(3).unwrap_or(0).min(TOWER_MAX as u64) as u8;
        h.fund_on = num(4).is_some_and(|v| v != 0);
        h.morale = num(5).map_or(MORALE_START, |v| v.min(100) as u8);
        h.next_bill_min = num(6).unwrap_or(0);
        h.unpaid = num(7).unwrap_or(0).min(u32::MAX as u64) as u32;
        h.last_party_min = num(8).unwrap_or(0);
        h.last_day_min = num(9).unwrap_or(0);
        h.fallen = f
            .get(10)
            .map(|s| s.split(',').map(str::trim).filter(|n| !n.is_empty()).map(String::from).take(MAX_FALLEN).collect())
            .unwrap_or_default();
        h
    }
}

/// What a finished job does to morale, and whether a soldier walks off (the index into the squad).
/// `roll` is 0..100.
pub(crate) fn job_morale(h: &Holdings, succeeded: bool, kia: usize, jailed: usize, squad: usize, roll: u64) -> (i32, Option<usize>) {
    let delta = if succeeded { 2 } else { -3 } - 6 * kia as i32 - 3 * jailed as i32;
    let walk = (succeeded && squad > 0 && (roll % 100) < betrayal_chance_pct(h.morale, h.fund_active()) as u64)
        .then(|| ((roll / 100) % squad as u64) as usize);
    (delta, walk)
}

// -------------------------------------------------------------------------------------------------
// Runtime
// -------------------------------------------------------------------------------------------------

/// Guards are followers (`ActiveBackupMember`) with ids from here up; they are not on the roster.
pub(crate) const GUARD_ID_BASE: u32 = 0xF000_0000;

pub(crate) fn is_guard(id: u32) -> bool {
    id >= GUARD_ID_BASE
}

const GUARD_NAMES: &[&str] = &["Brick", "Moose", "Tank", "Dutch", "Ace", "Bishop", "Viper", "Stone", "Hawk", "Cruz"];

pub(crate) fn guard_name(id: u32) -> String {
    format!("Guard {}", GUARD_NAMES[(id - GUARD_ID_BASE) as usize % GUARD_NAMES.len()])
}

/// A guard lost (dead or gone) is replaced this long after.
const GUARD_REPLACE_MS: u64 = 90_000;
/// Guards are spawned this far behind the boss.
const GUARD_SPAWN_BACK_M: f32 = 6.0;
const GUARD_AMMO: u32 = 600;
/// Threat scan radius around the boss.
const THREAT_RADIUS_M: f32 = 60.0;
/// A guard's aimed rounds reach this far.
const GUARD_SHOT_M: f32 = 40.0;
/// No threat for this long and Overwatch leaves.
const OVERWATCH_CALM_MS: u64 = 45_000;
const OVERWATCH_SPAWN_M: f32 = 260.0;
const OVERWATCH_HOVER_UP_M: f32 = 30.0;
const OVERWATCH_GUN_M: f32 = 140.0;
const OVERWATCH_SHOT_GAP_MS: u64 = 300;
/// Overwatch waits this long before it can come again after leaving.
const OVERWATCH_COOLDOWN_MS: u64 = 60_000;
/// The helipad's helicopter is placed when the boss is this close to the Tower, removed past the
/// second distance.
const PAD_NEAR_M: f32 = 400.0;
const PAD_FAR_M: f32 = 900.0;
/// HQ guards and managers appear within this distance of the door, go past the second.
const HQ_NEAR_M: f32 = 150.0;
const HQ_FAR_M: f32 = 350.0;
/// The elevator works within this distance of the door or the roof exit.
const ELEVATOR_M: f32 = 25.0;

pub(crate) struct Overwatch {
    heli: ScriptHandle,
    pilot: Option<ScriptHandle>,
    gunner: Option<ScriptHandle>,
    model: Model,
    leaving: bool,
    since_ms: u64,
    last_order_ms: u64,
    last_shot_ms: u64,
    pub(crate) rounds: u32,
    told_here: bool,
}

#[derive(Default)]
pub(crate) struct Runtime {
    tower_blip: Option<Blip>,
    next_guard_id: u32,
    /// Guards seen last tick (to tell one was lost).
    guard_ids: Vec<u32>,
    guard_spawn_at_ms: u64,
    guard_wait_since_ms: Option<u64>,
    pub(crate) threats: Vec<ScriptHandle>,
    pub(crate) threat_ms: u64,
    shots: Vec<(u32, u64)>,
    pub(crate) overwatch: Option<Overwatch>,
    overwatch_pending: Option<Model>,
    overwatch_next_ms: u64,
    pub(crate) at_hq: bool,
    hq_told: bool,
    hq_hour_min: u64,
    hq_guards: Vec<ScriptHandle>,
    hq_managers: Vec<(u32, ScriptHandle)>,
    pub(crate) guard_rounds: u32,
}

// -------------------------------------------------------------------------------------------------
// Buying
// -------------------------------------------------------------------------------------------------

fn crew_size(st: &ModState) -> usize {
    st.soldiers.len()
}

pub(crate) fn action_buy_security(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let next = st.hold.security + 1;
    let Some(t) = security_tier(next) else {
        drop(st);
        return g.notify("Your security detail is already the best money can buy.");
    };
    if let Err(msg) = pay(g, &mut st, t.price) {
        drop(st);
        return g.notify(&msg);
    }
    st.hold.security = next;
    st.hold.security_on = true;
    start_billing(&mut st);
    st.push_log(format!("[SPEND] Security: {} ({})", t.name, fmt_money(t.price as u64)));
    save_store(g, &st);
    drop(st);
    g.notify(&format!(
        "Security detail: {} for {}. {} Upkeep {} a week. They join you in a moment.",
        t.name,
        fmt_money(t.price as u64),
        t.blurb,
        fmt_money(t.weekly as u64)
    ))
}

pub(crate) fn action_toggle_security(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    if st.hold.security == 0 {
        drop(st);
        return g.notify("Hire a security detail first.");
    }
    st.hold.security_on = !st.hold.security_on;
    let on = st.hold.security_on;
    save_store(g, &st);
    drop(st);
    g.notify(if on {
        "Security detail on duty (billed weekly)."
    } else {
        "Security detail stood down: no guards and no weekly cost until you put them back on duty."
    })
}

pub(crate) fn action_buy_tower(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let cur = st.hold.tower;
    let Some(t) = TOWER.get(cur as usize) else {
        drop(st);
        return g.notify("The Tower is fully yours, every floor of it.");
    };
    if let Err(msg) = pay(g, &mut st, t.price) {
        drop(st);
        return g.notify(&msg);
    }
    st.hold.tower = cur + 1;
    start_billing(&mut st);
    st.push_log(format!("[SPEND] Tower: {} ({})", t.name, fmt_money(t.price as u64)));
    save_store(g, &st);
    drop(st);
    if cur == 0 {
        let s = &TOWER_SITE;
        let _ = g.set_waypoint(Vec3::new(s.door.0, s.door.1, s.door.2));
    }
    g.notify(&format!("{}: {} bought for {}. {} (waypoint set)", TOWER_SITE.name, t.name, fmt_money(t.price as u64), t.blurb))
}

pub(crate) fn action_tower_waypoint(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    if state.borrow().hold.tower == 0 {
        return g.notify("You don't own the Tower yet.");
    }
    let s = &TOWER_SITE;
    g.set_waypoint(Vec3::new(s.door.0, s.door.1, s.door.2))?;
    g.notify(&format!("Waypoint set: {}.", s.name))
}

/// The Tower's elevator: from the street door to the roof, or back down.
pub(crate) fn action_elevator(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    if state.borrow().hold.tower == 0 {
        return g.notify("You don't own the Tower yet.");
    }
    let me = g.player()?;
    if me.vehicle()?.is_some() {
        return g.notify("Get out of the vehicle to take the elevator.");
    }
    let p = me.position()?;
    let s = &TOWER_SITE;
    let door = Vec3::new(s.door.0, s.door.1, s.door.2);
    let roof = Vec3::new(s.roof_exit.0, s.roof_exit.1, s.roof_exit.2);
    let (to, heading, what) = if p.distance(door) <= ELEVATOR_M {
        (roof, s.door_heading, "the roof")
    } else if p.distance(roof) <= ELEVATOR_M {
        (door, s.door_heading, "the street")
    } else {
        return g.notify("The elevator is at the Tower's street door (and on the roof).");
    };
    me.teleport(Vec3::new(to.x, to.y, to.z + 0.5))?;
    let _ = me.set_heading(heading);
    // Followers come along.
    let st = state.borrow();
    for (i, b) in st.backup_members.iter().enumerate() {
        if let Some(f) = g.ped_from_handle(b.handle) {
            let a = i as f32 * 1.1;
            let _ = f.teleport(Vec3::new(to.x + 2.0 * approx_cos(a), to.y + 2.0 * approx_sin(a), to.z + 0.5));
        }
    }
    drop(st);
    g.subtitle(&format!("Elevator: {what}."), 2500).map(|_| ())
}

pub(crate) fn action_toggle_fund(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let crew = crew_size(&st);
    if !st.hold.fund_on {
        // The first week up front.
        let first = family_fund_weekly(crew);
        if let Err(msg) = pay(g, &mut st, first) {
            drop(st);
            return g.notify(&msg);
        }
        st.hold.fund_on = true;
        let floor = morale_floor(&st.hold);
        st.hold.morale = st.hold.morale.max(floor);
        start_billing(&mut st);
        st.push_log(format!("[SPEND] Family fund on ({} a month)", fmt_money(family_fund_monthly(crew) as u64)));
    } else {
        st.hold.fund_on = false;
        st.push_log(String::from("[SPEND] Family fund off"));
    }
    let on = st.hold.fund_on;
    let floor = morale_floor(&st.hold);
    save_store(g, &st);
    drop(st);
    g.notify(&if on {
        format!(
            "Family fund on: {} a month for your crew of {} (healthcare, housing, a legal fund). Morale floor {}, betrayal chance halved, bail half price.",
            fmt_money(family_fund_monthly(crew) as u64),
            crew,
            floor
        )
    } else {
        String::from("Family fund off. Morale can fall further, and bail is full price again.")
    })
}

pub(crate) fn action_party(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let now_min = st.clock.minutes;
    if st.hold.last_party_min != 0 && now_min < st.hold.last_party_min + DAY_MIN {
        drop(st);
        return g.notify("The crew is still sleeping off the last party. One a day.");
    }
    let price = party_price(crew_size(&st));
    if let Err(msg) = pay(g, &mut st, price) {
        drop(st);
        return g.notify(&msg);
    }
    st.hold.last_party_min = now_min.max(1);
    st.hold.add_morale(PARTY_MORALE);
    let m = st.hold.morale;
    st.push_log(format!("[SPEND] All-night party ({})", fmt_money(price as u64)));
    let line = speak_near(g, &mut st, &["Best night ever, boss!", "Now THAT was a party.", "We ride for you, boss!"]);
    save_store(g, &st);
    drop(st);
    let msg = format!("All-night party for the whole crew: {}. Morale {}.", fmt_money(price as u64), m);
    if line { g.notify(&msg) } else { g.subtitle(&msg, 5000).map(|_| ()) }
}

pub(crate) fn action_funeral(g: &Game<'_>, state: &Rc<RefCell<ModState>>, tier: usize) -> Result<()> {
    let Some(&(label, price, morale)) = FUNERALS.get(tier) else { return Ok(()) };
    let mut st = state.borrow_mut();
    let Some(name) = st.hold.fallen.first().cloned() else {
        drop(st);
        return g.notify("No fallen veteran waits for a funeral.");
    };
    if let Err(msg) = pay(g, &mut st, price) {
        drop(st);
        return g.notify(&msg);
    }
    st.hold.fallen.remove(0);
    st.hold.add_morale(morale);
    let m = st.hold.morale;
    st.push_log(format!("[FUNERAL] {label} for {name} ({})", fmt_money(price as u64)));
    let rip = format!("Rest easy, {name}.");
    let lines = [rip.as_str(), "We won't forget.", "Gone too soon."];
    let spoke = speak_near(g, &mut st, &lines);
    save_store(g, &st);
    drop(st);
    let msg = format!("{label} for {name}: {}. The crew saw you pay your respects. Morale {}.", fmt_money(price as u64), m);
    if spoke { g.notify(&msg) } else { g.subtitle(&msg, 5000).map(|_| ()) }
}

pub(crate) fn action_pay_overdue(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let due = st.hold.unpaid;
    if due == 0 {
        drop(st);
        return g.notify("Nothing overdue.");
    }
    if let Err(msg) = pay(g, &mut st, due) {
        drop(st);
        return g.notify(&msg);
    }
    st.hold.unpaid = 0;
    st.push_log(format!("[BILLS] Paid overdue {}", fmt_money(due as u64)));
    save_store(g, &st);
    drop(st);
    g.notify(&format!("Paid the overdue {}. Everything is back on.", fmt_money(due as u64)))
}

fn start_billing(st: &mut ModState) {
    if st.hold.next_bill_min == 0 {
        st.hold.next_bill_min = st.clock.minutes + WEEK_MIN;
    }
}

/// One line from a follower near the boss (a guard or a soldier). True when it went out.
fn speak_near(g: &Game<'_>, st: &mut ModState, lines: &[&str]) -> bool {
    let Ok(me_pos) = g.player().and_then(|p| p.position()) else { return false };
    let on = st.speech;
    let who = st.backup_members.iter().find_map(|b| {
        let p = g.ped_from_handle(b.handle)?;
        (is_ped_living(&p) && p.position().ok()?.distance(me_pos) < 25.0).then_some((p, member_name(st, b.soldier_id)))
    });
    let Some((p, name)) = who else { return false };
    let text = lines[(g.now_ms() as usize / 7) % lines.len()];
    crate::talk::say(g, &mut st.talk, on, &p, &name, text, Priority::Normal, Mode::Auto)
}

/// A follower's name (a guard's or a soldier's codename).
pub(crate) fn member_name(st: &ModState, id: u32) -> String {
    if is_guard(id) {
        return guard_name(id);
    }
    st.soldiers.iter().find(|s| s.id == id).map_or(String::from("Crew"), |s| s.codename.clone())
}

// -------------------------------------------------------------------------------------------------
// Jobs: morale and walk-offs (called from `finish_mission`)
// -------------------------------------------------------------------------------------------------

/// After a job: morale moves, and at low morale one of the squad may walk off. Returns a note.
pub(crate) fn after_job(st: &mut ModState, squad: &[u32], succeeded: bool, kia: usize, jailed: usize, seed: u64) -> Option<String> {
    let roll = mix64(seed ^ 0x5EED_B7A1);
    let (delta, walk) = job_morale(&st.hold, succeeded, kia, jailed, squad.len(), roll);
    st.hold.add_morale(delta);
    let sid = walk.and_then(|i| squad.get(i).copied())?;
    let idx = st.soldiers.iter().position(|s| s.id == sid)?;
    let name = st.soldiers.remove(idx).codename;
    st.hold.add_morale(-5);
    st.push_log(format!("[BETRAYAL] {name} walked off after the job (morale {})", st.hold.morale));
    Some(format!(
        "{name} walked off after the job: morale is low ({}). Parties, funerals and the family fund keep the crew loyal.",
        st.hold.morale
    ))
}

/// A soldier died: veterans get a funeral entry, and the crew takes it hard.
pub(crate) fn soldier_died(st: &mut ModState, name: &str, elite: bool, missions_done: u16) {
    if is_veteran(elite, missions_done) {
        st.hold.mourn(name);
    }
}

// -------------------------------------------------------------------------------------------------
// In the world (once a second)
// -------------------------------------------------------------------------------------------------

pub(crate) fn tick(g: &Game<'_>, st: &mut ModState, now: u64) {
    tick_bills(g, st);
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    scan_threats(g, st, &me, me_pos, now);
    tick_guards(g, st, &me, me_pos, now);
    tick_overwatch(g, st, &me, me_pos, now);
    tick_tower(g, st, &me, me_pos, now);
}

fn tick_bills(g: &Game<'_>, st: &mut ModState) {
    let now_min = st.clock.minutes;
    // A day's morale drift.
    if st.hold.last_day_min == 0 || now_min < st.hold.last_day_min {
        st.hold.last_day_min = now_min.max(1);
    } else if now_min >= st.hold.last_day_min + DAY_MIN {
        st.hold.last_day_min = now_min;
        let floor = morale_floor(&st.hold);
        st.hold.morale = morale_drift(st.hold.morale, floor);
    }
    if st.hold.next_bill_min == 0 || now_min < st.hold.next_bill_min {
        return;
    }
    st.hold.next_bill_min += WEEK_MIN;
    if st.hold.next_bill_min <= now_min {
        st.hold.next_bill_min = now_min + WEEK_MIN;
    }
    let bill = st.hold.weekly_bill(crew_size(st));
    if bill == 0 {
        return;
    }
    let msg = match pay(g, st, bill) {
        Ok(()) => {
            st.push_log(format!("[BILLS] Weekly upkeep {}", fmt_money(bill as u64)));
            format!("Weekly upkeep paid: {} (security, Tower, family fund).", fmt_money(bill as u64))
        }
        Err(_) => {
            st.hold.unpaid = st.hold.unpaid.saturating_add(bill);
            st.hold.add_morale(-10);
            st.push_log(format!("[BILLS] Could not pay {} (overdue {})", fmt_money(bill as u64), fmt_money(st.hold.unpaid as u64)));
            format!(
                "Couldn't pay this week's upkeep ({}). Security stands down and the Tower and fund perks stop until you pay (Spend Millions > Bills).",
                fmt_money(bill as u64)
            )
        }
    };
    save_store(g, st);
    let _ = g.notify(&msg);
}

/// Peds near the boss who are fighting them.
fn scan_threats(g: &Game<'_>, st: &mut ModState, me: &Ped<'_>, me_pos: Vec3, now: u64) {
    if !st.hold.security_active() {
        st.spend_rt.threats.clear();
        return;
    }
    let mine: Vec<ScriptHandle> = st.backup_members.iter().map(|b| b.handle).collect();
    st.spend_rt.threats = g
        .peds_near(me_pos, THREAT_RADIUS_M)
        .into_iter()
        .filter(|p| is_ped_living(p) && p.handle().is_ok_and(|h| !mine.contains(&h)))
        .filter(|p| natives::in_combat(g, p, Some(me)))
        .filter_map(|p| p.handle().ok())
        .collect();
    if !st.spend_rt.threats.is_empty() {
        st.spend_rt.threat_ms = now;
    }
}

fn tick_guards(g: &Game<'_>, st: &mut ModState, me: &Ped<'_>, me_pos: Vec3, now: u64) {
    let want = if st.hold.security_active() { security_tier(st.hold.security).map_or(0, |t| t.guards) } else { 0 };
    let ids: Vec<u32> = st.backup_members.iter().map(|b| b.soldier_id).filter(|id| is_guard(*id)).collect();
    // A guard lost since last tick (killed, or the game removed them): a replacement comes later.
    let lost: Vec<u32> = st.spend_rt.guard_ids.iter().copied().filter(|id| !ids.contains(id)).collect();
    if !lost.is_empty() && want > 0 {
        st.spend_rt.guard_spawn_at_ms = now + GUARD_REPLACE_MS;
        let names: Vec<String> = lost.iter().map(|id| guard_name(*id)).collect();
        let _ = g.notify(&format!("{} down. The agency sends a replacement in 90 seconds.", names.join(", ")));
    }
    if ids.len() > want {
        // Stood down (or unpaid): they leave.
        let extra: Vec<u32> = ids.iter().copied().skip(want).collect();
        dismiss_guards(g, st, &extra);
    }
    let ids: Vec<u32> = st.backup_members.iter().map(|b| b.soldier_id).filter(|id| is_guard(*id)).collect();
    st.spend_rt.guard_ids = ids.clone();
    if ids.len() >= want || now < st.spend_rt.guard_spawn_at_ms {
        return;
    }
    // New guards join on foot, out of any interior menu or vehicle.
    if me.vehicle().ok().flatten().is_some() {
        return;
    }
    let Some(t) = security_tier(st.hold.security) else { return };
    let id = GUARD_ID_BASE + st.spend_rt.next_guard_id;
    let model = pick_gang_model(g, 0, (st.spend_rt.next_guard_id as usize) * 7 + 3);
    if !matches!(g.request_model(model), Ok(true)) {
        let since = *st.spend_rt.guard_wait_since_ms.get_or_insert(now);
        if now.saturating_sub(since) < 10_000 {
            return;
        }
    }
    st.spend_rt.guard_wait_since_ms = None;
    let h = me.heading().unwrap_or(0.0);
    let slot = ids.len() as f32;
    // Behind the boss (forward is (-sin h, cos h), right is (cos h, sin h)), spread sideways.
    let side = (slot - 1.5) * 1.5;
    let (bx, by) = (
        me_pos.x + approx_sin(h) * GUARD_SPAWN_BACK_M + approx_cos(h) * side,
        me_pos.y - approx_cos(h) * GUARD_SPAWN_BACK_M + approx_sin(h) * side,
    );
    let at = Vec3::new(bx, by, resolve_ground_z(g, bx, by, me_pos.z));
    match g.spawn_ped(model, at, h) {
        Ok(p) => {
            st.spend_rt.next_guard_id += 1;
            enlist_guard(g, st, &p, id, t.skill);
            st.spend_rt.guard_ids.push(id);
            viper::log!("crime-syndicate: guard {} joined (tier {}, skill {})", guard_name(id), st.hold.security, t.skill);
            let on = st.speech;
            let name = guard_name(id);
            let line = ["On you, boss.", "Detail's here. Nobody gets close.", "We've got your back, boss."][(id as usize) % 3];
            crate::talk::say(g, &mut st.talk, on, &p, &name, line, Priority::Normal, Mode::Auto);
        }
        Err(viper::Error::ModelStreaming) => {}
        Err(e) => {
            viper::log!("crime-syndicate: guard spawn failed: {e:?}");
            st.spend_rt.guard_spawn_at_ms = now + 10_000;
        }
    }
}

fn enlist_guard(g: &Game<'_>, st: &mut ModState, p: &Ped<'_>, id: u32, skill: u8) {
    let Ok(h) = p.handle() else { return };
    make_crew(g, p);
    natives::fighter(g, p);
    let _ = p.set_accuracy(guard_accuracy(skill));
    let hp = guard_health(skill);
    if p.set_max_health(hp).is_ok() {
        let _ = p.set_health(hp);
    }
    if let Some(w) = backup_weapon(g, 6 + skill * 2, st.upgrades.armory.max(skill.saturating_sub(1))) {
        let _ = g.give_weapon(p, w, GUARD_AMMO);
    }
    let blip = crew_blip(g, st, p, &guard_name(id));
    let slot = st.free_follow_slot();
    st.backup_members.push(ActiveBackupMember::new(id, h, blip, slot));
}

fn dismiss_guards(g: &Game<'_>, st: &mut ModState, ids: &[u32]) {
    let mut keep = Vec::new();
    for b in core::mem::take(&mut st.backup_members) {
        if !ids.contains(&b.soldier_id) {
            keep.push(b);
            continue;
        }
        if let Some(bl) = b.blip {
            let _ = g.remove_blip(bl);
        }
        if let Some(p) = g.ped_from_handle(b.handle) {
            let _ = p.clear_tasks();
            let _ = p.wander();
        }
    }
    st.backup_members = keep;
}

/// Every 250 ms: trained guards' aimed rounds and the Overwatch gunner (`Ped::aim_at` +
/// `Ped::fire_round_at`: the game's AI aims but holds fire on script-given gun orders).
pub(crate) fn tick_fast(g: &Game<'_>, st: &mut ModState, now: u64) {
    if st.spend_rt.threats.is_empty() || !st.hold.security_active() {
        return;
    }
    let threats: Vec<(ScriptHandle, Vec3)> = st
        .spend_rt
        .threats
        .iter()
        .filter_map(|h| {
            let p = g.ped_from_handle(*h)?;
            is_ped_living(&p).then_some(())?;
            Some((*h, p.position().ok()?))
        })
        .collect();
    if threats.is_empty() {
        return;
    }
    let skill = security_tier(st.hold.security).map_or(0, |t| t.skill);
    if let Some(gap) = guard_shot_gap_ms(skill) {
        let guards: Vec<(u32, ScriptHandle, FollowMode)> =
            st.backup_members.iter().filter(|b| is_guard(b.soldier_id)).map(|b| (b.soldier_id, b.handle, b.mode)).collect();
        for (id, h, mode) in guards {
            if mode != FollowMode::Fighting {
                continue;
            }
            let last = st.spend_rt.shots.iter().find(|(i, _)| *i == id).map_or(0, |(_, t)| *t);
            if now.saturating_sub(last) < gap {
                continue;
            }
            let Some(p) = g.ped_from_handle(h).filter(|p| is_ped_living(p)) else { continue };
            let Ok(pos) = p.position() else { continue };
            let Some(&(_, tpos)) = threats.iter().filter(|(_, t)| t.distance(pos) <= GUARD_SHOT_M).min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos))) else {
                continue;
            };
            if let Ok(true) = p.fire_round_at(Vec3::new(tpos.x, tpos.y, tpos.z + 0.35)) {
                st.spend_rt.guard_rounds += 1;
            }
            match st.spend_rt.shots.iter_mut().find(|(i, _)| *i == id) {
                Some(e) => e.1 = now,
                None => st.spend_rt.shots.push((id, now)),
            }
        }
    }
    // The Overwatch gunner.
    let Some(ow) = st.spend_rt.overwatch.as_mut() else { return };
    if ow.leaving || now.saturating_sub(ow.last_shot_ms) < OVERWATCH_SHOT_GAP_MS {
        return;
    }
    let Some(gun) = ow.gunner.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p)) else { return };
    let Ok(gpos) = gun.position() else { return };
    let Some(&(_, tpos)) = threats
        .iter()
        .filter(|(_, t)| t.distance(gpos) <= OVERWATCH_GUN_M)
        .min_by(|a, b| a.1.distance(gpos).total_cmp(&b.1.distance(gpos)))
    else {
        return;
    };
    let aim = Vec3::new(tpos.x, tpos.y, tpos.z + 0.35);
    let _ = gun.aim_at(aim);
    ow.last_shot_ms = now;
    if let Ok(true) = gun.fire_round_at(aim) {
        ow.rounds += 1;
    }
}

fn tick_overwatch(g: &Game<'_>, st: &mut ModState, me: &Ped<'_>, me_pos: Vec3, now: u64) {
    let active = st.hold.security_active() && st.hold.security >= 4;
    let wanted = g.player().ok().and_then(|p| p.wanted_level().ok()).unwrap_or(0);
    let threat = !st.spend_rt.threats.is_empty() || wanted >= 2;
    if st.spend_rt.overwatch.is_none() {
        if !active || !threat || now < st.spend_rt.overwatch_next_ms {
            st.spend_rt.overwatch_pending = None;
            return;
        }
        let model = match st.spend_rt.overwatch_pending {
            Some(m) => m,
            None => {
                let Some((m, label)) = garage_model(g, st, 5) else { return };
                viper::log!("crime-syndicate: overwatch called ({label}), wanted {wanted}, {} threat(s)", st.spend_rt.threats.len());
                st.spend_rt.overwatch_pending = Some(m);
                m
            }
        };
        let crew = pick_gang_model(g, 0, 11);
        if !matches!(g.request_model(model), Ok(true)) || !matches!(g.request_model(crew), Ok(true)) {
            return;
        }
        let a = (now % 628) as f32 / 100.0;
        let at = Vec3::new(me_pos.x + OVERWATCH_SPAWN_M * approx_cos(a), me_pos.y + OVERWATCH_SPAWN_M * approx_sin(a), me_pos.z + 90.0);
        let Ok(v) = g.spawn_vehicle(model, at, heading_to(at, me_pos)) else { return };
        let Ok(vh) = v.handle() else { return };
        let mut ow = Overwatch {
            heli: vh,
            pilot: None,
            gunner: None,
            model,
            leaving: false,
            since_ms: now,
            last_order_ms: 0,
            last_shot_ms: 0,
            rounds: 0,
            told_here: false,
        };
        if let Ok(p) = g.spawn_ped(crew, at, 0.0) {
            make_crew(g, &p);
            natives::keep_calm(g, &p);
            let _ = p.put_in_vehicle(&v, Seat::Driver);
            ow.pilot = p.handle().ok();
        }
        if let Ok(p) = g.spawn_ped(crew, at, 0.0) {
            make_crew(g, &p);
            natives::fighter(g, &p);
            let _ = p.set_accuracy(90);
            if let Some(w) = backup_weapon(g, 9, 2) {
                let _ = g.give_weapon(&p, w, 2_000);
            }
            let seats = v.passenger_seats().unwrap_or(1);
            let seat = if seats >= 3 { Seat::Passenger(2) } else { Seat::Passenger(0) };
            let _ = p.put_in_vehicle(&v, seat);
            ow.gunner = p.handle().ok();
        }
        if let (Some(p), Some(w)) = (ow.gunner.and_then(|h| g.ped_from_handle(h)), backup_weapon(g, 9, 2)) {
            let _ = p.select_weapon(w);
        }
        let _ = g.release_model(model);
        st.spend_rt.overwatch_pending = None;
        st.spend_rt.overwatch = Some(ow);
        let _ = g.notify("Overwatch is inbound: the helicopter is on its way to you.");
        return;
    }
    let Some(ow) = st.spend_rt.overwatch.as_mut() else { return };
    let heli = g.vehicle_from_handle(ow.heli);
    let pilot = ow.pilot.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
    let (Some(v), Some(pilot)) = (heli, pilot) else {
        // Shot down or gone.
        let _ = g.notify("Overwatch is down. Another can come in a minute.");
        let ow = st.spend_rt.overwatch.take().unwrap();
        forget_overwatch(g, &ow);
        st.spend_rt.overwatch_next_ms = now + OVERWATCH_COOLDOWN_MS;
        return;
    };
    let vpos = v.position().unwrap_or(me_pos);
    let calm = now.saturating_sub(st.spend_rt.threat_ms) > OVERWATCH_CALM_MS && wanted < 2;
    if !ow.leaving && (calm || !active) {
        ow.leaving = true;
        ow.last_order_ms = 0;
        viper::log!("crime-syndicate: overwatch leaving ({} rounds fired)", ow.rounds);
        let _ = g.notify("Overwatch: area's quiet. The helicopter climbs away.");
    }
    if ow.leaving {
        let away = Vec3::new(me_pos.x + 700.0, me_pos.y + 700.0, me_pos.z + 160.0);
        if now.saturating_sub(ow.last_order_ms) >= 5_000 {
            natives::heli_hover(g, &pilot, &v, away, 40.0);
            ow.last_order_ms = now;
        }
        if vpos.distance(me_pos) > 450.0 || now.saturating_sub(ow.since_ms) > 600_000 {
            let ow = st.spend_rt.overwatch.take().unwrap();
            forget_overwatch(g, &ow);
            st.spend_rt.overwatch_next_ms = now + OVERWATCH_COOLDOWN_MS;
        }
        return;
    }
    if now.saturating_sub(ow.last_order_ms) >= 3_000 {
        let over = Vec3::new(me_pos.x, me_pos.y, me_pos.z + OVERWATCH_HOVER_UP_M);
        natives::heli_hover(g, &pilot, &v, over, 30.0);
        ow.last_order_ms = now;
    }
    if !ow.told_here && Vec3::new(vpos.x, vpos.y, me_pos.z).distance(me_pos) < 60.0 {
        ow.told_here = true;
        viper::log!("crime-syndicate: overwatch on station over the boss");
        let on = st.speech;
        if let Some(gun) = ow.gunner.and_then(|h| g.ped_from_handle(h)) {
            crate::talk::say(g, &mut st.talk, on, &gun, "Overwatch", "Overwatch on station. Engaging.", Priority::High, Mode::Auto);
        }
    }
    let _ = me;
}

fn forget_overwatch(g: &Game<'_>, ow: &Overwatch) {
    for h in [ow.pilot, ow.gunner].into_iter().flatten() {
        if let Some(p) = g.ped_from_handle(h) {
            let _ = p.entity().delete();
        }
    }
    if let Some(v) = g.vehicle_from_handle(ow.heli) {
        let _ = v.entity().delete();
    }
    let _ = ow.model;
}

fn heading_to(from: Vec3, to: Vec3) -> f32 {
    crate::empire::heading_toward(from, to)
}

fn tick_tower(g: &Game<'_>, st: &mut ModState, me: &Ped<'_>, me_pos: Vec3, now: u64) {
    let s = &TOWER_SITE;
    let door = Vec3::new(s.door.0, s.door.1, s.door.2);
    if st.hold.tower == 0 {
        if let Some(b) = st.spend_rt.tower_blip.take() {
            let _ = g.remove_blip(b);
        }
        return;
    }
    // The blip stays (owned even while bills are overdue).
    if st.spend_rt.tower_blip.is_none_or(|b| !g.blip_exists(b)) {
        if let Ok(b) = g.add_blip(BlipType::LOCATION, door) {
            let _ = g.set_blip_style(b, crew_blip_style(st.colour), true);
            let _ = g.set_blip_name(b, s.name);
            st.spend_rt.tower_blip = Some(b);
        }
    }
    let active = st.hold.tower_active();
    let inside = in_tower_area(s, me_pos.x, me_pos.y);
    st.spend_rt.at_hq = inside && active;
    if st.spend_rt.at_hq {
        if !st.spend_rt.hq_told {
            st.spend_rt.hq_told = true;
            st.spend_rt.hq_hour_min = st.clock.minutes;
            let _ = g.notify(&format!("{}: your people keep the cops off you here. Elevator: Spend Millions > Elevator.", s.name));
        }
        if let Ok(p) = g.player() {
            if p.wanted_level().unwrap_or(0) > 0 {
                let _ = p.clear_wanted_level();
                viper::log!("crime-syndicate: tower cleared the wanted level");
            }
        }
        if st.clock.minutes >= st.spend_rt.hq_hour_min + 60 {
            st.spend_rt.hq_hour_min = st.clock.minutes;
            st.hold.add_morale(tower_morale_per_hour(st.hold.tower));
        }
    } else {
        st.spend_rt.hq_told = false;
    }
    let dist_door = Vec3::new(me_pos.x, me_pos.y, door.z).distance(door);
    tick_pad(g, st, me_pos, active, now);
    tick_hq_people(g, st, dist_door, active);
    let _ = me;
}

/// The Helipad tier's helicopter on the roof, with its pilot, while the boss is near the Tower.
fn tick_pad(g: &Game<'_>, st: &mut ModState, me_pos: Vec3, active: bool, now: u64) {
    let s = &TOWER_SITE;
    let pad = Vec3::new(s.pad.0, s.pad.1, s.pad.2);
    let flat = Vec3::new(me_pos.x, me_pos.y, pad.z).distance(pad);
    let have = st.deliveries.iter().position(|d| d.on_pad);
    let want = active && st.hold.tower >= 2;
    match have {
        None if want && flat <= PAD_NEAR_M => {
            // An owned helicopter if there is one, else the gang's own.
            let idx = if garage_owned(st.garage, 9) && !garage_owned(st.garage, 5) { 9 } else { 5 };
            if st.deliveries.iter().any(|d| d.item == idx) {
                return;
            }
            let Some((model, label)) = garage_model(g, st, idx) else { return };
            let mut d = Delivery::new(idx, model, DeliveryStage::Loading, pad, now);
            d.on_pad = true;
            viper::log!("crime-syndicate: helipad: {label} placed on the Tower roof");
            st.deliveries.push(d);
        }
        Some(i) if !want || flat > PAD_FAR_M => {
            let mine = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
            let in_it = st.deliveries[i].vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| Some(v.address()) == mine);
            if !in_it && matches!(st.deliveries[i].stage, DeliveryStage::Waiting | DeliveryStage::Loading | DeliveryStage::Seating | DeliveryStage::Driving) {
                let d = st.deliveries.remove(i);
                crate::empire::forget_delivery(g, &d, mine);
            } else {
                // Taken: no longer the pad's.
                st.deliveries[i].on_pad = false;
            }
        }
        _ => {}
    }
}

/// The Boss Floor: guards at the door and the managers waiting there.
fn tick_hq_people(g: &Game<'_>, st: &mut ModState, dist_door: f32, active: bool) {
    let s = &TOWER_SITE;
    let want = active && st.hold.tower >= 3;
    let have = !st.spend_rt.hq_guards.is_empty() || !st.spend_rt.hq_managers.is_empty();
    if have && (!want || dist_door > HQ_FAR_M) {
        clear_hq_people(g, st);
        return;
    }
    if have || !want || dist_door > HQ_NEAR_M {
        return;
    }
    let door = Vec3::new(s.door.0, s.door.1, s.door.2);
    let h = s.door_heading;
    let (fx, fy) = (-approx_sin(h), approx_cos(h));
    let (rx, ry) = (fy, -fx);
    let gm = pick_gang_model(g, 0, 21);
    if !matches!(g.request_model(gm), Ok(true)) {
        return;
    }
    for side in [-1.0f32, 1.0] {
        let at = Vec3::new(door.x + fx * 2.0 + rx * 3.0 * side, door.y + fy * 2.0 + ry * 3.0 * side, door.z);
        if let Ok(p) = g.spawn_ped(gm, Vec3::new(at.x, at.y, resolve_ground_z(g, at.x, at.y, at.z)), h) {
            make_crew(g, &p);
            natives::fighter(g, &p);
            if let Some(w) = backup_weapon(g, 8, 2) {
                let _ = g.give_weapon(&p, w, GUARD_AMMO);
            }
            let _ = p.stand_still(None);
            if let Ok(hh) = p.handle() {
                st.spend_rt.hq_guards.push(hh);
            }
        }
    }
    // Up to two managers meet the boss inside the door.
    let mgrs: Vec<(u32, String, u64)> = st.managers.iter().take(2).map(|m| (m.id, m.codename.clone(), 0)).collect();
    for (i, (id, name, _)) in mgrs.into_iter().enumerate() {
        if st.manager_peds.iter().any(|(m, _)| *m == id) {
            continue;
        }
        let model = pick_gang_model(g, 0, 31 + i);
        if !matches!(g.request_model(model), Ok(true)) {
            continue;
        }
        let at = Vec3::new(door.x + fx * 5.0 + rx * (i as f32 * 2.0 - 1.0), door.y + fy * 5.0 + ry * (i as f32 * 2.0 - 1.0), door.z);
        if let Ok(p) = g.spawn_ped(model, Vec3::new(at.x, at.y, resolve_ground_z(g, at.x, at.y, at.z)), h + core::f32::consts::PI) {
            make_crew(g, &p);
            natives::keep_calm(g, &p);
            let _ = p.stand_still(None);
            if let Ok(hh) = p.handle() {
                st.spend_rt.hq_managers.push((id, hh));
                st.manager_peds.push((id, hh));
                let on = st.speech;
                crate::talk::manager_hello(g, &mut st.talk, on, &p, &name);
            }
        }
    }
    viper::log!("crime-syndicate: boss floor: {} guard(s), {} manager(s) at the door", st.spend_rt.hq_guards.len(), st.spend_rt.hq_managers.len());
}

fn clear_hq_people(g: &Game<'_>, st: &mut ModState) {
    for h in core::mem::take(&mut st.spend_rt.hq_guards) {
        if let Some(p) = g.ped_from_handle(h) {
            let _ = p.entity().delete();
        }
    }
    for (id, h) in core::mem::take(&mut st.spend_rt.hq_managers) {
        st.manager_peds.retain(|(m, x)| !(*m == id && *x == h));
        if let Some(p) = g.ped_from_handle(h) {
            let _ = p.entity().delete();
        }
    }
}

/// Hot reload / unload: everything this module put in the world.
pub(crate) fn unload(g: &Game<'_>, st: &mut ModState) {
    if let Some(ow) = st.spend_rt.overwatch.take() {
        forget_overwatch(g, &ow);
    }
    clear_hq_people(g, st);
    if let Some(b) = st.spend_rt.tower_blip.take() {
        let _ = g.remove_blip(b);
    }
}

/// Debug / quick test: one log line of the state.
pub(crate) fn probe(g: &Game<'_>, st: &ModState) -> String {
    let cash = g.player().ok().and_then(|p| p.cash().ok()).unwrap_or(0);
    let guards: Vec<String> = st
        .backup_members
        .iter()
        .filter(|b| is_guard(b.soldier_id))
        .map(|b| {
            let p = g.ped_from_handle(b.handle);
            let hp = p.as_ref().and_then(|p| p.health().ok()).map_or(-1, |h| h);
            let d = p
                .as_ref()
                .and_then(|p| p.position().ok())
                .zip(g.player().ok().and_then(|m| m.position().ok()))
                .map_or(-1.0, |(a, b)| a.distance(b));
            format!("{}:{:?}:hp{}:{:.1}m", guard_name(b.soldier_id), b.mode, hp, d)
        })
        .collect();
    let ow = st.spend_rt.overwatch.as_ref().map(|o| {
        let d = g
            .vehicle_from_handle(o.heli)
            .and_then(|v| v.position().ok())
            .zip(g.player().ok().and_then(|m| m.position().ok()))
            .map_or(-1.0, |(a, b)| a.distance(b));
        format!("heli {:.0}m leaving={} rounds={}", d, o.leaving, o.rounds)
    });
    let pad = st.deliveries.iter().find(|d| d.on_pad).map(|d| format!("{:?}", d.stage));
    format!(
        "spend: wallet={} safe={} hold=[{}] bill={} guards=[{}] threats={} guard_rounds={} overwatch={:?} at_hq={} pad={:?} hq_guards={} hq_mgrs={} blip={}",
        cash,
        st.safe,
        st.hold.encode(),
        st.hold.weekly_bill(st.soldiers.len()),
        guards.join(" "),
        st.spend_rt.threats.len(),
        st.spend_rt.guard_rounds,
        ow,
        st.spend_rt.at_hq,
        pad,
        st.spend_rt.hq_guards.len(),
        st.spend_rt.hq_managers.len(),
        st.spend_rt.tower_blip.is_some_and(|b| g.blip_exists(b)),
    )
}

/// Quick test: two hostile armed peds 25 m from the boss who fight them (to see the detail work).
pub(crate) fn spawn_test_threat(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let p = me.position()?;
    let h = me.heading()?;
    let model = pick_gang_model(g, 0, 77);
    if !g.request_model(model)? {
        return Err(viper::Error::ModelStreaming);
    }
    for i in 0..2 {
        let a = h + 0.6 * i as f32;
        let (x, y) = (p.x - 25.0 * approx_sin(a), p.y + 25.0 * approx_cos(a));
        let e = g.spawn_ped(model, Vec3::new(x, y, resolve_ground_z(g, x, y, p.z)), a + core::f32::consts::PI)?;
        if let Some(w) = backup_weapon(g, 3, 0) {
            let _ = g.give_weapon(&e, w, 200);
        }
        let hates = RelationshipGroup::from_name("HATES_PLAYER");
        let _ = e.set_relationship_group(hates);
        natives::set_default_group(g, &e, hates.hash());
        natives::fighter(g, &e);
        let _ = e.fight(&me);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_tiers_climb_in_price_upkeep_and_guards() {
        for w in SECURITY.windows(2) {
            assert!(w[1].price > w[0].price);
            assert!(w[1].weekly > w[0].weekly);
            assert!(w[1].guards >= w[0].guards);
            assert!(w[1].skill >= w[0].skill);
        }
        assert_eq!(security_tier(0).map(|t| t.name), None);
        assert_eq!(security_tier(1).map(|t| t.guards), Some(2));
        assert_eq!(security_tier(4).map(|t| t.name), Some("Overwatch"));
        assert!(security_tier(5).is_none());
        // Millions at the top: the point is to spend.
        let total: u32 = SECURITY.iter().map(|t| t.price).sum();
        assert_eq!(total, 8_000_000);
    }

    #[test]
    fn guard_training() {
        assert!(guard_accuracy(3) > guard_accuracy(1));
        assert!(guard_health(3) > guard_health(0));
        assert_eq!(guard_shot_gap_ms(1), None);
        assert!(guard_shot_gap_ms(3).unwrap() < guard_shot_gap_ms(2).unwrap());
        assert!(guard_accuracy(3) <= 100);
    }

    #[test]
    fn tower_upkeep_adds_up_per_tier() {
        assert_eq!(tower_weekly(0), 0);
        assert_eq!(tower_weekly(1), 60_000);
        assert_eq!(tower_weekly(3), 180_000);
        assert_eq!(tower_name(0), "Not owned");
        assert_eq!(tower_name(2), "Helipad");
        let total: u32 = TOWER.iter().map(|t| t.price).sum();
        assert_eq!(total, 9_000_000);
    }

    #[test]
    fn tower_area() {
        let s = TowerSite { name: "t", door: (100.0, 100.0, 5.0), door_heading: 0.0, pad: (130.0, 100.0, 150.0), roof_exit: (125.0, 100.0, 150.0), radius: 50.0 };
        assert!(in_tower_area(&s, 100.0, 140.0));
        assert!(in_tower_area(&s, 175.0, 100.0));
        assert!(!in_tower_area(&s, 100.0, 200.0));
    }

    #[test]
    fn family_fund_scales_with_crew_and_bills_weekly() {
        assert_eq!(family_fund_monthly(0), 25_000);
        assert_eq!(family_fund_monthly(10), 65_000);
        assert_eq!(family_fund_weekly(10), 16_250);
    }

    #[test]
    fn weekly_bill_counts_what_is_on() {
        let mut h = Holdings::default();
        assert_eq!(h.weekly_bill(10), 0);
        h.security = 2;
        assert_eq!(h.weekly_bill(10), 40_000);
        h.security_on = false;
        assert_eq!(h.weekly_bill(10), 0, "a stood-down detail costs nothing");
        h.security_on = true;
        h.tower = 2;
        h.fund_on = true;
        assert_eq!(h.weekly_bill(10), 40_000 + 100_000 + 16_250);
    }

    #[test]
    fn unpaid_bills_switch_services_off() {
        let mut h = Holdings { security: 1, tower: 3, fund_on: true, ..Holdings::default() };
        assert!(h.security_active() && h.tower_active() && h.fund_active());
        assert_eq!(morale_floor(&h), 55);
        h.unpaid = 1;
        assert!(!h.security_active() && !h.tower_active() && !h.fund_active());
        assert_eq!(morale_floor(&h), 10);
    }

    #[test]
    fn morale_floor_and_bounds() {
        let mut h = Holdings::default();
        h.morale = 20;
        h.add_morale(-50);
        assert_eq!(h.morale, 10, "never under the floor");
        h.fund_on = true;
        h.add_morale(0);
        assert_eq!(h.morale, 45, "the fund lifts the floor");
        h.add_morale(200);
        assert_eq!(h.morale, 100);
        assert_eq!(morale_after(50, -100, 0), 0);
    }

    #[test]
    fn morale_drifts_back_toward_rest() {
        assert_eq!(morale_drift(90, 10), 87);
        assert_eq!(morale_drift(56, 10), 55);
        assert_eq!(morale_drift(20, 10), 23);
        assert_eq!(morale_drift(54, 10), 55);
        assert_eq!(morale_drift(20, 45), 45);
    }

    #[test]
    fn morale_moves_job_odds_both_ways() {
        assert_eq!(morale_odds_bonus(0), -5);
        assert_eq!(morale_odds_bonus(50), 0);
        assert_eq!(morale_odds_bonus(100), 5);
        assert_eq!(morale_odds_bonus(60), 1);
    }

    #[test]
    fn betrayal_needs_low_morale_and_the_fund_halves_it() {
        assert_eq!(betrayal_chance_pct(60, false), 0);
        assert_eq!(betrayal_chance_pct(100, false), 0);
        assert_eq!(betrayal_chance_pct(20, false), 10);
        assert_eq!(betrayal_chance_pct(20, true), 5);
        assert_eq!(betrayal_chance_pct(0, false), 15);
    }

    #[test]
    fn job_morale_and_walk_offs() {
        let h = Holdings { morale: 0, ..Holdings::default() };
        // Success: +2, and roll 5 < 15% walks squad member (5 / 100) % 3 = 0.
        assert_eq!(job_morale(&h, true, 0, 0, 3, 5), (2, Some(0)));
        // Roll 99: nobody walks.
        assert_eq!(job_morale(&h, true, 0, 0, 3, 99), (2, None));
        // A failed job never ends in a walk-off; losses hurt.
        assert_eq!(job_morale(&h, false, 1, 2, 3, 0), (-3 - 6 - 6, None));
        let happy = Holdings { morale: 80, ..Holdings::default() };
        assert_eq!(job_morale(&happy, true, 0, 0, 3, 0).1, None);
        // The walk-off index stays in the squad.
        assert_eq!(job_morale(&h, true, 0, 0, 2, 1_309).1, Some(1));
    }

    #[test]
    fn bail_and_funerals_and_parties() {
        assert_eq!(bail_with_fund(5_000, true), 2_500);
        assert_eq!(bail_with_fund(5_000, false), 5_000);
        assert!(is_veteran(true, 0));
        assert!(is_veteran(false, 3));
        assert!(!is_veteran(false, 2));
        for w in FUNERALS.windows(2) {
            assert!(w[1].1 > w[0].1 && w[1].2 > w[0].2);
        }
        assert_eq!(party_price(20), 200_000);
        assert!(tower_morale_per_hour(3) > tower_morale_per_hour(1));
    }

    #[test]
    fn holdings_round_trip_and_tolerate_junk() {
        let mut h = Holdings {
            security: 3,
            security_on: false,
            tower: 2,
            fund_on: true,
            morale: 77,
            next_bill_min: 123_456,
            unpaid: 90_000,
            last_party_min: 4_000,
            last_day_min: 99,
            fallen: Vec::new(),
        };
        h.mourn("Ghost");
        h.mourn("Ice, Jr|x");
        let back = Holdings::decode(&h.encode());
        assert_eq!(back.security, 3);
        assert!(!back.security_on);
        assert_eq!(back.tower, 2);
        assert!(back.fund_on);
        assert_eq!(back.morale, 77);
        assert_eq!(back.next_bill_min, 123_456);
        assert_eq!(back.unpaid, 90_000);
        assert_eq!(back.last_party_min, 4_000);
        assert_eq!(back.last_day_min, 99);
        assert_eq!(back.fallen.len(), 2);
        assert_eq!(back.fallen[0], "Ghost");
        assert_eq!(Holdings::decode(""), Holdings::default());
        assert_eq!(Holdings::decode("9|1|2"), Holdings::default());
        let clamped = Holdings::decode("1|99|1|99|1|250|0|0|0|0|");
        assert_eq!(clamped.security, 4);
        assert_eq!(clamped.tower, 3);
        assert_eq!(clamped.morale, 100);
        assert!(clamped.fallen.is_empty());
    }

    #[test]
    fn mourning_keeps_the_newest_six() {
        let mut h = Holdings::default();
        for i in 0..8 {
            h.mourn(&format!("S{i}"));
        }
        assert_eq!(h.fallen.len(), 6);
        assert_eq!(h.fallen[0], "S2");
    }

    #[test]
    fn guard_ids_are_not_roster_ids() {
        assert!(is_guard(GUARD_ID_BASE));
        assert!(!is_guard(1));
        assert_eq!(guard_name(GUARD_ID_BASE), "Guard Brick");
        assert_eq!(guard_name(GUARD_ID_BASE + 11), "Guard Moose");
    }
}
