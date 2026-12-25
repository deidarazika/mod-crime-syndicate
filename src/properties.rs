//! v0.6.6 — Empire Properties, Safehouses, Vice Tower HQ & Front Businesses.
//!
//! Standalone real-estate money-sink & money-laundering framework inspired by `viper-mods/mod-safehouses`
//! (with automatic coexistence when `mod-safehouses` is also installed so blips/doors never collide):
//! - **Syndicate Safehouses** ($250K–$1.5M) & **The Vice Tower HQ** ($5M prestige sink):
//!   Zero-Heat Sanctuary (auto-clears wanted level inside), Sleep & Autosave (+8h + heal + save),
//!   Syndicate Armory (full heal + ammo refill + 2 body armor), 3-slot Wardrobe (`viper::appearance::Outfit`),
//!   Clear Interior NPCs, optional House Guards (up to 2 idle named syndicate soldiers outside), and
//!   Vice Tower Rooftop Chopper spawn.
//! - **Front Businesses** (5 curated Leonida locations + **"Buy Current Location"** anywhere on the map):
//!   - **Gas Station / Auto Shop** ($350K): FREE instant Vehicle Repair + Wash + 1 Body Armor, +$25K/3h launder, +$6.5K/12h clean.
//!   - **Restaurant / Diner** ($300K): FREE Hot Meal Full Heal + +3 Crew Morale, +$20K/3h launder, +$5.5K/12h clean.
//!   - **Gym / Fight Club** ($400K): FREE 10-min Infinite Stamina Workout + Full Heal + 15% faster Elite training, +$28K/3h launder, +$7K/12h clean.
//!   - **Pawn Shop / Surplus** ($500K): FREE Full Ammo + 2 Body Armor + 15% discount on garage calls & heist preps, +$38K/3h launder, +$9K/12h clean.
//!   - **Nightclub / VIP Lounge** ($1.2M): FREE VIP Heal + +4 Crew Morale + bonus launder sweep, +$85K/3h launder, +$18K/12h clean.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::appearance::{Item as OutfitItem, Outfit};
use viper::{Blip, BlipType, Game, Model, Player, Result, ScriptHandle, Seat, Vec3};

use crate::{
    cs_notify, empire, fmt_money, sanitize_field, save_store, ModState, SoldierStatus,
};

pub(crate) const STORE_PROPERTIES: &str = "syndicate.properties";
/// v0.7.0: persisted custom coordinates pinned by the player for catalog Safehouses, HQ & Fronts.
pub(crate) const STORE_PROP_PINS: &str = "syndicate.prop_pins";
/// Radius inside/around an owned Safehouse or Tower HQ where break-in alarms & trespass wanted are suppressed.
pub(crate) const SAFEHOUSE_ALARM_RADIUS_M: f32 = 34.0;

/// Maximum custom player-bought locations ("Buy Current Location").
pub(crate) const MAX_CUSTOM_PROPERTIES: usize = 24;
/// Minimum spacing between two owned properties when buying your current spot.
pub(crate) const MIN_BUY_HERE_SPACING_M: f32 = 25.0;
/// Radius around an owned property where on-site perks & Zero-Heat Sanctuary apply.
pub(crate) const PROPERTY_INTERACT_RADIUS_M: f32 = 28.0;
/// Radius at which a driving player triggers automatic Gas Station repair + wash.
pub(crate) const GAS_AUTO_SERVICE_RADIUS_M: f32 = 22.0;
/// Radius around a Safehouse / Vice Tower HQ where optional House Guards spawn / despawn.
const HOUSE_GUARD_SPAWN_R: f32 = 45.0;
const HOUSE_GUARD_DESPAWN_R: f32 = 95.0;
/// How often owned Front Businesses & Vice Tower HQ launder Dirty Cash (3 game hours).
pub(crate) const LAUNDER_INTERVAL_MIN: u64 = 180;
/// How often owned Front Businesses & Vice Tower HQ pay clean legitimate revenue (12 game hours).
pub(crate) const REVENUE_INTERVAL_MIN: u64 = 720;
/// Real-time duration of the Gym Workout Infinite Stamina buff (10 real minutes).
const GYM_STAMINA_BUFF_MS: u64 = 10 * 60 * 1000;
/// Cooldown between automatic Gas Station repairs (25 s).
const GAS_AUTO_COOLDOWN_MS: u64 = 25_000;
/// Cooldown between on-site interactive owner perks (4 s).
const PERK_COOLDOWN_MS: u64 = 4_000;
/// Cooldown between morale boosts from Restaurant / Nightclub (120 s).
const MORALE_PERK_COOLDOWN_MS: u64 = 120_000;
/// Cooldown between Zero-Heat Sanctuary clears while inside a Safehouse / Tower HQ (2 s).
const SANCTUARY_COOLDOWN_MS: u64 = 2_000;

/// Laundering base cut with Front Businesses (street default without fronts is 15%).
pub(crate) const FRONT_BASE_LAUNDER_CUT_PCT: u8 = 12;
pub(crate) const FRONT_MIN_LAUNDER_CUT_SOLO_PCT: u8 = 3;
pub(crate) const FRONT_MIN_LAUNDER_CUT_ACCOUNTANT_PCT: u8 = 2;
/// Training duration reduction when owning any Gym / Fight Club front.
pub(crate) const GYM_TRAINING_SPEEDUP_PCT: u8 = 15;
/// Cost discount on garage call-ins & heist preps when owning any Pawn Shop front.
pub(crate) const PAWN_DISCOUNT_PCT: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum PropertyKind {
    Safehouse = 0,
    TowerHq = 1,
    GasStation = 2,
    Restaurant = 3,
    Gym = 4,
    PawnShop = 5,
    Nightclub = 6,
}

impl PropertyKind {
    pub(crate) const BUY_HERE_KINDS: [PropertyKind; 6] = [
        PropertyKind::Safehouse,
        PropertyKind::GasStation,
        PropertyKind::Restaurant,
        PropertyKind::Gym,
        PropertyKind::PawnShop,
        PropertyKind::Nightclub,
    ];

    pub(crate) const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::TowerHq,
            2 => Self::GasStation,
            3 => Self::Restaurant,
            4 => Self::Gym,
            5 => Self::PawnShop,
            6 => Self::Nightclub,
            _ => Self::Safehouse,
        }
    }

    pub(crate) const fn to_u8(self) -> u8 {
        self as u8
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Safehouse => "Safehouse",
            Self::TowerHq => "Vice Tower HQ",
            Self::GasStation => "Gas Station",
            Self::Restaurant => "Restaurant",
            Self::Gym => "Gym",
            Self::PawnShop => "Pawn Shop",
            Self::Nightclub => "Nightclub",
        }
    }

    pub(crate) const fn short_tag(self) -> &'static str {
        match self {
            Self::Safehouse => "SAFEHOUSE",
            Self::TowerHq => "TOWER HQ",
            Self::GasStation => "AUTO FRONT",
            Self::Restaurant => "DINER FRONT",
            Self::Gym => "GYM FRONT",
            Self::PawnShop => "PAWN FRONT",
            Self::Nightclub => "CLUB FRONT",
        }
    }

    pub(crate) const fn is_safehouse_like(self) -> bool {
        matches!(self, Self::Safehouse | Self::TowerHq)
    }

    pub(crate) const fn is_front_business(self) -> bool {
        matches!(
            self,
            Self::GasStation | Self::Restaurant | Self::Gym | Self::PawnShop | Self::Nightclub
        )
    }

    /// Standard acquisition price when claiming your current location.
    /// v0.6.7: Front businesses are expensive, high-impact laundering milestones!
    pub(crate) const fn buy_here_price(self) -> u32 {
        match self {
            Self::Safehouse => 250_000,
            Self::TowerHq => 5_000_000,
            Self::GasStation => 600_000,
            Self::Restaurant => 450_000,
            Self::Gym => 750_000,
            Self::PawnShop => 950_000,
            Self::Nightclub => 1_800_000,
        }
    }

    /// v0.6.8: Dirty Cash boss-net laundering capacity added per 3-hour cycle (8 cycles/day):
    /// - Front Businesses: `$20K–$40K / day` base (`+50%` with The Accountant!).
    /// - The Vice Tower HQ: `$48K / day` (`$6K / 3h`) base (`$72K / day` with The Accountant!).
    pub(crate) const fn launder_per_3h(self) -> u64 {
        match self {
            Self::Safehouse => 0,
            Self::TowerHq => 6_000,     // $48K/day base ($72K/day w/ Accountant)
            Self::GasStation => 3_000,  // $24K/day base ($36K/day w/ Accountant)
            Self::Restaurant => 2_500,  // $20K/day base ($30K/day w/ Accountant)
            Self::Gym => 3_500,         // $28K/day base ($42K/day w/ Accountant)
            Self::PawnShop => 4_000,    // $32K/day base ($48K/day w/ Accountant)
            Self::Nightclub => 5_000,   // $40K/day base ($60K/day w/ Accountant)
        }
    }

    /// Legitimate clean passive revenue paid every 12 game hours.
    pub(crate) const fn clean_revenue_12h(self) -> u64 {
        match self {
            Self::Safehouse => 0,
            Self::TowerHq => 18_000,
            Self::GasStation => 4_500,
            Self::Restaurant => 3_500,
            Self::Gym => 5_000,
            Self::PawnShop => 6_500,
            Self::Nightclub => 12_000,
        }
    }

    /// Concise perk summary shown in Phone UI & Classic Menu.
    pub(crate) const fn perk_summary(self) -> &'static str {
        match self {
            Self::Safehouse => "CLEAN MONEY ONLY. Zero-Heat Sanctuary, Sleep/Save, Armory, Wardrobe & Guards",
            Self::TowerHq => "CLEAN MONEY ONLY. Safehouse + Rooftop Chopper, $48K/day ($6K/3h) launder (+50% w/ Accountant)",
            Self::GasStation => "FREE Repair & Wash + Armor, $24K/day ($3K/3h) launder (+50% w/ Accountant)",
            Self::Restaurant => "FREE Hot Meal + +3 Morale, $20K/day ($2.5K/3h) launder (+50% w/ Accountant)",
            Self::Gym => "FREE 10m Inf Stamina + 15% faster training, $28K/day ($3.5K/3h) launder (+50% w/ Accountant)",
            Self::PawnShop => "FREE Ammo/Armor + 15% garage/prep discount, $32K/day ($4K/3h) launder (+50% w/ Accountant)",
            Self::Nightclub => "FREE VIP Heal/Morale + Sweep, $40K/day ($5K/3h) launder (+50% w/ Accountant)",
        }
    }

    pub(crate) const fn on_site_cta(self) -> &'static str {
        match self {
            Self::Safehouse => "Syndicate Armory (Heal + Ammo + Armor)",
            Self::TowerHq => "HQ Armory (Heal + Ammo + Armor)",
            Self::GasStation => "Free Vehicle Repair, Wash & Armor",
            Self::Restaurant => "Free Hot Meal (Full Heal + Crew Morale)",
            Self::Gym => "Free Workout (Full Heal + 10m Inf Stamina)",
            Self::PawnShop => "Free Ammo Refill & 2x Body Armor",
            Self::Nightclub => "VIP Lounge (Heal + Morale + Launder Sweep)",
        }
    }

    fn blip_style(self) -> BlipType {
        match self {
            Self::Safehouse => BlipType::GREEN,
            Self::TowerHq => BlipType::YELLOW,
            Self::GasStation | Self::Restaurant | Self::Gym | Self::PawnShop | Self::Nightclub => {
                BlipType::BLUE
            }
        }
    }
}

/// One curated Leonida Empire Property in the built-in real estate catalog.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CatalogProperty {
    #[allow(dead_code)]
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) district: &'static str,
    pub(crate) kind: PropertyKind,
    pub(crate) price: u32,
    pub(crate) pos: [f32; 3],
    pub(crate) heading: f32,
    /// Optional lobby / street entry coordinate (e.g. Hotel Suite 701 elevator).
    pub(crate) lobby: Option<[f32; 3]>,
    /// Optional chopper spawn pad (Vice Tower HQ).
    pub(crate) helipad: Option<[f32; 3]>,
}

