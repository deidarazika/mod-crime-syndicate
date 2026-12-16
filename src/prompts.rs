//! v0.3.18: player-selectable button prompt style (`Auto`, `Keyboard`, `PlayStation`, `Xbox`)
//! and Crime Syndicate's configurable controller menu hotkey.
//!
//! Every user-facing hint, toast, and menu description that names a key or controller button goes
//! through [`ResolvedStyle`] so players can pick their exact prompt glyphs from Settings -> Button
//! prompts instead of guessing from whichever runtime or input mod is loaded.

use alloc::format;
use alloc::string::String;
use viper::button_prompt::InputDevice;

use crate::empire::VehicleClass;

/// Persisted setting: which button / key prompts Crime Syndicate displays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PromptStyle {
    /// Follow the last input device used (and PlayStation names when a PlayStation prompts mod
    /// is running).
    #[default]
    Auto,
    Keyboard,
    PlayStation,
    Xbox,
}

impl PromptStyle {
    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Keyboard,
            2 => Self::PlayStation,
            3 => Self::Xbox,
            _ => Self::Auto,
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::Auto => 0,
            Self::Keyboard => 1,
            Self::PlayStation => 2,
            Self::Xbox => 3,
        }
    }

    pub(crate) fn cycle(self) -> Self {
        match self {
            Self::Auto => Self::PlayStation,
            Self::PlayStation => Self::Xbox,
            Self::Xbox => Self::Keyboard,
            Self::Keyboard => Self::Auto,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Keyboard => "Keyboard",
            Self::PlayStation => "PlayStation",
            Self::Xbox => "Xbox",
        }
    }
}

/// Concrete prompt style after resolving [`PromptStyle::Auto`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResolvedStyle {
    Keyboard,
    PlayStation,
    Xbox,
}

