//! v0.3.0 (v0.3.2: hand-over, rides): what the gang's money buys, and jobs the boss leads in person.
//!
//! - Investments: Armory (better job odds, better guns for backup), Intel Network (shorter jobs)
//!   and Front Businesses (bigger scores), three tiers each.
//! - Garage: buy cars, a speedboat, a helicopter and a plane. Owning them shortens every job's
//!   trip and adds to the score. A called car or boat comes with a gang driver: it spawns a couple
//!   of hundred metres away and the driver drives it over (dropped off near the boss when the
//!   drive order does nothing or the driver is held up). The driver waits at the wheel and hands
//!   it over when the boss walks up (out before the boss reaches the door: a jacked crew member
//!   fights back), or drives the boss to the waypoint (Ride to Waypoint: along the road network,
//!   to the road node at the waypoint, so the game plans the GPS route; v0.3.11). Skip the Trip
//!   moves the gang car the boss sits in to the waypoint. Every called vehicle is unlocked, not
//!   stolen and owned by the player. The helicopter is parked on open ground near the boss; the
//!   plane is rolled out on the runway at Wild Hog Airfield when the boss gets there (Vice City
//!   International in v0.3.10, the Ambrosia airstrip until v0.3.9).
//! - Gang colour: gang vehicles are painted in it (the vehicle tint).
//! - Lead it yourself: a job the boss leads is a real fight at the target: armed guards spawn
//!   there when the boss arrives, the squad fights beside the boss, and the job pays when the
//!   guards are down.

use super::*;

use viper::{DrivingStyle, Relationship, Vehicle};

use crate::natives;
use viper::Formation;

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
    /// A plane that sits on water: delivered on the water near the boss, parked.
    Seaplane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GarageCategory {
    Cars,
    Motorcycles,
    Boats,
    Aircraft,
}

impl GarageCategory {
    pub(crate) const ALL: [Self; 4] = [Self::Cars, Self::Motorcycles, Self::Boats, Self::Aircraft];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Cars => "Cars",
            Self::Motorcycles => "Motorcycles",
            Self::Boats => "Boats",
            Self::Aircraft => "Aircraft",
        }
    }

    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Cars => "cars",
            Self::Motorcycles => "bikes",
            Self::Boats => "boats",
            Self::Aircraft => "air",
        }
    }
}

pub(crate) struct GarageItem {
    pub(crate) label: &'static str,
    pub(crate) class: VehicleClass,
    pub(crate) category: GarageCategory,
    pub(crate) price: u32,
    /// v0.4.0: gang bank fee charged each time this vehicle is called in.
    pub(crate) call_cost: u32,
    /// Names the game shows for the model, best first (matched against the game's catalog).
    pub(crate) names: &'static [&'static str],
}

/// v0.3.4 / v0.3.11 / v0.4.0 / v0.7.0 / v0.8.1: Syndicate Garage catalog split across Cars, Motorcycles,
/// Boats, and Aircraft. New items are strictly appended so owned bitmasks stay 100% compatible!
pub(crate) const GARAGE: [GarageItem; 15] = [
    GarageItem { label: "Off-road pickup", class: VehicleClass::Car, category: GarageCategory::Cars, price: 12_000, call_cost: 250, names: &["Caracara 4x4", "Sandking XL", "Montagne Pickup"] },
    GarageItem { label: "Muscle car", class: VehicleClass::Car, category: GarageCategory::Cars, price: 20_000, call_cost: 350, names: &["Gauntlet Hellfire", "Dominator GT", "'69 Gauntlet Custom", "Dominator"] },
    GarageItem { label: "Luxury SUV", class: VehicleClass::Car, category: GarageCategory::Cars, price: 35_000, call_cost: 500, names: &["Baller ST-D", "Rebla GTS", "Dubsta", "Baller"] },
    GarageItem { label: "Sports car", class: VehicleClass::Car, category: GarageCategory::Cars, price: 90_000, call_cost: 1_000, names: &["'96 Infernus", "Thrax", "Carbonizzare", "Comet S2", "Banshee"] },
    GarageItem { label: "Speedboat", class: VehicleClass::Boat, category: GarageCategory::Boats, price: 60_000, call_cost: 1_500, names: &["Speeder 700 GT", "Speeder", "S23 CCS", "Tao", "Jetmax"] },
    GarageItem { label: "Helicopter", class: VehicleClass::Heli, category: GarageCategory::Aircraft, price: 250_000, call_cost: 5_000, names: &["SuperVolito", "Volatus", "Swift", "Maverick", "Buzzard"] },
    GarageItem { label: "Plane", class: VehicleClass::Plane, category: GarageCategory::Aircraft, price: 350_000, call_cost: 10_000, names: &["Nimbus", "Mammatus", "Dodo"] },
    GarageItem { label: "Hypercar", class: VehicleClass::Car, category: GarageCategory::Cars, price: 300_000, call_cost: 1_500, names: &["Emerus", "Zorrusso", "Thrax", "Tempesta"] },
    GarageItem { label: "Seaplane", class: VehicleClass::Seaplane, category: GarageCategory::Aircraft, price: 280_000, call_cost: 10_000, names: &["Dodo", "Mallard"] },
    GarageItem { label: "Sea helicopter", class: VehicleClass::Heli, category: GarageCategory::Aircraft, price: 220_000, call_cost: 5_000, names: &["Sea Sparrow"] },
    GarageItem { label: "Race car", class: VehicleClass::Car, category: GarageCategory::Cars, price: 150_000, call_cost: 1_500, names: &["Itali RSX"] },
    // v0.7.0: Motorcycles (Dirt bike, Sports bike, Highway / Cruiser bike)
    GarageItem { label: "Dirt bike", class: VehicleClass::Car, category: GarageCategory::Motorcycles, price: 14_000, call_cost: 250, names: &["Sanchez", "Manchez", "Manchez Scout", "BF400", "Enduro", "Dirt Bike", "Dirtbike"] },
    GarageItem { label: "Sports bike", class: VehicleClass::Car, category: GarageCategory::Motorcycles, price: 65_000, call_cost: 600, names: &["Bati 801", "Hakuchou", "Hakuchou Drag", "Shinobi", "Double-T", "PCJ 600", "Akuma", "Carbon RS", "Vortex", "Defiler", "Ruffian", "Vader"] },
    GarageItem { label: "Highway bike", class: VehicleClass::Car, category: GarageCategory::Motorcycles, price: 45_000, call_cost: 450, names: &["Sovereign 107", "Sovereign", "Nightblade", "Zombie Bobber", "Bagger", "Daemon", "Hexer", "Wolfsbane", "Cliffhanger", "Avarus", "Chopper"] },
    // v0.8.1: Heavy Semi Truck (unlocks Twin Semi-Truck Highway Blockade Ultimate Land Diversion!)
    GarageItem { label: "Semi truck", class: VehicleClass::Car, category: GarageCategory::Cars, price: 120_000, call_cost: 1_200, names: &["'81 Phantom Custom", "Phantom Custom", "Hauler", "Packer", "Biff", "Rubble"] },
];

/// v0.8.1: Garage index for the Heavy Semi Truck (`st.garage` bit 14).
pub(crate) const SEMI_TRUCK_ITEM: usize = 14;

/// Maps a `GARAGE` catalog index (`0..15`) to its assigned named driver/pilot/captain,
/// matching `TB_HERO_DRV` (via `TB_ART`) in `src/phone_ui.html`.
/// Solo/unassigned vehicles (Calder CB69, P-996 LAZER, or future items) return `None`.
pub(crate) fn named_driver_for_garage_idx(idx: usize) -> Option<&'static str> {
    match idx {
        0 | 1 | 11 | 13 | 14 => Some("Carmen"),
        2 => Some("Marco"),
        3 | 7 | 10 | 12 => Some("Rico"),
        4 => Some("Morales"),
        5 | 6 | 8 | 9 => Some("Vega"),
        _ => None,
    }
}

/// v0.8.1: Whether the player owns the Heavy Semi Truck (unlocking Twin Semi-Truck Blockades!).
pub(crate) fn owns_semi_truck(st: &ModState) -> bool {
    (st.garage & (1u32 << SEMI_TRUCK_ITEM)) != 0
}

/// Pure helper returning the effective call-in fee for `idx` (0 when Debug free calls are enabled).
pub(crate) fn effective_call_cost(idx: usize, debug_free: bool) -> u32 {
    if debug_free {
        return 0;
    }
    GARAGE.get(idx).map_or(0, |it| it.call_cost)
}

/// v0.5.8: Dedicated recurring "Pequod"-style specialist drivers & pilots per vehicle category.
/// Calling any vehicle in a category always brings the same familiar named specialist in an
/// authentic GTA VI model fitting that vehicle (pilot, street racer, private chauffeur, boat
/// captain, or off-road mechanic).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpecialistRole {
    /// Helicopter, Sea Helicopter, Plane, Seaplane.
    AirPilot,
    /// Sports car, Hypercar, Race car.
    StreetWheelman,
    /// Luxury SUV & Manager Briefing SUV.
    Chauffeur,
    /// Speedboat.
    BoatCaptain,
    /// Off-road pickup & Muscle car.
    HeavyDriver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SpecialistProfile {
    pub(crate) role: SpecialistRole,
    pub(crate) name: &'static str,
    pub(crate) title: &'static str,
    pub(crate) model_hash: u64,
    pub(crate) fallback_model_hash: u64,
    pub(crate) female: bool,
}

pub(crate) const SPECIALIST_PILOT: SpecialistProfile = SpecialistProfile {
    role: SpecialistRole::AirPilot,
    name: "Vega",
    title: "Syndicate Pilot",
    model_hash: 0x4C77_34F5_0820_B5A9,          // s_m_x_aa_airplanepilot_00
    fallback_model_hash: 0x6CDD_53B4_F85A_54FC, // s_m_x_aa_navypilot_00
    female: false,
};

/// Optional user-supplied audio folder for Rico's Pen Drive (zero copyrighted audio bundled).
pub(crate) const RICO_PENDRIVE_DIR: &str =
    r"%LOCALAPPDATA%\VIper\mods\crime_syndicate\rico_pendrive\";
/// Credit slot reserved for cleared indie tracks once producer confirmation arrives.
#[allow(dead_code)]
pub(crate) const RICO_PENDRIVE_CREDITS_SLOT: &str =
    "Marcelinho MeteBala (clearance pending)";
/// Supported audio extensions inside `RICO_PENDRIVE_DIR`.
pub(crate) const RICO_PENDRIVE_EXTS: [&str; 2] = [".mp3", ".wav"];

/// Returns `true` when `name` ends with `.mp3` or `.wav` (case-insensitive, `no_std`).
#[allow(dead_code)]
pub(crate) fn is_pendrive_track(name: &str) -> bool {
    let bytes = name.as_bytes();
    RICO_PENDRIVE_EXTS.iter().any(|ext| {
        let eb = ext.as_bytes();
        bytes.len() > eb.len()
            && bytes[bytes.len() - eb.len()..]
                .iter()
                .zip(eb.iter())
                .all(|(a, b)| a.to_ascii_lowercase() == *b)
    })
}

/// Filters directory entries down to playable `.mp3`/`.wav` track filenames (`no_std`).
#[allow(dead_code)]
pub(crate) fn filter_pendrive_tracks(entries: &[&str]) -> alloc::vec::Vec<alloc::string::String> {
    let mut out: alloc::vec::Vec<alloc::string::String> = entries
        .iter()
        .copied()
        .filter(|e| is_pendrive_track(e))
        .map(alloc::string::String::from)
        .collect();
    out.sort();
    out
}

/// Canonical dialogue line for Rico's Pen Drive relationship transitions.
pub(crate) fn rico_pendrive_line(liked_now: bool, was_bad_boss: bool) -> &'static str {
    if liked_now {
        if was_bad_boss {
            "Clean call back there. Fair enough — dash slot's open if you want the track back."
        } else {
            "Yeah? Keeps the wrist honest. Take the copy, beleza — good taste is rare up here."
        }
    } else {
        "Your car. I'm here for the corner, not the check. Enjoy the silence."
    }
}

/// Graceful non-blocking subtitle/toast status when toggling Rico's Pen Drive.
/// Note: VIper `no_std` SDK does not expose arbitrary directory scanning or external MP3 playback;
/// when no cleared tracks are mounted, this falls back silently without blocking the ride.
pub(crate) fn pendrive_status_toast(enabled: bool, track_count: usize) -> alloc::string::String {
    if !enabled {
        alloc::string::String::from("Rico's Pen Drive: Off.")
    } else if track_count == 0 {
        alloc::format!(
            "Rico's Pen Drive: On (silent fallback — drop .mp3/.wav in {})",
            RICO_PENDRIVE_DIR
        )
    } else {
        alloc::format!("Rico's Pen Drive: On ({track_count} local track(s) ready).")
    }
}

pub(crate) const SPECIALIST_RACER: SpecialistProfile = SpecialistProfile {
    role: SpecialistRole::StreetWheelman,
    name: "Rico",
    title: "Street Wheelman",
    model_hash: 0x4CBC_EFED_00B8_E852,          // charcoal/white/gold motorsport jumpsuit, cap, dark shades (southern Brazil canon)
    fallback_model_hash: 0x2A46_C0F1_601B_77E7, // a_m_y_aa_motocrosscity_casual_mixed_mid_00
    female: false,
};

pub(crate) const SPECIALIST_CHAUFFEUR: SpecialistProfile = SpecialistProfile {
    role: SpecialistRole::Chauffeur,
    name: "Marco",
    title: "Private Chauffeur",
    model_hash: 0xAADE_160E_72B2_19A9,          // s_m_x_aa_driverprivate_00
    fallback_model_hash: 0x7220_3D01_DECD_2655, // s_m_x_aa_valet_00
    female: false,
};

pub(crate) const SPECIALIST_CAPTAIN: SpecialistProfile = SpecialistProfile {
    role: SpecialistRole::BoatCaptain,
    name: "Morales",
    title: "Boat Captain",
    model_hash: 0xB35E_B2F9_B8AC_2DD7,          // s_m_x_aa_driverferry_00
    fallback_model_hash: 0x5206_B59D_2760_907A, // s_m_x_aa_marinastaff_00
    female: false,
};

pub(crate) const SPECIALIST_HEAVY: SpecialistProfile = SpecialistProfile {
    role: SpecialistRole::HeavyDriver,
    name: "Carmen",
    title: "Heavy & Off-Road Driver",
    model_hash: 0xB6B7_E518_4CB6_3070,          // s_f_x_aa_genmech_00 (female mechanic)
    fallback_model_hash: 0x8B33_4A8E_4B5B_476B, // s_m_x_aa_genmech_00
    female: true,
};

pub(crate) const ALL_SPECIALISTS: [SpecialistProfile; 5] = [
    SPECIALIST_PILOT,
    SPECIALIST_RACER,
    SPECIALIST_CHAUFFEUR,
    SPECIALIST_CAPTAIN,
    SPECIALIST_HEAVY,
];

/// Maps every Garage item index deterministically to its dedicated recurring specialist!
pub(crate) fn specialist_for_garage_item(idx: usize) -> SpecialistProfile {
    match idx {
        0 | 1 | 11 | 13 | 14 => SPECIALIST_HEAVY,      // Pickup, Muscle, Dirt/Highway bike, Semi truck -> Carmen
        2 => SPECIALIST_CHAUFFEUR,                     // Luxury SUV -> Marco
        3 | 7 | 10 | 12 => SPECIALIST_RACER,           // Sports car, Hypercar, Race car, Sports bike -> Rico
        4 => SPECIALIST_CAPTAIN,                       // Speedboat -> Morales
        5 | 6 | 8 | 9 => SPECIALIST_PILOT,             // Heli, Plane, Seaplane, Sea heli -> Vega
        _ => SPECIALIST_CHAUFFEUR,
    }
}

/// Looks up a recurring specialist by ped model hash (primary or fallback).
pub(crate) fn specialist_for_model_hash(hash: u64) -> Option<SpecialistProfile> {
    ALL_SPECIALISTS
        .iter()
        .copied()
        .find(|s| s.model_hash == hash || s.fallback_model_hash == hash)
}

/// Resolves a live ped to its recurring specialist profile when its model matches.
pub(crate) fn specialist_for_ped(g: &Game<'_>, ped_h: Option<ScriptHandle>) -> Option<SpecialistProfile> {
    let p = ped_h.and_then(|h| g.ped_from_handle(h))?;
    let hash = p.model().ok()?.hash();
    specialist_for_model_hash(hash)
}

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
    if has(VehicleClass::Heli) || has(VehicleClass::Plane) || has(VehicleClass::Seaplane) {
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

pub(crate) const GANG_COLOURS: [(&str, (u8, u8, u8)); 12] = [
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
    ("Brown", (92, 51, 23)),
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

/// v1.0.0-beta.2: High-contrast CSS hex accent for SYNDICATE OS phone UI & HUD theming.
pub(crate) fn gang_colour_hex(idx: u8) -> &'static str {
    match idx {
        1 => "#ef233c", // Red
        2 => "#3b82f6", // Blue
        3 => "#22c55e", // Green
        4 => "#facc15", // Yellow
        5 => "#a855f7", // Purple
        6 => "#f97316", // Orange
        7 => "#ec4899", // Pink
        8 => "#14b8a6", // Teal
        9 => "#94a3b8", // Black -> crisp slate-steel UI accent so dark phone remains legible
        10 => "#f8fafc", // White
        11 => "#5c3317", // Brown
        _ => "#ff2e63", // Stock paint -> default Syndicate crimson
    }
}

/// v1.0.0-beta.2: Matching `r, g, b` triplet for CSS `rgba(var(--accent-rgb), ...)` glows.
pub(crate) fn gang_colour_rgb_css(idx: u8) -> &'static str {
    match idx {
        1 => "239, 35, 60",
        2 => "59, 130, 246",
        3 => "34, 197, 94",
        4 => "250, 204, 21",
        5 => "168, 85, 247",
        6 => "249, 115, 22",
        7 => "236, 72, 153",
        8 => "20, 184, 166",
        9 => "148, 163, 184",
        10 => "248, 250, 252",
        11 => "92, 51, 23",
        _ => "255, 46, 99",
    }
}

/// v1.0.0-beta.2: Immediately repaints all live Syndicate vehicles (deliveries, Manager SUV,
/// owned Lazer, Yacht Sea Sparrow, and boss's current ride if owned) + refreshes follower speech
/// bubble tag color & map markers whenever Gang Colour changes!
pub(crate) fn repaint_all_gang_assets(g: &Game<'_>, st: &mut ModState) {
    crate::talk::define(g, st.colour);
    crate::refresh_crew_markers(g, st);
    let rgb = gang_colour(st.colour);
    for d in &mut st.deliveries {
        if let Some(vh) = d.vehicle {
            if let Some(v) = g.vehicle_from_handle(vh) {
                d.painted = match rgb {
                    None => true,
                    Some((r, gg, b)) => v.tint().is_ok() && v.set_tint(r, gg, b).is_ok(),
                };
            }
        }
    }
    if let Some(ref m) = st.meeting {
        if let Some(vh) = m.vehicle {
            if let Some(v) = g.vehicle_from_handle(vh) {
                let _ = paint(st, &v);
            }
        }
    }
    if let Some(vh) = st.lazer_world.vehicle {
        if let Some(v) = g.vehicle_from_handle(vh) {
            let _ = paint(st, &v);
        }
    }
    if let Some(vh) = st.yacht_world.sea_heli {
        if let Some(v) = g.vehicle_from_handle(vh) {
            let _ = paint(st, &v);
        }
    }
    if let Ok(me) = g.player() {
        if let Ok(Some(v)) = me.vehicle() {
            if let Ok(vh) = v.handle() {
                if st.owned_vehicles.contains(&vh) {
                    let _ = paint(st, &v);
                }
            }
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Paying for things
// -------------------------------------------------------------------------------------------------

/// Pays `amount` from Dirty Cash first, then the Clean Syndicate Safe, then the wallet.
/// Err(message) when all three together are short (nothing is taken then).
pub(crate) fn spend(g: &Game<'_>, st: &mut ModState, amount: u32) -> core::result::Result<(), String> {
    let me = g.player().map_err(|_| String::from("Not in the world."))?;
    let cash = me.cash().unwrap_or(0) as u64;
    let have = st.dirty_cash.saturating_add(st.safe).saturating_add(cash);
    if have < amount as u64 {
        return Err(if st.dirty_cash > 0 {
            format!(
                "Need {} (Dirty {} + Safe {} + wallet {} = {}).",
                fmt_money(amount as u64),
                fmt_money(st.dirty_cash),
                fmt_money(st.safe),
                fmt_money(cash),
                fmt_money(have)
            )
        } else {
            format!(
                "Need {} (Safe {} + wallet {} = {}).",
                fmt_money(amount as u64),
                fmt_money(st.safe),
                fmt_money(cash),
                fmt_money(have)
            )
        });
    }
    let from_dirty = st.dirty_cash.min(amount as u64);
    let rem1 = (amount as u64).saturating_sub(from_dirty);
    let from_safe = st.safe.min(rem1);
    let from_wallet = rem1.saturating_sub(from_safe) as u32;
    if from_wallet > 0 {
        st.last_mod_spend_ms = g.now_ms();
        if me.remove_item(Item::CURRENCY_CASH, from_wallet).is_err() {
            return Err(String::from("Could not take the money from your wallet."));
        }
    }
    st.dirty_cash = st.dirty_cash.saturating_sub(from_dirty);
    st.safe = st.safe.saturating_sub(from_safe);
    Ok(())
}

/// v0.6.8: Pure planner for Clean-Only lifestyle purchases (Safehouses, Vice Tower HQ).
/// Spends strictly from Clean Vault (`safe`) -> BuckMe Bank -> Wallet. NEVER touches `dirty_cash`!
pub(crate) fn plan_clean_only_payment(cost: u64, safe: u64, buckme: u64, wallet: u64) -> Option<(u64, u64, u64)> {
    let total = safe.saturating_add(buckme).saturating_add(wallet);
    if total < cost {
        return None;
    }
    let from_safe = safe.min(cost);
    let rem1 = cost - from_safe;
    let from_buckme = buckme.min(rem1);
    let from_wallet = rem1 - from_buckme;
    Some((from_safe, from_buckme, from_wallet))
}

/// v0.6.8: Lifestyle purchase spender (Safehouses & The Vice Tower HQ) — CLEAN MONEY ONLY!
/// Never spends Dirty Cash; uses Clean Vault (`st.safe`) -> BuckMe Bank -> Wallet.
pub(crate) fn spend_clean_only(g: &Game<'_>, st: &mut ModState, amount: u32) -> core::result::Result<(), String> {
    let me = g.player().map_err(|_| String::from("Not in the world."))?;
    let inv_opt = crate::bank::active_inventory();
    let (cash, buckme, unified) = if let Some(ref inv) = inv_opt {
        let uni = crate::bank::is_unified_currency(inv.inv);
        let w = crate::bank::read_slot_balance(inv.inv, crate::bank::SLOT_WALLET_CASH).max(0) as u64;
        let b = if uni { 0 } else { crate::bank::read_bank_balance(inv.inv).max(0) as u64 };
        (w, b, uni)
    } else {
        (me.cash().unwrap_or(0) as u64, 0, false)
    };
    let Some((from_safe, from_buckme, from_wallet)) =
        plan_clean_only_payment(amount as u64, st.safe, buckme, cash)
    else {
        let have = st.safe.saturating_add(buckme).saturating_add(cash);
        return Err(format!(
            "Lifestyle purchases require CLEAN money: need {} (Clean Vault {} + BuckMe {} + Wallet {} = {}). Launder Dirty Cash first!",
            fmt_money(amount as u64),
            fmt_money(st.safe),
            fmt_money(buckme),
            fmt_money(cash),
            fmt_money(have)
        ));
    };
    if from_buckme > 0 && !unified {
        let Some(ref inv) = inv_opt else {
            return Err(String::from("Could not access BuckMe bank for this clean purchase."));
        };
        let target = buckme.saturating_sub(from_buckme) as i64;
        if crate::bank::set_bank_balance(inv.inv, target).is_err() {
            return Err(String::from("Could not debit BuckMe bank for this clean purchase."));
        }
    }
    if from_wallet > 0 {
        st.last_mod_spend_ms = g.now_ms();
        let ok = if let Some(ref inv) = inv_opt {
            crate::bank::remove_currency_from_slot(inv.inv, crate::bank::SLOT_WALLET_CASH, from_wallet as i64).is_ok()
        } else {
            false
        };
        if !ok && me.remove_item(Item::CURRENCY_CASH, from_wallet as u32).is_err() {
            if from_buckme > 0 && !unified {
                if let Some(ref inv) = inv_opt {
                    let _ = crate::bank::set_bank_balance(inv.inv, buckme as i64);
                }
            }
            return Err(String::from("Could not take clean cash from your wallet."));
        }
    }
    st.safe = st.safe.saturating_sub(from_safe);
    Ok(())
}

/// v0.5.8: breakdown of a 3-tier request payment (`Wallet -> BuckMe Bank -> Gang Vault`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PaymentBreakdown {
    pub(crate) from_wallet: u64,
    pub(crate) from_buckme: u64,
    pub(crate) from_vault: u64,
}

impl PaymentBreakdown {
    pub(crate) fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.from_wallet > 0 {
            parts.push(format!("Wallet {}", fmt_money(self.from_wallet)));
        }
        if self.from_buckme > 0 {
            parts.push(format!("BuckMe {}", fmt_money(self.from_buckme)));
        }
        if self.from_vault > 0 {
            parts.push(format!("Vault {}", fmt_money(self.from_vault)));
        }
        if parts.is_empty() {
            String::from("$0")
        } else {
            parts.join(" + ")
        }
    }
}

/// v0.5.8: pure 3-tier payment planner for driver/pilot crew requests in strict fallback order:
/// 1) Player Wallet cash -> 2) BuckMe Bank -> 3) Gang Vault (`st.safe`).
/// Returns `None` when the combined total across all three sources is less than `cost`.
pub(crate) fn plan_request_payment(cost: u64, wallet: u64, buckme: u64, vault: u64) -> Option<PaymentBreakdown> {
    let total = wallet.saturating_add(buckme).saturating_add(vault);
    if total < cost {
        return None;
    }
    let from_wallet = wallet.min(cost);
    let rem1 = cost - from_wallet;
    let from_buckme = buckme.min(rem1);
    let from_vault = rem1 - from_buckme;
    Some(PaymentBreakdown { from_wallet, from_buckme, from_vault })
}

/// v0.5.8: pays a driver/pilot crew request using the strict 3-tier fallback chain:
/// **(1) Player Wallet -> (2) BuckMe Bank -> (3) Gang Vault**.
/// Deducts NOTHING and returns `Err(msg)` when all three together cannot cover `amount`.
pub(crate) fn spend_request_chain(g: &Game<'_>, st: &mut ModState, amount: u32) -> core::result::Result<PaymentBreakdown, String> {
    let me = g.player().map_err(|_| String::from("Not in the world."))?;
    let inv_opt = crate::bank::active_inventory();
    let (wallet, buckme, unified) = if let Some(ref inv) = inv_opt {
        let uni = crate::bank::is_unified_currency(inv.inv);
        let w = crate::bank::read_slot_balance(inv.inv, crate::bank::SLOT_WALLET_CASH).max(0) as u64;
        let b = if uni { 0 } else { crate::bank::read_bank_balance(inv.inv).max(0) as u64 };
        (w, b, uni)
    } else {
        (me.cash().unwrap_or(0) as u64, 0, false)
    };
    let vault = st.safe;
    let Some(plan) = plan_request_payment(amount as u64, wallet, buckme, vault) else {
        let total = wallet.saturating_add(buckme).saturating_add(vault);
        return Err(format!(
            "Need {} — Wallet {} + BuckMe {} + Gang Vault {} = {}.",
            fmt_money(amount as u64),
            fmt_money(wallet),
            fmt_money(buckme),
            fmt_money(vault),
            fmt_money(total)
        ));
    };

    // 1. Deduct from Player Wallet cash first.
    if plan.from_wallet > 0 {
        st.last_mod_spend_ms = g.now_ms();
        let ok = if let Some(ref inv) = inv_opt {
            crate::bank::remove_currency_from_slot(inv.inv, crate::bank::SLOT_WALLET_CASH, plan.from_wallet as i64).is_ok()
        } else {
            false
        };
        if !ok && me.remove_item(Item::CURRENCY_CASH, plan.from_wallet as u32).is_err() {
            return Err(String::from("Could not take the cash from your wallet."));
        }
    }
    // 2. Deduct any remainder from BuckMe Bank (non-unified saves).
    if plan.from_buckme > 0 && !unified {
        if let Some(ref inv) = inv_opt {
            let target = buckme.saturating_sub(plan.from_buckme) as i64;
            if crate::bank::set_bank_balance(inv.inv, target).is_err() {
                if plan.from_wallet > 0 {
                    let _ = crate::bank::add_currency_to_slot(inv.inv, crate::bank::SLOT_WALLET_CASH, plan.from_wallet as i64);
                }
                return Err(String::from("BuckMe bank refused the withdrawal."));
            }
        }
    }
    // 3. Deduct any final remainder from Gang Vault (`st.safe`).
    if plan.from_vault > 0 {
        st.safe = st.safe.saturating_sub(plan.from_vault);
    }
    viper::log!(
        "crime-syndicate: request payment {} deducted: {}",
        fmt_money(amount as u64),
        plan.summary()
    );
    Ok(plan)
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
    /// v0.3.12: the driver took off with the vehicle (trouble by it for too long); forgotten once
    /// out of sight.
    Fled,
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
    /// Skip the Trip faded the screen out: fade it back in once the vehicle is placed.
    pub(crate) faded: bool,
    /// Skip the Trip: the vehicle moves once the screen is black (game ms).
    pub(crate) jump_at_ms: u64,
    /// Driving: where and since when the vehicle stands (it stopped at the end of the road).
    pub(crate) still_at: Option<(Vec3, u64)>,
    /// The driver greeted the boss walking up (v0.3.6).
    pub(crate) greeted: bool,
    /// v0.3.8: since when the boss has been out of the waiting area (0: in it).
    pub(crate) gone_since_ms: u64,
    /// v0.3.8: the "press enter to get in" hint was shown for this wait.
    pub(crate) hinted: bool,
    /// v0.3.11: when the current ride started (the ride chat's clock).
    pub(crate) ride_ms: Option<u64>,
    /// v0.3.12: the waypoint the last ride ended at (no new ride to it while it's still set).
    pub(crate) done_wp: Option<(f32, f32)>,
    /// v0.3.12: since when there has been trouble by the waiting vehicle (0: none), when it was
    /// last seen, and whether the driver has warned about it.
    pub(crate) trouble_since_ms: u64,
    pub(crate) trouble_last_ms: u64,
    pub(crate) trouble_warned: bool,
    /// v0.3.12: ride orders the car stood through (off the road network).
    pub(crate) stand_orders: u8,
    /// v0.3.15: where a ride ends: a helicopter's landing spot near the waypoint (clear of trees
    /// and walls), a boat's open water nearest it; the waypoint it was picked for, and when it was
    /// last checked.
    pub(crate) goal: Option<Vec3>,
    pub(crate) goal_for: Option<(f32, f32)>,
    pub(crate) goal_checked_ms: u64,
    /// v0.3.15: no safe spot at the waypoint: the bail-out (`Bail`), and when its step began.
    pub(crate) bail: Bail,
    pub(crate) bail_ms: u64,
    /// v0.3.15: whoever rides along gets out on landing (the bail-out's drop-off).
    pub(crate) drop_off: bool,
    /// v0.3.17: who followed the boss out with a parachute (`Bail::Follow`), who already had
    /// `FORCE_PED_TO_OPEN_PARACHUTE` called (and when), and when their fall was last logged.
    pub(crate) jumpers: Vec<ScriptHandle>,
    pub(crate) opened: Vec<(ScriptHandle, u64)>,
    pub(crate) jump_log_ms: u64,
    /// v0.3.18: helicopter landing phase & sway/stall tracker (resets on new destination/goal).
    pub(crate) land_watch: HeliLandWatch,
    /// v0.3.18: when the driver started holding for the partner (Jason/Lucia) to board before
    /// rolling out (`0` = not waiting).
    pub(crate) partner_wait_ms: u64,
    /// v0.5.0: active sequential no-fly detour waypoints (cleared when waypoint moves or ride ends).
    pub(crate) detour_queue: Vec<Vec3>,
    /// v0.5.1: target altitude (world Z) for vertical helicopter takeoff climb before forward cruise.
    pub(crate) takeoff_climb_z: Option<f32>,
    /// v0.5.1: timestamp when vertical takeoff climb started (for safety timeout).
    pub(crate) takeoff_climb_ms: u64,
    /// v0.5.2: wrong-way & stall watchdog so en-route cars never drive away from the player.
    pub(crate) wrong_way: WrongWayWatch,
    /// v0.5.7: set true ONLY when the boss intentionally took the wheel (`Take the Wheel`).
    /// While false and `driver` is alive, our per-tick safety net ensures the boss never
    /// accidentally hijacks Seat::Driver on a piloted Sea Sparrow or 2-seater!
    pub(crate) boss_took_wheel: bool,
    /// v0.7.0: tracks whether this active chauffeured ride was in a police chase (`wanted > 0`) on
    /// the previous tick so we immediately trigger escape driving + tense chase callouts and relief!
    pub(crate) was_wanted_chase: bool,
    /// v0.8.1: true when the player pressed Square/X (`Pull Over & Stop`) — holds a true 0.0 m/s
    /// handbrake/stationary stop across cars, trucks, and speedboats until a NEW waypoint is set!
    pub(crate) full_stop_hold: bool,
    /// v0.8.1: true while a chauffeured car driver is actively steering to Soldier #3's Switch Car
    /// during a Twin Semi-Truck Highway Blockade!
    pub(crate) switch_car_handoff: bool,
}

/// v0.5.2: watches an en-route pickup vehicle so it never drives away from the player down a
/// one-way road or stalls at an intersection.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WrongWayWatch {
    pub(crate) min_dist_m: f32,
    pub(crate) last_pos: Option<Vec3>,
    pub(crate) stalled_since_ms: u64,
    pub(crate) escalations: u8,
    pub(crate) last_override_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WrongWayAction {
    Ok,
    /// Vehicle moved > 12 m farther from the player or stalled > 5 s: override with direct drive!
    DirectOverride,
    /// Vehicle drove > 140 m away in the wrong direction or failed after repeated overrides:
    /// reposition cleanly ~45 m ahead facing the player!
    RepositionAhead,
}

impl WrongWayWatch {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Evaluates current vehicle distance/progress toward `player_pos` at `now` ms.
    pub(crate) fn step(&mut self, veh_pos: Vec3, player_pos: Vec3, now: u64) -> WrongWayAction {
        let dist = veh_pos.distance(player_pos);
        if dist <= PICKUP_STOP_M {
            self.min_dist_m = dist;
            self.last_pos = Some(veh_pos);
            self.stalled_since_ms = 0;
            return WrongWayAction::Ok;
        }
        if self.min_dist_m == 0.0 || dist < self.min_dist_m {
            self.min_dist_m = dist;
        }
        let moved = self.last_pos.map_or(99.0, |p| p.distance(veh_pos));
        if moved >= 2.0 {
            self.last_pos = Some(veh_pos);
            self.stalled_since_ms = now;
        } else if self.stalled_since_ms == 0 {
            self.stalled_since_ms = now;
        }

        let drifted_away = dist > self.min_dist_m + 12.0;
        let stalled = self.stalled_since_ms != 0 && now.saturating_sub(self.stalled_since_ms) >= 5_000;

        // Way off in the wrong direction (> 140 m after getting closer, or repeated failed overrides).
        if (drifted_away && dist > 140.0) || (self.escalations >= 2 && (drifted_away || stalled) && dist > 75.0) {
            self.min_dist_m = 0.0;
            self.escalations = 0;
            self.stalled_since_ms = now;
            self.last_override_ms = now;
            return WrongWayAction::RepositionAhead;
        }
        if (drifted_away || stalled) && now.saturating_sub(self.last_override_ms) >= 4_000 {
            self.escalations = self.escalations.saturating_add(1);
            self.last_override_ms = now;
            self.stalled_since_ms = now;
            if drifted_away {
                self.min_dist_m = dist;
            }
            return WrongWayAction::DirectOverride;
        }
        WrongWayAction::Ok
    }
}

/// v0.5.2: pure helper checking whether a road node's lane heading (`rad`) points roughly toward
/// `to` from `from` (within 90 degrees, `cos(delta) >= 0`).
pub(crate) fn heading_points_toward(node_heading: f32, from: Vec3, to: Vec3) -> bool {
    let want = heading_toward(from, to);
    approx_cos(node_heading - want) >= 0.0
}

/// v0.5.2: cleanly repositions a lost/wrong-way pickup vehicle onto a spot ~45 m from the player
/// facing straight toward them, keeping driver and all seated passengers inside.
pub(crate) fn reposition_pickup_ahead(
    g: &Game<'_>,
    v: &Vehicle<'_>,
    drv: &Ped<'_>,
    extra_seats: &[(Seat, ScriptHandle)],
    me_pos: Vec3,
    seed: u64,
) -> Option<Vec3> {
    let mut best: Option<(Vec3, f32)> = None;
    let off = (seed % 16) as usize;
    for r in [45.0f32, 38.0, 55.0, 30.0] {
        for k in 0..16 {
            let angle = ((k + off) % 16) as f32 * core::f32::consts::TAU / 16.0;
            let (x, y) = ring_point(me_pos, angle, r);
            let probe = Vec3::new(x, y, resolve_ground_z(g, x, y, me_pos.z));
            if let Some((n, _)) = natives::road_node_near_typed(g, probe, 0) {
                let d = n.distance(me_pos);
                if (25.0..=65.0).contains(&d)
                    && (n.z - me_pos.z).abs() <= 12.0
                    && !matches!(g.water_height(Vec3::new(n.x, n.y, n.z + 1.0)), Ok(Some(w)) if w > n.z - 0.5)
                {
                    let at = Vec3::new(n.x, n.y, n.z + 0.5);
                    best = Some((at, heading_toward(at, me_pos)));
                    break;
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    let (at, h) = best.or_else(|| near_drop_spot(g, me_pos))?;
    let _ = natives::clear_tasks_in_seat(g, drv);
    let _ = v.set_position(at);
    let _ = v.set_heading(h);
    let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    let _ = natives::on_ground_properly(g, v);
    let _ = v.set_engine_on(true, true, false);
    if drv.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
        let _ = drv.put_in_vehicle(v, Seat::Driver);
    }
    for &(seat, ph) in extra_seats {
        if let Some(p) = g.ped_from_handle(ph) {
            if p.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
                let _ = p.put_in_vehicle(v, seat);
            }
        }
    }
    let _ = drv.drive_to(v, me_pos, 15.0, DrivingStyle(natives::ROAD_DRIVING_DIRECT), 6.0);
    Some(at)
}

/// v0.3.18: current helicopter landing phase (prevents re-issuing `TASK_HELI_MISSION` every 3 s
/// during final touchdown, which reset lateral alignment and caused multi-minute swaying).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HeliLandPhase {
    #[default]
    Approach,
    Descend,
    Touchdown,
}

/// Verdict from [`HeliLandWatch::check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeliLandVerdict {
    /// Still descending cleanly or not yet overhead.
    Ok,
    /// Overhead the landing spot without descending >= 2 m for too long (swaying/blocked).
    Stalled,
    /// Overhead the landing spot past the overall landing budget without touching down.
    TimedOut,
}

/// v0.3.18: tracks how long a helicopter has been overhead its landing spot and whether it is
/// making steady downward progress. Used on both pickup (`Driving`) and drop-off (`Taxi`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct HeliLandWatch {
    pub(crate) phase: HeliLandPhase,
    pub(crate) started_ms: u64,
    pub(crate) progress_ms: u64,
    pub(crate) min_z: f32,
    pub(crate) touchdown_order_ms: u64,
}

impl HeliLandWatch {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Updates overhead tracking and returns whether the landing has stalled or timed out.
    /// `flat_m`: horizontal distance to the landing spot; `vp_z`: current heli altitude;
    /// `spot_z`: landing spot altitude; `stall_ms`: max time without 2 m descent; `max_ms`: total
    /// time overhead before giving up.
    pub(crate) fn check(
        &mut self,
        flat_m: f32,
        vp_z: f32,
        spot_z: f32,
        now: u64,
        stall_ms: u64,
        max_ms: u64,
    ) -> HeliLandVerdict {
        const OVERHEAD_TRACK_M: f32 = 35.0;
        const SWAY_TRACK_MAX_M: f32 = 80.0;
        const PROGRESS_STEP_M: f32 = 2.0;
        if self.started_ms == 0 {
            if flat_m > OVERHEAD_TRACK_M {
                return HeliLandVerdict::Ok;
            }
            self.started_ms = now;
            self.progress_ms = now;
            self.min_z = vp_z;
            return HeliLandVerdict::Ok;
        }
        if flat_m > SWAY_TRACK_MAX_M {
            return HeliLandVerdict::Ok;
        }
        if vp_z <= self.min_z - PROGRESS_STEP_M {
            self.min_z = vp_z;
            self.progress_ms = now;
        }
        let over = vp_z - spot_z;
        if over <= 3.5 {
            // Almost on the ground: let it finish touching down.
            return HeliLandVerdict::Ok;
        }
        if now.saturating_sub(self.progress_ms) >= stall_ms {
            return HeliLandVerdict::Stalled;
        }
        if now.saturating_sub(self.started_ms) >= max_ms {
            return HeliLandVerdict::TimedOut;
        }
        HeliLandVerdict::Ok
    }
}

/// v0.3.15: the helicopter bail-out when the waypoint has no safe landing spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bail {
    None,
    /// The pilot climbs as high as practical.
    Climbing,
    /// High enough: the boss has a parachute, the pilot said to jump.
    Jump,
    /// v0.3.17: the boss jumped: everyone aboard wearing a pack follows them out (the game's own
    /// exit task: out of a helicopter in flight it is the game's skydive and parachute).
    Follow,
    /// The boss jumped with Lucia or crew still aboard and no pack on them: the pilot holds up
    /// high and sets them down near the boss once the boss is on the ground.
    Regroup,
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
            faded: false,
            jump_at_ms: 0,
            still_at: None,
            greeted: false,
            gone_since_ms: 0,
            hinted: false,
            ride_ms: None,
            done_wp: None,
            trouble_since_ms: 0,
            trouble_last_ms: 0,
            trouble_warned: false,
            stand_orders: 0,
            goal: None,
            goal_for: None,
            goal_checked_ms: 0,
            bail: Bail::None,
            bail_ms: 0,
            drop_off: false,
            jumpers: Vec::new(),
            opened: Vec::new(),
            jump_log_ms: 0,
            land_watch: HeliLandWatch::default(),
            partner_wait_ms: 0,
            detour_queue: Vec::new(),
            takeoff_climb_z: None,
            takeoff_climb_ms: 0,
            wrong_way: WrongWayWatch::default(),
            boss_took_wheel: false,
            was_wanted_chase: false,
            full_stop_hold: false,
            switch_car_handoff: false,
        }
    }
}

/// v0.3.11: Wild Hog Airfield on Wild Hog Point (Kelly County, southwest of Port Gellhorn), the
/// gang's own field: no airport security, open ground and water around it. The 640 m runway runs
/// SW-NE from (-7510, 3066) to (-7090, 3556) (map tiles, 2 px/m); the plane waits 35 m in from
/// the NE threshold, facing SW down the runway towards the beach (ground 6.3 m there, measured in
/// game 2026-12-12 with ground probes along the centreline). v0.3.10's spot at Vice City
/// International gave airport trespassing stars.
/// v0.3.12: 100 m in from the NE threshold and 5 m left of the centreline (65 m further down the
/// runway than 0.3.11's spot, which had a cluster of props within a wingspan: 31 objects in the
/// wingspan box there, none ahead of this one; the ground is flat across the runway here).
pub(crate) const AIRSTRIP: (f32, f32, f32) = (-7151.3, 3476.8, 6.3);
/// v1.0.0-beta.1: Disjoint, non-overlapping Wild Hog Airstrip tarmac pads (spaced >= 30 m apart)
/// so Garage Plane, Owned Lazer, Prison Break Extraction LZ, and Skyfall Part 2 Private Jet NEVER
/// spawn on top of each other!
/// v1.0.0-beta.11: Owned P-996 LAZER runway pad cleanly offset onto the **RIGHT** side concrete
/// (`+19 m` right, `+24 m` forward along `AIRSTRIP_HEADING = 2.433` -> `(-7181.3, 3471.0, 6.3)`),
/// sitting 100% on concrete & >= 30 m clear of Garage Plane (`AIRSTRIP`).
pub(crate) const AIRSTRIP_PAD_LAZER: (f32, f32, f32) = (-7181.3, 3471.0, 6.3);
pub(crate) const AIRSTRIP_PAD_PRISON_EXFIL: (f32, f32, f32) = (-7178.0, 3499.0, 6.3);
/// v1.0.0-beta.13: Dead-center on Wild Hog concrete runway (+5 m right to exact centerline, +55 m
/// forward along `AIRSTRIP_HEADING = 2.433` -> `(-7190.9, 3438.3, 6.3)`), >= 34 m clear of Lazer,
/// Garage Plane & Prison Exfil, with ~500 m of straight open runway ahead for smooth takeoff!
pub(crate) const AIRSTRIP_PAD_SKYFALL_JET: (f32, f32, f32) = (-7190.9, 3438.3, 6.3);
/// Facing SW (139.4 degrees), in radians.
pub(crate) const AIRSTRIP_HEADING: f32 = 2.433;
const AIRSTRIP_PLACE_M: f32 = 300.0;
/// Parked aircraft this close to the plane's spot are moved off the runway first.
const AIRSTRIP_CLEAR_M: f32 = 16.0;

/// v0.7.0: Driving speed, RAGE `DrivingStyle` flags, and AI aggressiveness/racing profile for
/// chauffeured ground vehicles (scaled up for Sports/Hypercar/Race car and full-aggression escape
/// during police chases!).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DriverDriveProfile {
    pub(crate) speed_mps: f32,
    pub(crate) flags: u32,
    pub(crate) aggressiveness: f32,
    pub(crate) racing_mod: f32,
}

/// Pure selector for ground-vehicle driver speed & RAGE `DrivingStyle` flags.
/// - `garage_idx` `3 | 7 | 10` (Sports car, Hypercar, Race car -> Rico): genuine high-speed racing line!
/// - `wanted > 0`: strips `StopBeforeVehicles (0x1)`, `StopBeforePeds (0x2)`, `AvoidPeds (0x10)`,
///   and `StopAtTrafficLights (0x80)` so drivers punch straight through police blockades & officers
///   instead of reversing politely while you are taking fire!
pub(crate) fn driver_profile_for(garage_idx: usize, wanted: u32) -> DriverDriveProfile {
    let is_racer = matches!(garage_idx, 3 | 7 | 10);
    let is_bike = GARAGE
        .get(garage_idx)
        .is_some_and(|it| it.category == GarageCategory::Motorcycles);
    if wanted > 0 {
        DriverDriveProfile {
            speed_mps: if is_racer { 52.0 } else if is_bike { 48.0 } else { 45.0 },
            flags: natives::ROAD_DRIVING_ESCAPE,
            aggressiveness: 0.72,
            racing_mod: 0.95,
        }
    } else if is_racer {
        DriverDriveProfile {
            speed_mps: 42.0,
            flags: natives::ROAD_DRIVING_RACE,
            aggressiveness: 0.60,
            racing_mod: 0.85,
        }
    } else if is_bike {
        DriverDriveProfile {
            speed_mps: 34.0,
            flags: natives::ROAD_DRIVING_RACE,
            aggressiveness: 0.58,
            racing_mod: 0.75,
        }
    } else {
        DriverDriveProfile {
            speed_mps: 28.0,
            flags: natives::ROAD_DRIVING_FAST,
            aggressiveness: 0.52,
            racing_mod: 0.50,
        }
    }
}
const DELIVERY_ARRIVE_M: f32 = 18.0;
/// A driver who stopped this close to the boss for `ROAD_END_WAIT_MS` has reached the end of the
/// road (the boss stands off it): the car is here.
const ROAD_END_ARRIVE_M: f32 = 120.0;
const ROAD_END_WAIT_MS: u64 = 6_000;
/// v0.3.12 / v0.5.1: a called helicopter starts half as far out (~140 m, was 280 m) so pickups
/// arrive briskly.
const HELI_START_M: f32 = 140.0;
/// v0.3.18: lowered from 150 m to 65 m so pickup helicopters don't have to descend 165 vertical
/// meters like an elevator before touching down (still clears buildings/trees cleanly).
const HELI_START_UP_M: f32 = 65.0;
/// v0.3.12: a helicopter lands at least this far from any road.
const HELI_ROAD_CLEAR_M: f32 = 18.0;
const DELIVERY_STUCK_MS: u64 = 120_000;
/// A driver whose car has not moved 3 m by then never will (the drive order did nothing).
const DELIVERY_NO_MOVE_MS: u64 = 8_000;
const DELIVERY_FORGET_MS: u64 = 600_000;
/// A waiting driver stays at the wheel while the boss is within this distance (v0.3.8: they no
/// longer hand over when the boss walks up, nor after 30 s).
const WAIT_AREA_M: f32 = 300.0;
/// The boss out of the area this long: the driver parks it for them and walks off.
const WAIT_GONE_MS: u64 = 60_000;
/// A driver waits at most this long (real time) without the boss getting in.
const WAIT_MAX_MS: u64 = 20 * 60_000;
/// v0.3.12: trouble by a waiting vehicle. The boss wanted this close, or a fight this close to
/// it; the driver warns after `TROUBLE_WARN_MS` and takes off after `TROUBLE_LEAVE_MS`. A gap
/// longer than `TROUBLE_FORGET_MS` ends it.
const TROUBLE_WANTED_M: f32 = 150.0;
const TROUBLE_FIGHT_M: f32 = 35.0;
const TROUBLE_WARN_MS: u64 = 8_000;
const TROUBLE_LEAVE_MS: u64 = 25_000;
const TROUBLE_FORGET_MS: u64 = 6_000;
/// A driver who took off drives this far away, and is forgotten this far off or after a while.
const FLEE_M: f32 = 900.0;
const FLED_FORGET_M: f32 = 250.0;
const FLED_FORGET_MS: u64 = 90_000;
/// The boss on foot this close to a waiting vehicle with its driver: the enter button seats them
/// in the back (car), the cabin (helicopter) or aboard (boat), the driver staying at the wheel.
const BOARD_CAR_M: f32 = 8.5;
const BOARD_HELI_M: f32 = 12.0;
/// v0.3.12: Lucia starting to get into a gang vehicle this close is seated instead (`guard_partner`).
const PARTNER_GUARD_M: f32 = 12.0;
/// v0.3.12: Lucia this close to the vehicle the boss rides in as the VIP is seated beside them.
const PARTNER_FOLLOW_IN_M: f32 = 8.0;
/// v0.3.12: holding the enter button this long at a waiting gang vehicle takes the wheel.
const HOLD_TAKE_WHEEL_MS: u64 = 650;
/// Lucia (the partner) this close to the boss boards with them, in the seat beside theirs.
pub(crate) const PARTNER_BOARD_M: f32 = 30.0;
/// Ride to Waypoint / Take the Wheel reach this far from the boss.
const RIDE_REACH_M: f32 = 30.0;
/// A driver who handed the car over and is still this close comes back for Ride to Waypoint.
const RIDE_DRIVER_BACK_M: f32 = 40.0;
const TAXI_ARRIVE_M: f32 = 30.0;
/// The ride is driven in legs of about this length, each ending on a road node.
const TAXI_LEG_M: f32 = 350.0;
/// v0.3.18: never hand short-range `TASK_VEHICLE_DRIVE_TO_COORD` a road node farther than this in
/// one order (prevents the route buffer from running out and stopping mid-highway).
const CAR_LEG_MAX_M: f32 = 450.0;
/// A new leg is ordered once the car is this close to the current one's end (110 m gives ~5 s lead
/// at highway speed so the driver chains legs without braking or stopping).
const TAXI_LEG_REORDER_M: f32 = 110.0;
/// v0.3.18: hold the driver at the wheel up to this long while the partner (Jason/Lucia) walks into
/// the backseat; if still outside after this, seat them straight into the backseat before departure.
const PARTNER_BOARD_WAIT_MS: u64 = 4_500;
const TAXI_STUCK_MS: u64 = 40_000;
/// A helicopter ride is over once it has landed this close to the waypoint.
const HELI_TAXI_ARRIVE_M: f32 = 80.0;
/// A boat ride ends this close to the waypoint (it is often on the shore).
const BOAT_TAXI_ARRIVE_M: f32 = 90.0;
const HELI_SETTLE_MS: u64 = 1_500;
/// Skip the Trip: held this high over the waypoint until the ground there loads.
const SKIP_HOLD_ABOVE_M: f32 = 40.0;
/// Garage > Vehicles: Upgraded: extra engine power (percent).
const TUNE_POWER_PCT: f32 = 30.0;
const SKIP_GIVE_UP_MS: u64 = 25_000;
/// Skip the Trip: screen fade out and back in (ms).
const SKIP_FADE_OUT_MS: u32 = 900;
const SKIP_FADE_IN_MS: u32 = 1_200;
/// No warp seat-in sooner than this after the boss left a vehicle (the game's seat-in after a
/// warp-out can crash).
const SEAT_IN_GAP_MS: u64 = 2_000;
/// Nothing within this many metres at rotor height around a landing spot.
const ROTOR_CLEAR_M: f32 = 7.5;
/// The boss this close to their gang boat: the enter button boards it.
/// v0.3.15: 9 m from the boat's centre missed a press from the stern or the dock beside a long boat.
const BOAT_BOARD_M: f32 = 14.0;
/// How long the game's own boarding gets before the boss is put at the wheel.
const BOAT_BOARD_GRACE_MS: u64 = 1_200;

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
// v0.5.9: full personal-vehicle ownership + anti-theft tracker/alarm/immobilizer strip (verified 1.0.2.1):
const CMD_SET_VEHICLE_IS_CONSIDERED_BY_PLAYER: u64 = 0x93A7_DA1A_AB7F_F2C7; // (veh, bool)
const CMD_SET_VEHICLE_CAN_SAVE_IN_GARAGE: u64 = 0x644F_AD83_099B_CA80; // (veh, bool)
const CMD_SET_VEHICLE_NOT_STEALABLE_AMBIENTLY: u64 = 0xA654_094D_F636_8F51; // (veh, bool)
const CMD_SET_VEHICLE_ALARM: u64 = 0xAF1B_44AD_E11A_2AB3; // (veh, bool)
const CMD_STOP_BRINGING_VEHICLE_TO_HALT: u64 = 0x0225_E7D1_83F9_CCF4; // (veh)
// v0.6.1 (IDA 9.5 verified 1.0.2.1):
// - SET_ENTITY_CAN_BE_STOLEN(veh, false) sets Comp30 + 0xE0 bit 2 (0x04), which kills the GPS
//   tracker (`sub_14301D550`) and stops `sub_144FC0DB0` from re-setting `IS_STOLEN` / firing
//   `Wanted_OnCrime` on planes, seaplanes, helicopters, and sports/race cars!
// - CLEAR_IMMOBILISER_B(veh, false) clears Comp18 + 0x10 bit 12.
pub(crate) const CMD_SET_ENTITY_CAN_BE_STOLEN: u64 = 0x61DEA2C9_752A9062; // (veh, bool)
pub(crate) const CMD_CLEAR_IMMOBILISER_B: u64 = 0xEF71_85CF_3B34_C7C6; // (veh, bool)
const VEHICLE_UNLOCKED: i32 = 1;

/// The vehicle's lock state, stolen flag and whether it is drivable (for the log).
pub(crate) fn vehicle_access(g: &Game<'_>, v: &Vehicle<'_>) -> Option<(i32, bool, bool)> {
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

/// v0.5.9 / v0.6.1: strips anti-theft police trackers, alarm, immobilizer (A & B), hotwire, and
/// stolen flags, sets `Comp30 + 0xE0` bit 2 (`SET_ENTITY_CAN_BE_STOLEN(veh, false)`) so the GPS
/// tracker (`sub_14301D550`) and theft gatekeeper (`sub_144FC0DB0`) never arm, and marks `v` as a
/// player-owned personal vehicle (usable trunk + garage ownership) without changing door locks.
/// Returns `(can_be_stolen_ok, immobiliser_b_ok)` indicating both v0.6.1 hashes resolved & ran.
pub(crate) fn apply_owned_tracker_strip_diag(g: &Game<'_>, v: &Vehicle<'_>) -> (bool, bool) {
    let Ok(h) = v.handle() else { return (false, false) };
    let call_bool = |hash: u64, val: bool| -> bool {
        let mut a = viper::commands::Args::new();
        a.handle(h).bool(val);
        // SAFETY: each verified GTA VI 1.0.2.1 command takes (Vehicle, BOOL) -> void.
        unsafe { g.call_by_hash(hash, &a, 0) }.is_some()
    };
    // Keep vehicles natively enterable (prevents Lazer arm-shake & called-SUV door hesitation!)
    // while still stripping tracker, immobiliser, alarm, hotwire & wanted-influence flags.
    let can_be_stolen_ok = call_bool(CMD_SET_ENTITY_CAN_BE_STOLEN, true);
    let immobiliser_b_ok = call_bool(CMD_CLEAR_IMMOBILISER_B, false);
    let _ = call_bool(CMD_SET_VEHICLE_IS_STOLEN, false);
    let _ = call_bool(CMD_SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER, true);
    let _ = call_bool(CMD_SET_VEHICLE_IS_CONSIDERED_BY_PLAYER, true);
    let _ = call_bool(CMD_SET_VEHICLE_CAN_SAVE_IN_GARAGE, true);
    let _ = call_bool(CMD_SET_VEHICLE_NOT_STEALABLE_AMBIENTLY, false);
    let _ = call_bool(CMD_SET_VEHICLE_INFLUENCES_WANTED_LEVEL, false);
    let _ = call_bool(CMD_SET_VEHICLE_ALARM, false);
    let _ = call_bool(CMD_SET_VEHICLE_NEEDS_TO_BE_HOTWIRED, false);
    let _ = call_bool(CMD_SET_VEHICLE_UNDRIVEABLE, false);
    {
        let mut a = viper::commands::Args::new();
        a.handle(h);
        // SAFETY: VEHICLE::STOP_BRINGING_VEHICLE_TO_HALT(Vehicle) -> void.
        let _ = unsafe { g.call_by_hash(CMD_STOP_BRINGING_VEHICLE_TO_HALT, &a, 0) };
    }
    (can_be_stolen_ok, immobiliser_b_ok)
}

/// Quiet wrapper around [`apply_owned_tracker_strip_diag`] for steady-state ticks & spawn-settle.
pub(crate) fn apply_owned_tracker_strip_quiet(g: &Game<'_>, v: &Vehicle<'_>) {
    let _ = apply_owned_tracker_strip_diag(g, v);
}

/// Clears `CAN_BE_STOLEN = false` / `NOT_STEALABLE_AMBIENTLY = true` and player lock flags on
/// managed aircraft (Wild Hog Lazer & Skyfall Nimbus) while keeping tracker/alarm/hotwire disabled.
pub(crate) fn allow_native_aircraft_entry(g: &Game<'_>, v: &Vehicle<'_>) {
    let Ok(h) = v.handle() else { return };
    let call_bool = |hash: u64, val: bool| -> bool {
        let mut a = viper::commands::Args::new();
        a.handle(h).bool(val);
        unsafe { g.call_by_hash(hash, &a, 0) }.is_some()
    };
    let steal_ok = call_bool(CMD_SET_ENTITY_CAN_BE_STOLEN, true);
    let ambient_ok = call_bool(CMD_SET_VEHICLE_NOT_STEALABLE_AMBIENTLY, false);
    let all_pl_ok = call_bool(CMD_SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS, false);
    let lock_ok = natives::set_vehicle_doors_locked(g, v, VEHICLE_UNLOCKED);
    let pl_ok = natives::set_vehicle_doors_locked_for_player(g, v, false);
    let has_drv = v.driver().ok().flatten().is_some();
    viper::log!(
        "crime-syndicate: aircraft entry unlocked (has_drv={has_drv}, steal={steal_ok}, ambient={ambient_ok}, all_pl={all_pl_ok}, lock={lock_ok}, pl={pl_ok})"
    );
}

/// Makes a gang vehicle the boss's personal owned vehicle: doors & trunk unlocked for the player,
/// anti-theft GPS police tracker / alarm / immobilizer stripped, not stolen, player-owned &
/// player-considered (usable trunk + garage-saveable), no hotwiring, and raises no wanted level.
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
    apply_owned_tracker_strip_quiet(g, v);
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

/// v0.3.11 / v0.5.1 / v0.5.2: where a called car starts: a road node ~55–80 m from the boss.
/// Prefers road nodes whose lane heading already faces TOWARD the player (`heading_points_toward`),
/// and otherwise spawns facing `heading_toward(n, me)` so drivers NEVER spawn facing away down a
/// one-way avenue!
/// v1.0.0-beta.27: Pure universal upstream-road check for ANY called car — requires
/// `dot(lane_dir, normalize(player_pos - node_pos)) > 0.5` so called vehicles ALWAYS spawn
/// upstream driving FORWARD toward the player (NEVER ahead pointing away requiring a reverse/U-turn!).
pub(crate) fn is_upstream_towards_player(node_pos: Vec3, node_hdg: f32, player_pos: Vec3) -> bool {
    let (s, c) = crate::heist::sin_cos(node_hdg);
    let lx = -s;
    let ly = c;
    let dx = player_pos.x - node_pos.x;
    let dy = player_pos.y - node_pos.y;
    let len = sqrt_f32(dx * dx + dy * dy);
    if len < 0.01 {
        return false;
    }
    ((lx * dx + ly * dy) / len) > 0.5
}

/// v1.0.0-beta.27: Unified called-car road-node spawner used by Empire deliveries, Manager SUV,
/// Prison Break SUV, and Skyfall Part 2 SUV:
/// - Probes 16 compass angles × 4 radii (`35, 50, 68, 88 m`), rejecting water & midair nodes.
/// - Strictly prioritizes upstream road lanes where `dot(lane_dir, to_player) > 0.5` (driving
///   FORWARD toward the player, NEVER ahead pointing away!).
/// - Computes `z = max(ground_z(node.z + 20.0), node.z) + 0.6` so vehicles NEVER clip into ground!
pub(crate) fn find_upstream_road_spawn(g: &Game<'_>, me: Vec3, seed: u64) -> (Vec3, f32) {
    let off = (seed % 16) as usize;
    let mut best_upstream: Option<(f32, Vec3, f32)> = None;
    let mut best_fallback: Option<(f32, Vec3, f32)> = None;
    for r in [42.0f32, 58.0, 74.0, 32.0] {
        for k in 0..16 {
            let angle = ((k + off) % 16) as f32 * core::f32::consts::TAU / 16.0;
            let (x, y) = ring_point(me, angle, r);
            let probe = Vec3::new(x, y, resolve_ground_z(g, x, y, me.z + 10.0));
            let Some((n, h)) = natives::road_node_near_typed(g, probe, 0)
                .or_else(|| natives::road_node_near(g, probe))
            else {
                continue;
            };
            let d = n.distance(me);
            if !(24.0..=115.0).contains(&d) || (n.z - me.z).abs() > 22.0 {
                continue;
            }
            if !natives::on_road(g, n).unwrap_or(true) {
                continue;
            }
            if matches!(g.water_height(Vec3::new(n.x, n.y, n.z + 2.0)), Ok(Some(w)) if w > n.z - 0.8) {
                continue;
            }
            let gz = engine::ground_z(Vec3::new(n.x, n.y, n.z + 20.0)).unwrap_or(n.z);
            let safe_z = gz.max(n.z) + 0.6;
            let at = Vec3::new(n.x, n.y, safe_z);
            let score = (d - 48.0).abs();
            if is_upstream_towards_player(n, h, me) {
                if best_upstream.is_none_or(|(bs, _, _)| score < bs) {
                    best_upstream = Some((score, at, h));
                }
            } else if best_fallback.is_none_or(|(bs, _, _)| score < bs) {
                best_fallback = Some((score, at, heading_toward(at, me)));
            }
        }
    }
    if let Some((_, p, h)) = best_upstream {
        return (p, h);
    }
    if let Some((_, p, h)) = best_fallback {
        return (p, h);
    }
    let gz = engine::ground_z(Vec3::new(me.x + 28.0, me.y + 18.0, me.z + 20.0)).unwrap_or(me.z);
    let p = Vec3::new(me.x + 28.0, me.y + 18.0, gz.max(me.z) + 0.6);
    (p, heading_toward(p, me))
}

pub(crate) fn car_start(g: &Game<'_>, me: Vec3, seed: u64) -> (Vec3, f32) {
    find_upstream_road_spawn(g, me, seed)
}

#[allow(dead_code)]
fn _legacy_car_start(g: &Game<'_>, me: Vec3, seed: u64) -> (Vec3, f32) {
    let off = (seed % 16) as usize;
    let mut fallback: Option<(Vec3, f32, f32)> = None;
    for r in [70.0f32, 60.0, 80.0, 55.0, 90.0] {
        for k in 0..16 {
            let angle = ((k + off) % 16) as f32 * core::f32::consts::TAU / 16.0;
            let (x, y) = ring_point(me, angle, r);
            let probe = Vec3::new(x, y, resolve_ground_z(g, x, y, me.z));
            let Some((n, h)) = natives::road_node_near_typed(g, probe, 0) else { continue };
            let d = n.distance(me);
            if !(45.0..=110.0).contains(&d) || (n.z - me.z).abs() > 25.0 {
                continue;
            }
            if matches!(g.water_height(Vec3::new(n.x, n.y, n.z + 1.0)), Ok(Some(w)) if w > n.z - 0.5) {
                continue;
            }
            let at = Vec3::new(n.x, n.y, n.z + 0.5);
            if heading_points_toward(h, at, me) {
                viper::log!("crime-syndicate: car starts on the road {:.0} m out at ({:.0}, {:.0}, {:.1}) heading {:.0} (facing player)", d, n.x, n.y, n.z, h);
                return (at, h);
            }
            if fallback.is_none() {
                fallback = Some((at, heading_toward(at, me), d));
            }
        }
    }
    if let Some((at, h, d)) = fallback {
        viper::log!("crime-syndicate: car starts on the road {:.0} m out at ({:.0}, {:.0}, {:.1}) turned toward player", d, at.x, at.y, at.z);
        return (at, h);
    }
    let at = far_road_spot(g, me, seed);
    viper::log!("crime-syndicate: no road node 45-110 m out: car starts at ({:.0}, {:.0})", at.x, at.y);
    (at, heading_toward(at, me))
}

/// A spot on a road 50-110 m from the boss: behind a world car there, else a ring point.
fn far_road_spot(g: &Game<'_>, me: Vec3, seed: u64) -> Vec3 {
    let mine = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    let mut best: Option<(Vec3, f32)> = None;
    for v in g.vehicles() {
        if Some(v.address()) == mine {
            continue;
        }
        let Ok(p) = v.position() else { continue };
        let d = p.distance(me);
        if !(50.0..=110.0).contains(&d) || (p.z - me.z).abs() > 20.0 {
            continue;
        }
        let h = v.heading().unwrap_or(0.0);
        // 9 m behind it, on its lane.
        let at = Vec3::new(p.x + approx_sin(h) * 9.0, p.y - approx_cos(h) * 9.0, p.z);
        if best.is_none_or(|(_, bd)| (d - 70.0).abs() < (bd - 70.0).abs()) {
            best = Some((at, d));
        }
    }
    if let Some((at, _)) = best {
        return Vec3::new(at.x, at.y, resolve_ground_z(g, at.x, at.y, at.z));
    }
    let angle = (seed % 628) as f32 / 100.0;
    let (x, y) = ring_point(me, angle, 75.0);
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
pub(crate) fn water_near(g: &Game<'_>, c: Vec3, radii: &[f32]) -> Option<Vec3> {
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

/// v0.5.3: pure helper — whether a helicopter item is the amphibious Sea Sparrow.
pub(crate) fn is_sea_heli_item(idx: usize) -> bool {
    GARAGE.get(idx).is_some_and(|i| i.label == "Sea helicopter")
}

/// v0.5.3: pure decision — amphibious Sea Sparrow prefers open water whenever open ocean/bay
/// water is available nearby (so calling it from a bridge over the sea lands on open water, never
/// on the highway deck!).
pub(crate) fn choose_heli_landing_kind(is_sea_heli: bool, has_open_water: bool) -> bool {
    is_sea_heli && has_open_water
}

/// v0.5.3: searches for a clean open-water landing spot for the amphibious Sea Sparrow.
/// Rejects shallow puddles, anything under a bridge deck (upward sky raycast), roads, nearby
/// traffic/boats, and rotor-height obstacles (bridge pilings/railings).
fn sea_water_landing_spot(g: &Game<'_>, center: Vec3, radii: &[f32], own: Option<&Vehicle<'_>>) -> Option<Vec3> {
    let own_e = own.map(|v| v.entity());
    let skip = own_e.as_ref();
    let own_at = own.and_then(|v| v.position().ok());
    let traffic: Vec<Vec3> = g
        .vehicles()
        .iter()
        .filter_map(|v| v.position().ok())
        .filter(|p| own_at.is_none_or(|o| o.distance(*p) > 0.5))
        .collect();
    for &r in radii {
        for k in 0..16 {
            if r == 0.0 && k > 0 {
                break;
            }
            let angle = k as f32 * core::f32::consts::TAU / 16.0;
            let (x, y) = if r == 0.0 { (center.x, center.y) } else { ring_point(center, angle, r) };
            let Ok(Some(wz)) = g.water_height(Vec3::new(x, y, 5.0)) else { continue };
            // Must be real open water (seabed/ground at least 1.2 m below surface, not a puddle).
            let ground = engine::ground_z(Vec3::new(x, y, wz + 30.0));
            if ground.is_some_and(|gz| gz >= wz - 1.2) {
                continue;
            }
            let at = Vec3::new(x, y, wz + 0.5);
            // Never pick a spot on/under a bridge or highway road!
            if natives::on_road(g, Vec3::new(x, y, wz + 1.0)) == Some(true) {
                continue;
            }
            if traffic.iter().any(|p| p.distance(at) < 22.0) {
                continue;
            }
            // Open sky all the way up (+60 m) guarantees we are NOT under a highway bridge deck!
            if !matches!(
                g.raycast(Vec3::new(x, y, wz + 1.5), Vec3::new(x, y, wz + 60.0), Hits::EVERYTHING, skip),
                Ok(None)
            ) {
                continue;
            }
            // Rotor clearance at +2.6 m and +5.6 m above water (clears bridge pilings & docks).
            let clear = [2.6f32, 5.6f32].iter().all(|&dz| {
                let rotor = Vec3::new(x, y, wz + dz);
                (0..8).all(|i| {
                    let a = i as f32 * core::f32::consts::TAU / 8.0;
                    let (ex, ey) = ring_point(rotor, a, ROTOR_CLEAR_M);
                    matches!(g.raycast(rotor, Vec3::new(ex, ey, rotor.z), Hits::EVERYTHING, skip), Ok(None))
                })
            });
            if clear {
                viper::log!(
                    "crime-syndicate: Sea Sparrow open-water landing spot chosen at ({:.0}, {:.0}, {:.1})",
                    at.x, at.y, at.z
                );
                return Some(at);
            }
        }
    }
    None
}

/// A helicopter landing spot 35-120 m from the boss that it can also take off from (v0.3.4):
/// flat over the rotor's footprint, open sky, nothing at rotor height within `ROTOR_CLEAR_M`
/// (trees, poles, walls), dry (or open water first for amphibious Sea Sparrow!), not on a road,
/// and no vehicle within 25 m (traffic would hit it).
pub(crate) fn landing_spot_for(g: &Game<'_>, me: Vec3, is_sea_heli: bool) -> Option<Vec3> {
    if is_sea_heli {
        let water_spot = sea_water_landing_spot(g, me, &[30.0, 45.0, 65.0, 85.0, 110.0, 140.0], None);
        if choose_heli_landing_kind(true, water_spot.is_some()) {
            return water_spot;
        }
    }
    // v0.5.3: a bridge over water is NOT a rooftop helipad (`on_road == true` skips structure search).
    let on_bridge = natives::on_road(g, me) == Some(true);
    if is_elevated(me) && !on_bridge {
        if let Some(p) = landing_spot_within(g, me, &[12.0, 16.0, 21.0, 27.0, 34.0], 5.0, true, None) {
            viper::log!("crime-syndicate: the boss is up on a structure: landing spot on it at ({:.0}, {:.0}, {:.1})", p.x, p.y, p.z);
            return Some(p);
        }
        viper::log!("crime-syndicate: the boss is up on a structure, no landing room on it: searching the ground around");
    }
    landing_spot_within(g, me, &[45.0, 60.0, 80.0, 35.0, 100.0, 120.0], 12.0, false, None)
}

/// v0.3.15: no prop this close to a landing spot.
const PROP_CLEAR_M: f32 = 6.0;
/// v0.3.15: no ped this close to a landing spot.
const ROTOR_PED_CLEAR_M: f32 = 10.0;

/// v0.3.15: standing this high over the street means a roof or a tower top.
const ELEVATED_M: f32 = 8.0;

/// The street level around `p`: the median ground height 40 m out in 8 directions (the game's
/// terrain height is a coarse map that includes buildings: 21.9 m over a 7 m street, 106.9 m over a
/// 100.9 m roof, measured at Vice Beach 2026-12-12, so it can't tell a roof from the ground).
fn street_z(p: Vec3) -> Option<f32> {
    let mut zs: Vec<f32> = (0..8)
        .filter_map(|i| {
            let (x, y) = ring_point(p, i as f32 * core::f32::consts::TAU / 8.0, 40.0);
            engine::ground_z(Vec3::new(x, y, p.z + 60.0))
        })
        .collect();
    if zs.len() < 5 {
        return None;
    }
    zs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    Some(zs[zs.len() / 2])
}

fn is_elevated(p: Vec3) -> bool {
    street_z(p).is_some_and(|s| p.z - s > ELEVATED_M)
}

/// A landing spot on one of the rings `radii` around `me`, at most `max_dz` above or below it.
/// `on_structure`: the search is on a roof (spots there skip the road and traffic checks).
fn landing_spot_within(g: &Game<'_>, me: Vec3, radii: &[f32], max_dz: f32, on_structure: bool, own: Option<&Vehicle<'_>>) -> Option<Vec3> {
    // v0.3.15: the helicopter looking for its own spot is not in the way (it hovers over it).
    let own_e = own.map(|v| v.entity());
    let skip = own_e.as_ref();
    let own_at = own.and_then(|v| v.position().ok());
    let traffic: Vec<Vec3> = g.vehicles().iter().filter_map(|v| v.position().ok()).filter(|p| own_at.is_none_or(|o| o.distance(*p) > 0.5)).collect();
    let street = if on_structure { street_z(me) } else { None };
    // Why candidates were turned down, for the log: unloaded, dz, water, uneven, ped, prop,
    // traffic, road, near road, sky, rotor.
    let mut no = [0u16; 11];
    for &r in radii {
        for k in 0..16 {
            if r == 0.0 && k > 0 {
                break;
            }
            let angle = k as f32 * core::f32::consts::TAU / 16.0;
            let (x, y) = ring_point(me, angle, r);
            // v0.3.15: only where the ground is loaded (the fallback height of an unloaded area
            // is the coarse terrain map: 16.4 m over a 2.8 m beach, and the helicopter was wrecked
            // on the props there, headless 2026-12-12).
            let Some(z) = engine::ground_z(Vec3::new(x, y, me.z + 40.0)) else {
                no[0] += 1;
                continue;
            };
            if (z - me.z).abs() > max_dz {
                no[1] += 1;
                continue;
            }
            if let Ok(Some(_)) = g.water_height(Vec3::new(x, y, z + 0.5)) {
                no[2] += 1;
                continue;
            }
            let flat = [(5.0f32, 0.0f32), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0), (3.5, 3.5), (-3.5, 3.5), (3.5, -3.5), (-3.5, -3.5)]
                .iter()
                .all(|(dx, dy)| engine::ground_z(Vec3::new(x + dx, y + dy, z + 40.0)).is_some_and(|q| (q - z).abs() < 0.9));
            if !flat {
                no[3] += 1;
                continue;
            }
            let at = Vec3::new(x, y, z);
            // v0.3.15: nobody under the rotor (a spot 7.6 m from the boss on a roof: the rotor
            // struck them and the helicopter was wrecked on touchdown, headless 2026-12-12).
            if g.peds_near(at, ROTOR_PED_CLEAR_M).iter().any(|p| is_ped_living(p)) {
                no[4] += 1;
                continue;
            }
            // v0.3.15: no props under the helicopter (beach umbrellas and chairs are below the
            // rotor rays; taller things farther out are the rotor rays' job).
            if !g.objects_near(at, PROP_CLEAR_M).is_empty() {
                no[5] += 1;
                continue;
            }
            let raised = street.is_some_and(|s| at.z - s > ELEVATED_M);
            if !raised && traffic.iter().any(|p| p.distance(at) < 25.0) {
                no[6] += 1;
                continue;
            }
            // v0.5.3: never land on a road/highway deck EVEN when elevated (bridges over water!).
            if natives::on_road(g, at) == Some(true) {
                no[7] += 1;
                continue;
            }
            // v0.3.12: no road within `HELI_ROAD_CLEAR_M` either: one landed 10 m from a road and
            // passing traffic hit it until it blew up (health 1000 -> 520 -> 280 -> 0 in 15 s).
            let near_road = [HELI_ROAD_CLEAR_M * 0.5, HELI_ROAD_CLEAR_M].iter().any(|&rr| {
                (0..8).any(|i| {
                    let (rx, ry) = ring_point(at, i as f32 * core::f32::consts::TAU / 8.0, rr);
                    natives::on_road(g, Vec3::new(rx, ry, z)) == Some(true)
                })
            });
            if near_road && !raised {
                no[8] += 1;
                continue;
            }
            if !matches!(g.raycast(Vec3::new(x, y, z + 1.5), Vec3::new(x, y, z + 60.0), Hits::EVERYTHING, skip), Ok(None)) {
                no[9] += 1;
                continue;
            }
            // v0.3.18: check rotor clearance at both z + 2.6 m (trunks/walls) and z + 5.6 m
            // (tree canopies/palms) so wooded areas don't pass as clear landing zones.
            let clear = [2.6f32, 5.6f32].iter().all(|&dz| {
                let rotor = Vec3::new(x, y, z + dz);
                (0..8).all(|i| {
                    let a = i as f32 * core::f32::consts::TAU / 8.0;
                    let (ex, ey) = ring_point(rotor, a, ROTOR_CLEAR_M);
                    matches!(g.raycast(rotor, Vec3::new(ex, ey, rotor.z), Hits::EVERYTHING, skip), Ok(None))
                })
            });
            if clear {
                return Some(Vec3::new(x, y, z + 0.6));
            }
            no[10] += 1;
        }
    }
    viper::log!("crime-syndicate: landing search around ({:.0}, {:.0}, {:.1}): none; turned down {:?} (unloaded, dz, water, uneven, ped, prop, traffic, road, near road, sky, rotor)", me.x, me.y, me.z, no);
    None
}

/// v0.3.15: a ride's landing spot near the waypoint `wp` (on the ground or a roof there): the
/// closest spot within `HELI_GOAL_M` that is flat, open to the sky and clear of trees, poles and
/// walls at rotor height. 0.3.14 landed on the waypoint itself, into trees with open ground around
/// (deidara zika, 2026-12-12).
fn landing_spot_near_for(g: &Game<'_>, wp: Vec3, own: &Vehicle<'_>, is_sea_heli: bool) -> Option<Vec3> {
    if is_sea_heli {
        let water_spot = sea_water_landing_spot(g, wp, &[0.0, 20.0, 35.0, 55.0, 80.0, 110.0, 140.0], Some(own));
        if choose_heli_landing_kind(true, water_spot.is_some()) {
            return water_spot;
        }
    }
    let rings = [0.0, 15.0, 25.0, 35.0, 50.0, 70.0, 90.0, 120.0, HELI_GOAL_M];
    let on_bridge = natives::on_road(g, wp) == Some(true);
    landing_spot_within(g, wp, &rings, 14.0, is_elevated(wp) && !on_bridge, Some(own))
}

/// v0.5.0: restricted airspace zones that helicopter pilots detour around when the player's
/// wanted level is below 3 (unless the waypoint itself is inside the zone).
/// VCIA's Runway 27 alone spans x = -3507..-2209 at y = -258 (1.3 km), with terminals/south
/// tarmac around (-2560, -780), so VCIA is covered by two generous overlapping circles protecting
/// the full airport perimeter with margin.
const NO_FLY_ZONES: [(&str, f32, f32, f32); 4] = [
    ("Leonida State Prison", -5155.0, 1690.0, 560.0),
    ("Mile Zero Air Station", -7005.0, -6550.0, 720.0),
    ("Vice City International Airport", -2860.0, -320.0, 880.0),
    ("Vice City International Airport", -2560.0, -780.0, 750.0),
];

const NO_FLY_CLEAR_MARGIN_M: f32 = 220.0;
const NO_FLY_WAYPOINT_REACH_M: f32 = 150.0;

fn dist2d(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    sqrt_f32((ax - bx) * (ax - bx) + (ay - by) * (ay - by))
}

/// Returns `(t, closest_x, closest_y, d_min)` if 2D segment `a -> b` enters circle `(cx, cy, r)`.
fn segment_hits_circle(a: Vec3, b: Vec3, cx: f32, cy: f32, r: f32) -> Option<(f32, f32, f32, f32)> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 25.0 {
        return None;
    }
    let t = (((cx - a.x) * dx + (cy - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    let px = a.x + dx * t;
    let py = a.y + dy * t;
    let d_min = dist2d(px, py, cx, cy);
    (d_min < r).then_some((t, px, py, d_min))
}

/// Whether point `(x, y)` lies strictly inside any active restricted zone (excluding zones
/// containing `dest`).
fn point_inside_any_zone(x: f32, y: f32, dest: Vec3) -> bool {
    NO_FLY_ZONES.iter().any(|&(_, cx, cy, r)| {
        dist2d(dest.x, dest.y, cx, cy) >= r && dist2d(x, y, cx, cy) < r + 40.0
    })
}

/// v0.5.0 / v0.8.0: plans a complete sequential detour waypoint list `[wp1, ...]` so EVERY segment
/// of `from -> wp1 -> ... -> dest` stays completely outside all restricted no-fly zones (including
/// VCIA's full runway + terminal footprint, Leonida State Prison, and Mile Zero Air Station).
pub(crate) fn heli_plan_no_fly_detours(from: Vec3, dest: Vec3, wanted: u32) -> Option<(Vec<Vec3>, &'static str)> {
    if wanted >= 3 || dist2d(from.x, from.y, dest.x, dest.y) < 40.0 {
        return None;
    }
    let mut path: Vec<Vec3> = vec![from, dest];
    let mut hit_zone: Option<&'static str> = None;

    for _pass in 0..8 {
        let mut inserted = false;
        let mut seg_idx = 0;
        while seg_idx + 1 < path.len() {
            let a = path[seg_idx];
            let b = path[seg_idx + 1];
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let len = sqrt_f32(dx * dx + dy * dy).max(1.0);

            let mut earliest: Option<(f32, usize, f32, f32)> = None;
            for (zi, &(_, cx, cy, r)) in NO_FLY_ZONES.iter().enumerate() {
                if dist2d(dest.x, dest.y, cx, cy) < r {
                    continue;
                }
                if let Some((t, px, py, _)) = segment_hits_circle(a, b, cx, cy, r) {
                    if earliest.is_none_or(|(bt, _, _, _)| t < bt) {
                        earliest = Some((t, zi, px, py));
                    }
                }
            }
            if let Some((_, zi, px, py)) = earliest {
                let (name, cx, cy, r) = NO_FLY_ZONES[zi];
                if hit_zone.is_none() {
                    hit_zone = Some(name);
                }
                let clear = r + NO_FLY_CLEAR_MARGIN_M;
                let nx = -dy / len;
                let ny = dx / len;
                // Evaluate both perpendicular bypass sides (plus radial exit if starting inside)
                // and pick the candidate that is outside ALL other zones and minimizes detour length.
                let mut candidates = vec![
                    Vec3::new(cx + nx * clear, cy + ny * clear, dest.z),
                    Vec3::new(cx - nx * clear, cy - ny * clear, dest.z),
                ];
                let off = dist2d(px, py, cx, cy);
                if off > 1.0 {
                    candidates.push(Vec3::new(
                        cx + (px - cx) / off * clear,
                        cy + (py - cy) / off * clear,
                        dest.z,
                    ));
                }
                // Also try diagonal tangent corners so wide overlapping VCIA circles clear cleanly.
                let ux = dx / len;
                let uy = dy / len;
                let diag = clear * 1.15;
                candidates.push(Vec3::new(cx + (nx - ux) * 0.707 * diag, cy + (ny - uy) * 0.707 * diag, dest.z));
                candidates.push(Vec3::new(cx + (-nx - ux) * 0.707 * diag, cy + (-ny - uy) * 0.707 * diag, dest.z));
                candidates.push(Vec3::new(cx + (nx + ux) * 0.707 * diag, cy + (ny + uy) * 0.707 * diag, dest.z));
                candidates.push(Vec3::new(cx + (-nx + ux) * 0.707 * diag, cy + (-ny + uy) * 0.707 * diag, dest.z));

                let mut best_wp = candidates[0];
                let mut best_score = f32::MAX;
                for c in candidates {
                    // Skip degenerate points nearly identical to an endpoint.
                    if dist2d(c.x, c.y, a.x, a.y) < 35.0 || dist2d(c.x, c.y, b.x, b.y) < 35.0 {
                        continue;
                    }
                    let penalty = if point_inside_any_zone(c.x, c.y, dest) { 50_000.0 } else { 0.0 };
                    let score = penalty + dist2d(a.x, a.y, c.x, c.y) + dist2d(c.x, c.y, b.x, b.y);
                    if score < best_score {
                        best_score = score;
                        best_wp = c;
                    }
                }
                path.insert(seg_idx + 1, best_wp);
                inserted = true;
                if path.len() >= 8 {
                    break;
                }
                break;
            }
            seg_idx += 1;
        }
        if !inserted || path.len() >= 8 {
            break;
        }
    }

    let zone = hit_zone?;
    let wps: Vec<Vec3> = path[1..path.len() - 1].to_vec();
    (!wps.is_empty()).then_some((wps, zone))
}

/// First detour waypoint if `from -> dest` crosses any restricted no-fly zone.
#[cfg(test)]
fn heli_avoid_no_fly(from: Vec3, dest: Vec3, wanted: u32) -> Option<(Vec3, &'static str)> {
    let (wps, zone) = heli_plan_no_fly_detours(from, dest, wanted)?;
    wps.into_iter().next().map(|wp| (wp, zone))
}

/// v0.3.15: a ride flies this high over the waypoint until it has a landing spot.
const HELI_CRUISE_UP_M: f32 = 90.0;

/// v0.3.18: aborts a destination landing and transitions straight into the parachute bail-out
/// climb (used both when no clear landing spot exists near the waypoint and when trees/obstacles
/// keep the pilot swaying/stalled overhead).
#[allow(clippy::too_many_arguments)]
fn start_heli_bail(
    g: &Game<'_>,
    st: &mut ModState,
    talk: &mut crate::talk::Talk,
    on: bool,
    d: &mut Delivery,
    v: &Vehicle<'_>,
    drv: &Ped<'_>,
    vp: Vec3,
    now: u64,
    notes: &mut Vec<String>,
    reason: &str,
) {
    viper::log!("crime-syndicate: ride: {reason}: starting bail-out climb");
    d.goal = None;
    d.land_watch.reset();
    d.bail = Bail::Climbing;
    d.bail_ms = now;
    d.last_order_ms = now;
    crate::talk::ride_over(talk);
    crate::talk::pilot_no_landing(g, talk, on, d.driver, d.started_ms);
    st.talk = core::mem::take(talk);
    crate::favours::boss_line(g, st, crate::favours::BossMoment::NoLanding);
    *talk = core::mem::take(&mut st.talk);
    notes.push(String::from("No clear landing zone there. The pilot climbs: get ready to jump."));
    let ground = engine::terrain_height(vp.x, vp.y).unwrap_or(vp.z - 50.0).max(0.0);
    natives::heli_fly(g, drv, v, Vec3::new(vp.x, vp.y, ground + HELI_BAIL_UP_M), 15.0);
}

/// v0.3.15: one step of the bail-out: the pilot climbs, then everyone gets a parachute and the
/// pilot says to jump; the boss jumps with the exit button (the ride's "boss got out" step then
/// sends the crew after them and the pilot off).
#[allow(clippy::too_many_arguments)]
fn heli_bail_step(
    g: &Game<'_>,
    st: &mut ModState,
    talk: &mut crate::talk::Talk,
    on: bool,
    d: &mut Delivery,
    v: &Vehicle<'_>,
    drv: &Ped<'_>,
    vp: Vec3,
    now: u64,
    _notes: &mut Vec<String>,
) {
    let ground = engine::terrain_height(vp.x, vp.y).unwrap_or(vp.z - 50.0).max(0.0);
    let up = vp.z - ground;
    match d.bail {
        Bail::Climbing => {
            let climbed = now.saturating_sub(d.bail_ms);
            if up >= HELI_BAIL_JUMP_UP_M || (climbed >= HELI_CLIMB_MS && up >= 100.0) {
                d.bail = Bail::Jump;
                d.bail_ms = now;
                // Hold here.
                natives::heli_fly(g, drv, v, vp, 5.0);
                // v0.3.17: the boss first, through the game's own give (it also gives one to the
                // boss's group: Lucia), then everyone else aboard but the pilot (the crew).
                let mut given = 0;
                if let Ok(me) = g.player() {
                    if give_parachute(&me) {
                        given += 1;
                    }
                }
                let me_addr = g.player().ok().map(|m| m.address());
                for (_, p) in v.occupants().unwrap_or_default().into_iter().filter(|(s, p)| *s != Seat::Driver && Some(p.address()) != me_addr) {
                    if give_parachute(&p) {
                        given += 1;
                    }
                }
                viper::log!("crime-syndicate: bail-out at {up:.0} m over the ground after {} s: parachutes for {given}", climbed / 1000);
                crate::talk::pilot_jump(g, talk, on, d.driver, d.started_ms);
                st.talk = core::mem::take(talk);
                crate::favours::boss_line(g, st, crate::favours::BossMoment::Jump);
                *talk = core::mem::take(&mut st.talk);
                // (In the air the exit button jumps only when held.)
                let style = crate::prompt_style(g);
                let bail_note = style.bail_jump_note();
                let bail_hint = style.bail_jump_hint();
                crate::cs_hint_notify(g, st, crate::HINT_BAIL, &bail_note);
                crate::cs_hint_help(g, st, crate::HINT_BAIL, &bail_hint, 8_000);
            } else if now.saturating_sub(d.last_order_ms) >= 8_000 {
                natives::heli_fly(g, drv, v, Vec3::new(vp.x, vp.y, ground + HELI_BAIL_UP_M), 15.0);
                d.last_order_ms = now;
                viper::log!("crime-syndicate: bail-out: climbing, {up:.0} m over the ground");
            }
        }
        Bail::Jump => {
            if now.saturating_sub(d.bail_ms) >= 20_000 {
                d.bail_ms = now;
                let bail_hint = crate::prompt_style(g).bail_jump_hint();
                crate::cs_hint_help(g, st, crate::HINT_BAIL, &bail_hint, 6_000);
            }
        }
        Bail::None | Bail::Follow | Bail::Regroup => {}
    }
}

/// v0.3.17: gives `p` a parachute with its pack through the game's own give (`chute`); the bare
/// item (0.3.15) only on a game build where that isn't found (enough for the player, not an NPC).
fn give_parachute(p: &Ped<'_>) -> bool {
    if crate::chute::give(p) {
        return true;
    }
    let item = viper::items::Item::from_hash(PARACHUTE_ITEM);
    if p.item_count(item).unwrap_or(0) > 0 {
        return true;
    }
    match p.give_item(item, 1) {
        Ok(()) => true,
        Err(e) => {
            viper::log!("crime-syndicate: no parachute for {:#x}: {e:?}", p.address());
            false
        }
    }
}

/// v0.3.15: whether anyone but the pilot is still aboard (Lucia, crew).
fn riders_aboard(v: &Vehicle<'_>) -> usize {
    v.occupants().unwrap_or_default().into_iter().filter(|(seat, _)| *seat != Seat::Driver).count()
}

/// v0.3.17: how long riders wearing a pack get to follow the boss out, and to deploy their canopy.
const FOLLOW_OUT_MS: u64 = 12_000;
const FOLLOW_DEPLOY_MS: u64 = 18_000;
/// `TASK_LEAVE_VEHICLE` flag `0x10`: don't wait for the vehicle to stop/land (skips
/// `TaskExitVehicle` state 6 so riders actually step out of a hovering helicopter).
const LEAVE_BAIL_FLAGS: u32 = 0x10;

/// v0.3.17: one step of `Bail::Follow`: every rider wearing a pack is told to jump out (with
/// `LEAVE_BAIL_FLAGS`, without interrupting an active exit task). Once clear of the aircraft,
/// each jumper's canopy is opened via `FORCE_PED_TO_OPEN_PARACHUTE` (NPCs never press a ripcord on
/// their own, so `TaskT46` needs `Ped_SetDeployParachute(1)` to enter `TaskT68` canopy glide and
/// land safely). Returns false once every packed rider is out and under canopy (or timed out), so
/// the pilot flies off (or drops off anyone left aboard without a pack).
fn follow_boss_out(g: &Game<'_>, d: &mut Delivery, v: &Vehicle<'_>, now: u64) -> bool {
    let since = now.saturating_sub(d.bail_ms);
    let packed: Vec<Ped<'_>> = v
        .occupants()
        .unwrap_or_default()
        .into_iter()
        .filter(|(seat, p)| *seat != Seat::Driver && is_ped_living(p) && crate::chute::has_pack(p))
        .map(|(_, p)| p)
        .collect();
    if (d.last_order_ms == 0 || now.saturating_sub(d.last_order_ms) >= 6_000) && since < FOLLOW_OUT_MS && !packed.is_empty() {
        d.last_order_ms = now;
        for p in &packed {
            let leaving = p
                .task_of(TaskKind::LEAVE_VEHICLE)
                .map(|t| t.status(g).is_active())
                .unwrap_or(false);
            if !leaving {
                let r = p.leave_vehicle_with(v, LEAVE_BAIL_FLAGS);
                viper::log!("crime-syndicate: bail-out: {:#x} follows the boss out (flags {:#x}): {:?}", p.address(), LEAVE_BAIL_FLAGS, r.map(|_| ()));
            }
            if let Ok(h) = p.handle() {
                if !d.jumpers.contains(&h) {
                    d.jumpers.push(h);
                }
            }
        }
    }
    // If the partner (Jason or Lucia) already followed the boss out on their own (player group),
    // track them too so we make sure their canopy opens if they are falling without one.
    if let Some(l) = partner_ped(g, None) {
        if let Ok(lh) = l.handle() {
            if !d.jumpers.contains(&lh) {
                let aboard = l.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
                let air = crate::chute::state(&l).is_some_and(|(sky, s)| sky || s >= 0);
                if !aboard && is_ped_living(&l) && (air || (crate::chute::has_pack(&l) && l.position().ok().is_some_and(|q| q.z - engine::terrain_height(q.x, q.y).unwrap_or(q.z).max(0.0) > 20.0))) {
                    d.jumpers.push(lh);
                }
            }
        }
    }
    let mut need_deploy = 0;
    let mut line = String::new();
    for h in &d.jumpers {
        let Some(p) = g.ped_from_handle(*h) else { continue };
        let aboard = p.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
        let st = crate::chute::state(&p);
        let under_canopy = st.is_some_and(|(_, s)| s >= 1);
        let pos = p.position().ok();
        let ground = pos.and_then(|q| engine::terrain_height(q.x, q.y)).unwrap_or(0.0).max(0.0);
        let agl = pos.map_or(0.0, |q| q.z - ground);
        if aboard {
            if since < FOLLOW_DEPLOY_MS {
                need_deploy += 1;
            }
        } else if !under_canopy && agl > crate::chute::AIRBORNE_MIN_AGL_M && is_ped_living(&p) {
            // v0.6.2: keep supervising every living airborne jumper until canopy opens (`st >= 1`)
            // or they drop <= 12 m — no 18 s timeout cutting off deployment mid-fall!
            need_deploy += 1;
            let mut last_cmd = d.opened.iter().find(|(x, _)| x == h).map(|(_, t)| *t);
            let prev = last_cmd;
            let _ = crate::chute::step_airborne_parachute(g, &p, agl, d.bail_ms, &mut last_cmd, now);
            if last_cmd != prev {
                if let Some(t) = last_cmd {
                    if let Some(slot) = d.opened.iter_mut().find(|(x, _)| x == h) {
                        slot.1 = t;
                    } else {
                        d.opened.push((*h, t));
                    }
                }
            }
        }
        let pos_s = pos.map(|q| format!("({:.0}, {:.0}, {:.0})", q.x, q.y, q.z)).unwrap_or_default();
        line.push_str(&format!(" {:#x} aboard {aboard} chute {st:?} hp {} at {pos_s};", p.address(), p.health().unwrap_or(-1)));
    }
    if now.saturating_sub(d.jump_log_ms) >= 2_000 {
        d.jump_log_ms = now;
        if !d.jumpers.is_empty() {
            viper::log!("crime-syndicate: bail-out: jumpers{line}");
        }
        // Lucia follows the boss out on her own when she is in the boss's group (her parachute
        // came with the boss's): logged to tell the two apart.
        if let Some(l) = crate::secondary_player_ped_handle(g).and_then(|h| g.ped_from_handle(h)) {
            let aboard = l.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
            viper::log!("crime-syndicate: bail-out: Lucia {:#x} aboard {aboard} pack {} chute {:?}", l.address(), crate::chute::has_pack(&l), crate::chute::state(&l));
        }
    }
    if since < FOLLOW_OUT_MS && !packed.is_empty() {
        return true;
    }
    if need_deploy > 0 {
        return true;
    }
    viper::log!("crime-syndicate: bail-out: {} jumped after the boss, {} still aboard", d.jumpers.len(), riders_aboard(v));
    false
}

/// A ride's landing spot is picked from this far from the waypoint at most.
const HELI_GOAL_M: f32 = 150.0;
/// The spot is searched once the helicopter is this close to the waypoint (the ground and the
/// trees there are loaded by then), and checked again on the way down.
const HELI_GOAL_SEARCH_M: f32 = 380.0;
/// No safe spot found this close: the bail-out.
const HELI_BAIL_DECIDE_M: f32 = 160.0;
/// The bail-out climbs to this height over the ground (or as high as it gets in `HELI_CLIMB_MS`).
/// Kept under the game's ~200 m NPC physics-sleep radius so companions jumping right after the
/// boss stay simulated all the way down under canopy even if the boss free-falls straight to land.
const HELI_BAIL_UP_M: f32 = 175.0;
const HELI_BAIL_JUMP_UP_M: f32 = 140.0;
const HELI_CLIMB_MS: u64 = 35_000;
/// The parachute (inventory item "Parachute", found in the game's item table).
const PARACHUTE_ITEM: u32 = 0x0287_4CE7;

/// Whether a spot picked earlier is still clear (trees stream in late).
/// v0.3.18: checks rotor clearance at both `z + 2 m` and `z + 5 m` so low tree canopies / palm
/// fronds over a clearing are caught before the pilot sways above them.
fn landing_spot_still_clear(g: &Game<'_>, at: Vec3, own: &Vehicle<'_>) -> bool {
    let own_e = own.entity();
    let skip = Some(&own_e);
    let sky = matches!(g.raycast(Vec3::new(at.x, at.y, at.z + 1.0), Vec3::new(at.x, at.y, at.z + 60.0), Hits::EVERYTHING, skip), Ok(None));
    sky && [2.0f32, 5.0f32].iter().all(|&dz| {
        let rotor = Vec3::new(at.x, at.y, at.z + dz);
        (0..8).all(|i| {
            let a = i as f32 * core::f32::consts::TAU / 8.0;
            let (ex, ey) = ring_point(rotor, a, ROTOR_CLEAR_M);
            matches!(g.raycast(rotor, Vec3::new(ex, ey, rotor.z), Hits::EVERYTHING, skip), Ok(None))
        })
    })
}

/// v0.5.3: pure touchdown detector supporting BOTH dry ground (`Hits::MAP`) and open-water
/// floatation for the amphibious Sea Sparrow (`water_z`).
pub(crate) fn heli_touchdown_surface_ok(
    vp_z: f32,
    speed: f32,
    ground_z: Option<f32>,
    water_z: Option<f32>,
    is_sea_heli: bool,
) -> bool {
    if is_sea_heli {
        if let Some(wz) = water_z {
            if speed < 1.8 && (vp_z - wz).abs() <= 2.4 {
                return true;
            }
        }
    }
    speed < 1.0 && ground_z.is_some_and(|gz| vp_z - gz < 4.0)
}

/// Whether a helicopter is down: nearly still on dry ground (or floating calmly on open water for
/// the amphibious Sea Sparrow!).
fn heli_landed(g: &Game<'_>, v: &Vehicle<'_>, is_sea_heli: bool) -> bool {
    let Ok(p) = v.position() else { return false };
    let spd = v.speed().unwrap_or(9.0);
    let me = v.entity();
    let gz = match g.raycast(Vec3::new(p.x, p.y, p.z + 0.5), Vec3::new(p.x, p.y, p.z - 30.0), Hits::MAP, Some(&me)) {
        Ok(Some(hit)) => Some(hit.position.z),
        _ => None,
    };
    let wz = if is_sea_heli {
        g.water_height(Vec3::new(p.x, p.y, p.z + 1.0)).ok().flatten()
    } else {
        None
    };
    heli_touchdown_surface_ok(p.z, spd, gz, wz, is_sea_heli)
}

/// Where the pilot starts: on the ground at another safe spot 150-260 m out, so the helicopter
/// takes off and flies in (spawned in the air it dropped before the pilot had it: headless test
/// 2026-12-10). With no such spot it starts on its landing spot.
/// v0.3.12: the helicopter starts in the air, `HELI_START_M` out and `HELI_START_UP_M` over the
/// ground there (and over the landing spot), and flies in. Started on the ground near the boss it
/// sometimes came up inside the ground or a building and blew up (tester, 2026-12-12; seen here
/// as a pilot lost and the helicopter wrecked on the way in).
fn heli_start(_g: &Game<'_>, dest: Vec3, seed: u64) -> Vec3 {
    let angle = (mix64(seed) % 628) as f32 / 100.0;
    let (x, y) = ring_point(dest, angle, HELI_START_M);
    let ground = engine::terrain_height(x, y).unwrap_or(dest.z).max(dest.z).max(0.0);
    Vec3::new(x, y, ground + HELI_START_UP_M)
}

/// Paints `v` in the gang colour. Only once the vehicle has a drawable (its tint reads back):
/// the tint command on a vehicle that is not set up yet (just spawned, or out of render range)
/// crashed the game (2026-12-10). Returns whether it is done (or there is nothing to paint).
pub(crate) fn paint(st: &ModState, v: &Vehicle<'_>) -> bool {
    let Some((r, gg, b)) = gang_colour(st.colour) else { return true };
    if v.tint().is_err() {
        return false;
    }
    v.set_tint(r, gg, b).is_ok()
}

/// Garage > Vehicles: Upgraded. More engine power and run-flat tyres. No shop parts: fitting the
/// last item of every customisation slot (0.3.4 to 0.3.7) made the body vanish (one item, slot 103
/// on the Dominator GT, leaves only the brake calipers and the plate; seen in game on 2026-12-11)
/// and another took the plate off, so the parts are left as the vehicle came.
pub(crate) fn tune(v: &Vehicle<'_>, label: &str) {
    let _ = v.set_power_percent(TUNE_POWER_PCT);
    let _ = v.set_tyres_can_burst(false);
    viper::log!("crime-syndicate: {label} upgraded: power +{TUNE_POWER_PCT}%, run-flat tyres");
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
        VehicleClass::Seaplane => match water_near(g, me_pos, &[35.0, 50.0, 70.0, 90.0]) {
            Some(w) => w,
            None => {
                drop(st);
                return g.notify("No open water near you for the seaplane. Go to a shore or a dock and call it again.");
            }
        },
        VehicleClass::Heli => match landing_spot_for(g, me_pos, is_sea_heli_item(idx)) {
            Some(p) => p,
            None => {
                drop(st);
                viper::log!("crime-syndicate: no landing spot for the helicopter near ({:.0}, {:.0}, {:.1}), elevated {}", me_pos.x, me_pos.y, me_pos.z, is_elevated(me_pos));
                return g.notify(if is_sea_heli_item(idx) {
                    "No clear open water or flat landing spot near you for the Sea Sparrow. Move near open water, a beach, or an open lot."
                } else {
                    "No safe landing spot near you for the helicopter (it needs flat, open ground off the road with room for the rotor). Try a field, a car park corner or a beach."
                });
            }
        },
        VehicleClass::Plane => Vec3::new(AIRSTRIP.0, AIRSTRIP.1, AIRSTRIP.2),
    };
    let stage = if item.class == VehicleClass::Plane { DeliveryStage::AtAirstrip } else { DeliveryStage::Loading };
    let base_fee = effective_call_cost(idx, st.debug_free_calls);
    let call_fee = st.properties.discounted_cost(base_fee);
    if call_fee > 0 {
        if let Err(msg) = spend(g, &mut st, call_fee) {
            drop(st);
            return g.notify(&format!("Need {} to call {}: {msg}", fmt_money(call_fee as u64), item.label));
        }
        save_store(g, &st);
    }
    let fee_tag = if call_fee > 0 { format!(" ({})", fmt_money(call_fee as u64)) } else { String::new() };
    let mut d = Delivery::new(idx, model, stage, dest, now);
    let drv_name = named_driver_for_garage_idx(idx);
    let msg = match item.class {
        VehicleClass::Car => match drv_name {
            Some(n) => format!("{n} is bringing your {} ({}){}.", item.label.to_ascii_lowercase(), label, fee_tag),
            None => format!("A gang driver is bringing your {} ({}){}.", item.label.to_ascii_lowercase(), label, fee_tag),
        },
        VehicleClass::Boat => match drv_name {
            Some(n) => format!("{n} is bringing your speedboat ({}) to the water near you{}.", label, fee_tag),
            None => format!("Your speedboat ({}) is being brought to the water near you{}.", label, fee_tag),
        },
        VehicleClass::Heli => match drv_name {
            Some(n) => format!("{n} is flying your helicopter ({}) in to land near you (green blip){}.", label, fee_tag),
            None => format!("A gang pilot is flying your helicopter ({}) in to land near you (green blip){}.", label, fee_tag),
        },
        VehicleClass::Seaplane => match drv_name {
            Some(n) => format!("{n} is mooring your seaplane ({}) on the water near you{}.", label, fee_tag),
            None => format!("Your seaplane ({}) is being moored on the water near you{}.", label, fee_tag),
        },
        VehicleClass::Plane => {
            if let Ok(b) = g.add_blip(BlipType::LOCATION, dest) {
                let _ = g.set_blip_style(b, BlipType::GREEN, true);
                let _ = g.set_blip_name(b, "Gang plane");
                d.blip = Some(b);
            }
            let _ = g.set_waypoint(dest);
            let km = me_pos.distance(dest) / 1000.0;
            format!(
                "Your plane ({}) is at Wild Hog Airfield on Wild Hog Point, at the northeast end of the runway ({:.1} km, green blip, waypoint set){}. It is rolled out when you get there.",
                label, km, fee_tag
            )
        }
    };
    st.push_log(format!("[GARAGE] Called {}{}", item.label, fee_tag));
    st.last_called = Some(idx);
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
fn spawn_delivery(g: &Game<'_>, st: &mut ModState, d: &mut Delivery, at: Vec3, heading: f32, with_driver: bool) -> Result<()> {
    if !g.request_model(d.model)? {
        return Err(viper::Error::ModelStreaming);
    }
    // v0.5.8: Always spawn the dedicated recurring "Pequod"-style specialist for this vehicle class!
    let driver_model = with_driver.then(|| {
        let spec = specialist_for_garage_item(d.item);
        let primary = Model::from_hash(spec.model_hash);
        if g.request_model(primary).is_ok() {
            primary
        } else {
            let fb = Model::from_hash(spec.fallback_model_hash);
            if g.request_model(fb).is_ok() {
                fb
            } else {
                pick_gang_model(g, 0, d.item)
            }
        }
    });
    if let Some(m) = driver_model {
        if !g.request_model(m)? {
            return Err(viper::Error::ModelStreaming);
        }
    }
    // Nothing else touches the vehicle this tick: it finishes its setup first (`seat_driver`).
    let v = g.spawn_vehicle(d.model, at, heading)?;
    d.vehicle = v.handle().ok();
    register_owned_vehicle(st, d.vehicle);
    d.placed_at = Some(at);
    viper::log!("crime-syndicate: delivery {} spawned at ({:.0}, {:.0}, {:.1})", GARAGE[d.item].label, at.x, at.y, at.z);
    d.driver_model = driver_model;
    let _ = g.release_model(d.model);
    Ok(())
}

/// GTA VI 1.0.2.1 IDA-verified PedConfigFlags (`Comp64 + 0x10` bitset via `Ped::set_config_flag`):
/// - Flag 3   (`CantBeDraggedOut`): simultaneously kills on-foot carjacking AND the in-vehicle
///   Circle/B "shove pilot/driver off" prompt (`JackCheck_sub_14167D380`, `sub_144AC8870`)!
/// - Flag 80  (`PreventAutoShuffleToDriversSeat`): stops GTA VI auto-shuffling passenger -> driver.
/// - Flag 757 (`DisableSeatShuffle`): disables manual seat shuffle in occupied syndicate rides.
pub(crate) const PED_CFG_NO_JACK: u32 = 3;
pub(crate) const PED_CFG_PREVENT_AUTO_SHUFFLE: u32 = 80;
pub(crate) const PED_CFG_DISABLE_SEAT_SHUFFLE: u32 = 757;

/// Protects (`true`) or unprotects (`false`) a syndicate driver/pilot from being dragged or shoved
/// out of `Seat::Driver` by the player (works on open-cockpit Sea Sparrow & 2-seaters too!).
pub(crate) fn protect_driver_from_jack(drv: &Ped<'_>, protect: bool) {
    let _ = drv.set_config_flag(PED_CFG_NO_JACK, protect);
}

/// Locks (`true`) or unlocks (`false`) player passenger seat-shuffle flags (`80` & `757`) while
/// riding as a passenger in a piloted/chauffeured syndicate vehicle.
pub(crate) fn set_passenger_shuffle_lock(g: &Game<'_>, st: &mut ModState, lock: bool) {
    if !lock && !st.passenger_shuffle_locked {
        return;
    }
    if let Ok(me) = g.player() {
        let _ = me.set_config_flag(PED_CFG_PREVENT_AUTO_SHUFFLE, lock);
        let _ = me.set_config_flag(PED_CFG_DISABLE_SEAT_SHUFFLE, lock);
        if st.passenger_shuffle_locked != lock {
            st.passenger_shuffle_locked = lock;
            viper::log!("crime-syndicate: passenger seat-shuffle lock -> {lock} (flags 80 & 757)");
        }
    }
}

/// Makes `p` a calm gang member: the player's side, no fighting the boss, no reacting to what
/// goes on around them (a driver who sees the boss climb in no longer shouts "get out"), a careful
/// driver, and immune to carjacking/shoving (`PED_CFG_NO_JACK = 3`).
pub(crate) fn make_friendly(g: &Game<'_>, p: &Ped<'_>) {
    make_crew(g, p);
    natives::keep_calm(g, p);
    natives::good_driver(g, p);
    protect_driver_from_jack(p, true);
}

/// The end of the ride's next leg from `from`: the waypoint's road node when close or loaded, else
/// a loaded road node along the route that advances toward `target`.
/// v0.3.18: rotates the true unit vector `(ux, uy)` by `±0.35 / ±0.7 rad` (never mixing GTA compass
/// headings with trig `cos/sin`) so curved highways/bridges always find a forward road node.
fn taxi_leg(g: &Game<'_>, from: Vec3, target: Vec3) -> Vec3 {
    let to_wp = from.distance(target);
    if to_wp <= CAR_LEG_MAX_M {
        if let Some((n, _)) = natives::road_node_near(g, target) {
            return n;
        }
    }
    let inv = 1.0 / to_wp.max(1.0);
    let (ux, uy) = ((target.x - from.x) * inv, (target.y - from.y) * inv);
    let mut best: Option<(Vec3, f32)> = None;
    for &step in &[TAXI_LEG_M, 240.0, 480.0, 150.0, 650.0] {
        let d = step.min(to_wp);
        for &(ca, sa) in &[
            (1.0f32, 0.0f32),
            (0.939, 0.342),
            (0.939, -0.342),
            (0.766, 0.643),
            (0.766, -0.643),
        ] {
            let (rx, ry) = (ux * ca - uy * sa, ux * sa + uy * ca);
            let (lx, ly) = (from.x + rx * d, from.y + ry * d);
            let probe = Vec3::new(lx, ly, resolve_ground_z(g, lx, ly, from.z));
            if let Some((node, _)) = natives::road_node_near(g, probe) {
                let gain = to_wp - node.distance(target);
                if gain >= 25.0 && node.distance(from) >= 35.0 {
                    if best.is_none_or(|(_, bg)| gain > bg) {
                        best = Some((node, gain));
                    }
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    if let Some((node, _)) = best {
        return node;
    }
    let step = to_wp.min(300.0);
    let (lx, ly) = (from.x + ux * step, from.y + uy * step);
    Vec3::new(lx, ly, resolve_ground_z(g, lx, ly, from.z))
}

/// Whether `p` is open water: water there with no ground within `depth` m under the surface.
fn water_depth_ok(g: &Game<'_>, x: f32, y: f32, z: f32, depth: f32) -> Option<f32> {
    let h = g.water_height(Vec3::new(x, y, z + 2.0)).ok().flatten()?;
    let ground = engine::ground_z(Vec3::new(x, y, h + 30.0));
    ground.is_none_or(|gz| gz < h - depth).then_some(h)
}

fn is_open_water(g: &Game<'_>, x: f32, y: f32, z: f32) -> Option<f32> {
    water_depth_ok(g, x, y, z, 1.2)
}

/// v0.3.15: the next leg of a boat ride towards `goal`: straight there when water runs all the
/// way, else the open-water point 80-320 m from the boat, reachable over water in a straight run,
/// that ends closest to the goal (round a point or a jetty instead of into it). 0.3.14 went in a
/// straight line: into another boat and a concrete wall (deidara zika, 2026-12-12).
/// `avoid`: a heading (radians) the boat stood still on: the leg goes at least 40 degrees off it.
fn boat_leg(g: &Game<'_>, from: Vec3, goal: Vec3, boat: &Vehicle<'_>, avoid: Option<f32>) -> Option<Vec3> {
    if avoid.is_none() && boat_line_clear(g, from, goal, boat) {
        return Some(goal);
    }
    let off = |a: f32| {
        avoid.is_some_and(|h| {
            let mut d = (a - h).abs();
            while d > core::f32::consts::TAU {
                d -= core::f32::consts::TAU;
            }
            if d > core::f32::consts::PI {
                d = core::f32::consts::TAU - d;
            }
            d < 0.7
        })
    };
    let flat = |a: Vec3, b: Vec3| sqrt_f32((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y));
    let here = flat(from, goal);
    let mut best: Option<(Vec3, f32)> = None;
    for r in [80.0f32, 140.0, 220.0, 320.0] {
        for k in 0..24 {
            let angle = k as f32 * core::f32::consts::TAU / 24.0;
            let (x, y) = ring_point(from, angle, r);
            let rem = sqrt_f32((x - goal.x) * (x - goal.x) + (y - goal.y) * (y - goal.y));
            if off(heading_toward(from, Vec3::new(x, y, from.z))) || best.is_some_and(|(_, b)| rem >= b) || (avoid.is_none() && rem >= here - 15.0) {
                continue;
            }
            let Some(h) = is_open_water(g, x, y, from.z) else { continue };
            let at = Vec3::new(x, y, h);
            if boat_line_clear(g, from, at, boat) {
                best = Some((at, rem));
            }
        }
    }
    best.map(|(p, _)| p)
}

/// v0.3.15: water all the way and nothing in the way at deck height (piers, walls, moored boats:
/// the water check alone sent a ride straight at a pier, where it stood for 100 s, headless
/// 2026-12-12), in rays of at most 100 m, skipping the boat itself.
fn boat_line_clear(g: &Game<'_>, a: Vec3, b: Vec3, boat: &Vehicle<'_>) -> bool {
    if !water_line(g, a, b) {
        return false;
    }
    let me = boat.entity();
    let z = a.z.max(b.z) + 0.5;
    let d = sqrt_f32((b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y));
    let n = ((d / 100.0) as usize).max(1);
    (0..n).all(|i| {
        let k0 = i as f32 / n as f32;
        let k1 = (i + 1) as f32 / n as f32;
        let p0 = Vec3::new(a.x + (b.x - a.x) * k0, a.y + (b.y - a.y) * k0, z);
        let p1 = Vec3::new(a.x + (b.x - a.x) * k1, a.y + (b.y - a.y) * k1, z);
        matches!(g.raycast(p0, p1, Hits::EVERYTHING, Some(&me)), Ok(None))
    })
}

/// Whether a boat can go straight from `a` to `b` on water: every 6 m along the line is water.
fn water_line(g: &Game<'_>, a: Vec3, b: Vec3) -> bool {
    let d = a.distance(b);
    let n = ((d / 6.0) as usize).max(1);
    (0..=n).all(|i| {
        let k = i as f32 / n as f32;
        // A boat's draft: half a metre of water is enough to pass.
        water_depth_ok(g, a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k, a.z, 0.5).is_some()
    })
}

/// Where the boat starts: open water 35-80 m from `dest` with a straight run over water to it
/// (halved in v0.5.1 from 120 m so boats reach the boss promptly).
fn boat_start(g: &Game<'_>, dest: Vec3) -> Option<Vec3> {
    let mut open = 0;
    for r in [60.0f32, 50.0, 70.0, 45.0, 80.0, 35.0] {
        for k in 0..16 {
            let angle = k as f32 * core::f32::consts::TAU / 16.0;
            let (x, y) = ring_point(dest, angle, r);
            let Some(h) = is_open_water(g, x, y, dest.z) else { continue };
            open += 1;
            let at = Vec3::new(x, y, h + 0.4);
            if water_line(g, at, dest) {
                viper::log!("crime-syndicate: boat starts {:.0} m out at ({:.0}, {:.0}), water all the way", r, at.x, at.y);
                return Some(at);
            }
        }
    }
    viper::log!("crime-syndicate: no water run to the boss's shore ({open} open-water points around): the boat is brought straight there");
    None
}

/// Test hook (quicktest `drv`): the ride gives no orders of its own while set.
pub(crate) static TAXI_TEST_HOLD: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Quicktest `drv x y [flags] [speed]`: the driver of the gang car the boss sits in drives there
/// along the roads (the ride's own orders paused); `drv off` resumes them.
pub(crate) fn test_drive(g: &Game<'_>, st: &ModState, x: f32, y: f32, flags: u32, speed: f32) {
    TAXI_TEST_HOLD.store(true, core::sync::atomic::Ordering::Relaxed);
    let Ok(me) = g.player() else { return };
    let Some(car) = me.vehicle().ok().flatten() else { return };
    for d in &st.deliveries {
        let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else { continue };
        if v.address() != car.address() {
            continue;
        }
        let Some(drv) = d.driver.and_then(|h| g.ped_from_handle(h)) else { continue };
        let vp = v.position().unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        let mut at = Vec3::new(x, y, resolve_ground_z(g, x, y, vp.z));
        let node = natives::road_node_near(g, at);
        viper::log!("crime-syndicate: test drive: road node near target: {node:?}");
        if let Some((n, _)) = node {
            at = n;
        }
        let r = natives::drive_on_roads_flags(g, &drv, &v, at, speed, 8.0, flags);
        viper::log!("crime-syndicate: test drive from ({:.0}, {:.0}) to ({:.0}, {:.0}, {:.1}) {:.0} m flags {flags:#x} speed {speed}: {r:?}", vp.x, vp.y, at.x, at.y, at.z, vp.distance(at));
    }
}

/// Orders the gang driver to `at`: a car along the roads (as the GPS goes), a boat over the
/// water, a helicopter via phased approach/landing. Falls back to the plain drive order when the
/// game lacks the command.
fn order_drive(
    g: &Game<'_>,
    drv: &Ped<'_>,
    v: &Vehicle<'_>,
    class: VehicleClass,
    garage_idx: usize,
    wanted: u32,
    at: Vec3,
    stop: f32,
    watch: &mut HeliLandWatch,
    now: u64,
) {
    release_vehicle_full_stop(g, v);
    let done = match class {
        VehicleClass::Boat => natives::boat_to(g, drv, v, at, if wanted > 0 { 26.0 } else { 18.0 }, stop),
        VehicleClass::Heli => heli_approach_step(g, drv, v, at, watch, now),
        _ => {
            let prof = driver_profile_for(garage_idx, wanted);
            natives::configure_driver(g, drv, 1.0, prof.aggressiveness, prof.racing_mod);
            natives::drive_on_roads_flags(g, drv, v, at, prof.speed_mps, stop, prof.flags)
        }
    };
    if done.is_none() {
        let prof = driver_profile_for(garage_idx, wanted);
        let _ = drv.drive_to(v, at, prof.speed_mps, DrivingStyle(prof.flags), stop);
    }
}

/// v0.5.0: guards against GTA VI's bogus 1–2 star aircraft/vehicle theft wanted level when the
/// player climbs into their OWN syndicate plane, P-996 LAZER, helicopter, yacht, or garage car.
/// Only clears 1–2 star theft spikes within 10 s of boarding when `wanted == 0` beforehand, and
/// immediately stands down on real 3+ star shootouts or after the grace window ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OwnedVehicleTheftGuard {
    tracked_veh: Option<usize>,
    pre_board_wanted: u32,
    grace_until_ms: u64,
}

const OWNED_THEFT_GRACE_MS: u64 = 10_000;

impl OwnedVehicleTheftGuard {
    /// Returns `(just_boarded, should_clear_bogus_theft_wanted)`.
    pub(crate) fn step(&mut self, owned_veh_addr: Option<usize>, wanted: u32, now: u64) -> (bool, bool) {
        let Some(addr) = owned_veh_addr else {
            self.tracked_veh = None;
            self.pre_board_wanted = wanted;
            self.grace_until_ms = 0;
            return (false, false);
        };
        let mut just_boarded = false;
        if self.tracked_veh != Some(addr) {
            self.tracked_veh = Some(addr);
            just_boarded = true;
            if self.pre_board_wanted == 0 {
                self.grace_until_ms = now.saturating_add(OWNED_THEFT_GRACE_MS);
            } else {
                self.grace_until_ms = 0;
            }
        }
        if wanted >= 3 {
            self.grace_until_ms = 0;
            return (just_boarded, false);
        }
        let clear = self.grace_until_ms != 0 && now <= self.grace_until_ms && wanted > 0 && wanted <= 2;
        (just_boarded, clear)
    }
}

/// Maximum number of persistent spawned Syndicate vehicle handles kept in `ModState::owned_vehicles`.
pub(crate) const MAX_OWNED_VEHICLES: usize = 24;

/// Records `handle` in the persistent bounded owned-vehicle list (deduped, MRU-refreshed, capped at
/// `MAX_OWNED_VEHICLES`). Never removed when `tick_deliveries` hands control over to the boss!
pub(crate) fn record_owned_vehicle_handle(list: &mut Vec<ScriptHandle>, handle: ScriptHandle) {
    if handle == ScriptHandle::NONE {
        return;
    }
    if let Some(pos) = list.iter().position(|&h| h == handle) {
        list.remove(pos);
    }
    list.push(handle);
    while list.len() > MAX_OWNED_VEHICLES {
        list.remove(0);
    }
}

/// Prunes only handles whose underlying world vehicle no longer exists.
pub(crate) fn prune_owned_vehicle_handles<F>(list: &mut Vec<ScriptHandle>, mut exists: F)
where
    F: FnMut(ScriptHandle) -> bool,
{
    list.retain(|&h| h != ScriptHandle::NONE && exists(h));
}

/// Registers any spawned Syndicate vehicle handle (delivery, plane, Lazer, yacht/heli/boat/shuttle,
/// or Manager SUV) in `st.owned_vehicles` so ownership survives delivery handover.
pub(crate) fn register_owned_vehicle(st: &mut ModState, handle: Option<ScriptHandle>) {
    if let Some(h) = handle {
        record_owned_vehicle_handle(&mut st.owned_vehicles, h);
    }
}

/// Returns `true` if `veh_addr` belongs to any tracked owned syndicate vehicle (persistent
/// `owned_vehicles` list, active garage deliveries, owned `P-996 LAZER`, owned Luxury Yacht /
/// moored Sea Sparrow / boats / shuttle, or Manager SUV).
pub(crate) fn is_owned_syndicate_vehicle(g: &Game<'_>, st: &ModState, veh_addr: usize) -> bool {
    let matches_handle = |h: Option<ScriptHandle>| {
        h.and_then(|x| g.vehicle_from_handle(x))
            .is_some_and(|v| v.address() == veh_addr)
    };
    st.owned_vehicles.iter().any(|&h| matches_handle(Some(h)))
        || st.deliveries.iter().any(|d| matches_handle(d.vehicle))
        || matches_handle(st.lazer_world.vehicle)
        || matches_handle(st.yacht_world.yacht)
        || matches_handle(st.yacht_world.sea_heli)
        || matches_handle(st.yacht_world.moored_boat)
        || matches_handle(st.yacht_world.moored_jetski)
        || matches_handle(st.yacht_world.shuttle.as_ref().and_then(|s| s.boat))
        || matches_handle(st.meeting.as_ref().and_then(|m| m.vehicle))
}

/// v0.5.0 / v0.5.9 / v0.6.1: 10 Hz guard called from the fast loop — re-secures any owned
/// syndicate vehicle on boarding, keeps anti-theft police trackers (`Comp30 + 0xE0` bit 2 &
/// `CLEAR_IMMOBILISER_B`) stripped & player-owned/trunk flags active continuously while driving/
/// flying (including handed-over Planes, Seaplanes, Helis, Boats, and Race Cars!), and clears
/// GTA VI's bogus 1–2 star aircraft/vehicle theft wanted spike within 10 s.
pub(crate) fn tick_owned_vehicle_theft_guard(g: &Game<'_>, st: &mut ModState) {
    let Ok(me) = g.player() else { return };
    let wanted = me.wanted_level().unwrap_or(0);
    let now = g.now_ms();
    let cur_veh = me.vehicle().ok().flatten();
    let owned_veh = cur_veh.filter(|v| is_owned_syndicate_vehicle(g, st, v.address()));
    let owned_addr = owned_veh.as_ref().map(|v| v.address());
    let (just_boarded, clear_wanted) = st.theft_guard.step(owned_addr, wanted, now);
    if just_boarded {
        if let Some(ref v) = owned_veh {
            secure_vehicle(g, v, "owned-board");
        }
    } else if let Some(ref v) = owned_veh {
        // v1.0.0-beta.7: Only refresh stolen/tracker flag while actively wanted (at 5s intervals)
        // instead of hammering SET_VEHICLE_ALARM / STOP_BRINGING_VEHICLE_TO_HALT every 1s during
        // normal driving so vehicle subsystems (headlights, brakes, horn) are never disturbed!
        if wanted > 0 && now.saturating_sub(st.last_tracker_strip_ms) >= 5_000 {
            st.last_tracker_strip_ms = now;
            apply_owned_tracker_strip_quiet(g, v);
        }
    } else if now.saturating_sub(st.last_tracker_strip_ms) >= 2_000 {
        // v0.5.9 / v0.6.1: prune deleted handles and refresh ALL nearby owned syndicate vehicles
        // (including handed-over cars/planes!) so their trunks & anti-theft strip stay intact.
        st.last_tracker_strip_ms = now;
        prune_owned_vehicle_handles(&mut st.owned_vehicles, |h| g.vehicle_from_handle(h).is_some());
        if let Ok(mp) = me.position() {
            let locked = st.locked_ride;
            let mut seen: Vec<ScriptHandle> = Vec::new();
            for &vh in &st.owned_vehicles {
                if locked != Some(vh) && !seen.contains(&vh) {
                    seen.push(vh);
                }
            }
            for d in &st.deliveries {
                if let Some(vh) = d.vehicle {
                    if locked != Some(vh) && !seen.contains(&vh) {
                        seen.push(vh);
                    }
                }
            }
            for vh in seen {
                if let Some(v) = g.vehicle_from_handle(vh) {
                    if v.position().is_ok_and(|vp| vp.distance(mp) <= 18.0) {
                        apply_owned_tracker_strip_quiet(g, &v);
                        if Some(vh) == st.lazer_world.vehicle
                            || st.skyfall_kidnap.as_ref().and_then(|sk| sk.jet) == Some(vh)
                        {
                            allow_native_aircraft_entry(g, &v);
                        }
                    }
                }
            }
        }
    }
    if clear_wanted {
        if me.clear_wanted_level().is_ok() {
            viper::log!(
                "crime-syndicate: cleared bogus {wanted}-star theft wanted level on owned syndicate vehicle"
            );
        }
    }
}

/// v0.5.0 / v0.5.6: zero-orbit critically-damped landing velocity target (pure, unit-tested).
/// Engages as soon as the helicopter enters `flat <= 58 m`: kills holding-orbit tangential
/// velocity by steering straight radially toward `spot` with distance-proportional braking, then
/// centers dead over `spot` (`flat <= 14 m`) and descends briskly straight down with zero sway!
pub(crate) fn heli_damped_landing_velocity(vp: Vec3, spot: Vec3, cur_vel: Vec3, roof: bool) -> Option<Vec3> {
    let dx = spot.x - vp.x;
    let dy = spot.y - vp.y;
    let flat = sqrt_f32(dx * dx + dy * dy);
    let over = vp.z - spot.z;
    if flat > 58.0 || over <= 0.65 || over > 85.0 {
        return None;
    }
    let (vx_des, vy_des, vz_des, alpha_xy, alpha_z) = if flat > 14.0 {
        // Outer direct-capture zone (14..=58 m): kill tangential orbit velocity immediately and
        // fly straight radially toward `spot` while smoothly descending toward ~10 m AGL.
        let inv = 1.0 / flat.max(0.001);
        let speed_des = (flat * 0.42).clamp(2.5, if roof { 8.0 } else { 14.0 });
        let vx = dx * inv * speed_des;
        let vy = dy * inv * speed_des;
        let vz = if over > 22.0 {
            -3.6
        } else if over > 11.0 {
            -2.2
        } else {
            0.0
        };
        (vx, vy, vz, 0.45, 0.35)
    } else {
        // Inner vertical touchdown column (<= 14 m): dead-center lock + crisp straight descent!
        let gain = if roof { 0.42 } else { 0.56 };
        let max_lat = if roof { 3.5 } else { 6.0 };
        let vx = (dx * gain).clamp(-max_lat, max_lat);
        let vy = (dy * gain).clamp(-max_lat, max_lat);
        let vz = if over > 12.0 {
            if roof { -3.8 } else { -5.2 }
        } else if over > 5.0 {
            if roof { -2.5 } else { -3.4 }
        } else if over > 2.2 {
            -2.0
        } else {
            -1.2
        };
        (vx, vy, vz, 0.48, 0.40)
    };
    Some(Vec3::new(
        cur_vel.x + (vx_des - cur_vel.x) * alpha_xy,
        cur_vel.y + (vy_des - cur_vel.y) * alpha_xy,
        cur_vel.z + (vz_des - cur_vel.z) * alpha_z,
    ))
}

/// v0.5.1 / v0.6.2: vertical helicopter takeoff climb target (pure, unit-tested).
/// Only enters vertical climb when lifting off from ground/pad (`vp.z - ground_z < 10.0 m`) or
/// continuing an already-active climb (`active_climb_z.is_some()`), so mid-flight waypoint changes
/// at `>= 10 m AGL` bank straight onto the new course without stalling in a vertical climb!
pub(crate) fn heli_takeoff_climb_target(vp: Vec3, ground_z: f32, active_climb_z: Option<f32>) -> Option<f32> {
    const TAKEOFF_CLEAR_AGL: f32 = 45.0;
    const TAKEOFF_TRIGGER_AGL: f32 = 10.0;
    match active_climb_z {
        Some(cz) => {
            if vp.z >= cz - 4.0 {
                None
            } else {
                Some(cz)
            }
        }
        None => {
            if vp.z - ground_z < TAKEOFF_TRIGGER_AGL {
                Some(ground_z + TAKEOFF_CLEAR_AGL)
            } else {
                None
            }
        }
    }
}

/// v0.6.2: pure predicate deciding whether a moved map waypoint should immediately retarget an
/// active taxi/heli ride (allowed in `Bail::None | Bail::Climbing | Bail::Jump`, never after the
/// boss has already bailed out in `Follow | Regroup`).
pub(crate) fn should_retarget_waypoint(wp: (f32, f32), cur: (f32, f32), bail: Bail) -> bool {
    matches!(bail, Bail::None | Bail::Climbing | Bail::Jump)
        && (wp.0 - cur.0).abs() + (wp.1 - cur.1).abs() > 20.0
}

/// v0.5.1 / v0.5.6: vertical-aware live player tracking & immediate stop threshold.
/// Requires BOTH horizontal distance `<= 18 m` AND `|dz| <= 4.0 m` so overpasses/bridges never
/// falsely stop the driver above or below you!
pub(crate) const PICKUP_STOP_M: f32 = 18.0;
pub(crate) const PICKUP_STOP_MAX_DZ: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LivePickupAction {
    /// Vehicle is within `18 m` horizontally AND `<= 4 m` vertically of the player's LIVE pos!
    StopHere,
    /// Player moved > 5 m horizontally (or > 3 m vertically) from current drive target: retarget!
    Retarget,
    /// Keep driving on the current leg.
    KeepGoing,
}

pub(crate) fn live_pickup_decision(veh_pos: Vec3, dest: Vec3, player_pos: Vec3) -> LivePickupAction {
    let flat_to_player = dist2d(veh_pos.x, veh_pos.y, player_pos.x, player_pos.y);
    let dz_to_player = (veh_pos.z - player_pos.z).abs();
    if flat_to_player <= PICKUP_STOP_M && dz_to_player <= PICKUP_STOP_MAX_DZ {
        LivePickupAction::StopHere
    } else if dist2d(player_pos.x, player_pos.y, dest.x, dest.y) > 5.0 || (player_pos.z - dest.z).abs() > 3.0 {
        LivePickupAction::Retarget
    } else {
        LivePickupAction::KeepGoing
    }
}

/// v0.5.2: smooth 10 Hz active braking curve for arriving/waiting pickup cars & Manager SUV.
/// Damps horizontal velocity smoothly to 0 in ~0.5–0.6 s so the vehicle comes to a clean, firm
/// halt beside the player instead of coasting straight past.
pub(crate) fn damp_braking_velocity(vel: Vec3) -> Option<Vec3> {
    let horiz_sq = vel.x * vel.x + vel.y * vel.y;
    if horiz_sq > 0.55 * 0.55 {
        Some(Vec3::new(vel.x * 0.45, vel.y * 0.45, vel.z.min(0.0)))
    } else if horiz_sq > 0.15 * 0.15 {
        Some(Vec3::new(0.0, 0.0, vel.z.min(0.0)))
    } else {
        None
    }
}

/// v0.5.2 / v0.5.6: 10 Hz deterministic pickup braking & arrival catcher!
/// The VERY INSTANT (within 100 ms) an approaching syndicate car or Manager SUV enters
/// `flat <= 18 m && |dz| <= 4.0 m` of the player's LIVE position, immediately clears its drive
/// task, transitions to `Waiting` / `WaitingForBoss` (so 1 Hz never re-orders driving!), smoothly
/// brakes speed to 0, and delivers `"Pulled up for you, boss."` right beside you!
/// v1.0.0-beta.11: Releases `FREEZE_ENTITY_POSITION` on `v` before driving off or handing over wheel.
pub(crate) fn release_vehicle_full_stop(g: &Game<'_>, v: &Vehicle<'_>) {
    if let Ok(vh) = v.handle() {
        let _ = natives::freeze_entity(g, vh, false);
    }
}

/// v1.0.0-beta.11: Pure threshold helper — should a waiting car/SUV engage hard entity position
/// lock (`FREEZE_ENTITY_POSITION(true)`) once braked below `0.35 m/s`?
pub(crate) fn should_freeze_stopped_vehicle(is_car: bool, speed_mps: f32) -> bool {
    is_car && speed_mps < 0.35
}

/// v1.0.0-beta.9 / v1.0.0-beta.11: Rock-solid RAGE full-stop hold for any waiting pickup car/SUV
/// (`speed == 0.0, accel == 0.0`, zero creeping on any slope!):
/// - While rolling (`>= 0.35 m/s`): clears drive task, holds brake/handbrake action 27, damps velocity.
/// - Once stopped (`< 0.35 m/s`): locks `FREEZE_ENTITY_POSITION(veh, true)` + `velocity = ZERO`
///   (doors still open & `TASK_ENTER_VEHICLE` animation plays cleanly!), released automatically by
///   `release_vehicle_full_stop` the instant the player boards or the driver starts moving!
pub(crate) fn hold_vehicle_full_stop(
    g: &Game<'_>,
    v: &Vehicle<'_>,
    drv_h: Option<ScriptHandle>,
    is_car: bool,
    clear_task: bool,
) {
    if let Some(drv) = drv_h.and_then(|h| g.ped_from_handle(h)) {
        if clear_task {
            let _ = natives::clear_tasks_in_seat(g, &drv);
        }
        if is_car {
            let _ = natives::vehicle_temp_action(g, &drv, v, 27, 2_500);
        }
    }
    let spd = v.speed().unwrap_or(0.0);
    if should_freeze_stopped_vehicle(is_car, spd) {
        let _ = v.set_velocity(Vec3::ZERO);
        if let Ok(vh) = v.handle() {
            let _ = natives::freeze_entity(g, vh, true);
        }
        return;
    }
    if let Ok(vel) = v.velocity() {
        if let Some(next) = damp_braking_velocity(vel) {
            let _ = v.set_velocity(next);
        } else if vel.x * vel.x + vel.y * vel.y > 0.0001 {
            let _ = v.set_velocity(Vec3::new(0.0, 0.0, vel.z.min(0.0)));
        }
    } else if is_car {
        let _ = v.set_velocity(Vec3::ZERO);
    }
}

/// v1.0.0-beta.9: Pure state helper deciding whether a waiting vehicle should hold a rock-solid
/// full stop (`speed == 0, accel == 0`). True whenever waiting for the player (not yet boarded) or
/// explicitly in `full_stop_hold`.
pub(crate) fn should_hold_waiting_full_stop(is_waiting: bool, player_in_this_veh: bool, full_stop_hold: bool) -> bool {
    (is_waiting && !player_in_this_veh) || full_stop_hold
}

/// v1.0.0-beta.9: Seamlessly adopts an existing Syndicate SUV + driver (such as Prison Break's
/// post-op waiting SUV at Wild Hog Airstrip) into `st.deliveries` Chauffeur/Ride mode so the
/// driver immediately takes the player to their map waypoint without calling another vehicle!
pub(crate) fn adopt_suv_as_chauffeur_ride(
    st: &mut ModState,
    veh: ScriptHandle,
    driver: ScriptHandle,
    model: Model,
    pos: Vec3,
    now: u64,
) {
    let suv_idx = crate::heist::LUXURY_SUV_GARAGE_IDX.min(GARAGE.len().saturating_sub(1));
    st.deliveries.push(Delivery {
        item: suv_idx,
        model,
        stage: DeliveryStage::Waiting,
        vehicle: Some(veh),
        driver: Some(driver),
        blip: None,
        dest: pos,
        started_ms: now,
        stage_ms: now,
        last_order_ms: 0,
        stuck_told: false,
        driver_model: Some(Model::from_hash(SPECIALIST_CHAUFFEUR.model_hash)),
        painted: true,
        start_pos: Some(pos),
        taxi_to: None,
        skip_to: None,
        placed_at: None,
        placed_checked: true,
        last_leg: None,
        faded: false,
        jump_at_ms: 0,
        still_at: None,
        greeted: true,
        gone_since_ms: 0,
        hinted: true,
        ride_ms: Some(now),
        done_wp: None,
        trouble_since_ms: 0,
        trouble_last_ms: 0,
        trouble_warned: false,
        stand_orders: 0,
        goal: None,
        goal_for: None,
        goal_checked_ms: 0,
        bail: Bail::None,
        bail_ms: 0,
        drop_off: false,
        jumpers: Vec::new(),
        opened: Vec::new(),
        jump_log_ms: 0,
        land_watch: HeliLandWatch::default(),
        partner_wait_ms: 0,
        detour_queue: Vec::new(),
        takeoff_climb_z: None,
        takeoff_climb_ms: 0,
        wrong_way: WrongWayWatch::default(),
        boss_took_wheel: false,
        was_wanted_chase: false,
        full_stop_hold: false,
        switch_car_handoff: false,
    });
}

pub(crate) fn tick_pickup_braking(g: &Game<'_>, st: &mut ModState) {
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let boss_veh_addr = me.vehicle().ok().flatten().map(|v| v.address());
    let boss_in_car = boss_veh_addr.is_some();
    let now = g.now_ms();
    let speech_on = st.speech;
    let mut talk = core::mem::take(&mut st.talk);

    for d in &mut st.deliveries {
        let class = GARAGE[d.item].class;
        if !matches!(class, VehicleClass::Car | VehicleClass::Boat) {
            continue;
        }
        let is_car = class == VehicleClass::Car;
        let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else { continue };
        let player_in_this = boss_veh_addr == Some(v.address());
        match d.stage {
            DeliveryStage::Driving if is_car && !boss_in_car => {
                if v.position().is_ok_and(|vp| {
                    live_pickup_decision(vp, d.dest, me_pos) == LivePickupAction::StopHere
                }) {
                    hold_vehicle_full_stop(g, &v, d.driver, true, true);
                    secure_vehicle(g, &v, "arrived");
                    d.stage = DeliveryStage::Waiting;
                    d.stage_ms = now;
                    d.land_watch.reset();
                    crate::talk::say_pulled_up(g, &mut talk, speech_on, d.driver, d.started_ms);
                    viper::log!(
                        "crime-syndicate: delivery {} stopped immediately at <= {:.0} m (10 Hz) -> Waiting",
                        GARAGE[d.item].label,
                        PICKUP_STOP_M
                    );
                }
            }
            DeliveryStage::Waiting => {
                let boarding_this = st.pending_board.is_some_and(|(h, _, _)| d.vehicle == Some(h));
                if !boarding_this && should_hold_waiting_full_stop(true, player_in_this, d.full_stop_hold) {
                    let spd = v.speed().unwrap_or(0.0);
                    hold_vehicle_full_stop(g, &v, d.driver, is_car, spd > 0.6 || d.full_stop_hold);
                }
            }
            _ => {}
        }
    }

    if let Some(ref mut m) = st.meeting {
        if let Some(v) = m.vehicle.and_then(|h| g.vehicle_from_handle(h)) {
            let player_in_this = boss_veh_addr == Some(v.address());
            match m.stage {
                crate::heist::MeetingStage::Approaching if !boss_in_car => {
                    if v.position().is_ok_and(|vp| {
                        live_pickup_decision(vp, m.dest, me_pos) == LivePickupAction::StopHere
                    }) {
                        hold_vehicle_full_stop(g, &v, m.driver, true, true);
                        m.stage = crate::heist::MeetingStage::WaitingForBoss;
                        m.stage_ms = now;
                        crate::talk::say_pulled_up(g, &mut talk, speech_on, m.driver, m.started_ms);
                        let _ = crate::cs_notify(g, "Your managers pulled up in the Luxury SUV. Climb in the back for the briefing.");
                        viper::log!(
                            "crime-syndicate: manager SUV stopped immediately at <= {:.0} m (10 Hz) -> WaitingForBoss",
                            PICKUP_STOP_M
                        );
                    }
                }
                crate::heist::MeetingStage::WaitingForBoss => {
                    let boarding_this = st.pending_board.is_some_and(|(h, _, _)| m.vehicle == Some(h));
                    if !boarding_this && should_hold_waiting_full_stop(true, player_in_this, false) {
                        let spd = v.speed().unwrap_or(0.0);
                        hold_vehicle_full_stop(g, &v, m.driver, true, spd > 0.6);
                    }
                }
                _ => {}
            }
        }
    }

    // v1.0.0-beta.9 / v1.0.0-beta.27: Hold Prison Break SUV rock-solid at 0 m/s while waiting for
    // Boss to board — EXCEPT while `st.pending_board` is actively playing Jason's walk-to-door &
    // open-door animation (re-freezing mid-walk aborted `TASK_ENTER_VEHICLE`!).
    if let Some(ref sc) = st.prison_break_scene {
        if sc.suv_waiting_for_boss {
            if let Some(sv) = sc.suv.and_then(|h| g.vehicle_from_handle(h)) {
                let player_in_this = boss_veh_addr == Some(sv.address());
                let boarding_this = st.pending_board.is_some_and(|(h, _, _)| Some(h) == sc.suv);
                if !player_in_this && !boarding_this {
                    let spd = sv.speed().unwrap_or(0.0);
                    hold_vehicle_full_stop(g, &sv, sc.suv_driver, true, spd > 0.6);
                }
            }
        }
    }
    st.talk = talk;
}

/// v0.5.1: unified boss passenger seat selector across ALL syndicate vehicles (2-seat cars,
/// 4-seat cars/SUVs, Sea Sparrow, SuperVolito, boats, planes, Manager Luxury SUV).
/// Always returns a passenger seat (starting with `Seat::Passenger(0)` on 2-seaters or
/// backseat `1`/`2` on 4-seaters) — NEVER `Seat::Driver` and NEVER exterior running boards!
pub(crate) fn pick_boss_passenger_seat<F>(
    rideable_passenger_seats: u32,
    is_meeting: bool,
    is_sea_heli: bool,
    mut is_free: F,
) -> Option<Seat>
where
    F: FnMut(Seat) -> bool,
{
    if rideable_passenger_seats == 0 {
        return None;
    }
    if is_sea_heli {
        return is_free(Seat::Passenger(0)).then_some(Seat::Passenger(0));
    }
    if is_meeting {
        return [2u8, 1, 0]
            .into_iter()
            .filter(|&i| (i as u32) < rideable_passenger_seats.min(3))
            .map(Seat::Passenger)
            .find(|s| is_free(*s));
    }
    // v1.0.0-beta.27: Always prefer BACKSEAT (`Seat::Passenger(2)` rear-right curbside first,
    // then `Seat::Passenger(1)` rear-left) on 4-door SUVs/sedans — ONLY fall back to front-right
    // `Seat::Passenger(0)` on 2-door coupes!
    let order: &[u8] = if rideable_passenger_seats == 1 {
        &[0]
    } else {
        &[2, 1, 0, 3, 4, 5]
    };
    order
        .iter()
        .copied()
        .filter(|&i| (i as u32) < rideable_passenger_seats)
        .map(Seat::Passenger)
        .find(|s| is_free(*s))
}

/// v0.5.0 / v0.5.1: 10 Hz landing stabilizer & parked-heli ground hold called from the fast loop.
/// Actively damps lateral pendulum sway during `Descend`/`Touchdown` AND holds landed helicopters
/// stationary on their skids in `Waiting` so they never creep/fly forward into trees!
pub(crate) fn tick_heli_landing_stabilizer(g: &Game<'_>, st: &ModState) {
    for d in &st.deliveries {
        if GARAGE[d.item].class != VehicleClass::Heli || d.bail != Bail::None || !d.detour_queue.is_empty() {
            continue;
        }
        let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else { continue };
        let sea_heli = is_sea_heli_item(d.item);
        // Parked & waiting on the ground/water: keep zero velocity so pilot never slides into trees!
        if d.stage == DeliveryStage::Waiting {
            if heli_landed(g, &v, sea_heli) && v.speed().unwrap_or(0.0) > 0.25 {
                let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
            }
            continue;
        }
        let spot = match d.stage {
            DeliveryStage::Driving => d.dest,
            DeliveryStage::Taxi => match d.goal {
                Some(goal) => goal,
                None => continue,
            },
            _ => continue,
        };
        if heli_landed(g, &v, sea_heli) {
            continue;
        }
        let (Ok(vp), Ok(vel)) = (v.position(), v.velocity()) else { continue };
        let flat = sqrt_f32((vp.x - spot.x) * (vp.x - spot.x) + (vp.y - spot.y) * (vp.y - spot.y));
        let over = vp.z - spot.z;
        // v0.5.6: capture immediately at <= 58 m (even during Approach!) to kill holding orbits
        // before GTA VI's pilot can start circling!
        if flat > 58.0 {
            continue;
        }
        // v0.5.3: gentle final settle once within 1.5 m AGL/water over the spot — zero velocity
        // smoothly so touchdown finishes naturally WITHOUT ever teleporting to the ground!
        if flat <= 8.0 && over <= 1.5 {
            let _ = v.set_velocity(Vec3::new(vel.x * 0.3, vel.y * 0.3, (vel.z * 0.3).min(0.0)));
            continue;
        }
        let roof = !sea_heli && is_elevated(spot);
        if let Some(new_vel) = heli_damped_landing_velocity(vp, spot, vel, roof) {
            let _ = v.set_velocity(new_vel);
        }
    }

    // v0.9.1: Prison Break extraction chopper uses pure native GTA VI helicopter landing AI
    // (`TASK_HELI_MISSION` / `heli_to_heading`) without 10 Hz velocity/heading snapping so it
    // steers cleanly around obstacles and touches down naturally without micro-teleporting!
}

/// v0.3.18 / v0.5.0: phased helicopter approach & landing (`Approach -> Descend -> Touchdown`).
///
/// `Approach` glides smoothly down toward `spot.z + 24 m`, `Descend` drops cleanly with
/// `min_height = 0`, `Touchdown` engages `heli_to` once while `tick_heli_landing_stabilizer`
/// damps lateral sway at 10 Hz for a crisp, fast touchdown.
fn heli_approach_step(
    g: &Game<'_>,
    drv: &Ped<'_>,
    v: &Vehicle<'_>,
    spot: Vec3,
    watch: &mut HeliLandWatch,
    now: u64,
) -> Option<()> {
    let Ok(vp) = v.position() else {
        watch.phase = HeliLandPhase::Touchdown;
        watch.touchdown_order_ms = now;
        return natives::heli_to(g, drv, v, spot, 4.0);
    };
    let flat = sqrt_f32((vp.x - spot.x) * (vp.x - spot.x) + (vp.y - spot.y) * (vp.y - spot.y));
    let over = vp.z - spot.z;
    let roof = is_elevated(spot);

    if watch.phase == HeliLandPhase::Touchdown {
        if flat > HELI_OVER_SPOT_M + 15.0 {
            watch.phase = HeliLandPhase::Approach;
        } else {
            if now.saturating_sub(watch.touchdown_order_ms) < HELI_TOUCHDOWN_RETRY_MS {
                return Some(());
            }
            watch.touchdown_order_ms = now;
            let spd = if roof { 1.5 } else { 4.5 };
            viper::log!(
                "crime-syndicate: heli touchdown re-order (flat {flat:.1} m, over {over:.1} m, roof {roof})"
            );
            return natives::heli_to(g, drv, v, spot, spd);
        }
    }

    if flat <= HELI_OVER_SPOT_M {
        let ready = if roof {
            over <= HELI_FLARE_M + 2.0 && v.speed().unwrap_or(9.0) <= 2.5
        } else {
            flat <= 22.0 && over <= HELI_GROUND_TOUCHDOWN_M
        };
        if ready {
            watch.phase = HeliLandPhase::Touchdown;
            watch.touchdown_order_ms = now;
            let spd = if roof { 1.5 } else { 5.5 };
            viper::log!(
                "crime-syndicate: heli entering Touchdown (flat {flat:.1} m, over {over:.1} m, roof {roof})"
            );
            natives::heli_to(g, drv, v, spot, spd)
        } else {
            if watch.phase != HeliLandPhase::Descend {
                watch.phase = HeliLandPhase::Descend;
                viper::log!(
                    "crime-syndicate: heli entering Descend (flat {flat:.1} m, over {over:.1} m, roof {roof})"
                );
            }
            if roof && over <= HELI_FLARE_M + 2.0 {
                // Roof flare: hang still just over the pad before the slowest touchdown.
                natives::heli_fly_alt(g, drv, v, Vec3::new(spot.x, spot.y, spot.z + 1.5), 2.0, 0)
            } else if roof {
                let target_z = (vp.z - 18.0).max(spot.z + HELI_FLARE_M);
                natives::heli_fly_alt(g, drv, v, Vec3::new(spot.x, spot.y, target_z), 6.0, 0)
            } else {
                // Ground descent: go straight toward flare altitude while 10 Hz stabilizer damps sway.
                natives::heli_fly_alt(g, drv, v, Vec3::new(spot.x, spot.y, spot.z + HELI_FLARE_M), 14.0, 0)
            }
        }
    } else {
        watch.phase = HeliLandPhase::Approach;
        let z = if roof {
            (spot.z + HELI_OVER_M).max(vp.z)
        } else {
            // Glide down toward ~24 m AGL on approach (keeping >= 22 m over terrain along the way).
            let under = engine::terrain_height(vp.x, vp.y).unwrap_or(spot.z).max(0.0);
            (spot.z + 24.0).max(under + 22.0)
        };
        natives::heli_fly(g, drv, v, Vec3::new(spot.x, spot.y, z), if flat > 140.0 { 32.0 } else { 20.0 })
    }
}

/// How high over a landing spot a helicopter comes in, how close it has to be to come down, and
/// how often its approach is ordered again.
const HELI_OVER_M: f32 = 45.0;
const HELI_OVER_SPOT_M: f32 = 55.0;
const HELI_APPROACH_ORDER_MS: u64 = 2_500;
/// The height over a roof spot from which the landing order takes over (ground spots hand over at
/// `HELI_GROUND_TOUCHDOWN_M`).
const HELI_FLARE_M: f32 = 6.0;
const HELI_GROUND_TOUCHDOWN_M: f32 = 28.0;
/// Minimum interval before re-issuing `heli_to` once already in `Touchdown`.
const HELI_TOUCHDOWN_RETRY_MS: u64 = 8_000;
/// Destination drop-off (`Taxi`) stall/timeout budgets: abort landing and climb to parachute if
/// trees/obstacles keep the pilot swaying overhead.
const HELI_TAXI_STALL_MS: u64 = 14_000;
const HELI_TAXI_LAND_MAX_MS: u64 = 26_000;
/// Pickup (`Driving`) stall/timeout budgets before settling cleanly onto the pickup pad.
const HELI_PICKUP_STALL_MS: u64 = 16_000;
const HELI_PICKUP_LAND_MAX_MS: u64 = 34_000;

/// A tick after the spawn: repair, unlock, blip, paint (when it can) and put the driver in.
fn seat_driver(g: &Game<'_>, st: &ModState, d: &mut Delivery, v: &Vehicle<'_>) {
    let _ = v.repair();
    let airborne = GARAGE[d.item].class == VehicleClass::Heli && d.driver_model.is_some();
    let is_bike = GARAGE
        .get(d.item)
        .is_some_and(|it| it.category == GarageCategory::Motorcycles);
    if (matches!(GARAGE[d.item].class, VehicleClass::Plane | VehicleClass::Heli) || is_bike) && !airborne {
        let placed = natives::on_ground_properly(g, v);
        viper::log!(
            "crime-syndicate: {} set on its wheels: {placed:?}, at {:?}",
            GARAGE[d.item].label,
            v.position().ok().map(|p| (p.x as i32, p.y as i32, p.z))
        );
    }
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
    if st.garage_tuned {
        tune(v, GARAGE[d.item].label);
    }
    let Some(m) = d.driver_model.take() else { return };
    if let Ok(at) = v.position() {
        let h = v.heading().unwrap_or(0.0);
        if let Ok(p) = g.spawn_ped(m, Vec3::new(at.x + approx_cos(h) * 2.6, at.y + approx_sin(h) * 2.6, at.z), h) {
            make_friendly(g, &p);
            let _ = p.put_in_vehicle(v, Seat::Driver);
            // v1.0.0-beta.3: Verify driver/rider actually seated (fixes motorcycle ghost-rider / idle rider!).
            if p.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
                let _ = p.put_in_vehicle(v, Seat::Driver);
            }
            protect_driver_from_jack(&p, true);
            d.driver = p.handle().ok();
            viper::log!("crime-syndicate: delivery driver model {:#x}", m.hash());
            let now = g.now_ms();
            if airborne {
                // Flying in from the start: the landing order goes out now (it was falling
                // without a pilot until this tick).
                let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                d.land_watch.reset();
                order_drive(g, &p, v, VehicleClass::Heli, d.item, 0, d.dest, 2.0, &mut d.land_watch, now);
                d.last_order_ms = now;
                viper::log!("crime-syndicate: helicopter in the air at {:?}, flying in", v.position().ok().map(|q| (q.x as i32, q.y as i32, q.z as i32)));
            } else if is_bike {
                // Issue immediate ride order so motorcycle delivery rider never sits idle!
                order_drive(g, &p, v, GARAGE[d.item].class, d.item, 0, d.dest, 4.0, &mut d.land_watch, now);
                d.last_order_ms = now;
            }
        }
    }
    let _ = g.release_model(m);
}

/// v0.5.8: cleanly and PERMANENTLY dismisses a syndicate driver/pilot when the boss takes over
/// the vehicle (hold Triangle/Y, Take the Wheel, or handover):
/// - Cancels any queued dialogue for that driver immediately
/// - Clears `d.driver = None` and sets `d.boss_took_wheel = true` so NO recovery/AI task can ever
///   re-seat them in `Seat::Driver`
/// - Tasks them out of the vehicle (gracefully or warp), releases `keep_calm`, and sends them
///   walking away from the vehicle so they NEVER climb back in!
fn dismiss_driver_permanently(
    g: &Game<'_>,
    talk: &mut crate::talk::Talk,
    drv_h: Option<ScriptHandle>,
    v: &Vehicle<'_>,
    warp: bool,
    say_handover: bool,
    speech_on: bool,
    seed: u64,
) {
    let Some(dh) = drv_h else { return };
    crate::talk::cancel_speaker(talk, dh);
    let Some(drv) = g.ped_from_handle(dh) else { return };
    // Clear NO_JACK ONLY on intentional driver handover/takeover!
    protect_driver_from_jack(&drv, false);
    let in_veh = drv.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
    if in_veh && say_handover {
        crate::talk::driver_handover(g, talk, speech_on, Some(dh), seed);
    }
    let _ = natives::clear_tasks_in_seat(g, &drv);
    let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    let veh_pos = v.position().unwrap_or(Vec3::new(0.0, 0.0, 0.0));
    let vh = v.handle().ok();
    if in_veh {
        let _ = if warp { drv.leave_vehicle_warp(v) } else { drv.leave_vehicle(v) };
    }
    // Release calm-block + walk cleanly away once out of the door (and retry at 3.4 s so a
    // dismissed driver NEVER hangs around or climbs back into the driver's seat!).
    let walk_away = move |g: &Game<'_>| {
        let Some(p) = g.ped_from_handle(dh) else { return };
        if !is_ped_living(&p) {
            return;
        }
        natives::stop_calm(g, &p);
        let away = if let Ok(pp) = p.position() {
            let (dx, dy) = (pp.x - veh_pos.x, pp.y - veh_pos.y);
            let len = sqrt_f32(dx * dx + dy * dy);
            if len > 0.5 {
                Vec3::new(pp.x + dx / len * 35.0, pp.y + dy / len * 35.0, pp.z)
            } else {
                Vec3::new(pp.x + 28.0, pp.y + 18.0, pp.z)
            }
        } else {
            Vec3::new(veh_pos.x + 28.0, veh_pos.y + 18.0, veh_pos.z)
        };
        if p.go_to(away, Gait::Walk).is_err() {
            let _ = p.wander();
        }
        viper::log!("crime-syndicate: dismissed driver {:#x} walking away cleanly", p.address());
    };
    let send_away = move |g: &Game<'_>, force_eject: bool| {
        let Some(p) = g.ped_from_handle(dh) else { return };
        if !is_ped_living(&p) {
            return;
        }
        let still_in = vh
            .and_then(|h| g.vehicle_from_handle(h))
            .is_some_and(|veh| p.vehicle().ok().flatten().is_some_and(|cv| cv.address() == veh.address()));
        if still_in {
            if !force_eject {
                return;
            }
            // Force-eject cleanly: `clear_tasks()` (`CLEAR_PED_TASKS_IMMEDIATELY`) removes the ped
            // from the seat, teleport steps them beside the door, then 400 ms later we start walk_away
            // so nothing overwrites the exit on the same tick!
            let _ = p.clear_tasks();
            let side = vh
                .and_then(|h| g.vehicle_from_handle(h))
                .and_then(|veh| veh.position().ok())
                .unwrap_or(veh_pos)
                + Vec3::new(-2.8, 0.0, 0.2);
            let _ = p.teleport(side);
            g.after(400, move |g| {
                walk_away(g);
                Ok(())
            });
            return;
        }
        walk_away(g);
    };
    if warp {
        g.after(400, move |g| {
            send_away(g, true);
            Ok(())
        });
    } else {
        g.after(1_800, move |g| {
            send_away(g, false);
            Ok(())
        });
        g.after(3_600, move |g| {
            send_away(g, true);
            Ok(())
        });
    }
}

/// The driver gets out and the vehicle is the boss's. `now_out`: at once (the boss is close),
/// else with the normal exit.
fn hand_over(g: &Game<'_>, talk: &mut crate::talk::Talk, d: &mut Delivery, v: &Vehicle<'_>, now_out: bool, now: u64) {
    secure_vehicle(g, v, "handed over");
    // A pilot without a task lifts off again: the engine goes off first (it is down by now).
    if GARAGE[d.item].class == VehicleClass::Heli {
        let _ = v.set_engine_on(false, true, false);
    }
    let drv_h = d.driver.take();
    dismiss_driver_permanently(g, talk, drv_h, v, now_out, false, false, d.started_ms);
    d.stage = DeliveryStage::Parked;
    d.stage_ms = now;
    d.boss_took_wheel = true;
    d.ride_ms = None;
}

/// v0.3.12: a ride ended (arrived, or the boss got out): the driver stays at the wheel and waits
/// for orders where the vehicle stands (`Waiting`: a new waypoint with the boss aboard is a new
/// ride, the boss's enter button boards it again, trouble for too long makes the driver leave).
fn wait_for_orders(g: &Game<'_>, d: &mut Delivery, v: &Vehicle<'_>, class: VehicleClass, done_wp: Option<(f32, f32)>, now: u64) {
    secure_vehicle(g, v, "waiting for orders");
    if let Ok(p) = v.position() {
        // A helicopter on the ground holds this spot (lifted off, it is ordered back down here).
        d.dest = p;
    }
    let _ = class;
    d.stage = DeliveryStage::Waiting;
    d.stage_ms = now;
    d.ride_ms = None;
    d.taxi_to = None;
    d.last_leg = None;
    d.start_pos = None;
    d.still_at = None;
    d.stuck_told = false;
    d.greeted = true;
    d.hinted = true;
    d.gone_since_ms = 0;
    d.trouble_since_ms = 0;
    d.trouble_last_ms = 0;
    d.trouble_warned = false;
    d.last_order_ms = now;
    d.land_watch.reset();
    d.partner_wait_ms = 0;
    d.detour_queue.clear();
    d.takeoff_climb_z = None;
    d.takeoff_climb_ms = 0;
    if done_wp.is_some() {
        d.done_wp = done_wp;
    }
}

/// Trouble by a waiting vehicle: the boss wanted within `TROUBLE_WANTED_M`, or someone in a fight
/// within `TROUBLE_FIGHT_M` of it (the driver and the boss aside). What it is, for the log.
fn trouble_near(g: &Game<'_>, me: &viper::Player<'_>, me_pos: Vec3, v: &Vehicle<'_>, drv: &Ped<'_>) -> Option<&'static str> {
    let vp = v.position().ok()?;
    if vp.distance(me_pos) <= TROUBLE_WANTED_M && me.wanted_level().unwrap_or(0) > 0 {
        return Some("wanted");
    }
    // A fight: someone there fighting the boss or the driver, or two or more fighting at all (one
    // ped "in combat" alone was seen for an ambient ped 200 m from the boss with nothing going on).
    let mine = [drv.address(), me.address()];
    let fighting: Vec<Ped<'_>> = g
        .peds_near(vp, TROUBLE_FIGHT_M)
        .into_iter()
        .filter(|p| !mine.contains(&p.address()) && is_ped_living(p) && natives::in_combat(g, p, None))
        .collect();
    let at_us = fighting.iter().any(|p| natives::in_combat(g, p, Some(drv)) || natives::in_combat(g, p, Some(me)));
    (at_us || fighting.len() >= 2).then_some("a fight")
}

/// v0.6.5: Pure predicate deciding when a waiting chauffeured/piloted syndicate vehicle should
/// auto-depart because the boss has boarded a DIFFERENT vehicle (e.g. hopped off a Sea Sparrow
/// onto a Speedboat — the waiting pilot lifts off & flies away so the boat never backs into it!).
pub(crate) fn should_auto_depart_for_other_vehicle(
    stage: DeliveryStage,
    driver_seated: bool,
    boss_took_wheel: bool,
    this_veh_addr: usize,
    boss_car_addr: Option<usize>,
) -> bool {
    driver_seated
        && !boss_took_wheel
        && matches!(stage, DeliveryStage::Waiting | DeliveryStage::Arrived)
        && boss_car_addr.is_some_and(|bc| bc != this_veh_addr)
}

/// The driver gets away from the boss's position with the vehicle.
fn flee(g: &Game<'_>, drv: &Ped<'_>, v: &Vehicle<'_>, class: VehicleClass, me_pos: Vec3) {
    natives::stop_calm(g, drv);
    natives::keep_calm(g, drv);
    let Ok(vp) = v.position() else { return };
    let (dx, dy) = (vp.x - me_pos.x, vp.y - me_pos.y);
    let len = sqrt_f32(dx * dx + dy * dy).max(1.0);
    let away = Vec3::new(vp.x + dx / len * FLEE_M, vp.y + dy / len * FLEE_M, vp.z);
    let _ = natives::clear_tasks_in_seat(g, drv);
    match class {
        VehicleClass::Heli => {
            // v0.6.5: Ensure engine/rotors spool up & climb cleanly away (`heli_fly`, NOT land!)
            // so a departing chopper lifts smoothly up and out of harm's way.
            let _ = v.set_engine_on(true, true, false);
            let gz = engine::terrain_height(away.x, away.y).unwrap_or(vp.z).max(0.0);
            let climb_z = (gz + 95.0).max(vp.z + 45.0);
            let _ = natives::heli_fly(g, drv, v, Vec3::new(away.x, away.y, climb_z), 36.0);
        }
        VehicleClass::Boat => {
            let _ = natives::boat_to(g, drv, v, away, 20.0, 10.0);
        }
        _ => {
            let to = natives::road_node_near(g, away).map(|(n, _)| n);
            let done = to.and_then(|t| natives::drive_on_roads(g, drv, v, t, 30.0, 10.0));
            if done.is_none() {
                let _ = drv.cruise(v, 30.0, DrivingStyle::NORMAL);
            }
        }
    }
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
    let Some(i) = nearest_delivery(g, &st, me_pos, RIDE_REACH_M, &[VehicleClass::Car, VehicleClass::Heli, VehicleClass::Boat]) else {
        drop(st);
        return g.notify("Call one of your cars, the boat or the helicopter first (Garage). Ride to Waypoint works within 30 m of it.");
    };
    let ptest = st.partner_test;
    let d = &mut st.deliveries[i];
    if matches!(d.stage, DeliveryStage::Loading | DeliveryStage::Seating | DeliveryStage::Driving | DeliveryStage::Taxi | DeliveryStage::Skipping) {
        drop(st);
        return g.notify("Wait until your car is here.");
    }
    let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else { return Ok(()) };
    // A driver who just handed the car over (still close by) gets back in for the ride.
    let drv = d
        .driver
        .and_then(|h| g.ped_from_handle(h))
        .filter(|p| is_ped_living(p))
        .filter(|p| p.position().is_ok_and(|q| q.distance(me_pos) <= RIDE_DRIVER_BACK_M));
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
    make_friendly(g, &drv);
    secure_vehicle(g, &v, "ride");
    let _ = v.set_engine_on(true, true, false);
    // A pending walk-in task would take the boss straight back out of the seat.
    let _ = me.clear_tasks();
    // In the back, like a taxi: from the front passenger seat the game shuffles the player over
    // to the wheel, which pulled them back out past the driver (headless test 2026-12-10).
    let (seat, partner_seat) = vip_seats(&v).unwrap_or((Seat::Passenger(0), None));
    let seated = me.enter_vehicle(&v, seat, viper::Gait::Run, Some(10_000));
    viper::log!("crime-syndicate: ride: boss animated-boards seat {seat:?}: {seated:?}");
    if seated.is_err() {
        me.put_in_vehicle(&v, seat)?;
    }
    // v0.3.8 / v0.3.18: the partner (Lucia or Jason) is a VIP too: sits in the backseat beside the boss.
    if let (Some(ps), Some(p)) = (partner_seat, partner_ped(g, ptest)) {
        if is_ped_living(&p) && p.vehicle().ok().flatten().is_none() && p.position().is_ok_and(|q| q.distance(me_pos) <= PARTNER_BOARD_M) {
            let _ = p.clear_tasks();
            let r = p.put_in_vehicle(&v, ps);
            viper::log!("crime-syndicate: ride: {} to seat {ps:?}: {r:?}", partner_name(&p));
        }
    }
    d.stage = DeliveryStage::Taxi;
    d.stage_ms = now;
    d.taxi_to = Some((wx, wy));
    d.still_at = None;
    d.start_pos = None;
    d.last_order_ms = 0;
    d.last_leg = None;
    d.stuck_told = false;
    st.push_log(String::from("[GARAGE] Ride to the waypoint"));
    drop(st);
    let km = me_pos.distance(Vec3::new(wx, wy, me_pos.z)) / 1000.0;
    {
        let mut st_m = state.borrow_mut();
        crate::cs_hint_notify(
            g,
            &mut st_m,
            crate::HINT_RIDE,
            &format!("Riding to your waypoint ({km:.1} km). Garage > Skip the Trip takes you straight there."),
        );
    }
    Ok(())
}

/// Garage > Skip the Trip: jumps straight to the waypoint for an active Yacht Convoy relocation
/// OR while riding in a called gang vehicle (car, boat, or helicopter).
pub(crate) fn action_skip_trip(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    // v0.6.0: If the Calder CB69 Superyacht convoy is relocating, Skip the Trip jumps it right there!
    if crate::heist::skip_yacht_transit(g, state)? {
        return Ok(());
    }
    let me = g.player()?;
    let Some(mine) = me.vehicle()? else {
        return g.notify("Skip the Trip works while relocating your Yacht or riding in a called gang vehicle.");
    };
    let mine_addr = mine.address();
    // v1.0.0-beta.27: 1-tap Skip Trip while riding in the Prison Break SUV (arrives cleanly on the
    // clear Wild Hog runway ~20 m away from the extraction chopper — NEVER colliding with it!)
    // OR while riding in the Skyfall Part 2 Pickup SUV (arrives cleanly at WILD_HOG_SUV_APRON ~26 m
    // off the runway centerline beside the Nimbus Private Jet!).
    {
        let mut st = state.borrow_mut();
        if let Some(ref mut sc) = st.prison_break_scene {
            if sc.suv.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == mine_addr) {
                let drop_p = crate::heist::WILD_HOG_HELIPAD_SUV_DROP;
                let gz = engine::ground_z(Vec3::new(drop_p.x, drop_p.y, drop_p.z + 20.0)).unwrap_or(drop_p.z);
                release_vehicle_full_stop(g, &mine);
                let _ = mine.set_position(Vec3::new(drop_p.x, drop_p.y, gz.max(drop_p.z) + 0.6));
                let _ = mine.set_heading(crate::heading_toward(drop_p, crate::heist::WILD_HOG_HELIPAD));
                let _ = natives::on_ground_properly(g, &mine);
                let _ = mine.set_velocity(Vec3::ZERO);
                hold_vehicle_full_stop(g, &mine, sc.suv_driver, true, true);
                drop(st);
                return crate::cs_notify(g, "Arrived at Wild Hog runway — extraction chopper is staged on the helipad!");
            }
        }
        if let Some(ref mut sc) = st.skyfall_kidnap {
            if sc.pickup_suv.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == mine_addr) {
                let drop_p = crate::skyfall::WILD_HOG_SUV_APRON;
                let gz = engine::ground_z(Vec3::new(drop_p.x, drop_p.y, drop_p.z + 20.0)).unwrap_or(drop_p.z);
                release_vehicle_full_stop(g, &mine);
                let _ = mine.set_position(Vec3::new(drop_p.x, drop_p.y, gz.max(drop_p.z) + 0.6));
                let _ = mine.set_heading(crate::empire::AIRSTRIP_HEADING);
                let _ = natives::on_ground_properly(g, &mine);
                let _ = mine.set_velocity(Vec3::ZERO);
                sc.pickup_arrived_wild_hog = true;
                hold_vehicle_full_stop(g, &mine, sc.pickup_driver, true, true);
                drop(st);
                return crate::cs_notify(g, "Arrived at Wild Hog Airstrip — Vega's got the Private Jet waiting on the tarmac!");
            }
        }
    }
    let Some((wx, wy)) = g.waypoint() else {
        return g.notify("Set a map waypoint first.");
    };
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    let found = st.deliveries.iter().position(|d| {
        d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == mine.address())
    });
    // If riding a gang boat or helicopter toward the yacht, warp cleanly to the yacht deck!
    if let Some(idx) = found {
        let cls = GARAGE[st.deliveries[idx].item].class;
        if matches!(cls, VehicleClass::Boat | VehicleClass::Heli | VehicleClass::Seaplane) && st.heist.yacht_owned {
            let anchor = st.heist.anchor_vec();
            let dx = wx - anchor.x;
            let dy = wy - anchor.y;
            if dx * dx + dy * dy <= 250.0 * 250.0 {
                drop(st);
                return crate::heist::travel_to_yacht(g, state);
            }
        }
    }
    let found_car = found.filter(|&i| GARAGE[st.deliveries[i].item].class == VehicleClass::Car);
    let i = match found_car {
        Some(i) => i,
        None => {
            // A gang car the boss already took over is no longer tracked: track it again.
            let Some(item) = (0..GARAGE.len()).find(|i| {
                GARAGE[*i].class == VehicleClass::Car
                    && st.garage_models.get(*i).and_then(|m| m.as_ref()).is_some_and(|m| Ok(m.0) == mine.model())
            }) else {
                drop(st);
                return g.notify("Skip the Trip works in a called gang car, on a ride to your Yacht, or during Yacht relocation.");
            };
            let mut d = Delivery::new(item, mine.model()?, DeliveryStage::Parked, me.position()?, now);
            d.vehicle = mine.handle().ok();
            st.deliveries.push(d);
            st.deliveries.len() - 1
        }
    };
    let ground = engine::terrain_height(wx, wy).unwrap_or(me.position()?.z);
    let high = ground + SKIP_HOLD_ABOVE_M;
    // The screen fades to black first; the vehicle moves once it is black (`skip_jump`), and the
    // screen fades back in when it stands at the waypoint (the Skipping stage).
    let faded = natives::fade_out(g, SKIP_FADE_OUT_MS);
    let d = &mut st.deliveries[i];
    d.skip_to = Some((wx, wy, high));
    d.stage = DeliveryStage::Skipping;
    d.stage_ms = now;
    d.faded = faded;
    d.jump_at_ms = if faded { now + SKIP_FADE_OUT_MS as u64 + 150 } else { 0 };
    let vh = d.vehicle;
    st.push_log(String::from("[GARAGE] Skipped the trip"));
    drop(st);
    viper::log!("crime-syndicate: skip the trip to ({wx:.0}, {wy:.0}), held at {high:.1}, fade {faded}");
    if faded {
        let st2 = Rc::clone(state);
        g.after(SKIP_FADE_OUT_MS as u64 + 150, move |g| {
            skip_jump(g, &st2, vh);
            Ok(())
        });
        // Never leave the screen black, whatever happens to the vehicle.
        g.after(SKIP_GIVE_UP_MS + 8_000, |g| {
            if natives::faded_out(g) {
                viper::log!("crime-syndicate: skip: screen still black, fading in");
                natives::fade_in(g, SKIP_FADE_IN_MS);
            }
            Ok(())
        });
    } else {
        skip_jump(g, state, vh);
    }
    g.subtitle("Skipping the trip...", 3000).map(|_| ())
}

/// Skip the Trip, once the screen is black: the vehicle goes to the waypoint, held above it
/// until the ground there loads.
fn skip_jump(g: &Game<'_>, state: &Rc<RefCell<ModState>>, vh: Option<ScriptHandle>) {
    let mut st = state.borrow_mut();
    let Some(d) = st.deliveries.iter_mut().find(|d| d.vehicle == vh && d.stage == DeliveryStage::Skipping) else { return };
    let Some((x, y, high)) = d.skip_to else { return };
    d.jump_at_ms = 0;
    d.stage_ms = g.now_ms();
    if let Some(v) = vh.and_then(|h| g.vehicle_from_handle(h)) {
        let _ = v.set_position(Vec3::new(x, y, high));
        let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    }
}

/// v0.5.3: easy "Pull Over & Stop" action triggered by `[X / Square / Space]` or the 3D Phone
/// `Pull Over & Stop` button whenever the player rides as a passenger in a syndicate vehicle or
/// the Manager Luxury SUV. Cleanly brakes to a full stop so Lucia/Jason never have to jump out
/// of a moving vehicle!
pub(crate) fn action_pull_over(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let now = g.now_ms();
    let Ok(me) = g.player() else { return Ok(()) };
    let Some(mine) = me.vehicle()? else { return Ok(()) };
    let my_addr = mine.address();
    let wp_now = g.waypoint();

    let mut st_guard = state.borrow_mut();
    let st = &mut *st_guard;
    if now.saturating_sub(st.last_pull_over_ms) < 1_000 {
        return Ok(());
    }

    // 1. Check active Manager SUV cruising briefing.
    if let Some(ref mut mt) = st.meeting {
        if mt.stage == crate::heist::MeetingStage::Cruising
            && mt.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == my_addr)
        {
            st.last_pull_over_ms = now;
            st.ride_stop_offer = None;
            if let Some(drv) = mt.driver.and_then(|h| g.ped_from_handle(h)) {
                let _ = natives::clear_tasks_in_seat(g, &drv);
                let _ = natives::vehicle_temp_action(g, &drv, &mine, 27, 3_000);
            }
            if let Ok(vel) = mine.velocity() {
                if let Some(next) = damp_braking_velocity(vel) {
                    let _ = mine.set_velocity(next);
                }
            }
            mt.stage = crate::heist::MeetingStage::WaitingForBoss;
            mt.stage_ms = now;
            drop(st_guard);
            let _ = g.subtitle("Driver is pulling over the Luxury SUV.", 3500);
            return g.notify("Pulling over — driver is stopping the Manager SUV.");
        }
    }

    // 2. Check active chauffeured / piloted syndicate ride (`DeliveryStage::Taxi`).
    if let Some(d_idx) = st.deliveries.iter().position(|d| {
        d.stage == DeliveryStage::Taxi
            && d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == my_addr)
    }) {
        st.last_pull_over_ms = now;
        st.ride_stop_offer = None;
        let speech_on = st.speech;
        let mut talk = core::mem::take(&mut st.talk);
        let d = &mut st.deliveries[d_idx];
        let item = &GARAGE[d.item];
        let sea_heli = is_sea_heli_item(d.item);
        let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
        if item.class == VehicleClass::Heli {
            let vp = mine.position().unwrap_or(Vec3::new(0.0, 0.0, 0.0));
            if let Some(spot) = landing_spot_near_for(g, vp, &mine, sea_heli) {
                d.taxi_to = Some((spot.x, spot.y));
                d.goal = Some(spot);
                d.goal_for = Some((spot.x, spot.y));
                d.done_wp = wp_now;
                d.detour_queue.clear();
                d.takeoff_climb_z = None;
                d.land_watch.reset();
                d.last_order_ms = 0;
                if let Some(p) = &drv {
                    order_drive(g, p, &mine, VehicleClass::Heli, d.item, 0, spot, 2.0, &mut d.land_watch, now);
                }
                st.talk = talk;
                drop(st_guard);
                let _ = g.subtitle("Pilot is setting down right here.", 3500);
                return g.notify("Setting down at the nearest clear spot.");
            }
            // v0.8.1: Over unlandable terrain/water -> IMMEDIATELY initiate parachute bail-out climb!
            let mut notes = Vec::new();
            d.done_wp = wp_now;
            d.detour_queue.clear();
            d.takeoff_climb_z = None;
            let mut deliveries = core::mem::take(&mut st.deliveries);
            if let Some(p) = &drv {
                start_heli_bail(g, st, &mut talk, speech_on, &mut deliveries[d_idx], &mine, p, vp, now, &mut notes, "pull-over no clear pad below");
            }
            st.deliveries = deliveries;
            st.talk = talk;
            drop(st_guard);
            let _ = g.subtitle("No clear landing zone below — pilot climbing for parachute drop!", 4000);
            return g.notify("No clear landing zone below — pilot climbing to altitude for parachute drop!");
        }
        // Car, Truck, or Boat: immediately cancel task, lock handbrake (cars), set `full_stop_hold`,
        // and let 10 Hz `tick_pickup_braking` bring velocity smoothly all the way to 0.0 m/s!
        if let Some(p) = &drv {
            let _ = natives::clear_tasks_in_seat(g, p);
            if item.class == VehicleClass::Car {
                let _ = natives::vehicle_temp_action(g, p, &mine, 27, 3_000);
            }
        }
        if let Ok(vel) = mine.velocity() {
            if let Some(next) = damp_braking_velocity(vel) {
                let _ = mine.set_velocity(next);
            }
        }
        d.full_stop_hold = true;
        d.switch_car_handoff = false;
        d.taxi_to = None;
        d.goal = None;
        d.done_wp = wp_now;
        d.stage = DeliveryStage::Waiting;
        d.stage_ms = now;
        d.ride_ms = None;
        let label = item.label.to_ascii_lowercase();
        st.talk = talk;
        drop(st_guard);
        let _ = g.subtitle("Coming to a full stop.", 3500);
        return g.notify(&format!("Full stop — your {label} is halting cleanly."));
    }
    Ok(())
}

/// Garage > Take the Wheel: the boss gets in the called car (or boat) at once, the driver out.
pub(crate) fn action_take_wheel(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let me = g.player()?;
    // v0.3.8: from the back seat of a chauffeured gang vehicle too (the driver steps out).
    let riding_in = me.vehicle()?.map(|c| c.address());
    let me_pos = me.position()?;
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    if let Some(addr) = riding_in {
        let mine = st.deliveries.iter().any(|d| d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == addr));
        if !mine {
            drop(st);
            return g.notify("You're already in a vehicle.");
        }
    }
    if riding_in.is_none() && now.saturating_sub(st.boss_in_car_ms) < SEAT_IN_GAP_MS {
        drop(st);
        return g.notify("One moment, then try again.");
    }
    let Some(i) = nearest_delivery(g, &st, me_pos, RIDE_REACH_M, &[VehicleClass::Car, VehicleClass::Boat, VehicleClass::Heli, VehicleClass::Plane, VehicleClass::Seaplane]) else {
        drop(st);
        return g.notify("No called gang vehicle within 30 m.");
    };
    let on = st.speech;
    let mut talk = core::mem::take(&mut st.talk);
    let d = &mut st.deliveries[i];
    let Some(v) = d.vehicle.and_then(|h| g.vehicle_from_handle(h)) else {
        st.talk = talk;
        return Ok(());
    };
    let _ = natives::set_vehicle_doors_locked(g, &v, 1);
    release_vehicle_full_stop(g, &v);
    secure_vehicle(g, &v, "take the wheel");
    let drv_h = d.driver.take();
    let started_ms = d.started_ms;
    if matches!(d.stage, DeliveryStage::Driving | DeliveryStage::Waiting | DeliveryStage::Taxi | DeliveryStage::Arrived) {
        d.stage = DeliveryStage::Parked;
        d.stage_ms = now;
    }
    d.boss_took_wheel = true;
    d.ride_ms = None;
    let vh_opt = d.vehicle;
    dismiss_driver_permanently(g, &mut talk, drv_h, &v, true, true, on, started_ms);
    if st.locked_ride == vh_opt {
        st.locked_ride = None;
    }
    if st.ride_near == vh_opt {
        st.ride_near = None;
    }
    st.talk = talk;
    drop(st);
    // A pending walk-in task would take the boss straight back out of the seat.
    let _ = me.clear_tasks();
    let Ok(vh) = v.handle() else { return Ok(()) };
    seat_at_wheel(g, vh, 0)
}

/// v0.3.12 / v0.5.8: holding the enter button at a waiting gang vehicle: the driver says a word,
/// steps out cleanly, and is permanently dismissed to walk away (NEVER climbing back in!), then
/// the boss climbs into the driver's seat.
pub(crate) fn take_wheel_gently(g: &Game<'_>, state: &Rc<RefCell<ModState>>, vh: ScriptHandle) -> Result<()> {
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    if st.locked_ride == Some(vh) {
        st.locked_ride = None;
    }
    if st.ride_near == Some(vh) {
        st.ride_near = None;
    }
    let on = st.speech;
    let mut talk = core::mem::take(&mut st.talk);
    let Some(d) = st.deliveries.iter_mut().find(|d| d.vehicle == Some(vh)) else {
        st.talk = talk;
        return Ok(());
    };
    let Some(v) = g.vehicle_from_handle(vh) else {
        st.talk = talk;
        return Ok(());
    };
    release_vehicle_full_stop(g, &v);
    let _ = natives::set_vehicle_doors_locked(g, &v, 1);
    release_vehicle_full_stop(g, &v);
    secure_vehicle(g, &v, "take the wheel");
    let drv_h = d.driver.take();
    let started_ms = d.started_ms;
    d.stage = DeliveryStage::Parked;
    d.stage_ms = now;
    d.boss_took_wheel = true;
    d.ride_ms = None;
    dismiss_driver_permanently(g, &mut talk, drv_h, &v, false, true, on, started_ms);
    st.talk = talk;
    set_passenger_shuffle_lock(g, &mut st, false);
    crate::favours::boss_line(g, &mut st, crate::favours::BossMoment::TakeWheel);
    drop(st);
    // v0.3.15: the boss walks in by the game's own entry once the seat is free (it was a warp:
    // no animation, deidara zika 2026-12-12).
    boss_walks_in(g, vh, 0);
    Ok(())
}

/// v0.3.15: once the driver's seat is free the boss gets in with the game's own entry (walk to the
/// door, open it, climb in). When the game doesn't start it, the hint asks for the enter button
/// (the boss's own press is the game's entry too); nobody is warped in.
fn boss_walks_in(g: &Game<'_>, vh: ScriptHandle, tries: u32) {
    let Some(v) = g.vehicle_from_handle(vh) else { return };
    let Ok(me) = g.player() else { return };
    if me.vehicle().ok().flatten().is_some() {
        return;
    }
    let free = v.is_seat_free(Seat::Driver).unwrap_or(false);
    if !free {
        if tries < 30 {
            g.after(200, move |g| {
                boss_walks_in(g, vh, tries + 1);
                Ok(())
            });
        }
        return;
    }
    let _ = me.clear_tasks();
    let r = me.enter_vehicle(&v, Seat::Driver, Gait::Walk, Some(8_000));
    viper::log!("crime-syndicate: the boss walks to the wheel (game entry): {:?}", r.as_ref().map(|_| ()));
    g.after(1_500, move |g| {
        let Ok(me) = g.player() else { return Ok(()) };
        let seated = me.vehicle().ok().flatten().is_some();
        let walking = me.task_of(TaskKind::ENTER_VEHICLE).map(|t| t.status(g).is_active()).unwrap_or(false);
        if !seated && !walking {
            viper::log!("crime-syndicate: the game's entry for the boss did not start: asking for the enter button");
            crate::cs_help_text(g, &crate::prompt_style(g).get_in_hint(), 5_000);
        }
        Ok(())
    });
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
    let boss_car = me.vehicle().ok().flatten().map(|v| v.address());
    if boss_car.is_some() {
        st.boss_in_car_ms = now;
    }
    if st.deliveries.is_empty() {
        return;
    }
    let Ok(me_pos) = me.position() else { return };
    let mut deliveries = core::mem::take(&mut st.deliveries);
    let mut notes: Vec<String> = Vec::new();
    let mut talk = core::mem::take(&mut st.talk);
    let on = st.speech;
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
                        // v0.3.18: if the partner (Jason/Lucia) is right by the vehicle and still
                        // walking to their backseat, hold the driver before pulling away so they
                        // never end up awkwardly jogging after the car on foot.
                        let vp = v.position().unwrap_or(me_pos);
                        if let Some(p) = partner_ped(g, st.partner_test).filter(|p| is_ped_living(p)) {
                            let p_in = p.vehicle().ok().flatten().map(|x| x.address());
                            if p_in == Some(bc) {
                                // Already aboard: on 4-door cars/SUVs, move them out of front
                                // passenger seat into the free backseat beside the boss.
                                maybe_move_partner_to_backseat(g, &p, v, item.class, item.label);
                                d.partner_wait_ms = 0;
                            } else if p_in.is_none() && p.position().is_ok_and(|q| q.distance(vp) <= PARTNER_BOARD_M) {
                                if let Some(pseat) = partner_vip_seat(v, item.label) {
                                    if d.partner_wait_ms == 0 {
                                        d.partner_wait_ms = now;
                                    }
                                    let waited = now.saturating_sub(d.partner_wait_ms);
                                    if waited < PARTNER_BOARD_WAIT_MS {
                                        let entering = p
                                            .task_of(TaskKind::ENTER_VEHICLE)
                                            .map(|t| t.status(g).is_active())
                                            .unwrap_or(false);
                                        if !entering {
                                            let _ = p.clear_tasks();
                                            let _ = p.enter_vehicle(v, pseat, Gait::Run, Some(PARTNER_ENTRY_MS as u32));
                                            if let Some(vh) = d.vehicle {
                                                st.partner_entry = Some((vh, now));
                                            }
                                            viper::log!(
                                                "crime-syndicate: waiting for {} to enter {} ({pseat:?})",
                                                partner_name(&p),
                                                item.label
                                            );
                                        }
                                        return true;
                                    }
                                    // Still outside after PARTNER_BOARD_WAIT_MS: seat them cleanly
                                    // into the backseat so we don't leave them jogging on foot.
                                    let _ = p.clear_tasks();
                                    let r = p.put_in_vehicle(v, pseat);
                                    viper::log!(
                                        "crime-syndicate: {} still outside after {} ms: seated in {pseat:?}: {:?}",
                                        partner_name(&p),
                                        waited,
                                        r.map(|_| ())
                                    );
                                    d.partner_wait_ms = 0;
                                }
                            } else {
                                d.partner_wait_ms = 0;
                            }
                        } else {
                            d.partner_wait_ms = 0;
                        }
                        // v0.8.1: If a Twin Semi-Truck Blockade Switch Car is waiting ahead, override
                        // normal waypoint and automatically drive straight to the switch car!
                        let switch_override = if item.class == VehicleClass::Car {
                            crate::diversion::active_switch_car_target(g, st).map(|(_, p)| (p.x, p.y))
                        } else {
                            None
                        };
                        let new_wp = switch_override.or_else(|| {
                            g.waypoint().filter(|wp| d.done_wp.is_none_or(|o| (wp.0 - o.0).abs() + (wp.1 - o.1).abs() > 40.0))
                        });
                        if let Some(wp) = new_wp {
                            let is_sw = switch_override.is_some();
                            d.full_stop_hold = false;
                            d.switch_car_handoff = is_sw;
                            d.done_wp = None;
                            d.stage = DeliveryStage::Taxi;
                            d.stage_ms = now;
                            d.taxi_to = Some(wp);
                            d.start_pos = None;
                            d.last_order_ms = 0;
                            d.last_leg = None;
                            d.still_at = None;
                            d.stand_orders = 0;
                            d.stuck_told = false;
                            if is_sw {
                                notes.push(String::from("Heading straight to your Switch Car!"));
                            } else {
                                notes.push(String::from("Riding to your waypoint."));
                            }
                            crate::talk::driver_taxi(g, &mut talk, on, d.driver, d.started_ms, false);
                            return true;
                        }
                        // No waypoint yet: the driver waits with the boss aboard until one is set.
                    } else {
                        if !driver_in {
                            let _ = drv.wander();
                        }
                        if let Some(b) = d.blip.take() {
                            let _ = g.remove_blip(b);
                        }
                        // v0.6.1: keep handle in `owned_vehicles` so theft guard & 1 Hz tracker
                        // strip remain active after `tick_deliveries` hands control to the boss!
                        register_owned_vehicle(st, d.vehicle);
                        viper::log!("crime-syndicate: boss took the {}", item.label);
                        return false;
                    }
                } else {
                    if let Some(b) = d.blip.take() {
                        let _ = g.remove_blip(b);
                    }
                    // v0.6.1: Planes/Seaplanes have no driver; keep handle in `owned_vehicles`!
                    register_owned_vehicle(st, d.vehicle);
                    viper::log!("crime-syndicate: boss took the {}", item.label);
                    return false;
                }
            }
        }
        match d.stage {
            DeliveryStage::Loading => {
                let (at, heading, driver) = match item.class {
                    VehicleClass::Car => {
                        let (at, h) = car_start(g, me_pos, now);
                        (at, h, true)
                    }
                    // Only on water that connects to the boss's shore; with no such run the boat is
                    // brought straight to the water by the boss, its driver at the wheel.
                    VehicleClass::Boat => match boat_start(g, d.dest) {
                        Some(at) => (at, heading_toward(at, d.dest), true),
                        None => (d.dest, heading_toward(d.dest, me_pos), true),
                    },
                    VehicleClass::Heli => {
                        let at = heli_start(g, d.dest, now);
                        (at, heading_toward(at, d.dest), true)
                    }
                    VehicleClass::Plane | VehicleClass::Seaplane => (d.dest, heading_toward(d.dest, me_pos), false),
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
                // Spawned with room under the gear, then set on its wheels (spawned at +0.8 m the
                // gear clipped the strip and the plane tipped over on take-off).
                let at = Vec3::new(d.dest.x, d.dest.y, z + 2.5);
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
                        VehicleClass::Plane => String::from("Your plane is on the runway at Wild Hog Airfield, facing down it towards the beach (green blip)."),
                        _ => format!("Your {} is parked near you (green blip).", item.label.to_ascii_lowercase()),
                    });
                }
                true
            }
            DeliveryStage::Driving => {
                let Some(v) = veh else { return false };
                let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
                let Ok(vp) = v.position() else { return true };
                // v0.3.18 / v0.5.0 / v0.5.3: phased helicopter approach & landing with no-fly zone detour.
                let sea_heli = is_sea_heli_item(d.item);
                let mut heli_verdict = HeliLandVerdict::Ok;
                if item.class == VehicleClass::Heli && !heli_landed(g, &v, sea_heli) {
                    let wanted = me.wanted_level().unwrap_or(0);
                    while let Some(&wp) = d.detour_queue.first() {
                        if dist2d(vp.x, vp.y, wp.x, wp.y) <= NO_FLY_WAYPOINT_REACH_M {
                            d.detour_queue.remove(0);
                        } else {
                            break;
                        }
                    }
                    if d.detour_queue.is_empty() && d.land_watch.phase == HeliLandPhase::Approach {
                        if let Some((wps, zone)) = heli_plan_no_fly_detours(vp, d.dest, wanted) {
                            viper::log!(
                                "crime-syndicate: pickup heli detouring around {zone} via {} waypoint(s)",
                                wps.len()
                            );
                            d.detour_queue = wps;
                            d.last_order_ms = 0;
                        }
                    }
                    if let Some(&detour) = d.detour_queue.first() {
                        if now.saturating_sub(d.last_order_ms) >= HELI_APPROACH_ORDER_MS {
                            if let Some(p) = &drv {
                                let gz = engine::terrain_height(detour.x, detour.y).unwrap_or(vp.z).max(0.0);
                                let air = Vec3::new(detour.x, detour.y, (gz + HELI_CRUISE_UP_M).max(vp.z));
                                natives::heli_fly(g, p, &v, air, 32.0);
                                d.last_order_ms = now;
                            }
                        }
                        return true;
                    }
                    let flat = sqrt_f32((vp.x - d.dest.x) * (vp.x - d.dest.x) + (vp.y - d.dest.y) * (vp.y - d.dest.y));
                    heli_verdict = d.land_watch.check(flat, vp.z, d.dest.z, now, HELI_PICKUP_STALL_MS, HELI_PICKUP_LAND_MAX_MS);
                    if now.saturating_sub(d.last_order_ms) >= HELI_APPROACH_ORDER_MS {
                        if let Some(p) = &drv {
                            let _ = heli_approach_step(g, p, &v, d.dest, &mut d.land_watch, now);
                            d.last_order_ms = now;
                        }
                    }
                }
                // v0.5.1: continuous live player tracking for en-route cars — if the player walked
                // up to meet the car (<= 15 m), pull over immediately; if they moved > 8 m from
                // the call-in spot, retarget the live position right away!
                let live_action = if item.class == VehicleClass::Car && boss_car.is_none() {
                    live_pickup_decision(vp, d.dest, me_pos)
                } else {
                    LivePickupAction::KeepGoing
                };
                if live_action == LivePickupAction::Retarget {
                    d.dest = me_pos;
                    d.last_leg = None;
                    if now.saturating_sub(d.last_order_ms) >= 1_500 {
                        d.last_order_ms = 0;
                    }
                }
                // v0.5.2: wrong-way watchdog for en-route cars — if the driver drives away from
                // the player or stalls, immediately issue direct shortest-path override (or cleanly
                // reposition ~45 m ahead facing the player if they drove far off).
                if item.class == VehicleClass::Car && boss_car.is_none() {
                    if let Some(p) = &drv {
                        match d.wrong_way.step(vp, me_pos, now) {
                            WrongWayAction::Ok => {}
                            WrongWayAction::DirectOverride => {
                                viper::log!(
                                    "crime-syndicate: delivery {} wrong-way/stall override at {:.0} m -> direct drive to player",
                                    item.label,
                                    vp.distance(me_pos)
                                );
                                d.dest = me_pos;
                                d.last_leg = Some(me_pos);
                                d.last_order_ms = now;
                                let _ = p.drive_to(&v, me_pos, 16.0, DrivingStyle(natives::ROAD_DRIVING_DIRECT), 6.0);
                                return true;
                            }
                            WrongWayAction::RepositionAhead => {
                                if let Some(at) = reposition_pickup_ahead(g, &v, p, &[], me_pos, d.started_ms ^ now) {
                                    viper::log!(
                                        "crime-syndicate: delivery {} drove away -> repositioned {:.0} m ahead facing player",
                                        item.label,
                                        at.distance(me_pos)
                                    );
                                    d.dest = me_pos;
                                    d.last_leg = Some(me_pos);
                                    d.last_order_ms = now;
                                    return true;
                                }
                            }
                        }
                    }
                }
                let target = if matches!(item.class, VehicleClass::Boat | VehicleClass::Heli) {
                    d.dest
                } else {
                    match d.last_leg.filter(|l| l.distance(me_pos) < 15.0 && (l.z - me_pos.z).abs() <= 4.0) {
                        Some(n) => n,
                        None => natives::road_node_near(g, me_pos)
                            .map(|(n, _)| n)
                            .filter(|n| n.distance(me_pos) < 22.0 && (n.z - me_pos.z).abs() <= 4.0)
                            .unwrap_or(me_pos),
                    }
                };
                // A helicopter is here when it is down on its spot (not hovering above it).
                let dist = if item.class == VehicleClass::Heli {
                    let flat = Vec3::new(vp.x, vp.y, target.z).distance(target);
                    let down = heli_landed(g, &v, sea_heli);
                    if down { flat } else { flat.max(DELIVERY_ARRIVE_M + 1.0) }
                } else {
                    vp.distance(target).min(vp.distance(me_pos))
                };
                let Some(drv) = drv else {
                    secure_vehicle(g, &v, "driver lost");
                    d.stage = DeliveryStage::Parked;
                    d.stage_ms = now;
                    return true;
                };
                let start = *d.start_pos.get_or_insert(vp);
                let never_moved = vp.distance(start) < 3.0 && now.saturating_sub(d.stage_ms) > DELIVERY_NO_MOVE_MS;
                // Standing still after driving, close to the boss: the road ends here (the boss
                // is off the road), so this is where the car is handed over.
                match d.still_at {
                    Some((p, _)) if p.distance(vp) < 2.0 => {}
                    _ => d.still_at = Some((vp, now)),
                }
                let parked_near = item.class == VehicleClass::Car
                    && vp.distance(start) >= 3.0
                    && dist <= ROAD_END_ARRIVE_M
                    && d.still_at.is_some_and(|(_, t)| now.saturating_sub(t) >= ROAD_END_WAIT_MS);
                let held_up = now.saturating_sub(d.stage_ms) > DELIVERY_STUCK_MS || heli_verdict != HeliLandVerdict::Ok;
                let boss_by_it = live_action == LivePickupAction::StopHere;
                if boss_by_it {
                    let _ = natives::clear_tasks_in_seat(g, &drv);
                    if let Ok(vel) = v.velocity() {
                        let _ = v.set_velocity(Vec3::new(vel.x * 0.35, vel.y * 0.35, vel.z.min(0.0)));
                    }
                    viper::log!(
                        "crime-syndicate: delivery {}: within {:.0} m of live player pos, active braking to stop right beside boss",
                        item.label,
                        PICKUP_STOP_M
                    );
                } else if parked_near {
                    viper::log!("crime-syndicate: delivery {} parked at the end of the road, {:.0} m from the boss", item.label, dist);
                } else if item.class == VehicleClass::Heli && heli_verdict != HeliLandVerdict::Ok {
                    // v0.5.3: NEVER teleport a helicopter onto the ground/road! When a pickup spot
                    // stalls (obstacles/traffic), pick a fresh clear landing spot (open water first
                    // for Sea Sparrow) and smoothly fly & descend there instead!
                    if let Some(fresh) = landing_spot_for(g, me_pos, sea_heli) {
                        viper::log!(
                            "crime-syndicate: delivery {} landing stalled ({heli_verdict:?}) -> relocating smoothly to fresh spot ({:.0}, {:.0}, {:.1})",
                            item.label,
                            fresh.x,
                            fresh.y,
                            fresh.z
                        );
                        d.dest = fresh;
                    } else {
                        viper::log!(
                            "crime-syndicate: delivery {} landing stalled ({heli_verdict:?}) -> retrying smooth descent over ({:.0}, {:.0})",
                            item.label,
                            d.dest.x,
                            d.dest.y
                        );
                    }
                    d.land_watch.reset();
                    d.stage_ms = now;
                    d.last_order_ms = now;
                    order_drive(g, &drv, &v, VehicleClass::Heli, d.item, 0, d.dest, 2.0, &mut d.land_watch, now);
                    return true;
                } else if item.class != VehicleClass::Heli && dist > DELIVERY_ARRIVE_M && (never_moved || held_up) {
                    // The driver can't get through (or the game didn't take the drive order):
                    // cars & boats are set down cleanly near the boss (NEVER helicopters!).
                    let drop = if item.class == VehicleClass::Boat {
                        Some((d.dest, heading_toward(d.dest, me_pos)))
                    } else {
                        near_drop_spot(g, me_pos)
                    };
                    match drop {
                        Some((at, h)) => {
                            let _ = natives::clear_tasks_in_seat(g, &drv);
                            let _ = v.set_position(at);
                            let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                            let _ = v.set_heading(h);
                            // The driver stays at the wheel (moving the vehicle can leave them behind).
                            if drv.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
                                let _ = drv.put_in_vehicle(&v, Seat::Driver);
                            }
                            let why = if never_moved {
                                "the drive order did nothing"
                            } else {
                                "held up"
                            };
                            viper::log!(
                                "crime-syndicate: delivery {} dropped off at ({:.0}, {:.0}) ({why})",
                                item.label,
                                at.x,
                                at.y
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
                    // A car keeps a running order unless live tracking just retargeted it.
                    let moving = item.class == VehicleClass::Car && v.speed().unwrap_or(0.0) > 1.0 && d.last_leg.is_some_and(|l| l.distance(target) < 5.0);
                    if (d.last_order_ms == 0 || now.saturating_sub(d.last_order_ms) >= 4_000) && !moving {
                        if item.class == VehicleClass::Car {
                            d.last_leg = Some(target);
                        }
                        let stop = match item.class {
                            VehicleClass::Boat => 6.0,
                            VehicleClass::Heli => 2.0,
                            _ => 8.0,
                        };
                        let wanted_now = me.wanted_level().unwrap_or(0);
                        order_drive(g, &drv, &v, item.class, d.item, wanted_now, target, stop, &mut d.land_watch, now);
                        d.last_order_ms = now;
                    }
                    return true;
                } else {
                    viper::log!("crime-syndicate: delivery {} drove up to the boss", item.label);
                }
                // v0.5.7: cancel the drive/flight task WITHOUT ejecting the driver/pilot from seat!
                let _ = natives::clear_tasks_in_seat(g, &drv);
                if item.class == VehicleClass::Car {
                    if let Ok(vel) = v.velocity() {
                        if let Some(next) = damp_braking_velocity(vel) {
                            let _ = v.set_velocity(next);
                        }
                    }
                } else {
                    let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                }
                if item.class == VehicleClass::Heli && !sea_heli {
                    let _ = v.set_engine_on(false, true, false);
                }
                secure_vehicle(g, &v, "arrived");
                if core::mem::take(&mut d.drop_off) {
                    for (seat, p) in v.occupants().unwrap_or_default() {
                        if seat != Seat::Driver {
                            let r = p.leave_vehicle(&v);
                            viper::log!("crime-syndicate: bail-out drop-off: {seat:?} {:#x} gets out: {:?}", p.address(), r.map(|_| ()));
                        }
                    }
                }
                d.stage = DeliveryStage::Waiting;
                d.stage_ms = now;
                d.land_watch.reset();
                crate::talk::driver_arrived(g, &mut talk, on, d.driver, item.class, d.started_ms);
                let arr_note = crate::prompt_style(g).ride_arrived_note(&item.label.to_ascii_lowercase(), item.class);
                crate::cs_hint_notify(g, st, crate::HINT_RIDE, &arr_note);
                true
            }
            DeliveryStage::Waiting => {
                let Some(v) = veh else { return false };
                let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
                let seated = drv.as_ref().and_then(|p| p.vehicle().ok().flatten()).is_some_and(|x| x.address() == v.address());
                if !seated {
                    if let Some(dh) = d.driver.take() {
                        crate::talk::cancel_speaker(&mut talk, dh);
                    }
                    secure_vehicle(g, &v, "driver out");
                    d.stage = DeliveryStage::Arrived;
                    d.stage_ms = now;
                    return true;
                }
                // v0.5.1: a parked helicopter stays cleanly grounded (zero velocity, no forward
                // flight task). Only settle vertically if unexpectedly lifted > 4 m above pad.
                if item.class == VehicleClass::Heli {
                    let sea_heli = is_sea_heli_item(d.item);
                    if heli_landed(g, &v, sea_heli) {
                        if v.speed().unwrap_or(0.0) > 0.25 {
                            let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                        }
                    } else if v.position().is_ok_and(|p| p.z - d.dest.z > 4.0) && now.saturating_sub(d.last_order_ms) >= 6_000 {
                        if let Some(p) = &drv {
                            order_drive(g, p, &v, VehicleClass::Heli, d.item, 0, d.dest, 2.0, &mut d.land_watch, now);
                            d.last_order_ms = now;
                        }
                    }
                }
                let dist = v.position().map_or(f32::MAX, |p| p.distance(me_pos));
                // v0.3.12 / v0.5.8: the last line of a request asked as the ride ended (cancelled
                // immediately if driver left the vehicle or is > 30 m away).
                crate::talk::ride_queue_tick(g, &mut talk, on, d.driver, d.vehicle, d.started_ms, now);
                // v0.3.12: trouble by the vehicle (the boss wanted close by, or a fight next to
                // it) for too long and the driver takes off with it.
                if boss_car != Some(v.address()) {
                    if let Some(p) = &drv {
                        if let Some(why) = trouble_near(g, &me, me_pos, &v, p) {
                            if d.trouble_since_ms == 0 || now.saturating_sub(d.trouble_last_ms) > TROUBLE_FORGET_MS {
                                d.trouble_since_ms = now;
                                d.trouble_warned = false;
                                viper::log!("crime-syndicate: trouble by the waiting {}: {why}", item.label);
                            }
                            d.trouble_last_ms = now;
                            let lasted = now.saturating_sub(d.trouble_since_ms);
                            if !d.trouble_warned && lasted >= TROUBLE_WARN_MS {
                                d.trouble_warned = true;
                                crate::talk::driver_trouble(g, &mut talk, on, d.driver, d.started_ms, false);
                            }
                            if lasted >= TROUBLE_LEAVE_MS {
                                viper::log!("crime-syndicate: the {} driver takes off ({why} for {} s)", item.label, lasted / 1000);
                                crate::talk::driver_trouble(g, &mut talk, on, d.driver, d.started_ms, true);
                                flee(g, p, &v, item.class, me_pos);
                                if let Some(b) = d.blip.take() {
                                    let _ = g.remove_blip(b);
                                }
                                notes.push(format!(
                                    "{} took off with your {}: too hot here ({why}). Call it again from the Garage once it's calm.",
                                    crate::talk::driver_name_of(g, d.driver, d.started_ms),
                                    item.label.to_ascii_lowercase()
                                ));
                                d.stage = DeliveryStage::Fled;
                                d.stage_ms = now;
                                return true;
                            }
                        } else if d.trouble_since_ms != 0 && now.saturating_sub(d.trouble_last_ms) > TROUBLE_FORGET_MS {
                            viper::log!("crime-syndicate: trouble by the waiting {} is over", item.label);
                            d.trouble_since_ms = 0;
                        }
                    }
                }
                if !d.greeted && boss_car.is_none() && dist <= crate::talk::GREET_M {
                    d.greeted = true;
                    crate::talk::driver_greet(g, &mut talk, on, d.driver, item.class, d.started_ms);
                }
                // v0.3.8: the driver waits at the wheel for as long as the boss is around (the boss
                // gets in with the enter button: `poll_boarding`), and parks it for them only when
                // the boss has left the area for a minute or after 20 minutes.
                if boss_car == Some(v.address()) {
                    d.gone_since_ms = 0;
                    return true;
                }
                // v0.6.5: Boss boarded a DIFFERENT vehicle (e.g. hopped off a Sea Sparrow onto a
                // Speedboat) -> immediately let the waiting pilot/driver/captain depart cleanly so
                // the new craft never backs into them!
                if should_auto_depart_for_other_vehicle(d.stage, seated, d.boss_took_wheel, v.address(), boss_car) {
                    if let Some(p) = &drv {
                        viper::log!(
                            "crime-syndicate: boss boarded another vehicle -> previous {} driver/pilot auto-departing",
                            item.label
                        );
                        if let Some(dh) = d.driver {
                            crate::talk::cancel_speaker(&mut talk, dh);
                        }
                        flee(g, p, &v, item.class, me_pos);
                        if let Some(b) = d.blip.take() {
                            let _ = g.remove_blip(b);
                        }
                        d.stage = DeliveryStage::Fled;
                        d.stage_ms = now;
                        return true;
                    }
                }
                if !d.hinted && boss_car.is_none() && dist <= BOARD_HELI_M + 6.0 {
                    d.hinted = true;
                    let bh = board_hint(g, item.class);
                    crate::cs_hint_help(g, st, crate::HINT_RIDE, &bh, 6000);
                }
                if boss_car.is_some() || dist > WAIT_AREA_M {
                    if d.gone_since_ms == 0 {
                        d.gone_since_ms = now;
                    }
                } else {
                    d.gone_since_ms = 0;
                }
                let gone = d.gone_since_ms != 0 && dist > WAIT_AREA_M && now.saturating_sub(d.gone_since_ms) > WAIT_GONE_MS;
                if gone || now.saturating_sub(d.stage_ms) > WAIT_MAX_MS {
                    viper::log!("crime-syndicate: {} parked for the boss ({})", item.label, if gone { "boss left the area" } else { "waited 20 minutes" });
                    hand_over(g, &mut talk, d, &v, false, now);
                }
                true
            }
            DeliveryStage::Taxi => {
                let Some(v) = veh else { return false };
                let drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p));
                let in_car = boss_car == Some(v.address());
                let Some(drv) = drv.filter(|_| in_car) else {
                    // v0.3.15: the boss jumped (the bail-out): the pilot flies off out of view.
                    // v0.3.17: everyone aboard wearing a pack (given at the jump call through the
                    // game's own give: `chute`) follows the boss out with the game's exit task;
                    // out of a helicopter in flight the game turns that into its skydive, and the
                    // ped's own movement task opens the canopy and lands. Anyone without a pack
                    // stays aboard and is set down near the boss once the boss is on the ground.
                    if d.bail != Bail::None {
                        crate::talk::ride_over(&mut talk);
                        let Some(p) = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| is_ped_living(p)) else { return true };
                        if d.bail == Bail::Jump {
                            d.bail = Bail::Follow;
                            d.bail_ms = now;
                            d.last_order_ms = 0;
                            d.jumpers.clear();
                            d.opened.clear();
                        }
                        // Over (`false`): on to the drop-off for anyone still aboard, or off.
                        if d.bail == Bail::Follow && follow_boss_out(g, d, &v, now) {
                            return true;
                        }
                        let riders = riders_aboard(&v);
                        if riders == 0 {
                            viper::log!("crime-syndicate: bail-out: the boss is out, the pilot flies off");
                            flee(g, &p, &v, item.class, me_pos);
                            if let Some(b) = d.blip.take() {
                                let _ = g.remove_blip(b);
                            }
                            d.stage = DeliveryStage::Fled;
                            d.stage_ms = now;
                            return true;
                        }
                        if d.bail != Bail::Regroup {
                            viper::log!("crime-syndicate: bail-out: {riders} still aboard without a parachute: the pilot sets them down near the boss after the landing");
                            d.bail = Bail::Regroup;
                            d.bail_ms = now;
                            notes.push(String::from("Your pilot brings the others down near you once you've landed."));
                        }
                        // The boss down and standing: a landing spot near them.
                        let standing = g.player().ok().is_some_and(|m| m.speed().unwrap_or(9.0) < 2.0)
                            && engine::ground_z(Vec3::new(me_pos.x, me_pos.y, me_pos.z + 2.0)).is_some_and(|gz| me_pos.z - gz < 2.5);
                        if standing && now.saturating_sub(d.last_order_ms) >= 5_000 {
                            d.last_order_ms = now;
                            match landing_spot_for(g, me_pos, is_sea_heli_item(d.item)) {
                                Some(spot) => {
                                    viper::log!("crime-syndicate: bail-out: the boss is down; dropping {riders} off at ({:.0}, {:.0})", spot.x, spot.y);
                                    d.dest = spot;
                                    d.bail = Bail::None;
                                    d.drop_off = true;
                                    d.stage = DeliveryStage::Driving;
                                    d.stage_ms = now;
                                    d.taxi_to = None;
                                    d.goal = None;
                                    d.ride_ms = None;
                                    d.land_watch.reset();
                                    let _ = heli_approach_step(g, &p, &v, spot, &mut d.land_watch, now);
                                }
                                None => viper::log!("crime-syndicate: bail-out: no landing spot by the boss yet"),
                            }
                        }
                        return true;
                    }
                    // The boss got out (or the driver is gone): the ride is over. v0.3.12: a
                    // driver still at the wheel stops and waits for orders there — OR drives away
                    // cleanly if we just dropped the boss off at a Semi Blockade Switch Car!
                    crate::talk::ride_over(&mut talk);
                    let seated_drv = d.driver.and_then(|h| g.ped_from_handle(h)).filter(|p| {
                        is_ped_living(p) && p.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address())
                    });
                    if let Some(p) = seated_drv {
                        if d.switch_car_handoff {
                            d.switch_car_handoff = false;
                            viper::log!("crime-syndicate: boss exited for switch car -> old driver pulling away");
                            flee(g, &p, &v, item.class, me_pos);
                            if let Some(b) = d.blip.take() {
                                let _ = g.remove_blip(b);
                            }
                            d.stage = DeliveryStage::Fled;
                            d.stage_ms = now;
                        } else {
                            viper::log!("crime-syndicate: ride: the boss got out, the driver waits");
                            wait_for_orders(g, d, &v, item.class, None, now);
                        }
                    } else {
                        hand_over(g, &mut talk, d, &v, false, now);
                    }
                    return true;
                };
                let Ok(vp) = v.position() else { return true };
                // v0.8.1: Twin Semi-Truck Blockade Switch Car override — while riding in a chauffeured
                // car and Soldier #3's Switch Car is live ahead, ignore normal GPS waypoint, drive
                // straight to the Switch Car, stop right beside it, and let the boss swap cars!
                if item.class == VehicleClass::Car {
                    if let Some((_, sw_pos)) = crate::diversion::active_switch_car_target(g, st) {
                        let d_sw = vp.distance(sw_pos);
                        if !d.switch_car_handoff {
                            d.switch_car_handoff = true;
                            d.taxi_to = Some((sw_pos.x, sw_pos.y));
                            d.last_leg = None;
                            d.last_order_ms = 0;
                            notes.push(String::from("Driver overriding route — heading straight to your Switch Car!"));
                        } else {
                            d.taxi_to = Some((sw_pos.x, sw_pos.y));
                        }
                        if d_sw <= 11.5 {
                            let _ = natives::clear_tasks_in_seat(g, &drv);
                            let _ = natives::vehicle_temp_action(g, &drv, &v, 27, 3_000);
                            let _ = v.set_velocity(Vec3::ZERO);
                            d.full_stop_hold = true;
                            d.taxi_to = None;
                            d.done_wp = g.waypoint();
                            d.stage = DeliveryStage::Waiting;
                            d.stage_ms = now;
                            d.ride_ms = None;
                            notes.push(String::from("Switch car's right beside you — hop in and shake the cops!"));
                            return true;
                        }
                    }
                }
                // v0.3.11 / v0.6.2: a waypoint moved during the ride re-targets immediately (even
                // during `Bail::Climbing | Bail::Jump`!), clears any stale landing/mission task in
                // seat so `HELI_LAND_ON_ARRIVAL` never fights the new course, and notifies the boss.
                if !d.switch_car_handoff {
                    if let (Some(wp), Some(cur)) = (g.waypoint(), d.taxi_to) {
                        if should_retarget_waypoint(wp, cur, d.bail) {
                            viper::log!("crime-syndicate: ride: the waypoint moved to ({:.0}, {:.0}): new course", wp.0, wp.1);
                            d.bail = Bail::None;
                            d.bail_ms = 0;
                            d.goal = None;
                            d.goal_for = None;
                            d.goal_checked_ms = 0;
                            d.taxi_to = Some(wp);
                            d.last_leg = None;
                            d.last_order_ms = 0;
                            d.still_at = None;
                            d.land_watch.reset();
                            d.detour_queue.clear();
                            d.takeoff_climb_z = None;
                            d.takeoff_climb_ms = 0;
                            let _ = natives::clear_tasks_in_seat(g, &drv);
                            notes.push(String::from("Course updated to your new waypoint."));
                        }
                    }
                }
                let Some((tx, ty)) = d.taxi_to else { return true };
                let heli = item.class == VehicleClass::Heli;
                // v0.3.11: small talk on the way.
                if d.ride_ms.is_none() {
                    // v0.3.12: a new trip: the boss may ask the driver to talk a few times.
                    st.chat_asks_left = crate::favours::CHAT_ASKS_PER_RIDE;
                    talk.chat_now = false;
                    talk.asked_said = false;
                }
                let ride_ms = *d.ride_ms.get_or_insert(now);
                let wanted_ride = me.wanted_level().unwrap_or(0);
                let in_chase = crate::talk::is_police_chase(wanted_ride);
                let drv_name = crate::talk::driver_name_of(g, d.driver, d.started_ms);
                // v0.7.0: 4 s TTL on ride prompts/banner so 1 s ticks never flicker the phone's
                // "Pull Over & Stop" banner up & down inside a car! Suppress casual "Ask what's new"
                // while cops are chasing us so the driver reads the room.
                if on && boss_car == Some(v.address()) && d.bail == Bail::None && !in_chase {
                    st.chat_offer = Some((drv_name, now + 4_000));
                } else if in_chase {
                    st.chat_offer = None;
                }
                if boss_car == Some(v.address()) && d.bail == Bail::None {
                    st.ride_stop_offer = Some((item.label, now + 4_000));
                }
                // v0.7.0: detect chase start / escape transitions immediately -> re-order escape
                // driving profile + fire contextual police-chase callout / all-clear relief!
                if in_chase && !d.was_wanted_chase {
                    d.was_wanted_chase = true;
                    d.last_order_ms = 0; // immediately switch to escape speed & ped-ignore flags!
                    crate::talk::ride_chase_callout(g, &mut talk, on, d.driver, d.vehicle, d.started_ms, now);
                } else if !in_chase && d.was_wanted_chase {
                    d.was_wanted_chase = false;
                    d.last_order_ms = 0;
                    crate::talk::ride_chase_clear(g, &mut talk, on, d.driver, d.vehicle, d.started_ms, now);
                }
                let ctx = crate::talk::RideContext {
                    class: item.class,
                    crew: st.soldiers.len(),
                    yacht_via_boat: st.heist.yacht_owned && st.heist.yacht_approach == crate::heist::YachtApproach::Speedboat,
                    yacht_via_heli: st.heist.yacht_owned && st.heist.yacht_approach == crate::heist::YachtApproach::SeaHeli,
                    jet_owned: st.heist.jet_owned,
                    role: Some(specialist_for_garage_item(d.item).role),
                    wanted: wanted_ride,
                };
                // v0.3.12 / v0.5.8 / v0.7.0: suppress casual requests during active police chases
                // (`!in_chase`) so drivers read the room and deliver tense pursuit callouts instead!
                if d.bail != Bail::None {
                    // v0.3.15: no small talk during the bail-out.
                } else if !in_chase
                    && crate::talk::ride_slot_due(&talk, d.started_ms, ride_ms, now)
                    && crate::favours::should_ask(st, ride_ms, d.started_ms ^ now, now)
                {
                    let f = crate::favours::new_favour(st, drv_name, d.driver, d.started_ms ^ now, now);
                    let align_fb = st.alignment;
                    crate::talk::ride_ask(g, &mut talk, on, d.driver, d.vehicle, d.started_ms, crate::favours::ask_lines_live(g, align_fb, &f), now);
                    crate::favours::open(st, f, ride_ms);
                } else {
                    crate::talk::ride_chat(g, &mut talk, on, d.driver, d.vehicle, d.started_ms, ride_ms, &ctx, now);
                }
                // v0.3.15: an ask counts once the driver's line is out.
                if core::mem::take(&mut talk.asked_said) {
                    st.chat_asks_left = st.chat_asks_left.saturating_sub(1);
                    viper::log!("crime-syndicate: the driver answered the ask ({} left this trip)", st.chat_asks_left);
                }
                // v0.3.15: a helicopter goes for its landing spot near the waypoint, or bails out.
                let sea_heli = is_sea_heli_item(d.item);
                if heli {
                    if d.bail != Bail::None {
                        heli_bail_step(g, st, &mut talk, on, d, &v, &drv, vp, now, &mut notes);
                        return true;
                    }
                    let wp_ground = Vec3::new(tx, ty, resolve_ground_z(g, tx, ty, vp.z) - 0.4);
                    let flat = |a: Vec3, b: Vec3| sqrt_f32((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y));
                    let to_wp = flat(vp, wp_ground);
                    if let Some(goal) = d.goal {
                        // v0.5.6: once within 55 m capture range, lock the chosen landing spot
                        // (never re-search & orbit!).
                        if !sea_heli && flat(vp, goal) > HELI_OVER_SPOT_M && now.saturating_sub(d.goal_checked_ms) >= 5_000 {
                            d.goal_checked_ms = now;
                            if !landing_spot_still_clear(g, goal, &v) {
                                viper::log!("crime-syndicate: ride: the landing spot at ({:.0}, {:.0}) is no longer clear: looking again", goal.x, goal.y);
                                d.goal = None;
                                d.land_watch.reset();
                            }
                        }
                    }
                    if let Some(goal) = d.goal {
                        if !heli_landed(g, &v, sea_heli) {
                            let d_flat = flat(vp, goal);
                            let verdict = d.land_watch.check(d_flat, vp.z, goal.z, now, HELI_TAXI_STALL_MS, HELI_TAXI_LAND_MAX_MS);
                            if verdict != HeliLandVerdict::Ok {
                                let reason = format!(
                                    "landing {:?} over ({:.0}, {:.0}) (flat {d_flat:.1} m, over {:.1} m, elapsed {} s)",
                                    verdict,
                                    goal.x,
                                    goal.y,
                                    vp.z - goal.z,
                                    now.saturating_sub(d.land_watch.started_ms) / 1000
                                );
                                start_heli_bail(g, st, &mut talk, on, d, &v, &drv, vp, now, &mut notes, &reason);
                                return true;
                            }
                        }
                    }
                    if d.goal.is_none() && to_wp <= HELI_GOAL_SEARCH_M {
                        if let Some(p) = landing_spot_near_for(g, wp_ground, &v, sea_heli) {
                            viper::log!(
                                "crime-syndicate: ride: landing spot {:.0} m from the waypoint at ({:.0}, {:.0}, {:.1})",
                                flat(p, wp_ground),
                                p.x,
                                p.y,
                                p.z
                            );
                            d.goal = Some(p);
                            d.goal_for = Some((tx, ty));
                            d.goal_checked_ms = now;
                            d.last_order_ms = 0;
                            d.land_watch.reset();
                        } else if to_wp <= HELI_BAIL_DECIDE_M {
                            start_heli_bail(
                                g,
                                st,
                                &mut talk,
                                on,
                                d,
                                &v,
                                &drv,
                                vp,
                                now,
                                &mut notes,
                                &format!("no safe landing spot within {HELI_GOAL_M} m of the waypoint"),
                            );
                            return true;
                        }
                    }
                }
                let boat = item.class == VehicleClass::Boat;
                let target = match d.goal {
                    Some(goal) if heli || boat => goal,
                    _ => Vec3::new(tx, ty, vp.z),
                };
                // Down and staying down for a few seconds (still settling, it is not landed).
                let speed_now = v.speed().unwrap_or(0.0);
                if heli {
                    let down_now = heli_landed(g, &v, sea_heli);
                    match (down_now, d.still_at) {
                        (true, None) => d.still_at = Some((vp, now)),
                        (false, _) => d.still_at = None,
                        _ => {}
                    }
                } else if !boat {
                    // v0.3.18: track how long a car has been standing still so a dropped highway
                    // drive task is re-issued promptly instead of sitting dead in a lane.
                    if speed_now < 1.0 {
                        if d.still_at.is_none() {
                            d.still_at = Some((vp, now));
                        }
                    } else if speed_now >= 1.5 {
                        d.still_at = None;
                    }
                }
                let landed = !heli || d.still_at.is_some_and(|(_, t)| now.saturating_sub(t) >= HELI_SETTLE_MS);
                let reach = if heli && d.goal.is_some() {
                    30.0
                } else if heli {
                    HELI_TAXI_ARRIVE_M
                } else if boat && d.goal.is_some() {
                    35.0
                } else if boat {
                    BOAT_TAXI_ARRIVE_M
                } else {
                    TAXI_ARRIVE_M
                };
                // A car also arrives at the road node nearest the waypoint (an off-road waypoint).
                let at_goal = !heli && !boat && d.last_leg.is_some_and(|l| (l.x - tx).abs() + (l.y - ty).abs() < 120.0 && l.distance(vp) <= TAXI_ARRIVE_M);
                if (vp.distance(target) <= reach || at_goal) && landed {
                    viper::log!("crime-syndicate: ride arrived; the driver waits for orders");
                    crate::talk::ride_over(&mut talk);
                    crate::talk::driver_taxi(g, &mut talk, on, d.driver, d.started_ms, true);
                    // v0.3.12: the driver stays at the wheel awaiting orders (they used to get out
                    // at once): set a new waypoint and they take you on, or get out and they wait
                    // here, and leave if there's trouble here for too long.
                    crate::cs_hint_notify(g, st, crate::HINT_RIDE, "At your waypoint. Set a new one to go on.");
                    wait_for_orders(g, d, &v, item.class, Some((tx, ty)), now);
                    let _ = natives::clear_tasks_in_seat(g, &drv);
                    let _ = v.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                    if item.class == VehicleClass::Heli && !sea_heli {
                        let _ = v.set_engine_on(false, true, false);
                    }
                    return true;
                }
                let car_stopped_ms = if !heli && !boat {
                    d.still_at.map_or(0, |(_, t)| now.saturating_sub(t))
                } else {
                    0
                };
                let near_leg = d.last_leg.is_some_and(|l| l.distance(vp) < TAXI_LEG_REORDER_M);
                // The trip goes in legs, each ending on a road node towards the waypoint, and the
                // driver follows the road network to it (the GPS way), never cross-country.
                let leg = if heli {
                    // v0.3.15: to the landing spot once there is one; before that over the
                    // waypoint, high (no landing on the waypoint itself).
                    match d.goal {
                        Some(goal) => goal,
                        None => {
                            let gz = engine::terrain_height(tx, ty).unwrap_or(vp.z).max(0.0);
                            Vec3::new(tx, ty, gz + HELI_CRUISE_UP_M)
                        }
                    }
                } else if boat {
                    // v0.3.15 / v0.8.0: legs over water to the open water nearest the active GPS
                    // waypoint, refreshed immediately whenever the waypoint moves or every 5 s!
                    let goal = *d.goal.get_or_insert_with(|| {
                        let w = water_near(
                            g,
                            Vec3::new(tx, ty, vp.z),
                            &[0.0, 20.0, 40.0, 80.0, 140.0, 220.0, 320.0, 450.0],
                        )
                        .unwrap_or(Vec3::new(tx, ty, vp.z));
                        viper::log!(
                            "crime-syndicate: boat ride ends on the water at ({:.0}, {:.0}), {:.0} m from the waypoint",
                            w.x,
                            w.y,
                            w.distance(Vec3::new(tx, ty, w.z))
                        );
                        w
                    });
                    let due = d.last_order_ms == 0 || now.saturating_sub(d.last_order_ms) >= 5_000;
                    match d.last_leg.filter(|l| !due && l.distance(vp) > TAXI_LEG_REORDER_M) {
                        Some(l) => l,
                        None => {
                            let stood = d.last_order_ms != 0 && speed_now < 1.2;
                            let avoid = d.last_leg.filter(|_| stood).map(|l| heading_toward(vp, l));
                            if avoid.is_some() {
                                viper::log!("crime-syndicate: boat ride: stood still on its leg: a detour");
                            }
                            let l = boat_leg(g, vp, goal, &v, avoid)
                                .or_else(|| boat_leg(g, vp, goal, &v, None))
                                .unwrap_or(goal);
                            if d.last_leg.is_none_or(|o| o.distance(l) > 5.0) {
                                viper::log!(
                                    "crime-syndicate: boat ride leg to ({:.0}, {:.0}) (goal {:.0} m off)",
                                    l.x,
                                    l.y,
                                    l.distance(goal)
                                );
                            }
                            l
                        }
                    }
                } else {
                    // v0.3.11 / v0.3.18: prefer the destination road node so RAGE's road-graph GPS
                    // follows highways & bridges cleanly around curves and water; fall back to
                    // intermediate `taxi_leg` only when the destination roads aren't loaded yet or
                    // when the driver has stalled repeatedly on the direct route (`stand_orders >= 3`).
                    let use_subleg = d.stand_orders >= 3;
                    if use_subleg {
                        taxi_leg(g, vp, target)
                    } else {
                        match d.last_leg.filter(|l| (l.x - tx).abs() + (l.y - ty).abs() < 60.0) {
                            Some(goal) => goal,
                            None => match natives::road_node_near(g, Vec3::new(tx, ty, resolve_ground_z(g, tx, ty, vp.z))) {
                                Some((n, _)) => n,
                                None => match d.last_leg.filter(|l| l.distance(vp) >= TAXI_LEG_REORDER_M && car_stopped_ms < 6_000) {
                                    Some(cur) => cur,
                                    None => taxi_leg(g, vp, target),
                                },
                            },
                        }
                    }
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
                if TAXI_TEST_HOLD.load(core::sync::atomic::Ordering::Relaxed) {
                    return true;
                }
                // A car keeps its current leg while moving, chains smoothly at 110 m before the
                // leg end, and re-orders promptly if standing still >= 6 s (dropped highway task).
                let again = if heli {
                    now.saturating_sub(d.last_order_ms) >= HELI_APPROACH_ORDER_MS
                } else if boat {
                    now.saturating_sub(d.last_order_ms) >= 5_000
                } else {
                    car_stopped_ms >= 6_000 && now.saturating_sub(d.last_order_ms) >= 6_000
                };
                let new_leg = d.last_leg.is_none_or(|l| l.distance(leg) > 5.0);
                // v0.3.12 / v0.3.18: track consecutive standing orders. Only use the "drive
                // straight to nearest road node" off-road nudge when ACTUALLY off-road (beach,
                // lawn) — never on a highway where the nearest node can be behind or across the
                // median! On a road/highway, use unstuck driving flags on the forward leg instead.
                if !heli && !boat && again && speed_now < 1.0 {
                    d.stand_orders = d.stand_orders.saturating_add(1);
                } else if speed_now > 3.0 {
                    d.stand_orders = 0;
                }
                if !heli && !boat && again && d.stand_orders % 2 == 1 && natives::on_road(g, vp) == Some(false) {
                    if let Some((node, _)) = natives::road_node_near(g, vp).filter(|(n, _)| n.distance(vp) > 4.0) {
                        natives::keep_calm(g, &drv);
                        viper::log!(
                            "crime-syndicate: ride: off-road car stood still at ({:.0}, {:.0}): straight to road node ({:.0}, {:.0}), {:.0} m",
                            vp.x, vp.y, node.x, node.y, node.distance(vp)
                        );
                        let _ = drv.drive_to(&v, node, 8.0, DrivingStyle::NORMAL, 3.0);
                        d.last_order_ms = now;
                        return true;
                    }
                }
                if d.last_order_ms == 0 || (near_leg && new_leg) || again || (new_leg && !heli) {
                    natives::keep_calm(g, &drv);
                    if !heli || new_leg || now.saturating_sub(d.last_order_ms) >= 15_000 {
                        viper::log!(
                        "crime-syndicate: ride order at ({:.0}, {:.0}) heading {:.0} speed {:.1}: leg to ({:.0}, {:.0}), waypoint ({:.0}, {:.0}) {:.0} m",
                        vp.x, vp.y, v.heading().unwrap_or(0.0), speed_now, leg.x, leg.y, tx, ty, vp.distance(target)
                        );
                    }
                    if heli {
                        let _ = v.set_engine_on(true, true, false);
                        // v0.5.1 / v0.6.2: vertical takeoff climb ONLY when lifting off from the
                        // ground/pad (`vp.z - ground < 10.0 m`) or finishing an already-started
                        // climb — never when already airborne mid-flight (`>= 10 m AGL`)!
                        if d.goal.is_none() {
                            let ground = engine::terrain_height(vp.x, vp.y).unwrap_or(vp.z).max(0.0);
                            let timed_out = d.takeoff_climb_ms != 0 && now.saturating_sub(d.takeoff_climb_ms) >= 12_000;
                            let climb = if timed_out || (d.takeoff_climb_z.is_none() && vp.z - ground >= 10.0) {
                                None
                            } else {
                                heli_takeoff_climb_target(vp, ground, d.takeoff_climb_z)
                            };
                            if let Some(cz) = climb {
                                if d.takeoff_climb_z.is_none() {
                                    d.takeoff_climb_ms = now;
                                    viper::log!(
                                        "crime-syndicate: heli vertical takeoff climb to z={cz:.0} (agl={:.0} m) before cruise",
                                        vp.z - ground
                                    );
                                }
                                d.takeoff_climb_z = Some(cz);
                                natives::heli_fly_alt(g, &drv, &v, Vec3::new(vp.x, vp.y, cz), 14.0, 0);
                                d.last_order_ms = now;
                                return true;
                            }
                            d.takeoff_climb_z = None;
                            d.takeoff_climb_ms = 0;
                        }
                        let wanted = me.wanted_level().unwrap_or(0);
                        // Pop reached detour waypoints sequentially before planning/landing.
                        while let Some(&wp) = d.detour_queue.first() {
                            if dist2d(vp.x, vp.y, wp.x, wp.y) <= NO_FLY_WAYPOINT_REACH_M {
                                d.detour_queue.remove(0);
                            } else {
                                break;
                            }
                        }
                        if d.detour_queue.is_empty() {
                            let final_dest = d.goal.unwrap_or(Vec3::new(tx, ty, vp.z));
                            if let Some((wps, zone)) = heli_plan_no_fly_detours(vp, final_dest, wanted) {
                                viper::log!(
                                    "crime-syndicate: heli detouring around {zone} via {} waypoint(s): {:?}",
                                    wps.len(),
                                    wps.iter().map(|p| (p.x as i32, p.y as i32)).collect::<Vec<_>>()
                                );
                                d.detour_queue = wps;
                            }
                        }
                        if let Some(&detour) = d.detour_queue.first() {
                            let gz = engine::terrain_height(detour.x, detour.y).unwrap_or(vp.z).max(0.0);
                            let air = Vec3::new(detour.x, detour.y, (gz + HELI_CRUISE_UP_M).max(vp.z));
                            natives::heli_fly(g, &drv, &v, air, 32.0);
                            d.last_order_ms = now;
                            d.last_leg = Some(air);
                            return true;
                        }
                    }
                    if heli && d.goal.is_none() {
                        natives::heli_fly(g, &drv, &v, leg, if wanted_ride > 0 { 40.0 } else { 32.0 });
                    } else if !heli && !boat && d.stand_orders >= 2 {
                        // Stood twice on a road/highway: route around any stuck car or frozen light.
                        let prof = driver_profile_for(d.item, wanted_ride);
                        let flags = if wanted_ride > 0 { natives::ROAD_DRIVING_ESCAPE } else { natives::ROAD_DRIVING_UNSTUCK };
                        viper::log!("crime-syndicate: ride: highway/road stall recovery (stand_orders={}), re-issuing with unstuck/escape flags", d.stand_orders);
                        natives::configure_driver(g, &drv, 1.0, prof.aggressiveness, prof.racing_mod);
                        let _ = natives::drive_on_roads_flags(g, &drv, &v, leg, prof.speed_mps, 8.0, flags);
                    } else {
                        order_drive(g, &drv, &v, item.class, d.item, wanted_ride, leg, 8.0, &mut d.land_watch, now);
                    }
                    d.last_order_ms = now;
                    d.last_leg = Some(leg);
                }
                true
            }
            DeliveryStage::Skipping => {
                let Some(v) = veh else {
                    if d.faded {
                        natives::fade_in(g, SKIP_FADE_IN_MS);
                    }
                    return false;
                };
                let Some((x, y, high)) = d.skip_to else { return false };
                if d.jump_at_ms != 0 {
                    // Still fading out: the jump comes from its timer.
                    return true;
                }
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
                        if core::mem::take(&mut d.faded) {
                            natives::fade_in(g, SKIP_FADE_IN_MS);
                        }
                        notes.push(String::from("You're at your waypoint."));
                        let drv_seated = d
                            .driver
                            .and_then(|h| g.ped_from_handle(h))
                            .and_then(|p| p.vehicle().ok().flatten().map(|x| x.address()))
                            == Some(v.address());
                        if drv_seated && boss_car == Some(v.address()) {
                            crate::talk::driver_taxi(g, &mut talk, on, d.driver, d.started_ms, true);
                            hand_over(g, &mut talk, d, &v, false, now);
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
            DeliveryStage::Fled => {
                // Gone for good once far off or after a while (it is the gang's; called again
                // from the Garage, a new one comes).
                // v0.3.15: a helicopter flies on until well out of view.
                let forget_m = if item.class == VehicleClass::Heli { 700.0 } else { FLED_FORGET_M };
                let far = veh.as_ref().and_then(|v| v.position().ok()).is_none_or(|p| p.distance(me_pos) > forget_m);
                if far || now.saturating_sub(d.stage_ms) > FLED_FORGET_MS {
                    viper::log!("crime-syndicate: the {} that took off is gone", item.label);
                    forget_delivery(g, d, boss_car);
                    return false;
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
                            natives::stop_calm(g, &p);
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
    // A gang boat right by the boss on foot (or swimming): the enter button boards it
    // (`poll_boat_boarding`).
    let near_boat = if boss_car.is_none() {
        deliveries
            .iter()
            .filter(|d| matches!(GARAGE[d.item].class, VehicleClass::Boat | VehicleClass::Seaplane))
            .filter(|d| matches!(d.stage, DeliveryStage::Waiting | DeliveryStage::Arrived | DeliveryStage::Parked))
            .filter_map(|d| d.vehicle)
            .find(|h| {
                g.vehicle_from_handle(*h)
                    .and_then(|v| v.position().ok())
                    .is_some_and(|p| p.distance(me_pos) <= BOAT_BOARD_M)
            })
    } else {
        None
    };
    // v0.3.8: a vehicle whose driver waits at the wheel, right by the boss on foot: the enter
    // button seats the boss as a passenger (`poll_boat_boarding`), never the game's own entry,
    // which pulls the driver out of the seat.
    // v0.3.11: also a car or boat still pulling up, or one whose ride just ended, while its
    // driver is at the wheel (the game's own entry pulled the driver out of those: a boat's
    // driver, and Lucia's entry).
    // v0.5.1: protect ALL syndicate vehicles (2-seaters, 4-seaters, choppers, boats, planes,
    // Manager SUV) whenever a living friendly driver/pilot sits in Seat::Driver so Enter Vehicle
    // ALWAYS seats the player in a passenger seat and NEVER drags out the driver/pilot!
    let near_ride = if boss_car.is_none() {
        deliveries
            .iter()
            .filter(|d| matches!(d.stage, DeliveryStage::Waiting | DeliveryStage::Driving | DeliveryStage::Arrived | DeliveryStage::Parked))
            .filter(|d| {
                let (Some(vh), Some(dh)) = (d.vehicle, d.driver) else { return false };
                let (Some(v), Some(drv)) = (g.vehicle_from_handle(vh), g.ped_from_handle(dh)) else { return false };
                is_ped_living(&drv) && drv.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address())
            })
            .filter_map(|d| {
                let reach = match GARAGE[d.item].class {
                    VehicleClass::Heli | VehicleClass::Plane | VehicleClass::Seaplane => BOARD_HELI_M,
                    VehicleClass::Boat => BOAT_BOARD_M,
                    VehicleClass::Car => BOARD_CAR_M + 1.5,
                };
                let h = d.vehicle?;
                let p = g.vehicle_from_handle(h)?.position().ok()?;
                (p.distance(me_pos) <= reach).then_some(h)
            })
            .next()
            .or_else(|| {
                // v0.5.0: also intercept Enter Vehicle near the cruising Manager Luxury SUV so
                // Jason/Lucia climb cleanly into the open rear cabin seat instead of jacking the driver!
                let mt = st.meeting.as_ref()?;
                if !matches!(
                    mt.stage,
                    crate::heist::MeetingStage::Approaching | crate::heist::MeetingStage::WaitingForBoss
                ) {
                    return None;
                }
                let (vh, dh) = (mt.vehicle?, mt.driver?);
                let (v, drv) = (g.vehicle_from_handle(vh)?, g.ped_from_handle(dh)?);
                if !is_ped_living(&drv) || !drv.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address()) {
                    return None;
                }
                let p = v.position().ok()?;
                (p.distance(me_pos) <= BOARD_CAR_M + 2.0).then_some(vh)
            })
    } else {
        None
    };
    if near_boat.is_some() && near_ride.is_none() && st.boat_near.is_none() {
        // v0.3.15: why a waiting boat by the boss is not boarded as a passenger (log only).
        for d in deliveries.iter().filter(|d| Some(d.vehicle) == Some(near_boat)) {
            let drv_in = d.driver.and_then(|h| g.ped_from_handle(h)).map(|p| (is_ped_living(&p), p.vehicle().ok().flatten().map(|x| x.address())));
            let veh = d.vehicle.and_then(|h| g.vehicle_from_handle(h)).map(|v| (v.address(), v.position().ok().map(|p| p.distance(me_pos))));
            viper::log!("crime-syndicate: boat by the boss but no passenger boarding: stage {:?}, driver (living, in) {drv_in:?}, boat (addr, dist) {veh:?}", d.stage);
        }
    }
    let near_boat = near_boat.filter(|h| Some(*h) != near_ride);
    if near_boat.is_some() && st.boat_near.is_none() {
        let bh = crate::prompt_style(g).boat_board_hint();
        crate::cs_hint_help(g, st, crate::HINT_BOAT, &bh, 5000);
    }
    st.boat_near = near_boat;
    st.ride_near = near_ride;
    st.deliveries = deliveries;
    st.talk = talk;
    for n in notes {
        crate::cs_notify_ambient(g, st, &n);
    }
}

/// v0.5.2: pure helper deciding whether per-frame `INPUT_ENTER` lockout should be active beside
/// an occupied syndicate vehicle (Manager SUV or any chauffeured/piloted garage ride).
pub(crate) fn should_lockout_enter(
    boss_on_foot: bool,
    dist_m: f32,
    reach_m: f32,
    veh_speed_mps: f32,
    driver_alive_in_seat: bool,
    has_free_passenger_seat: bool,
) -> bool {
    boss_on_foot
        && driver_alive_in_seat
        && has_free_passenger_seat
        && dist_m <= reach_m
        && veh_speed_mps <= 7.0
}

/// v0.5.2: live per-frame check finding any occupied syndicate vehicle (Manager Luxury SUV or
/// chauffeured/piloted Garage car/2-seater/chopper/boat/plane) within boarding reach of the
/// player on foot with at least one free passenger seat.
fn find_near_occupied_ride(g: &Game<'_>, st: &ModState, me_pos: Vec3) -> Option<(ScriptHandle, bool, bool, &'static str)> {
    // 1. Check active Manager Luxury SUV first (highest priority for Heist Briefing).
    if let Some(ref mt) = st.meeting {
        if matches!(
            mt.stage,
            crate::heist::MeetingStage::Approaching
                | crate::heist::MeetingStage::WaitingForBoss
                | crate::heist::MeetingStage::Cruising
        ) {
            if let (Some(vh), Some(dh)) = (mt.vehicle, mt.driver) {
                if let (Some(v), Some(drv)) = (g.vehicle_from_handle(vh), g.ped_from_handle(dh)) {
                    let drv_in = is_ped_living(&drv)
                        && drv.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
                    if drv_in {
                        protect_driver_from_jack(&drv, true);
                    }
                    let dist = v.position().map_or(f32::MAX, |p| p.distance(me_pos));
                    let spd = v.speed().unwrap_or(0.0);
                    let free_seat = pick_boss_passenger_seat(rideable_seats(&v), true, false, |s| {
                        v.is_seat_free(s).unwrap_or(false)
                    })
                    .is_some();
                    if should_lockout_enter(true, dist, 9.5, spd, drv_in, free_seat) {
                        return Some((vh, true, true, "Manager SUV"));
                    }
                }
            }
        }
    }
    // 2. Check ALL occupied syndicate Garage deliveries across every active stage (including Taxi!)
    //    and pick the CLOSEST qualifying vehicle to the player.
    let mut best: Option<(f32, ScriptHandle, bool, &'static str)> = None;
    for d in &st.deliveries {
        if d.boss_took_wheel {
            continue;
        }
        if !matches!(
            d.stage,
            DeliveryStage::Waiting
                | DeliveryStage::Driving
                | DeliveryStage::Taxi
                | DeliveryStage::Arrived
                | DeliveryStage::Parked
        ) {
            continue;
        }
        let (Some(vh), Some(dh)) = (d.vehicle, d.driver) else { continue };
        let (Some(v), Some(drv)) = (g.vehicle_from_handle(vh), g.ped_from_handle(dh)) else { continue };
        let drv_in = is_ped_living(&drv)
            && drv.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
        if drv_in {
            protect_driver_from_jack(&drv, true);
        }
        let reach = match GARAGE[d.item].class {
            VehicleClass::Heli | VehicleClass::Plane | VehicleClass::Seaplane => 12.5,
            VehicleClass::Boat => BOAT_BOARD_M,
            VehicleClass::Car => 9.5,
        };
        let dist = v.position().map_or(f32::MAX, |p| p.distance(me_pos));
        let spd = v.speed().unwrap_or(0.0);
        let is_sea_heli = is_sea_heli_item(d.item);
        let n_seats = rideable_seats(&v);
        let free_seat = pick_boss_passenger_seat(n_seats, false, is_sea_heli, |s| {
            v.is_seat_free(s).unwrap_or(false)
        })
        .is_some();
        if should_lockout_enter(true, dist, reach, spd, drv_in, free_seat) {
            // v0.8.1: Restore Hold Triangle/Y (`>= 480 ms`) to take over driving on ALL Garage
            // vehicles (including 2-seaters & Sea Sparrow!), while short tap boards peacefully as
            // passenger (`PED_CFG_NO_JACK = 3` guarantees zero carjacking!).
            let instant_passenger = false;
            if best.map_or(true, |(bd, _, _, _)| dist < bd) {
                best = Some((dist, vh, instant_passenger, GARAGE[d.item].label));
            }
        }
    }
    // v0.7.1 / v1.0.0-beta.11: Include BOTH the live Prison Break Strike SUV (while waiting for
    // Boss at initial pickup or post-op Wild Hog pickup!) AND the Extraction Chopper so pressing
    // Triangle/Y/F ALWAYS triggers animated passenger entry instead of bouncing off NO_JACK!
    if let Some(ref sc) = st.prison_break_scene {
        if sc.suv_waiting_for_boss {
            if let (Some(vh), Some(dh)) = (sc.suv, sc.suv_driver) {
                if let Some(v) = g.vehicle_from_handle(vh) {
                    let drv_in = g
                        .ped_from_handle(dh)
                        .is_some_and(|p| is_ped_living(&p) && p.vehicle().ok().flatten().is_some_and(|pv| pv.address() == v.address()));
                    if drv_in {
                        if let Some(p) = g.ped_from_handle(dh) {
                            protect_driver_from_jack(&p, true);
                        }
                        let dist = v.position().map_or(f32::MAX, |p| p.distance(me_pos));
                        let spd = v.speed().unwrap_or(0.0);
                        let free_seat = pick_boss_passenger_seat(rideable_seats(&v), false, false, |s| {
                            v.is_seat_free(s).unwrap_or(false)
                        })
                        .is_some();
                        if should_lockout_enter(true, dist, 9.5, spd, true, free_seat) {
                            if best.map_or(true, |(bd, _, _, _)| dist < bd) {
                                best = Some((dist, vh, true, "Strike Team SUV"));
                            }
                        }
                    }
                }
            }
        }
        if let (Some(vh), Some(ph)) = (sc.heli, sc.pilot) {
            if let Some(v) = g.vehicle_from_handle(vh) {
                let drv_in = g
                    .ped_from_handle(ph)
                    .is_some_and(|p| is_ped_living(&p) && p.vehicle().ok().flatten().is_some_and(|pv| pv.address() == v.address()));
                if drv_in {
                    if let Some(p) = g.ped_from_handle(ph) {
                        protect_driver_from_jack(&p, true);
                    }
                    let dist = v.position().map_or(f32::MAX, |p| p.distance(me_pos));
                    let spd = v.speed().unwrap_or(0.0);
                    let free_seat = v.is_seat_free(Seat::Passenger(0)).unwrap_or(true);
                    if should_lockout_enter(true, dist, 12.5, spd, true, free_seat) {
                        if best.map_or(true, |(bd, _, _, _)| dist < bd) {
                            best = Some((dist, vh, true, "Extraction Chopper"));
                        }
                    }
                }
            }
        }
    }
    // 4. v1.0.0-beta.23: Include BOTH the Skyfall Part 2 Pickup SUV (so pressing Triangle/Y/F
    //    cleanly boards Jason into the backseat instead of bouncing off driver NO_JACK!) AND the
    //    Skyfall Private Jet (`Nimbus`) for animated boarding into Rear Passenger Cabin!
    if let Some(ref sc) = st.skyfall_kidnap {
        if sc.pickup_settled && !sc.pickup_boarded {
            if let (Some(sh), Some(dh)) = (sc.pickup_suv, sc.pickup_driver) {
                if let Some(v) = g.vehicle_from_handle(sh) {
                    let drv_in = g
                        .ped_from_handle(dh)
                        .is_some_and(|p| is_ped_living(&p) && p.vehicle().ok().flatten().is_some_and(|pv| pv.address() == v.address()));
                    if drv_in {
                        if let Some(p) = g.ped_from_handle(dh) {
                            protect_driver_from_jack(&p, true);
                        }
                        let dist = v.position().map_or(f32::MAX, |p| p.distance(me_pos));
                        let spd = v.speed().unwrap_or(0.0);
                        let free_seat = pick_boss_passenger_seat(rideable_seats(&v), false, false, |s| {
                            v.is_seat_free(s).unwrap_or(false)
                        })
                        .is_some();
                        if should_lockout_enter(true, dist, 9.5, spd, true, free_seat) {
                            if best.map_or(true, |(bd, _, _, _)| dist < bd) {
                                best = Some((dist, sh, true, "Skyfall Pickup SUV"));
                            }
                        }
                    }
                }
            }
        }
        if sc.jet_settled && !sc.jet_detonated {
            if let (Some(jh), Some(ph)) = (sc.jet, sc.pilot) {
                if let Some(v) = g.vehicle_from_handle(jh) {
                    let drv_in = g
                        .ped_from_handle(ph)
                        .is_some_and(|p| is_ped_living(&p) && p.vehicle().ok().flatten().is_some_and(|pv| pv.address() == v.address()));
                    if drv_in {
                        if let Some(p) = g.ped_from_handle(ph) {
                            protect_driver_from_jack(&p, true);
                        }
                        let dist = v.position().map_or(f32::MAX, |p| p.distance(me_pos));
                        let spd = v.speed().unwrap_or(0.0);
                        let cabin_seat = crate::skyfall::boss_cabin_seat(v.passenger_seats().unwrap_or(4) as usize);
                        let free_seat = v.is_seat_free(cabin_seat).unwrap_or(true);
                        if should_lockout_enter(true, dist, 14.0, spd, true, free_seat) {
                            if best.map_or(true, |(bd, _, _, _)| dist < bd) {
                                best = Some((dist, jh, true, "Syndicate Private Jet"));
                            }
                        }
                    }
                }
            }
        }
    }
    best.map(|(_, vh, instant, lbl)| (vh, false, instant, lbl))
}

/// v0.6.3: Returns `true` when the local player ped actively owns the gameplay controller (`PAD_ONE`),
/// and `false` whenever GTA VI's built-in Photo Mode / Photo Studio, Pause Menu, Map, or any
/// frontend UI has taken ownership of pad input (same verified Scarlett 1.0.2.1 check used by VIper's
/// KBM mod). Falls back to `true` on unknown game builds (other layers still protect).
pub(crate) fn player_owns_gameplay_pad(me: &Ped<'_>) -> bool {
    const SCARLETT_1021_TS: u32 = 0x6af7_83d4;
    const GAMEPLAY_PAD_OF_PED_RVA: u32 = 0x0507_18B0;
    const PAD_ONE_RVA: u32 = 0x0AB7_78D0;
    if viper_rt::link::game_timestamp() != SCARLETT_1021_TS {
        return true;
    }
    let ped_addr = me.address();
    if ped_addr == 0 {
        return false;
    }
    // SAFETY: verified Scarlett 1.0.2.1 `GameplayPadOfPed(CPed*, u8) -> CPad*`.
    unsafe {
        let f: extern "system" fn(usize, u8) -> usize =
            core::mem::transmute(viper_rt::link::game_addr(GAMEPLAY_PAD_OF_PED_RVA));
        f(ped_addr, 1) == viper_rt::link::game_addr(PAD_ONE_RVA)
    }
}

/// v0.6.3: Pure, unit-tested 5-layer gate deciding whether raw gameplay gamepad intercepts (such as
/// Triangle/Y passenger boarding, ride prompts, or menu chords) are allowed to fire.
/// Returns `false` in GTA VI Photo Mode / Photo Studio, Pause Menu, Map (`!owns_gameplay_pad`),
/// VIper Photo Mode / script cameras (`cameras_rendering`), cutscenes (`cutscene_active`),
/// any open VIper mod menu (`menu_blocking`), or open 3D/Stock Phone (`phone_rendering`).
pub(crate) fn gameplay_pad_input_allowed(
    owns_gameplay_pad: bool,
    cameras_rendering: bool,
    cutscene_active: bool,
    menu_blocking: bool,
    phone_rendering: bool,
) -> bool {
    owns_gameplay_pad && !cameras_rendering && !cutscene_active && !menu_blocking && !phone_rendering
}

/// Live 5-layer Photo Mode / Pause Menu / Script Camera / Cutscene / Menu / Phone guard.
pub(crate) fn is_gameplay_pad_allowed(g: &Game<'_>, me: &Ped<'_>, now: u64) -> bool {
    gameplay_pad_input_allowed(
        player_owns_gameplay_pad(me),
        g.cameras_rendering(),
        g.cutscene_active(),
        viper_rt::bus::any_menu_blocking(now),
        viper_rt::surface::is_phone_rendering(now),
    )
}

/// v0.8.1: Pure decision for short-tap vs hold Triangle/Y while riding as a passenger inside a
/// Syndicate vehicle (short tap < 480 ms = exit cleanly; hold >= 480 ms = take over driving!).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PassengerTriangleAction {
    Wait,
    ExitVehicle,
    TakeOverWheel,
}

/// v1.0.0-beta.27: Pure real-door-open boarding watchdog — NEVER teleports Jason at 350 ms!
/// Lets GTA VI's native `TASK_ENTER_VEHICLE` walk-to-door + grab-handle + open-door + climb-in
/// animation play out completely! Only falls back if genuinely stuck (`>= 5.5 s` with inactive
/// task, or `7.0 s` absolute safety cap; `1.2 s` kept ONLY for closed-canopy Lazer `Seat::Driver`).
pub(crate) fn should_fallback_pending_board(
    elapsed_ms: u64,
    enter_task_active: bool,
    is_driver_seat: bool,
) -> bool {
    if is_driver_seat {
        return elapsed_ms >= 1_200;
    }
    if elapsed_ms >= 2_500 && !enter_task_active {
        return true;
    }
    elapsed_ms >= 7_000
}

pub(crate) fn passenger_hold_decision(down: bool, held_ms: u64, threshold_ms: u64) -> PassengerTriangleAction {
    if down && held_ms >= threshold_ms {
        PassengerTriangleAction::TakeOverWheel
    } else if !down {
        PassengerTriangleAction::ExitVehicle
    } else {
        PassengerTriangleAction::Wait
    }
}

/// v0.5.2: runs EVERY FRAME (`g.every(0, ...)`) to disable `INPUT_ENTER` whenever the player is on
/// foot beside an occupied Manager SUV or syndicate ride — preventing GTA VI's native carjacking
/// `CTaskEnterVehicle` from EVER starting — while reading physical `Triangle/Y` / `F` directly to
/// board the open rear/passenger seat cleanly!
pub(crate) fn poll_boat_boarding(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let Ok(me) = g.player() else { return };
    let boss_veh = me.vehicle().ok().flatten();
    let now = g.now_ms();

    // 1. Check any in-flight smooth passenger boarding (`pending_board`) & anti-displacement safety net.
    {
        let pending = state.borrow().pending_board;
        if let Some((pvh, pseat, started_ms)) = pending {
            if let Some(v) = g.vehicle_from_handle(pvh) {
                if boss_veh.as_ref().is_some_and(|cv| cv.address() == v.address()) {
                    // If the player somehow ended up in Seat::Driver while a syndicate driver belongs
                    // there (passenger board only — NEVER when `pseat == Seat::Driver` like our Lazer!),
                    // move them cleanly into `pseat` and re-seat the driver!
                    let in_driver = pseat != Seat::Driver
                        && v.driver()
                            .ok()
                            .flatten()
                            .is_some_and(|p| p.address() == me.address());
                    if in_driver {
                        let _ = me.clear_tasks();
                        let _ = me.put_in_vehicle(&v, pseat);
                        if let Some(drv_h) = state
                            .borrow()
                            .meeting
                            .as_ref()
                            .filter(|m| m.vehicle == Some(pvh))
                            .and_then(|m| m.driver)
                            .or_else(|| {
                                state
                                    .borrow()
                                    .deliveries
                                    .iter()
                                    .find(|d| d.vehicle == Some(pvh))
                                    .and_then(|d| d.driver)
                            })
                        {
                            if let Some(drv) = g.ped_from_handle(drv_h) {
                                let _ = drv.put_in_vehicle(&v, Seat::Driver);
                            }
                        }
                    }
                    state.borrow_mut().pending_board = None;
                } else {
                    // v1.0.0-beta.24: Smart zero-stall boarding watchdog! If `TASK_ENTER_VEHICLE`
                    // did NOT start within 350 ms (e.g. GTA VI rejected walk-in on a jet/SUV),
                    // immediately seat cleanly instead of freezing Jason for 7.5 seconds!
                    // If the real native door-opening animation IS active, allow up to 4.0 s.
                    let enter_active = me
                        .task_of(TaskKind::ENTER_VEHICLE)
                        .map(|t| t.status(g).is_active())
                        .unwrap_or(false);
                    let elapsed = now.saturating_sub(started_ms);
                    if should_fallback_pending_board(elapsed, enter_active, pseat == Seat::Driver) {
                        let near = me
                            .position()
                            .ok()
                            .and_then(|mp| v.position().ok().map(|vp| mp.distance(vp)))
                            .unwrap_or(0.0);
                        let is_managed_aircraft = {
                            let st_r = state.borrow();
                            Some(pvh) == st_r.lazer_world.vehicle
                                || st_r.skyfall_kidnap.as_ref().and_then(|sk| sk.jet) == Some(pvh)
                        };
                        if is_managed_aircraft {
                            // Never force-teleport Jason into the open-canopy Lazer or Skyfall Nimbus!
                            viper::log!("crime-syndicate: skipping forced warp for aircraft (elapsed={elapsed}ms, active={enter_active})");
                        } else if pseat != Seat::Driver || near <= 7.5 {
                            release_vehicle_full_stop(g, &v);
                            let res = me.put_in_vehicle(&v, pseat);
                            if pseat == Seat::Driver {
                                let _ = v.set_engine_on(true, true, false);
                            }
                            viper::log!("crime-syndicate: pending board fallback ({pseat:?}, elapsed={elapsed}ms, active={enter_active}) -> {res:?}");
                        }
                        state.borrow_mut().pending_board = None;
                    }
                }
            } else {
                state.borrow_mut().pending_board = None;
            }
        }
    }

    // 1a. v0.6.0: Maintain IDA-verified passenger seat-shuffle lock (PedConfigFlags 80 & 757)
    //     AND driver NO_JACK (PedConfigFlag 3) while the boss rides as a passenger in ANY
    //     occupied syndicate vehicle (especially 2-seaters & Sea Sparrow in Seat::Passenger(0))!
    //     Clears immediately on vehicle exit or taking the wheel.
    {
        let boss_is_syndicate_passenger = if let Some(ref cv) = boss_veh {
            let cv_addr = cv.address();
            let me_is_driver = cv
                .driver()
                .ok()
                .flatten()
                .is_some_and(|p| p.address() == me.address());
            if me_is_driver {
                false
            } else {
                let st = state.borrow();
                let mut matched_drv: Option<ScriptHandle> = None;
                if let Some(ref mt) = st.meeting {
                    if mt.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == cv_addr) {
                        matched_drv = mt.driver;
                    }
                }
                if matched_drv.is_none() {
                    for d in &st.deliveries {
                        if !d.boss_took_wheel
                            && d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == cv_addr)
                        {
                            matched_drv = d.driver;
                            break;
                        }
                    }
                }
                if let Some(dh) = matched_drv {
                    if let Some(drv) = g.ped_from_handle(dh) {
                        protect_driver_from_jack(&drv, true);
                    }
                    true
                } else {
                    false
                }
            }
        } else {
            false
        };
        let mut st = state.borrow_mut();
        set_passenger_shuffle_lock(g, &mut st, boss_is_syndicate_passenger);
    }

    // 1b. v0.5.7 UNCONDITIONAL PER-TICK DRIVER/PILOT RESCUE SAFETY NET:
    // If the player somehow ended up in Seat::Driver of a chauffeured/piloted syndicate vehicle
    // (Sea Sparrow, 2-seat car, Manager SUV) without intentionally choosing Take the Wheel,
    // IMMEDIATELY restore the pilot/driver to Seat::Driver and seat the player in Passenger!
    if let Some(ref cv) = boss_veh {
        let cv_addr = cv.address();
        let me_is_driver = cv
            .driver()
            .ok()
            .flatten()
            .is_some_and(|p| p.address() == me.address());
        if me_is_driver {
            let rescue_info: Option<(ScriptHandle, bool, bool, &'static str)> = {
                let st = state.borrow();
                if let Some(ref mt) = st.meeting {
                    if mt.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == cv_addr) {
                        mt.driver.map(|dh| (dh, true, false, "Manager SUV"))
                    } else {
                        None
                    }
                } else {
                    None
                }
                .or_else(|| {
                    st.deliveries.iter().find_map(|d| {
                        if d.boss_took_wheel {
                            return None;
                        }
                        if d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == cv_addr) {
                            d.driver.map(|dh| (dh, false, is_sea_heli_item(d.item), GARAGE[d.item].label))
                        } else {
                            None
                        }
                    })
                })
            };
            if let Some((dh, is_meeting, is_sea_heli, lbl)) = rescue_info {
                if let Some(drv) = g.ped_from_handle(dh).filter(|p| is_ped_living(p)) {
                    let target_seat = pick_boss_passenger_seat(rideable_seats(cv), is_meeting, is_sea_heli, |s| {
                        cv.is_seat_free(s).unwrap_or(false)
                    })
                    .unwrap_or(Seat::Passenger(0));
                    let _ = me.clear_tasks();
                    let _ = natives::clear_tasks_in_seat(g, &drv);
                    let _ = me.put_in_vehicle(cv, target_seat);
                    let _ = drv.put_in_vehicle(cv, Seat::Driver);
                    viper::log!(
                        "crime-syndicate: rescued occupied {lbl} from driver-jacking -> pilot in Driver, boss in {target_seat:?}"
                    );
                }
            }
        }
    }

    // 2. Live per-frame check for occupied syndicate vehicle within boarding range.
    // v0.6.3: NEVER intercept Triangle/Y/F or board vehicles during Photo Mode (GTA VI Photo
    // Studio or VIper Photo Mode), Pause Menu, Map, Cutscenes, VIper Mod Menus, or 3D/Stock Phone!
    // Also drain `padlatch` so pressing Triangle to hide UI in Photo Mode never lingers on exit.
    if !is_gameplay_pad_allowed(g, &me, now) {
        let _ = crate::padlatch::take(viper_rt::pad::BTN_Y | viper_rt::pad::BTN_X | crate::padlatch::KEY_F);
        let mut st = state.borrow_mut();
        st.ride_near = None;
        st.ride_enter_down = false;
        st.ride_press_ms = 0;
        st.pass_hold_down = false;
        st.pass_hold_ms = 0;
        st.pass_stop_down = false;
        return;
    }

    // 1c. v0.8.1: Direct in-vehicle passenger controls while riding in a Syndicate vehicle!
    //     - Tap Square / X (`BTN_X`): true clean full stop (cars/SUVs/trucks handbrake to 0 m/s,
    //       boats halt on water, helicopters land immediately or start parachute bail-out climb!).
    //     - Hold Triangle / Y (`BTN_Y` / `F` >= 480 ms): dismiss driver & take over `Seat::Driver`!
    //       (Short tap < 480 ms cleanly exits the vehicle, with parachute `0x10` if airborne heli!)
    if let Some(ref cv) = boss_veh {
        let cv_addr = cv.address();
        let me_is_driver = cv
            .driver()
            .ok()
            .flatten()
            .is_some_and(|p| p.address() == me.address());
        if !me_is_driver {
            let (is_active_ride, is_takeable_delivery, is_heli_ride) = {
                let st = state.borrow();
                let meeting_cruising = st.meeting.as_ref().is_some_and(|mt| {
                    mt.stage == crate::heist::MeetingStage::Cruising
                        && mt.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == cv_addr)
                });
                let mut del_taxi = false;
                let mut del_takeable = false;
                let mut del_heli = false;
                for d in &st.deliveries {
                    if !d.boss_took_wheel
                        && d.driver.is_some()
                        && d.vehicle.and_then(|h| g.vehicle_from_handle(h)).is_some_and(|v| v.address() == cv_addr)
                    {
                        del_takeable = true;
                        del_taxi = d.stage == DeliveryStage::Taxi;
                        del_heli = GARAGE[d.item].class == VehicleClass::Heli;
                        break;
                    }
                }
                (meeting_cruising || del_taxi, del_takeable, del_heli)
            };

            if is_active_ride {
                let pad_x = (viper_rt::pad::read_game_pad(now).buttons & viper_rt::pad::BTN_X != 0)
                    || viper_rt::pad::read_game_devices().is_some_and(|p| p.buttons & viper_rt::pad::BTN_X != 0);
                let latched_x = crate::padlatch::take(viper_rt::pad::BTN_X).unwrap_or(0) != 0;
                let trigger_stop = {
                    let mut st = state.borrow_mut();
                    let was = st.pass_stop_down;
                    st.pass_stop_down = pad_x;
                    (pad_x && !was) || latched_x
                };
                if trigger_stop {
                    let _ = action_pull_over(g, state);
                }
            } else {
                state.borrow_mut().pass_stop_down = false;
            }

            if is_takeable_delivery {
                let exit_ctrl = viper::controls::Control::named("INPUT_VEH_EXIT");
                let ctrl_exit_just = viper::controls::just_pressed(g, exit_ctrl)
                    || viper::controls::just_pressed(g, viper::controls::ENTER);
                let ctrl_exit_down = viper::controls::pressed(g, exit_ctrl)
                    || viper::controls::pressed(g, viper::controls::ENTER);
                viper::controls::disable(g, exit_ctrl);
                viper::controls::disable(g, viper::controls::ENTER);

                let latched_y = crate::padlatch::take(viper_rt::pad::BTN_Y | crate::padlatch::KEY_F).unwrap_or(0) != 0;
                let held_y = ctrl_exit_down
                    || (viper_rt::pad::read_game_pad(now).buttons & viper_rt::pad::BTN_Y != 0)
                    || viper_rt::pad::read_game_devices().is_some_and(|p| p.buttons & viper_rt::pad::BTN_Y != 0)
                    || viper_rt::keys::read_game_keyboard().vk_down(0x46);

                let mut st = state.borrow_mut();
                let was = st.pass_hold_down;
                st.pass_hold_down = held_y;
                if ((held_y && !was) || latched_y || ctrl_exit_just) && st.pass_hold_ms == 0 {
                    st.pass_hold_ms = now;
                }
                if st.pass_hold_ms != 0 {
                    let held = now.saturating_sub(st.pass_hold_ms);
                    match passenger_hold_decision(held_y, held, HOLD_TAKE_WHEEL_MS) {
                        PassengerTriangleAction::TakeOverWheel => {
                            st.pass_hold_ms = 0;
                            drop(st);
                            viper::log!("crime-syndicate: in-vehicle Triangle/Y held {held} ms -> taking over wheel!");
                            let _ = action_take_wheel(g, state);
                            return;
                        }
                        PassengerTriangleAction::ExitVehicle => {
                            st.pass_hold_ms = 0;
                            drop(st);
                            let agl = cv.position().ok().map_or(0.0, |p| {
                                let gz = engine::ground_z(Vec3::new(p.x, p.y, p.z + 4.0)).unwrap_or(p.z);
                                p.z - gz
                            });
                            if is_heli_ride && agl > 10.0 {
                                crate::chute::give(&me);
                                let _ = me.leave_vehicle_with(cv, 0x10);
                            } else {
                                let _ = me.leave_vehicle(cv);
                            }
                            return;
                        }
                        PassengerTriangleAction::Wait => {}
                    }
                }
            } else {
                let mut st = state.borrow_mut();
                st.pass_hold_down = false;
                st.pass_hold_ms = 0;
            }
        }
    } else {
        let mut st = state.borrow_mut();
        st.pass_hold_down = false;
        st.pass_hold_ms = 0;
        st.pass_stop_down = false;
    }

    // Skip for 1.5 s right after seating into a vehicle so a 1-frame settle lag never re-locks it!
    let live_near = if boss_veh.is_none() && now.saturating_sub(state.borrow().boss_in_car_ms) >= 1_500 {
        me.position()
            .ok()
            .and_then(|mp| find_near_occupied_ride(g, &state.borrow(), mp))
    } else {
        None
    };

    if let Some((vh, is_meeting_suv, instant_passenger, ride_label)) = live_near {
        // v0.6.0: Read ENTER control action BEFORE disabling it (so Steam Input / DualSense /
        // custom bindings never miss presses!), then disable native ENTER cleanly while keeping
        // the vehicle UNLOCKED (`1`) — driver NO_JACK (`PedConfigFlag(3)`) prevents carjacking
        // and Circle/B pilot-shove natively at the engine level!
        let ctrl_enter_just = viper::controls::just_pressed(g, viper::controls::ENTER);
        let ctrl_enter_down = viper::controls::pressed(g, viper::controls::ENTER);
        {
            let mut st = state.borrow_mut();
            st.ride_near = Some(vh);
            st.enter_blocked_ticks = st.enter_blocked_ticks.saturating_add(1);
            if let Some(old_vh) = st.locked_ride.take() {
                if let Some(old_v) = g.vehicle_from_handle(old_vh) {
                    let _ = natives::set_vehicle_doors_locked(g, &old_v, 1);
                }
            }
        }
        let boarding_this = state.borrow().pending_board.is_some_and(|(h, _, _)| h == vh);
        if !boarding_this {
            viper::controls::disable_with_related(g, viper::controls::ENTER);
            viper::controls::disable(g, viper::controls::Control::named("INPUT_VEH_EXIT"));
        }

        // Show crisp boarding prompt periodically while standing beside ANY occupied syndicate ride.
        let show_prompt = {
            let mut st = state.borrow_mut();
            if now.saturating_sub(st.meeting_hint_ms) >= 4_500 {
                st.meeting_hint_ms = now;
                true
            } else {
                false
            }
        };
        if show_prompt {
            let btn = crate::prompt_style(g).enter();
            let msg = if is_meeting_suv {
                format!("Press {btn} to board back seat (Manager SUV)")
            } else if instant_passenger {
                format!("Press {btn} to board {ride_label} as passenger")
            } else {
                format!("Press {btn} to board passenger seat ({ride_label}) — hold to take the wheel")
            };
            let slot = if is_meeting_suv { crate::HINT_MEETING } else { crate::HINT_RIDE };
            let mut st = state.borrow_mut();
            crate::cs_hint_help(g, &mut st, slot, &msg, 4500);
        }

        // Read physical Triangle/Y (`BTN_Y`) & `F` (`0x46`) + native ENTER control across ALL paths!
        let latched = crate::padlatch::take(viper_rt::pad::BTN_Y | crate::padlatch::KEY_F).unwrap_or(0) != 0;
        let held_now = ctrl_enter_down
            || (viper_rt::pad::read_game_pad(now).buttons & viper_rt::pad::BTN_Y != 0)
            || viper_rt::pad::read_game_devices().is_some_and(|p| p.buttons & viper_rt::pad::BTN_Y != 0)
            || viper_rt::keys::read_game_keyboard().vk_down(0x46);

        let mut st = state.borrow_mut();
        let down = held_now;
        let was = st.ride_enter_down;
        st.ride_enter_down = down;
        let just_pressed = (down && !was) || latched || ctrl_enter_just;

        // v0.5.7: On Manager SUV, 2-seat cars, and Sea Sparrow -> board IMMEDIATELY on the very
        // first press edge (ZERO wait for release, ZERO 450 ms hold-to-jack window)!
        if instant_passenger && just_pressed {
            st.ride_press_ms = 0;
            drop(st);
            viper::log!(
                "crime-syndicate: instant press-edge passenger board on {ride_label} (meeting={is_meeting_suv})"
            );
            board_as_passenger(g, state, vh);
            return;
        }

        if just_pressed && st.ride_press_ms == 0 {
            st.ride_press_ms = now;
        }
        if !instant_passenger && st.ride_press_ms != 0 {
            let held = now.saturating_sub(st.ride_press_ms);
            if down && held >= HOLD_TAKE_WHEEL_MS {
                st.ride_press_ms = 0;
                st.ride_near = None;
                st.pending_board = None;
                drop(st);
                viper::log!("crime-syndicate: enter held {held} ms at waiting ride: driver hands over wheel");
                let _ = take_wheel_gently(g, state, vh);
                return;
            }
            if !down {
                st.ride_press_ms = 0;
                drop(st);
                viper::log!("crime-syndicate: tap-release passenger board on {ride_label}");
                board_as_passenger(g, state, vh);
                return;
            }
        }

        // Unconditional safety net (NEVER skipped!): if GTA VI started ANY `TaskKind::ENTER_VEHICLE`
        // beside this occupied syndicate ride, cancel it immediately and board passenger seat!
        let our_pending = st.pending_board.is_some_and(|(h, _, _)| h == vh);
        drop(st);
        if !our_pending {
            let entering = me
                .task_of(TaskKind::ENTER_VEHICLE)
                .map(|t| t.status(g).is_active())
                .unwrap_or(false);
            if entering {
                viper::log!("crime-syndicate: intercepted stray ENTER_VEHICLE near occupied {ride_label} -> passenger seat");
                board_as_passenger(g, state, vh);
            }
        }
        return;
    }

    // Not beside an occupied syndicate ride: release any persistent door lock immediately!
    let prev_locked = state.borrow_mut().locked_ride.take();
    if let Some(old_vh) = prev_locked {
        if let Some(old_v) = g.vehicle_from_handle(old_vh) {
            let _ = natives::set_vehicle_doors_locked(g, &old_v, 1);
        }
    }

    // v0.6.5: Owned P-996 LAZER direct cockpit boarding! Some GTA VI Lazer spawns have closed
    // canopies that reject native on-foot entry — pressing Triangle/Y/F within 8.5 m of your own
    // parked Lazer strips its tracker, unlocks doors, and seats you cleanly into Seat::Driver!
    let near_owned_lazer: Option<ScriptHandle> = if boss_veh.is_none()
        && now.saturating_sub(state.borrow().boss_in_car_ms) >= 1_500
    {
        me.position().ok().and_then(|mp| {
            let st = state.borrow();
            let mut candidates: Vec<ScriptHandle> = Vec::new();
            if let Some(lh) = st.lazer_world.vehicle {
                candidates.push(lh);
            }
            for &oh in &st.owned_vehicles {
                if !candidates.contains(&oh) {
                    candidates.push(oh);
                }
            }
            for ch in candidates {
                let Some(v) = g.vehicle_from_handle(ch) else { continue };
                let is_lazer = st.lazer_world.vehicle == Some(ch)
                    || v.model()
                        .ok()
                        .and_then(|m| g.vehicle_models().into_iter().find(|vm| vm.model == m))
                        .is_some_and(|vm| vm.label().to_ascii_lowercase().contains("lazer"));
                if !is_lazer {
                    continue;
                }
                let empty_driver = v.driver().ok().flatten().is_none();
                let dist = v.position().map_or(f32::MAX, |p| p.distance(mp));
                if empty_driver && dist <= 8.5 {
                    return Some(ch);
                }
            }
            None
        })
    } else {
        None
    };

    if let Some(lazer_h) = near_owned_lazer {
        let ctrl_enter_just = viper::controls::just_pressed(g, viper::controls::ENTER);
        let ctrl_enter_down = viper::controls::pressed(g, viper::controls::ENTER);
        // Let GTA VI's native Triangle entry climb into the unlocked, open-canopy Lazer!
        // Do NOT disable `ENTER`, do NOT re-apply `CAN_BE_STOLEN = false`, and do NOT issue
        // a scripted `TaskKind(15)` `enter_vehicle` task (that caused the arm-shake refusal).
        let _ = (ctrl_enter_down, ctrl_enter_just);
        return;
    }

    let latched = crate::padlatch::take(viper_rt::pad::BTN_Y | crate::padlatch::KEY_F).unwrap_or(0) != 0;
    let held_now = viper::controls::pressed(g, viper::controls::ENTER)
        || viper_rt::pad::read_game_devices().is_some_and(|p| p.buttons & viper_rt::pad::BTN_Y != 0)
        || viper_rt::keys::read_game_keyboard().vk_down(0x46);
    let mut st = state.borrow_mut();
    st.ride_near = None;
    st.ride_enter_down = false;
    st.ride_press_ms = 0;
    let Some(vh) = st.boat_near else {
        st.enter_down_ms = 0;
        return;
    };
    if st.enter_down_ms == 0 {
        if held_now || latched {
            st.enter_down_ms = now;
        }
        return;
    }
    if now.saturating_sub(st.enter_down_ms) < BOAT_BOARD_GRACE_MS {
        return;
    }
    st.enter_down_ms = 0;
    if boss_veh.is_some() {
        return;
    }
    let Some(v) = g.vehicle_from_handle(vh) else { return };
    secure_vehicle(g, &v, "board");
    if let Some(d) = st.deliveries.iter_mut().find(|d| d.vehicle == Some(vh)) {
        if let Some(drv) = d.driver.and_then(|h| g.ped_from_handle(h)) {
            if drv.vehicle().ok().flatten().map(|x| x.address()) == Some(v.address()) {
                let _ = drv.clear_tasks();
                let _ = drv.leave_vehicle_warp(&v);
            }
        }
        d.stage = DeliveryStage::Arrived;
        d.stage_ms = now;
    }
    st.boat_near = None;
    drop(st);
    viper::log!("crime-syndicate: boarding the boat for the boss (the game's own entry did not take)");
    let _ = me.clear_tasks();
    let _ = seat_at_wheel(g, vh, 0);
}

/// v0.3.18: finds the active partner ped symmetrically — Jason when playing as Lucia, or Lucia
/// when playing as Jason. Checks `test` first, then `GET_SECONDARY_PLAYER_PED`, and falls back to
/// the nearest living protagonist ped (other than the player) within 45 m so hangout/follow calls
/// work even if the secondary-player handle isn't populated.
pub(crate) fn partner_ped<'a>(g: &'a Game<'a>, test: Option<ScriptHandle>) -> Option<Ped<'a>> {
    if let Some(p) = test.or_else(|| crate::secondary_player_ped_handle(g)).and_then(|h| g.ped_from_handle(h)) {
        return Some(p);
    }
    let me = g.player().ok()?;
    let me_addr = me.address();
    let me_pos = me.position().ok()?;
    g.peds_near(me_pos, 45.0)
        .into_iter()
        .find(|p| {
            p.address() != me_addr
                && is_ped_living(p)
                && p.model().is_ok_and(|m| m == crate::JASON_MODEL || m == crate::LUCIA_MODEL)
        })
}

/// Partner display name for notifications and logs ("Jason" or "Lucia").
fn partner_name(p: &Ped<'_>) -> &'static str {
    if p.model().ok() == Some(crate::JASON_MODEL) {
        "Jason"
    } else {
        "Lucia"
    }
}

/// Pure backseat-priority seat selector for the partner (unit-tested).
/// Prefers rear cabin seats (`Passenger(2)` then `Passenger(1)`) over the front passenger seat
/// (`Passenger(0)`) whenever a backseat is free on multi-seat cars/SUVs/helis.
fn pick_partner_seat_from<F>(n: u32, sea_heli: bool, mut is_free: F) -> Option<Seat>
where
    F: FnMut(Seat) -> bool,
{
    let order: &[u8] = if sea_heli {
        &[1, 2, 0, 3, 4, 5]
    } else {
        &[2, 1, 0, 3, 4, 5]
    };
    order
        .iter()
        .map(|i| Seat::Passenger(*i))
        .filter(|s| (s.script_index() as u32) < n)
        .find(|s| is_free(*s))
}

/// Best free VIP passenger seat for the partner in `v` (prefers backseat beside the boss).
fn partner_vip_seat(v: &Vehicle<'_>, item_label: &str) -> Option<Seat> {
    let n = rideable_seats(v);
    pick_partner_seat_from(n, item_label == "Sea helicopter", |s| v.is_seat_free(s).unwrap_or(false))
}

/// v0.3.18: if the partner climbed into the front passenger seat (`Passenger(0)`) of a 4-door
/// car/SUV while a backseat (`Passenger(1)` or `Passenger(2)`) is free, move them to the backseat
/// beside the boss.
fn maybe_move_partner_to_backseat(g: &Game<'_>, partner: &Ped<'_>, v: &Vehicle<'_>, class: VehicleClass, label: &str) {
    if class != VehicleClass::Car || rideable_seats(v) < 3 {
        return;
    }
    let in_front = v
        .occupants()
        .unwrap_or_default()
        .into_iter()
        .any(|(seat, p)| seat == Seat::Passenger(0) && p.address() == partner.address());
    if !in_front {
        return;
    }
    let back = [Seat::Passenger(2), Seat::Passenger(1)]
        .into_iter()
        .find(|s| v.is_seat_free(*s).unwrap_or(false));
    if let Some(seat) = back {
        let _ = partner.clear_tasks();
        let r = partner.put_in_vehicle(v, seat);
        viper::log!(
            "crime-syndicate: moved {} from front seat to backseat {seat:?} in {label}: {:?}",
            partner_name(partner),
            r.map(|_| ())
        );
        let _ = g;
    }
}

/// v0.3.12 / v0.3.18: partner (Jason or Lucia) never pulls a gang driver or pilot out, and boards
/// into the backseat beside the boss (not the front passenger seat) on all garage vehicles.
pub(crate) fn guard_partner(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let test = {
        let st = state.borrow();
        if st.deliveries.is_empty() {
            return;
        }
        st.partner_test
    };
    let Some(partner) = partner_ped(g, test) else { return };
    if !is_ped_living(&partner) {
        return;
    }
    let boss_car = g.player().ok().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
    // Already in a vehicle: if riding with the boss in a chauffeured 4-door car/SUV in the front
    // passenger seat while a backseat is free, move them into the backseat beside the boss.
    if let Some(pv) = partner.vehicle().ok().flatten() {
        if boss_car == Some(pv.address()) {
            let info = {
                let st = state.borrow();
                st.deliveries.iter().find_map(|d| {
                    let v = g.vehicle_from_handle(d.vehicle?)?;
                    if v.address() != pv.address() {
                        return None;
                    }
                    let drv = d.driver.and_then(|h| g.ped_from_handle(h))?;
                    let at_wheel = drv.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
                    at_wheel.then_some((GARAGE[d.item].class, GARAGE[d.item].label))
                })
            };
            if let Some((class, label)) = info {
                maybe_move_partner_to_backseat(g, &partner, &pv, class, label);
            }
        }
        return;
    }
    let entering = partner.task_of(TaskKind::ENTER_VEHICLE).map(|t| t.status(g).is_active()).unwrap_or(false);
    if !entering && boss_car.is_none() {
        return;
    }
    let Ok(lp) = partner.position() else { return };
    let now = g.now_ms();
    let st = state.borrow();
    let ours = st.partner_entry.filter(|(_, at)| now.saturating_sub(*at) < PARTNER_ENTRY_MS).map(|(h, _)| h);
    // A gang vehicle with its driver at the wheel that the partner is getting into, or that the
    // boss rides in while the partner stands by it.
    let target = st.deliveries.iter().find_map(|d| {
        let vh = d.vehicle?;
        let v = g.vehicle_from_handle(vh)?;
        let drv = d.driver.and_then(|h| g.ped_from_handle(h))?;
        let at_wheel = drv.vehicle().ok().flatten().is_some_and(|x| x.address() == v.address());
        let dist = v.position().map_or(f32::MAX, |p| p.distance(lp));
        let boss_aboard = boss_car == Some(v.address());
        let near = if entering { dist < PARTNER_GUARD_M } else { boss_aboard && dist < PARTNER_FOLLOW_IN_M };
        (at_wheel && near).then_some((vh, v, GARAGE[d.item].label, boss_aboard))
    });
    drop(st);
    let Some((vh, v, label, boss_aboard)) = target else { return };
    // Their entry is the one we gave them (target backseat, boss aboard): let it run.
    if entering && ours == Some(vh) {
        return;
    }
    let pname = partner_name(&partner);
    let free = free_partner_seat(&v, boss_aboard);
    if entering {
        let _ = partner.clear_tasks();
        viper::log!("crime-syndicate: {pname} started own entry into the {label} (driver at the wheel, boss aboard: {boss_aboard}): cancelled");
    }
    if boss_aboard && free {
        if let Some(pseat) = partner_vip_seat(&v, label) {
            partner_enter(g, state, &partner, vh, &v, pseat, label);
        }
    } else if entering {
        viper::log!("crime-syndicate: {pname} by the {label}: no seat yet (boss aboard: {boss_aboard}), waiting");
    }
}

/// How long the entry we gave the partner is let run before their own entries are cancelled again.
const PARTNER_ENTRY_MS: u64 = 12_000;

/// Whether `v` has a seat for the partner: a free passenger seat, leaving the boss one when they
/// are not aboard yet (a two-seater has none for them until the boss sits).
fn free_partner_seat(v: &Vehicle<'_>, boss_aboard: bool) -> bool {
    let n = rideable_seats(v);
    let free = (0..n).filter(|i| v.is_seat_free(Seat::Passenger(*i as u8)).unwrap_or(false)).count();
    if boss_aboard {
        free >= 1
    } else {
        free >= 2
    }
}

/// Sends the partner (Jason or Lucia) into `v` with the game's own entry targeting `seat` (the
/// backseat beside the boss on multi-seat cars/SUVs/helis).
fn partner_enter(g: &Game<'_>, state: &Rc<RefCell<ModState>>, partner: &Ped<'_>, vh: ScriptHandle, v: &Vehicle<'_>, seat: Seat, label: &str) {
    let _ = partner.clear_tasks();
    let r = partner.enter_vehicle(v, seat, Gait::Run, Some(PARTNER_ENTRY_MS as u32));
    viper::log!(
        "crime-syndicate: {} gets into the {label} (seat {seat:?}, own walk in): {:?}",
        partner_name(partner),
        r.as_ref().map(|_| ())
    );
    if r.is_ok() {
        state.borrow_mut().partner_entry = Some((vh, g.now_ms()));
    }
}

/// The hint shown as the boss reaches a waiting vehicle (formatted per Settings -> Button prompts).
fn board_hint(g: &Game<'_>, class: VehicleClass) -> String {
    crate::prompt_style(g).ride_wait_hint(class)
}

/// v0.3.12: the passenger seats people really sit in. Cars list outside seats as passenger seats
/// too (measured: the hypercar has 5, the luxury SUV 6, the off-road pickup 8), where riders hang
/// off the side or the roof. A car's cabin goes by its doors (hood and trunk count): 6 or more
/// is a four-door with 3 passenger seats, fewer a two-door with 1 (sports car 4 doors / 1 seat,
/// hypercar 2 / 5). A pickup's bed (8+ seats) counts: riding in the bed is fine. Boats, aircraft
/// and bikes keep every seat.
pub(crate) fn rideable_seats(v: &Vehicle<'_>) -> u32 {
    let n = v.passenger_seats().unwrap_or(0);
    // v1.0.0-beta.28: Multi-seat planes/helicopters/vans (n >= 4, e.g. 7-passenger Nimbus with
    // 4+ landing gear wheels and 1 cabin door!) MUST NOT be clamped down to 1 seat by the car
    // `door_count >= 6` heuristic — clamping Nimbus to 1 forced Jason into Seat::Passenger(0)!
    if v.wheel_count().unwrap_or(0) < 4 || n >= 4 {
        return n;
    }
    let cabin = if v.door_count().unwrap_or(0) >= 6 { 3 } else { 1 };
    n.min(cabin)
}

/// The boss's seat as a passenger (the VIP seat: in the back when there is one) and the seat
/// beside it for Lucia.
pub(crate) fn vip_seats(v: &Vehicle<'_>) -> Option<(Seat, Option<Seat>)> {
    let n = rideable_seats(v);
    let free = |s: Seat| v.is_seat_free(s).unwrap_or(false);
    let pick = |order: &[u8]| order.iter().map(|i| Seat::Passenger(*i)).filter(|s| (s.script_index() as u32) < n).find(|s| free(*s));
    let boss = match n {
        0 => return None,
        1 => pick(&[0])?,
        _ => pick(&[1, 2, 0, 3, 4, 5])?,
    };
    let partner = match n {
        0 | 1 => None,
        _ => [2u8, 1, 0, 3, 4, 5].iter().map(|i| Seat::Passenger(*i)).filter(|s| (s.script_index() as u32) < n && *s != boss).find(|s| free(*s)),
    };
    Some((boss, partner))
}

/// Seats the boss (and Lucia/Jason, when close by on foot) as passengers of ANY chauffeured or
/// piloted syndicate vehicle `vh` (2-seat cars, 4-seat cars/SUVs, choppers, boats, planes, or the
/// Manager Luxury SUV); its driver/pilot stays cleanly at the wheel/controls!
pub(crate) fn board_as_passenger(g: &Game<'_>, state: &Rc<RefCell<ModState>>, vh: ScriptHandle) {
    let Some(v) = g.vehicle_from_handle(vh) else { return };
    let Ok(me) = g.player() else { return };
    let is_meeting = state.borrow().meeting.as_ref().is_some_and(|m| m.vehicle == Some(vh));
    let is_skyfall_jet = state.borrow().skyfall_kidnap.as_ref().is_some_and(|sc| sc.jet == Some(vh));
    let item = state.borrow().deliveries.iter().find(|d| d.vehicle == Some(vh)).map(|d| d.item);
    let is_sea_heli = item.is_some_and(|i| GARAGE[i].label == "Sea helicopter");
    let n_seats = rideable_seats(&v);
    let Some(seat) = (if is_skyfall_jet {
        let raw_pass = v.passenger_seats().unwrap_or(n_seats).max(n_seats) as usize;
        let preferred = crate::skyfall::boss_cabin_seat(raw_pass);
        let picked = if v.is_seat_free(preferred).unwrap_or(true) {
            Some(preferred)
        } else {
            // Scan rear passenger cabin seats (1..raw_pass) FIRST — NEVER co-pilot cockpit 0!
            (1..raw_pass)
                .map(|i| Seat::Passenger(i as u8))
                .find(|s| v.is_seat_free(*s).unwrap_or(false))
                .or_else(|| pick_boss_passenger_seat(raw_pass as u32, false, false, |s| v.is_seat_free(s).unwrap_or(false)))
        };
        viper::log!(
            "[skyfall] jet boarding: pass_seats={} rideable={} preferred={:?} picked={:?}",
            raw_pass,
            n_seats,
            preferred,
            picked
        );
        picked
    } else {
        pick_boss_passenger_seat(n_seats, is_meeting, is_sea_heli, |s| {
            v.is_seat_free(s).unwrap_or(false)
        })
    }) else {
        return;
    };
    let partner_seat = if is_sea_heli || n_seats <= 1 {
        None
    } else {
        [2u8, 1, 0, 3, 4, 5]
            .into_iter()
            .filter(|&i| (i as u32) < n_seats)
            .map(Seat::Passenger)
            .find(|s| *s != seat && v.is_seat_free(*s).unwrap_or(false))
    };
    let me_pos = me.position().unwrap_or(Vec3::new(0.0, 0.0, 0.0));
    // Keep the driver/pilot calm, friendly, and firmly seated in Seat::Driver (re-seating them if
    // GTA VI's vanilla enter animation nudged them during the poll interval!).
    let drv = if is_meeting {
        state.borrow().meeting.as_ref().and_then(|m| m.driver).and_then(|h| g.ped_from_handle(h))
    } else {
        state
            .borrow()
            .deliveries
            .iter()
            .find(|d| d.vehicle == Some(vh))
            .and_then(|d| d.driver)
            .and_then(|h| g.ped_from_handle(h))
    };
    if let Some(drv) = &drv {
        make_friendly(g, drv);
        if drv.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
            let _ = drv.put_in_vehicle(&v, Seat::Driver);
        }
    }
    if is_meeting {
        let mgr_handles: Vec<ScriptHandle> = state
            .borrow()
            .meeting
            .as_ref()
            .map(|m| m.managers.iter().map(|(_, h)| *h).collect())
            .unwrap_or_default();
        for mh in mgr_handles {
            if let Some(mp) = g.ped_from_handle(mh) {
                make_friendly(g, &mp);
            }
        }
    }
    // v0.3.11: a car or boat still pulling up, or whose last ride just ended, waits again.
    {
        let mut st = state.borrow_mut();
        let now = g.now_ms();
        if let Some(d) = st.deliveries.iter_mut().find(|d| d.vehicle == Some(vh)) {
            if matches!(d.stage, DeliveryStage::Driving | DeliveryStage::Arrived) {
                viper::log!("crime-syndicate: boarding a {:?} delivery: back to waiting", d.stage);
                if let Some(drv) = &drv {
                    let _ = natives::clear_tasks_in_seat(g, drv);
                }
                d.stage = DeliveryStage::Waiting;
                d.stage_ms = now;
                d.gone_since_ms = 0;
            }
        }
    }
    // Ensure vehicle stays unlocked (`1`), engine on, and record `pending_board` BEFORE calling
    // `put_in_vehicle` so a 1-frame `NotReady` refusal right after `clear_tasks()` retries cleanly!
    let now = g.now_ms();
    {
        let mut st = state.borrow_mut();
        if st.locked_ride == Some(vh) {
            st.locked_ride = None;
        }
        st.pending_board = Some((vh, seat, now));
    }
    let _ = natives::set_vehicle_doors_locked(g, &v, 1);
    let _ = natives::set_vehicle_doors_locked_for_player(g, &v, false);
    // v1.0.0-beta.27: Release `FREEZE_ENTITY_POSITION`, pause the driver's drive task in-seat,
    // and hold vehicle cleanly at `0.0 m/s` with handbrake BEFORE `enter_vehicle` so RAGE's native
    // door-opening & seat-entry animation plays completely (and NEVER re-freeze while boarding!).
    release_vehicle_full_stop(g, &v);
    let _ = v.set_velocity(Vec3::ZERO);
    let _ = natives::set_vehicle_handbrake(g, &v, true);
    if let Some(drv_ped) = &drv {
        let _ = natives::clear_tasks_in_seat(g, drv_ped);
    }
    let _ = v.set_engine_on(true, true, false);
    // Cancel any native enter walk toward the driver's door, then play the REAL animated
    // `TASK_ENTER_VEHICLE` into the open passenger seat (opening the door / climbing into chopper
    // / sitting down cleanly — ZERO instant teleporting!).
    let _ = me.clear_tasks();
    let entering = me.enter_vehicle(&v, seat, viper::Gait::Run, Some(10_000));
    viper::log!("crime-syndicate: boss animated-boards waiting vehicle in seat {seat:?}: {entering:?}");
    if entering.is_err() {
        let _ = me.put_in_vehicle(&v, seat);
        state.borrow_mut().pending_board = None;
    }
    {
        let mut st = state.borrow_mut();
        set_passenger_shuffle_lock(g, &mut st, true);
    }
    // Re-verify pilot/driver remained undisturbed in Seat::Driver.
    if let Some(drv) = &drv {
        if drv.vehicle().ok().flatten().map(|x| x.address()) != Some(v.address()) {
            let _ = drv.put_in_vehicle(&v, Seat::Driver);
        }
    }
    // v0.3.18: partner (Jason or Lucia) close by walks into their backseat beside the boss, and the
    // driver holds at the wheel until they board (or seats them into the backseat after 4.5 s).
    let mut partner_boarding: Option<&'static str> = None;
    let test = state.borrow().partner_test;
    if let Some(p) = partner_ped(g, test) {
        let close = p.position().is_ok_and(|q| q.distance(me_pos) <= PARTNER_BOARD_M);
        let label = item.map_or("ride", |i| GARAGE[i].label);
        if close && is_ped_living(&p) && p.vehicle().ok().flatten().is_none() {
            if let Some(pseat) = partner_seat.or_else(|| partner_vip_seat(&v, label)) {
                partner_enter(g, state, &p, vh, &v, pseat, label);
                partner_boarding = Some(partner_name(&p));
                let now = g.now_ms();
                if let Some(d) = state.borrow_mut().deliveries.iter_mut().find(|d| d.vehicle == Some(vh)) {
                    d.partner_wait_ms = now;
                }
            }
        }
    }
    let mut st = state.borrow_mut();
    st.boss_in_car_ms = g.now_ms();
    let class = st.deliveries.iter().find(|d| d.vehicle == Some(vh)).map(|d| GARAGE[d.item].class);
    drop(st);
    let msg = if is_meeting {
        String::from("In the SUV with your managers — cruising for the briefing.")
    } else {
        match (g.waypoint().is_some(), class) {
            (true, _) => String::from("On our way to your waypoint."),
            _ => String::from("Set a waypoint to go."),
        }
    };
    let msg_full = match partner_boarding {
        Some(name) => format!("{msg} {name}'s getting in."),
        None => msg,
    };
    let mut st = state.borrow_mut();
    crate::cs_hint_notify(
        g,
        &mut st,
        if is_meeting { crate::HINT_MEETING } else { crate::HINT_RIDE },
        &msg_full,
    );
    crate::favours::boss_line(g, &mut st, crate::favours::BossMoment::BoardRide);
}

/// v0.6.0: Retries `put_in_vehicle` every 120 ms (up to 6 tries) when `clear_tasks()` left
/// `PED_VEHCOMP_PENDING_SEAT` momentarily returning `NotReady` on the initial press frame!
fn retry_board_passenger(g: &Game<'_>, state: &Rc<RefCell<ModState>>, vh: ScriptHandle, seat: Seat, attempt: u8) {
    if attempt > 6 {
        return;
    }
    let st2 = Rc::clone(state);
    g.after(120, move |g| {
        let Ok(me) = g.player() else { return Ok(()) };
        let Some(v) = g.vehicle_from_handle(vh) else {
            st2.borrow_mut().pending_board = None;
            return Ok(());
        };
        if me.vehicle().ok().flatten().is_some_and(|cv| cv.address() == v.address()) {
            let mut st = st2.borrow_mut();
            st.pending_board = None;
            st.boss_in_car_ms = g.now_ms();
            set_passenger_shuffle_lock(g, &mut st, true);
            return Ok(());
        }
        let res = me.put_in_vehicle(&v, seat);
        viper::log!("crime-syndicate: passenger board retry #{attempt} ({seat:?}) -> {res:?}");
        if res.is_ok() {
            let mut st = st2.borrow_mut();
            st.pending_board = None;
            st.boss_in_car_ms = g.now_ms();
            set_passenger_shuffle_lock(g, &mut st, true);
        } else {
            retry_board_passenger(g, &st2, vh, seat, attempt + 1);
        }
        Ok(())
    });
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
/// Soldiers from the squad who show up in person: the whole squad (v0.3.4).
pub(crate) const LEAD_CREW_IN_WORLD: usize = 10;
/// A raid target with at least this many gang members within `LEAD_BASE_RADIUS_M` is a real
/// base: no guards are placed.
const LEAD_REAL_MIN: usize = 2;
const LEAD_BASE_RADIUS_M: f32 = 90.0;
/// An enemy this far from the target has fled (counts as beaten).
const LEAD_FLED_M: f32 = 180.0;
/// Nothing happens at a real base for this long (real ms): the crew leaves, the money is spent.
const LEAD_IDLE_MS: u64 = 240_000;
/// After arriving, setting up is tried again for this long (models loading, ground streaming).
const LEAD_SETUP_RETRY_MS: u64 = 30_000;
/// Each soldier's pay for a day out, lost when nothing happens.
pub(crate) const LEAD_IDLE_PAY: u32 = 400;
/// Extra score for a job the boss led and won.
pub(crate) const LEAD_SCORE_BONUS_PCT: u32 = 50;

/// Guards at the target for a job of `kind` with `squad` soldiers.
pub(crate) fn lead_guard_count(kind: MissionKind, squad: usize) -> usize {
    (3 + kind.difficulty() as usize / 10 + squad / 2).min(10)
}

/// v1.0.0-beta.1: Distinct scripted mission modes for player-led Syndicate operations.
/// - `GangBaseRaid` & `JewelryHeist`: ZERO artificial defender/guard spawns!
/// - `ConvoyHit`: Real moving armored cash van + escort guards on road -> stop & grab marked bills!
/// - `RansomOp`: Real VIP target + 2 bodyguards + luxury sedan -> capture VIP & deliver to drop-off!
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeadMissionMode {
    GangBaseRaid,
    JewelryHeist,
    ConvoyHit,
    RansomOp,
}

impl LeadMissionMode {
    pub(crate) fn from_kind(kind: MissionKind) -> Self {
        match kind {
            MissionKind::GangBaseRaid => Self::GangBaseRaid,
            MissionKind::JewelryHeist => Self::JewelryHeist,
            MissionKind::ArmoredConvoyHit => Self::ConvoyHit,
            MissionKind::VipRansomOp | MissionKind::InternationalOp => Self::RansomOp,
        }
    }

    /// True if this led mode must NEVER artificially spawn fake defender/guard NPCs.
    pub(crate) fn forbids_artificial_defenders(self) -> bool {
        matches!(self, Self::GangBaseRaid | Self::JewelryHeist)
    }
}

/// Pure helper advancing a smash-and-grab / loot-bag progress bar (`0..=100`).
pub(crate) fn step_lead_loot_progress(current: u8, in_zone: bool, delta_pct: u8) -> u8 {
    if in_zone {
        current.saturating_add(delta_pct).min(100)
    } else {
        current
    }
}

pub(crate) struct LeadScene {
    /// Index-free key of the job: its start minute and first soldier.
    pub(crate) started_min: u64,
    pub(crate) first_id: u32,
    pub(crate) mode: LeadMissionMode,
    pub(crate) center: Vec3,
    /// Native gang defenders (GangBaseRaid), convoy escorts (ConvoyHit), or VIP bodyguards (RansomOp).
    /// Always empty for JewelryHeist (zero artificial guard spawns!).
    pub(crate) guards: Vec<ScriptHandle>,
    pub(crate) guard_blips: Vec<Blip>,
    /// (soldier id, ped).
    pub(crate) crew: Vec<(u32, ScriptHandle)>,
    pub(crate) started_ms: u64,
    /// A real gang base / real jewelry store: ZERO artificial defender NPCs were spawned.
    pub(crate) real_base: bool,
    /// The fight / heist action has started.
    pub(crate) engaged: bool,
    pub(crate) boss_health: Option<i32>,
    /// The enemies' health added up when last seen (anyone hurt starts the fight).
    pub(crate) enemy_hp: i32,
    /// Objective vehicle (armored convoy van for ConvoyHit, VIP luxury sedan for RansomOp).
    pub(crate) target_veh: Option<ScriptHandle>,
    pub(crate) target_veh_blip: Option<Blip>,
    /// VIP hostage ped (RansomOp).
    pub(crate) vip_ped: Option<ScriptHandle>,
    pub(crate) vip_blip: Option<Blip>,
    pub(crate) vip_captured: bool,
    /// Ransom drop-off point & blip (RansomOp) or store objective blip (JewelryHeist).
    pub(crate) dropoff_pos: Option<Vec3>,
    pub(crate) dropoff_blip: Option<Blip>,
    /// Smash-and-grab / marked-bills loot percentage (`0..=100`).
    pub(crate) loot_pct: u8,
    pub(crate) heat_triggered: bool,
    pub(crate) convoy_last_order_ms: u64,
    pub(crate) site_clear_since_ms: Option<u64>,
    pub(crate) last_hud_ms: u64,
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


/// Starts the fight for led job `job` (the boss just arrived). At a real gang base with gang
/// members around, nobody is placed: they are the enemy. Elsewhere armed guards are placed.
/// The whole squad (up to `LEAD_CREW_IN_WORLD`) shows up beside the boss. Err(ModelStreaming)
/// when models are still loading (the caller tries again).
fn start_scene(g: &Game<'_>, st: &mut ModState, job: usize, me_pos: Vec3, now: u64) -> Result<LeadScene> {
    let m = st.active_missions[job].clone();
    let (tx, ty) = m.target_xy.unwrap_or((me_pos.x, me_pos.y));
    let cz = resolve_ground_z(g, tx, ty, me_pos.z);
    let center = Vec3::new(tx, ty, cz);
    // Models first, so a fresh arrival (a teleport) waits for them instead of failing.
    let crew_ids: Vec<u32> = m.soldier_ids.iter().take(LEAD_CREW_IN_WORLD).copied().collect();
    // v0.3.11: the squad that travelled here with the boss is the crew; only those who aren't
    // around any more (despawned on the way, a reload) are made fresh.
    let key = (m.started_min, m.soldier_ids.first().copied().unwrap_or(0));
    let escorted: Vec<u32> = st
        .backup_members
        .iter()
        .filter(|b| b.job == Some(key) && g.ped_from_handle(b.handle).is_some_and(|p| is_ped_living(&p)))
        .map(|b| b.soldier_id)
        .collect();
    let crew_models: Vec<(u32, Model)> = crew_ids
        .iter()
        .filter(|sid| !escorted.contains(sid))
        .filter_map(|sid| st.soldiers.iter().find(|s| s.id == *sid))
        .map(|s| (s.id, pick_gang_model(g, s.model_hash, s.id as usize)))
        .collect();
    let mut loading = false;
    for (_, model) in &crew_models {
        loading |= !matches!(g.request_model(*model), Ok(true));
    }
    if loading {
        return Err(viper::Error::ModelStreaming);
    }

    let mode = LeadMissionMode::from_kind(m.kind);
    let real_base = mode.forbids_artificial_defenders();
    let mut guards = Vec::new();
    let mut guard_blips = Vec::new();
    let mut target_veh: Option<ScriptHandle> = None;
    let mut target_veh_blip: Option<Blip> = None;
    let mut vip_ped: Option<ScriptHandle> = None;
    let mut vip_blip: Option<Blip> = None;
    let mut dropoff_pos: Option<Vec3> = None;
    let mut dropoff_blip: Option<Blip> = None;

    match mode {
        LeadMissionMode::GangBaseRaid => {
            // v1.0.0-beta.1: NEVER artificially spawn fake defender waves for Gang Base Raids!
            // Scan real native gang NPCs defending this base and mark them with verified red OBJECTIVE blips.
            let real: Vec<ScriptHandle> = gang_members_near(g, st, center, LEAD_BASE_RADIUS_M)
                .into_iter()
                .filter_map(|p| p.handle().ok())
                .collect();
            for h in &real {
                if let Some(p) = g.ped_from_handle(*h) {
                    if let Ok(b) = g.add_blip_on_ped(BlipType::OBJECTIVE, &p) {
                        let _ = g.set_blip_style(b, BlipType::RED, true);
                        let _ = g.set_blip_name(b, "Gang Defender");
                        guard_blips.push(b);
                    }
                }
            }
            guards = real;
        }
        LeadMissionMode::JewelryHeist => {
            // v1.0.0-beta.1: ZERO artificial guard spawns for Jewelry Heists!
            // Mark the real jewelry store with a yellow OBJECTIVE blip; crew covers the doors while you loot.
            if let Ok(b) = g.add_blip(BlipType::OBJECTIVE, center) {
                let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                let _ = g.set_blip_name(b, "Jewelry Display Cases");
                dropoff_blip = Some(b);
            }
        }
        LeadMissionMode::ConvoyHit => {
            // v1.0.0-beta.1: Properly scripted Armored Convoy Hit on nearest drivable road!
            let (road_pos, road_hdg) = natives::road_node_near(g, center)
                .map(|(p, h)| (Vec3::new(p.x, p.y, resolve_ground_z(g, p.x, p.y, p.z + 2.0) + 0.5), h))
                .unwrap_or((Vec3::new(center.x, center.y, cz + 0.5), 0.0));
            const CONVOY_VAN_NAMES: &[&str] = &["Stockade", "Securicar", "Insurgent", "Granger 3600LX", "Baller", "Cavalcade"];
            let van_model = CONVOY_VAN_NAMES
                .iter()
                .find_map(|n| g.find_vehicle_models(n).into_iter().next().map(|vm| vm.model));
            let grp = hostile_group(g);
            let guard_gun = backup_weapon(g, 6, 1);
            if let Some(vm) = van_model {
                let _ = g.request_model(vm);
                if !g.is_model_loaded(vm).unwrap_or(false) {
                    return Err(viper::Error::ModelStreaming);
                }
                if let Ok(van) = g.spawn_vehicle(vm, road_pos, road_hdg) {
                    let _ = van.set_engine_on(true, true, false);
                    let _ = natives::on_ground_properly(g, &van);
                    if let Ok(vh) = van.handle() {
                        target_veh = Some(vh);
                        if let Ok(vb) = g.add_blip_on_vehicle(BlipType::OBJECTIVE, &van) {
                            let _ = g.set_blip_style(vb, BlipType::RED, true);
                            let _ = g.set_blip_name(vb, "Armored Convoy Van");
                            target_veh_blip = Some(vb);
                        }
                    }
                    // Seat armed convoy driver + 2 armed escorts inside the armored van.
                    for seat_idx in 0..3usize {
                        let seat = match seat_idx {
                            0 => Seat::Driver,
                            1 => Seat::Passenger(0),
                            _ => Seat::Passenger(1),
                        };
                        let pm = pick_human_spawn_model(g, road_pos, 0, seat_idx + 11);
                        if let Ok(p) = g.spawn_ped(pm, road_pos + Vec3::new(2.0, seat_idx as f32, 0.2), road_hdg) {
                            if let Some(gr) = grp {
                                let _ = p.set_relationship_group(gr);
                            }
                            if let Some(w) = guard_gun {
                                let _ = g.give_weapon(&p, w, 240);
                            }
                            let _ = p.set_accuracy(35);
                            let _ = p.put_in_vehicle(&van, seat);
                            if seat_idx == 0 {
                                natives::configure_driver(g, &p, 0.85, 0.65, 0.75);
                                let (sn, cs) = crate::heist::sin_cos(road_hdg);
                                let dest = Vec3::new(road_pos.x - sn * 520.0, road_pos.y + cs * 520.0, road_pos.z);
                                let _ = natives::drive_on_roads_flags(g, &p, &van, dest, 18.0, 12.0, natives::ROAD_DRIVING_FAST);
                            }
                            if let Ok(b) = g.add_blip_on_ped(BlipType::OBJECTIVE, &p) {
                                let _ = g.set_blip_style(b, BlipType::RED, true);
                                let _ = g.set_blip_name(b, "Convoy Escort");
                                guard_blips.push(b);
                            }
                            if let Ok(h) = p.handle() {
                                guards.push(h);
                            }
                        }
                    }
                }
            }
            if target_veh.is_none() {
                return Err(viper::Error::Refused("convoy vehicle could not be placed"));
            }
        }
        LeadMissionMode::RansomOp => {
            // v1.0.0-beta.1: Properly scripted VIP Kidnap & Ransom Exchange!
            let (road_pos, road_hdg) = natives::road_node_near(g, center)
                .map(|(p, h)| (Vec3::new(p.x, p.y, resolve_ground_z(g, p.x, p.y, p.z + 2.0) + 0.4), h))
                .unwrap_or((Vec3::new(center.x, center.y, cz + 0.4), 0.0));
            const VIP_CAR_NAMES: &[&str] = &["Super Diamond", "Cognoscenti", "Schafter", "Baller", "Windsor"];
            if let Some(vm) = VIP_CAR_NAMES
                .iter()
                .find_map(|n| g.find_vehicle_models(n).into_iter().next().map(|m| m.model))
            {
                let _ = g.request_model(vm);
                if g.is_model_loaded(vm).unwrap_or(false) {
                    if let Ok(car) = g.spawn_vehicle(vm, road_pos, road_hdg) {
                        let _ = natives::on_ground_properly(g, &car);
                        target_veh = car.handle().ok();
                    }
                }
            }
            // Spawn the VIP target standing beside their luxury sedan (yellow OBJECTIVE blip).
            let vip_model = Model::from_hash(crate::skyfall::SENATOR_PED_FALLBACKS[0]);
            let _ = g.request_model(vip_model);
            let use_vip_m = if g.is_model_loaded(vip_model).unwrap_or(false) {
                vip_model
            } else {
                pick_human_spawn_model(g, road_pos, 0, 21)
            };
            let vip_pos = Vec3::new(road_pos.x + 3.5, road_pos.y + 1.5, resolve_ground_z(g, road_pos.x + 3.5, road_pos.y + 1.5, road_pos.z + 2.0));
            if let Ok(vp) = g.spawn_ped(use_vip_m, vip_pos, road_hdg) {
                natives::keep_calm(g, &vp);
                let _ = vp.set_health(500);
                if let Ok(vb) = g.add_blip_on_ped(BlipType::OBJECTIVE, &vp) {
                    let _ = g.set_blip_style(vb, BlipType::YELLOW, true);
                    let _ = g.set_blip_name(vb, "VIP Ransom Target");
                    vip_blip = Some(vb);
                }
                vip_ped = vp.handle().ok();
            }
            if vip_ped.is_none() {
                return Err(viper::Error::Refused("VIP ransom target could not be placed"));
            }
            // Spawn 2 armed VIP bodyguards protecting the VIP.
            let grp = hostile_group(g);
            let guard_gun = backup_weapon(g, 5, 1);
            for i in 0..2usize {
                let off_x = if i == 0 { -2.8 } else { 2.8 };
                let gp = Vec3::new(vip_pos.x + off_x, vip_pos.y + 2.0, resolve_ground_z(g, vip_pos.x + off_x, vip_pos.y + 2.0, vip_pos.z + 2.0));
                let pm = pick_human_spawn_model(g, gp, 0, i + 25);
                if let Ok(p) = g.spawn_ped(pm, gp, heading_toward(gp, me_pos)) {
                    if let Some(gr) = grp {
                        let _ = p.set_relationship_group(gr);
                    }
                    if let Some(w) = guard_gun {
                        let _ = g.give_weapon(&p, w, 200);
                    }
                    let _ = p.set_accuracy(30);
                    if let Ok(b) = g.add_blip_on_ped(BlipType::OBJECTIVE, &p) {
                        let _ = g.set_blip_style(b, BlipType::RED, true);
                        let _ = g.set_blip_name(b, "VIP Bodyguard");
                        guard_blips.push(b);
                    }
                    if let Ok(h) = p.handle() {
                        guards.push(h);
                    }
                }
            }
            // Precompute a clean road ransom drop-off ~460 m away from the kidnap spot.
            let raw_drop = Vec3::new(center.x + 360.0, center.y - 290.0, cz);
            let drop_pt = natives::road_node_near(g, raw_drop)
                .map(|(p, _)| p)
                .unwrap_or(raw_drop);
            dropoff_pos = Some(drop_pt);
        }
    }
    // The squad: the ones who came with the boss, plus any missing shown up beside the boss.
    let crew_gun_tier = st.upgrades.armory;
    let mut crew = Vec::new();
    let me = g.player()?;
    let me_heading = me.heading().unwrap_or(0.0);
    let boss_car = me.vehicle().ok().flatten();
    let n = crew_models.len() + escorted.len();
    for b in crate::release_lead_escort(g, st, Some(key)) {
        if let Some(bl) = b.blip {
            st.lead_crew_blips.push(bl);
        }
        let Some(p) = g.ped_from_handle(b.handle).filter(|p| is_ped_living(p)) else { continue };
        natives::stop_calm(g, &p);
        let i = crew.len();
        let off = Formation::Wedge.offset(i, n, 2.2);
        let own_car = p.vehicle().ok().flatten();
        let with_boss = matches!((&own_car, &boss_car), (Some(a), Some(c)) if a.address() == c.address());
        if let (Some(c), false) = (&own_car, with_boss) {
            let _ = p.leave_vehicle(c);
        } else if own_car.is_none() && p.position().is_ok_and(|q| q.distance(me_pos) > 40.0) {
            // Left behind on the way (no seat): they catch up, out of sight behind the boss.
            let (x, y) = (
                me_pos.x + approx_cos(me_heading) * off.x - approx_sin(me_heading) * (off.y - 4.0),
                me_pos.y + approx_sin(me_heading) * off.x + approx_cos(me_heading) * (off.y - 4.0),
            );
            let _ = p.teleport(Vec3::new(x, y, resolve_ground_z(g, x, y, me_pos.z)));
        }
        if !with_boss {
            if real_base {
                let _ = p.follow(&me.entity(), off, Gait::Run, None);
            } else {
                let _ = p.fight_nearby(center, 90.0);
            }
        }
        crew.push((b.soldier_id, b.handle));
    }
    for (j, (sid, model)) in crew_models.into_iter().enumerate() {
        let _ = j;
        let i = crew.len();
        let Some(s) = st.soldiers.iter().find(|s| s.id == sid).cloned() else { continue };
        let off = Formation::Wedge.offset(i, n, 2.2);
        let (x, y) = (
            me_pos.x + approx_cos(me_heading) * off.x - approx_sin(me_heading) * off.y,
            me_pos.y + approx_sin(me_heading) * off.x + approx_cos(me_heading) * off.y,
        );
        let at = Vec3::new(x, y, resolve_ground_z(g, x, y, me_pos.z));
        let Ok(p) = g.spawn_ped(model, at, me_heading) else { continue };
        make_crew(g, &p);
        natives::fighter(g, &p);
        if let Some(w) = backup_weapon(g, s.combat, crew_gun_tier) {
            let _ = g.give_weapon(&p, w, BACKUP_AMMO);
        }
        let _ = p.set_accuracy(45 + s.combat as u32 * 3);
        if real_base {
            let _ = p.follow(&me.entity(), off, Gait::Run, None);
        } else {
            let _ = p.fight_nearby(center, 90.0);
        }
        if let Some(b) = crew_blip(g, st, &p, &s.codename) {
            st.lead_crew_blips.push(b);
        }
        if let Ok(h) = p.handle() {
            crew.push((s.id, h));
        }
        let _ = g.release_model(model);
    }
    viper::log!(
        "crime-syndicate: led {} at ({:.0}, {:.0}): {} enemies ({}), {} crew",
        m.kind.label(),
        tx,
        ty,
        guards.len(),
        if real_base { "the base's own gang" } else { "placed guards" },
        crew.len()
    );
    Ok(LeadScene {
        started_min: m.started_min,
        first_id: m.soldier_ids.first().copied().unwrap_or(0),
        mode,
        center,
        guards,
        guard_blips,
        crew,
        started_ms: now,
        real_base,
        engaged: !real_base,
        boss_health: me.health().ok(),
        enemy_hp: -1,
        target_veh,
        target_veh_blip,
        vip_ped,
        vip_blip,
        vip_captured: false,
        dropoff_pos,
        dropoff_blip,
        loot_pct: 0,
        heat_triggered: false,
        convoy_last_order_ms: now,
        site_clear_since_ms: None,
        last_hud_ms: 0,
    })
}

/// How a led fight ended.
pub(crate) enum LeadOutcome {
    Won,
    Lost(&'static str),
    /// Nothing happened at the base: the crew left, their day's pay spent for nothing.
    Idle,
}

/// Ends a scene: blips go, the guards left stay where they are (or go when `delete`), the crew
/// who are alive walk off. Returns the ids of crew members who died.
pub(crate) fn end_scene(g: &Game<'_>, st: &mut ModState, scene: LeadScene, delete: bool) -> Vec<u32> {
    for b in scene.guard_blips {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = scene.target_veh_blip {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = scene.vip_blip {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = scene.dropoff_blip {
        let _ = g.remove_blip(b);
    }
    for b in st.lead_crew_blips.drain(..) {
        let _ = g.remove_blip(b);
    }
    if let Some(vh) = scene.target_veh {
        if let Some(v) = g.vehicle_from_handle(vh) {
            if delete {
                let _ = v.entity().delete();
            }
        }
    }
    if let Some(vh) = scene.vip_ped {
        if let Some(p) = g.ped_from_handle(vh) {
            if delete {
                let _ = p.entity().delete();
            } else {
                let _ = p.clear_tasks();
                let _ = p.wander();
            }
        }
    }
    if delete && !scene.real_base {
        for h in &scene.guards {
            if let Some(p) = g.ped_from_handle(*h) {
                let _ = p.entity().delete();
            }
        }
    }
    let mut dead = Vec::new();
    let now = g.now_ms();
    for (sid, h) in scene.crew {
        match g.ped_from_handle(h) {
            Some(p) if is_ped_living(&p) => {
                if delete {
                    let _ = p.entity().delete();
                } else {
                    // v0.6.0 P0 FRIENDLY-FIRE FIX: NEVER call `stop_calm` on surviving led-mission
                    // crew! Re-assert PLAYER companion group + keep_calm, clear combat tasks, and
                    // keep tracking them in `recent_friendly_peds` for 120 s so they NEVER open
                    // fire on the boss after the last defender falls!
                    make_crew(g, &p);
                    natives::keep_calm(g, &p);
                    let _ = p.clear_tasks();
                    let _ = p.wander();
                    st.recent_friendly_peds.push((h, now + 120_000));
                }
            }
            Some(_) => dead.push(sid),
            None => {}
        }
    }
    dead
}

/// One second of a running fight: picks up late gang members, starts the fight when it starts,
/// and keeps every soldier on an enemy (the one attacking the boss first).
fn run_scene(g: &Game<'_>, st: &mut ModState, scene: &mut LeadScene, me: &Ped<'_>, me_pos: Vec3, now: u64) {
    // A real gang base: native gang members who stream in join the enemy with verified red OBJECTIVE blips!
    if scene.mode == LeadMissionMode::GangBaseRaid && now % 2_000 < TICK_INTERVAL_MS {
        let center = scene.center;
        for p in gang_members_near(g, st, center, LEAD_BASE_RADIUS_M) {
            if let Ok(h) = p.handle() {
                if !scene.guards.contains(&h) {
                    scene.guards.push(h);
                    if let Ok(b) = g.add_blip_on_ped(BlipType::OBJECTIVE, &p) {
                        let _ = g.set_blip_style(b, BlipType::RED, true);
                        let _ = g.set_blip_name(b, "Gang Defender");
                        scene.guard_blips.push(b);
                    }
                }
            }
        }
    }
    // Jewelry Heist: zero artificial guard spawns — crew covers doors & engages responding native cops/security
    // while player loots the display cases!
    if scene.mode == LeadMissionMode::JewelryHeist {
        let in_store = me_pos.distance(scene.center) <= 28.0;
        if scene.loot_pct < 100 {
            scene.loot_pct = step_lead_loot_progress(scene.loot_pct, in_store, 6);
            if scene.loot_pct >= 40 && !scene.heat_triggered {
                scene.heat_triggered = true;
                if let Ok(pl) = g.player() {
                    if pl.wanted_level().unwrap_or(0) < 2 {
                        let _ = pl.set_wanted_level(2);
                    }
                }
            }
            if scene.loot_pct >= 100 {
                if let Some(b) = scene.dropoff_blip.take() {
                    let _ = g.remove_blip(b);
                }
                let _ = g.subtitle("Display cases cleared! Break out of the area (> 180 m) or lose the cops!", 4_500);
            }
        }
        if now.saturating_sub(scene.last_hud_ms) >= 1_500 {
            scene.last_hud_ms = now;
            let hud = if scene.loot_pct < 100 {
                format!("JEWELRY HEIST — Looting Display Cases: {}% (Crew Covering Doors)", scene.loot_pct)
            } else {
                String::from("JEWELRY HEIST — Loot Secured! Escape > 180 m from the store!")
            };
            let _ = g.help_text(&hud, 2_200);
        }
        // Crew follows boss inside and fights any native cops/security who respond.
        for (i, (_, h)) in scene.crew.iter().enumerate() {
            let Some(p) = g.ped_from_handle(*h).filter(|p| is_ped_living(p)) else { continue };
            if !natives::in_combat(g, &p, None) {
                let off = Formation::Wedge.offset(i, scene.crew.len(), 2.2);
                let _ = p.follow(&me.entity(), off, Gait::Run, None);
            }
        }
        return;
    }
    // Armored Convoy Hit: keep convoy rolling until stopped/disabled, then let player grab marked bills!
    if scene.mode == LeadMissionMode::ConvoyHit {
        if let Some(van) = scene.target_veh.and_then(|h| g.vehicle_from_handle(h)) {
            let vp = van.position().unwrap_or(scene.center);
            scene.center = vp;
            let spd = van.velocity().map(|v| sqrt_f32(v.x * v.x + v.y * v.y)).unwrap_or(0.0);
            let drv_alive = scene.guards.first().and_then(|h| g.ped_from_handle(*h)).is_some_and(|p| is_ped_living(&p));
            if drv_alive && now.saturating_sub(scene.convoy_last_order_ms) >= 5_000 {
                scene.convoy_last_order_ms = now;
                if let Some(drv) = scene.guards.first().and_then(|h| g.ped_from_handle(*h)) {
                    let hdg = van.heading().unwrap_or(0.0);
                    let (sn, cs) = crate::heist::sin_cos(hdg);
                    let ahead = Vec3::new(vp.x - sn * 450.0, vp.y + cs * 450.0, vp.z);
                    let _ = natives::drive_on_roads_flags(g, &drv, &van, ahead, 20.0, 12.0, natives::ROAD_DRIVING_FAST);
                }
            }
            let stopped = spd < 2.5 && (!drv_alive || !van.is_alive() || van.health().map(|(h, _)| h).unwrap_or(1000.0) < 400.0);
            if stopped && me_pos.distance(vp) <= 10.0 && scene.loot_pct < 100 {
                scene.loot_pct = step_lead_loot_progress(scene.loot_pct, true, 20);
            }
            if now.saturating_sub(scene.last_hud_ms) >= 1_500 {
                scene.last_hud_ms = now;
                let hud = if !stopped {
                    String::from("CONVOY HIT — Stop the Armored Convoy Van & Neutralize Escorts!")
                } else if scene.loot_pct < 100 {
                    format!("CONVOY HIT — Approach Rear Doors to Grab Marked Bills ({}%)", scene.loot_pct)
                } else {
                    String::from("CONVOY HIT — Marked Bills Secured!")
                };
                let _ = g.help_text(&hud, 2_200);
            }
        }
    }
    // VIP Ransom Op: neutralize guards -> approach VIP to capture -> escort VIP alive to drop-off!
    if scene.mode == LeadMissionMode::RansomOp {
        if let Some(vp_ped) = scene.vip_ped.and_then(|h| g.ped_from_handle(h)) {
            if is_ped_living(&vp_ped) {
                let vp_pos = vp_ped.position().unwrap_or(scene.center);
                if !scene.vip_captured {
                    if me_pos.distance(vp_pos) <= 7.5 {
                        scene.vip_captured = true;
                        make_friendly(g, &vp_ped);
                        natives::keep_calm(g, &vp_ped);
                        if let Some(drop_pt) = scene.dropoff_pos {
                            let _ = g.set_waypoint(drop_pt);
                            if let Ok(db) = g.add_blip(BlipType::OBJECTIVE, drop_pt) {
                                let _ = g.set_blip_style(db, BlipType::YELLOW, true);
                                let _ = g.set_blip_name(db, "Ransom Exchange Drop-Off");
                                scene.dropoff_blip = Some(db);
                            }
                        }
                        let _ = g.subtitle("VIP secured! Escort them alive to the yellow Ransom Drop-Off!", 4_500);
                    }
                } else {
                    // Keep captured VIP riding in boss's vehicle or following right behind boss!
                    if let Ok(Some(pv)) = me.vehicle() {
                        if vp_ped.vehicle().ok().flatten().map(|v| v.address()) != Some(pv.address()) {
                            let _ = vp_ped.put_in_vehicle(&pv, Seat::Passenger(0));
                        }
                    } else if vp_pos.distance(me_pos) > 4.5 {
                        let _ = vp_ped.follow(&me.entity(), Vec3::new(0.0, -2.2, 0.0), Gait::Run, None);
                    }
                    scene.center = me_pos;
                }
                if now.saturating_sub(scene.last_hud_ms) >= 1_500 {
                    scene.last_hud_ms = now;
                    let hud = if !scene.vip_captured {
                        String::from("VIP RANSOM — Neutralize Bodyguards & Approach the VIP to Capture!")
                    } else {
                        String::from("VIP RANSOM — Deliver the VIP Alive to the Yellow Drop-Off!")
                    };
                    let _ = g.help_text(&hud, 2_200);
                }
            }
        }
    }
    let enemies: Vec<Ped<'_>> = scene
        .guards
        .iter()
        .filter_map(|h| g.ped_from_handle(*h))
        .filter(|p| is_ped_living(p))
        .collect();
    let health = me.health().ok();
    let hurt = matches!((scene.boss_health, health), (Some(a), Some(b)) if b < a);
    scene.boss_health = health;
    let hp: i32 = enemies.iter().filter_map(|e| e.health().ok()).sum();
    let enemy_hurt = scene.enemy_hp >= 0 && hp < scene.enemy_hp;
    scene.enemy_hp = hp;
    let was_engaged = scene.engaged;
    if !scene.engaged {
        let shooting = viper::controls::pressed(g, viper::controls::ATTACK) && viper::controls::pressed(g, viper::controls::AIM);
        let fought = enemies.len() < scene.guards.len() || enemies.iter().any(|e| natives::in_combat(g, e, None));
        if hurt || shooting || fought || enemy_hurt {
            scene.engaged = true;
            viper::log!("crime-syndicate: led raid: the fight started");
            let _ = g.subtitle("It's on! Your crew goes in.", 3000);
        }
    }
    let attackers: Vec<&Ped<'_>> = enemies.iter().filter(|e| natives::in_combat(g, e, Some(me))).collect();
    for (i, (_, h)) in scene.crew.iter().enumerate() {
        let Some(p) = g.ped_from_handle(*h).filter(|p| is_ped_living(p)) else { continue };
        let Ok(pp) = p.position() else { continue };
        if !scene.engaged {
            // Still riding in the boss's car (v0.3.11 squads travel with the boss): they get out
            // with the boss.
            if let (Ok(Some(own)), Ok(Some(bc))) = (p.vehicle(), me.vehicle()) {
                if own.address() == bc.address() {
                    continue;
                }
            }
            // Following the boss in, in formation.
            let following = p.task_of(TaskKind::FOLLOW).map(|t| t.status(g).is_active()).unwrap_or(false);
            if !following || pp.distance(me_pos) > 25.0 {
                let off = Formation::Wedge.offset(i, scene.crew.len(), 2.2);
                let _ = p.follow(&me.entity(), off, Gait::Run, None);
            }
            continue;
        }
        if natives::in_combat(g, &p, None) && attackers.is_empty() {
            continue;
        }
        // Whoever attacks the boss first (nearest to this soldier), else the nearest enemy.
        let pool: Vec<&Ped<'_>> = if attackers.is_empty() { enemies.iter().collect() } else { attackers.clone() };
        let target = pool.into_iter().min_by(|a, b| {
            let da = a.position().map(|q| q.distance(pp)).unwrap_or(999.0);
            let db = b.position().map(|q| q.distance(pp)).unwrap_or(999.0);
            da.total_cmp(&db)
        });
        if let Some(t) = target {
            let already = natives::in_combat(g, &p, Some(t));
            if !already {
                let _ = p.fight(t);
            }
        } else {
            // v0.6.0 P0 FRIENDLY-FIRE FIX: NEVER call `fight_nearby` when no living enemies remain!
            // Stand down combat immediately and regroup behind the boss!
            if natives::in_combat(g, &p, None) {
                let _ = p.clear_tasks();
            }
            let off = Formation::Wedge.offset(i, scene.crew.len(), 2.2);
            let _ = p.follow(&me.entity(), off, Gait::Run, None);
        }
    }
    // The squad calls things out (contact, enemy down, reloading, man down), with cooldowns.
    let crew_live: Vec<(&str, Ped<'_>)> = scene
        .crew
        .iter()
        .filter_map(|(sid, h)| {
            let p = g.ped_from_handle(*h).filter(|p| is_ped_living(p))?;
            let n = st.soldiers.iter().find(|s| s.id == *sid).map_or("Crew", |s| s.codename.as_str());
            Some((n, p))
        })
        .collect();
    let just_engaged = scene.engaged && !was_engaged;
    crate::talk::fight_tick(g, &mut st.talk, st.speech, &crew_live, enemies.len(), scene.engaged, just_engaged, now);
}

/// Led jobs: waits for the boss to arrive, runs the fight, and resolves it.
pub(crate) fn tick_lead(g: &Game<'_>, state: &Rc<RefCell<ModState>>, now: u64) {
    let has_lead_work = {
        let st_ro = state.borrow();
        st_ro.lead_scene.is_some() || st_ro.active_missions.iter().any(|m| m.led && m.target_xy.is_some())
    };
    if !has_lead_work {
        return;
    }
    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };
    let boss_dead = !is_ped_living(&me);

    let mut st = state.borrow_mut();
    // A running fight.
    if let Some(mut scene) = st.lead_scene.take() {
        let job = st
            .active_missions
            .iter()
            .position(|m| m.started_min == scene.started_min && m.soldier_ids.first() == Some(&scene.first_id));
        let Some(job) = job else {
            end_scene(g, &mut st, scene, false);
            return;
        };
        if !boss_dead {
            run_scene(g, &mut st, &mut scene, &me, me_pos, now);
        }
        // Mode-specific win / fail evaluation (ALL modes strictly fail with ZERO payout on boss_dead!).
        let standing = scene
            .guards
            .iter()
            .filter_map(|h| g.ped_from_handle(*h))
            .filter(|p| is_ped_living(p) && p.position().is_ok_and(|q| q.distance(scene.center) < LEAD_FLED_M))
            .count();
        let dx = me_pos.x - scene.center.x;
        let dy = me_pos.y - scene.center.y;
        let far = dx * dx + dy * dy > LEAD_ABANDON_M * LEAD_ABANDON_M;
        let outcome = if boss_dead {
            Some(LeadOutcome::Lost("you went down"))
        } else {
            match scene.mode {
                LeadMissionMode::GangBaseRaid => {
                    if now.saturating_sub(scene.last_hud_ms) >= 2_000 {
                        scene.last_hud_ms = now;
                        let hud = if standing > 0 {
                            format!("GANG BASE RAID — Native Defenders Remaining: {standing} (Crew With You)")
                        } else {
                            String::from("GANG BASE RAID — Securing Base...")
                        };
                        let _ = g.help_text(&hud, 2_500);
                    }
                    if scene.engaged && standing == 0 {
                        Some(LeadOutcome::Won)
                    } else if standing == 0 && !far {
                        let since = *scene.site_clear_since_ms.get_or_insert(now);
                        if now.saturating_sub(since) >= 12_000 {
                            Some(LeadOutcome::Won)
                        } else {
                            None
                        }
                    } else {
                        scene.site_clear_since_ms = None;
                        if far {
                            Some(LeadOutcome::Lost("you left the fight"))
                        } else if !scene.engaged && now.saturating_sub(scene.started_ms) > LEAD_IDLE_MS {
                            Some(LeadOutcome::Idle)
                        } else if now.saturating_sub(scene.started_ms) > LEAD_FIGHT_MS {
                            Some(LeadOutcome::Lost("the fight dragged on and the cops closed in"))
                        } else {
                            None
                        }
                    }
                }
                LeadMissionMode::JewelryHeist => {
                    let wanted = me.wanted_level().unwrap_or(0);
                    let dist = me_pos.distance(scene.center);
                    if scene.loot_pct >= 100 && (dist >= 180.0 || (wanted == 0 && dist >= 60.0)) {
                        Some(LeadOutcome::Won)
                    } else if scene.loot_pct < 100 && far {
                        Some(LeadOutcome::Lost("you abandoned the jewelry store before looting"))
                    } else if now.saturating_sub(scene.started_ms) > LEAD_FIGHT_MS {
                        Some(LeadOutcome::Lost("the heist dragged on and the cops locked down the block"))
                    } else {
                        None
                    }
                }
                LeadMissionMode::ConvoyHit => {
                    if scene.loot_pct >= 100 {
                        Some(LeadOutcome::Won)
                    } else if far && scene.target_veh.and_then(|h| g.vehicle_from_handle(h)).is_none() {
                        Some(LeadOutcome::Lost("the armored convoy escaped"))
                    } else if now.saturating_sub(scene.started_ms) > LEAD_FIGHT_MS {
                        Some(LeadOutcome::Lost("the convoy escaped into the city"))
                    } else {
                        None
                    }
                }
                LeadMissionMode::RansomOp => {
                    let vip_alive = scene.vip_ped.and_then(|h| g.ped_from_handle(h)).is_some_and(|p| is_ped_living(&p));
                    if !vip_alive {
                        Some(LeadOutcome::Lost("the VIP ransom target died"))
                    } else if scene.vip_captured
                        && scene.dropoff_pos.is_some_and(|dp| me_pos.distance(dp) <= 22.0)
                    {
                        Some(LeadOutcome::Won)
                    } else if !scene.vip_captured && far {
                        Some(LeadOutcome::Lost("you abandoned the ransom op"))
                    } else if now.saturating_sub(scene.started_ms) > LEAD_FIGHT_MS {
                        Some(LeadOutcome::Lost("ransom window expired"))
                    } else {
                        None
                    }
                }
            }
        };
        match outcome {
            None => st.lead_scene = Some(scene),
            Some(o) => {
                // The squad's last word, from a soldier still standing by the boss.
                let crew = crew_names(&st, &scene);
                let end = match o {
                    LeadOutcome::Won => crate::talk::LeadEnd::Won,
                    LeadOutcome::Lost(_) => crate::talk::LeadEnd::Lost,
                    LeadOutcome::Idle => crate::talk::LeadEnd::Idle,
                };
                let on = st.speech && !boss_dead;
                let spoke = crate::talk::lead_over(g, &mut st.talk, on, &crew, me_pos, end);
                let dead = end_scene(g, &mut st, scene, false);
                let mission = st.active_missions.remove(job);
                drop(st);
                finish_led_mission(g, state, mission, o, dead, spoke);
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
    let Some(job) = arrived else {
        st.lead_arrive_since = None;
        return;
    };
    let since = *st.lead_arrive_since.get_or_insert(now);
    match start_scene(g, &mut st, job, me_pos, now) {
        Ok(scene) => {
            st.lead_arrive_since = None;
            let n = scene.guards.len();
            let real = scene.real_base;
            let kind = st.active_missions[job].kind;
            if let Some(b) = st.active_missions[job].target_blip.take() {
                let _ = g.remove_blip(b);
            }
            st.active_missions[job].led = false;
            let crew = scene.crew.len();
            st.talk.new_fight();
            if real {
                let names = crew_names(&st, &scene);
                let on = st.speech;
                crate::talk::lead_ready(g, &mut st.talk, on, &names);
            }
            st.lead_scene = Some(scene);
            st.push_log(format!("[LEAD] {} started: {} {}", kind.label(), n, if real { "gang members" } else { "guards" }));
            drop(st);
            let msg = if real {
                format!(
                    "{}: {} of your crew are with you and follow your lead. {} gang members here (red): start it when you're ready. Nothing happens in {} min and they leave.",
                    kind.label(),
                    crew,
                    n,
                    LEAD_IDLE_MS / 60_000
                )
            } else {
                format!("{}: {} armed guards. Your crew is with you - take them down!", kind.label(), n)
            };
            let _ = g.subtitle(&msg, 7000);
        }
        // Just arrived (a teleport, models loading, the ground not there yet): try again for a while.
        Err(e) if now.saturating_sub(since) < LEAD_SETUP_RETRY_MS => {
            viper::log!("crime-syndicate: led job not set up yet ({e:?}), trying again");
        }
        Err(e) => {
            st.lead_arrive_since = None;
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
/// The scene's soldiers with their names (for speech).
fn crew_names(st: &ModState, scene: &LeadScene) -> Vec<(String, ScriptHandle)> {
    scene
        .crew
        .iter()
        .map(|(sid, h)| (st.soldiers.iter().find(|s| s.id == *sid).map_or_else(|| String::from("Crew"), |s| s.codename.clone()), *h))
        .collect()
}

/// `spoke`: a soldier said the result, so the details go to the notification feed instead of
/// the bottom of the screen.
fn finish_led_mission(g: &Game<'_>, state: &Rc<RefCell<ModState>>, mission: ActiveMission, outcome: LeadOutcome, dead: Vec<u32>, spoke: bool) {
    let show = |text: &str| {
        if spoke { let _ = g.notify(text); } else { let _ = g.subtitle(text, 7000); }
    };
    let now = g.now_ms();
    viper::log!(
        "crime-syndicate: led {} ended: {}, {} crew lost",
        mission.kind.label(),
        match &outcome {
            LeadOutcome::Won => "won",
            LeadOutcome::Lost(why) => why,
            LeadOutcome::Idle => "nothing happened",
        },
        dead.len()
    );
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
    // v0.3.12: morale (no walk-offs after a fight the boss led).
    if !matches!(outcome, LeadOutcome::Idle) {
        let _ = crate::favours::after_job(&mut st, &[], matches!(outcome, LeadOutcome::Won), dead_names.len(), 0, now);
    }
    for s in squad.iter().filter(|s| dead.contains(&s.id)) {
        crate::favours::mourn(&mut st, &s.codename, s.elite, s.missions_done);
    }
    match outcome {
        LeadOutcome::Won => {
            let mods = job_mods(&st, true);
            let seed = now ^ (mission.started_min << 7);
            let crew: Vec<&Soldier> = if survivors.is_empty() { squad.iter().collect() } else { survivors };
            let res = resolve_squad_mission(mission.kind, &crew, mission.lethality, mission.fence, 0, mission.distance_m, seed, mods);
            st.rep = st.rep.saturating_add(res.rep_delta + 15);
            st.alignment = apply_alignment_shift(st.alignment, res.alignment_delta);
            crate::sync_criminal_profile_by(g, &st, res.alignment_delta);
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
            show(
                &format!(
                    "You led it: {} done! Score {} (+{}% for leading) | +{} Rep.{}",
                    mission.kind.label(),
                    fmt_money(res.fenced_gross as u64),
                    LEAD_SCORE_BONUS_PCT,
                    res.rep_delta + 15,
                    kia
                ),
            );
        }
        LeadOutcome::Idle => {
            // Their pay for the day, out of the Safe and the wallet (as much as there is).
            let fee = LEAD_IDLE_PAY * mission.soldier_ids.len() as u32;
            let cash = g.player().ok().and_then(|p| p.cash().ok()).unwrap_or(0) as u64;
            let paid = (fee as u64).min(st.safe + cash) as u32;
            let paid = if paid > 0 && spend(g, &mut st, paid).is_ok() { paid } else { 0 };
            st.push_log(format!("[LEAD] {} called off: nothing happened ({} paid)", mission.kind.label(), fmt_money(paid as u64)));
            save_store(g, &st);
            drop(st);
            show(
                &format!(
                    "Nothing happened at the {}: your crew got bored and left. You paid them {} for nothing.",
                    mission.kind.label().to_ascii_lowercase(),
                    fmt_money(paid as u64)
                ),
            );
        }
        LeadOutcome::Lost(why) => {
            st.push_log(format!("[LEAD] LOST {}: {}", mission.kind.label(), why));
            save_store(g, &st);
            drop(st);
            show(&format!("{} failed: {}. No score.{}", mission.kind.label(), why, kia));
        }
    }
}

/// Odds/score modifiers from the investments, garage, specialists (Hacker +10% payout,
/// Soviet Connection +5% regular op odds), and leading in person.
pub(crate) fn job_mods(st: &ModState, led: bool) -> JobMods {
    JobMods {
        odds_bonus: st.upgrades.odds_bonus()
            + crate::favours::morale_odds_bonus(st.morale)
            + st.specialists.regular_op_odds_bonus(),
        score_bonus_pct: st.upgrades.score_bonus_pct()
            + garage_score_bonus_pct(st.garage)
            + if led { LEAD_SCORE_BONUS_PCT } else { 0 }
            + if st.specialists.hacker_hired { 10 } else { 0 },
        force_success: led,
    }
}

/// Weapons per loadout tier, by the names the game shows (best first; two looks per tier so a
/// squad isn't all one gun). The game's weapon list has no group names in this build (the old
/// group match never hit, so every soldier got the list's first weapon whatever the Armory tier:
/// v0.3.4 fix). Classes were checked in game by their ammo capacity: pistols 100, SMGs and
/// rifles 300, machine guns 200.
const LOADOUTS: [&[&str]; 4] = [
    &["Klose K17", "Hawk & Little .38", "Pistol"],
    &["Vom Feuer VF5", "AdB PD-90", "Vom Feuer VF5C"],
    &["Duke 556", "Kozlov KZ-59", "Assault Rifle"],
    &["Goodwin LMG 6", "Vom Feuer VF-G1", "Duke 556"],
];

/// The loadout tier a soldier gets: their combat stat (0-2), raised to the Armory tier (0-3).
pub(crate) fn loadout_tier(combat: u8, armory: u8) -> usize {
    let by_stat = if combat >= 8 { 2 } else if combat >= 5 { 1 } else { 0 };
    by_stat.max(armory.min(3) as usize)
}

/// A weapon for a soldier: their combat stat, at least what the Armory tier gives (the tier's
/// weapons alternate by `combat`, so squads mix two guns).
pub(crate) fn backup_weapon(g: &Game<'_>, combat: u8, armory: u8) -> Option<Weapon> {
    let tier = loadout_tier(combat, armory);
    let weapons = g.weapons();
    let find = |name: &str| weapons.iter().find(|w| w.name == name).map(|w| w.weapon);
    let names = LOADOUTS[tier];
    let first = (combat as usize) % 2;
    find(names[first])
        .or_else(|| names.iter().find_map(|n| find(n)))
        .or_else(|| (0..tier).rev().find_map(|t| LOADOUTS[t].iter().find_map(|n| find(n))))
}

/// Debug: the nearest called vehicle's lock state, stolen flag, driver and stage (to the log and
/// on screen).
pub(crate) fn debug_check_called(g: &Game<'_>, st: &ModState) -> String {
    let Ok(me_pos) = g.player().and_then(|p| p.position()) else { return String::from("[Debug] Not in the world.") };
    let all = [VehicleClass::Car, VehicleClass::Boat, VehicleClass::Heli, VehicleClass::Plane, VehicleClass::Seaplane];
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

#[cfg(test)]
mod land_watch_tests {
    use super::*;

    #[test]
    fn steady_descent_stays_ok() {
        let mut w = HeliLandWatch::default();
        // Far away: does not start clock.
        assert_eq!(w.check(60.0, 50.0, 2.0, 1_000, 16_000, 32_000), HeliLandVerdict::Ok);
        assert_eq!(w.started_ms, 0);
        // Overhead at z=48 m, descending 3 m every 2 s: never stalls.
        for step in 0..14u64 {
            let z = 48.0 - (step as f32) * 3.0;
            let t = 5_000 + step * 2_000;
            assert_eq!(w.check(8.0, z, 2.0, t, 16_000, 32_000), HeliLandVerdict::Ok);
        }
        // Almost down (over <= 3.5 m) stays Ok even past stall/max window.
        assert_eq!(w.check(4.0, 4.5, 2.0, 50_000, 16_000, 32_000), HeliLandVerdict::Ok);
    }

    #[test]
    fn hovering_or_swaying_triggers_stalled() {
        let mut w = HeliLandWatch::default();
        assert_eq!(w.check(15.0, 20.0, 2.0, 10_000, 16_000, 32_000), HeliLandVerdict::Ok);
        // Swaying laterally (15 m -> 42 m -> 20 m) at ~19–20 m altitude without descending 2 m.
        assert_eq!(w.check(42.0, 19.2, 2.0, 18_000, 16_000, 32_000), HeliLandVerdict::Ok);
        assert_eq!(w.check(20.0, 18.8, 2.0, 25_000, 16_000, 32_000), HeliLandVerdict::Ok);
        assert_eq!(w.check(25.0, 19.1, 2.0, 26_000, 16_000, 32_000), HeliLandVerdict::Stalled);
    }

    #[test]
    fn very_slow_descent_hits_max_timeout() {
        let mut w = HeliLandWatch::default();
        assert_eq!(w.check(10.0, 90.0, 2.0, 1_000, 16_000, 32_000), HeliLandVerdict::Ok);
        // Drops 2.5 m every 10 s (never trips 16 s stall, but exceeds 32 s budget).
        assert_eq!(w.check(10.0, 87.5, 2.0, 11_000, 16_000, 32_000), HeliLandVerdict::Ok);
        assert_eq!(w.check(10.0, 85.0, 2.0, 21_000, 16_000, 32_000), HeliLandVerdict::Ok);
        assert_eq!(w.check(10.0, 82.5, 2.0, 31_000, 16_000, 32_000), HeliLandVerdict::Ok);
        assert_eq!(w.check(10.0, 82.0, 2.0, 33_000, 16_000, 32_000), HeliLandVerdict::TimedOut);
        w.reset();
        assert_eq!(w.started_ms, 0);
        assert_eq!(w.phase, HeliLandPhase::Approach);
    }

    #[test]
    fn partner_prefers_backseat_beside_boss() {
        // 4-door SUV (3 rideable passenger seats): boss is in Passenger(1) -> partner gets
        // Passenger(2) (rear right backseat), NOT Passenger(0) (front passenger).
        let seat = pick_partner_seat_from(3, false, |s| s != Seat::Passenger(1));
        assert_eq!(seat, Some(Seat::Passenger(2)));
        // If Passenger(2) is taken, partner gets Passenger(1) (rear left backseat).
        let seat2 = pick_partner_seat_from(3, false, |s| s != Seat::Passenger(2));
        assert_eq!(seat2, Some(Seat::Passenger(1)));
        // Only if BOTH backseats are occupied does partner fall back to Passenger(0).
        let seat3 = pick_partner_seat_from(3, false, |s| s == Seat::Passenger(0));
        assert_eq!(seat3, Some(Seat::Passenger(0)));
        // Sea helicopter (boss up front in Passenger(0)): partner gets Passenger(1).
        let sea = pick_partner_seat_from(3, true, |s| s != Seat::Passenger(0));
        assert_eq!(sea, Some(Seat::Passenger(1)));
    }

    #[test]
    fn wrong_way_watchdog_detects_driving_away_stalls_and_far_drift() {
        let player = Vec3::new(0.0, 0.0, 5.0);
        let mut w = WrongWayWatch::default();

        // Approaching smoothly 75 m -> 60 m -> 45 m: always Ok.
        assert_eq!(w.step(Vec3::new(75.0, 0.0, 5.0), player, 1_000), WrongWayAction::Ok);
        assert_eq!(w.step(Vec3::new(60.0, 0.0, 5.0), player, 2_000), WrongWayAction::Ok);
        assert_eq!(w.step(Vec3::new(45.0, 0.0, 5.0), player, 3_000), WrongWayAction::Ok);

        // Suddenly turns around and drives away to 60 m (> 45 + 12 m): DirectOverride!
        assert_eq!(w.step(Vec3::new(60.0, 0.0, 5.0), player, 5_000), WrongWayAction::DirectOverride);

        // Continues driving far away (> 140 m): RepositionAhead!
        assert_eq!(w.step(Vec3::new(150.0, 0.0, 5.0), player, 10_000), WrongWayAction::RepositionAhead);

        // Stall test: sits at 55 m without moving for > 5 s -> DirectOverride.
        let mut w2 = WrongWayWatch::default();
        assert_eq!(w2.step(Vec3::new(55.0, 0.0, 5.0), player, 1_000), WrongWayAction::Ok);
        assert_eq!(w2.step(Vec3::new(55.5, 0.0, 5.0), player, 6_500), WrongWayAction::DirectOverride);
    }

    #[test]
    fn heading_points_toward_filters_away_facing_lanes() {
        let from = Vec3::new(0.0, -70.0, 5.0);
        let to = Vec3::new(0.0, 0.0, 5.0); // straight North (heading 0)
        assert!(heading_points_toward(0.0, from, to));
        assert!(heading_points_toward(0.5, from, to));
        assert!(!heading_points_toward(core::f32::consts::PI, from, to));
        assert!(!heading_points_toward(2.4, from, to));
    }

    #[test]
    fn enter_lockout_requires_on_foot_occupied_driver_and_free_passenger_seat() {
        assert!(should_lockout_enter(true, 4.5, 8.0, 0.5, true, true));
        assert!(!should_lockout_enter(false, 4.5, 8.0, 0.5, true, true)); // already in vehicle
        assert!(!should_lockout_enter(true, 10.0, 8.0, 0.5, true, true)); // too far
        assert!(!should_lockout_enter(true, 4.5, 8.0, 0.5, false, true)); // no driver to protect
        assert!(!should_lockout_enter(true, 4.5, 8.0, 0.5, true, false)); // no free passenger seat
        assert!(!should_lockout_enter(true, 4.5, 8.0, 12.0, true, true)); // speeding past
    }

    #[test]
    fn heli_vertical_takeoff_climbs_before_cruise() {
        // On ground at z=5 m (ground=5): MUST command straight vertical climb to z=50 m first.
        let cz = heli_takeoff_climb_target(Vec3::new(0.0, 0.0, 5.5), 5.0, None);
        assert_eq!(cz, Some(50.0));
        // Mid-climb at z=30 m: keep climbing to z=50 m.
        assert_eq!(heli_takeoff_climb_target(Vec3::new(0.0, 0.0, 30.0), 5.0, cz), Some(50.0));
        // Reached z=46.5 m (>= 50 - 4): vertical climb complete, transition to horizontal cruise!
        assert_eq!(heli_takeoff_climb_target(Vec3::new(0.0, 0.0, 46.5), 5.0, cz), None);
        // Already airborne at 15 m AGL (>= 10 m): mid-flight retarget skips vertical takeoff climb!
        assert_eq!(heli_takeoff_climb_target(Vec3::new(0.0, 0.0, 20.0), 5.0, None), None);
        // Already airborne at 40 m AGL: no extra vertical climb needed.
        assert_eq!(heli_takeoff_climb_target(Vec3::new(0.0, 0.0, 45.0), 5.0, None), None);
    }

    #[test]
    fn heli_midflight_waypoint_retarget_allows_climb_and_jump_bail_but_not_follow() {
        let old = (100.0, 200.0);
        let near = (105.0, 205.0);
        let far = (600.0, -400.0);
        assert!(!should_retarget_waypoint(near, old, Bail::None));
        assert!(should_retarget_waypoint(far, old, Bail::None));
        assert!(should_retarget_waypoint(far, old, Bail::Climbing));
        assert!(should_retarget_waypoint(far, old, Bail::Jump));
        assert!(!should_retarget_waypoint(far, old, Bail::Follow));
        assert!(!should_retarget_waypoint(far, old, Bail::Regroup));
    }

    #[test]
    fn gameplay_pad_guard_blocks_photo_mode_pause_menu_cutscenes_and_phone() {
        // Normal live gameplay: allowed.
        assert!(gameplay_pad_input_allowed(true, false, false, false, false));
        // GTA VI Photo Studio / Pause Menu / Map (`!owns_gameplay_pad`): BLOCKED!
        assert!(!gameplay_pad_input_allowed(false, false, false, false, false));
        // VIper Photo Mode / scripted camera (`cameras_rendering`): BLOCKED!
        assert!(!gameplay_pad_input_allowed(true, true, false, false, false));
        // Cutscene active: BLOCKED!
        assert!(!gameplay_pad_input_allowed(true, false, true, false, false));
        // Any VIper mod menu open: BLOCKED!
        assert!(!gameplay_pad_input_allowed(true, false, false, true, false));
        // 3D Phone or Stock GTA Phone open: BLOCKED!
        assert!(!gameplay_pad_input_allowed(true, false, false, false, true));
    }

    #[test]
    fn live_pickup_tracks_moving_player_and_stops_when_meeting_car() {
        let orig = Vec3::new(100.0, 100.0, 5.0);
        // Player walked 50 m toward the oncoming car, car is now 16 m flat & 1.5 m dz: MUST stop!
        let player_live = Vec3::new(150.0, 100.0, 5.0);
        let car_near = Vec3::new(166.0, 100.0, 6.5);
        assert_eq!(live_pickup_decision(car_near, orig, player_live), LivePickupAction::StopHere);

        // Overpass/bridge case: car is only 8 m horizontally away, BUT 8 m vertically below!
        // Must NOT falsely stop — keep driving/retargeting to reach player's elevation!
        let car_under_bridge = Vec3::new(108.0, 100.0, -3.0);
        assert_ne!(live_pickup_decision(car_under_bridge, orig, orig), LivePickupAction::StopHere);

        // Car is 60 m away and player walked 6 m from orig (> 5 m): must retarget immediately!
        let car_far = Vec3::new(210.0, 100.0, 5.0);
        assert_eq!(
            live_pickup_decision(car_far, orig, Vec3::new(106.0, 100.0, 5.0)),
            LivePickupAction::Retarget
        );
        // Player stayed within 5 m of dest and car is still approaching: keep going.
        assert_eq!(
            live_pickup_decision(car_far, orig, Vec3::new(103.0, 100.0, 5.0)),
            LivePickupAction::KeepGoing
        );
    }

    #[test]
    fn damp_braking_velocity_brings_moving_car_to_smooth_halt() {
        let mut v = Vec3::new(18.0, 0.0, 0.2);
        let mut steps = 0;
        while let Some(next) = damp_braking_velocity(v) {
            assert!(next.x < v.x, "each 100ms step must reduce speed");
            assert!(next.z <= 0.0, "braking must never launch car upward");
            v = next;
            steps += 1;
            assert!(steps <= 10, "must stop within 1.0 s");
        }
        assert!(steps >= 4 && steps <= 7, "should take ~0.4-0.7 s to halt smoothly, took {steps} ticks");
        assert!(v.x.abs() < 0.16 && v.y.abs() < 0.16);
    }

    #[test]
    fn sea_sparrow_prefers_open_water_and_recognizes_water_touchdown() {
        // Sea Sparrow with open water nearby MUST choose water (never highway bridge deck).
        assert!(choose_heli_landing_kind(true, true));
        // Sea Sparrow far inland (no open water) falls back to dry land.
        assert!(!choose_heli_landing_kind(true, false));
        // Regular land helicopter never chooses open water.
        assert!(!choose_heli_landing_kind(false, true));

        // Sea Sparrow floating calmly on open ocean (no dry ground hit, water at z=0.2) -> landed!
        assert!(heli_touchdown_surface_ok(0.8, 0.9, None, Some(0.2), true));
        // Sea Sparrow still 12 m over water -> NOT landed.
        assert!(!heli_touchdown_surface_ok(12.2, 0.5, None, Some(0.2), true));
        // Regular helicopter hovering over water -> NOT landed.
        assert!(!heli_touchdown_surface_ok(0.8, 0.5, None, Some(0.2), false));
        // Regular helicopter settled on dry ground -> landed!
        assert!(heli_touchdown_surface_ok(10.8, 0.4, Some(9.5), None, false));
    }

    #[test]
    fn two_seat_and_four_seat_boss_boarding_never_kicks_driver() {
        // 2-seat sports/hypercar/chopper/plane (1 passenger seat): boss gets Seat::Passenger(0).
        assert_eq!(
            pick_boss_passenger_seat(1, false, false, |s| s == Seat::Passenger(0)),
            Some(Seat::Passenger(0))
        );
        // 2-seat Sea Sparrow: boss gets Seat::Passenger(0) beside pilot.
        assert_eq!(
            pick_boss_passenger_seat(3, false, true, |_| true),
            Some(Seat::Passenger(0))
        );
        // 4-seat Luxury SUV: boss gets rear-right curbside backseat (2), NEVER driver or front seat.
        assert_eq!(
            pick_boss_passenger_seat(3, false, false, |_| true),
            Some(Seat::Passenger(2))
        );
        // Manager Luxury SUV with managers in 0 & 1: boss gets rear-right cabin seat 2!
        assert_eq!(
            pick_boss_passenger_seat(3, true, false, |s| s == Seat::Passenger(2)),
            Some(Seat::Passenger(2))
        );
    }

    #[test]
    fn owned_vehicle_theft_guard_clears_bogus_theft_only_in_grace_window() {
        let mut guard = OwnedVehicleTheftGuard::default();
        // On foot with 0 stars.
        assert_eq!(guard.step(None, 0, 1_000), (false, false));
        // Climb into owned P-996 LAZER / plane: just_boarded=true, 0 stars yet.
        assert_eq!(guard.step(Some(0xABCD), 0, 2_000), (true, false));
        // Game fires bogus 2-star aircraft theft 1.5 s later: MUST clear!
        assert_eq!(guard.step(Some(0xABCD), 2, 3_500), (false, true));
        // Still within 10 s grace window with 1 star: clears!
        assert_eq!(guard.step(Some(0xABCD), 1, 11_500), (false, true));
        // After 10 s grace window expires: real crimes are NOT suppressed!
        assert_eq!(guard.step(Some(0xABCD), 2, 13_000), (false, false));

        // Real 3-star shootout during grace window immediately ends grace and is NOT cleared!
        let mut guard2 = OwnedVehicleTheftGuard::default();
        assert_eq!(guard2.step(None, 0, 1_000), (false, false));
        assert_eq!(guard2.step(Some(0xBEEF), 0, 2_000), (true, false));
        assert_eq!(guard2.step(Some(0xBEEF), 3, 3_000), (false, false));
        assert_eq!(guard2.step(Some(0xBEEF), 2, 4_000), (false, false));

        // Boarding while ALREADY wanted (2 stars on foot): never clears existing wanted level!
        let mut guard3 = OwnedVehicleTheftGuard::default();
        assert_eq!(guard3.step(None, 2, 1_000), (false, false));
        assert_eq!(guard3.step(Some(0xCAFE), 2, 2_000), (true, false));
    }

    #[test]
    fn owned_vehicles_persist_after_handover_dedupe_cap_24_and_prune_deleted() {
        let mut owned: Vec<ScriptHandle> = Vec::new();
        let plane = ScriptHandle([0x1001, 1]);
        let car = ScriptHandle([0x1002, 1]);

        // Ignore ScriptHandle::NONE.
        record_owned_vehicle_handle(&mut owned, ScriptHandle::NONE);
        assert!(owned.is_empty());

        // Register Plane + Race Car at spawn, then re-register Plane on handover ("boss took the Plane"):
        // must stay present and deduplicated.
        record_owned_vehicle_handle(&mut owned, plane);
        record_owned_vehicle_handle(&mut owned, car);
        record_owned_vehicle_handle(&mut owned, plane);
        assert_eq!(owned, alloc::vec![car, plane]);

        // Cap at MAX_OWNED_VEHICLES (24), evicting oldest only.
        for i in 0..30u64 {
            record_owned_vehicle_handle(&mut owned, ScriptHandle([0x2000 + i, 1]));
        }
        assert_eq!(owned.len(), MAX_OWNED_VEHICLES);
        assert!(!owned.contains(&plane), "oldest evicted after 24 newer spawns");
        assert!(owned.contains(&ScriptHandle([0x2000 + 29, 1])));

        // Pruning drops ONLY handles whose entity no longer exists in the world.
        let kept_a = ScriptHandle([0x2000 + 28, 1]);
        let kept_b = ScriptHandle([0x2000 + 29, 1]);
        prune_owned_vehicle_handles(&mut owned, |h| h == kept_a || h == kept_b);
        assert_eq!(owned, alloc::vec![kept_a, kept_b]);
    }

    #[test]
    fn heli_damped_landing_kills_lateral_sway_and_descends_cleanly() {
        let spot = Vec3::new(100.0, 200.0, 10.0);
        // Swaying sideways at +8 m/s while 6 m off-center and 18 m AGL: stabilizer pulls back
        // toward spot and commands a brisk descent.
        let vp = Vec3::new(106.0, 204.0, 28.0);
        let cur = Vec3::new(8.0, 5.0, 0.5);
        let next = heli_damped_landing_velocity(vp, spot, cur, false).expect("active overhead");
        assert!(next.x < cur.x, "must damp positive X sway: {} -> {}", cur.x, next.x);
        assert!(next.y < cur.y, "must damp positive Y sway: {} -> {}", cur.y, next.y);
        assert!(next.z < 0.0, "must descend briskly, got vz={}", next.z);

        // Far away (> 58 m flat): does not interfere with normal cruise.
        assert!(heli_damped_landing_velocity(Vec3::new(200.0, 200.0, 30.0), spot, cur, false).is_none());
        // Outer direct-capture zone (flat = 45 m) with pure tangential orbit velocity (+15 m/s in Y
        // while offset in X): stabilizer MUST kill tangential orbit and steer radially (-X) & descend!
        let orbit_vp = Vec3::new(145.0, 200.0, 38.0);
        let orbit_vel = Vec3::new(0.0, 15.0, 0.0);
        let direct = heli_damped_landing_velocity(orbit_vp, spot, orbit_vel, false).expect("capture at 45 m");
        assert!(direct.x < -3.0, "must steer radially toward spot (-X), got vx={}", direct.x);
        assert!(direct.y < orbit_vel.y, "must kill tangential orbit velocity, got vy={}", direct.y);
        assert!(direct.z < 0.0, "must begin smooth descent immediately, got vz={}", direct.z);
        // On ground (<= 0.65 m AGL): does not push through terrain.
        assert!(heli_damped_landing_velocity(Vec3::new(100.0, 200.0, 10.4), spot, Vec3::new(0.0, 0.0, 0.0), false).is_none());
    }

    #[test]
    fn heli_no_fly_detours_around_prison_bases_and_full_vcia() {
        let assert_polyline_clear = |from: Vec3, dest: Vec3, wps: &[Vec3]| {
            let mut pts = vec![from];
            pts.extend_from_slice(wps);
            pts.push(dest);
            for pair in pts.windows(2) {
                for &(name, cx, cy, r) in &NO_FLY_ZONES {
                    if dist2d(dest.x, dest.y, cx, cy) < r {
                        continue;
                    }
                    assert!(
                        segment_hits_circle(pair[0], pair[1], cx, cy, r).is_none(),
                        "segment ({:.0},{:.0})->({:.0},{:.0}) still crosses {name}!",
                        pair[0].x, pair[0].y, pair[1].x, pair[1].y
                    );
                }
            }
        };

        // Straight across Leonida State Prison (-5155, 1690) with 0 stars: must detour cleanly.
        let from = Vec3::new(-5900.0, 1690.0, 100.0);
        let dest = Vec3::new(-4300.0, 1690.0, 100.0);
        let (wps, zone) = heli_plan_no_fly_detours(from, dest, 0).expect("must detour around prison");
        assert_eq!(zone, "Leonida State Prison");
        assert_polyline_clear(from, dest, &wps);

        // VCIA Runway 27 west-to-east (-4200, -258) -> (-1500, -258): MUST detour around full VCIA!
        let v_w = Vec3::new(-4200.0, -258.0, 90.0);
        let v_e = Vec3::new(-1500.0, -258.0, 90.0);
        let (vcia_ew, z1) = heli_plan_no_fly_detours(v_w, v_e, 0).expect("must detour VCIA E-W");
        assert_eq!(z1, "Vice City International Airport");
        assert_polyline_clear(v_w, v_e, &vcia_ew);

        // VCIA north-to-south across terminals (-2550, 700) -> (-2550, -1800): MUST detour cleanly!
        let v_n = Vec3::new(-2550.0, 700.0, 90.0);
        let v_s = Vec3::new(-2550.0, -1800.0, 90.0);
        let (vcia_ns, z2) = heli_plan_no_fly_detours(v_n, v_s, 1).expect("must detour VCIA N-S");
        assert_eq!(z2, "Vice City International Airport");
        assert_polyline_clear(v_n, v_s, &vcia_ns);

        // VCIA diagonal NW-to-SE (-3900, 500) -> (-1600, -1600): MUST clear both VCIA circles!
        let v_nw = Vec3::new(-3900.0, 500.0, 90.0);
        let v_se = Vec3::new(-1600.0, -1600.0, 90.0);
        let (vcia_diag, z3) = heli_plan_no_fly_detours(v_nw, v_se, 0).expect("must detour VCIA diagonal");
        assert_eq!(z3, "Vice City International Airport");
        assert_polyline_clear(v_nw, v_se, &vcia_diag);

        // High wanted level (>= 3): fly direct.
        assert!(heli_plan_no_fly_detours(from, dest, 3).is_none());
        assert!(heli_plan_no_fly_detours(v_w, v_e, 3).is_none());

        // Destination explicitly inside the prison: fly direct.
        let inside = Vec3::new(-5155.0, 1690.0, 25.0);
        assert!(heli_plan_no_fly_detours(from, inside, 0).is_none());

        // Route far from all restricted zones: fly direct.
        assert!(heli_avoid_no_fly(Vec3::new(-2340.0, -5990.0, 80.0), Vec3::new(-2600.0, -5900.0, 80.0), 0).is_none());

        // Route crossing Mile Zero Air Station (-7005, -6550): detours cleanly.
        let mz_a = Vec3::new(-8000.0, -6550.0, 80.0);
        let mz_b = Vec3::new(-6000.0, -6550.0, 80.0);
        let (mz_wps, mz_z) = heli_plan_no_fly_detours(mz_a, mz_b, 1).expect("must detour Mile Zero");
        assert_eq!(mz_z, "Mile Zero Air Station");
        assert_polyline_clear(mz_a, mz_b, &mz_wps);
    }

    #[test]
    fn request_payment_chain_deducts_wallet_then_buckme_then_vault_or_refuses() {
        // 1. Wallet alone covers it.
        assert_eq!(
            plan_request_payment(3_000, 5_000, 50_000, 100_000),
            Some(PaymentBreakdown { from_wallet: 3_000, from_buckme: 0, from_vault: 0 })
        );
        // 2. Wallet + BuckMe covers it (Vault untouched).
        assert_eq!(
            plan_request_payment(8_000, 2_000, 10_000, 100_000),
            Some(PaymentBreakdown { from_wallet: 2_000, from_buckme: 6_000, from_vault: 0 })
        );
        // 3. Wallet + BuckMe + Gang Vault all needed in exact priority order.
        let split = plan_request_payment(12_000, 1_500, 4_500, 10_000).unwrap();
        assert_eq!(split, PaymentBreakdown { from_wallet: 1_500, from_buckme: 4_500, from_vault: 6_000 });
        assert_eq!(split.summary(), "Wallet $1,500 + BuckMe $4,500 + Vault $6,000");
        // 4. Unified save (BuckMe == 0): Wallet -> Gang Vault.
        assert_eq!(
            plan_request_payment(5_000, 1_000, 0, 10_000),
            Some(PaymentBreakdown { from_wallet: 1_000, from_buckme: 0, from_vault: 4_000 })
        );
        // 5. Insufficient combined funds -> None (deduct nothing!).
        assert_eq!(plan_request_payment(10_000, 1_000, 2_000, 6_999), None);
    }

    #[test]
    fn every_garage_item_maps_to_recurring_specialist() {
        assert_eq!(specialist_for_garage_item(0).name, "Carmen");
        assert_eq!(specialist_for_garage_item(1).name, "Carmen");
        assert_eq!(specialist_for_garage_item(2).name, "Marco");
        assert_eq!(specialist_for_garage_item(3).name, "Rico");
        assert_eq!(specialist_for_garage_item(4).name, "Morales");
        assert_eq!(specialist_for_garage_item(5).name, "Vega");
        assert_eq!(specialist_for_garage_item(9).name, "Vega");
        assert_eq!(specialist_for_garage_item(10).name, "Rico");
        for i in 0..GARAGE.len() {
            let s = specialist_for_garage_item(i);
            assert_ne!(s.model_hash, 0);
            assert_ne!(s.fallback_model_hash, 0);
            assert_eq!(specialist_for_model_hash(s.model_hash), Some(s));
            assert_eq!(specialist_for_model_hash(s.fallback_model_hash), Some(s));
        }
    }

    #[test]
    fn speedboat_prefers_speeder_700_gt() {
        assert_eq!(GARAGE[4].label, "Speedboat");
        assert_eq!(GARAGE[4].names[0], "Speeder 700 GT");
        assert!(catalog_matches("Speeder 700 GT", "Pegassi Speeder 700 GT", GARAGE[4].names[0]));
    }

    #[test]
    fn waiting_driver_auto_departs_when_boss_boards_other_vehicle() {
        // Boss boarded a different vehicle (e.g. Speedboat 0x2222) while Sea Heli (0x1111) waits: depart!
        assert!(should_auto_depart_for_other_vehicle(
            DeliveryStage::Waiting,
            true,
            false,
            0x1111,
            Some(0x2222),
        ));
        // Boss boarded THIS vehicle -> do NOT depart!
        assert!(!should_auto_depart_for_other_vehicle(
            DeliveryStage::Waiting,
            true,
            false,
            0x1111,
            Some(0x1111),
        ));
        // Boss on foot -> stay waiting!
        assert!(!should_auto_depart_for_other_vehicle(
            DeliveryStage::Waiting,
            true,
            false,
            0x1111,
            None,
        ));
        // Boss took the wheel (no chauffeured driver) -> never depart!
        assert!(!should_auto_depart_for_other_vehicle(
            DeliveryStage::Waiting,
            true,
            true,
            0x1111,
            Some(0x2222),
        ));
        // Still en route (`Driving`) -> keep approaching, don't auto-depart!
        assert!(!should_auto_depart_for_other_vehicle(
            DeliveryStage::Driving,
            true,
            false,
            0x1111,
            Some(0x2222),
        ));
    }

    #[test]
    fn driver_profiles_give_fast_race_cars_and_clean_overtaking_during_chases() {
        let suv_calm = driver_profile_for(2, 0);
        let race_calm = driver_profile_for(10, 0);
        let suv_chase = driver_profile_for(2, 2);
        let race_chase = driver_profile_for(10, 3);

        assert!(race_calm.speed_mps >= 40.0 && race_calm.speed_mps > suv_calm.speed_mps);
        assert!(race_calm.racing_mod >= 0.80 && race_calm.aggressiveness <= 0.70);
        assert!(suv_chase.speed_mps >= 45.0 && race_chase.speed_mps > suv_chase.speed_mps);
        assert!(race_chase.aggressiveness <= 0.80 && race_chase.racing_mod >= 0.90);
        // Both Race and Escape MUST keep vehicle/empty-car/object avoidance (0x4 | 0x8 | 0x20)
        // and MUST NOT set 0x40000 (TakeShortestPath off-road/ramming chaos)!
        let avoid_bits = 0x4 | 0x8 | 0x20;
        assert_eq!(race_calm.flags & avoid_bits, avoid_bits);
        assert_eq!(race_chase.flags & avoid_bits, avoid_bits);
        assert_eq!(race_calm.flags & 0x40000, 0);
        assert_eq!(race_chase.flags & 0x40000, 0);
        // Escape flags still strip timid ped/light stops (0x2 | 0x10 | 0x80) so drivers don't freeze at lights or cops!
        let timid_chase = 0x1 | 0x2 | 0x10 | 0x80;
        assert_eq!(suv_chase.flags & timid_chase, 0);
        assert_eq!(race_chase.flags & timid_chase, 0);
    }
}

#[cfg(test)]
mod named_driver_tests {
    use super::named_driver_for_garage_idx;

    #[test]
    fn named_driver_matches_tb_hero_drv() {
        assert_eq!(named_driver_for_garage_idx(0), Some("Carmen"));  // Caracara 4x4 (art 1)
        assert_eq!(named_driver_for_garage_idx(1), Some("Carmen"));  // Dominator GT (art 2)
        assert_eq!(named_driver_for_garage_idx(2), Some("Marco"));   // Baller ST-D (art 3)
        assert_eq!(named_driver_for_garage_idx(3), Some("Rico"));    // '96 Infernus (art 4)
        assert_eq!(named_driver_for_garage_idx(4), Some("Morales")); // Speeder 700 GT (art 11)
        assert_eq!(named_driver_for_garage_idx(5), Some("Vega"));    // SuperVolito (art 12)
        assert_eq!(named_driver_for_garage_idx(6), Some("Vega"));    // Nimbus (art 14)
        assert_eq!(named_driver_for_garage_idx(7), Some("Rico"));    // Emerus (art 5)
        assert_eq!(named_driver_for_garage_idx(8), Some("Vega"));    // Mammoth Dodo (art 15)
        assert_eq!(named_driver_for_garage_idx(9), Some("Vega"));    // Sea Sparrow (art 13)
        assert_eq!(named_driver_for_garage_idx(10), Some("Rico"));   // Itali RSX (art 6)
        assert_eq!(named_driver_for_garage_idx(11), Some("Carmen")); // Sanchez (art 8)
        assert_eq!(named_driver_for_garage_idx(12), Some("Rico"));   // Double-T (art 9)
        assert_eq!(named_driver_for_garage_idx(13), Some("Carmen")); // Sovereign 107 (art 10)
        assert_eq!(named_driver_for_garage_idx(14), Some("Carmen")); // Phantom Custom (art 7)
        assert_eq!(named_driver_for_garage_idx(15), None);           // Solo / fallback
        assert_eq!(named_driver_for_garage_idx(99), None);           // Fallback
    }
}