/// 10 verified Leonida real-estate locations (Safehouses, Vice Tower HQ, and all 5 Front Business types).
pub(crate) const CATALOG_PROPERTIES: &[CatalogProperty] = &[
    CatalogProperty {
        id: "watson_bay",
        name: "Leonida Keys — Modest Stash House",
        district: "Key Lento / Keys (Starter)",
        kind: PropertyKind::Safehouse,
        price: 250_000,
        pos: [-2202.06, -5238.58, 3.50],
        heading: 180.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "calder_condo",
        name: "Vice Beach — Mid-Tier Condo",
        district: "Vice Beach (Mid-Tier)",
        kind: PropertyKind::Safehouse,
        price: 450_000,
        pos: [1840.19, 347.09, 3.90],
        heading: 90.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "north_vice_compound",
        name: "North Vice — Mid-High Compound",
        district: "North Vice / Industrial",
        kind: PropertyKind::Safehouse,
        price: 750_000,
        pos: [-773.90, 1138.60, 3.10],
        heading: 0.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "suite_701",
        name: "Vice Beach — High-End Penthouse",
        district: "Vice Beach / Ocean View (Luxury)",
        kind: PropertyKind::Safehouse,
        price: 1_500_000,
        pos: [2001.47, 1588.82, 25.72],
        heading: 270.0,
        lobby: Some([1987.31, 1588.54, 4.54]),
        helipad: None,
    },
    CatalogProperty {
        id: "vice_tower_hq",
        name: "Ardler Estate — Flagship HQ",
        district: "Vice Beach / Ardler (Flagship HQ)",
        kind: PropertyKind::TowerHq,
        price: 5_000_000,
        pos: [1438.60, 2111.10, 5.00],
        heading: 180.0,
        lobby: None,
        helipad: Some([1456.0, 2118.0, 5.50]),
    },
    CatalogProperty {
        id: "keys_gas",
        name: "Sunlite Auto & Fuel Front",
        district: "Vice Beach / Sunlite (Verified Enterable)",
        kind: PropertyKind::GasStation,
        price: 600_000,
        pos: [1914.70, 415.46, 7.72],
        heading: 45.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "southside_diner",
        name: "Southside Corner Diner",
        district: "Southside (Verified Enterable)",
        kind: PropertyKind::Restaurant,
        price: 450_000,
        pos: [-1356.46, -726.73, 4.48],
        heading: 90.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "vice_beach_gym",
        name: "Big Day Fight Club & Gym",
        district: "North Leonida / Big Day (Verified Enterable)",
        kind: PropertyKind::Gym,
        price: 750_000,
        pos: [-2787.20, 4519.99, 24.24],
        heading: 180.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "sunrise_pawn",
        name: "Sunrise Pawn & Surplus",
        district: "Sunrise (Verified Enterable)",
        kind: PropertyKind::PawnShop,
        price: 950_000,
        pos: [-947.42, -930.32, 3.20],
        heading: 270.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "velvet_palm_club",
        name: "Velvet Palm VIP Club",
        district: "Vice City (Verified Enterable)",
        kind: PropertyKind::Nightclub,
        price: 1_800_000,
        pos: [-1139.60, -971.80, 2.40],
        heading: 180.0,
        lobby: None,
        helipad: None,
    },
    // v1.0.0-beta.7: Additional verified enterable GTA VI 1.0.2.1 safehouses from viper-mods/mod-safehouses
    // (skipping Jason's House to avoid story conflicts).
    CatalogProperty {
        id: "rauls_houseboat",
        name: "Raul's Houseboat",
        district: "Vice Harbor (Verified Enterable)",
        kind: PropertyKind::Safehouse,
        price: 320_000,
        pos: [-785.47, -1984.69, 1.31],
        heading: 0.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "kingfishers_stilt",
        name: "Kingfishers Stilt House",
        district: "Leonida Keys (Verified Enterable)",
        kind: PropertyKind::Safehouse,
        price: 380_000,
        pos: [79.04, -3049.01, 2.40],
        heading: 0.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "lake_view_cabin",
        name: "Lake View Cabin",
        district: "North Leonida / Lake (Verified Enterable)",
        kind: PropertyKind::Safehouse,
        price: 420_000,
        pos: [-2019.21, 7045.94, 41.80],
        heading: 180.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "hillside_winery",
        name: "Hillside Winery House",
        district: "Leonida Hills (Verified Enterable)",
        kind: PropertyKind::Safehouse,
        price: 920_000,
        pos: [-3866.96, 5318.86, 56.51],
        heading: 90.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "watson_bay_west",
        name: "Watson Bay Safehouse (West)",
        district: "Watson Bay (Verified Enterable)",
        kind: PropertyKind::Safehouse,
        price: 340_000,
        pos: [-4582.70, -2945.79, 2.40],
        heading: 180.0,
        lobby: None,
        helipad: None,
    },
    CatalogProperty {
        id: "grayson_motel",
        name: "Grayson Motel Hideout",
        district: "North County (Verified Enterable)",
        kind: PropertyKind::Safehouse,
        price: 260_000,
        pos: [-4238.50, 7337.77, 51.92],
        heading: 0.0,
        lobby: None,
        helipad: None,
    },
];

/// A player-bought property claimed anywhere in Leonida ("Buy Current Location").
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CustomProperty {
    pub(crate) id: u32,
    pub(crate) kind: PropertyKind,
    pub(crate) name: String,
    pub(crate) pos: [f32; 3],
    pub(crate) heading: f32,
}

/// Unified reference to either a curated catalog property or a custom player-bought property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PropertyRef {
    Catalog(usize),
    Custom(usize),
}

impl PropertyRef {
    /// Encodes as a single flat index (`0..CATALOG_PROPERTIES.len()` for catalog,
    /// `100 + idx` for custom) for Phone UI `data-idx` dispatch.
    pub(crate) fn to_wire_idx(self) -> usize {
        match self {
            Self::Catalog(i) => i,
            Self::Custom(i) => 100 + i,
        }
    }

    pub(crate) fn from_wire_idx(idx: usize) -> Option<Self> {
        if idx < CATALOG_PROPERTIES.len() {
            Some(Self::Catalog(idx))
        } else if idx >= 100 && idx - 100 < MAX_CUSTOM_PROPERTIES {
            Some(Self::Custom(idx - 100))
        } else {
            None
        }
    }
}

/// Saved outfit slot (list of `(item_hash, variant)` tuples from `viper::appearance::Outfit`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SavedOutfit {
    pub(crate) items: Vec<(u32, u32)>,
}

/// Persisted Empire Properties, Safehouses & Front Businesses state (`STORE_PROPERTIES`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PropertiesState {
    /// Bitmask of owned `CATALOG_PROPERTIES` (bit `i` -> `CATALOG_PROPERTIES[i]`).
    pub(crate) owned_catalog: u32,
    /// Player-claimed locations via "Buy Current Location" (up to 24).
    pub(crate) custom: Vec<CustomProperty>,
    pub(crate) next_custom_id: u32,
    /// Spawn up to 2 idle syndicate soldiers outside owned Safehouses / Tower HQ when visiting.
    pub(crate) house_guards: bool,
    /// Game minute of last automated Front Business / Tower HQ laundering tick.
    pub(crate) last_launder_min: u64,
    /// Game minute of last automated 12h clean revenue payout.
    pub(crate) last_revenue_min: u64,
    /// Lifetime dirty cash laundered through owned properties.
    pub(crate) total_laundered: u64,
    /// Lifetime clean passive revenue earned by owned properties.
    pub(crate) total_front_revenue: u64,
    /// 3 persistent Wardrobe outfit slots usable inside any owned Safehouse / Vice Tower HQ.
    pub(crate) wardrobe: [SavedOutfit; 3],
    /// v0.7.0: player-pinned coordinate overrides `(catalog_idx, [x, y, z], heading)` for any
    /// catalog Safehouse, Vice Tower HQ, or Front Business (persisted in `STORE_PROP_PINS`).
    pub(crate) catalog_overrides: Vec<(usize, [f32; 3], f32)>,
}

impl Default for PropertiesState {
    fn default() -> Self {
        Self {
            owned_catalog: 0,
            custom: Vec::new(),
            next_custom_id: 1,
            house_guards: true,
            last_launder_min: 0,
            last_revenue_min: 0,
            total_laundered: 0,
            total_front_revenue: 0,
            wardrobe: [SavedOutfit::default(), SavedOutfit::default(), SavedOutfit::default()],
            catalog_overrides: Vec::new(),
        }
    }
}

impl PropertiesState {
    /// Returns `(pos, heading, lobby, helipad)` for catalog property `idx`, honoring any player pin!
    pub(crate) fn effective_catalog_loc(&self, idx: usize) -> Option<([f32; 3], f32, Option<[f32; 3]>, Option<[f32; 3]>)> {
        let p = CATALOG_PROPERTIES.get(idx)?;
        if let Some(&(_, pos, hdg)) = self.catalog_overrides.iter().find(|&&(i, _, _)| i == idx) {
            let helipad = if p.kind == PropertyKind::TowerHq {
                Some([pos[0] + 10.0, pos[1] + 6.0, pos[2] + 0.5])
            } else {
                None
            };
            Some((pos, hdg, None, helipad))
        } else {
            Some((p.pos, p.heading, p.lobby, p.helipad))
        }
    }

    pub(crate) fn is_catalog_pinned(&self, idx: usize) -> bool {
        self.catalog_overrides.iter().any(|&(i, _, _)| i == idx)
    }

    pub(crate) fn pin_catalog_property(&mut self, idx: usize, pos: [f32; 3], heading: f32) -> bool {
        if idx >= CATALOG_PROPERTIES.len() {
            return false;
        }
        if let Some(slot) = self.catalog_overrides.iter_mut().find(|(i, _, _)| *i == idx) {
            slot.1 = pos;
            slot.2 = heading;
        } else {
            self.catalog_overrides.push((idx, pos, heading));
        }
        true
    }

    pub(crate) fn reset_catalog_pin(&mut self, idx: usize) -> bool {
        let before = self.catalog_overrides.len();
        self.catalog_overrides.retain(|&(i, _, _)| i != idx);
        self.catalog_overrides.len() != before
    }

    pub(crate) fn encode_pins(&self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(self.catalog_overrides.len());
        for &(i, pos, hdg) in &self.catalog_overrides {
            parts.push(format!("{i}~{:.2}~{:.2}~{:.2}~{:.1}", pos[0], pos[1], pos[2], hdg));
        }
        parts.join(";")
    }