impl ResolvedStyle {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Keyboard => "Keyboard",
            Self::PlayStation => "PlayStation",
            Self::Xbox => "Xbox",
        }
    }

    /// Resolves `setting` against the last active input device and whether a PlayStation prompts
    /// mod is running (used only when `setting == PromptStyle::Auto`).
    pub(crate) fn resolve(setting: PromptStyle, device: InputDevice, ps_mod_running: bool) -> Self {
        match setting {
            PromptStyle::Keyboard => Self::Keyboard,
            PromptStyle::PlayStation => Self::PlayStation,
            PromptStyle::Xbox => Self::Xbox,
            PromptStyle::Auto => match device {
                InputDevice::Keyboard => Self::Keyboard,
                InputDevice::Controller => {
                    if ps_mod_running {
                        Self::PlayStation
                    } else {
                        Self::Xbox
                    }
                }
            },
        }
    }

    pub(crate) fn is_controller(self) -> bool {
        !matches!(self, Self::Keyboard)
    }

    /// Enter / exit vehicle button.
    pub(crate) fn enter(self) -> &'static str {
        match self {
            Self::Keyboard => "F",
            Self::PlayStation => "Triangle",
            Self::Xbox => "Y",
        }
    }

    /// Answer Yes to a crew request.
    pub(crate) fn yes(self) -> &'static str {
        match self {
            Self::Keyboard => "Y",
            Self::PlayStation | Self::Xbox => "D-pad Right",
        }
    }

    /// Answer No to a crew request.
    pub(crate) fn no(self) -> &'static str {
        match self {
            Self::Keyboard => "N",
            Self::PlayStation | Self::Xbox => "D-pad Left",
        }
    }

    /// Ask the driver/pilot what's new during a ride.
    pub(crate) fn ask(self) -> &'static str {
        match self {
            Self::Keyboard => "K",
            Self::PlayStation | Self::Xbox => "D-pad Down",
        }
    }

    /// v0.5.3: Tell the chauffeur/pilot to pull over and stop cleanly.
    pub(crate) fn pull_over(self) -> &'static str {
        match self {
            Self::Keyboard => "Space",
            Self::PlayStation => "Square",
            Self::Xbox => "X",
        }
    }

    /// VIper's shared controller menu chord name in this style.
    pub(crate) fn viper_chord(self) -> &'static str {
        match self {
            Self::PlayStation => "Create + D-pad Down",
            Self::Xbox | Self::Keyboard => "View + D-pad Down",
        }
    }

    /// Formatted token for a context prompt line (`[K]` on Keyboard, `(D-pad Down)` on pads).
    pub(crate) fn prompt_token(self, pad_name: &str, key_name: &str) -> String {
        match self {
            Self::Keyboard => format!("[{key_name}]"),
            Self::PlayStation | Self::Xbox => format!("({pad_name})"),
        }
    }

    /// Styled label for a direct Crime Syndicate controller menu chord.
    pub(crate) fn pad_chord(self, chord: PadMenuChord) -> &'static str {
        let ps = matches!(self, Self::PlayStation);
        match chord {
            PadMenuChord::LbUp => if ps { "L1 + D-pad Up" } else { "LB + D-pad Up" },
            PadMenuChord::RbUp => if ps { "R1 + D-pad Up" } else { "RB + D-pad Up" },
            PadMenuChord::LbRb => if ps { "L1 + R1 (hold)" } else { "LB + RB (hold)" },
            PadMenuChord::Off => if ps { "Off (Create + Down)" } else { "Off (View + Down)" },
        }
    }

    /// Hint shown when standing near a waiting gang vehicle.
    pub(crate) fn ride_wait_hint(self, class: VehicleClass) -> String {
        let b = self.enter();
        match class {
            VehicleClass::Heli => format!("Tap {b}: ride. Hold {b}: fly."),
            VehicleClass::Boat | VehicleClass::Seaplane => format!("Tap {b}: ride. Hold {b}: steer."),
            _ => format!("Tap {b}: ride. Hold {b}: drive."),
        }
    }

    /// Notification when a delivered vehicle arrives and waits for the boss.
    pub(crate) fn ride_arrived_note(self, label_lower: &str, class: VehicleClass) -> String {
        let b = self.enter();
        match class {
            VehicleClass::Heli => format!("Your {label_lower} is down (green blip). Tap {b} to ride, hold {b} to fly."),
            VehicleClass::Boat | VehicleClass::Seaplane => format!("Your {label_lower} is here (green blip). Tap {b} to ride, hold {b} to steer."),
            _ => format!("Your {label_lower} is here (green blip). Tap {b} to ride, hold {b} to drive."),
        }
    }

    /// Parachute bail-out hints.
    pub(crate) fn bail_jump_hint(self) -> String {
        format!("Hold {} to jump", self.enter())
    }

    pub(crate) fn bail_jump_note(self) -> String {
        format!("Parachute on. Hold {} to jump.", self.enter())
    }

    pub(crate) fn boat_board_hint(self) -> String {
        format!("{}: board your speedboat.", self.enter())
    }

    pub(crate) fn get_in_hint(self) -> String {
        format!("{}: get in.", self.enter())
    }

    /// Garage vehicle row description (dynamic enter button).
    pub(crate) fn garage_desc(self, class: VehicleClass) -> String {
        let b = self.enter();
        match class {
            VehicleClass::Car => format!("A gang driver brings it and waits at the wheel: tap {b} by it to ride in the back to your waypoint, hold {b} to drive yourself."),
            VehicleClass::Boat => format!("A gang driver brings it to the water near you (stand on a shore or dock) and waits: press {b} by it to go aboard and be taken to your waypoint."),
            VehicleClass::Heli => format!("A gang pilot flies it in and lands on flat, open ground near you, off the road, with room for the rotor; the pilot waits: press {b} by it to get in, and they fly you to your waypoint."),
            VehicleClass::Plane => String::from("Rolled out for you on the runway at Wild Hog Airfield on Wild Hog Point, facing down it towards the beach (green blip)."),
            VehicleClass::Seaplane => String::from("Moored on the water near you (green blip; stand by a shore or dock)."),
        }
    }

    pub(crate) fn take_wheel_desc(self) -> String {
        format!("Puts you at the wheel of the called vehicle within 30 m (the driver gets out). Holding {} by it does the same.", self.enter())
    }

    /// Settings -> Keys row description.
    pub(crate) fn keys_desc(self, menu_key: Option<&str>, chord: PadMenuChord) -> String {
        let enter = self.enter();
        let yes = self.yes();
        let no = self.no();
        let ask = self.ask();
        let menu = match (self, menu_key) {
            (Self::Keyboard, Some(k)) => format!("Menu: {k}."),
            (Self::Keyboard, None) => String::from("Menu: bind in launcher Key Bindings."),
            (_, Some(k)) if chord != PadMenuChord::Off => format!("Menu: {} (or {k}).", self.pad_chord(chord)),
            (_, Some(k)) => format!("Menu: {} (or {k}).", self.viper_chord()),
            (_, None) if chord != PadMenuChord::Off => format!("Menu: {}.", self.pad_chord(chord)),
            (_, None) => format!("Menu: {}.", self.viper_chord()),
        };
        format!(
            "{menu} Requests: {yes} = yes, {no} = no; {ask} asks the driver. Waiting gang vehicle: tap {enter} to ride, hold {enter} to drive. Rebind keys in the launcher."
        )
    }

    /// One-time startup hint showing how to open the Crew menu.
    pub(crate) fn menu_open_hint(self, kb_key: Option<&str>, chord: PadMenuChord) -> String {
        let pad_part = if chord != PadMenuChord::Off {
            self.pad_chord(chord)
        } else {
            self.viper_chord()
        };
        match (self, kb_key) {
            (Self::Keyboard, Some(k)) => format!("Crime Syndicate: press {k} to open the Crew menu."),
            (Self::Keyboard, None) => String::from("Crime Syndicate: no key opens the Crew menu yet. Bind one in the VIper launcher's Key Bindings tab."),
            (_, Some(k)) => format!("Crime Syndicate: press {pad_part} (or {k}) to open the Crew menu."),
            (_, None) => format!("Crime Syndicate: press {pad_part} to open the Crew menu."),
        }
    }
}

