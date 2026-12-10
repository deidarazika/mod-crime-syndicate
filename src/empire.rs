//! v0.3.0 (v0.3.2: hand-over, rides): what the gang's money buys, and jobs the boss leads in person.
//!
//! - Investments: Armory (better job odds, better guns for backup), Intel Network (shorter jobs)
//!   and Front Businesses (bigger scores), three tiers each.
//! - Garage: buy cars, a speedboat, a helicopter and a plane. Owning them shortens every job's
//!   trip and adds to the score. A called car or boat comes with a gang driver: it spawns a couple
//!   of hundred metres away and the driver drives it over (dropped off near the boss when the
//!   drive order does nothing or the driver is held up). The driver waits at the wheel and hands
//!   it over when the boss walks up (out before the boss reaches the door: a jacked crew member
//!   fights back), or drives the boss to the waypoint (Ride to Waypoint, in ~150 m legs: the
//!   game ignores a far drive target). Skip the Trip moves the gang car the boss sits in to the
//!   waypoint. Every called vehicle is unlocked, not stolen and owned by the player. The
//!   helicopter is parked on open ground near the boss; the plane is rolled out on the Ambrosia
//!   airstrip when the boss gets there.
//! - Gang colour: gang vehicles are painted in it (the vehicle tint).
//! - Lead it yourself: a job the boss leads is a real fight at the target: armed guards spawn
//!   there when the boss arrives, the squad fights beside the boss, and the job pays when the
//!   guards are down.

use super::*;

use viper::{DrivingStyle, Relationship, Vehicle};

// -------------------------------------------------------------------------------------------------
// Investments (pure)
// -------------------------------------------------------------------------------------------------

pub(crate) const UPGRADE_MAX: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UpgradeKind {
    Armory,
    Intel,
    Fronts,
}

impl UpgradeKind {
    pub(crate) const ALL: [UpgradeKind; 3] = [Self::Armory, Self::Intel, Self::Fronts];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Armory => "Armory",
            Self::Intel => "Intel Network",
            Self::Fronts => "Front Businesses",
        }
    }

    /// Price of the tier after `current` (None at the top).
    pub(crate) fn next_price(self, current: u8) -> Option<u32> {
        let table: [u32; 3] = match self {
            Self::Armory => [40_000, 120_000, 300_000],
            Self::Intel => [30_000, 90_000, 250_000],
            Self::Fronts => [50_000, 150_000, 400_000],
        };
        table.get(current as usize).copied()
    }

    pub(crate) fn tier_name(self, tier: u8) -> &'static str {
        let names: [&'static str; 4] = match self {
            Self::Armory => ["Street pistols", "SMGs", "Assault rifles", "Military grade"],
            Self::Intel => ["None", "Lookouts", "Informants", "Inside men"],
            Self::Fronts => ["None", "Car wash", "Nightclub", "Import business"],
        };
        names[(tier.min(UPGRADE_MAX)) as usize]
    }

    /// What the tier does, for the menu.
    pub(crate) fn effect(self, tier: u8) -> String {
        let u = Upgrades::default().with(self, tier);
        match self {
            Self::Armory => format!("+{}% job odds, backup carries {}", u.odds_bonus(), self.tier_name(tier)),
            Self::Intel => format!("-{}% time on site", u.site_cut_pct()),
            Self::Fronts => format!("+{}% on every score", u.score_bonus_pct()),
        }
    }
}

/// The tiers bought (0..=3 each).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Upgrades {
    pub(crate) armory: u8,
    pub(crate) intel: u8,
    pub(crate) fronts: u8,
}

impl Upgrades {
    pub(crate) fn get(&self, k: UpgradeKind) -> u8 {
        match k {
            UpgradeKind::Armory => self.armory,
            UpgradeKind::Intel => self.intel,
            UpgradeKind::Fronts => self.fronts,
        }
    }

    pub(crate) fn with(mut self, k: UpgradeKind, tier: u8) -> Self {
        let t = tier.min(UPGRADE_MAX);
        match k {
            UpgradeKind::Armory => self.armory = t,
            UpgradeKind::Intel => self.intel = t,
            UpgradeKind::Fronts => self.fronts = t,
        }
        self
    }

    /// Job odds bonus in percentage points.
    pub(crate) fn odds_bonus(&self) -> i32 {
        self.armory as i32 * 5
    }

    /// Cut of the time on site, percent.
    pub(crate) fn site_cut_pct(&self) -> u32 {
        self.intel as u32 * 10
    }

    /// Bonus on every score, percent.
    pub(crate) fn score_bonus_pct(&self) -> u32 {
        [0, 10, 20, 35][self.fronts.min(UPGRADE_MAX) as usize]
    }

    pub(crate) fn encode(&self) -> String {
        format!("{}|{}|{}", self.armory, self.intel, self.fronts)
    }

    pub(crate) fn decode(raw: &str) -> Self {
        let mut it = raw.split('|').map(|v| v.trim().parse::<u8>().unwrap_or(0).min(UPGRADE_MAX));
        Self {
            armory: it.next().unwrap_or(0),
            intel: it.next().unwrap_or(0),
            fronts: it.next().unwrap_or(0),
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Garage (pure)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VehicleClass {
    Car,
    Boat,
    Heli,
    Plane,
}

pub(crate) struct GarageItem {
    pub(crate) label: &'static str,
    pub(crate) class: VehicleClass,
    pub(crate) price: u32,
    /// Names the game shows for the model, best first (matched against the game's catalog).
    pub(crate) names: &'static [&'static str],
}

pub(crate) const GARAGE: [GarageItem; 7] = [
    GarageItem { label: "Off-road pickup", class: VehicleClass::Car, price: 12_000, names: &["Caracara 4x4", "Montagne Pickup", "Reclaimer"] },
    GarageItem { label: "Muscle car", class: VehicleClass::Car, price: 20_000, names: &["'70 Ganado", "Ganado", "Dominator", "Gauntlet"] },
    GarageItem { label: "Luxury SUV", class: VehicleClass::Car, price: 35_000, names: &["XLS", "Baller", "Granger"] },
    GarageItem { label: "Sports car", class: VehicleClass::Car, price: 90_000, names: &["Jugular", "Banshee"] },
    GarageItem { label: "Speedboat", class: VehicleClass::Boat, price: 60_000, names: &["S23 CCS", "Tao", "Speeder", "Jetmax"] },
    GarageItem { label: "Helicopter", class: VehicleClass::Heli, price: 250_000, names: &["Maverick", "Frogger", "Swift", "Volatus", "Supervolito", "Buzzard", "Havok", "Sparrow"] },
    GarageItem { label: "Plane", class: VehicleClass::Plane, price: 350_000, names: &["Lapwing", "Dodo", "Velum", "Luxor", "Shamal", "Vestra", "Mammatus", "Duster", "Cuban"] },
];

/// Words that mark a model the gang should not get (service, trailer, wreck...).
const NOT_GANG_WORDS: &[&str] = &["police", "sheriff", "trailer", "lifeguard", "coast guard", "news", "ambulance", "fire", "army", "military"];

/// Whether a catalog entry (its `name` and full `label`) is the model `want` names.
pub(crate) fn catalog_matches(name: &str, label: &str, want: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let l = label.to_ascii_lowercase();
    let w = want.to_ascii_lowercase();
    if NOT_GANG_WORDS.iter().any(|x| l.contains(x)) {
        return false;
    }
    n == w || l == w || l.ends_with(&format!(" {w}"))
}

pub(crate) fn garage_owned(mask: u32, idx: usize) -> bool {
    idx < 32 && mask & (1 << idx) != 0
}

/// Cut of the trip time: any car or the boat 25%, an aircraft 50%.
pub(crate) fn garage_travel_cut_pct(mask: u32) -> u32 {
    let has = |c: VehicleClass| GARAGE.iter().enumerate().any(|(i, it)| it.class == c && garage_owned(mask, i));
    if has(VehicleClass::Heli) || has(VehicleClass::Plane) {
        50
    } else if has(VehicleClass::Car) || has(VehicleClass::Boat) {
        25
    } else {
        0
    }
}

/// Each owned vehicle adds 3% to every score, at most 15%.
pub(crate) fn garage_score_bonus_pct(mask: u32) -> u32 {
    ((0..GARAGE.len()).filter(|i| garage_owned(mask, *i)).count() as u32 * 3).min(15)
}

/// Game minutes a job takes with the investments and the garage: time on site cut by the
/// Intel Network, the trip cut by the garage.
pub(crate) fn mission_minutes_with(
    kind: MissionKind,
    distance_m: u32,
    time_pct: u32,
    by_manager: bool,
    site_cut_pct: u32,
    travel_cut_pct: u32,
) -> u64 {
    let site = kind.base_minutes() * (100 - site_cut_pct.min(90) as u64) / 100;
    let travel = (distance_m as u64) * 20 / 1000 * (100 - travel_cut_pct.min(90) as u64) / 100;
    let mut total = site + travel;
    if by_manager {
        total = total * MANAGER_DURATION_PCT / 100;
    }
    (total * time_pct.max(1) as u64 / 100).max(10)
}

// -------------------------------------------------------------------------------------------------
// Gang colour (pure)
// -------------------------------------------------------------------------------------------------

pub(crate) const GANG_COLOURS: [(&str, (u8, u8, u8)); 11] = [
    ("Stock paint", (0, 0, 0)),
    ("Red", (200, 16, 30)),
    ("Blue", (20, 60, 210)),
    ("Green", (20, 150, 50)),
    ("Yellow", (250, 200, 20)),
    ("Purple", (120, 30, 200)),
    ("Orange", (240, 110, 10)),
    ("Pink", (240, 60, 160)),
    ("Teal", (0, 170, 170)),
    ("Black", (14, 14, 16)),
    ("White", (235, 235, 235)),
];

pub(crate) fn gang_colour(idx: u8) -> Option<(u8, u8, u8)> {
    match idx {
        0 => None,
        i => GANG_COLOURS.get(i as usize).map(|c| c.1),
    }
}

pub(crate) fn gang_colour_name(idx: u8) -> &'static str {
    GANG_COLOURS.get(idx as usize).map_or("Stock paint", |c| c.0)
}

// -------------------------------------------------------------------------------------------------
// Paying for things
// -------------------------------------------------------------------------------------------------

/// Pays `amount` from the Syndicate Safe first, then the wallet. Err(message) when the two
/// together are short (nothing is taken then).
pub(crate) fn spend(g: &Game<'_>, st: &mut ModState, amount: u32) -> core::result::Result<(), String> {
    let me = g.player().map_err(|_| String::from("Not in the world."))?;
    let cash = me.cash().unwrap_or(0) as u64;
    let have = st.safe + cash;
    if have < amount as u64 {
        return Err(format!(
            "Need {} (Safe {} + wallet {} = {}).",
            fmt_money(amount as u64),
            fmt_money(st.safe),
            fmt_money(cash),
            fmt_money(have)
        ));
    }
    let from_safe = st.safe.min(amount as u64);
    let from_wallet = (amount as u64 - from_safe) as u32;
    if from_wallet > 0 && me.remove_item(Item::CURRENCY_CASH, from_wallet).is_err() {
        return Err(String::from("Could not take the money from your wallet."));
    }
    st.safe -= from_safe;
    Ok(())
}

pub(crate) fn action_buy_upgrade(g: &Game<'_>, state: &Rc<RefCell<ModState>>, kind: UpgradeKind) -> Result<()> {
    let mut st = state.borrow_mut();
    let cur = st.upgrades.get(kind);
    let Some(price) = kind.next_price(cur) else {
        return g.notify(&format!("{} is fully upgraded.", kind.label()));
    };
    if let Err(msg) = spend(g, &mut st, price) {
        drop(st);
        return g.notify(&msg);
    }
    st.upgrades = st.upgrades.with(kind, cur + 1);
    let tier = cur + 1;
    st.push_log(format!("[INVEST] {} -> {} ({})", kind.label(), kind.tier_name(tier), fmt_money(price as u64)));
    save_store(g, &st);
    drop(st);
    g.notify(&format!(
        "{} upgraded to {} for {}: {}.",
        kind.label(),
        kind.tier_name(tier),
        fmt_money(price as u64),
        kind.effect(tier)
    ))
}

// -------------------------------------------------------------------------------------------------
// Garage in the world
// -------------------------------------------------------------------------------------------------

/// The game's model for garage item `idx` (looked up once, then cached).
pub(crate) fn garage_model(g: &Game<'_>, st: &mut ModState, idx: usize) -> Option<(Model, String)> {
    if let Some(Some(hit)) = st.garage_models.get(idx) {
        return Some(hit.clone());
    }
    let item = GARAGE.get(idx)?;
    let catalog = g.vehicle_models();
    let found = item.names.iter().find_map(|want| {
        catalog
            .iter()
            .find(|vm| catalog_matches(&vm.name, &vm.label(), want))
            .map(|vm| (vm.model, vm.label()))
    });
    if let Some(hit) = &found {
        if st.garage_models.len() < GARAGE.len() {
            st.garage_models.resize(GARAGE.len(), None);
        }
        st.garage_models[idx] = Some(hit.clone());
    }
    found
}

/// Where a delivery is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeliveryStage {
    /// Waiting for the model to stream in.
    Loading,
    /// Spawned; the driver gets in next tick (the vehicle finishes its setup first).
    Seating,
    /// A gang driver is bringing it.
    Driving,
    /// Here, the driver still at the wheel: they hand it over when the boss walks up (or after a
    /// while), or drive the boss to the waypoint (Ride to Waypoint).
    Waiting,
    /// The boss rides as a passenger; the driver drives to the waypoint.
    Taxi,
    /// Skip the Trip: the vehicle is held above the waypoint until the ground there loads.
    Skipping,
    /// Handed over; the driver gets out and walks off.
    Arrived,
    /// The plane waits at the airstrip until the boss is close enough to place it.
    AtAirstrip,
    /// Parked for the boss (blip until they get in).
    Parked,
}