    pub(crate) fn load_pins_from(&mut self, raw: &str) {
        self.catalog_overrides.clear();
        for entry in raw.trim().split(';').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = entry.split('~').collect();
            if f.len() < 5 {
                continue;
            }
            if let (Ok(idx), Ok(x), Ok(y), Ok(z), Ok(h)) = (
                f[0].parse::<usize>(),
                f[1].parse::<f32>(),
                f[2].parse::<f32>(),
                f[3].parse::<f32>(),
                f[4].parse::<f32>(),
            ) {
                if idx < CATALOG_PROPERTIES.len() && x.is_finite() && y.is_finite() && z.is_finite() && h.is_finite() {
                    self.pin_catalog_property(idx, [x, y, z], h);
                }
            }
        }
    }
    pub(crate) fn is_catalog_owned(&self, idx: usize) -> bool {
        idx < CATALOG_PROPERTIES.len() && (self.owned_catalog & (1u32 << idx)) != 0
    }

    pub(crate) fn set_catalog_owned(&mut self, idx: usize) {
        if idx < CATALOG_PROPERTIES.len() {
            self.owned_catalog |= 1u32 << idx;
        }
    }

    pub(crate) fn owned_count(&self) -> usize {
        let mut n = 0usize;
        for i in 0..CATALOG_PROPERTIES.len() {
            if self.is_catalog_owned(i) {
                n += 1;
            }
        }
        n + self.custom.len()
    }

    pub(crate) fn owns_tower_hq(&self) -> bool {
        for (i, p) in CATALOG_PROPERTIES.iter().enumerate() {
            if p.kind == PropertyKind::TowerHq && self.is_catalog_owned(i) {
                return true;
            }
        }
        self.custom.iter().any(|c| c.kind == PropertyKind::TowerHq)
    }

    pub(crate) fn count_kind(&self, kind: PropertyKind) -> usize {
        let mut n = 0usize;
        for (i, p) in CATALOG_PROPERTIES.iter().enumerate() {
            if p.kind == kind && self.is_catalog_owned(i) {
                n += 1;
            }
        }
        n + self.custom.iter().filter(|c| c.kind == kind).count()
    }

    pub(crate) fn owned_front_count(&self) -> usize {
        let mut n = 0usize;
        for (i, p) in CATALOG_PROPERTIES.iter().enumerate() {
            if p.kind.is_front_business() && self.is_catalog_owned(i) {
                n += 1;
            }
        }
        n + self.custom.iter().filter(|c| c.kind.is_front_business()).count()
    }

    pub(crate) fn owns_kind(&self, kind: PropertyKind) -> bool {
        self.count_kind(kind) > 0
    }

    /// Total Dirty Cash laundering capacity across all owned Front Businesses + Vice Tower HQ per 3 game hours.
    pub(crate) fn total_launder_batch(&self) -> u64 {
        let mut total = 0u64;
        for (i, p) in CATALOG_PROPERTIES.iter().enumerate() {
            if self.is_catalog_owned(i) {
                total = total.saturating_add(p.kind.launder_per_3h());
            }
        }
        for c in &self.custom {
            total = total.saturating_add(c.kind.launder_per_3h());
        }
        total
    }

    /// v0.6.7: Effective 3-hour Front Business + Vice Tower HQ boss-net laundering throughput,
    /// applying **+50% Accountant Synergy Bonus** when Elena Vance is hired!
    pub(crate) fn effective_launder_batch(&self, accountant_hired: bool) -> u64 {
        let base = self.total_launder_batch();
        if accountant_hired {
            base.saturating_mul(100 + crate::specialists::ACCOUNTANT_FRONT_SYNERGY_PCT) / 100
        } else {
            base
        }
    }

    /// Total legitimate clean passive revenue across all owned Front Businesses + Vice Tower HQ per 12 game hours.
    pub(crate) fn total_passive_revenue_12h(&self) -> u64 {
        let mut total = 0u64;
        for (i, p) in CATALOG_PROPERTIES.iter().enumerate() {
            if self.is_catalog_owned(i) {
                total = total.saturating_add(p.kind.clean_revenue_12h());
            }
        }
        for c in &self.custom {
            total = total.saturating_add(c.kind.clean_revenue_12h());
        }
        total
    }

    /// Effective Dirty Cash laundering cut (`%`) combining owned Front Businesses, Vice Tower HQ,
    /// and optionally The Accountant:
    /// - No fronts/tower & no Accountant -> `15%` (street default)
    /// - With fronts/tower: starts at `12%`, `-1%` per owned Front Business, `-3%` for Vice Tower HQ
    ///   (floor `3%` solo, or `-2%` extra down to `2%` floor with The Accountant hired).
    /// - Accountant alone without fronts -> `5%` (existing v0.6.4 rate).
    pub(crate) fn effective_launder_cut_pct(&self, accountant_hired: bool) -> u8 {
        let fronts = self.owned_front_count();
        let tower = self.owns_tower_hq();
        if fronts == 0 && !tower {
            return if accountant_hired {
                crate::specialists::ACCOUNTANT_LAUNDER_CUT_PCT as u8
            } else {
                crate::specialists::MANUAL_LAUNDER_CUT_PCT as u8
            };
        }
        let mut cut = FRONT_BASE_LAUNDER_CUT_PCT as i32;
        cut -= fronts.min(12) as i32;
        if tower {
            cut -= 3;
        }
        if accountant_hired {
            cut = cut.min(crate::specialists::ACCOUNTANT_LAUNDER_CUT_PCT as i32) - 2;
            cut.max(FRONT_MIN_LAUNDER_CUT_ACCOUNTANT_PCT as i32) as u8
        } else {
            cut.max(FRONT_MIN_LAUNDER_CUT_SOLO_PCT as i32) as u8
        }
    }

    /// Training time reduction (%) when owning at least one Gym / Fight Club front.
    pub(crate) fn gym_training_speed_cut_pct(&self) -> u8 {
        if self.owns_kind(PropertyKind::Gym) {
            GYM_TRAINING_SPEEDUP_PCT
        } else {
            0
        }
    }

    /// Price discount (%) on Garage vehicle calls & Heist preps when owning at least one Pawn Shop front.
    pub(crate) fn pawn_discount_pct(&self) -> u8 {
        if self.owns_kind(PropertyKind::PawnShop) {
            PAWN_DISCOUNT_PCT
        } else {
            0
        }
    }

    /// Applies the Pawn Shop discount to a cost cleanly (never rounds a non-zero price below `$100`).
    pub(crate) fn discounted_cost(&self, base_cost: u32) -> u32 {
        let pct = self.pawn_discount_pct() as u64;
        if pct == 0 || base_cost == 0 {
            return base_cost;
        }
        let discounted = ((base_cost as u64) * (100 - pct) / 100) as u32;
        discounted.max(100.min(base_cost))
    }

    /// Applies the Gym training speedup to a prep training duration (never below 60 game minutes).
    pub(crate) fn gym_adjusted_duration(&self, base_min: u64) -> u64 {
        let pct = self.gym_training_speed_cut_pct() as u64;
        if pct == 0 || base_min == 0 {
            return base_min;
        }
        ((base_min * (100 - pct)) / 100).max(60.min(base_min))
    }

    /// Returns details `(name, kind, pos, heading, lobby, helipad)` for a valid owned or catalog ref.
    pub(crate) fn resolve(&self, pref: PropertyRef) -> Option<(String, PropertyKind, [f32; 3], f32, Option<[f32; 3]>, Option<[f32; 3]>, bool)> {
        match pref {
            PropertyRef::Catalog(i) => {
                let p = CATALOG_PROPERTIES.get(i)?;
                let (pos, heading, lobby, helipad) = self.effective_catalog_loc(i)?;
                Some((
                    String::from(p.name),
                    p.kind,
                    pos,
                    heading,
                    lobby,
                    helipad,
                    self.is_catalog_owned(i),
                ))
            }
            PropertyRef::Custom(i) => {
                let c = self.custom.get(i)?;
                Some((c.name.clone(), c.kind, c.pos, c.heading, None, None, true))
            }
        }
    }

    /// Finds the nearest owned property within `max_dist_m` of `pos` (checking both primary coords and
    /// any lobby coord, e.g. Suite 701 elevator lobby).
    pub(crate) fn nearest_owned(&self, pos: Vec3, max_dist_m: f32) -> Option<(PropertyRef, f32, bool)> {
        let mut best: Option<(PropertyRef, f32, bool)> = None;
        for i in 0..CATALOG_PROPERTIES.len() {
            if !self.is_catalog_owned(i) {
                continue;
            }
            let Some((ppos, _, plobby, _)) = self.effective_catalog_loc(i) else { continue };
            let d_main = dist3(pos, Vec3::new(ppos[0], ppos[1], ppos[2]));
            if d_main <= max_dist_m && best.map_or(true, |b| d_main < b.1) {
                best = Some((PropertyRef::Catalog(i), d_main, false));
            }
            if let Some(lob) = plobby {
                let d_lob = dist3(pos, Vec3::new(lob[0], lob[1], lob[2]));
                if d_lob <= max_dist_m && best.map_or(true, |b| d_lob < b.1) {
                    best = Some((PropertyRef::Catalog(i), d_lob, true));
                }
            }
        }
        for (i, c) in self.custom.iter().enumerate() {
            let d = dist3(pos, Vec3::new(c.pos[0], c.pos[1], c.pos[2]));
            if d <= max_dist_m && best.map_or(true, |b| d < b.1) {
                best = Some((PropertyRef::Custom(i), d, false));
            }
        }
        best
    }

    /// Checks whether `pos` is too close (`< MIN_BUY_HERE_SPACING_M`) to any already-owned property.
    pub(crate) fn conflicts_with_owned(&self, pos: Vec3) -> Option<String> {
        if let Some((pref, _, _)) = self.nearest_owned(pos, MIN_BUY_HERE_SPACING_M) {
            if let Some((name, ..)) = self.resolve(pref) {
                return Some(name);
            }
        }
        None
    }

    /// Serializes cleanly to a single `g.store()` value (backwards-compatible with v0.6.5 saves).
    pub(crate) fn encode(&self) -> String {
        let mut custom_parts: Vec<String> = Vec::with_capacity(self.custom.len());
        for c in &self.custom {
            let clean_name = sanitize_field(&c.name)
                .replace('|', "/")
                .replace(';', "/")
                .replace('~', "-");
            custom_parts.push(format!(
                "{}~{}~{}~{:.2}~{:.2}~{:.2}~{:.1}",
                c.id,
                c.kind.to_u8(),
                clean_name,
                c.pos[0],
                c.pos[1],
                c.pos[2],
                c.heading
            ));
        }
        let mut ward_parts: Vec<String> = Vec::with_capacity(3);
        for slot in &self.wardrobe {
            let mut items: Vec<String> = Vec::with_capacity(slot.items.len());
            for &(h, v) in &slot.items {
                items.push(format!("{h:x}:{v:x}"));
            }
            ward_parts.push(items.join(","));
        }
        format!(
            "v1|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.owned_catalog,
            self.next_custom_id,
            self.house_guards as u8,
            self.last_launder_min,
            self.last_revenue_min,
            self.total_laundered,
            self.total_front_revenue,
            custom_parts.join(";"),
            ward_parts.join(";"),
        )
    }

    pub(crate) fn decode(raw: &str) -> Self {
        let raw = raw.trim();
        if raw.is_empty() {
            return Self::default();
        }
        let parts: Vec<&str> = raw.split('|').collect();
        if parts.first().copied() != Some("v1") || parts.len() < 8 {
            return Self::default();
        }
        let mut st = Self::default();
        let mask_limit = if CATALOG_PROPERTIES.len() >= 32 {
            u32::MAX
        } else {
            (1u32 << CATALOG_PROPERTIES.len()) - 1
        };
        st.owned_catalog = parts[1].parse::<u32>().unwrap_or(0) & mask_limit;
        st.next_custom_id = parts[2].parse::<u32>().unwrap_or(1).max(1);
        st.house_guards = parts[3].parse::<u8>().unwrap_or(1) != 0;
        st.last_launder_min = parts[4].parse::<u64>().unwrap_or(0);
        st.last_revenue_min = parts[5].parse::<u64>().unwrap_or(0);
        st.total_laundered = parts[6].parse::<u64>().unwrap_or(0);
        st.total_front_revenue = parts[7].parse::<u64>().unwrap_or(0);
        if let Some(custom_raw) = parts.get(8) {
            for entry in custom_raw.split(';').filter(|s| !s.is_empty()) {
                if st.custom.len() >= MAX_CUSTOM_PROPERTIES {
                    break;
                }
                let f: Vec<&str> = entry.split('~').collect();
                if f.len() < 7 {
                    continue;
                }
                let id = f[0].parse::<u32>().unwrap_or(st.next_custom_id);
                let kind = PropertyKind::from_u8(f[1].parse::<u8>().unwrap_or(0));
                let name = String::from(f[2].trim());
                let x = f[3].parse::<f32>().unwrap_or(0.0);
                let y = f[4].parse::<f32>().unwrap_or(0.0);
                let z = f[5].parse::<f32>().unwrap_or(0.0);
                let h = f[6].parse::<f32>().unwrap_or(0.0);
                if x.is_finite() && y.is_finite() && z.is_finite() {
                    st.custom.push(CustomProperty {
                        id,
                        kind,
                        name: if name.is_empty() {
                            format!("{} #{}", kind.label(), id)
                        } else {
                            name
                        },
                        pos: [x, y, z],
                        heading: if h.is_finite() { h } else { 0.0 },
                    });
                    st.next_custom_id = st.next_custom_id.max(id.saturating_add(1));
                }
            }
        }
        if let Some(ward_raw) = parts.get(9) {
            for (slot_i, slot_s) in ward_raw.split(';').take(3).enumerate() {
                let mut items = Vec::new();
                for pair in slot_s.split(',').filter(|s| !s.is_empty()) {
                    if let Some((hs, vs)) = pair.split_once(':') {
                        if let (Ok(h), Ok(v)) = (u32::from_str_radix(hs, 16), u32::from_str_radix(vs, 16)) {
                            items.push((h, v));
                        }
                    }
                }
                st.wardrobe[slot_i] = SavedOutfit { items };
            }
        }
        st
    }
}