/// Configurable direct controller hotkey that opens Crime Syndicate's menu.
///
/// Chosen to avoid conflicting with GTA VI controls, Crime Syndicate's ride D-pad prompts
/// (`Right` = yes, `Left` = no, `Down` = ask driver), Passenger Seat Stash (`LB + LT/RT`), and
/// VIper's shared mod-menu chord (`View/Create + D-pad Down`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PadMenuChord {
    /// Hold LB/L1 + press D-pad Up (instant edge trigger).
    #[default]
    LbUp,
    /// Hold RB/R1 + press D-pad Up (instant edge trigger).
    RbUp,
    /// Hold LB/L1 + RB/R1 together for 350 ms.
    LbRb,
    /// Disabled; rely on VIper's shared View/Create + D-pad Down menu chord.
    Off,
}

impl PadMenuChord {
    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::LbUp,
            1 => Self::RbUp,
            2 => Self::LbRb,
            3 => Self::Off,
            _ => Self::LbUp,
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::LbUp => 0,
            Self::RbUp => 1,
            Self::LbRb => 2,
            Self::Off => 3,
        }
    }

    pub(crate) fn cycle(self) -> Self {
        match self {
            Self::LbUp => Self::RbUp,
            Self::RbUp => Self::LbRb,
            Self::LbRb => Self::Off,
            Self::Off => Self::LbUp,
        }
    }

    /// Required XInput-style button mask (0 when [`Self::Off`]).
    pub(crate) fn mask(self) -> u16 {
        use viper_rt::pad::{BTN_DPAD_UP, BTN_LB, BTN_RB};
        match self {
            Self::LbUp => BTN_LB | BTN_DPAD_UP,
            Self::RbUp => BTN_RB | BTN_DPAD_UP,
            Self::LbRb => BTN_LB | BTN_RB,
            Self::Off => 0,
        }
    }

    /// Minimum hold time in ms (0 = immediate on chord press edge).
    pub(crate) fn hold_ms(self) -> u64 {
        match self {
            Self::LbRb => 350,
            Self::LbUp | Self::RbUp | Self::Off => 0,
        }
    }
}