pub(crate) struct Delivery {
    pub(crate) item: usize,
    pub(crate) model: Model,
    pub(crate) stage: DeliveryStage,
    pub(crate) vehicle: Option<ScriptHandle>,
    pub(crate) driver: Option<ScriptHandle>,
    pub(crate) blip: Option<Blip>,
    pub(crate) dest: Vec3,
    pub(crate) started_ms: u64,
    pub(crate) stage_ms: u64,
    pub(crate) last_order_ms: u64,
    pub(crate) stuck_told: bool,
    /// The driver's model (requested) when the vehicle comes with a driver.
    pub(crate) driver_model: Option<Model>,
    /// Painted in the gang colour yet (waits for the vehicle's drawable).
    pub(crate) painted: bool,
    /// Where the drive started (to tell a driver who never moves).
    pub(crate) start_pos: Option<Vec3>,
    /// Ride to Waypoint: where the driver takes the boss.
    pub(crate) taxi_to: Option<(f32, f32)>,
    /// Skip the Trip: (x, y, the height it is held at).
    pub(crate) skip_to: Option<(f32, f32, f32)>,
    /// Where the vehicle was placed (the plane: checked once it has settled).
    pub(crate) placed_at: Option<Vec3>,
    pub(crate) placed_checked: bool,
    /// The end of the ride's current leg.
    pub(crate) last_leg: Option<Vec3>,
}

impl Delivery {
    fn new(item: usize, model: Model, stage: DeliveryStage, dest: Vec3, now: u64) -> Self {
        Self {
            item,
            model,
            stage,
            vehicle: None,
            driver: None,
            blip: None,
            dest,
            started_ms: now,
            stage_ms: now,
            last_order_ms: 0,
            stuck_told: false,
            driver_model: None,
            painted: false,
            start_pos: None,
            taxi_to: None,
            skip_to: None,
            placed_at: None,
            placed_checked: false,
            last_leg: None,
        }
    }
}

/// Ambrosia airstrip, east end of the runway, facing west down the 470 m strip.
const AIRSTRIP: (f32, f32, f32) = (-4080.0, 5562.0, 108.1);
const AIRSTRIP_HEADING: f32 = core::f32::consts::FRAC_PI_2;
const AIRSTRIP_PLACE_M: f32 = 300.0;
/// Parked aircraft this close to the plane's spot are moved off the runway first.
const AIRSTRIP_CLEAR_M: f32 = 16.0;
const DELIVERY_DRIVE_MPS: f32 = 22.0;
const DELIVERY_ARRIVE_M: f32 = 18.0;
const DELIVERY_STUCK_MS: u64 = 120_000;
/// A driver whose car has not moved 3 m by then never will (the drive order did nothing).
const DELIVERY_NO_MOVE_MS: u64 = 8_000;
const DELIVERY_FORGET_MS: u64 = 600_000;
/// The boss on foot this close to a waiting vehicle: the driver gets out at once (so the boss
/// never pulls a gang member out of the seat, which makes them fight back).
const HANDOVER_M: f32 = 15.0;
/// A waiting driver hands the vehicle over by themselves after this long.
const HANDOVER_WAIT_MS: u64 = 30_000;
/// Ride to Waypoint / Take the Wheel reach this far from the boss.
const RIDE_REACH_M: f32 = 30.0;
const TAXI_ARRIVE_M: f32 = 30.0;
/// The ride is driven in legs this long (the game ignores a drive order to a far target).
const TAXI_LEG_M: f32 = 150.0;
/// A new leg is ordered once the car is this close to the current one's end.
const TAXI_LEG_REORDER_M: f32 = 60.0;
const TAXI_STUCK_MS: u64 = 40_000;
/// Skip the Trip: held this high over the waypoint until the ground there loads.
const SKIP_HOLD_ABOVE_M: f32 = 40.0;
const SKIP_GIVE_UP_MS: u64 = 25_000;
/// No warp seat-in sooner than this after the boss left a vehicle (the game's seat-in after a
/// warp-out can crash).
const SEAT_IN_GAP_MS: u64 = 2_000;

// Vehicle script commands (hashes as the game's command table lists them).
const CMD_SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595; // (veh, int)
const CMD_SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS: u64 = 0x56B7_0723_DC7E_6882; // (veh, bool)
const CMD_SET_DONT_ALLOW_PLAYER_ENTER_IF_LOCKED: u64 = 0x36FC_48F6_9C23_E0DD; // (veh, bool)
const CMD_GET_VEHICLE_DOOR_LOCK_STATUS: u64 = 0xB0DB_962C_3798_02EB; // (veh) -> int
const CMD_SET_VEHICLE_IS_STOLEN: u64 = 0x200D_A365_93CD_037E; // (veh, bool)
const CMD_IS_VEHICLE_STOLEN: u64 = 0x14E9_193C_DDCC_A2CF; // (veh) -> bool
const CMD_SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER: u64 = 0x12C6_863A_44A5_C057; // (veh, bool)
const CMD_SET_VEHICLE_NEEDS_TO_BE_HOTWIRED: u64 = 0xE0EF_4FFB_6A7C_23C7; // (veh, bool)
const CMD_SET_VEHICLE_UNDRIVEABLE: u64 = 0x8EC5_D56B_9177_B454; // (veh, bool)
const CMD_SET_VEHICLE_INFLUENCES_WANTED_LEVEL: u64 = 0x02AF_E25D_3E7B_D0BF; // (veh, bool)
const CMD_IS_VEHICLE_DRIVEABLE: u64 = 0xF09D_8C86_4792_D64E; // (veh, bool, bool) -> bool
const VEHICLE_UNLOCKED: i32 = 1;

/// The vehicle's lock state, stolen flag and whether it is drivable (for the log).
fn vehicle_access(g: &Game<'_>, v: &Vehicle<'_>) -> Option<(i32, bool, bool)> {
    let h = v.handle().ok()?;
    let mut a = viper::commands::Args::new();
    a.handle(h);
    // SAFETY: (Vehicle) -> int / bool, as the game's command table describes them.
    let lock = unsafe { g.call_by_hash(CMD_GET_VEHICLE_DOOR_LOCK_STATUS, &a, 1) }?.i32();
    let stolen = unsafe { g.call_by_hash(CMD_IS_VEHICLE_STOLEN, &a, 1) }?.bool();
    let mut b = viper::commands::Args::new();
    b.handle(h).bool(false).bool(false);
    // SAFETY: (Vehicle, bool, bool) -> bool.
    let drivable = unsafe { g.call_by_hash(CMD_IS_VEHICLE_DRIVEABLE, &b, 1) }?.bool();
    Some((lock, stolen, drivable))
}