/// Runtime-only world state for owned Empire Properties (blips, guards, cooldowns, coexistence).
#[derive(Default)]
pub(crate) struct PropertiesWorld {
    /// Active map blips keyed by `PropertyRef::to_wire_idx()`.
    pub(crate) blips: Vec<(usize, Blip)>,
    /// Spawned house guards `(property_wire_idx, ped_handle)`.
    pub(crate) guards: Vec<(usize, ScriptHandle)>,
    /// Real-time expiry ms of the Gym Workout Infinite Stamina buff (`0` = inactive).
    pub(crate) stamina_buff_until_ms: u64,
    /// Last time automatic Gas Station repair fired.
    pub(crate) last_gas_auto_ms: u64,
    /// Last time interactive owner perk ran.
    pub(crate) last_perk_ms: u64,
    /// Last time Restaurant / Nightclub morale boost fired.
    pub(crate) last_morale_perk_ms: u64,
    /// Last time Zero-Heat Sanctuary cleared wanted level.
    pub(crate) last_sanctuary_ms: u64,
    /// Last property wire idx for which we displayed the subtle arrival hint.
    pub(crate) last_hint_prop: Option<usize>,
    /// Coexistence check with `viper-mods/mod-safehouses`: coordinates already blipped by it.
    pub(crate) external_safehouse_coords: Vec<[f32; 3]>,
    pub(crate) coexistence_checked: bool,
    /// Last rooftop chopper spawned at Vice Tower HQ.
    pub(crate) tower_heli: Option<ScriptHandle>,
    /// Whether the boss requested a chopper on The Vice Tower HQ pad (spawns cleanly once within 300 m & model loaded).
    pub(crate) tower_heli_requested: bool,
    /// Last ms `sync_property_blips` ran (0 = force initial sync).
    pub(crate) last_blips_sync_ms: u64,
    /// Last game minute `step_properties_economy` ran (avoids running every 1.0 s).
    pub(crate) last_econ_min: u64,
    /// When the Vice Tower HQ chopper spawned (waits 1.8 s before settling natives/repair/tracker-strip!).
    pub(crate) tower_heli_spawned_ms: u64,
    pub(crate) tower_heli_settled: bool,
    /// Edge detector for on-site interact button (`E` / D-Pad Right).
    pub(crate) interact_held: bool,
    /// v0.7.0: whether burglary/trespass wanted suppression (`SET_WANTED_IGNORE_CRIMES`) is currently
    /// held active by an owned Safehouse / Vice Tower HQ.
    pub(crate) safehouse_alarm_suppressed: bool,
    /// Wanted level recorded right before entering an owned Safehouse radius.
    pub(crate) pre_safehouse_wanted: u32,
}

#[inline]
fn dist3(a: Vec3, b: Vec3) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    crate::sqrt_f32(dx * dx + dy * dy + dz * dz)
}

#[inline]
fn dist2_xy(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    crate::sqrt_f32(dx * dx + dy * dy)
}

/// Checks if a coordinate overlaps an already-managed `mod-safehouses` coordinate within `15 m`
/// so Crime Syndicate never stacks duplicate map blips on top of `mod-safehouses`.
pub(crate) fn overlaps_external_safehouse(pos: [f32; 3], external: &[[f32; 3]]) -> bool {
    external.iter().any(|&ep| dist2_xy(pos, ep) <= 15.0)
}

/// Detects optional coexistence with `viper-mods/mod-safehouses` once per session.
fn check_safehouses_coexistence(g: &Game<'_>, pw: &mut PropertiesWorld) {
    if pw.coexistence_checked {
        return;
    }
    pw.coexistence_checked = true;
    // `viper-mods/mod-safehouses` writes `viper_safehouses.toml` or runs under `mod-safehouses`.
    // When detected, avoid duplicating blips on its built-in Ch.4 Hotel Suite 701 / Watson Bay / Calder
    // / North Vice coordinates (all Crime Syndicate perks, laundering, and travel still work 100%!).
    let has_safehouses_mod = g.read_mod_text("viper_safehouses.toml").is_ok();
    if has_safehouses_mod {
        pw.external_safehouse_coords = alloc::vec![
            [2001.47, 1588.82, 25.72],
            [-2202.06, -5238.58, 3.50],
            [1840.19, 347.09, 3.90],
            [-773.90, 1138.60, 3.10],
        ];
        viper::log!(
            "crime-syndicate: detected mod-safehouses coexistence (deduplicating {} overlapping blips)",
            pw.external_safehouse_coords.len()
        );
    }
}

/// Pure economy step for Front Businesses & Vice Tower HQ (3-hour laundering cycles + 12-hour clean revenue):
/// - Every `LAUNDER_INTERVAL_MIN` (180 game min), runs net-cut laundering up to
///   `effective_launder_batch(accountant_hired)` (+50% with The Accountant!) via
///   `specialists::launder_with_crew_settlement`, clearing `owed_crew_cuts` FIRST and delivering
///   boss clean to `st.safe` (Clean Vault).
/// - Every `REVENUE_INTERVAL_MIN` (720 game min), pays `total_passive_revenue_12h()` in clean revenue
///   into `st.safe` (Clean Vault).
/// Returns `(outcome, cut_pct, passive_clean)`.
pub(crate) fn step_properties_economy(
    st: &mut ModState,
    now_min: u64,
) -> (crate::specialists::LaunderOutcome, u8, u64) {
    let accountant = st.specialists.accountant_hired;
    let batch_cap = st.properties.effective_launder_batch(accountant);
    let rev_12h = st.properties.total_passive_revenue_12h();
    let base_cut = st.properties.effective_launder_cut_pct(accountant);
    let cut_pct = st.specialists.apply_treasury_fee_cut(base_cut);
    if batch_cap == 0 && rev_12h == 0 {
        return (crate::specialists::LaunderOutcome::default(), cut_pct, 0);
    }

    if st.properties.last_launder_min == 0 {
        st.properties.last_launder_min = now_min;
    }
    if st.properties.last_revenue_min == 0 {
        st.properties.last_revenue_min = now_min;
    }

    let mut outcome = crate::specialists::LaunderOutcome::default();
    if batch_cap > 0 && now_min.saturating_sub(st.properties.last_launder_min) >= LAUNDER_INTERVAL_MIN {
        let cycles = ((now_min - st.properties.last_launder_min) / LAUNDER_INTERVAL_MIN).min(8);
        st.properties.last_launder_min = st
            .properties
            .last_launder_min
            .saturating_add(cycles * LAUNDER_INTERVAL_MIN);
        let cap = batch_cap.saturating_mul(cycles);
        outcome = crate::specialists::launder_with_crew_settlement(
            &mut st.dirty_cash,
            &mut st.owed_crew_cuts,
            cap,
            cut_pct,
        );
        if outcome.gross_dirty > 0 {
            st.safe = st.safe.saturating_add(outcome.boss_clean);
            st.properties.total_laundered = st
                .properties
                .total_laundered
                .saturating_add(outcome.gross_dirty);
            crate::specialists::finalize_launder_ledger(st, outcome.boss_clean, false);
        }
    }

    let mut passive_clean = 0u64;
    if rev_12h > 0 && now_min.saturating_sub(st.properties.last_revenue_min) >= REVENUE_INTERVAL_MIN {
        let cycles = ((now_min - st.properties.last_revenue_min) / REVENUE_INTERVAL_MIN).min(4);
        st.properties.last_revenue_min = st
            .properties
            .last_revenue_min
            .saturating_add(cycles * REVENUE_INTERVAL_MIN);
        passive_clean = rev_12h.saturating_mul(cycles);
        st.safe = st.safe.saturating_add(passive_clean);
        st.total_earned = st.total_earned.saturating_add(passive_clean);
        st.properties.total_front_revenue = st
            .properties
            .total_front_revenue
            .saturating_add(passive_clean);
    }

    (outcome, cut_pct, passive_clean)
}

/// Buys a curated Empire Property from `CATALOG_PROPERTIES[idx]`.
pub(crate) fn action_buy_catalog_property(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    idx: usize,
) -> Result<()> {
    let Some(prop) = CATALOG_PROPERTIES.get(idx) else {
        return Ok(());
    };
    let mut st = state.borrow_mut();
    if st.properties.is_catalog_owned(idx) {
        drop(st);
        return cs_notify(g, &format!("You already own {}.", prop.name));
    }
    // v0.6.8: Lifestyle properties (Safehouses & The Vice Tower HQ) require CLEAN money only;
    // Front Businesses can be acquired with Dirty Cash!
    let spend_res = if prop.kind.is_safehouse_like() {
        empire::spend_clean_only(g, &mut st, prop.price)
    } else {
        empire::spend(g, &mut st, prop.price)
    };
    if let Err(msg) = spend_res {
        drop(st);
        return cs_notify(g, &format!("Cannot buy {}: {msg}", prop.name));
    }
    st.properties.set_catalog_owned(idx);
    let now_min = st.clock.minutes;
    if st.properties.last_launder_min == 0 {
        st.properties.last_launder_min = now_min;
    }
    if st.properties.last_revenue_min == 0 {
        st.properties.last_revenue_min = now_min;
    }
    // Vice Tower HQ immediately lifts morale & grants empire rep.
    if prop.kind == PropertyKind::TowerHq {
        st.morale = st.morale.saturating_add(10).min(100);
        st.rep = st.rep.saturating_add(500);
    } else {
        st.rep = st.rep.saturating_add(80);
    }
    st.push_log(format!(
        "[REAL ESTATE] Acquired {} ({}) for {}",
        prop.name,
        prop.kind.label(),
        fmt_money(prop.price as u64)
    ));
    {
        let st_mut = &mut *st;
        sync_property_blips(g, &st_mut.properties, &mut st_mut.properties_world);
    }
    save_store(g, &st);
    drop(st);
    cs_notify(
        g,
        &format!(
            "Acquired {} ({}) for {}! {}",
            prop.name,
            prop.kind.label(),
            fmt_money(prop.price as u64),
            prop.kind.perk_summary()
        ),
    )
}

/// Buys the player's current world location as a new Custom Safehouse or Front Business.
pub(crate) fn action_buy_current_location(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    kind: PropertyKind,
) -> Result<()> {
    let me = g.player()?;
    let pos = me.position()?;
    let heading = me.heading().unwrap_or(0.0);
    let price = kind.buy_here_price();

    let mut st = state.borrow_mut();
    if st.properties.custom.len() >= MAX_CUSTOM_PROPERTIES {
        drop(st);
        return cs_notify(
            g,
            &format!("Max custom properties reached ({MAX_CUSTOM_PROPERTIES})."),
        );
    }
    if let Some(existing) = st.properties.conflicts_with_owned(pos) {
        drop(st);
        return cs_notify(
            g,
            &format!("Already own {existing} right here — move at least 25m away."),
        );
    }
    let spend_res = if kind.is_safehouse_like() {
        empire::spend_clean_only(g, &mut st, price)
    } else {
        empire::spend(g, &mut st, price)
    };
    if let Err(msg) = spend_res {
        drop(st);
        return cs_notify(g, &format!("Cannot buy {} here: {msg}", kind.label()));
    }
    let id = st.properties.next_custom_id;
    st.properties.next_custom_id = id.saturating_add(1);
    let name = format!("Syndicate {} #{id}", kind.label());
    st.properties.custom.push(CustomProperty {
        id,
        kind,
        name: name.clone(),
        pos: [pos.x, pos.y, pos.z],
        heading,
    });
    let now_min = st.clock.minutes;
    if st.properties.last_launder_min == 0 {
        st.properties.last_launder_min = now_min;
    }
    if st.properties.last_revenue_min == 0 {
        st.properties.last_revenue_min = now_min;
    }
    st.rep = st.rep.saturating_add(60);
    st.push_log(format!(
        "[REAL ESTATE] Claimed {name} at ({:.0}, {:.0}) for {}",
        pos.x,
        pos.y,
        fmt_money(price as u64)
    ));
    {
        let st_mut = &mut *st;
        sync_property_blips(g, &st_mut.properties, &mut st_mut.properties_world);
    }
    save_store(g, &st);
    drop(st);
    cs_notify(
        g,
        &format!(
            "Claimed {name} for {}! {}",
            fmt_money(price as u64),
            kind.perk_summary()
        ),
    )
}

/// Sets GPS waypoint to any catalog or custom property.
pub(crate) fn action_property_waypoint(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    wire_idx: usize,
) -> Result<()> {
    let Some(pref) = PropertyRef::from_wire_idx(wire_idx) else {
        return Ok(());
    };
    let resolved = state.borrow().properties.resolve(pref);
    let Some((name, _, pos, _, lobby, _, _)) = resolved else {
        return Ok(());
    };
    let target = lobby.unwrap_or(pos);
    let _ = g.set_waypoint(Vec3::new(target[0], target[1], target[2]));
    cs_notify(g, &format!("GPS set to {name}."))
}