/// Edge + hold detector for [`PadMenuChord`], unit-testable without a game handle.
#[derive(Default)]
pub(crate) struct PadChordDetector {
    down_since_ms: Option<u64>,
    fired_this_hold: bool,
    last_fired_ms: u64,
}

impl PadChordDetector {
    const COOLDOWN_MS: u64 = 600;

    /// Feeds current `held` buttons + any latched presses (`latched`, e.g. from the 8 ms thread)
    /// and returns `true` when the chord should open the menu.
    pub(crate) fn update(&mut self, chord: PadMenuChord, held: u16, latched: u16, now: u64) -> bool {
        let mask = chord.mask();
        if mask == 0 {
            self.down_since_ms = None;
            self.fired_this_hold = false;
            return false;
        }
        let hold_ms = chord.hold_ms();
        // For instant bumper + D-pad chords, also catch a fast D-pad tap latched while the bumper
        // is held (even if the D-pad tap was shorter than the 50 ms timer period).
        let active = if hold_ms == 0 {
            let mod_btn = mask & !viper_rt::pad::BTN_DPAD_UP;
            let tap_btn = mask & viper_rt::pad::BTN_DPAD_UP;
            ((held & mask) == mask) || (((held | latched) & mod_btn) == mod_btn && (latched & tap_btn) == tap_btn)
        } else {
            (held & mask) == mask
        };
        if !active {
            self.down_since_ms = None;
            self.fired_this_hold = false;
            return false;
        }
        if self.fired_this_hold {
            return false;
        }
        let since = *self.down_since_ms.get_or_insert(now);
        if now.saturating_sub(since) < hold_ms {
            return false;
        }
        if self.last_fired_ms != 0 && now.saturating_sub(self.last_fired_ms) < Self::COOLDOWN_MS {
            return false;
        }
        self.fired_this_hold = true;
        self.last_fired_ms = now;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viper_rt::pad::{BTN_DPAD_UP, BTN_LB, BTN_RB};

    #[test]
    fn prompt_style_resolution_and_labels() {
        assert_eq!(ResolvedStyle::resolve(PromptStyle::Auto, InputDevice::Keyboard, false), ResolvedStyle::Keyboard);
        assert_eq!(ResolvedStyle::resolve(PromptStyle::Auto, InputDevice::Controller, false), ResolvedStyle::Xbox);
        assert_eq!(ResolvedStyle::resolve(PromptStyle::Auto, InputDevice::Controller, true), ResolvedStyle::PlayStation);
        assert_eq!(ResolvedStyle::resolve(PromptStyle::PlayStation, InputDevice::Keyboard, false), ResolvedStyle::PlayStation);
        assert_eq!(ResolvedStyle::resolve(PromptStyle::Xbox, InputDevice::Keyboard, true), ResolvedStyle::Xbox);
        assert_eq!(ResolvedStyle::resolve(PromptStyle::Keyboard, InputDevice::Controller, true), ResolvedStyle::Keyboard);

        assert_eq!(ResolvedStyle::Keyboard.enter(), "F");
        assert_eq!(ResolvedStyle::PlayStation.enter(), "Triangle");
        assert_eq!(ResolvedStyle::Xbox.enter(), "Y");

        assert_eq!(ResolvedStyle::Keyboard.bail_jump_hint(), "Hold F to jump");
        assert_eq!(ResolvedStyle::PlayStation.bail_jump_hint(), "Hold Triangle to jump");
        assert_eq!(ResolvedStyle::Xbox.bail_jump_hint(), "Hold Y to jump");

        assert_eq!(ResolvedStyle::Keyboard.ride_wait_hint(VehicleClass::Heli), "Tap F: ride. Hold F: fly.");
        assert_eq!(ResolvedStyle::PlayStation.ride_wait_hint(VehicleClass::Heli), "Tap Triangle: ride. Hold Triangle: fly.");
        assert_eq!(ResolvedStyle::Xbox.ride_wait_hint(VehicleClass::Heli), "Tap Y: ride. Hold Y: fly.");

        assert_eq!(ResolvedStyle::PlayStation.pad_chord(PadMenuChord::LbUp), "L1 + D-pad Up");
        assert_eq!(ResolvedStyle::Xbox.pad_chord(PadMenuChord::LbUp), "LB + D-pad Up");
        assert_eq!(ResolvedStyle::PlayStation.pad_chord(PadMenuChord::LbRb), "L1 + R1 (hold)");
        assert_eq!(ResolvedStyle::Xbox.pad_chord(PadMenuChord::LbRb), "LB + RB (hold)");
        assert_eq!(ResolvedStyle::PlayStation.pad_chord(PadMenuChord::Off), "Off (Create + Down)");
        assert_eq!(ResolvedStyle::Xbox.pad_chord(PadMenuChord::Off), "Off (View + Down)");

        assert_eq!(ResolvedStyle::Keyboard.prompt_token("D-pad Down", "K"), "[K]");
        assert_eq!(ResolvedStyle::PlayStation.prompt_token("D-pad Down", "K"), "(D-pad Down)");
        assert_eq!(ResolvedStyle::Xbox.prompt_token("D-pad Right", "Y"), "(D-pad Right)");
    }

    #[test]
    fn prompt_style_and_chord_roundtrip_and_cycle() {
        for s in [PromptStyle::Auto, PromptStyle::Keyboard, PromptStyle::PlayStation, PromptStyle::Xbox] {
            assert_eq!(PromptStyle::from_u8(s.to_u8()), s);
        }
        assert_eq!(PromptStyle::Auto.cycle().cycle().cycle().cycle(), PromptStyle::Auto);

        for c in [PadMenuChord::LbUp, PadMenuChord::RbUp, PadMenuChord::LbRb, PadMenuChord::Off] {
            assert_eq!(PadMenuChord::from_u8(c.to_u8()), c);
        }
        assert_eq!(PadMenuChord::LbUp.cycle().cycle().cycle().cycle(), PadMenuChord::LbUp);
    }

    #[test]
    fn pad_chord_detector_handles_instant_latched_and_hold_chords() {
        let mut d = PadChordDetector::default();
        // LB alone does nothing.
        assert!(!d.update(PadMenuChord::LbUp, BTN_LB, 0, 1_000));
        // Latched D-pad Up while LB is held triggers once.
        assert!(d.update(PadMenuChord::LbUp, BTN_LB, BTN_DPAD_UP, 1_050));
        // Still holding LB + Up does not re-fire.
        assert!(!d.update(PadMenuChord::LbUp, BTN_LB | BTN_DPAD_UP, 0, 1_100));
        // Release, then re-press within cooldown -> ignored.
        assert!(!d.update(PadMenuChord::LbUp, 0, 0, 1_200));
        assert!(!d.update(PadMenuChord::LbUp, BTN_LB | BTN_DPAD_UP, 0, 1_300));
        // After cooldown -> fires again.
        assert!(!d.update(PadMenuChord::LbUp, 0, 0, 1_700));
        assert!(d.update(PadMenuChord::LbUp, BTN_LB | BTN_DPAD_UP, 0, 1_800));

        // Hold chord (LB + RB, 350 ms).
        let mut h = PadChordDetector::default();
        assert!(!h.update(PadMenuChord::LbRb, BTN_LB | BTN_RB, 0, 5_000));
        assert!(!h.update(PadMenuChord::LbRb, BTN_LB | BTN_RB, 0, 5_300));
        assert!(h.update(PadMenuChord::LbRb, BTN_LB | BTN_RB, 0, 5_360));
        assert!(!h.update(PadMenuChord::LbRb, BTN_LB | BTN_RB, 0, 5_500));

        // Off never fires.
        let mut off = PadChordDetector::default();
        assert!(!off.update(PadMenuChord::Off, 0xFFFF, 0xFFFF, 10_000));
    }
}