/// Makes a gang vehicle the boss's to take: doors unlocked for the player, not stolen, owned by
/// the player, no hotwiring, drivable, and taking it raises no wanted level.
pub(crate) fn secure_vehicle(g: &Game<'_>, v: &Vehicle<'_>, why: &str) {
    let Ok(h) = v.handle() else { return };
    let before = vehicle_access(g, v);
    let call = |hash: u64, f: &dyn Fn(&mut viper::commands::Args)| {
        let mut a = viper::commands::Args::new();
        a.handle(h);
        f(&mut a);
        // SAFETY: each command takes (Vehicle, int|bool) and returns nothing.
        let _ = unsafe { g.call_by_hash(hash, &a, 0) };
    };
    call(CMD_SET_VEHICLE_DOORS_LOCKED, &|a| {
        a.i32(VEHICLE_UNLOCKED);
    });
    call(CMD_SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS, &|a| {
        a.bool(false);
    });
    call(CMD_SET_DONT_ALLOW_PLAYER_ENTER_IF_LOCKED, &|a| {
        a.bool(false);
    });
    call(CMD_SET_VEHICLE_IS_STOLEN, &|a| {
        a.bool(false);
    });
    call(CMD_SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER, &|a| {
        a.bool(true);
    });
    call(CMD_SET_VEHICLE_NEEDS_TO_BE_HOTWIRED, &|a| {
        a.bool(false);
    });
    call(CMD_SET_VEHICLE_UNDRIVEABLE, &|a| {
        a.bool(false);
    });
    call(CMD_SET_VEHICLE_INFLUENCES_WANTED_LEVEL, &|a| {
        a.bool(false);
    });
    let after = vehicle_access(g, v);
    viper::log!("crime-syndicate: secured gang vehicle ({why}): lock/stolen/drivable {before:?} -> {after:?}");
}

pub(crate) fn approx_sin(mut x: f32) -> f32 {
    for _ in 0..64 {
        if x > core::f32::consts::PI {
            x -= core::f32::consts::TAU;
        } else if x < -core::f32::consts::PI {
            x += core::f32::consts::TAU;
        } else {
            break;
        }
    }
    let s = if x < 0.0 { -1.0 } else { 1.0 };
    let a = if x < 0.0 { -x } else { x };
    let p = a * (core::f32::consts::PI - a);
    s * 16.0 * p / (5.0 * core::f32::consts::PI * core::f32::consts::PI - 4.0 * p)
}

pub(crate) fn approx_cos(x: f32) -> f32 {
    approx_sin(x + core::f32::consts::FRAC_PI_2)
}

pub(crate) fn approx_atan2(y: f32, x: f32) -> f32 {
    let ax = if x < 0.0 { -x } else { x };
    let ay = if y < 0.0 { -y } else { y };
    if ax < 1e-6 && ay < 1e-6 {
        return 0.0;
    }
    let (a, base) = if ax >= ay { (ay / ax, 0.0) } else { (ax / ay, core::f32::consts::FRAC_PI_2) };
    let s = a * a;
    let mut r = ((-0.046_496_474 * s + 0.159_314_22) * s - 0.327_622_76) * s * a + a;
    if ay > ax {
        r = base - r;
    }
    if x < 0.0 {
        r = core::f32::consts::PI - r;
    }
    if y < 0.0 {
        -r
    } else {
        r
    }
}

/// Heading (radians, 0 = north, counter-clockwise) from `from` towards `to`.
pub(crate) fn heading_toward(from: Vec3, to: Vec3) -> f32 {
    approx_atan2(-(to.x - from.x), to.y - from.y)
}

/// A point `dist` m from `c` in direction `angle` (heading convention).
fn ring_point(c: Vec3, angle: f32, dist: f32) -> (f32, f32) {
    (c.x - approx_sin(angle) * dist, c.y + approx_cos(angle) * dist)
}

/// A spot on a road 120-240 m from the boss: behind a world car there, else a ring point.
fn far_road_spot(g: &Game<'_>, me: Vec3, seed: u64) -> Vec3 {
    let mine = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    let mut best: Option<(Vec3, f32)> = None;
    for v in g.vehicles() {
        if Some(v.address()) == mine {
            continue;
        }
        let Ok(p) = v.position() else { continue };
        let d = p.distance(me);
        if !(120.0..=240.0).contains(&d) || (p.z - me.z).abs() > 25.0 {
            continue;
        }
        let h = v.heading().unwrap_or(0.0);
        // 9 m behind it, on its lane.
        let at = Vec3::new(p.x + approx_sin(h) * 9.0, p.y - approx_cos(h) * 9.0, p.z);
        if best.is_none_or(|(_, bd)| (d - 170.0).abs() < (bd - 170.0).abs()) {
            best = Some((at, d));
        }
    }
    if let Some((at, _)) = best {
        return Vec3::new(at.x, at.y, resolve_ground_z(g, at.x, at.y, at.z));
    }
    let angle = (seed % 628) as f32 / 100.0;
    let (x, y) = ring_point(me, angle, 150.0);
    Vec3::new(x, y, resolve_ground_z(g, x, y, me.z))
}

/// A drop-off spot 20-60 m from the boss: behind a world car there (a road or a car park),
/// else level, dry ground on a ring around them.
fn near_drop_spot(g: &Game<'_>, me: Vec3) -> Option<(Vec3, f32)> {
    let mine = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    let mut best: Option<(Vec3, f32, f32)> = None;
    for v in g.vehicles() {
        if Some(v.address()) == mine {
            continue;
        }
        let Ok(p) = v.position() else { continue };
        let d = p.distance(me);
        if !(20.0..=60.0).contains(&d) || (p.z - me.z).abs() > 4.0 || v.speed().unwrap_or(0.0) > 1.0 {
            continue;
        }
        let h = v.heading().unwrap_or(0.0);
        let (x, y) = (p.x + approx_sin(h) * 7.0, p.y - approx_cos(h) * 7.0);
        let z = resolve_ground_z(g, x, y, p.z);
        if (z - p.z).abs() > 1.5 || matches!(g.water_height(Vec3::new(x, y, z)), Ok(Some(_))) {
            continue;
        }
        if best.is_none_or(|(_, _, bd)| d < bd) {
            best = Some((Vec3::new(x, y, z + 0.5), h, d));
        }
    }
    if let Some((at, h, _)) = best {
        return Some((at, h));
    }
    for &r in &[18.0f32, 25.0, 32.0, 12.0] {
        for k in 0..12 {
            let angle = k as f32 * core::f32::consts::TAU / 12.0;
            let (x, y) = ring_point(me, angle, r);
            let z = resolve_ground_z(g, x, y, me.z);
            if (z - me.z).abs() > 3.0 || matches!(g.water_height(Vec3::new(x, y, z)), Ok(Some(_))) {
                continue;
            }
            let flat = [(2.5f32, 0.0f32), (-2.5, 0.0), (0.0, 3.0), (0.0, -3.0)]
                .iter()
                .all(|(dx, dy)| (resolve_ground_z(g, x + dx, y + dy, z) - z).abs() < 0.8);
            if flat {
                let at = Vec3::new(x, y, z + 0.5);
                return Some((at, heading_toward(at, me)));
            }
        }
    }
    None
}

/// The water point closest to `c` within `max_r` m, and one about `far` m away.
fn water_near(g: &Game<'_>, c: Vec3, radii: &[f32]) -> Option<Vec3> {
    for &r in radii {
        for k in 0..16 {
            let angle = k as f32 * core::f32::consts::TAU / 16.0;
            let (x, y) = if r == 0.0 { (c.x, c.y) } else { ring_point(c, angle, r) };
            if let Ok(Some(h)) = g.water_height(Vec3::new(x, y, c.z)) {
                // Not a puddle: water a metre below the probe reads as no ground there.
                let ground = engine::ground_z(Vec3::new(x, y, h + 30.0));
                if ground.is_none_or(|gz| gz < h - 1.0) {
                    return Some(Vec3::new(x, y, h + 0.4));
                }
            }
            if r == 0.0 {
                break;
            }
        }
    }
    None
}

/// Open, flat ground 30-60 m from the boss with clear sky above (for the helicopter).
fn open_ground_near(g: &Game<'_>, me: Vec3) -> Option<Vec3> {
    for &r in &[35.0f32, 50.0, 60.0, 28.0] {
        for k in 0..12 {
            let angle = k as f32 * core::f32::consts::TAU / 12.0;
            let (x, y) = ring_point(me, angle, r);
            let z = resolve_ground_z(g, x, y, me.z);
            if (z - me.z).abs() > 6.0 {
                continue;
            }
            if let Ok(Some(_)) = g.water_height(Vec3::new(x, y, z)) {
                continue;
            }
            let flat = [(4.0f32, 0.0f32), (-4.0, 0.0), (0.0, 4.0), (0.0, -4.0)].iter().all(|(dx, dy)| {
                (resolve_ground_z(g, x + dx, y + dy, z) - z).abs() < 1.0
            });
            if !flat {
                continue;
            }
            let sky = g.raycast(Vec3::new(x, y, z + 1.5), Vec3::new(x, y, z + 40.0), Hits::MAP, None);
            if matches!(sky, Ok(None)) {
                return Some(Vec3::new(x, y, z + 0.6));
            }
        }
    }
    None
}

/// Paints `v` in the gang colour. Only once the vehicle has a drawable (its tint reads back):
/// the tint command on a vehicle that is not set up yet (just spawned, or out of render range)
/// crashed the game (2026-12-10). Returns whether it is done (or there is nothing to paint).
fn paint(st: &ModState, v: &Vehicle<'_>) -> bool {
    let Some((r, gg, b)) = gang_colour(st.colour) else { return true };
    if v.tint().is_err() {
        return false;
    }
    v.set_tint(r, gg, b).is_ok()
}