/// Fast-travels the player (and nearby vehicle if outdoor front / safehouse) to an owned property.
/// For Suite 701, standing in the lobby teleports up to the Penthouse and vice versa!
pub(crate) fn action_property_travel(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    wire_idx: usize,
) -> Result<()> {
    let Some(pref) = PropertyRef::from_wire_idx(wire_idx) else {
        return Ok(());
    };
    let resolved = state.borrow().properties.resolve(pref);
    let Some((name, kind, pos, heading, lobby, _, owned)) = resolved else {
        return Ok(());
    };
    if !owned {
        return cs_notify(g, &format!("Buy {name} first to travel there."));
    }
    let me = g.player()?;
    let cur = me.position().unwrap_or(Vec3::ZERO);
    // Suite 701 elevator toggle: if already upstairs, drop to lobby; otherwise go straight to suite.
    let dest = if let Some(lob) = lobby {
        if dist3(cur, Vec3::new(pos[0], pos[1], pos[2])) < 14.0 {
            Vec3::new(lob[0], lob[1], lob[2])
        } else {
            Vec3::new(pos[0], pos[1], pos[2])
        }
    } else {
        Vec3::new(pos[0], pos[1], pos[2])
    };
    let _ = me.teleport(dest);
    let _ = me.set_heading(heading);
    if kind.is_safehouse_like() {
        let _ = me.clear_wanted_level();
    }
    cs_notify(g, &format!("Arrived at {name}."))
}

/// Sleep & Autosave at any owned Safehouse / Vice Tower HQ (+8 game hours, full heal, clear wanted, autosave).
pub(crate) fn action_property_sleep(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let pos = me.position()?;
    let near = {
        let st = state.borrow();
        st.properties
            .nearest_owned(pos, PROPERTY_INTERACT_RADIUS_M)
            .and_then(|(pref, _, _)| st.properties.resolve(pref).map(|r| (pref, r)))
    };
    let Some((_, (name, kind, ..))) = near else {
        return cs_notify(g, "Head to one of your owned Safehouses or Vice Tower HQ to sleep.");
    };
    if !kind.is_safehouse_like() {
        return cs_notify(g, &format!("{name} is a Front Business — sleep at a Safehouse or Vice Tower HQ."));
    }
    let (h, m) = g.clock();
    let _ = g.set_clock((h + 8) % 24, m);
    let _ = me.heal();
    let _ = me.clear_wanted_level();
    let _ = viper::stats::autosave(g);
    {
        let mut st = state.borrow_mut();
        st.clock.minutes = st.clock.minutes.saturating_add(8 * 60);
        // v0.6.8: Sleeping must never unfairly trigger missed-payroll penalties!
        crate::specialists::absorb_clock_skip_for_payroll(&mut st, 8 * 60);
        st.morale = st.morale.saturating_add(2).min(100);
        save_store(g, &st);
    }
    cs_notify(g, &format!("Slept 8 hours at {name}. Healed, heat cleared & autosaved."))
}

/// Clears stray civilian/NPC pedestrians inside an owned Safehouse or Vice Tower HQ (preserving crew & partner).
pub(crate) fn action_property_clear_npcs(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let me_h = me.handle()?;
    let mut protected: Vec<ScriptHandle> = Vec::new();
    protected.push(me_h);
    if let Some(sec) = crate::secondary_player_ped_handle(g) {
        protected.push(sec);
    }
    {
        let st = state.borrow();
        for b in &st.backup_members {
            protected.push(b.handle);
        }
        for &(_, h) in &st.properties_world.guards {
            protected.push(h);
        }
    }
    let mut cleared = 0u32;
    for p in g.nearby_peds(22.0).unwrap_or_default() {
        let Ok(h) = p.handle() else { continue };
        if protected.contains(&h) {
            continue;
        }
        if p.delete().is_ok() {
            cleared += 1;
        }
    }
    cs_notify(g, &format!("Cleared {cleared} stray NPCs from the interior."))
}

/// Refills full health, 2x Body Armor, and full ammo for all owned weapons in the player's wheel.
fn refill_armory_supplies(g: &Game<'_>, me: &Player<'_>) -> u32 {
    let _ = me.heal();
    let _ = me.give_armour(2);
    let mut topped = 0u32;
    for wi in g.weapons() {
        let w = wi.weapon;
        if let Ok(max_a) = me.max_ammo(w) {
            if max_a > 0 && me.ammo(w).unwrap_or(0) < max_a {
                let _ = me.set_ammo(w, max_a);
                let _ = me.fill_clip(w);
                topped += 1;
            }
        }
    }
    topped
}

/// Saves the player's current outfit into Wardrobe slot `0..3`.
pub(crate) fn action_wardrobe_save(g: &Game<'_>, state: &RefCell<ModState>, slot: usize) -> Result<()> {
    if slot >= 3 {
        return Ok(());
    }
    let me = g.player()?;
    let outfit = Outfit::of(g, &me)?;
    let raw_items = outfit.items(g);
    let pairs: Vec<(u32, u32)> = raw_items.iter().map(|it| (it.hash, it.variant)).collect();
    outfit.release(g);
    if pairs.is_empty() {
        return cs_notify(g, "No wearable outfit components detected on character.");
    }
    let count = pairs.len();
    {
        let mut st = state.borrow_mut();
        st.properties.wardrobe[slot] = SavedOutfit { items: pairs };
        save_store(g, &st);
    }
    cs_notify(g, &format!("Saved Wardrobe Slot {} ({count} pieces).", slot + 1))
}

/// Equips saved Wardrobe slot `0..3` onto the player.
pub(crate) fn action_wardrobe_wear(g: &Game<'_>, state: &RefCell<ModState>, slot: usize) -> Result<()> {
    if slot >= 3 {
        return Ok(());
    }
    let pairs = state.borrow().properties.wardrobe[slot].items.clone();
    if pairs.is_empty() {
        return cs_notify(g, &format!("Wardrobe Slot {} is empty — save an outfit first.", slot + 1));
    }
    let me = g.player()?;
    let outfit = Outfit::new(g)?;
    for (hash, variant) in pairs {
        let _ = outfit.add(g, OutfitItem { hash, variant });
    }
    let applied = outfit.apply(g, &me, move |_, r| {
        viper::log!("crime-syndicate: wardrobe slot {} apply -> {r:?}", slot + 1);
        Ok(())
    });
    outfit.release(g);
    match applied {
        Ok(_) => cs_notify(g, &format!("Equipped Wardrobe Slot {}.", slot + 1)),
        Err(_) => cs_notify(g, "Could not apply outfit right now (character model mismatch?)."),
    }
}

/// Toggles optional Syndicate House Guards outside owned Safehouses & Vice Tower HQ.
pub(crate) fn action_toggle_house_guards(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let on = {
        let mut st = state.borrow_mut();
        st.properties.house_guards = !st.properties.house_guards;
        if !st.properties.house_guards {
            despawn_house_guards(g, &mut st.properties_world);
        }
        save_store(g, &st);
        st.properties.house_guards
    };
    cs_notify(
        g,
        if on {
            "Safehouse Guards: ON (up to 2 idle crew stand watch outside)."
        } else {
            "Safehouse Guards: OFF."
        },
    )
}

/// Queues / spawns a player-owned luxury Syndicate Helicopter on The Vice Tower HQ pad (tracker-stripped!).
/// Follows GTA VI's safe streaming invariant: spawns ONLY when the player is within 300 m of the
/// HQ pad and the model is loaded, and waits 1.8 s post-spawn before running settle/repair natives.
pub(crate) fn action_tower_spawn_chopper(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let owns = state.borrow().properties.owns_tower_hq();
    if !owns {
        return cs_notify(g, "Acquire The Vice Tower HQ ($5,000,000) to use the HQ Helipad.");
    }
    let pad = CATALOG_PROPERTIES
        .iter()
        .find(|p| p.kind == PropertyKind::TowerHq)
        .and_then(|p| p.helipad)
        .unwrap_or([1456.0, 2118.0, 5.50]);

    // Clean up previous HQ chopper if still around.
    {
        let mut st = state.borrow_mut();
        if let Some(old_h) = st.properties_world.tower_heli.take() {
            if let Some(old_v) = g.vehicle_from_handle(old_h) {
                let _ = old_v.delete();
            }
        }
        st.properties_world.tower_heli_requested = true;
        st.properties_world.tower_heli_settled = false;
        st.properties_world.tower_heli_spawned_ms = 0;
    }

    let pad_vec = Vec3::new(pad[0], pad[1], pad[2]);
    let _ = g.set_waypoint(pad_vec);
    let near_pad = g
        .player()
        .ok()
        .and_then(|me| me.position().ok())
        .map_or(false, |p| dist3(p, pad_vec) <= 300.0);
    if near_pad {
        if let Some(model) = resolve_tower_heli_model(g) {
            let _ = g.request_model(model);
        }
        cs_notify(g, "Preparing your Vice Tower HQ Helicopter on the pad...")
    } else {
        cs_notify(
            g,
            "Vice Tower HQ Helicopter queued — GPS set. It will be waiting on the pad when you arrive!",
        )
    }
}

fn resolve_tower_heli_model(g: &Game<'_>) -> Option<Model> {
    let all_veh = g.vehicle_models();
    ["SuperVolito", "Volatus", "Swift", "Maverick", "Frogger"]
        .iter()
        .find_map(|want| {
            all_veh
                .iter()
                .find(|vm| empire::catalog_matches(&vm.name, &vm.label(), want))
                .map(|vm| vm.model)
        })
        .or_else(|| {
            all_veh
                .iter()
                .find(|vm| {
                    let n = vm.name.to_ascii_lowercase();
                    n.contains("heli") || n.contains("volito") || n.contains("maverick") || n.contains("sparrow")
                })
                .map(|vm| vm.model)
        })
}

/// Executes the active on-site Owner Perk for the owned property the player is standing at.
pub(crate) fn action_trigger_owner_perk(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let me = g.player()?;
    let pos = me.position()?;
    let now = g.now_ms();
    let near = {
        let st = state.borrow();
        st.properties
            .nearest_owned(pos, PROPERTY_INTERACT_RADIUS_M)
            .and_then(|(pref, _, _)| st.properties.resolve(pref).map(|r| (pref, r)))
    };
    let Some((_, (name, kind, ..))) = near else {
        return cs_notify(g, "Visit one of your owned Properties or Front Businesses to claim its perk.");
    };

    {
        let mut st = state.borrow_mut();
        st.properties_world.last_perk_ms = now;
    }

    match kind {
        PropertyKind::Safehouse | PropertyKind::TowerHq => {
            let topped = refill_armory_supplies(g, &me);
            let _ = me.clear_wanted_level();
            cs_notify(
                g,
                &format!("{name} Armory: Full Health, 2x Body Armor & {topped} weapon(s) topped up. Heat cleared!"),
            )
        }
        PropertyKind::GasStation => {
            let _ = me.give_armour(1);
            if let Some(veh) = me.vehicle().ok().flatten() {
                let _ = veh.repair();
                let _ = veh.set_dirt(0.0);
                let _ = crate::natives::set_vehicle_doors_locked(g, &veh, 1);
                cs_notify(g, &format!("{name}: FREE full repair, wash & Body Armor!"))
            } else if let Some(veh) = g.nearby_vehicles(18.0).unwrap_or_default().into_iter().next() {
                let _ = veh.repair();
                let _ = veh.set_dirt(0.0);
                cs_notify(g, &format!("{name}: Repaired & washed nearby car + 1x Body Armor!"))
            } else {
                let _ = me.heal();
                cs_notify(g, &format!("{name}: Garage stocked — 1x Body Armor & first-aid kit!"))
            }
        }
        PropertyKind::Restaurant => {
            let _ = me.heal();
            let morale_msg = {
                let mut st = state.borrow_mut();
                if now.saturating_sub(st.properties_world.last_morale_perk_ms) >= MORALE_PERK_COOLDOWN_MS {
                    st.properties_world.last_morale_perk_ms = now;
                    st.morale = st.morale.saturating_add(3).min(100);
                    save_store(g, &st);
                    " +3 Crew Morale!"
                } else {
                    ""
                }
            };
            cs_notify(g, &format!("{name}: Free house meal — Full Health restored!{morale_msg}"))
        }
        PropertyKind::Gym => {
            let _ = me.heal();
            let _ = me.set_infinite_stamina(true);
            state.borrow_mut().properties_world.stamina_buff_until_ms = now.saturating_add(GYM_STAMINA_BUFF_MS);
            cs_notify(
                g,
                &format!("{name}: Workout complete — Full Health + 10 min Infinite Stamina (plus 15% faster Elite training)!"),
            )
        }
        PropertyKind::PawnShop => {
            let topped = refill_armory_supplies(g, &me);
            cs_notify(
                g,
                &format!("{name}: FREE backroom restock — 2x Body Armor & {topped} weapon(s) filled (15% syndicate discount active)!"),
            )
        }
        PropertyKind::Nightclub => {
            let _ = me.heal();
            let (morale_msg, sweep_msg) = {
                let mut st = state.borrow_mut();
                let m_msg = if now.saturating_sub(st.properties_world.last_morale_perk_ms) >= MORALE_PERK_COOLDOWN_MS {
                    st.properties_world.last_morale_perk_ms = now;
                    st.morale = st.morale.saturating_add(4).min(100);
                    " +4 Crew Morale!"
                } else {
                    ""
                };
                // Bonus VIP night-drop launder sweep (up to $25K boss net clean into Clean Vault!).
                let mut s_msg = String::new();
                if st.dirty_cash > 0 {
                    let cut = st.specialists.apply_treasury_fee_cut(
                        st.properties.effective_launder_cut_pct(st.specialists.accountant_hired),
                    );
                    let out = {
                        let s = &mut *st;
                        crate::specialists::launder_with_crew_settlement(
                            &mut s.dirty_cash,
                            &mut s.owed_crew_cuts,
                            25_000,
                            cut,
                        )
                    };
                    if out.gross_dirty > 0 {
                        st.safe = st.safe.saturating_add(out.boss_clean);
                        st.properties.total_laundered = st
                            .properties
                            .total_laundered
                            .saturating_add(out.gross_dirty);
                        crate::specialists::finalize_launder_ledger(&mut st, out.boss_clean, false);
                        s_msg = format!(
                            " VIP drop cleaned {} -> {} Clean Vault ({cut}% cut).",
                            fmt_money(out.gross_dirty),
                            fmt_money(out.boss_clean)
                        );
                    }
                }
                save_store(g, &st);
                (m_msg, s_msg)
            };
            cs_notify(g, &format!("{name}: VIP bottle service — Full Health!{morale_msg}{sweep_msg}"))
        }
    }
}

/// Ensures every owned property has a clean map blip (deduplicating against `mod-safehouses` if installed).
pub(crate) fn sync_property_blips(
    g: &Game<'_>,
    props: &PropertiesState,
    pw: &mut PropertiesWorld,
) {
    check_safehouses_coexistence(g, pw);
    // Collect desired `(wire_idx, name, kind, pos)` for all owned properties.
    let mut desired: Vec<(usize, String, PropertyKind, [f32; 3])> = Vec::new();
    for (i, p) in CATALOG_PROPERTIES.iter().enumerate() {
        if props.is_catalog_owned(i) {
            let Some((ppos, _, plobby, _)) = props.effective_catalog_loc(i) else { continue };
            if !overlaps_external_safehouse(ppos, &pw.external_safehouse_coords) {
                desired.push((
                    PropertyRef::Catalog(i).to_wire_idx(),
                    String::from(p.name),
                    p.kind,
                    plobby.unwrap_or(ppos),
                ));
            }
        }
    }
    for (i, c) in props.custom.iter().enumerate() {
        if !overlaps_external_safehouse(c.pos, &pw.external_safehouse_coords) {
            desired.push((
                PropertyRef::Custom(i).to_wire_idx(),
                c.name.clone(),
                c.kind,
                c.pos,
            ));
        }
    }

    // Remove blips no longer desired.
    pw.blips.retain(|&(wire, blip)| {
        let keep = desired.iter().any(|d| d.0 == wire);
        if !keep {
            let _ = g.remove_blip(blip);
        }
        keep
    });

    // Add missing blips.
    for (wire, name, kind, pos) in desired {
        if pw.blips.iter().any(|&(w, _)| w == wire) {
            continue;
        }
        if let Ok(b) = g.add_blip(BlipType::LOCATION, Vec3::new(pos[0], pos[1], pos[2])) {
            let _ = g.set_blip_style(b, kind.blip_style(), true);
            let _ = g.set_blip_name(b, &name);
            pw.blips.push((wire, b));
        }
    }
}

fn despawn_house_guards(g: &Game<'_>, pw: &mut PropertiesWorld) {
    for (_, h) in pw.guards.drain(..) {
        if let Some(p) = g.ped_from_handle(h) {
            let _ = p.delete();
        }
    }
}

fn maintain_house_guards(g: &Game<'_>, st: &mut ModState, me_pos: Vec3) {
    if !st.properties.house_guards {
        if !st.properties_world.guards.is_empty() {
            despawn_house_guards(g, &mut st.properties_world);
        }
        return;
    }

    // Prune dead or far-away guards.
    let mut keep: Vec<(usize, ScriptHandle)> = Vec::new();
    for (wire, h) in st.properties_world.guards.drain(..) {
        let alive_near = g
            .ped_from_handle(h)
            .and_then(|p| {
                let ok = p.is_alive()
                    && p.position().map_or(false, |pp| dist3(pp, me_pos) <= HOUSE_GUARD_DESPAWN_R);
                if !ok {
                    let _ = p.delete();
                }
                ok.then_some(())
            })
            .is_some();
        if alive_near {
            keep.push((wire, h));
        }
    }
    st.properties_world.guards = keep;

    // If near an owned outdoor Safehouse / Tower HQ (skip interior-only Suite 701 upstairs), spawn up to 2 guards.
    let near = st.properties.nearest_owned(me_pos, HOUSE_GUARD_SPAWN_R);
    let Some((pref, _, _)) = near else {
        return;
    };
    let Some((_, kind, pos, heading, lobby, _, true)) = st.properties.resolve(pref) else {
        return;
    };
    if !kind.is_safehouse_like() || lobby.is_some() {
        return;
    }
    let wire = pref.to_wire_idx();
    let existing = st.properties_world.guards.iter().filter(|&&(w, _)| w == wire).count();
    if existing >= 2 {
        return;
    }
    let avail_soldiers: Vec<u64> = st
        .soldiers
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available) && s.model_hash != 0)
        .take(2)
        .map(|s| s.model_hash)
        .collect();
    if avail_soldiers.is_empty() {
        return;
    }
    let offsets = [[2.8f32, 2.2], [-2.8f32, 2.2]];
    for (slot_i, &mh) in avail_soldiers.iter().enumerate() {
        if slot_i < existing {
            continue;
        }
        let model = Model::from_hash(mh);
        let gx = pos[0] + offsets[slot_i][0];
        let gy = pos[1] + offsets[slot_i][1];
        let gz = pos[2];
        if let Ok(ped) = g.spawn_ped(model, Vec3::new(gx, gy, gz), heading) {
            empire::make_friendly(g, &ped);
            let _ = ped.give_armour(1);
            if let Ok(h) = ped.handle() {
                st.properties_world.guards.push((wire, h));
            }
        }
    }
}

/// 1 Hz background tick for Empire Properties, Safehouses & Front Businesses.
pub(crate) fn tick_properties(g: &Game<'_>, st: &mut ModState, now: u64) {
    // 0. Safe streaming spawn + 1.8 s delayed settle for The Vice Tower HQ Helicopter (only within 300 m!).
    if st.properties_world.tower_heli_requested && st.properties_world.tower_heli.is_none() {
        let pad = CATALOG_PROPERTIES
            .iter()
            .enumerate()
            .find(|(_, p)| p.kind == PropertyKind::TowerHq)
            .and_then(|(i, _)| st.properties.effective_catalog_loc(i).and_then(|x| x.3))
            .unwrap_or([1456.0, 2118.0, 5.50]);
        let pad_pos = Vec3::new(pad[0], pad[1], pad[2] + 0.5);
        let near = g
            .player()
            .ok()
            .and_then(|me| me.position().ok())
            .map_or(false, |p| dist3(p, pad_pos) <= 300.0);
        if near {
            if let Some(model) = resolve_tower_heli_model(g) {
                if let Ok(veh) = g.spawn_vehicle(model, pad_pos, 180.0) {
                    if let Ok(vh) = veh.handle() {
                        st.properties_world.tower_heli = Some(vh);
                        st.properties_world.tower_heli_spawned_ms = now;
                        st.properties_world.tower_heli_settled = false;
                        st.properties_world.tower_heli_requested = false;
                        empire::record_owned_vehicle_handle(&mut st.owned_vehicles, vh);
                        viper::log!(
                            "crime-syndicate: Vice Tower HQ heli spawned ({:#x}) at ({:.1},{:.1},{:.1})",
                            model.hash(),
                            pad_pos.x,
                            pad_pos.y,
                            pad_pos.z
                        );
                    }
                }
            }
        }
    }
    if let Some(vh) = st.properties_world.tower_heli {
        if !st.properties_world.tower_heli_settled
            && now.saturating_sub(st.properties_world.tower_heli_spawned_ms) >= 1_800
        {
            if let Some(veh) = g.vehicle_from_handle(vh) {
                empire::apply_owned_tracker_strip_quiet(g, &veh);
                let _ = crate::natives::set_vehicle_doors_locked(g, &veh, 1);
                let _ = veh.repair();
                let _ = veh.set_dirt(0.0);
                st.properties_world.tower_heli_settled = true;
                crate::cs_notify_ambient(
                    g,
                    st,
                    "HQ Helicopter ready on The Vice Tower HQ pad (player-owned, tracker stripped).",
                );
            } else {
                st.properties_world.tower_heli = None;
            }
        }
    }

    // 1. Sync blips ONLY when owned count mismatches live blips, on first load, or every 30 s.
    let owned_n = st.properties.owned_count();
    if owned_n > 0 {
        let blips_need_sync = st.properties_world.last_blips_sync_ms == 0
            || st.properties_world.blips.len() != owned_n
            || now.saturating_sub(st.properties_world.last_blips_sync_ms) >= 30_000;
        if blips_need_sync {
            st.properties_world.last_blips_sync_ms = now;
            sync_property_blips(g, &st.properties, &mut st.properties_world);
        }
    }

    // 2. Gym Infinite Stamina buff expiry.
    if st.properties_world.stamina_buff_until_ms > 0 && now >= st.properties_world.stamina_buff_until_ms {
        st.properties_world.stamina_buff_until_ms = 0;
        if let Ok(me) = g.player() {
            let _ = me.set_infinite_stamina(false);
        }
    }

    // 3. Automated Dirty Cash Laundering (every 3h, net-cut settling crew cuts -> Clean Vault) + Clean Front Revenue (every 12h).
    // v0.6.8: Routine laundering & revenue log silently to the digest/Ops Log (no per-tick toast spam unless NotifyMode::Everything!).
    let now_min = st.clock.minutes;
    let run_econ = st.properties_world.last_econ_min == 0 || now_min != st.properties_world.last_econ_min;
    if !run_econ {
        if st.properties.owned_count() == 0 {
            return;
        }
    }
    let (out, cut_pct, passive_rev) = if run_econ {
        st.properties_world.last_econ_min = now_min;
        step_properties_economy(st, now_min)
    } else {
        (crate::specialists::LaunderOutcome::default(), 0, 0)
    };
    if out.gross_dirty > 0 || passive_rev > 0 {
        let crew_note = if out.paid_crew > 0 {
            format!(", settled {} crew cuts", fmt_money(out.paid_crew))
        } else {
            String::new()
        };
        if out.gross_dirty > 0 {
            st.push_log(format!(
                "[FRONTS] Laundered {} -> {} Clean Vault{crew_note} ({cut_pct}% cut; {} dirty left)",
                fmt_money(out.gross_dirty),
                fmt_money(out.boss_clean),
                fmt_money(st.dirty_cash)
            ));
        }
        if passive_rev > 0 {
            st.push_log(format!(
                "[FRONTS] Legitimate business revenue: +{} -> Clean Vault",
                fmt_money(passive_rev)
            ));
        }
        if st.notify == crate::NotifyMode::Everything && !st.is_high_profile_heist_active() {
            if out.gross_dirty > 0 && passive_rev > 0 {
                let _ = cs_notify(
                    g,
                    &format!(
                        "Fronts laundered {} -> {} Clean Vault{crew_note} ({cut_pct}% cut) + {} clean rev.",
                        fmt_money(out.gross_dirty),
                        fmt_money(out.boss_clean),
                        fmt_money(passive_rev)
                    ),
                );
            } else if out.gross_dirty > 0 {
                let _ = cs_notify(
                    g,
                    &format!(
                        "Fronts laundered {} -> {} Clean Vault{crew_note} ({cut_pct}% cut).",
                        fmt_money(out.gross_dirty),
                        fmt_money(out.boss_clean)
                    ),
                );
            }
        }
        save_store(g, st);
    }

    if st.properties.owned_count() == 0 {
        return;
    }

    let Ok(me) = g.player() else { return };
    let Ok(me_pos) = me.position() else { return };

    // 4. Optional House Guards around outdoor Safehouses / Vice Tower HQ.
    maintain_house_guards(g, st, me_pos);

    // 5. Proximity perks: Zero-Heat Sanctuary + Gas Station Auto-Repair/Wash + subtle arrival hint.
    let near = st.properties.nearest_owned(me_pos, PROPERTY_INTERACT_RADIUS_M);
    let Some((pref, dist, _)) = near else {
        st.properties_world.last_hint_prop = None;
        return;
    };
    let Some((name, kind, .., true)) = st.properties.resolve(pref) else {
        return;
    };
    let wire = pref.to_wire_idx();

    // Zero-Heat Sanctuary at owned Safehouses & Vice Tower HQ.
    if kind.is_safehouse_like()
        && now.saturating_sub(st.properties_world.last_sanctuary_ms) >= SANCTUARY_COOLDOWN_MS
        && me.wanted_level().unwrap_or(0) > 0
        && !crate::specialists::has_police_los(g, &me, me_pos)
    {
        st.properties_world.last_sanctuary_ms = now;
        let _ = me.clear_wanted_level();
        let _ = cs_notify(g, &format!("{name}: Zero-Heat Sanctuary cleared your wanted level."));
    }

    // Automatic Gas Station free repair + wash when driving in with a damaged/dirty car.
    if kind == PropertyKind::GasStation
        && dist <= GAS_AUTO_SERVICE_RADIUS_M
        && now.saturating_sub(st.properties_world.last_gas_auto_ms) >= GAS_AUTO_COOLDOWN_MS
    {
        if let Some(veh) = me.vehicle().ok().flatten() {
            let dirty = veh.dirt().unwrap_or(0.0);
            let (hp, max_hp) = veh.health().unwrap_or((1000.0, 1000.0));
            if hp + 5.0 < max_hp || dirty > 0.5 {
                st.properties_world.last_gas_auto_ms = now;
                let _ = veh.repair();
                let _ = veh.set_dirt(0.0);
                let _ = cs_notify(g, &format!("{name}: Crew serviced & washed your ride for FREE."));
            }
        }
    }

    // One-time subtle arrival hint when entering an owned property's radius.
    if st.properties_world.last_hint_prop != Some(wire) {
        st.properties_world.last_hint_prop = Some(wire);
        let hint = format!(
            "At {name} ({}) — press E / D-Pad Right or open HQ on phone for {}.",
            kind.label(),
            kind.on_site_cta()
        );
        crate::cs_hint_notify(g, st, crate::HINT_SLOT_COUNT - 1, &hint);
    }
}