/// Selecting a garage row: buy it, or (owned) have it brought.
pub(crate) fn action_garage_row(g: &Game<'_>, state: &Rc<RefCell<ModState>>, idx: usize) -> Result<()> {
    let Some(item) = GARAGE.get(idx) else { return Ok(()) };
    let mut st = state.borrow_mut();
    let Some((model, label)) = garage_model(g, &mut st, idx) else {
        drop(st);
        return g.notify(&format!("No {} model found in this game version yet.", item.label.to_ascii_lowercase()));
    };
    if !garage_owned(st.garage, idx) {
        if let Err(msg) = spend(g, &mut st, item.price) {
            drop(st);
            return g.notify(&msg);
        }
        st.garage |= 1 << idx;
        st.push_log(format!("[GARAGE] Bought {} ({}) for {}", item.label, label, fmt_money(item.price as u64)));
        save_store(g, &st);
        drop(st);
        return g.notify(&format!(
            "Bought a {} ({}) for {}. Select it again to have it brought to you.",
            item.label.to_ascii_lowercase(),
            label,
            fmt_money(item.price as u64)
        ));
    }
    let me = g.player()?;
    let me_pos = me.position()?;
    if st.deliveries.iter().any(|d| d.item == idx && !matches!(d.stage, DeliveryStage::Parked | DeliveryStage::AtAirstrip)) {
        drop(st);
        return g.notify(&format!("Your {} is already on its way.", item.label.to_ascii_lowercase()));
    }
    // One of each in the world: the old one goes (unless the boss sits in it).
    let mine = me.vehicle().ok().flatten().map(|v| v.address());
    let mut i = 0;
    while i < st.deliveries.len() {
        if st.deliveries[i].item == idx {
            let d = st.deliveries.remove(i);
            forget_delivery(g, &d, mine);
        } else {
            i += 1;
        }
    }
    let now = g.now_ms();
    let dest = match item.class {
        VehicleClass::Car => me_pos,
        VehicleClass::Boat => match water_near(g, me_pos, &[0.0, 10.0, 20.0, 35.0, 50.0, 70.0]) {
            Some(w) => w,
            None => {
                drop(st);
                return g.notify("No open water near you. Go to a shore or a dock and call the boat again.");
            }
        },
        VehicleClass::Heli => match open_ground_near(g, me_pos) {
            Some(p) => p,
            None => {
                drop(st);
                return g.notify("No open, flat ground near you for the helicopter. Try a car park, a field or a rooftop helipad.");
            }
        },
        VehicleClass::Plane => Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2),
    };
    let stage = if item.class == VehicleClass::Plane { DeliveryStage::AtAirstrip } else { DeliveryStage::Loading };
    let mut d = Delivery::new(idx, model, stage, dest, now);
    let msg = match item.class {
        VehicleClass::Car => format!("A gang driver is bringing your {} ({}).", item.label.to_ascii_lowercase(), label),
        VehicleClass::Boat => format!("Your speedboat ({}) is being brought to the water near you.", label),
        VehicleClass::Heli => format!("Your helicopter ({}) is being dropped off on open ground near you.", label),
        VehicleClass::Plane => {
            if let Ok(b) = g.add_blip(BlipType::LOCATION, dest) {
                let _ = g.set_blip_style(b, BlipType::GREEN, true);
                let _ = g.set_blip_name(b, "Gang plane");
                d.blip = Some(b);
            }
            let _ = g.set_waypoint(dest);
            let km = me_pos.distance(dest) / 1000.0;
            format!(
                "Your plane ({}) is at the Ambrosia airstrip, east end of the runway ({:.1} km, green blip, waypoint set). It is rolled out when you get there.",
                label, km
            )
        }
    };
    st.push_log(format!("[GARAGE] Called {}", item.label));
    st.deliveries.push(d);
    drop(st);
    let _ = g.subtitle(&msg, 6000);
    g.notify(&msg)
}

/// Takes a delivery out of the world: its blip goes, the vehicle too unless the boss is in it.
pub(crate) fn forget_delivery(g: &Game<'_>, d: &Delivery, boss_car: Option<usize>) {
    if let Some(b) = d.blip {
        let _ = g.remove_blip(b);
    }
    if let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) {
        if Some(v.address()) != boss_car {
            if let Some(p) = d.driver.and_then(|h| g.ped_from_handle(h)) {
                let _ = p.entity().delete();
            }
            let _ = v.entity().delete();
        }
    }
}

/// Spawns the delivery's vehicle at `at` (and a driver unless `parked`).
fn spawn_delivery(g: &Game<'_>, st: &ModState, d: &mut Delivery, at: Vec3, heading: f32, with_driver: bool) -> Result<()> {
    if !g.request_model(d.model)? {
        return Err(viper::Error::ModelStreaming);
    }
    // A gang member drives (a soldier's own face when it's in memory), never a guard or a cop.
    let driver_model = with_driver.then(|| {
        let preferred = st
            .soldiers
            .iter()
            .find(|s| matches!(s.status, SoldierStatus::Available))
            .map_or(0, |s| s.model_hash);
        pick_gang_model(g, preferred, d.item)
    });
    if let Some(m) = driver_model {
        if !g.request_model(m)? {
            return Err(viper::Error::ModelStreaming);
        }
    }
    // Nothing else touches the vehicle this tick: it finishes its setup first (`seat_driver`).
    let v = g.spawn_vehicle(d.model, at, heading)?;
    d.vehicle = v.handle().ok();
    d.placed_at = Some(at);
    viper::log!("crime-syndicate: delivery {} spawned at ({:.0}, {:.0}, {:.1})", GARAGE[d.item].label, at.x, at.y, at.z);
    d.driver_model = driver_model;
    let _ = g.release_model(d.model);
    Ok(())
}

/// Makes `p` a calm gang member: the player's side, no fighting the boss.
fn make_friendly(p: &Ped<'_>) {
    let _ = p.set_relationship_group(RelationshipGroup::PLAYER);
}

/// A tick after the spawn: repair, unlock, blip, paint (when it can) and put the driver in.
fn seat_driver(g: &Game<'_>, st: &ModState, d: &mut Delivery, v: &Vehicle<'_>) {
    let _ = v.repair();
    let _ = v.set_engine_on(d.driver_model.is_some(), true, false);
    secure_vehicle(g, v, "spawned");
    if d.blip.is_none() {
        if let Ok(b) = g.add_blip_on_vehicle(BlipType::CAR, v) {
            let _ = g.set_blip_style(b, BlipType::GREEN, true);
            let _ = g.set_blip_name(b, &format!("Gang {}", GARAGE[d.item].label.to_ascii_lowercase()));
            d.blip = Some(b);
        }
    }
    d.painted = paint(st, v);
    let Some(m) = d.driver_model.take() else { return };
    if let Ok(at) = v.position() {
        let h = v.heading().unwrap_or(0.0);
        if let Ok(p) = g.spawn_ped(m, Vec3::new(at.x + approx_cos(h) * 2.6, at.y + approx_sin(h) * 2.6, at.z), h) {
            make_friendly(&p);
            let _ = p.put_in_vehicle(v, Seat::Driver);
            d.driver = p.handle().ok();
            viper::log!("crime-syndicate: delivery driver model {:#x}", m.hash());
        }
    }
    let _ = g.release_model(m);
}

/// The driver gets out and the vehicle is the boss's. `now_out`: at once (the boss is close),
/// else with the normal exit.
fn hand_over(g: &Game<'_>, d: &mut Delivery, v: &Vehicle<'_>, now_out: bool, now: u64) {
    secure_vehicle(g, v, "handed over");
    if let Some(drv) = d.driver.and_then(|h| g.ped_from_handle(h)) {
        let _ = drv.clear_tasks();
        make_friendly(&drv);
        let _ = if now_out { drv.leave_vehicle_warp(v) } else { drv.leave_vehicle(v) };
    }
    d.stage = DeliveryStage::Arrived;
    d.stage_ms = now;
}