/// v0.7.0: Pins any catalog or custom property (Safehouse, Vice Tower HQ, or Front Business) to the
/// player's exact current `(x, y, z, heading)` coordinates, persists immediately, and refreshes its blip!
pub(crate) fn action_pin_property_here(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    wire_idx: usize,
) -> Result<()> {
    let Ok(me) = g.player() else {
        return cs_notify(g, "Player unavailable — cannot pin location.");
    };
    let pos = me.position()?;
    let hdg = me.heading().unwrap_or(0.0);
    let Some(pref) = PropertyRef::from_wire_idx(wire_idx) else {
        return cs_notify(g, "Invalid property index.");
    };
    let mut st = state.borrow_mut();
    let name = match pref {
        PropertyRef::Catalog(i) => {
            let Some(p) = CATALOG_PROPERTIES.get(i) else {
                drop(st);
                return cs_notify(g, "Invalid catalog property.");
            };
            st.properties.pin_catalog_property(i, [pos.x, pos.y, pos.z], hdg);
            String::from(p.name)
        }
        PropertyRef::Custom(i) => {
            let Some(c) = st.properties.custom.get_mut(i) else {
                drop(st);
                return cs_notify(g, "Invalid custom property.");
            };
            c.pos = [pos.x, pos.y, pos.z];
            c.heading = hdg;
            c.name.clone()
        }
    };
    // Remove stale blip so `sync_property_blips` places it cleanly at the new pinned coords!
    st.properties_world.blips.retain(|&(w, blip)| {
        if w == wire_idx {
            let _ = g.remove_blip(blip);
            false
        } else {
            true
        }
    });
    st.push_log(format!(
        "[PIN] Moved {} to ({:.2}, {:.2}, {:.2}) hdg {:.1}",
        name, pos.x, pos.y, pos.z, hdg
    ));
    save_store(g, &st);
    drop(st);
    cs_notify(
        g,
        &format!(
            "Pinned {} to your spot ({:.1}, {:.1}, {:.1}, hdg {:.0}). Use Export Locations to save a pasteable list!",
            name, pos.x, pos.y, pos.z, hdg
        ),
    )
}

/// v0.7.0: Resets a player-pinned catalog property back to its built-in default coordinates.
pub(crate) fn action_reset_property_pin(
    g: &Game<'_>,
    state: &RefCell<ModState>,
    cat_idx: usize,
) -> Result<()> {
    let Some(p) = CATALOG_PROPERTIES.get(cat_idx) else {
        return cs_notify(g, "Invalid catalog property.");
    };
    let mut st = state.borrow_mut();
    if !st.properties.reset_catalog_pin(cat_idx) {
        drop(st);
        return cs_notify(g, &format!("{} is already at its default location.", p.name));
    }
    let wire = PropertyRef::Catalog(cat_idx).to_wire_idx();
    st.properties_world.blips.retain(|&(w, blip)| {
        if w == wire {
            let _ = g.remove_blip(blip);
            false
        } else {
            true
        }
    });
    st.push_log(format!("[PIN] Reset {} back to default coordinates", p.name));
    save_store(g, &st);
    drop(st);
    cs_notify(g, &format!("Reset {} back to its default coordinates.", p.name))
}

/// Formats a clean, Discord-pasteable summary of all Crime Syndicate properties (catalog + pinned
/// overrides + custom locations + current player position) for `syndicate_locations.txt`.
pub(crate) fn format_locations_export(
    props: &PropertiesState,
    cur_pos: Option<Vec3>,
    cur_hdg: f32,
) -> String {
    let mut out = String::from("# Crime Syndicate — Property & Business Locations Export\n");
    out.push_str("# Paste this file (or any [PINNED] lines) into Discord to bake better defaults into Crime Syndicate!\n\n");
    if let Some(p) = cur_pos {
        out.push_str(&format!(
            "CURRENT_PLAYER_POS: [{:.2}, {:.2}, {:.2}] heading={:.1}\n\n",
            p.x, p.y, p.z, cur_hdg
        ));
    }
    out.push_str("## Catalog Properties (Safehouses, Vice Tower HQ & Front Businesses)\n");
    for (i, cp) in CATALOG_PROPERTIES.iter().enumerate() {
        let pinned = props.is_catalog_pinned(i);
        let (pos, hdg, _, _) = props
            .effective_catalog_loc(i)
            .unwrap_or((cp.pos, cp.heading, cp.lobby, cp.helipad));
        let tag = if pinned { " [PINNED]" } else { " [default]" };
        out.push_str(&format!(
            "- {} ({} | id={}): [{:.2}, {:.2}, {:.2}] heading={:.1}{}\n",
            cp.name,
            cp.kind.label(),
            cp.id,
            pos[0],
            pos[1],
            pos[2],
            hdg,
            tag
        ));
    }
    if !props.custom.is_empty() {
        out.push_str("\n## Custom Acquired Locations\n");
        for c in &props.custom {
            out.push_str(&format!(
                "- {} ({}): [{:.2}, {:.2}, {:.2}] heading={:.1}\n",
                c.name,
                c.kind.label(),
                c.pos[0],
                c.pos[1],
                c.pos[2],
                c.heading
            ));
        }
    }
    out
}

/// v0.7.0: Writes all pinned/custom/default locations to `<game>\mods\viper-crime-syndicate\syndicate_locations.txt`
/// AND logs them to `viper.log` so players can easily share better Front/Safehouse/HQ coordinates!
pub(crate) fn action_export_locations(g: &Game<'_>, state: &RefCell<ModState>) -> Result<()> {
    let (cur_pos, cur_hdg) = g
        .player()
        .ok()
        .map_or((None, 0.0), |me| (me.position().ok(), me.heading().unwrap_or(0.0)));
    let (text, pinned_n, custom_n) = {
        let st = state.borrow();
        (
            format_locations_export(&st.properties, cur_pos, cur_hdg) + &crate::snitch::export_lines(&st.saved_pins),
            st.properties.catalog_overrides.len(),
            st.properties.custom.len(),
        )
    };
    viper::log!("crime-syndicate: === EXPORTED LOCATIONS ({pinned_n} pinned, {custom_n} custom) ===\n{text}");
    let wrote = g.write_mod_file("syndicate_locations.txt", text.as_bytes()).is_ok();
    {
        let mut st = state.borrow_mut();
        st.push_log(format!(
            "[EXPORT] Exported {} pinned & {} custom location(s) to syndicate_locations.txt",
            pinned_n, custom_n
        ));
    }
    if wrote {
        cs_notify(
            g,
            &format!(
                "Exported {pinned_n} pinned + {custom_n} custom location(s) to mods\\viper-crime-syndicate\\syndicate_locations.txt (also logged to viper.log)!"
            ),
        )
    } else {
        cs_notify(
            g,
            &format!(
                "Logged {pinned_n} pinned + {custom_n} custom location(s) to viper.log (file write unavailable)."
            ),
        )
    }
}

/// Pure decision helper for v0.7.0 Safehouse break-in alarm / trespass wanted suppression:
/// when the player enters an owned Safehouse / Tower HQ with `pre_wanted == 0`, suppress
/// crime/alarm escalation and immediately clear 1–2 star burglary/trespass spikes!
pub(crate) fn should_suppress_safehouse_alarm(
    in_owned_safehouse: bool,
    diversion_active: bool,
    pre_wanted: u32,
    current_wanted: u32,
) -> (bool, bool) {
    if !in_owned_safehouse {
        return (false, false);
    }
    let suppress_crimes = !diversion_active && pre_wanted == 0;
    let clear_alarm_spike = pre_wanted == 0 && current_wanted > 0 && current_wanted <= 2;
    (suppress_crimes, clear_alarm_spike)
}

/// Fast-loop on-site Owner Perk input check (`E` / `INPUT_CONTEXT` / D-Pad Right within 28 m of an owned property)
/// + v0.7.0 10 Hz Safehouse Break-In Alarm & Trespass Police Suppression!
/// Strictly gated by `empire::is_gameplay_pad_allowed` so input NEVER fires in Photo Mode, Pause Menu,
/// Cutscenes, or while the 3D Phone is open!
pub(crate) fn poll_property_interact(g: &Game<'_>, state: &RefCell<ModState>) {
    let Ok(me) = g.player() else { return };
    let now = g.now_ms();
    let Ok(pos) = me.position() else { return };

    // v0.7.0: 10 Hz Safehouse Break-In Alarm Suppression (runs even during brief fade/door animations
    // so breaking into your OWN safehouse NEVER triggers a burglary alarm or police response!).
    {
        let wanted = me.wanted_level().unwrap_or(0);
        let (in_safe, div_active, was_suppressed, pre_w) = {
            let Ok(mut st) = state.try_borrow_mut() else { return };
            let in_safe = if st.properties.owned_count() == 0 {
                false
            } else {
                st.properties
                    .nearest_owned(pos, SAFEHOUSE_ALARM_RADIUS_M)
                    .and_then(|(pref, _, _)| st.properties.resolve(pref))
                    .is_some_and(|(_, kind, .., owned)| owned && kind.is_safehouse_like())
            };
            if !in_safe {
                st.properties_world.pre_safehouse_wanted = wanted;
            }
            (
                in_safe,
                st.diversion.is_some(),
                st.properties_world.safehouse_alarm_suppressed,
                st.properties_world.pre_safehouse_wanted,
            )
        };
        let (want_suppress, clear_spike) =
            should_suppress_safehouse_alarm(in_safe, div_active, pre_w, wanted);
        if want_suppress {
            let _ = crate::natives::set_wanted_ignore_crimes(g, &me, true);
            if let Ok(mut st) = state.try_borrow_mut() {
                st.properties_world.safehouse_alarm_suppressed = true;
            }
        } else if was_suppressed {
            if !div_active {
                let _ = crate::natives::set_wanted_ignore_crimes(g, &me, false);
            }
            if let Ok(mut st) = state.try_borrow_mut() {
                st.properties_world.safehouse_alarm_suppressed = false;
            }
        }
        if clear_spike {
            let _ = me.clear_wanted_level();
        }
    }

    if !empire::is_gameplay_pad_allowed(g, &me, now) {
        if let Ok(mut st) = state.try_borrow_mut() {
            st.properties_world.interact_held = false;
        }
        return;
    }
    // Check quickly whether we're standing inside an owned property radius without holding RefMut across calls.
    let (near_owned, cooldown_ok) = {
        let Ok(st) = state.try_borrow() else { return };
        if st.properties.owned_count() == 0 {
            return;
        }
        let near = st
            .properties
            .nearest_owned(pos, PROPERTY_INTERACT_RADIUS_M)
            .is_some();
        let cd = now.saturating_sub(st.properties_world.last_perk_ms) >= PERK_COOLDOWN_MS;
        (near, cd)
    };
    if !near_owned {
        if let Ok(mut st) = state.try_borrow_mut() {
            st.properties_world.interact_held = false;
        }
        return;
    }

    // Keyboard `E` (VK 0x45) or Controller `D-Pad Right` triggers the active on-site Owner Perk.
    let pad_right = viper_rt::pad::read_game_devices()
        .map_or(false, |p| (p.buttons & viper_rt::pad::BTN_DPAD_RIGHT) != 0);
    let key_e = viper_rt::keys::read_game_keyboard().vk_down(0x45);
    let pressed = pad_right || key_e;
    let edge = {
        let Ok(mut st) = state.try_borrow_mut() else { return };
        let prev = st.properties_world.interact_held;
        st.properties_world.interact_held = pressed;
        pressed && !prev
    };
    if edge && cooldown_ok {
        let _ = action_trigger_owner_perk(g, state);
    }
}

/// Cleans up all blips, house guards, and active stamina buff on mod unload.
pub(crate) fn cleanup_properties_world(g: &Game<'_>, pw: &mut PropertiesWorld) {
    for (_, b) in pw.blips.drain(..) {
        let _ = g.remove_blip(b);
    }
    despawn_house_guards(g, pw);
    if pw.safehouse_alarm_suppressed {
        pw.safehouse_alarm_suppressed = false;
        if let Ok(me) = g.player() {
            let _ = crate::natives::set_wanted_ignore_crimes(g, &me, false);
        }
    }
    if pw.stamina_buff_until_ms > 0 {
        pw.stamina_buff_until_ms = 0;
        if let Ok(me) = g.player() {
            let _ = me.set_infinite_stamina(false);
        }
    }
}

/// Ensures `Seat` import stays referenced cleanly when Vice Tower HQ or safehouse helpers expand.
#[allow(dead_code)]
pub(crate) const _DRIVER_SEAT_REF: Seat = Seat::Driver;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_safehouses_tower_and_all_five_front_kinds() {
        assert!(CATALOG_PROPERTIES.len() >= 10);
        assert!(CATALOG_PROPERTIES.iter().any(|p| p.kind == PropertyKind::Safehouse));
        assert!(CATALOG_PROPERTIES.iter().any(|p| p.kind == PropertyKind::TowerHq && p.price >= 5_000_000));
        assert!(CATALOG_PROPERTIES.iter().any(|p| p.kind == PropertyKind::GasStation));
        assert!(CATALOG_PROPERTIES.iter().any(|p| p.kind == PropertyKind::Restaurant));
        assert!(CATALOG_PROPERTIES.iter().any(|p| p.kind == PropertyKind::Gym));
        assert!(CATALOG_PROPERTIES.iter().any(|p| p.kind == PropertyKind::PawnShop));
        assert!(CATALOG_PROPERTIES.iter().any(|p| p.kind == PropertyKind::Nightclub));
        for p in CATALOG_PROPERTIES {
            assert!(p.price >= 250_000);
            assert!(p.pos[0].is_finite() && p.pos[1].is_finite() && p.pos[2].is_finite());
        }
    }

    #[test]
    fn launder_cut_and_accountant_synergy_scale_with_fronts_and_tower() {
        let mut p = PropertiesState::default();
        // Street rate with no fronts / no Accountant = 15%, Accountant alone = 10%.
        assert_eq!(p.effective_launder_cut_pct(false), 15);
        assert_eq!(p.effective_launder_cut_pct(true), 10);

        // 1 Gas Station front ($3K/3h = $24K/day solo, $4.5K/3h = $36K/day with Accountant +50% synergy!):
        // Cut: 12% - 1% = 11% solo; with Accountant = min(11, 10) - 2 = 8%.
        p.set_catalog_owned(5); // Keys Highway Gas & Auto
        assert_eq!(p.total_launder_batch(), 3_000);
        assert_eq!(p.effective_launder_batch(false), 3_000);
        assert_eq!(p.effective_launder_batch(true), 4_500);
        assert_eq!(p.total_passive_revenue_12h(), 4_500);
        assert_eq!(p.effective_launder_cut_pct(false), 11);
        assert_eq!(p.effective_launder_cut_pct(true), 8);

        // Add Vice Tower HQ (-3%) + all other 4 fronts (-4% more): 12 - 5 - 3 = 4% solo; 2% floor with Accountant!
        p.set_catalog_owned(4); // Vice Tower HQ ($6K/3h = $48K/day, $18K/12h)
        p.set_catalog_owned(6); // Diner ($2.5K/3h = $20K/day, $3.5K/12h)
        p.set_catalog_owned(7); // Gym ($3.5K/3h = $28K/day, $5K/12h)
        p.set_catalog_owned(8); // Pawn Shop ($4K/3h = $32K/day, $6.5K/12h)
        p.set_catalog_owned(9); // Nightclub ($5K/3h = $40K/day, $12K/12h)
        assert_eq!(p.effective_launder_cut_pct(false), 4);
        assert_eq!(p.effective_launder_cut_pct(true), 2);
        let base_batch = 6_000 + 3_000 + 2_500 + 3_500 + 4_000 + 5_000;
        assert_eq!(p.total_launder_batch(), base_batch);
        assert_eq!(p.effective_launder_batch(true), base_batch * 150 / 100);
        assert_eq!(p.total_passive_revenue_12h(), 18_000 + 4_500 + 3_500 + 5_000 + 6_500 + 12_000);
    }

    #[test]
    fn gym_speedup_and_pawn_discount_apply_cleanly() {
        let mut p = PropertiesState::default();
        assert_eq!(p.gym_training_speed_cut_pct(), 0);
        assert_eq!(p.pawn_discount_pct(), 0);
        assert_eq!(p.discounted_cost(10_000), 10_000);
        assert_eq!(p.gym_adjusted_duration(4320), 4320);

        p.set_catalog_owned(7); // Gym
        p.set_catalog_owned(8); // Pawn Shop
        assert_eq!(p.gym_training_speed_cut_pct(), 15);
        assert_eq!(p.pawn_discount_pct(), 15);
        assert_eq!(p.discounted_cost(10_000), 8_500);
        assert_eq!(p.gym_adjusted_duration(4320), 3672);
    }

    #[test]
    fn encode_decode_roundtrip_and_legacy_empty_compat() {
        assert_eq!(PropertiesState::decode(""), PropertiesState::default());
        assert_eq!(PropertiesState::decode("corrupt_garbage"), PropertiesState::default());

        let mut p = PropertiesState::default();
        p.set_catalog_owned(0);
        p.set_catalog_owned(4);
        p.set_catalog_owned(5);
        p.house_guards = false;
        p.last_launder_min = 1_440;
        p.last_revenue_min = 2_880;
        p.total_laundered = 450_000;
        p.total_front_revenue = 120_000;
        p.custom.push(CustomProperty {
            id: 1,
            kind: PropertyKind::Nightclub,
            name: String::from("My Ocean Club"),
            pos: [123.45, -456.78, 9.10],
            heading: 180.0,
        });
        p.next_custom_id = 2;
        p.wardrobe[0] = SavedOutfit {
            items: alloc::vec![(0xDEAD_BEEF, 3), (0x1234_5678, 0)],
        };

        let encoded = p.encode();
        let decoded = PropertiesState::decode(&encoded);
        assert_eq!(decoded.owned_catalog, p.owned_catalog);
        assert_eq!(decoded.house_guards, false);
        assert_eq!(decoded.last_launder_min, 1_440);
        assert_eq!(decoded.last_revenue_min, 2_880);
        assert_eq!(decoded.total_laundered, 450_000);
        assert_eq!(decoded.total_front_revenue, 120_000);
        assert_eq!(decoded.custom.len(), 1);
        assert_eq!(decoded.custom[0].name, "My Ocean Club");
        assert_eq!(decoded.custom[0].kind, PropertyKind::Nightclub);
        assert_eq!(decoded.wardrobe[0].items, alloc::vec![(0xDEAD_BEEF, 3), (0x1234_5678, 0)]);
    }

    #[test]
    fn step_properties_economy_launders_with_crew_settlement_and_accountant_synergy() {
        let mut st = ModState::default();
        st.dirty_cash = 60_000;
        st.owed_crew_cuts = 2_000;
        st.owed_crew_since_min = 100;
        st.properties.set_catalog_owned(4); // Vice Tower HQ ($6k/3h, $18k/12h)
        st.properties.set_catalog_owned(5); // Gas Station ($3k/3h, $4.5k/12h)
        st.properties.last_launder_min = 100;
        st.properties.last_revenue_min = 100;

        // Advance 3 game hours (180 min) -> $9K boss cap @ 8% cut, clearing $2K crew cuts FIRST!
        let (out1, cut, rev) = step_properties_economy(&mut st, 280);
        assert_eq!(cut, 8);
        assert_eq!(out1.paid_crew, 2_000);
        assert_eq!(out1.boss_clean, 9_000);
        assert_eq!(st.owed_crew_cuts, 0);
        assert_eq!(st.safe, 9_000);
        assert_eq!(rev, 0);

        // Advance to 820 min (720 min elapsed since 100) -> 3 more 3h cycles ($27K cap) + $22.5K clean rev!
        let (out2, _, rev2) = step_properties_economy(&mut st, 820);
        assert_eq!(out2.boss_clean, 27_000);
        assert_eq!(rev2, 22_500);
        assert_eq!(st.safe, 9_000 + 27_000 + 22_500);
        assert_eq!(st.properties.total_front_revenue, 22_500);
    }

    #[test]
    fn external_safehouses_overlap_dedupes_within_15m() {
        let ext = [[2001.47, 1588.82, 25.72]];
        assert!(overlaps_external_safehouse([2005.0, 1590.0, 25.0], &ext));
        assert!(!overlaps_external_safehouse([1950.0, 1588.82, 25.0], &ext));
    }

    #[test]
    fn property_pin_reset_roundtrip_and_export_work() {
        let mut p = PropertiesState::default();
        assert!(!p.is_catalog_pinned(7));
        assert!(p.pin_catalog_property(7, [1234.5, -567.25, 12.0], 95.5));
        assert!(p.is_catalog_pinned(7));
        let (_, _, pos, hdg, _, _, _) = p.resolve(PropertyRef::Catalog(7)).unwrap();
        assert!((pos[0] - 1234.5).abs() < 0.01 && (hdg - 95.5).abs() < 0.1);

        let enc = p.encode_pins();
        let mut p2 = PropertiesState::default();
        p2.load_pins_from(&enc);
        assert!(p2.is_catalog_pinned(7));
        let (_, _, pos2, hdg2, _, _, _) = p2.resolve(PropertyRef::Catalog(7)).unwrap();
        assert!((pos2[0] - 1234.5).abs() < 0.01 && (hdg2 - 95.5).abs() < 0.1);

        let txt = format_locations_export(&p2, Some(Vec3::new(10.0, 20.0, 3.0)), 45.0);
        assert!(txt.contains("CURRENT_PLAYER_POS: [10.00, 20.00, 3.00] heading=45.0"));
        assert!(txt.contains("Big Day Fight Club & Gym") && txt.contains("[PINNED]"));

        assert!(p2.reset_catalog_pin(7));
        assert!(!p2.is_catalog_pinned(7));
    }

    #[test]
    fn safehouse_alarm_suppression_blocks_breakin_spikes_without_cheesing_active_chase() {
        // Entering owned safehouse clean (pre=0): suppresses crimes + clears 1-2* burglary spike
        assert_eq!(should_suppress_safehouse_alarm(true, false, 0, 0), (true, false));
        assert_eq!(should_suppress_safehouse_alarm(true, false, 0, 1), (true, true));
        assert_eq!(should_suppress_safehouse_alarm(true, false, 0, 2), (true, true));
        // Outside safehouse -> never suppresses
        assert_eq!(should_suppress_safehouse_alarm(false, false, 0, 1), (false, false));
        // Entered while already wanted -> do NOT override pre-existing chase via alarm guard
        assert_eq!(should_suppress_safehouse_alarm(true, false, 3, 3), (false, false));
        // Active Diversion holds wanted flags -> don't fight it
        assert_eq!(should_suppress_safehouse_alarm(true, true, 0, 1), (false, true));
    }
}