/// The delivery whose vehicle is closest to the boss (within `reach` m), of the classes `ok`.
fn nearest_delivery(g: &Game<'_>, st: &ModState, me_pos: Vec3, reach: f32, ok: &[VehicleClass]) -> Option<usize> {
    st.deliveries
        .iter()
        .enumerate()
        .filter(|(_, d)| ok.contains(&GARAGE[d.item].class))
        .filter_map(|(i, d)| {
            let v = d.vehicle.and_then(|h| g.vehicle_from_handle(h))?;
            let dist = v.position().ok()?.distance(me_pos);
            (dist <= reach).then_some((i, dist))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Garage > Ride to Waypoint: the gang driver drives the boss (a passenger) to the map waypoint.
pub(crate) fn action_ride(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let Some((wx, wy)) = g.waypoint() else {
        return g.notify("Set a map waypoint first, then pick Ride to Waypoint.");
    };
    let me = g.player()?;
    if me.vehicle()?.is_some() {
        return g.notify("Get out first: Ride to Waypoint puts you in the passenger seat of your called car.");
    }
    let me_pos = me.position()?;
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    if now.saturating_sub(st.boss_in_car_ms) < SEAT_IN_GAP_MS {
        drop(st);
        return g.notify("One moment, then try again.");
    }
    let Some(i) = nearest_delivery(g, &st, me_pos, RIDE_REACH_M, &[VehicleClass::Car]) else {
        drop(st);
        return g.notify("Call one of your cars first (Garage). Ride to Waypoint works within 30 m of it.");
    };
    let d = &mut st.deliveries[i];
    if matches!(d.stage, DeliveryStage::Loading | DeliveryStage::Seating | DeliveryStage::Driving | DeliveryStage::Taxi | DeliveryStage::Skipping) {
        drop(st);
        return g.notify("Wait until your car is here.");
    }
    let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else { return Ok(()) };
    let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
    let Some(drv) = drv else {
        drop(st);
        return g.notify("Your driver has gone. Drive it yourself, or call the car again for a driver.");
    };
    if v.passenger_seats().unwrap_or(0) == 0 {
        drop(st);
        return g.notify("This car has no passenger seat.");
    }
    if drv.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
        let _ = drv.clear_tasks();
        drv.put_in_vehicle(&v, Seat::Driver)?;
    }
    make_friendly(&drv);
    secure_vehicle(g, &v, "ride");
    let _ = v.set_engine_on(true, true, false);
    // A pending walk-in task would take the boss straight back out of the seat.
    let _ = me.clear_tasks();
    // In the back, like a taxi: from the front passenger seat the game shuffles the player over
    // to the wheel, which pulled them back out past the driver (headless test 2026-12-10).
    let seat = if v.passenger_seats().unwrap_or(0) >= 2 { Seat::Passenger(1) } else { Seat::Passenger(0) };
    let seated = me.put_in_vehicle(&v, seat);
    viper::log!("crime-syndicate: ride: boss to seat {seat:?}: {seated:?}");
    seated?;
    d.stage = DeliveryStage::Taxi;
    d.stage_ms = now;
    d.taxi_to = Some((wx, wy));
    d.start_pos = None;
    d.last_order_ms = 0;
    d.last_leg = None;
    d.stuck_told = false;
    st.push_log(String::from("[GARAGE] Ride to the waypoint"));
    drop(st);
    let km = me_pos.distance(Vec3::new(wx, wy, me_pos.z)) / 1000.0;
    g.notify(&format!("Riding to your waypoint ({km:.1} km). Garage > Skip the Trip takes you straight there."))
}

/// Garage > Skip the Trip: the gang vehicle the boss sits in goes straight to the waypoint.
pub(crate) fn action_skip_trip(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let Some((wx, wy)) = g.waypoint() else {
        return g.notify("Set a map waypoint first.");
    };
    let me = g.player()?;
    let Some(mine) = me.vehicle()? else {
        return g.notify("Skip the Trip works while you sit in a gang car you called (Ride to Waypoint, or at the wheel).");
    };
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    let found = st.deliveries.iter().position(|d| {
        GARAGE[d.item].class == VehicleClass::Car
            && d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == mine.address())
    });
    let i = match found {
        Some(i) => i,
        None => {
            // A gang car the boss already took over is no longer tracked: track it again.
            let Some(item) = (0..GARAGE.len()).find(|i| {
                GARAGE[*i].class == VehicleClass::Car
                    && st.garage_models.get(*i).and_then(|m| m.as_ref()).is_some_and(|m| Ok(m.0) == mine.model())
            }) else {
                drop(st);
                return g.notify("Skip the Trip works only in a gang car you called from the Garage.");
            };
            let mut d = Delivery::new(item, mine.model()?, DeliveryStage::Parked, me.position()?, now);
            d.vehicle = mine.handle().ok();
            st.deliveries.push(d);
            st.deliveries.len() - 1
        }
    };
    let ground = engine::terrain_height(wx, wy).unwrap_or(me.position()?.z);
    let high = ground + SKIP_HOLD_ABOVE_M;
    let d = &mut st.deliveries[i];
    d.skip_to = Some((wx, wy, high));
    d.stage = DeliveryStage::Skipping;
    d.stage_ms = now;
    let _ = mine.set_position(Vec3::new(wx, wy, high));
    let _ = mine.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    st.push_log(String::from("[GARAGE] Skipped the trip"));
    drop(st);
    viper::log!("crime-syndicate: skip the trip to ({wx:.0}, {wy:.0}), held at {high:.1}");
    g.subtitle("Skipping the trip...", 3000).map(|_| ())
}

/// Garage > Take the Wheel: the boss gets in the called car (or boat) at once, the driver out.
pub(crate) fn action_take_wheel(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let me = g.player()?;
    if me.vehicle()?.is_some() {
        return g.notify("You're already in a vehicle.");
    }
    let me_pos = me.position()?;
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    if now.saturating_sub(st.boss_in_car_ms) < SEAT_IN_GAP_MS {
        drop(st);
        return g.notify("One moment, then try again.");
    }
    let Some(i) = nearest_delivery(g, &st, me_pos, RIDE_REACH_M, &[VehicleClass::Car, VehicleClass::Boat, VehicleClass::Heli, VehicleClass::Plane]) else {
        drop(st);
        return g.notify("No called gang vehicle within 30 m.");
    };
    let d = &mut st.deliveries[i];
    let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else { return Ok(()) };
    secure_vehicle(g, &v, "take the wheel");
    if let Some(drv) = d.driver.and_then(|h| g.ped_from_handle(h)) {
        if drv.vehicle().ok().flatten().map(|x| x.address()) == Some(v.address()) {
            let _ = drv.clear_tasks();
            let _ = drv.leave_vehicle_warp(&v);
        }
    }
    if matches!(d.stage, DeliveryStage::Driving | DeliveryStage::Waiting | DeliveryStage::Taxi) {
        d.stage = DeliveryStage::Arrived;
        d.stage_ms = now;
    }
    drop(st);
    // A pending walk-in task would take the boss straight back out of the seat.
    let _ = me.clear_tasks();
    let Ok(vh) = v.handle() else { return Ok(()) };
    seat_at_wheel(g, vh, 0)
}

/// Seats the boss at the wheel of `vh`. The game now and then refuses the seat for a moment
/// (headless test 2026-12-10: refused, then a seat-in 2 s later held), so it tries again.
fn seat_at_wheel(g: &Game<'_>, vh: ScriptHandle, attempt: u32) -> Result<()> {
    let Some(v) = g.vehicle_from_handle(vh) else { return Ok(()) };
    let me = g.player()?;
    if me.vehicle()?.is_some_and(|x| x.address() == v.address()) {
        return Ok(());
    }
    let r = me.enter(&v);
    viper::log!("crime-syndicate: take the wheel (try {}): {r:?}", attempt + 1);
    match r {
        Ok(()) => {
            let _ = v.set_engine_on(true, true, false);
            Ok(())
        }
        Err(_) if attempt < 6 => {
            g.after(400, move |g| seat_at_wheel(g, vh, attempt + 1));
            Ok(())
        }
        Err(_) => g.notify("Couldn't get you in. Walk up and get in as usual: it's unlocked."),
    }
}

/// Moves every delivery on, once a second.
pub(crate) fn tick_deliveries(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let boss_car = me.vehicle().ok().flatten().map(|v| v.address());
    if boss_car.is_some() {
        st.boss_in_car_ms = now;
    }
    if st.deliveries.is_empty() {
        return;
    }
    let mut deliveries = core::mem::take(&mut st.deliveries);
    let mut notes: Vec<String> = Vec::new();
    deliveries.retain_mut(|d| {
        let item = &GARAGE[d.item];
        let veh = d.vehicle.and_then(|h| g.vehicle_from_handle(h));
        if !d.painted && !matches!(d.stage, DeliveryStage::Loading | DeliveryStage::AtAirstrip | DeliveryStage::Seating) {
            if let Some(v) = &veh {
                d.painted = paint(st, v);
            }
        }
        // The boss got in by themselves: it's theirs now (the driver, if any, walks off).
        if let (Some(v), Some(bc)) = (&veh, boss_car) {
            let tracked = matches!(d.stage, DeliveryStage::Driving | DeliveryStage::Taxi | DeliveryStage::Skipping);
            if v.address() == bc && !tracked {
                if let Some(drv) = d.driver.and_then(|h| g.ped_from_handle(h)) {
                    let driver_in = drv.vehicle().ok().flatten().map(|x| x.address()) == Some(bc);
                    if driver_in && d.stage == DeliveryStage::Waiting {
                        // The boss got in beside the driver: a ride to the waypoint if there is
                        // one, else the driver hands over when the wait is up.
                        if let Some(wp) = g.waypoint() {
                            d.stage = DeliveryStage::Taxi;
                            d.stage_ms = now;
                            d.taxi_to = Some(wp);
                            d.start_pos = None;
                            d.last_order_ms = 0;
                            d.last_leg = None;
                            d.stuck_told = false;
                            notes.push(String::from("Riding to your waypoint. Garage > Skip the Trip takes you straight there."));
                            return true;
                        }
                        // No waypoint: the Waiting stage below hands it over when the wait is up.
                    } else {
                        if !driver_in {
                            let _ = drv.wander();
                        }
                        if let Some(b) = d.blip.take() {
                            let _ = g.remove_blip(b);
                        }
                        viper::log!("crime-syndicate: boss took the {}", item.label);
                        return false;
                    }
                } else {
                    if let Some(b) = d.blip.take() {
                        let _ = g.remove_blip(b);
                    }
                    viper::log!("crime-syndicate: boss took the {}", item.label);
                    return false;
                }
            }
        }
        match d.stage {
            DeliveryStage::Loading => {
                let (at, heading, driver) = match item.class {
                    VehicleClass::Car => {
                        let at = far_road_spot(g, me_pos, now);
                        (at, heading_toward(at, me_pos), true)
                    }
                    VehicleClass::Boat => match water_near(g, d.dest, &[190.0, 160.0, 130.0, 100.0]) {
                        Some(at) => (at, heading_toward(at, d.dest), true),
                        None => (d.dest, heading_toward(d.dest, me_pos), false),
                    },
                    VehicleClass::Heli | VehicleClass::Plane => (d.dest, heading_toward(d.dest, me_pos), false),
                };
                match spawn_delivery(g, st, d, at, heading, driver) {
                    Ok(()) => {
                        d.stage = DeliveryStage::Seating;
                        d.stage_ms = now;
                    }
                    Err(viper::Error::ModelStreaming) if now.saturating_sub(d.started_ms) < 20_000 => {}
                    Err(e) => {
                        viper::log!("crime-syndicate: delivery spawn failed: {e:?}");
                        notes.push(format!("Could not bring your {} right now. Try again elsewhere.", item.label.to_ascii_lowercase()));
                        if let Some(b) = d.blip.take() {
                            let _ = g.remove_blip(b);
                        }
                        return false;
                    }
                }
                true
            }
            DeliveryStage::AtAirstrip => {
                let dx = me_pos.x - d.dest.x;
                let dy = me_pos.y - d.dest.y;
                if dx * dx + dy * dy > AIRSTRIP_PLACE_M * AIRSTRIP_PLACE_M {
                    return true;
                }
                // Parked aircraft on the spot would knock the plane off its wheels: move them off.
                let mut cleared = 0;
                for other in g.vehicles() {
                    if Some(other.address()) == boss_car {
                        continue;
                    }
                    let near = other.position().is_ok_and(|p| {
                        let (ex, ey) = (p.x - d.dest.x, p.y - d.dest.y);
                        ex * ex + ey * ey < AIRSTRIP_CLEAR_M * AIRSTRIP_CLEAR_M
                    });
                    if near && other.is_ambient().unwrap_or(false) && other.driver().ok().flatten().is_none() {
                        if other.entity().delete().is_ok() {
                            cleared += 1;
                        }
                    }
                }
                let z = engine::ground_z(Vec3::new(d.dest.x, d.dest.y, d.dest.z + 30.0))
                    .filter(|z| (z - d.dest.z).abs() < 3.0)
                    .unwrap_or(d.dest.z);
                let at = Vec3::new(d.dest.x, d.dest.y, z + 0.8);
                match spawn_delivery(g, st, d, at, AIRSTRIP_HEADING, false) {
                    Ok(()) => {
                        viper::log!("crime-syndicate: plane placed on the airstrip at z {:.1} ({} parked vehicle(s) moved off)", at.z, cleared);
                        if let Some(b) = d.blip.take() {
                            let _ = g.remove_blip(b);
                        }
                        d.stage = DeliveryStage::Seating;
                        d.stage_ms = now;
                    }
                    Err(viper::Error::ModelStreaming) => {
                        if now.saturating_sub(d.stage_ms) > 30_000 && !d.stuck_told {
                            d.stuck_told = true;
                            viper::log!("crime-syndicate: plane model still streaming after 30 s");
                        }
                    }
                    Err(e) => {
                        viper::log!("crime-syndicate: plane spawn failed: {e:?}");
                        notes.push(String::from("Your plane couldn't be rolled out here. Call it again from the Garage."));
                        if let Some(b) = d.blip.take() {
                            let _ = g.remove_blip(b);
                        }
                        return false;
                    }
                }
                true
            }
            DeliveryStage::Seating => {
                let Some(v) = veh else {
                    viper::log!("crime-syndicate: delivery {} vanished right after spawning", item.label);
                    return false;
                };
                seat_driver(g, st, d, &v);
                d.stage_ms = now;
                if d.driver.is_some() {
                    d.stage = DeliveryStage::Driving;
                } else {
                    d.stage = DeliveryStage::Parked;
                    notes.push(match item.class {
                        VehicleClass::Plane => String::from("Your plane is on the Ambrosia runway, east end, facing down the strip (green blip)."),
                        _ => format!("Your {} is parked near you (green blip).", item.label.to_ascii_lowercase()),
                    });
                }
                true
            }
            DeliveryStage::Driving => {
                let Some(v) = veh else { return false };
                let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
                let Ok(vp) = v.position() else { return true };
                let target = if item.class == VehicleClass::Boat { d.dest } else { me_pos };
                let dist = vp.distance(target);
                let Some(drv) = drv else {
                    secure_vehicle(g, &v, "driver lost");
                    d.stage = DeliveryStage::Parked;
                    d.stage_ms = now;
                    return true;
                };
                let start = *d.start_pos.get_or_insert(vp);
                let never_moved = vp.distance(start) < 3.0 && now.saturating_sub(d.stage_ms) > DELIVERY_NO_MOVE_MS;
                let held_up = now.saturating_sub(d.stage_ms) > DELIVERY_STUCK_MS;
                if dist > DELIVERY_ARRIVE_M && (never_moved || held_up) {
                    // The driver can't get through (or the game didn't take the drive order):
                    // the car is dropped off near the boss instead, the driver still at the wheel.
                    let drop = if item.class == VehicleClass::Boat {
                        Some((d.dest, heading_toward(d.dest, me_pos)))
                    } else {
                        near_drop_spot(g, me_pos)
                    };
                    match drop {
                        Some((at, h)) => {
                            let _ = v.set_position(at);
                            let _ = v.set_heading(h);
                            viper::log!(
                                "crime-syndicate: delivery {} dropped off at ({:.0}, {:.0}) ({})",
                                item.label,
                                at.x,
                                at.y,
                                if never_moved { "the drive order did nothing" } else { "held up" }
                            );
                        }
                        None => {
                            if !d.stuck_told {
                                d.stuck_told = true;
                                notes.push(format!(
                                    "Your {} is {:.0} m away (green blip): no room to drop it off here.",
                                    item.label.to_ascii_lowercase(),
                                    dist
                                ));
                            }
                            return true;
                        }
                    }
                } else if dist > DELIVERY_ARRIVE_M {
                    if item.class == VehicleClass::Car && me_pos.distance(d.dest) > 25.0 {
                        d.dest = me_pos;
                        d.last_order_ms = 0;
                    }
                    if now.saturating_sub(d.last_order_ms) >= 6_000 {
                        let stop = if item.class == VehicleClass::Boat { 6.0 } else { 10.0 };
                        let _ = drv.drive_to(&v, target, DELIVERY_DRIVE_MPS, DrivingStyle::NORMAL, stop);
                        d.last_order_ms = now;
                    }
                    return true;
                } else {
                    viper::log!("crime-syndicate: delivery {} drove up to the boss", item.label);
                }
                let _ = drv.clear_tasks();
                secure_vehicle(g, &v, "arrived");
                d.stage = DeliveryStage::Waiting;
                d.stage_ms = now;
                notes.push(match item.class {
                    VehicleClass::Car => format!(
                        "Your {} is here (green blip). Walk up and the driver hands it over, or pick Garage > Ride to Waypoint.",
                        item.label.to_ascii_lowercase()
                    ),
                    _ => format!("Your {} is here (green blip). Walk up and the driver hands it over.", item.label.to_ascii_lowercase()),
                });
                true
            }
            DeliveryStage::Waiting => {
                let Some(v) = veh else { return false };
                let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
                let seated = drv.as_ref().and_then(|p| p.vehicle().ok().flatten()).is_some_and(|x| x.address() == v.address());
                if !seated {
                    secure_vehicle(g, &v, "driver out");
                    d.stage = DeliveryStage::Arrived;
                    d.stage_ms = now;
                    return true;
                }
                let near = boss_car.is_none() && v.position().is_ok_and(|p| p.distance(me_pos) <= HANDOVER_M);
                if boss_car == Some(v.address()) && now.saturating_sub(d.stage_ms) <= HANDOVER_WAIT_MS {
                    return true;
                }
                if near || now.saturating_sub(d.stage_ms) > HANDOVER_WAIT_MS {
                    viper::log!("crime-syndicate: {} handed over ({})", item.label, if near { "boss walked up" } else { "waited long enough" });
                    hand_over(g, d, &v, near, now);
                }
                true
            }
            DeliveryStage::Taxi => {
                let Some(v) = veh else { return false };
                let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
                let in_car = boss_car == Some(v.address());
                let Some(drv) = drv.filter(|_| in_car) else {
                    // The boss got out (or the driver is gone): the ride is over.
                    hand_over(g, d, &v, false, now);
                    return true;
                };
                let Ok(vp) = v.position() else { return true };
                let Some((tx, ty)) = d.taxi_to else { return true };
                let target = Vec3::new(tx, ty, vp.z);
                if vp.distance(target) <= TAXI_ARRIVE_M {
                    viper::log!("crime-syndicate: ride arrived");
                    notes.push(String::from("You're at your waypoint."));
                    let _ = drv.clear_tasks();
                    hand_over(g, d, &v, false, now);
                    return true;
                }
                // The game's drive order does nothing for a far target (live 2026-12-10: 900 m
                // never moved, 160 m drove), so the trip goes in legs of about 150 m along the
                // line to the waypoint; each leg is ordered again as the car gets close to it.
                let to_wp = vp.distance(target);
                let leg = if to_wp > TAXI_LEG_M {
                    let k = TAXI_LEG_M / to_wp;
                    let (lx, ly) = (vp.x + (tx - vp.x) * k, vp.y + (ty - vp.y) * k);
                    Vec3::new(lx, ly, resolve_ground_z(g, lx, ly, vp.z))
                } else {
                    target
                };
                // Moving at all? Measured over a 20 s window, from where the window started.
                let start = *d.start_pos.get_or_insert(vp);
                if vp.distance(start) >= 8.0 {
                    d.start_pos = Some(vp);
                    d.stage_ms = now;
                } else if !d.stuck_told && now.saturating_sub(d.stage_ms) > TAXI_STUCK_MS {
                    d.stuck_told = true;
                    viper::log!("crime-syndicate: ride: the car hasn't moved for {} s", TAXI_STUCK_MS / 1000);
                    notes.push(String::from("Your driver is stuck. Use Garage > Skip the Trip, or get out and take the wheel."));
                }
                let near_leg = d.last_leg.is_some_and(|l| l.distance(vp) < TAXI_LEG_REORDER_M);
                if d.last_order_ms == 0 || near_leg || now.saturating_sub(d.last_order_ms) >= 15_000 {
                    let _ = drv.drive_to(&v, leg, DELIVERY_DRIVE_MPS, DrivingStyle::NORMAL, 8.0);
                    d.last_order_ms = now;
                    d.last_leg = Some(leg);
                }
                true
            }
            DeliveryStage::Skipping => {
                let Some(v) = veh else { return false };
                let Some((x, y, high)) = d.skip_to else { return false };
                let waited = now.saturating_sub(d.stage_ms);
                let ground = if waited >= 1_500 {
                    engine::ground_z(Vec3::new(x, y, high)).filter(|z| *z < high - 1.0)
                } else {
                    None
                };
                let landed = match ground {
                    Some(z) => Some(z + 1.0),
                    None if waited > SKIP_GIVE_UP_MS => engine::terrain_height(x, y).map(|z| z + 2.0),
                    None => None,
                };
                match landed {
                    Some(z) => {
                        if let Some(w) = g.water_height(Vec3::new(x, y, z)).ok().flatten().filter(|w| *w > z) {
                            viper::log!("crime-syndicate: skip: the waypoint is on water ({w:.1})");
                        }
                        let _ = v.set_position(Vec3::new(x, y, z));
                        let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                        viper::log!("crime-syndicate: skip: placed at ({x:.0}, {y:.0}, {z:.1}) after {waited} ms");
                        d.skip_to = None;
                        notes.push(String::from("You're at your waypoint."));
                        let drv_seated = d
                            .driver
                            .and_then(|h| g.ped_from_handle(h))
                            .and_then(|p| p.vehicle().ok().flatten().map(|x| x.address()))
                            == Some(v.address());
                        if drv_seated && boss_car == Some(v.address()) {
                            hand_over(g, d, &v, false, now);
                        } else {
                            d.stage = DeliveryStage::Parked;
                            d.stage_ms = now;
                        }
                    }
                    None => {
                        let _ = v.set_position(Vec3::new(x, y, high));
                        let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                    }
                }
                true
            }
            DeliveryStage::Arrived => {
                if now.saturating_sub(d.stage_ms) >= 3_000 {
                    if let Some(p) = d.driver.and_then(|h| g.ped_from_handle(h)) {
                        if p.vehicle().ok().flatten().is_none() {
                            if item.class == VehicleClass::Boat {
                                // Out of the boat and in the water: up onto the shore by the boss.
                                let _ = p.teleport(Vec3::new(me_pos.x + 2.0, me_pos.y + 1.0, me_pos.z));
                            }
                            let _ = p.wander();
                        }
                    }
                    d.stage = DeliveryStage::Parked;
                    d.stage_ms = now;
                }
                true
            }
            DeliveryStage::Parked => {
                if veh.is_none() {
                    if let Some(b) = d.blip.take() {
                        let _ = g.remove_blip(b);
                    }
                    if item.class == VehicleClass::Plane && now.saturating_sub(d.stage_ms) < 15_000 {
                        viper::log!("crime-syndicate: the plane was removed by the game right after it was placed");
                        notes.push(String::from("Your plane was removed by the game. Call it again from the Garage."));
                    }
                    return false;
                }
                if let (false, Some(v), Some(at)) = (d.placed_checked, &veh, d.placed_at) {
                    if now.saturating_sub(d.stage_ms) >= 5_000 {
                        d.placed_checked = true;
                        if let Ok(p) = v.position() {
                            viper::log!(
                                "crime-syndicate: {} settled at ({:.0}, {:.0}, {:.1}), {:.1} m from where it was placed",
                                item.label,
                                p.x,
                                p.y,
                                p.z,
                                p.distance(at)
                            );
                        }
                    }
                }
                if now.saturating_sub(d.stage_ms) > DELIVERY_FORGET_MS {
                    if let Some(b) = d.blip.take() {
                        let _ = g.remove_blip(b);
                    }
                    return false;
                }
                true
            }
        }
    });
    st.deliveries = deliveries;
    for n in notes {
        let _ = g.notify(&n);
    }
}

pub(crate) fn action_paint_current(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let st = state.borrow();
    let Some(rgb) = gang_colour(st.colour) else {
        drop(st);
        return g.notify("Pick a gang colour first.");
    };
    let me = g.player()?;
    let Some(v) = me.vehicle()? else {
        drop(st);
        return g.notify("Get in a car first.");
    };
    let name = gang_colour_name(st.colour);
    drop(st);
    if v.tint().is_err() {
        return g.notify("This vehicle can't be painted right now.");
    }
    v.set_tint(rgb.0, rgb.1, rgb.2)?;
    g.notify(&format!("Painted in the gang colour ({name})."))
}

// -------------------------------------------------------------------------------------------------
// Lead it yourself: a real fight at the target
// -------------------------------------------------------------------------------------------------

/// Boss within this distance (2D) of a led job's target: the guards appear.
pub(crate) const LEAD_ARRIVE_M: f32 = 140.0;
/// Boss further than this from a running fight: the job is lost.
const LEAD_ABANDON_M: f32 = 400.0;
/// Real ms a fight may last.
const LEAD_FIGHT_MS: u64 = 600_000;
/// Soldiers from the squad who show up in person (the rest cover the exits).
const LEAD_CREW_IN_WORLD: usize = 4;
/// Extra score for a job the boss led and won.
pub(crate) const LEAD_SCORE_BONUS_PCT: u32 = 50;

/// Guards at the target for a job of `kind` with `squad` soldiers.
pub(crate) fn lead_guard_count(kind: MissionKind, squad: usize) -> usize {
    (3 + kind.difficulty() as usize / 10 + squad / 2).min(10)
}

pub(crate) struct LeadScene {
    /// Index-free key of the job: its start minute and first soldier.
    pub(crate) started_min: u64,
    pub(crate) first_id: u32,
    pub(crate) center: Vec3,
    pub(crate) guards: Vec<ScriptHandle>,
    pub(crate) guard_blips: Vec<Blip>,
    /// (soldier id, ped).
    pub(crate) crew: Vec<(u32, ScriptHandle)>,
    pub(crate) started_ms: u64,
}

fn hostile_group(g: &Game<'_>) -> Option<RelationshipGroup> {
    const CANDIDATES: &[&str] = &["HATES_PLAYER", "CRIMINAL", "GANG_1", "GANG_2", "MISSION_2", "AGGRESSIVE_INVESTIGATE"];
    for name in CANDIDATES {
        let grp = RelationshipGroup::from_name(name);
        if g.has_relationship_group(grp) {
            let _ = g.set_relationship_both(grp, RelationshipGroup::PLAYER, Relationship::Hate);
            return Some(grp);
        }
    }
    None
}

fn best_weapon(g: &Game<'_>, wants: &[&str]) -> Option<Weapon> {
    let weapons = g.weapons();
    wants
        .iter()
        .find_map(|w| weapons.iter().find(|x| x.group.to_ascii_lowercase().contains(w)))
        .or_else(|| weapons.first())
        .map(|w| w.weapon)
}

/// Starts the fight for led job `job` (the boss just arrived).
fn start_scene(g: &Game<'_>, st: &mut ModState, job: usize, me_pos: Vec3, now: u64) -> Result<LeadScene> {
    let m = st.active_missions[job].clone();
    let (tx, ty) = m.target_xy.unwrap_or((me_pos.x, me_pos.y));
    let cz = resolve_ground_z(g, tx, ty, me_pos.z);
    let center = Vec3::new(tx, ty, cz);
    let n_guards = lead_guard_count(m.kind, m.soldier_ids.len());
    let grp = hostile_group(g);
    let guard_gun = best_weapon(g, &["smg", "rifle", "pistol"]);
    let mut guards = Vec::new();
    let mut guard_blips = Vec::new();
    for i in 0..n_guards {
        let angle = i as f32 * core::f32::consts::TAU / n_guards as f32;
        let r = 6.0 + (i % 3) as f32 * 4.0;
        let (x, y) = ring_point(center, angle, r);
        let z = resolve_ground_z(g, x, y, cz);
        let model = pick_human_spawn_model(g, center, 0, i + 3);
        let Ok(p) = g.spawn_ped(model, Vec3::new(x, y, z), heading_toward(Vec3::new(x, y, z), me_pos)) else {
            continue;
        };
        if let Some(gr) = grp {
            let _ = p.set_relationship_group(gr);
        }
        if let Some(w) = guard_gun {
            let _ = g.give_weapon(&p, w, 240);
        }
        let _ = p.set_accuracy(30);
        let _ = p.fight_nearby(center, 90.0);
        if let Ok(b) = g.add_blip_on_ped(BlipType::ENEMY, &p) {
            let _ = g.set_blip_style(b, BlipType::RED, true);
            guard_blips.push(b);
        }
        if let Ok(h) = p.handle() {
            guards.push(h);
        }
    }
    if guards.is_empty() {
        return Err(viper::Error::Refused("no guards could be placed"));
    }
    // The squad shows up beside the boss and goes in.
    let crew_gun_tier = st.upgrades.armory;
    let mut crew = Vec::new();
    let me_heading = g.player().and_then(|p| p.heading()).unwrap_or(0.0);
    for (i, sid) in m.soldier_ids.iter().take(LEAD_CREW_IN_WORLD).enumerate() {
        let Some(s) = st.soldiers.iter().find(|s| s.id == *sid).cloned() else { continue };
        let (ox, oy) = [(2.5f32, -2.0f32), (-2.5, -2.0), (1.2, -4.0), (-1.2, -4.0)][i % 4];
        let x = me_pos.x + ox;
        let y = me_pos.y + oy;
        let at = Vec3::new(x, y, resolve_ground_z(g, x, y, me_pos.z));
        let model = pick_gang_model(g, s.model_hash, s.id as usize);
        let Ok(p) = g.spawn_ped(model, at, me_heading) else { continue };
        let _ = p.set_relationship_group(RelationshipGroup::PLAYER);
        if let Some(w) = backup_weapon(g, s.combat, crew_gun_tier) {
            let _ = g.give_weapon(&p, w, BACKUP_AMMO);
        }
        let _ = p.set_accuracy(45 + s.combat as u32 * 3);
        let _ = p.fight_nearby(center, 90.0);
        if let Ok(b) = g.add_blip_on_ped(BlipType::LOCATION, &p) {
            let _ = g.set_blip_style(b, BlipType::GREEN, true);
            let _ = g.set_blip_name(b, &s.codename);
            st.lead_crew_blips.push(b);
        }
        if let Ok(h) = p.handle() {
            crew.push((s.id, h));
        }
    }
    Ok(LeadScene {
        started_min: m.started_min,
        first_id: m.soldier_ids.first().copied().unwrap_or(0),
        center,
        guards,
        guard_blips,
        crew,
        started_ms: now,
    })
}

/// How a led fight ended.
pub(crate) enum LeadOutcome {
    Won,
    Lost(&'static str),
}

/// Ends a scene: blips go, the guards left stay where they are (or go when `delete`), the crew
/// who are alive walk off. Returns the ids of crew members who died.
pub(crate) fn end_scene(g: &Game<'_>, st: &mut ModState, scene: LeadScene, delete: bool) -> Vec<u32> {
    for b in scene.guard_blips {
        let _ = g.remove_blip(b);
    }
    for b in st.lead_crew_blips.drain(..) {
        let _ = g.remove_blip(b);
    }
    if delete {
        for h in &scene.guards {
            if let Some(p) = g.ped_from_handle(*h) {
                let _ = p.entity().delete();
            }
        }
    }
    let mut dead = Vec::new();
    for (sid, h) in scene.crew {
        match g.ped_from_handle(h) {
            Some(p) if is_ped_living(&p) => {
                if delete {
                    let _ = p.entity().delete();
                } else {
                    let _ = p.clear_tasks();
                    let _ = p.wander();
                }
            }
            Some(_) => dead.push(sid),
            None => {}
        }
    }
    dead
}

/// Led jobs: waits for the boss to arrive, runs the fight, and resolves it.
pub(crate) fn tick_lead(g: &Game<'_>, state: &Rc<RefCell<ModState>>, now: u64) {
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let boss_dead = !is_ped_living(&me);

    let mut st = state.borrow_mut();
    // A running fight.
    if let Some(scene) = st.lead_scene.take() {
        let job = st
            .active_missions
            .iter()
            .position(|m| m.started_min == scene.started_min && m.soldier_ids.first() == Some(&scene.first_id));
        let Some(job) = job else {
            end_scene(g, &mut st, scene, false);
            return;
        };
        let alive_guards: Vec<ScriptHandle> = scene
            .guards
            .iter()
            .copied()
            .filter(|h| g.ped_from_handle(*h).is_some_and(|p| is_ped_living(&p)))
            .collect();
        let dx = me_pos.x - scene.center.x;
        let dy = me_pos.y - scene.center.y;
        let far = dx * dx + dy * dy > LEAD_ABANDON_M * LEAD_ABANDON_M;
        let outcome = if alive_guards.is_empty() {
            Some(LeadOutcome::Won)
        } else if boss_dead {
            Some(LeadOutcome::Lost("you went down"))
        } else if far {
            Some(LeadOutcome::Lost("you left the fight"))
        } else if now.saturating_sub(scene.started_ms) > LEAD_FIGHT_MS {
            Some(LeadOutcome::Lost("the fight dragged on and the cops closed in"))
        } else {
            None
        };
        match outcome {
            None => {
                // Keep the living crew fighting.
                if now % 5_000 < TICK_INTERVAL_MS {
                    for (_, h) in &scene.crew {
                        if let Some(p) = g.ped_from_handle(*h).filter(|p| is_ped_living(p)) {
                            if !p.task_of(TaskKind::FIGHT).map(|t| t.status(g).is_active()).unwrap_or(false) {
                                let _ = p.fight_nearby(scene.center, 90.0);
                            }
                        }
                    }
                }
                st.lead_scene = Some(scene);
            }
            Some(o) => {
                let dead = end_scene(g, &mut st, scene, false);
                let mission = st.active_missions.remove(job);
                drop(st);
                finish_led_mission(g, state, mission, o, dead);
            }
        }
        return;
    }
    if boss_dead {
        return;
    }
    // The boss arriving at a led job's target.
    let arrived = st.active_missions.iter().position(|m| {
        m.led
            && m.target_xy.is_some_and(|(x, y)| {
                let (dx, dy) = (me_pos.x - x, me_pos.y - y);
                dx * dx + dy * dy <= LEAD_ARRIVE_M * LEAD_ARRIVE_M
            })
    });
    let Some(job) = arrived else { return };
    match start_scene(g, &mut st, job, me_pos, now) {
        Ok(scene) => {
            let n = scene.guards.len();
            let kind = st.active_missions[job].kind;
            if let Some(b) = st.active_missions[job].target_blip.take() {
                let _ = g.remove_blip(b);
            }
            st.active_missions[job].led = false;
            st.lead_scene = Some(scene);
            st.push_log(format!("[LEAD] {} started: {} guards", kind.label(), n));
            drop(st);
            let _ = g.subtitle(
                &format!("{}: {} armed guards. Your crew is with you - take them down!", kind.label(), n),
                6000,
            );
        }
        Err(e) => {
            viper::log!("crime-syndicate: led job could not start here: {e:?}");
            // Leave it to the crew (off screen).
            st.active_missions[job].led = false;
            if let Some(b) = st.active_missions[job].target_blip.take() {
                let _ = g.remove_blip(b);
            }
            drop(st);
            let _ = g.notify("Your crew couldn't set up here; they'll do the job without you.");
        }
    }
}

/// Pays out (or not) a job the boss led.
fn finish_led_mission(g: &Game<'_>, state: &Rc<RefCell<ModState>>, mission: ActiveMission, outcome: LeadOutcome, dead: Vec<u32>) {
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    let squad: Vec<Soldier> = st.soldiers.iter().filter(|s| mission.soldier_ids.contains(&s.id)).cloned().collect();
    let survivors: Vec<&Soldier> = squad.iter().filter(|s| !dead.contains(&s.id)).collect();
    st.total_ops = st.total_ops.saturating_add(1);
    let dead_names: Vec<String> = squad.iter().filter(|s| dead.contains(&s.id)).map(|s| s.codename.clone()).collect();
    st.soldiers.retain(|s| !dead.contains(&s.id));
    for s in &mut st.soldiers {
        if mission.soldier_ids.contains(&s.id) {
            s.status = SoldierStatus::Available;
        }
    }
    let kia = if dead_names.is_empty() { String::new() } else { format!(" KIA: {}.", dead_names.join(", ")) };
    match outcome {
        LeadOutcome::Won => {
            let mods = job_mods(&st, true);
            let seed = now ^ (mission.started_min << 7);
            let crew: Vec<&Soldier> = if survivors.is_empty() { squad.iter().collect() } else { survivors };
            let res = resolve_squad_mission(mission.kind, &crew, mission.lethality, mission.fence, 0, mission.distance_m, seed, mods);
            st.rep = st.rep.saturating_add(res.rep_delta + 15);
            st.alignment = apply_alignment_shift(st.alignment, res.alignment_delta);
            st.total_earned = st.total_earned.saturating_add(res.net_payout as u64);
            for s in &mut st.soldiers {
                if mission.soldier_ids.contains(&s.id) {
                    s.missions_done = s.missions_done.saturating_add(1);
                }
            }
            let named: Vec<(String, u32)> = res
                .soldier_cuts
                .iter()
                .filter_map(|(id, c)| squad.iter().find(|s| s.id == *id).map(|s| (s.codename.clone(), *c)))
                .collect();
            let note = format!(
                "Crew paid {}: {}. Your cut: {}.",
                fmt_money(res.crew_cut as u64),
                cut_list(&named),
                fmt_money(res.net_payout as u64)
            );
            let paid = pay_out(g, &mut st, &res, Some(note));
            st.push_log(format!(
                "[LEAD] WON {}: score {}, you {}{}",
                mission.kind.label(),
                fmt_money(res.fenced_gross as u64),
                fmt_money(res.net_payout as u64),
                if paid.to_safe > 0 { format!(", {} to Safe", fmt_money(paid.to_safe as u64)) } else { String::new() }
            ));
            save_store(g, &st);
            drop(st);
            let _ = g.subtitle(
                &format!(
                    "You led it: {} done! Score {} (+{}% for leading) | +{} Rep.{}",
                    mission.kind.label(),
                    fmt_money(res.fenced_gross as u64),
                    LEAD_SCORE_BONUS_PCT,
                    res.rep_delta + 15,
                    kia
                ),
                7000,
            );
        }
        LeadOutcome::Lost(why) => {
            st.push_log(format!("[LEAD] LOST {}: {}", mission.kind.label(), why));
            save_store(g, &st);
            drop(st);
            let _ = g.subtitle(&format!("{} failed: {}. No score.{}", mission.kind.label(), why, kia), 7000);
        }
    }
}

/// Odds/score modifiers from the investments and the garage (and leading in person).
pub(crate) fn job_mods(st: &ModState, led: bool) -> JobMods {
    JobMods {
        odds_bonus: st.upgrades.odds_bonus(),
        score_bonus_pct: st.upgrades.score_bonus_pct()
            + garage_score_bonus_pct(st.garage)
            + if led { LEAD_SCORE_BONUS_PCT } else { 0 },
        force_success: led,
    }
}

/// A weapon for a soldier: their combat stat, at least what the Armory tier gives.
pub(crate) fn backup_weapon(g: &Game<'_>, combat: u8, armory: u8) -> Option<Weapon> {
    let by_stat = if combat >= 8 { 2 } else if combat >= 5 { 1 } else { 0 };
    let tier = by_stat.max(armory.min(3) as usize);
    let wants: &[&str] = match tier {
        3 => &["heavy", "machine", "mg", "rifle"],
        2 => &["rifle", "smg"],
        1 => &["smg", "pistol"],
        _ => &["pistol"],
    };
    let weapons = g.weapons();
    wants
        .iter()
        .find_map(|w| {
            weapons
                .iter()
                .find(|x| x.group.to_ascii_lowercase().contains(w) && !x.group.to_ascii_lowercase().contains("sniper"))
        })
        .or_else(|| weapons.iter().find(|w| w.group.to_ascii_lowercase().contains("pistol")))
        .or_else(|| weapons.first())
        .map(|w| w.weapon)
}

/// Debug: the nearest called vehicle's lock state, stolen flag, driver and stage (to the log and
/// on screen).
pub(crate) fn debug_check_called(g: &Game<'_>, st: &ModState) -> String {
    let Ok(me_pos) = g.player().and_then(|p| p.position()) else { return String::from("[Debug] Not in the world.") };
    let all = [VehicleClass::Car, VehicleClass::Boat, VehicleClass::Heli, VehicleClass::Plane];
    let Some(i) = nearest_delivery(g, st, me_pos, 5_000.0, &all) else {
        return format!("[Debug] No called vehicle in the world ({} tracked).", st.deliveries.len());
    };
    let d = &st.deliveries[i];
    let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else { return String::from("[Debug] Vehicle gone.") };
    let access = vehicle_access(g, &v);
    let dist = v.position().map(|p| p.distance(me_pos)).unwrap_or(-1.0);
    let drv = d.driver.and_then(|h| g.ped_from_handle(h));
    let drv_txt = match &drv {
        Some(p) => format!(
            "driver {:#x} {}",
            p.model().map(|m| m.hash()).unwrap_or(0),
            if p.vehicle().ok().flatten().is_some() { "seated" } else { "on foot" }
        ),
        None => String::from("no driver"),
    };
    let msg = format!(
        "[Debug] {} {:?} {:.0} m: lock/stolen/drivable {:?}, {}",
        GARAGE[d.item].label, d.stage, dist, access, drv_txt
    );
    viper::log!("crime-syndicate: {msg}");
    msg
}

/// Debug: logs which game model each garage item resolves to.
pub(crate) fn debug_check_models(g: &Game<'_>, st: &mut ModState) -> String {
    let mut found = 0;
    for i in 0..GARAGE.len() {
        match garage_model(g, st, i) {
            Some((m, label)) => {
                found += 1;
                viper::log!("crime-syndicate: garage {} -> {} ({})", GARAGE[i].label, label, m);
            }
            None => viper::log!("crime-syndicate: garage {} -> no model", GARAGE[i].label),
        }
    }
    format!("[Debug] Garage models found: {}/{} (see the mod log).", found, GARAGE.len())
}
