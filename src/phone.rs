//! v0.5.0: Live 3D in-hand Phone UI (`SYNDICATE OS`) powered by `viper::phone::PhoneApp`.
//!
//! Runs right on GTA VI's 3D phone screen (`512x1024`) alongside the classic VIper mod menu
//! (which remains intact as fallback). Exposes every v0.4.0 feature — HQ, Crew, Ops,
//! High-Risk Ops (Manager SUV briefing, The Yacht Job + Owned Luxury Yacht, Military Jet
//! Heist + Owned P-996 LAZER), Syndicate Garage with call-in fees, Settings, Encrypted Ops
//! Log, and Debug quick-test tools.

use super::*;
use viper::phone::{json_escape, json_get_i64, json_get_str, PhoneApp, PhoneAppInfo, PhoneSession, PhoneSource};

const PHONE_UI_HTML: &str = include_str!("phone_ui.html");

const MAX_PHONE_SOLDIERS: usize = 96;
const MAX_PHONE_PROSPECTS: usize = 8;
const MAX_PHONE_MANAGERS: usize = 16;
const MAX_PHONE_ACTIVE_OPS: usize = 6;
const MAX_PHONE_CHAT: usize = 14;

/// Parsed action dispatched from `src/phone_ui.html` via `window.viper.send(...)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PhoneAction {
    Hello,
    Scan,
    CollectSafe,
    CallBackup,
    DismissBackup,
    StandDownCrew,
    FavourYes,
    FavourNo,
    BuyUpgrade(usize),
    Recruit(usize),
    SoldierCall(u32),
    SoldierHome(u32),
    SoldierBail(u32),
    SoldierCut(u32),
    CycleManager(usize),
    CycleManagerSquad(usize),
    ToggleManagerStandingOrder(usize),
    ToggleFund,
    ThrowParty,
    CycleMission,
    /// v1.0.0-beta.38 Snitch saved pins.
    PinHere,
    PinAt(i64, i64),
    WaypointAt(i64, i64),
    PinDelete(usize),
    PinWaypoint(usize),
    /// v1.0.0-beta.37 WashApp: wash at most this many dollars.
    LaunderAmount(usize),
    /// v1.0.0-beta.36 Gigslist: pick a mission type / squad size directly.
    SetMission(usize),
    SetSquadSize(usize),
    CycleTarget,
    CycleSquadSize,
    ToggleLead,
    DispatchNow,
    CycleFence(usize),
    MeetManagers(usize),
    BriefReply(usize),
    YachtApproach(usize),
    YachtElite,
    YachtBribe,
    YachtLaunch,
    YachtTravel,
    YachtRide,
    YachtSpawnToggle,
    YachtArmory,
    YachtRelocate,
    YachtSkipTransit,
    YachtRadioToggle,
    YachtRadioStation,
    YachtScubaToggle,
    YachtArmoryBig1,
    YachtArmoryBig2,
    YachtArmorySmall,
    MarkGangBase(usize),
    MarkMsgsRead,
    /// v1.0.0-beta.35 Papergram: open a contact thread (`idx` >= thread count closes it).
    UiOpenThread(usize),
    /// Reply choice `id` (0 / 1) in thread `idx`.
    /// (thread, reply index, squad).
    ChatReply(usize, u32, usize),
    PrisonAuto,
    SetEliteArrest(usize),
    /// "Change face" for soldier `id` / manager row `idx`.
    SoldierFace(u32),
    ManagerFace(usize),
    HireHacker,
    HireSoviet,
    TrackDirtyCop,
    BribeDirtyCop,
    PayKovacsBribe,
    ToggleKovacsPassive,
    PaySenatorPayroll,
    ClearWanted,
    HireAccountant,
    HireLawyer,
    LaunderDirtyCash,
    EmergencyLaunder,
    AssignManagerLaunder,
    FallenFamily(usize),
    FallenKeep(usize),
    RehireAssoc(usize),
    BankIntel,
    BankElite,
    BankGetaway,
    BankLaunch,
    PrisonHeliRig,
    PrisonGuardIntel,
    PrisonLaunch,
    PrisonLeadLive,
    PrisonSkipFlight,
    JetInside,
    JetElite,
    JetJammer,
    JetLaunch,
    JetCall,
    JetTravel,
    GarageCall(usize),
    GarageRide,
    GarageSkip,
    GarageWheel,
    GarageTune,
    PullOver,
    CycleColour,
    /// v1.0.0-beta.40 Settings: pick a value directly (swatches / segmented controls).
    SetColour(usize),
    SetPrompts(usize),
    SetHintMode(usize),
    SetNotify(usize),
    SetLethality(usize),
    SetTextSize(usize),
    PaintCar,
    CycleTextSize,
    ToggleHighContrast,
    ToggleHeliCam,
    TogglePhoneMode,
    ToggleStance,
    CycleLethality,
    CycleNotify,
    CycleHintMode,
    ToggleSpeech,
    CyclePrompts,
    CyclePadChord,
    ToggleMarkers,
    ToggleHeistMasks,
    RicoPendriveLike,
    RicoPendriveOff,
    RicoPendriveToggle,
    SaveAppOrder(String),
    PropBuyCatalog(usize),
    PropBuyHere(usize),
    PropWaypoint(usize),
    PropTravel(usize),
    PropSleep,
    PropPerk,
    PropClearNpcs,
    PropTowerHeli,
    PropToggleGuards,
    PropWardSave(usize),
    PropWardWear(usize),
    LaunchDiversionAuto,
    LaunchDiversion(usize),
    CycleManagerReserve,
    BailAll,
    PinPropertyHere(usize),
    ResetPropertyPin(usize),
    ExportLocations,
    /// v1.0.0-beta.42: TestFright > Developer tools > Dump current vehicle.
    DumpVehicle,
    DumpVehicleMem,
    SkyfallScanLazers,
    SkyfallFlightRecToggle,
    SkyfallFlightRecMark,
    SkyfallFlightRecUndo,
    SkyfallFlightRecCycleProfile,
    SkyfallFlightRecSetProfile(usize),
    DivSandboxStart(usize),
    DivSandboxSaveToggle,
    DivSandboxCleanup,
    UiNavDepth(usize),
    SkyfallRoute,
    SkyfallTargetCount,
    SkyfallTrainJet,
    SkyfallLaunchPart1,
    SkyfallPrep(u8),
    SkyfallPinVcia,
    SkyfallPinDrop,
    SkyfallLaunchPart2,
    SkyfallSkipFlight,
    SkyfallToggleCam,
    SkyfallDetonate,
    DebugResetDiversion,
    DebugUnlockSkyfall,
    DebtPrep(u8),
    DebtLaunch,
    DebtReassureArmstrong,
    DebugUnlockDebtCeiling,
    DebugFinishDebtPreps,
    DebugTriggerAmbush,
    ToggleHeistBypass,
    DebugAction(usize),
    Playtest(usize),
    QaRandomNext,
    QaStart(usize),
    QaSelectTier(u8),
    QaToggleCheck(usize),
    /// v1.0.0-beta.41: answer check `idx` with `id` (1 PASS, 2 ISSUE, 3 SKIP).
    QaAnswer(usize, u32),
    QaFinish,
    QaSkip,
    QaAbandon,
}

/// v1.0.0-beta.45: Turbo's Ride Status line for a delivery stage (`None` = no longer a ride).
pub(crate) fn turbo_stage_line(stage: DeliveryStage) -> Option<&'static str> {
    match stage {
        DeliveryStage::Loading | DeliveryStage::Seating => Some("Getting ready"),
        DeliveryStage::Driving => Some("On the way"),
        DeliveryStage::Waiting => Some("Here, waiting for you"),
        DeliveryStage::Taxi => Some("Riding to your waypoint"),
        DeliveryStage::Skipping => Some("Skipping ahead"),
        DeliveryStage::AtAirstrip => Some("Waiting at the airfield"),
        DeliveryStage::Parked => Some("Parked nearby"),
        DeliveryStage::Arrived | DeliveryStage::Fled => None,
    }
}

impl PhoneAction {
    /// Parses a JSON payload emitted by `phone_ui.html` (e.g. `{"action":"garage_call","idx":5}`).
    pub(crate) fn parse(msg: &str) -> Option<Self> {
        let act = json_get_str(msg, "action")?;
        let idx = || json_get_i64(msg, "idx").and_then(|v| usize::try_from(v).ok());
        let id = || json_get_i64(msg, "id").and_then(|v| u32::try_from(v).ok());
        match act.as_str() {
            "hello" => Some(Self::Hello),
            "scan" => Some(Self::Scan),
            "collect_safe" => Some(Self::CollectSafe),
            "call_backup" => Some(Self::CallBackup),
            "dismiss_backup" => Some(Self::DismissBackup),
            "stand_down_crew" => Some(Self::StandDownCrew),
            "favour_yes" => Some(Self::FavourYes),
            "favour_no" => Some(Self::FavourNo),
            "buy_upgrade" => Some(Self::BuyUpgrade(idx()?)),
            "recruit" => Some(Self::Recruit(idx()?)),
            "soldier_call" => Some(Self::SoldierCall(id()?)),
            "soldier_home" => Some(Self::SoldierHome(id()?)),
            "soldier_bail" => Some(Self::SoldierBail(id()?)),
            "soldier_cut" => Some(Self::SoldierCut(id()?)),
            "cycle_mgr" => Some(Self::CycleManager(idx()?)),
            "cycle_mgr_squad" => Some(Self::CycleManagerSquad(idx()?)),
            "mgr_standing_order" => Some(Self::ToggleManagerStandingOrder(idx()?)),
            "toggle_fund" => Some(Self::ToggleFund),
            "throw_party" => Some(Self::ThrowParty),
            "cycle_mission" => Some(Self::CycleMission),
            "pin_here" => Some(Self::PinHere),
            "pin_at" => Some(Self::PinAt(json_get_i64(msg, "x")?, json_get_i64(msg, "y")?)),
            "waypoint_at" => Some(Self::WaypointAt(json_get_i64(msg, "x")?, json_get_i64(msg, "y")?)),
            "pin_delete" => Some(Self::PinDelete(idx()?)),
            "pin_waypoint" => Some(Self::PinWaypoint(idx()?)),
            "launder_amount" => Some(Self::LaunderAmount(idx()?)),
            "set_mission" => Some(Self::SetMission(idx()?)),
            "set_squad_size" => Some(Self::SetSquadSize(idx()?)),
            "cycle_target" => Some(Self::CycleTarget),
            "cycle_squad_size" => Some(Self::CycleSquadSize),
            "toggle_lead" => Some(Self::ToggleLead),
            "dispatch_now" => Some(Self::DispatchNow),
            "cycle_fence" => Some(Self::CycleFence(idx()?)),
            "meet_managers" => Some(Self::MeetManagers(idx().unwrap_or(0))),
            "brief_reply" => Some(Self::BriefReply(idx()?)),
            "yacht_approach" => Some(Self::YachtApproach(idx()?)),
            "yacht_elite" => Some(Self::YachtElite),
            "yacht_bribe" => Some(Self::YachtBribe),
            "yacht_launch" => Some(Self::YachtLaunch),
            "yacht_travel" => Some(Self::YachtTravel),
            "yacht_ride" => Some(Self::YachtRide),
            "yacht_spawn_toggle" => Some(Self::YachtSpawnToggle),
            "yacht_armory" => Some(Self::YachtArmory),
            "yacht_relocate" => Some(Self::YachtRelocate),
            "yacht_skip_transit" => Some(Self::YachtSkipTransit),
            "yacht_radio" => Some(Self::YachtRadioToggle),
            "yacht_radio_station" => Some(Self::YachtRadioStation),
            "yacht_scuba" => Some(Self::YachtScubaToggle),
            "armory_big1" => Some(Self::YachtArmoryBig1),
            "armory_big2" => Some(Self::YachtArmoryBig2),
            "armory_small" => Some(Self::YachtArmorySmall),
            "mark_gang_base" => Some(Self::MarkGangBase(idx()?)),
            "mark_msgs_read" => Some(Self::MarkMsgsRead),
            "ui_open_thread" => Some(Self::UiOpenThread(idx()?)),
            "chat_reply" => Some(Self::ChatReply(
                idx()?,
                id()?,
                json_get_i64(msg, "sq").and_then(|v| usize::try_from(v).ok()).unwrap_or(0),
            )),
            "prison_auto" => Some(Self::PrisonAuto),
            "set_elite_arrest" => Some(Self::SetEliteArrest(idx()?)),
            "soldier_face" => Some(Self::SoldierFace(id()?)),
            "mgr_face" => Some(Self::ManagerFace(idx()?)),
            "hire_hacker" => Some(Self::HireHacker),
            "hire_soviet" => Some(Self::HireSoviet),
            "track_dirty_cop" => Some(Self::TrackDirtyCop),
            "bribe_dirty_cop" => Some(Self::BribeDirtyCop),
            "pay_kovacs_bribe" => Some(Self::PayKovacsBribe),
            "toggle_kovacs_passive" => Some(Self::ToggleKovacsPassive),
            "pay_senator_payroll" => Some(Self::PaySenatorPayroll),
            "clear_wanted" => Some(Self::ClearWanted),
            "hire_accountant" => Some(Self::HireAccountant),
            "hire_lawyer" => Some(Self::HireLawyer),
            "launder_dirty_cash" => Some(Self::LaunderDirtyCash),
            "emergency_launder" => Some(Self::EmergencyLaunder),
            "assign_mgr_launder" => Some(Self::AssignManagerLaunder),
            "fallen_family" => Some(Self::FallenFamily(idx()?)),
            "fallen_keep" => Some(Self::FallenKeep(idx()?)),
            "rehire_assoc" => Some(Self::RehireAssoc(idx()?)),
            "bank_intel" => Some(Self::BankIntel),
            "bank_elite" => Some(Self::BankElite),
            "bank_getaway" => Some(Self::BankGetaway),
            "bank_launch" => Some(Self::BankLaunch),
            "prison_heli_rig" => Some(Self::PrisonHeliRig),
            "prison_guard_intel" => Some(Self::PrisonGuardIntel),
            "prison_launch" => Some(Self::PrisonLaunch),
            "prison_lead_live" => Some(Self::PrisonLeadLive),
            "prison_skip_flight" => Some(Self::PrisonSkipFlight),
            "jet_inside" => Some(Self::JetInside),
            "jet_elite" => Some(Self::JetElite),
            "jet_jammer" => Some(Self::JetJammer),
            "jet_launch" => Some(Self::JetLaunch),
            "jet_call" => Some(Self::JetCall),
            "jet_travel" => Some(Self::JetTravel),
            "garage_call" => Some(Self::GarageCall(idx()?)),
            "garage_ride" => Some(Self::GarageRide),
            "garage_skip" => Some(Self::GarageSkip),
            "garage_wheel" => Some(Self::GarageWheel),
            "garage_tune" => Some(Self::GarageTune),
            "pull_over" => Some(Self::PullOver),
            "cycle_colour" => Some(Self::CycleColour),
            "set_colour" => Some(Self::SetColour(idx()?)),
            "set_prompts" => Some(Self::SetPrompts(idx()?)),
            "set_hint_mode" => Some(Self::SetHintMode(idx()?)),
            "set_notify" => Some(Self::SetNotify(idx()?)),
            "set_lethality" => Some(Self::SetLethality(idx()?)),
            "set_text_size" => Some(Self::SetTextSize(idx()?)),
            "paint_car" => Some(Self::PaintCar),
            "cycle_text_size" => Some(Self::CycleTextSize),
            "toggle_high_contrast" => Some(Self::ToggleHighContrast),
            "toggle_helicam" => Some(Self::ToggleHeliCam),
            "toggle_phone_mode" => Some(Self::TogglePhoneMode),
            "toggle_stance" => Some(Self::ToggleStance),
            "cycle_lethality" => Some(Self::CycleLethality),
            "cycle_notify" => Some(Self::CycleNotify),
            "cycle_hint_mode" => Some(Self::CycleHintMode),
            "toggle_speech" => Some(Self::ToggleSpeech),
            "cycle_prompts" => Some(Self::CyclePrompts),
            "cycle_pad_chord" => Some(Self::CyclePadChord),
            "toggle_markers" => Some(Self::ToggleMarkers),
            "toggle_heist_masks" => Some(Self::ToggleHeistMasks),
            "rico_pendrive_like" => Some(Self::RicoPendriveLike),
            "rico_pendrive_off" => Some(Self::RicoPendriveOff),
            "rico_pendrive_toggle" => Some(Self::RicoPendriveToggle),
            "save_app_order" => Some(Self::SaveAppOrder(json_get_str(msg, "order").unwrap_or_default())),
            "prop_buy_cat" => Some(Self::PropBuyCatalog(idx()?)),
            "prop_buy_here" => Some(Self::PropBuyHere(idx()?)),
            "prop_wp" => Some(Self::PropWaypoint(idx()?)),
            "prop_travel" => Some(Self::PropTravel(idx()?)),
            "prop_sleep" => Some(Self::PropSleep),
            "prop_perk" => Some(Self::PropPerk),
            "prop_clear_npcs" => Some(Self::PropClearNpcs),
            "prop_tower_heli" => Some(Self::PropTowerHeli),
            "prop_guards" => Some(Self::PropToggleGuards),
            "prop_ward_save" => Some(Self::PropWardSave(idx()?)),
            "prop_ward_wear" => Some(Self::PropWardWear(idx()?)),
            "launch_diversion_auto" => Some(Self::LaunchDiversionAuto),
            "launch_diversion" => Some(Self::LaunchDiversion(idx()?)),
            "cycle_mgr_reserve" => Some(Self::CycleManagerReserve),
            "bail_all" => Some(Self::BailAll),
            "pin_prop" => Some(Self::PinPropertyHere(idx()?)),
            "reset_prop_pin" => Some(Self::ResetPropertyPin(idx()?)),
            "export_locs" => Some(Self::ExportLocations),
            "dump_vehicle" => Some(Self::DumpVehicle),
            "dump_vehicle_mem" => Some(Self::DumpVehicleMem),
            "skyfall_scan_lazers" => Some(Self::SkyfallScanLazers),
            "skyfall_rec_toggle" => Some(Self::SkyfallFlightRecToggle),
            "skyfall_rec_mark" => Some(Self::SkyfallFlightRecMark),
            "skyfall_rec_undo" => Some(Self::SkyfallFlightRecUndo),
            "skyfall_rec_profile" => Some(Self::SkyfallFlightRecCycleProfile),
            "skyfall_rec_set_profile" => Some(Self::SkyfallFlightRecSetProfile(idx()?)),
            "div_sandbox_start" => Some(Self::DivSandboxStart(idx()?)),
            "div_sandbox_save" => Some(Self::DivSandboxSaveToggle),
            "div_sandbox_clean" => Some(Self::DivSandboxCleanup),
            "ui_nav_depth" => Some(Self::UiNavDepth(idx()?)),
            "skyfall_route" => Some(Self::SkyfallRoute),
            "skyfall_targets" => Some(Self::SkyfallTargetCount),
            "skyfall_train_jet" => Some(Self::SkyfallTrainJet),
            "skyfall_launch_p1" => Some(Self::SkyfallLaunchPart1),
            "skyfall_prep" => Some(Self::SkyfallPrep(idx()? as u8)),
            "skyfall_pin_vcia" => Some(Self::SkyfallPinVcia),
            "skyfall_pin_drop" => Some(Self::SkyfallPinDrop),
            "skyfall_launch_p2" => Some(Self::SkyfallLaunchPart2),
            "skyfall_skip" => Some(Self::SkyfallSkipFlight),
            "skyfall_cam" => Some(Self::SkyfallToggleCam),
            "skyfall_detonate" => Some(Self::SkyfallDetonate),
            "debug_reset_diversion" => Some(Self::DebugResetDiversion),
            "debug_unlock_skyfall" => Some(Self::DebugUnlockSkyfall),
            "debt_prep" => Some(Self::DebtPrep(idx()? as u8)),
            "debt_launch" => Some(Self::DebtLaunch),
            "debt_reassure" => Some(Self::DebtReassureArmstrong),
            "debug_unlock_debt" => Some(Self::DebugUnlockDebtCeiling),
            "debug_finish_debt_preps" => Some(Self::DebugFinishDebtPreps),
            "debug_trigger_ambush" => Some(Self::DebugTriggerAmbush),
            "toggle_heist_bypass" => Some(Self::ToggleHeistBypass),
            "dbg" => Some(Self::DebugAction(idx()?)),
            "playtest" => Some(Self::Playtest(idx()?)),
            "qa_random" => Some(Self::QaRandomNext),
            "qa_start" => Some(Self::QaStart(idx()?)),
            "qa_tier" => Some(Self::QaSelectTier(idx()? as u8)),
            "qa_check" => Some(Self::QaToggleCheck(idx()?)),
            "qa_answer" => Some(Self::QaAnswer(idx()?, id()?)),
            "qa_finish" => Some(Self::QaFinish),
            "qa_skip" => Some(Self::QaSkip),
            "qa_abandon" => Some(Self::QaAbandon),
            _ => None,
        }
    }
}

/// Serializes the full Crime Syndicate state (including v0.4.0 High-Risk Ops, Owned Yacht,
/// Military Jet, Manager SUV Briefing, Garage with call-in fees, Investments, Fences, Morale,
/// and Crew) into a compact JSON snapshot for `SYNDICATE OS` (`src/phone_ui.html`).
pub(crate) fn build_phone_state_json(st: &ModState) -> String {
    let now_min = st.clock.minutes;
    let (hh, mm) = st.clock.last_hm.unwrap_or((12, 0));
    let clock = format!("{hh:02}:{mm:02}");

    let kind = st.selected_mission;
    let loot = kind.loot_kind();
    let fence = st.fences.get(loot);
    let avail_refs: Vec<&Soldier> = st
        .soldiers
        .iter()
        .filter(|s| matches!(s.status, SoldierStatus::Available))
        .take(st.selected_squad_size.clamp(1, MAX_SQUAD_DISPATCH))
        .collect();
    let mods = job_mods(st, st.selected_lead);
    let odds = compute_success_chance_pct(kind, &avail_refs, st.lethality, fence, mods.odds_bonus);
    let (min_p, max_p) = kind.base_payout_range();
    let target_str = match st.selected_target {
        MissionTarget::MapWaypoint => match st.last_waypoint {
            Some((wx, wy)) => format!("Waypoint ({:.0},{:.0})", wx, wy),
            None => String::from("Waypoint (Unset)"),
        },
        other => String::from(other.short_label()),
    };
    let dist_m = st.trip_distance_m(st.selected_target);
    let eta_min = mission_minutes_with(
        kind,
        dist_m,
        st.mission_time_pct,
        false,
        st.upgrades.site_cut_pct(),
        garage_travel_cut_pct(st.garage),
    );
    let n = avail_refs.len().max(1) as u32;
    let mid = (min_p + max_p) / 2;
    let bonus = (n - 1) * SQUAD_LOOT_BONUS_PCT + distance_bonus_pct(dist_m) + mods.score_bonus_pct;
    let score = ((mid as u64) * (100 + bonus as u64) / 100 * fence.payout_pct(loot) as u64 / 100) as u32;
    let (cuts, _, crew_pct) = split_cuts(score, &avail_refs, 0);
    let crew_cut: u32 = cuts.iter().map(|(_, c)| *c).sum();
    let boss_share = score.saturating_sub(crew_cut);

    let colour_name = GANG_COLOURS.get(st.colour as usize).map_or("Stock paint", |c| c.0);
    let colour_hex = empire::gang_colour_hex(st.colour);
    let colour_rgb = empire::gang_colour_rgb_css(st.colour);
    let active_heist_kind = if st.prison_break_scene.is_some() {
        "prison_break"
    } else if st.skyfall_airbase.is_some() {
        "skyfall_p1"
    } else if st.skyfall_kidnap.is_some() {
        "skyfall_p2"
    } else if st.debt_ceiling_scene.is_some() {
        "debt_ceiling"
    } else if st.heist.active_op.is_some() {
        "high_risk"
    } else {
        ""
    };
    let fund_label = fmt_money(favours::family_fund_monthly(st.soldiers.len()) as u64);
    let party_label = fmt_money(favours::party_price(st.soldiers.len()) as u64);
    let pad_chord_label = st.resolved_style.pad_chord(st.pad_menu_chord);

    let mut j = String::with_capacity(6144);
    j.push_str("{\"type\":\"state\"");
    j.push_str(&format!(",\"version\":\"{}\"", json_escape(MOD_VERSION)));
    j.push_str(&format!(",\"clock\":\"{}\"", json_escape(&clock)));
    j.push_str(&format!(",\"rep\":{}", st.rep));
    let (align_num, align_lbl) = st.live_profile.unwrap_or((st.alignment, alignment_label(st.alignment)));
    j.push_str(&format!(",\"alignment\":{}", align_num));
    j.push_str(&format!(",\"alignLabel\":\"{}\"", json_escape(align_lbl)));
    j.push_str(&format!(",\"totalEarned\":\"{}\"", json_escape(&fmt_money(st.total_earned))));
    j.push_str(&format!(",\"totalOps\":{}", st.total_ops));
    j.push_str(&format!(",\"wins\":{}", st.successful_ops));
    j.push_str(&format!(",\"safe\":{}", st.safe));
    j.push_str(&format!(",\"safeLabel\":\"{}\"", json_escape(&fmt_money(st.safe))));
    j.push_str(&format!(",\"dirtyCash\":{}", st.dirty_cash));
    j.push_str(&format!(",\"dirtyCashLabel\":\"{}\"", json_escape(&fmt_money(st.dirty_cash))));
    let launder_cut = st.specialists.apply_treasury_fee_cut(
        st.properties
            .effective_launder_cut_pct(st.specialists.accountant_hired),
    );
    j.push_str(&format!(",\"launderCutPct\":{launder_cut}"));
    let rem_today = specialists::vault_daily_remaining_ro(st);
    let emg_rem = specialists::emergency_launder_remaining(st);
    let (bail_all_n, bail_all_cost, _) = bail_all_quote(st);
    let bail_all_ready = bail_all_n > 0 && can_use_bail_all(st.clock.minutes / 1440, st.bail_all_last_day);
    let owed_days = if st.owed_crew_cuts > 0 && st.owed_crew_since_min > 0 {
        st.clock.minutes.saturating_sub(st.owed_crew_since_min) / specialists::GAME_DAY_MIN
    } else {
        0
    };
    let mgr_launder = st
        .managers
        .iter()
        .find(|m| m.order == ManagerOrder::Laundering)
        .map_or("", |m| m.codename.as_str());
    let can_mgr_launder = !st.specialists.accountant_unlocked
        && !st.specialists.accountant_hired
        && !st.managers.is_empty();
    let acct_daily = specialists::accountant_daily_boss_cap(st.upgrades.fronts);
    let laundered_today = specialists::laundered_today_ro(st);
    let launder_limit = specialists::total_daily_launder_limit(st);
    let (weekly_total, _, _, _) = specialists::weekly_payroll_amount(st);
    let payroll_eta = if weekly_total == 0 {
        String::from("None")
    } else if st.missed_payroll_weeks > 0 {
        format!("OVERDUE ({}w!)", st.missed_payroll_weeks)
    } else if st.last_payroll_min == 0 {
        String::from("in 7d")
    } else {
        let due = st.last_payroll_min.saturating_add(specialists::WEEKLY_PAYROLL_MIN);
        if now_min >= due {
            String::from("Due now")
        } else {
            format!("in {}", remaining_label(due, now_min))
        }
    };
    j.push_str(&format!(",\"owedCuts\":{}", st.owed_crew_cuts));
    j.push_str(&format!(",\"owedCutsLabel\":\"{}\"", json_escape(&fmt_money(st.owed_crew_cuts))));
    j.push_str(&format!(",\"owedDays\":{owed_days}"));
    j.push_str(&format!(",\"vaultRem\":{rem_today}"));
    j.push_str(&format!(",\"vaultRemLabel\":\"{}\"", json_escape(&fmt_money(rem_today))));
    j.push_str(&format!(",\"emgRem\":{emg_rem}"));
    j.push_str(&format!(",\"emgRemLabel\":\"{}\"", json_escape(&fmt_money(emg_rem))));
    j.push_str(&format!(",\"mgrReserve\":{}", st.manager_reserve));
    j.push_str(&format!(
        ",\"bailAll\":{{\"n\":{bail_all_n},\"cost\":\"{}\",\"ready\":{bail_all_ready}}}",
        json_escape(&fmt_money(bail_all_cost))
    ));
    j.push_str(&format!(",\"launderedToday\":{laundered_today}"));
    j.push_str(&format!(",\"launderedTodayLabel\":\"{}\"", json_escape(&fmt_money(laundered_today))));
    j.push_str(&format!(",\"launderLimit\":{launder_limit}"));
    j.push_str(&format!(",\"launderLimitLabel\":\"{}\"", json_escape(&fmt_money(launder_limit))));
    j.push_str(&format!(",\"familyOwed\":{}", st.family_owed));
    j.push_str(&format!(",\"familyOwedLabel\":\"{}\"", json_escape(&fmt_money(st.family_owed))));
    j.push_str(&format!(",\"nextPayroll\":{weekly_total}"));
    j.push_str(&format!(",\"nextPayrollLabel\":\"{}\"", json_escape(&fmt_money(weekly_total))));
    j.push_str(&format!(",\"nextPayrollEta\":\"{}\"", json_escape(&payroll_eta)));
    // v1.0.0-beta.37 WashApp payroll breakdown and how far through the pay week we are.
    {
        let (_, s_n, m_n, sp_n) = specialists::weekly_payroll_amount(st);
        let week_pct = if st.last_payroll_min == 0 {
            0
        } else {
            (now_min.saturating_sub(st.last_payroll_min).min(specialists::WEEKLY_PAYROLL_MIN) * 100
                / specialists::WEEKLY_PAYROLL_MIN.max(1)) as u32
        };
        j.push_str(&format!(
            ",\"payroll\":{{\"crewN\":{s_n},\"crew\":\"{}\",\"mgrN\":{m_n},\"mgr\":\"{}\",\"specN\":{sp_n},\"spec\":\"{}\",\"weekPct\":{week_pct}}}",
            json_escape(&fmt_money(s_n as u64 * specialists::WEEKLY_SOLDIER_SALARY)),
            json_escape(&fmt_money(m_n as u64 * specialists::WEEKLY_MANAGER_SALARY)),
            json_escape(&fmt_money(sp_n as u64 * specialists::WEEKLY_SPECIALIST_SALARY)),
        ));
    }
    j.push_str(&format!(",\"missedWeeks\":{}", st.missed_payroll_weeks));
    j.push_str(",\"fallenChoices\":[");
    for (i, f) in st.pending_fallen_choices.iter().take(6).enumerate() {
        if i > 0 {
            j.push(',');
        }
        j.push_str(&format!(
            "{{\"n\":\"{}\",\"a\":\"{}\"}}",
            json_escape(&f.soldier_name),
            json_escape(&fmt_money(f.amount))
        ));
    }
    j.push_str("],\"skilledAssoc\":[");
    for (i, a) in st.skilled_associates.iter().take(8).enumerate() {
        if i > 0 {
            j.push(',');
        }
        let role = if a.is_manager { "Mgr" } else if a.elite { "Elite" } else { "Crew" };
        j.push_str(&format!(
            "{{\"n\":\"{}\",\"r\":\"{}\",\"c\":\"{}\"}}",
            json_escape(&a.codename),
            role,
            json_escape(&fmt_money(a.rehire_cost as u64))
        ));
    }
    j.push(']');
    j.push_str(&format!(",\"mgrLaunder\":\"{}\"", json_escape(mgr_launder)));
    j.push_str(&format!(",\"canMgrLaunder\":{can_mgr_launder}"));
    j.push_str(&format!(",\"acctDaily\":\"{}\"", json_escape(&fmt_money(acct_daily))));
    j.push_str(&format!(",\"morale\":{}", st.morale));
    j.push_str(&format!(",\"moraleLabel\":\"{}\"", json_escape(favours::morale_label(st.morale))));
    j.push_str(&format!(",\"fundOn\":{}", st.fund_on));
    j.push_str(&format!(",\"fundLabel\":\"{}\"", json_escape(&fund_label)));
    j.push_str(&format!(",\"partyLabel\":\"{}\"", json_escape(&party_label)));
    j.push_str(&format!(",\"fallenCount\":{}", st.fallen.len()));
    j.push_str(&format!(",\"avail\":{}", st.available_soldier_count()));
    j.push_str(&format!(",\"crewCount\":{}", st.soldiers.len()));
    j.push_str(&format!(",\"crewCap\":{}", max_soldiers_for_rep(st.rep)));
    j.push_str(&format!(",\"backupCount\":{}", st.street_backup_count()));
    j.push_str(&format!(",\"maxBackup\":{}", st.max_backup));
    j.push_str(&format!(",\"hangOut\":{}", st.hang_out));
    j.push_str(&format!(",\"lethality\":\"{}\"", json_escape(st.lethality.label())));
    j.push_str(&format!(",\"notify\":\"{}\"", json_escape(st.notify.label())));
    j.push_str(&format!(",\"hintMode\":\"{}\"", json_escape(st.hint_mode.label())));
    j.push_str(&format!(",\"speech\":{}", st.speech));
    j.push_str(&format!(",\"heliCam\":{}", st.heli_outside_cam));
    j.push_str(&format!(",\"phoneUiDefault\":{}", st.phone_ui_default));
    j.push_str(&format!(",\"crewMarkers\":{}", st.crew_markers));
    j.push_str(&format!(",\"heistMasks\":{}", st.heist_masks));
    j.push_str(",\"appOrder\":[");
    for (i, id) in st.app_order.split(',').filter(|s| !s.is_empty()).enumerate() {
        if i > 0 { j.push(','); }
        j.push('"'); j.push_str(id); j.push('"');
    }
    j.push(']');
    j.push_str(&format!(
        ",\"ricoPendrive\":{{\"liked\":{},\"badBoss\":{},\"enabled\":{}}}",
        st.rico_pendrive_liked, st.rico_pendrive_bad_boss, st.rico_pendrive_enabled
    ));
    j.push_str(&format!(",\"promptStyle\":\"{}\"", json_escape(st.prompt_style.label())));
    j.push_str(&format!(",\"resolvedPromptStyle\":\"{}\"", json_escape(st.resolved_style.label())));
    j.push_str(&format!(",\"padChord\":\"{}\"", json_escape(&pad_chord_label)));
    j.push_str(&format!(",\"colourName\":\"{}\"", json_escape(colour_name)));
    // v1.0.0-beta.40 Settings: every choice of each setting, in index order, and the current index.
    {
        let list = |labels: &[&str]| -> String {
            let parts: Vec<String> = labels.iter().map(|l| format!("\"{}\"", json_escape(l))).collect();
            parts.join(",")
        };
        let colours: Vec<String> = (0..GANG_COLOURS.len())
            .map(|i| format!("{{\"n\":\"{}\",\"hex\":\"{}\"}}", json_escape(GANG_COLOURS[i].0), empire::gang_colour_hex(i as u8)))
            .collect();
        let prompts: Vec<&str> = (0..4u8).map(|i| crate::prompts::PromptStyle::from_u8(i).label()).collect();
        let hints: Vec<&str> = (0..3u8).map(|i| HintMode::from_u8(i).label()).collect();
        let notifies: Vec<&str> = (0..3u8).map(|i| NotifyMode::from_u8(i).label()).collect();
        let leth: Vec<&str> = (0..3u8).map(|i| LethalityDirective::from_u8(i).label()).collect();
        let arrests: Vec<&str> = heist::ELITE_ARREST_CHOICES.iter().map(|c| c.1).collect();
        let arrest_idx = heist::ELITE_ARREST_CHOICES.iter().position(|c| c.0 == st.elite_arrest_pct).unwrap_or(2);
        j.push_str(&format!(
            ",\"opts\":{{\"colours\":[{}],\"colour\":{},\"prompts\":[{}],\"prompt\":{},\"hints\":[{}],\"hint\":{},\"notifies\":[{}],\"notify\":{},\"leth\":[{}],\"lethIdx\":{},\"arrests\":[{}],\"arrestIdx\":{arrest_idx}}}",
            colours.join(","),
            st.colour,
            list(&prompts),
            st.prompt_style.to_u8(),
            list(&hints),
            st.hint_mode.to_u8(),
            list(&notifies),
            st.notify.to_u8(),
            list(&leth),
            st.lethality.to_u8(),
            list(&arrests),
        ));
    }
    j.push_str(&format!(",\"colourHex\":\"{colour_hex}\""));
    j.push_str(&format!(",\"colourRgb\":\"{colour_rgb}\""));
    j.push_str(&format!(",\"wantedLevel\":{}", st.last_wanted_level));
    j.push_str(&format!(",\"activeHeistKind\":\"{active_heist_kind}\""));
    j.push_str(&format!(",\"phoneTextSize\":{}", st.phone_text_size));
    j.push_str(&format!(",\"phoneHighContrast\":{}", st.phone_high_contrast));
    let pa = st.playtest_audit();
    j.push_str(&format!(
        ",\"playtestAudit\":{{\"activeOp\":\"{}\",\"vehs\":{},\"npcs\":{},\"blips\":{},\"followers\":{},\"cleanup\":\"{}\"}}",
        json_escape(pa.active_op),
        pa.tracked_vehs,
        pa.tracked_npcs,
        pa.tracked_blips,
        pa.followers,
        json_escape(&pa.last_cleanup)
    ));
    j.push_str(&format!(",\"garageTuned\":{}", st.garage_tuned));
    j.push_str(&format!(",\"debugFreeCalls\":{}", st.debug_free_calls));
    j.push_str(&format!(",\"mgrSlots\":{}", total_manager_slots_for_rep(st.rep)));
    j.push_str(&format!(",\"jobSlots\":{}", max_managers_for_rep(st.rep)));
    j.push_str(&format!(",\"recSlots\":{}", max_recruiters_for_rep(st.rep)));

    // Open crew favour request
    j.push_str(",\"favour\":");
    if let Some(ref f) = st.favour {
        j.push_str(&format!(
            "{{\"asker\":\"{}\",\"summary\":\"{}\",\"cost\":\"{}\"}}",
            json_escape(f.asker),
            json_escape(f.kind.summary()),
            json_escape(&fmt_money(f.cost as u64)),
        ));
    } else {
        j.push_str("null");
    }

    // Investments (3 items)
    j.push_str(",\"upgrades\":[");
    for (i, k) in UpgradeKind::ALL.iter().enumerate() {
        if i > 0 {
            j.push(',');
        }
        let tier = st.upgrades.get(*k);
        let next_price = k.next_price(tier).map(|p| fmt_money(p as u64)).unwrap_or_default();
        j.push_str(&format!(
            "{{\"label\":\"{}\",\"tier\":{},\"effect\":\"{}\",\"nextPrice\":\"{}\"}}",
            json_escape(k.label()),
            tier,
            json_escape(&k.effect(tier)),
            json_escape(&next_price),
        ));
    }
    j.push(']');

    // Dispatch planner
    j.push_str(",\"dispatch\":{");
    j.push_str(&format!("\"mission\":\"{}\"", json_escape(kind.label())));
    j.push_str(&format!(",\"loot\":\"{}\"", json_escape(kind.loot_label())));
    j.push_str(&format!(
        ",\"baseRange\":\"{}-{}\"",
        json_escape(&fmt_money(min_p as u64)),
        json_escape(&fmt_money(max_p as u64))
    ));
    j.push_str(&format!(",\"repReward\":{}", kind.rep_reward()));
    j.push_str(&format!(",\"target\":\"{}\"", json_escape(&target_str)));
    j.push_str(&format!(",\"distKm\":\"{:.1}\"", dist_m as f32 / 1000.0));
    j.push_str(&format!(",\"distBonus\":{}", distance_bonus_pct(dist_m)));
    j.push_str(&format!(",\"squadSize\":{}", st.selected_squad_size));
    j.push_str(&format!(",\"lead\":{}", st.selected_lead));
    j.push_str(&format!(",\"odds\":{}", odds));
    j.push_str(&format!(",\"eta\":\"{}\"", json_escape(&fmt_game_span(eta_min))));
    j.push_str(&format!(",\"score\":\"{}\"", json_escape(&fmt_money(score as u64))));
    j.push_str(&format!(",\"crewCut\":\"{}\"", json_escape(&fmt_money(crew_cut as u64))));
    j.push_str(&format!(",\"crewPct\":{}", crew_pct));
    j.push_str(&format!(",\"bossShare\":\"{}\"", json_escape(&fmt_money(boss_share as u64))));
    j.push_str(&format!(",\"fence\":\"{}\"", json_escape(&fence.label(loot))));
    // v1.0.0-beta.36: the job board (every mission type the player can dispatch).
    j.push_str(&format!(",\"missionIdx\":{},\"missions\":[", kind.to_u8()));
    let n_kinds = if st.specialists.politician_perks_active() { 5 } else { 4 };
    for i in 0..n_kinds {
        let mk = MissionKind::from_u8(i);
        let (lo, hi) = mk.base_payout_range();
        if i > 0 {
            j.push(',');
        }
        j.push_str(&format!(
            "{{\"i\":{},\"name\":\"{}\",\"loot\":\"{}\",\"range\":\"{}-{}\",\"rep\":{}}}",
            i,
            json_escape(mk.label()),
            json_escape(mk.loot_label()),
            json_escape(&fmt_money(lo as u64)),
            json_escape(&fmt_money(hi as u64)),
            mk.rep_reward(),
        ));
    }
    j.push(']');
    j.push('}');

    // Active regular operations (capped)
    j.push_str(",\"activeOps\":[");
    for (i, op) in st.active_missions.iter().take(MAX_PHONE_ACTIVE_OPS).enumerate() {
        if i > 0 {
            j.push(',');
        }
        let eta = if op.led {
            String::from("Wait for Boss")
        } else {
            remaining_label(op.complete_at_min, now_min)
        };
        j.push_str(&format!(
            "{{\"kind\":\"{}\",\"target\":\"{}\",\"crew\":{},\"mgr\":{},\"eta\":\"{}\",\"pct\":{}}}",
            json_escape(op.kind.label()),
            json_escape(&op.target_label),
            op.soldier_ids.len(),
            op.manager_id.is_some(),
            json_escape(&eta),
            {
                let span = op.complete_at_min.saturating_sub(op.started_min).max(1);
                (now_min.saturating_sub(op.started_min).min(span) * 100 / span) as u32
            },
        ));
    }
    j.push(']');

    // Scanned prospects (capped)
    j.push_str(",\"prospects\":[");
    for (i, p) in st.scanned.iter().take(MAX_PHONE_PROSPECTS).enumerate() {
        if i > 0 {
            j.push(',');
        }
        let d = p.profile.disposition;
        let check = check_can_recruit(d, st.rep, st.soldiers.len(), st.managers.len());
        let can_rec = check.is_ok();
        let status = match check {
            Ok(()) => String::from("Ready"),
            Err(RecruitBlocked::Uninterested) => String::from("Uninterested"),
            Err(RecruitBlocked::NeedsRep(r)) => format!("Needs {r} Rep"),
            Err(RecruitBlocked::SoldierRosterFull(_)) => String::from("Crew Full"),
            Err(RecruitBlocked::ManagerRosterFull(_)) => String::from("Mgrs Full"),
        };
        j.push_str(&format!(
            "{{\"name\":\"{}\",\"dist\":{},\"disp\":\"{}\",\"canRecruit\":{},\"status\":\"{}\",\"cmb\":{},\"stl\":{},\"drv\":{},\"cut\":{}}}",
            json_escape(&p.profile.codename),
            p.distance_m,
            json_escape(d.label()),
            can_rec,
            json_escape(&status),
            p.profile.combat,
            p.profile.stealth,
            p.profile.driving,
            p.profile.cut_pct,
        ));
    }
    j.push(']');

    // Crew roster (capped for ring size; prioritize backup/jailed/available first)
    j.push_str(",\"soldiers\":[");
    for (i, s) in st.soldiers.iter().take(MAX_PHONE_SOLDIERS).enumerate() {
        if i > 0 {
            j.push(',');
        }
        let (st_code, st_txt, bail) = match s.status {
            SoldierStatus::Available => ("avail", String::from("Available"), 0u32),
            SoldierStatus::StreetBackup => ("backup", String::from("Backup"), 0u32),
            SoldierStatus::OnMission { return_at_min } => (
                "op",
                format!("Op {}", remaining_label(return_at_min, now_min)),
                0u32,
            ),
            SoldierStatus::Imprisoned { bail_cost } => ("jail", format!("Jail ${bail_cost}"), bail_cost),
        };
        j.push_str(&format!(
            "{{\"id\":{},\"f\":{},\"name\":\"{}\",\"elite\":{},\"spec\":{},\"state\":\"{}\",\"status\":\"{}\",\"cmb\":{},\"stl\":{},\"drv\":{},\"cut\":{},\"ops\":{},\"bail\":{}}}",
            s.id,
            crate::papergram::soldier_face(st, s.id, crate::is_female_model(s.model_hash).unwrap_or(false)),
            json_escape(&s.codename),
            s.elite,
            s.elite_ops,
            st_code,
            json_escape(&st_txt),
            s.combat,
            s.stealth,
            s.driving,
            s.cut_pct,
            s.missions_done,
            bail,
        ));
    }
    j.push(']');

    // Operations managers (capped)
    j.push_str(",\"managers\":[");
    let locked_7 = st.managers.len() >= MAX_SQUADS + 1;
    for (i, m) in st.managers.iter().take(MAX_PHONE_MANAGERS).enumerate() {
        if i > 0 {
            j.push(',');
        }
        let active_cnt = st.active_missions.iter().filter(|job| job.manager_id == Some(m.id)).count();
        let sq = match m.order {
            ManagerOrder::Recruiting => "Recruiting",
            ManagerOrder::Laundering => "Laundering",
            _ => squad_label(m.squad),
        };
        let note = match m.order {
            ManagerOrder::Idle => String::from("Idle"),
            ManagerOrder::Recruiting => {
                if m.ready_at_min > now_min {
                    format!("next {}", remaining_label(m.ready_at_min, now_min))
                } else {
                    String::from("scouting")
                }
            }
            ManagerOrder::Laundering => {
                if m.ready_at_min > now_min {
                    format!("wash {}", remaining_label(m.ready_at_min, now_min))
                } else {
                    String::from("$10K/d (15%)")
                }
            }
            _ if active_cnt > 0 => format!("{active_cnt} ops out"),
            _ if m.ready_at_min > now_min => format!("rest {}", remaining_label(m.ready_at_min, now_min)),
            _ => String::from("ready"),
        };
        j.push_str(&format!(
            "{{\"id\":{},\"f\":{},\"name\":\"{}\",\"order\":\"{}\",\"squad\":\"{}\",\"locked\":{},\"cut\":{},\"ops\":{},\"note\":\"{}\",\"standingOrder\":\"{}\",\"ruthless\":{}}}",
            m.id,
            crate::papergram::manager_face(st, m.id),
            json_escape(&m.codename),
            json_escape(m.order.label()),
            json_escape(sq),
            locked_7,
            m.cut_pct,
            m.ops_managed,
            json_escape(&note),
            json_escape(m.standing_order.label()),
            m.standing_order == StandingOrder::NoWitnesses,
        ));
    }
    j.push(']');

    // Fences (4 loot kinds)
    j.push_str(",\"fences\":[");
    let fence_rows = [
        (LootKind::Drugs, "Drugs (Gang Raids)"),
        (LootKind::Jewelry, "Jewelry (Heists)"),
        (LootKind::MarkedBills, "Marked Bills (Convoys)"),
        (LootKind::Ransom, "Ransom (VIP Ops)"),
    ];
    for (i, (lk, title)) in fence_rows.iter().enumerate() {
        if i > 0 {
            j.push(',');
        }
        j.push_str(&format!(
            "{{\"name\":\"{}\",\"val\":\"{}\"}}",
            json_escape(title),
            json_escape(&st.fences.get(*lk).label(*lk)),
        ));
    }
    j.push(']');

    // Garage (14 vehicles across Cars, Motorcycles, Boats, Aircraft + call-in fees)
    j.push_str(",\"garage\":[");
    for (i, it) in GARAGE.iter().enumerate() {
        if i > 0 {
            j.push(',');
        }
        let owned = garage_owned(st.garage, i);
        let on_way = st.deliveries.iter().find(|d| d.item == i).map(|d| d.stage);
        let fee = empire::effective_call_cost(i, st.debug_free_calls);
        let detail = match (owned, on_way) {
            (false, _) => format!("Buy {}", fmt_money(it.price as u64)),
            (true, Some(DeliveryStage::Loading | DeliveryStage::Seating | DeliveryStage::Driving)) => String::from("En route"),
            (true, Some(DeliveryStage::Waiting)) => String::from("Here"),
            (true, Some(DeliveryStage::Taxi | DeliveryStage::Skipping)) => String::from("Riding"),
            (true, Some(DeliveryStage::AtAirstrip)) => String::from("At airfield"),
            (true, Some(_)) => String::from("Parked"),
            (true, None) => {
                if fee > 0 {
                    format!("Call {}", fmt_money(fee as u64))
                } else {
                    String::from("Call Free")
                }
            }
        };
        let sub = if let Some(Some((_, model_name))) = st.garage_models.get(i) {
            format!("{} | {}", model_name, if owned { "Owned" } else { "Buy to unlock" })
        } else if owned {
            String::from("Owned")
        } else {
            String::from("Buy to unlock")
        };
        j.push_str(&format!(
            "{{\"idx\":{},\"cat\":\"{}\",\"label\":\"{}\",\"owned\":{},\"sub\":\"{}\",\"detail\":\"{}\",\"price\":{},\"fee\":{},\"drv\":\"{}\"}}",
            i,
            it.category.key(),
            json_escape(it.label),
            owned,
            json_escape(&sub),
            json_escape(&detail),
            it.price,
            fee,
            empire::specialist_for_garage_item(i).name,
        ));
    }
    j.push(']');
    // v1.0.0-beta.45: Turbo's Ride Status card (the first delivery still under way).
    j.push_str(",\"ride\":");
    match st.deliveries.iter().find(|d| GARAGE.get(d.item).is_some() && turbo_stage_line(d.stage).is_some()) {
        Some(d) => j.push_str(&format!(
            "{{\"idx\":{},\"label\":\"{}\",\"stage\":\"{}\",\"waiting\":{},\"drv\":\"{}\"}}",
            d.item,
            json_escape(GARAGE[d.item].label),
            turbo_stage_line(d.stage).unwrap_or(""),
            d.stage == DeliveryStage::Waiting,
            empire::specialist_for_garage_item(d.item).name,
        )),
        None => j.push_str("null"),
    }

    if let Some(li) = st.last_called.filter(|&i| i < GARAGE.len() && garage_owned(st.garage, i)) {
        let fee = empire::effective_call_cost(li, st.debug_free_calls);
        let fee_str = if fee > 0 { fmt_money(fee as u64) } else { String::from("Free") };
        j.push_str(&format!(
            ",\"lastCalledIdx\":{},\"lastCalledLabel\":\"{}\",\"lastCalledFee\":\"{}\"",
            li,
            json_escape(GARAGE[li].label),
            json_escape(&fee_str),
        ));
    } else {
        j.push_str(",\"lastCalledIdx\":-1,\"lastCalledLabel\":\"\",\"lastCalledFee\":\"\"");
    }

    // Active Manager SUV Briefing (live dialogue choices)
    j.push_str(",\"meeting\":");
    if let Some(ref mt) = st.meeting {
        let stage = match mt.stage {
            heist::MeetingStage::Loading | heist::MeetingStage::Seating => "SUV dispatching",
            heist::MeetingStage::Approaching => "SUV approaching",
            heist::MeetingStage::WaitingForBoss => "Climb into SUV",
            heist::MeetingStage::Cruising => "Cruising briefing",
            heist::MeetingStage::PullingOver => "Pulling over",
        };
        let intro = heist::briefing_intro(mt.op, mt.beat);
        let choices = heist::briefing_choices(mt.op, mt.beat);
        j.push_str(&format!(
            "{{\"stage\":\"{}\",\"beat\":{},\"intro\":\"{}\",\"choices\":[",
            json_escape(stage),
            mt.beat,
            json_escape(intro),
        ));
        for (i, ch) in choices.iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            let primary = matches!(ch.action, heist::DialogueAction::AcceptOp);
            j.push_str(&format!(
                "{{\"label\":\"{}\",\"primary\":{}}}",
                json_escape(ch.label),
                primary,
            ));
        }
        j.push_str("]}");
    } else {
        j.push_str("null");
    }

    // High-Risk Ops (Yacht Job, Reserve Bank Heist, Military Jet Heist & Prison Break Heist)
    let y_unlocked = heist::is_yacht_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
    let b_unlocked = heist::is_bank_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
    let j_unlocked = heist::is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked);
    let y_odds = heist::yacht_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists);
    let b_odds = heist::bank_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists);
    let j_odds = heist::jet_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists);
    let p_odds = heist::prison_break_odds_with(&st.heist, &st.upgrades, st.morale, &st.specialists);
    let y_approach = match st.heist.yacht_approach {
        heist::YachtApproach::None => "None",
        heist::YachtApproach::Speedboat => "Speedboat",
        heist::YachtApproach::SeaHeli => "SeaHeli",
    };
    let jet_fee = if st.debug_free_calls { 0 } else { heist::LAZER_CALL_COST };
    let jet_fee_str = if jet_fee > 0 { fmt_money(jet_fee as u64) } else { String::from("Free") };

    let y_eq = heist::elite_training_quote_with(
        heist::HighRiskOp::Yacht,
        heist::count_specialty_elites(&st.soldiers, heist::HighRiskOp::Yacht),
        &st.specialists,
    );
    let b_eq = heist::elite_training_quote_with(
        heist::HighRiskOp::Bank,
        heist::count_specialty_elites(&st.soldiers, heist::HighRiskOp::Bank),
        &st.specialists,
    );
    let j_eq = heist::elite_training_quote_with(
        heist::HighRiskOp::MilitaryJet,
        heist::count_specialty_elites(&st.soldiers, heist::HighRiskOp::MilitaryJet),
        &st.specialists,
    );
    let prep_eta = |k: heist::PrepKind| -> String {
        st.heist
            .active_prep_for(k)
            .map(|p| remaining_label(p.complete_at_min, now_min))
            .unwrap_or_default()
    };
    let y_el_label = if !prep_eta(heist::PrepKind::YachtElite).is_empty() {
        format!("Training ({})", prep_eta(heist::PrepKind::YachtElite))
    } else if st.heist.yacht_elite_trained && y_eq.need_train == 0 {
        String::from("12/12 READY (+16%)")
    } else if y_eq.need_train == 0 {
        String::from("12/12 READY")
    } else {
        format!("{} ({}/12, ~{})", fmt_money(y_eq.cost as u64), y_eq.existing, fmt_game_span(y_eq.duration_min))
    };
    let y_br_label = if !prep_eta(heist::PrepKind::YachtBribe).is_empty() {
        format!("In prog ({})", prep_eta(heist::PrepKind::YachtBribe))
    } else if st.heist.yacht_patrol_bribed {
        String::from("DONE (+14%)")
    } else {
        String::from("$120K (2d, +14%)")
    };
    let j_in_label = if !prep_eta(heist::PrepKind::JetInsideMan).is_empty() {
        format!("In prog ({})", prep_eta(heist::PrepKind::JetInsideMan))
    } else if st.heist.jet_inside_man {
        String::from("DONE (+15%)")
    } else {
        String::from("$250K (2d, +15%)")
    };
    let j_el_label = if !prep_eta(heist::PrepKind::JetElite).is_empty() {
        format!("Training ({})", prep_eta(heist::PrepKind::JetElite))
    } else if st.heist.jet_elite_trained && j_eq.need_train == 0 {
        String::from("12/12 READY (+18%)")
    } else if j_eq.need_train == 0 {
        String::from("12/12 READY")
    } else {
        format!("{} ({}/12, ~{})", fmt_money(j_eq.cost as u64), j_eq.existing, fmt_game_span(j_eq.duration_min))
    };
    let j_jm_label = if !prep_eta(heist::PrepKind::JetRadarJam).is_empty() {
        format!("In prog ({})", prep_eta(heist::PrepKind::JetRadarJam))
    } else if st.heist.jet_radar_jammed {
        String::from("DONE (+17%)")
    } else {
        String::from("$350K (3d, +17%)")
    };
    let b_in_label = if !prep_eta(heist::PrepKind::BankVaultIntel).is_empty() {
        format!("In prog ({})", prep_eta(heist::PrepKind::BankVaultIntel))
    } else if st.heist.bank_vault_intel {
        String::from("DONE (+16%)")
    } else {
        format!("{} (12h, +16%)", fmt_money(heist::COST_BANK_INTEL as u64))
    };
    let b_el_label = if !prep_eta(heist::PrepKind::BankElite).is_empty() {
        format!("Training ({})", prep_eta(heist::PrepKind::BankElite))
    } else if st.heist.bank_elite_trained && b_eq.need_train == 0 {
        format!("{}/{} READY (+18%)", heist::BANK_ELITE_TEAM_SIZE, heist::BANK_ELITE_TEAM_SIZE)
    } else if b_eq.need_train == 0 {
        format!("{}/{} READY", heist::BANK_ELITE_TEAM_SIZE, heist::BANK_ELITE_TEAM_SIZE)
    } else {
        format!(
            "{} ({}/{}, ~{})",
            fmt_money(b_eq.cost as u64),
            b_eq.existing,
            heist::BANK_ELITE_TEAM_SIZE,
            fmt_game_span(b_eq.duration_min)
        )
    };
    let b_gt_label = if !prep_eta(heist::PrepKind::BankGetaway).is_empty() {
        format!("In prog ({})", prep_eta(heist::PrepKind::BankGetaway))
    } else if st.heist.bank_getaway_ready {
        String::from("DONE (+15%)")
    } else {
        format!("{} (12h, +15%)", fmt_money(heist::COST_BANK_GETAWAY as u64))
    };
    let p_hl_label = if !prep_eta(heist::PrepKind::PrisonHeliRig).is_empty() {
        format!("In prog ({})", prep_eta(heist::PrepKind::PrisonHeliRig))
    } else if st.heist.prison_break_heli_rig {
        String::from("DONE (+14%)")
    } else {
        String::from("$100K (12h, +14%)")
    };
    let p_gd_label = if !prep_eta(heist::PrepKind::PrisonGuardIntel).is_empty() {
        format!("In prog ({})", prep_eta(heist::PrepKind::PrisonGuardIntel))
    } else if st.heist.prison_break_guard_intel {
        String::from("DONE (+12%)")
    } else {
        String::from("$85K (1d, +12%)")
    };

    let heist_bypass = st.heist.force_unlocked && st.debt_ceiling.force_unlocked;
    j.push_str(",\"heist\":{");
    j.push_str(&format!("\"bypass\":{},\"forceUnlocked\":{}", heist_bypass, st.heist.force_unlocked));
    j.push_str(&format!(",\"yachtUnlocked\":{}", y_unlocked));
    j.push_str(&format!(",\"yachtAccepted\":{}", st.heist.yacht_accepted));
    j.push_str(&format!(",\"yachtOwned\":{}", st.heist.yacht_owned));
    j.push_str(&format!(",\"yachtSpawnPoint\":{}", st.heist.yacht_spawn_point));
    j.push_str(&format!(",\"yachtApproach\":\"{}\"", y_approach));
    j.push_str(&format!(",\"yachtElite\":{}", st.heist.yacht_elite_trained));
    j.push_str(&format!(",\"yachtBribe\":{}", st.heist.yacht_patrol_bribed));
    j.push_str(&format!(",\"yachtEliteTxt\":\"{}\"", json_escape(&y_el_label)));
    j.push_str(&format!(",\"yachtBribeTxt\":\"{}\"", json_escape(&y_br_label)));
    j.push_str(&format!(",\"yachtPreps\":{}", st.heist.yacht_preps_done()));
    j.push_str(&format!(",\"yachtOdds\":{}", y_odds));
    j.push_str(&format!(",\"yachtHeliReady\":{}", st.yacht_world.sea_heli_settled));
    let anchor = st.heist.anchor_vec();
    let y_model = if st.yacht_world.yacht_model_label.is_empty() {
        "Calder CB69"
    } else {
        st.yacht_world.yacht_model_label.as_str()
    };
    j.push_str(&format!(",\"yachtModel\":\"{}\"", json_escape(y_model)));
    j.push_str(&format!(",\"yachtAnchor\":\"{:.0},{:.0}\"", anchor.x, anchor.y));
    j.push_str(&format!(",\"yachtTransit\":{}", st.yacht_world.transit.is_some()));
    j.push_str(&format!(",\"yachtSailing\":{}", st.yacht_world.transit.as_ref().is_some_and(|t| t.sailing)));
    j.push_str(&format!(",\"yachtRadio\":{}", st.heist.yacht_radio_on));
    let y_stn = heist::current_yacht_station_label(st);
    j.push_str(&format!(",\"yachtRadioStation\":\"{}\"", json_escape(&y_stn)));
    j.push_str(&format!(",\"yachtScuba\":{}", st.heist.yacht_scuba_on));
    j.push_str(&format!(",\"armoryBig1\":\"{}\"", json_escape(st.heist.big_arm_1().label())));
    j.push_str(&format!(",\"armoryBig2\":\"{}\"", json_escape(st.heist.big_arm_2().label())));
    j.push_str(&format!(",\"armorySmall\":\"{}\"", json_escape(st.heist.small_arm().label())));
    j.push_str(&format!(",\"deckCrew\":{}", st.yacht_world.deck_crew.len()));
    j.push_str(&format!(",\"deckDancers\":{}", st.yacht_world.deck_dancers.len()));
    j.push_str(&format!(",\"jetUnlocked\":{}", j_unlocked));
    j.push_str(&format!(",\"jetAccepted\":{}", st.heist.jet_accepted));
    j.push_str(&format!(",\"jetOwned\":{}", st.heist.jet_owned));
    j.push_str(&format!(",\"jetInside\":{}", st.heist.jet_inside_man));
    j.push_str(&format!(",\"jetElite\":{}", st.heist.jet_elite_trained));
    j.push_str(&format!(",\"jetJammer\":{}", st.heist.jet_radar_jammed));
    j.push_str(&format!(",\"jetInsideTxt\":\"{}\"", json_escape(&j_in_label)));
    j.push_str(&format!(",\"jetEliteTxt\":\"{}\"", json_escape(&j_el_label)));
    j.push_str(&format!(",\"jetJammerTxt\":\"{}\"", json_escape(&j_jm_label)));
    j.push_str(&format!(",\"jetPreps\":{}", st.heist.jet_preps_done()));
    j.push_str(&format!(",\"jetOdds\":{}", j_odds));
    j.push_str(&format!(",\"jetCallFee\":\"{}\"", json_escape(&jet_fee_str)));
    j.push_str(&format!(",\"bankUnlocked\":{}", b_unlocked));
    j.push_str(&format!(",\"bankAccepted\":{}", st.heist.bank_accepted));
    j.push_str(&format!(",\"bankDone\":{}", st.heist.bank_heist_done));
    j.push_str(&format!(",\"bankIntel\":{}", st.heist.bank_vault_intel));
    j.push_str(&format!(",\"bankElite\":{}", st.heist.bank_elite_trained));
    j.push_str(&format!(",\"bankGetaway\":{}", st.heist.bank_getaway_ready));
    j.push_str(&format!(",\"bankIntelTxt\":\"{}\"", json_escape(&b_in_label)));
    j.push_str(&format!(",\"bankEliteTxt\":\"{}\"", json_escape(&b_el_label)));
    j.push_str(&format!(",\"bankGetawayTxt\":\"{}\"", json_escape(&b_gt_label)));
    j.push_str(&format!(",\"bankPreps\":{}", st.heist.bank_preps_done()));
    j.push_str(&format!(",\"bankOdds\":{}", b_odds));
    j.push_str(&format!(",\"prisonAvail\":{}", st.heist.prison_break_available));
    j.push_str(&format!(",\"urgentNote\":{}", crate::papergram::urgent_note(st)));
    j.push_str(&format!(",\"penCount\":{}", crate::papergram::pen_count(st)));
    j.push_str(&format!(",\"prisonBusy\":{}", crate::papergram::prison_busy(st)));
    j.push_str(&format!(",\"prisonDone\":{}", st.heist.prison_break_done));
    j.push_str(&format!(",\"prisonCaptive\":\"{}\"", json_escape(&st.heist.prison_break_captive_name)));
    j.push_str(&format!(",\"prisonHeliRig\":{}", st.heist.prison_break_heli_rig));
    j.push_str(&format!(",\"prisonGuardIntel\":{}", st.heist.prison_break_guard_intel));
    j.push_str(&format!(",\"prisonHeliTxt\":\"{}\"", json_escape(&p_hl_label)));
    j.push_str(&format!(",\"prisonGuardTxt\":\"{}\"", json_escape(&p_gd_label)));
    j.push_str(&format!(",\"prisonOdds\":{}", p_odds));
    j.push_str(&format!(",\"prisonLiveActive\":{}", st.prison_break_scene.is_some()));
    j.push_str(&format!(
        ",\"prisonStage\":\"{}\"",
        json_escape(st.prison_break_scene.as_ref().map_or("", |s| s.stage.label()))
    ));
    j.push_str(&format!(
        ",\"prisonCanSkip\":{}",
        st.prison_break_scene.as_ref().is_some_and(|s| s.stage == heist::PrisonBreakStage::FlightToPrison)
    ));
    j.push_str(",\"activeOp\":");
    if let Some(ref act) = st.heist.active_op {
        j.push_str(&format!(
            "{{\"label\":\"{}\",\"crew\":{},\"eta\":\"{}\"}}",
            json_escape(act.op.label()),
            act.soldier_ids.len(),
            json_escape(&remaining_label(act.complete_at_min, now_min)),
        ));
    } else {
        j.push_str("null");
    }
    j.push('}');

    // v0.5.3 / v1.0.0-beta.27: active chauffeured ride indicator for the 3D phone 1-tap
    // "Skip Trip -> Arrive Immediately" & "Pull Over & Stop" banner (covers Empire chauffeur,
    // Manager SUV, Prison Break SUV, AND Skyfall Part 2 SUV!).
    let op_suv_label: Option<&'static str> = if st.prison_break_scene.as_ref().is_some_and(|sc| {
        (sc.stage == crate::heist::PrisonBreakStage::SuvDropoff && sc.suv_boss_boarded)
            || sc.suv_pickup_boarded
    }) {
        Some("Prison Break SUV")
    } else if st
        .skyfall_kidnap
        .as_ref()
        .is_some_and(|sc| sc.pickup_boarded && !sc.pickup_arrived_wild_hog)
    {
        Some("Skyfall Pickup SUV")
    } else {
        None
    };
    j.push_str(",\"riding\":");
    if let Some(lbl) = op_suv_label.or_else(|| st.ride_stop_offer.map(|(l, _)| l)) {
        j.push_str(&format!("{{\"label\":\"{}\"}}", json_escape(lbl)));
    } else {
        j.push_str("null");
    }

    // v0.6.0 / v0.8.0: All 6 High-Profile Specialists (100% spoiler-free visibility) & SYNDICATE OS Inbox.
    let sp = &st.specialists;
    let vis = specialists::visible_specialists_all(st);
    j.push_str(&format!(",\"unreadMsgs\":{}", specialists::unread_count(st)));
    j.push_str(&format!(",\"autoOpenInbox\":{}", st.auto_open_inbox));
    let clear_cost = specialists::next_clear_wanted_cost(st, st.last_wanted_level.max(1));
    let bribe_due = specialists::kovacs_bribe_due_label(st);
    let cop_passive_on = !sp.dirty_cop_passive_disabled;
    let cop_passive_used = specialists::misinfo_uses_today(st);
    let sen_due = specialists::senator_payroll_due_label(st);
    j.push_str(&format!(
        ",\"specialists\":{{\"hackerUnlocked\":{},\"hackerHired\":{},\"sovietUnlocked\":{},\"sovietHired\":{},\"copUnlocked\":{},\"copHired\":{},\"copFlipped\":{},\"copIncident\":{},\"copClearCost\":\"{}\",\"copBribeDue\":\"{}\",\"copWarn\":{},\"copPassiveOn\":{},\"copPassiveUsed\":{},\"prisonBonus\":{},\"accountantUnlocked\":{},\"accountantHired\":{},\"lawyerUnlocked\":{},\"lawyerHired\":{},\"polUnlocked\":{},\"polHired\":{},\"polFlipped\":{},\"polDue\":\"{}\",\"polWarn\":{}}}",
        vis.hacker,
        sp.hacker_hired,
        vis.soviet,
        sp.soviet_hired,
        vis.dirty_cop,
        sp.dirty_cop_hired,
        sp.dirty_cop_flipped,
        st.dirty_cop_encounter.is_some(),
        json_escape(&fmt_money(clear_cost as u64)),
        json_escape(&bribe_due),
        sp.dirty_cop_warn_stage,
        cop_passive_on,
        cop_passive_used,
        sp.prison_break_bonus_pct,
        vis.accountant,
        sp.accountant_hired,
        vis.lawyer,
        sp.lawyer_hired,
        vis.politician,
        sp.politician_hired,
        sp.politician_flipped,
        json_escape(&sen_due),
        sp.politician_warn_stage,
    ));
    // v1.0.0-beta.35: Papergram threads (summaries) + the open thread's messages.
    crate::papergram::push_json(&mut j, st);

    // v0.6.0 / v0.7.0: Nearest 12 curated Leonida Gang Bases for one-tap Mark on Map in Ops tab.
    // Quantize player position to a 500 m grid and distance to 0.5 km steps so driving in a car
    // does NOT churn the state JSON every 500 ms (eliminating 3D phone vertical scroll jitter!).
    let q_pos = st.last_player_pos.map(|(px, py)| {
        let q = |v: f32| -> f32 {
            let step = 500.0_f32;
            let k = (v / step) as i32;
            k as f32 * step
        };
        (q(px), q(py))
    });
    j.push_str(",\"gangBases\":[");
    for (i, (orig_idx, base, dist_m)) in context::sorted_gang_bases(q_pos).into_iter().take(12).enumerate() {
        if i > 0 {
            j.push(',');
        }
        let km_half = ((dist_m + 250) / 500) as f32 * 0.5;
        j.push_str(&format!(
            "{{\"idx\":{},\"name\":\"{}\",\"faction\":\"{}\",\"km\":\"{:.1}\",\"x\":{:.0},\"y\":{:.0}}}",
            orig_idx,
            json_escape(base.name),
            json_escape(base.faction),
            km_half,
            base.xy.0,
            base.xy.1,
        ));
    }
    j.push(']');
    // v1.0.0-beta.38 Snitch: saved pins and the player's (500 m grid) position for the map.
    j.push_str(",\"pins\":[");
    for (i, p) in st.saved_pins.iter().enumerate() {
        if i > 0 {
            j.push(',');
        }
        j.push_str(&format!("{{\"i\":{i},\"label\":\"{}\",\"x\":{:.0},\"y\":{:.0}}}", json_escape(&p.label), p.x, p.y));
    }
    j.push(']');
    match q_pos {
        Some((x, y)) => j.push_str(&format!(",\"me\":[{x:.0},{y:.0}]")),
        None => j.push_str(",\"me\":null"),
    }
    if let Some((lx, ly)) = st.road_map.live_pos {
        if lx.is_finite() && ly.is_finite() {
            j.push_str(&format!(",\"liveMe\":[{lx:.1},{ly:.1}]"));
        }
    }
    j.push_str(&format!(",\"snDiag\":{{\"z\":{:.1},\"ticks\":{},\"pSegs\":{},\"nSegs\":{},\"total\":{},\"status\":\"{}\"}}", st.road_map.live_z, st.road_map.sample_ticks, st.road_map.player_segs, st.road_map.npc_segs, st.road_map.segments.len(), json_escape(&st.road_map.last_save_status)));
    if let Some(hdg) = st.road_map.live_heading {
        if hdg.is_finite() {
            j.push_str(&format!(",\"liveHeading\":{hdg:.1}"));
        }
    }
    // Budget `"roads"` strictly under `MAX_MESSAGE` so a large `snitch_roads.csv` can NEVER
    // overflow the VIper phone bridge and drop `push_state` JSON!
    {
        const MAX_JSON_ROADS: usize = 240;
        let max_bytes = viper_rt::surface::proto::MAX_MESSAGE.saturating_sub(16_384);
        // Rolling no_std cursor feeds unseen 240-segment chunks every push so JS fills all discovered roads.
        static ROADS_CURSOR: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
        let total_segs = st.road_map.segments.len();
        let mut order: Vec<(f32, [i32; 4])> = Vec::with_capacity(MAX_JSON_ROADS.min(total_segs));
        if total_segs > 0 {
            let start = ROADS_CURSOR.fetch_add(MAX_JSON_ROADS, core::sync::atomic::Ordering::Relaxed) % total_segs;
            let take_n = MAX_JSON_ROADS.min(total_segs);
            for offset in 0..take_n {
                let idx = (start + offset) % total_segs;
                order.push((0.0, st.road_map.segments[idx]));
            }
        }
        j.push_str(",\"snitchVisited\":[");
        for (vi, idx) in st.snitch_visited.iter().enumerate() {
            if vi > 0 { j.push(','); }
            j.push_str(&format!("{idx}"));
        }
        j.push(']');
        j.push_str(&format!(",\"roadsTotal\":{}", st.road_map.segments.len()));
        j.push_str(",\"roads\":[");
        let mut emitted = 0usize;
        for (_, [x0, y0, x1, y1]) in order {
            if emitted >= MAX_JSON_ROADS {
                break;
            }
            let item = if emitted > 0 {
                format!(",[{x0},{y0},{x1},{y1}]")
            } else {
                format!("[{x0},{y0},{x1},{y1}]")
            };
            if j.len() + item.len() + 64 >= max_bytes {
                break;
            }
            j.push_str(&item);
            emitted += 1;
        }
        j.push(']');
    }

    // v0.6.6 / v0.7.0: Empire Properties, Safehouses, Vice Tower HQ & Front Businesses (compact JSON).
    {
        let pr = &st.properties;
        j.push_str(",\"props\":{");
        j.push_str(&format!("\"owned\":{}", pr.owned_count()));
        j.push_str(&format!(",\"fronts\":{}", pr.owned_front_count()));
        j.push_str(&format!(",\"tower\":{}", pr.owns_tower_hq()));
        j.push_str(&format!(",\"guards\":{}", pr.house_guards));
        j.push_str(&format!(",\"pins\":{}", pr.catalog_overrides.len()));
        j.push_str(&format!(",\"gym\":{}", pr.gym_training_speed_cut_pct()));
        j.push_str(&format!(",\"pawn\":{}", pr.pawn_discount_pct()));
        j.push_str(&format!(
            ",\"launder\":\"{}\"",
            json_escape(&fmt_money(pr.effective_launder_batch(st.specialists.accountant_hired)))
        ));
        j.push_str(&format!(",\"rev\":\"{}\"", json_escape(&fmt_money(pr.total_passive_revenue_12h()))));
        j.push_str(&format!(",\"totL\":\"{}\"", json_escape(&fmt_money(pr.total_laundered))));
        j.push_str(&format!(",\"totR\":\"{}\"", json_escape(&fmt_money(pr.total_front_revenue))));
        j.push_str(&format!(
            ",\"ward\":[{},{},{}]",
            pr.wardrobe[0].items.len(),
            pr.wardrobe[1].items.len(),
            pr.wardrobe[2].items.len()
        ));
        // Nearest owned property within 34m XY of player's last known position for instant On-Site card!
        let near_prop = st.last_player_pos.and_then(|(px, py)| {
            let mut best: Option<(properties::PropertyRef, f32)> = None;
            for (i, _p) in properties::CATALOG_PROPERTIES.iter().enumerate() {
                if !pr.is_catalog_owned(i) {
                    continue;
                }
                let Some((pos, _, lobby, _)) = pr.effective_catalog_loc(i) else {
                    continue;
                };
                let d1 = crate::sqrt_f32((px - pos[0]) * (px - pos[0]) + (py - pos[1]) * (py - pos[1]));
                let d = lobby.map_or(d1, |lob| {
                    d1.min(crate::sqrt_f32(
                        (px - lob[0]) * (px - lob[0]) + (py - lob[1]) * (py - lob[1]),
                    ))
                });
                if d <= 34.0 && best.map_or(true, |b| d < b.1) {
                    best = Some((properties::PropertyRef::Catalog(i), d));
                }
            }
            for (i, c) in pr.custom.iter().enumerate() {
                let d = crate::sqrt_f32((px - c.pos[0]) * (px - c.pos[0]) + (py - c.pos[1]) * (py - c.pos[1]));
                if d <= 34.0 && best.map_or(true, |b| d < b.1) {
                    best = Some((properties::PropertyRef::Custom(i), d));
                }
            }
            best.and_then(|(pref, _)| pr.resolve(pref).map(|r| (pref, r)))
        });
        j.push_str(",\"near\":");
        if let Some((pref, (name, kind, ..))) = near_prop {
            j.push_str(&format!(
                "{{\"idx\":{},\"name\":\"{}\",\"tag\":\"{}\",\"cta\":\"{}\",\"safe\":{},\"tower\":{}}}",
                pref.to_wire_idx(),
                json_escape(&name),
                json_escape(kind.short_tag()),
                json_escape(kind.on_site_cta()),
                kind.is_safehouse_like(),
                kind == properties::PropertyKind::TowerHq
            ));
        } else {
            j.push_str("null");
        }
        j.push_str(",\"cat\":[");
        for (i, p) in properties::CATALOG_PROPERTIES.iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            j.push_str(&format!(
                "{{\"i\":{},\"n\":\"{}\",\"t\":\"{}\",\"p\":\"{}\",\"o\":{},\"pin\":{},\"k\":{},\"d\":\"{}\"}}",
                i,
                json_escape(p.name),
                json_escape(p.kind.short_tag()),
                json_escape(&fmt_money(p.price as u64)),
                pr.is_catalog_owned(i),
                pr.is_catalog_pinned(i),
                p.kind.to_u8(),
                // v1.0.0-beta.46: Zillion shows the district without the "(Verified Enterable)" notes.
                json_escape(p.district.split(" (").next().unwrap_or(p.district)),
            ));
        }
        j.push_str("],\"cust\":[");
        for (i, c) in pr.custom.iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            j.push_str(&format!(
                "{{\"i\":{},\"n\":\"{}\",\"t\":\"{}\",\"k\":{}}}",
                100 + i,
                json_escape(&c.name),
                json_escape(c.kind.short_tag()),
                c.kind.to_u8()
            ));
        }
        j.push_str("]}");
    }

    // v0.6.9 / v0.8.0 / v0.8.1: Crew Diversion / Police Distraction status (1/day, 1-5 stars, Aircraft/Car/Boat + Standing Jet Crew + Twin Semi-Truck Blockade!).
    {
        let div_active = st.diversion.is_some();
        let div_mode = st.diversion.as_ref().map_or("", |d| d.mode.label());
        let div_status = diversion::status_label(st, st.last_wanted_level, 0);
        let jet_pilots = skyfall::count_jet_pilots(&st.soldiers);
        let owns_semi = empire::owns_semi_truck(st);
        j.push_str(&format!(
            ",\"diversion\":{{\"active\":{},\"mode\":\"{}\",\"status\":\"{}\",\"wanted\":{},\"avail\":{},\"jetPilots\":{},\"ownsSemi\":{}}}",
            div_active,
            json_escape(div_mode),
            json_escape(&div_status),
            st.last_wanted_level,
            st.available_soldier_count(),
            jet_pilots,
            owns_semi,
        ));
    }

    // v0.8.0: Operation Skyfall (Two-Part Finale: Mile Zero Airbase Strike + Senator Armstrong Midair Kidnapping).
    {
        let sf = &st.skyfall;
        let pr = skyfall::evaluate_skyfall_prereqs(st);
        let pilots = skyfall::count_jet_pilots(&st.soldiers);
        let odds = skyfall::jet_crew_strike_odds(pilots, sf.jet_crew_sorties, st.specialists.soviet_hired);
        let train_txt = if sf.jet_training_end_min > 0 {
            format!("Training ({})", remaining_label(sf.jet_training_end_min, now_min))
        } else {
            let cost = if pilots == 0 { skyfall::COST_JET_CREW_INIT } else { skyfall::COST_JET_CREW_EXTRA };
            format!("{pilots} pilots | {}", fmt_money(cost as u64))
        };
        let p1_stage = st.skyfall_airbase.as_ref().map(|s| format!("{} ({}/{})", s.stage.label(), s.destroyed_count, s.target_count)).unwrap_or_default();
        let p2_stage = st.skyfall_kidnap.as_ref().map(|s| s.stage.label()).unwrap_or("");
        let p2_armed = st.skyfall_kidnap.as_ref().is_some_and(|s| s.bomb_armed_ms > 0 && !s.jet_detonated);
        let p2_cabin = st.skyfall_kidnap.as_ref().is_some_and(|s| !s.outside_cam_enabled);
        let prep_lbl = |done: bool, step: u8, cost: u32| -> String {
            if done {
                String::from("DONE")
            } else if sf.active_prep_step == step && sf.active_prep_end_min > 0 {
                remaining_label(sf.active_prep_end_min, now_min)
            } else {
                fmt_money(cost as u64)
            }
        };
        j.push_str(&format!(
            ",\"skyfall\":{{\"ready\":{},\"met\":{},\"missing\":\"{}\",\"accepted\":{},\"route\":\"{}\",\"targets\":\"{}\",\"pilots\":{},\"crewOdds\":{},\"trainTxt\":\"{}\",\"p1Done\":{},\"p1Active\":{},\"p1Stage\":\"{}\",\"p2Done\":{},\"p2Active\":{},\"p2Stage\":\"{}\",\"p2Armed\":{},\"p2Cabin\":{},\"p2Preps\":{},\"prep1\":\"{}\",\"prep2\":\"{}\",\"prep3\":\"{}\",\"pinVcia\":{},\"pinDrop\":{},\"dbg\":{},\"scanned\":{},\"destroyedSpots\":{},\"recActive\":{},\"recKf\":{},\"recMaxKf\":{},\"recPts\":{},\"recNext\":\"{}\",\"recProf\":\"{}\",\"recProfIdx\":{}}}",
            pr.all_met(),
            pr.met_count(),
            json_escape(&pr.missing_summary()),
            sf.briefed,
            json_escape(sf.part1_route.label()),
            json_escape(sf.target_count_label()),
            pilots,
            odds,
            json_escape(&train_txt),
            sf.part1_done,
            st.skyfall_airbase.is_some() || sf.jet_sortie_end_min > 0 || st.skyfall_soldier_sortie.is_some(),
            json_escape(&p1_stage),
            sf.part2_done,
            st.skyfall_kidnap.is_some(),
            json_escape(p2_stage),
            p2_armed,
            p2_cabin,
            sf.part2_preps_done(),
            json_escape(&prep_lbl(sf.prep_clearance, 1, skyfall::COST_PART2_VCIA_CLEARANCE)),
            json_escape(&prep_lbl(sf.prep_explosives, 2, skyfall::COST_PART2_EXPLOSIVES)),
            json_escape(&prep_lbl(sf.prep_schedule, 3, skyfall::COST_PART2_SCHEDULE)),
            sf.vcia_spot.is_some(),
            sf.drop_zone.is_some(),
            sf.force_unlocked,
            sf.scanned_base_lazers.len(),
            sf.destroyed_jet_spots.len(),
            st.flight_recorder.active,
            st.flight_recorder.recording.keyframes.len(),
            st.flight_recorder.profile.phase_count(),
            st.flight_recorder.recording.samples.len(),
            json_escape(st.flight_recorder.next_phase_label()),
            json_escape(st.flight_recorder.profile.label()),
            st.flight_recorder.profile.id(),
        ));
        j.push_str(&format!(
            ",\"divSandbox\":{{\"active\":{},\"kind\":\"{}\",\"rec\":{},\"pts\":{},\"profiles\":{}}}",
            st.diversion_sandbox.is_some(),
            json_escape(st.diversion_sandbox.as_ref().map_or("Idle", |s| s.kind.label())),
            st.diversion_sandbox.as_ref().is_some_and(|s| s.recording),
            st.diversion_sandbox.as_ref().map_or(0, |s| s.samples.len()),
            st.diversion_ai.count(),
        ));
    }

    // v0.9.0: Operation Debt Ceiling (High-Altitude Lazer Orbital Strike + Aftermath).
    {
        let dc = &st.debt_ceiling;
        let pr = crate::debt_ceiling::evaluate_prereqs(st);
        let stage = st.debt_ceiling_scene.as_ref().map_or("", |s| s.stage.label());
        let prep_lbl = |state: u8, cost: u32| -> String {
            match state {
                2 => String::from("DONE"),
                1 => String::from("ACTIVE"),
                _ => fmt_money(cost as u64),
            }
        };
        j.push_str(&format!(
            ",\"debtCeiling\":{{\"ready\":{},\"met\":{},\"missing\":\"{}\",\"briefed\":{},\"p1\":\"{}\",\"p2\":\"{}\",\"p3\":\"{}\",\"prepsDone\":{},\"lazerUpgraded\":{},\"live\":{},\"stage\":\"{}\",\"done\":{},\"armstrongNervous\":{},\"armstrongReassured\":{},\"ambushes\":{},\"futureHook\":{}}}",
            pr.all_met(),
            pr.met_count(),
            json_escape(&pr.missing_summary()),
            dc.briefed,
            json_escape(&prep_lbl(dc.prep_lazer_upgrade, crate::debt_ceiling::COST_PREP_LAZER_UPGRADE)),
            json_escape(&prep_lbl(dc.prep_shell_loans, crate::debt_ceiling::COST_PREP_SHELL_LOANS)),
            json_escape(&prep_lbl(dc.prep_orbital_telemetry, crate::debt_ceiling::COST_PREP_TELEMETRY)),
            dc.preps_done(),
            dc.lazer_upgraded,
            st.debt_ceiling_scene.is_some(),
            json_escape(stage),
            dc.completed,
            dc.armstrong_nervous,
            dc.armstrong_reassured,
            dc.ambushes_survived,
            dc.billionaire_op_hook_ready,
        ));
    }

    // v0.9.0: Text-Only Leonida News Wire reacting to major heists & Operation Debt Ceiling.
    {
        // v1.0.0-beta.39: saved stories first (with "Xh ago"), then the standing headlines.
        let headlines = crate::debt_ceiling::build_news_headlines(st);
        j.push_str(",\"news\":[");
        let mut first = true;
        for n in st.news.iter().take(12) {
            if !first {
                j.push(',');
            }
            first = false;
            j.push_str(&format!(
                "{{\"tag\":\"{}\",\"headline\":\"{}\",\"body\":\"{}\",\"ago\":\"{}\"}}",
                json_escape(&n.tag),
                json_escape(&n.headline),
                json_escape(&n.body),
                crate::news::ago(now_min, n.min),
            ));
        }
        for item in headlines.iter() {
            if !first {
                j.push(',');
            }
            first = false;
            j.push_str(&format!(
                "{{\"tag\":\"{}\",\"headline\":\"{}\",\"body\":\"{}\",\"ago\":\"\"}}",
                json_escape(item.tag),
                json_escape(&item.headline),
                json_escape(&item.body),
            ));
        }
        j.push(']');
    }

    // Encrypted Ops Log (capped)
    j.push_str(",\"chat\":[");
    for (i, line) in st.ops_log.iter().take(MAX_PHONE_CHAT).enumerate() {
        if i > 0 {
            j.push(',');
        }
        j.push('"');
        j.push_str(&json_escape(line));
        j.push('"');
    }
    j.push(']');
    crate::playtest_missions::append_playtest_json(&mut j, st, st.playtest.last_now_ms);
    j.push('}');
    j
}

pub(crate) struct SyndicatePhone {
    state: Rc<RefCell<ModState>>,
    last_push_ms: u64,
    /// v0.5.2: avoids re-sending identical JSON every 500 ms so DOM/scroll never churns while idle.
    last_sent_json: String,
    /// Ensures the persisted `phone_ui_default = false` preference hands off to Stock GTA Phone on
    /// first open without blocking the player from switching back to SYNDICATE OS with `Y / Tab`!
    synced_default_pref: bool,
    /// The SYNDICATE OS boot screen shows on the first open in a game session.
    boot_shown: bool,
}

impl SyndicatePhone {
    pub(crate) fn new(state: Rc<RefCell<ModState>>) -> Self {
        Self {
            state,
            last_push_ms: 0,
            last_sent_json: String::new(),
            synced_default_pref: false,
            boot_shown: false,
        }
    }

    fn push_state(&mut self, g: &Game<'_>, phone: &mut PhoneSession, force: bool) {
        self.last_push_ms = g.now_ms();
        {
            let mut st = self.state.borrow_mut();
            st.last_waypoint = g.waypoint();
            st.resolved_style = prompt_style(g);
            st.live_profile = crate::natives::read_story_temperament(g).map(|(sc, _b, lbl)| (sc as i32, lbl));
            st.playtest.last_now_ms = self.last_push_ms;
            crate::playtest_missions::load_progress_if_needed(g, &mut st);
            crate::snitch::sample_roads(g, &mut st, self.last_push_ms);
        }
        let json = build_phone_state_json(&self.state.borrow());
        // v1.0.0-beta.13: Consume one-shot `auto_open_inbox` immediately on push so background
        // unlocks (like Operation Skyfall!) NEVER keep yanking the user back to the Crew tab!
        if self.state.borrow().auto_open_inbox {
            self.state.borrow_mut().auto_open_inbox = false;
        }
        if !force && json == self.last_sent_json {
            return;
        }
        phone.send_json(&json);
        self.last_sent_json = json;
    }
}

impl PhoneApp for SyndicatePhone {
    fn info(&self) -> PhoneAppInfo {
        PhoneAppInfo::new("crime_syndicate", format!("Crime Syndicate v{MOD_VERSION}"))
    }

    fn source(&self) -> PhoneSource {
        PhoneSource::InlineHtml(PHONE_UI_HTML)
    }

    fn on_open(&mut self, g: &Game<'_>, phone: &mut PhoneSession) -> Result<()> {
        if !self.synced_default_pref {
            self.synced_default_pref = true;
            if !self.state.borrow().phone_ui_default {
                phone.set_active(false);
                viper::log!("crime-syndicate: 3D phone default set to Stock GTA Phone (Y/Tab opens SYNDICATE OS)");
                return Ok(());
            }
        }
        viper::log!("crime-syndicate: SYNDICATE OS 3D phone opened");
        viper::log!("[CS-DIAG] build=diag1");
        {
            let mut st = self.state.borrow_mut();
            st.talk.phone_open = true;
            crate::snitch::sample_roads(g, &mut st, g.now_ms());
        }
        // The page goes back to Home (depth 0, matching the framework's back-capture reset on close)
        // and shows the boot screen on the first open of the session.
        if self.boot_shown {
            phone.send_json(r#"{"type":"opened"}"#);
        } else {
            self.boot_shown = true;
            phone.send_json(r#"{"type":"opened","boot":true}"#);
        }
        self.push_state(g, phone, true);
        // Consume one-shot urgent inbox auto-open flag after delivering the opening state.
        self.state.borrow_mut().auto_open_inbox = false;
        Ok(())
    }

    fn on_message(&mut self, g: &Game<'_>, phone: &mut PhoneSession, msg: &str) -> Result<()> {
        if msg.contains("\"action\":\"diag_log\"") {
            if let Some(txt) = json_get_str(msg, "msg") {
                viper::log!("[CS-DIAG] ui {}", txt);
            }
            return Ok(());
        }
        let Some(action) = PhoneAction::parse(msg) else {
            return Ok(());
        };
        let res = match action {
            PhoneAction::Hello => Ok(()),
            PhoneAction::Scan => action_scan_nearby(g, &self.state, false),
            PhoneAction::CollectSafe => action_collect_safe(g, &self.state),
            PhoneAction::CallBackup => call_backup(g, &self.state, None),
            PhoneAction::DismissBackup => {
                let n = dismiss_street_backup(g, &self.state, None, false);
                if n > 0 {
                    g.notify(&format!("Sent {n} soldier(s) home."))
                } else {
                    Ok(())
                }
            }
            PhoneAction::StandDownCrew => action_stand_down_crew(g, &self.state),
            PhoneAction::FavourYes => favours::answer_yes(g, &self.state),
            PhoneAction::FavourNo => favours::answer_no(g, &self.state),
            PhoneAction::BuyUpgrade(idx) => {
                if let Some(&k) = UpgradeKind::ALL.get(idx) {
                    empire::action_buy_upgrade(g, &self.state, k)
                } else {
                    Ok(())
                }
            }
            PhoneAction::Recruit(idx) => recruit_prospect_at(g, &self.state, idx),
            PhoneAction::SoldierCall(id) => call_backup(g, &self.state, Some(id)),
            PhoneAction::SoldierHome(id) => {
                if dismiss_street_backup(g, &self.state, Some(id), false) == 0 {
                    g.notify("They are not with you.")
                } else {
                    Ok(())
                }
            }
            PhoneAction::SoldierBail(id) => action_pay_bail(g, &self.state, id),
            PhoneAction::SoldierCut(id) => action_remove_soldier(g, &self.state, id),
            PhoneAction::CycleManager(idx) => {
                let mut st = self.state.borrow_mut();
                if idx < st.managers.len() {
                    let job_slots = max_managers_for_rep(st.rep);
                    let allow_launder = !st.specialists.accountant_unlocked && !st.specialists.accountant_hired;
                    let order = next_manager_order_with(
                        &st.managers,
                        idx,
                        job_slots,
                        max_recruiters_for_rep(st.rep),
                        allow_launder,
                    );
                    let now_min = st.clock.minutes;
                    st.managers[idx].order = order;
                    if order == ManagerOrder::Recruiting {
                        st.managers[idx].ready_at_min = now_min + RECRUIT_INTERVAL_MIN;
                    } else if order == ManagerOrder::Laundering {
                        st.managers[idx].ready_at_min = now_min + specialists::ACCOUNTANT_LAUNDER_INTERVAL_MIN;
                    }
                    reconcile_manager_squads(&mut st.managers, now_min);
                    let note = format!(
                        "{} -> {} [{}]",
                        st.managers[idx].codename,
                        st.managers[idx].order.label(),
                        squad_label(st.managers[idx].squad)
                    );
                    st.push_log(format!("[MGR] {note}"));
                    save_store(g, &st);
                }
                Ok(())
            }
            PhoneAction::CycleManagerSquad(idx) => {
                let mut st = self.state.borrow_mut();
                if idx < st.managers.len() {
                    let now_min = st.clock.minutes;
                    let locked = st.managers.len() >= MAX_SQUADS + 1;
                    let sq = cycle_manager_squad(&mut st.managers, idx);
                    reconcile_manager_squads(&mut st.managers, now_min);
                    let name = st.managers[idx].codename.clone();
                    let sq_lbl = match st.managers[idx].order {
                        ManagerOrder::Recruiting => "Recruiting",
                        ManagerOrder::Laundering => "Laundering",
                        _ => squad_label(sq),
                    };
                    st.push_log(format!("[MGR] {name} squad -> {sq_lbl}"));
                    save_store(g, &st);
                    drop(st);
                    if locked {
                        cs_notify(g, "At 7 managers, squads Alpha-Foxtrot + Recruiter #7 are auto-assigned.")
                    } else {
                        cs_notify(g, &format!("{name} assigned to {sq_lbl}."))
                    }
                } else {
                    Ok(())
                }
            }
            PhoneAction::ToggleManagerStandingOrder(idx) => {
                let mut st = self.state.borrow_mut();
                if idx < st.managers.len() {
                    st.managers[idx].standing_order = st.managers[idx].standing_order.toggle();
                    let name = st.managers[idx].codename.clone();
                    let lbl = st.managers[idx].standing_order.label();
                    st.push_log(format!("[MGR] {name} standing order -> {lbl}"));
                    save_store(g, &st);
                    drop(st);
                    cs_notify(g, &format!("{name} standing order: {lbl}"))
                } else {
                    Ok(())
                }
            }
            PhoneAction::ToggleFund => favours::action_toggle_fund(g, &self.state),
            PhoneAction::ThrowParty => favours::action_party(g, &self.state),
            PhoneAction::CycleMission => {
                let mut st = self.state.borrow_mut();
                let intl = st.specialists.politician_perks_active();
                st.selected_mission = st.selected_mission.cycle_with_international(intl);
                Ok(())
            }
            PhoneAction::SetMission(idx) => {
                let mut st = self.state.borrow_mut();
                let intl = st.specialists.politician_perks_active();
                if idx < 4 || (idx == 4 && intl) {
                    st.selected_mission = MissionKind::from_u8(idx as u8);
                }
                Ok(())
            }
            PhoneAction::SetSquadSize(n) => {
                self.state.borrow_mut().selected_squad_size = n.clamp(1, MAX_SQUAD_DISPATCH);
                Ok(())
            }
            PhoneAction::CycleTarget => {
                let mut st = self.state.borrow_mut();
                st.selected_target = st.selected_target.cycle();
                Ok(())
            }
            PhoneAction::CycleSquadSize => {
                let mut st = self.state.borrow_mut();
                st.selected_squad_size = if st.selected_squad_size >= MAX_SQUAD_DISPATCH {
                    1
                } else {
                    st.selected_squad_size + 1
                };
                Ok(())
            }
            PhoneAction::ToggleLead => {
                let mut st = self.state.borrow_mut();
                st.selected_lead = !st.selected_lead;
                Ok(())
            }
            PhoneAction::DispatchNow => action_dispatch_selected_mission(g, &self.state),
            PhoneAction::CycleFence(idx) => {
                if let Some(&lk) = LootKind::ALL.get(idx) {
                    let mut st = self.state.borrow_mut();
                    st.fences.cycle(lk);
                    save_store(g, &st);
                }
                Ok(())
            }
            PhoneAction::MeetManagers(idx) => {
                let op = if idx == 1 {
                    heist::HighRiskOp::MilitaryJet
                } else if idx == 2 {
                    heist::HighRiskOp::Bank
                } else if idx == 3 {
                    heist::HighRiskOp::Skyfall
                } else if idx == 4 {
                    heist::HighRiskOp::DebtCeiling
                } else {
                    let st = self.state.borrow();
                    if st.heist.yacht_owned
                        && !st.heist.bank_heist_done
                        && heist::is_bank_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked)
                    {
                        heist::HighRiskOp::Bank
                    } else if st.heist.yacht_owned
                        && !st.heist.jet_owned
                        && heist::is_jet_unlocked(st.soldiers.len(), st.successful_ops, st.heist.force_unlocked)
                    {
                        heist::HighRiskOp::MilitaryJet
                    } else if skyfall::evaluate_skyfall_prereqs(&st).all_met() && !st.skyfall.part2_done {
                        heist::HighRiskOp::Skyfall
                    } else {
                        heist::HighRiskOp::Yacht
                    }
                };
                heist::start_manager_meeting(g, &self.state, op)
            }
            PhoneAction::BriefReply(idx) => heist::choose_briefing_option(g, &self.state, idx).map(|_| ()),
            PhoneAction::YachtApproach(idx) => {
                let want = match idx {
                    1 => heist::YachtApproach::Speedboat,
                    2 => heist::YachtApproach::SeaHeli,
                    _ => heist::YachtApproach::None,
                };
                heist::buy_yacht_approach(g, &self.state, want)
            }
            PhoneAction::YachtElite => heist::train_elite_squad(g, &self.state, heist::HighRiskOp::Yacht),
            PhoneAction::YachtBribe => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::Yacht, 3),
            PhoneAction::YachtLaunch => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::Yacht),
            PhoneAction::YachtTravel => heist::travel_to_yacht(g, &self.state),
            PhoneAction::YachtRide => heist::route_to_yacht(g, &self.state),
            PhoneAction::YachtSpawnToggle => {
                let mut st = self.state.borrow_mut();
                st.heist.yacht_spawn_point = !st.heist.yacht_spawn_point;
                let on = st.heist.yacht_spawn_point;
                save_store(g, &st);
                drop(st);
                g.notify(if on {
                    "Spawn on Yacht: On. You will spawn on your Luxury Yacht deck on start & respawn."
                } else {
                    "Spawn on Yacht: Off."
                })
            }
            PhoneAction::YachtArmory => {
                let h = self.state.borrow().heist.clone();
                heist::arm_up_from_yacht_deck_custom(g, &h)
            }
            PhoneAction::YachtRelocate => heist::relocate_yacht_to_waypoint(g, &self.state),
            PhoneAction::YachtSkipTransit => {
                if !heist::skip_yacht_transit(g, &self.state)? {
                    cs_notify(g, "Your Calder CB69 is currently anchored (set a waypoint & Relocate first).")
                } else {
                    Ok(())
                }
            }
            PhoneAction::YachtRadioToggle => heist::toggle_yacht_radio(g, &self.state),
            PhoneAction::YachtRadioStation => heist::cycle_yacht_radio_station(g, &self.state),
            PhoneAction::YachtScubaToggle => heist::toggle_yacht_scuba(g, &self.state),
            PhoneAction::YachtArmoryBig1 => {
                let mut st = self.state.borrow_mut();
                st.heist.armory_big1 = st.heist.big_arm_1().next() as u8;
                if st.heist.armory_big1 == st.heist.armory_big2 {
                    st.heist.armory_big2 = (st.heist.armory_big1 + 1) % 4;
                }
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::YachtArmoryBig2 => {
                let mut st = self.state.borrow_mut();
                let mut next = (st.heist.armory_big2 + 1) % 4;
                if next == st.heist.armory_big1 {
                    next = (next + 1) % 4;
                }
                st.heist.armory_big2 = next;
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::YachtArmorySmall => {
                let mut st = self.state.borrow_mut();
                st.heist.armory_small = st.heist.small_arm().next() as u8;
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::MarkGangBase(idx) => {
                if let Some(base) = context::KNOWN_GANG_BASES.get(idx) {
                    let _ = g.set_waypoint(Vec3::new(base.xy.0, base.xy.1, 20.0));
                    let mut st = self.state.borrow_mut();
                    st.selected_mission = MissionKind::GangBaseRaid;
                    st.selected_target = MissionTarget::MapWaypoint;
                    st.last_waypoint = Some(base.xy);
                    drop(st);
                    cs_notify(g, &format!("Marked {} ({})! Ready to dispatch Gang Base Raid.", base.name, base.faction))
                } else {
                    Ok(())
                }
            }
            PhoneAction::MarkMsgsRead => {
                let mut st = self.state.borrow_mut();
                if specialists::mark_all_read(&mut st) {
                    save_store(g, &st);
                }
                Ok(())
            }
            PhoneAction::HireHacker => specialists::hire_hacker(g, &self.state),
            PhoneAction::HireSoviet => specialists::hire_soviet(g, &self.state),
            PhoneAction::TrackDirtyCop => specialists::track_dirty_cop(g, &self.state),
            PhoneAction::BribeDirtyCop => specialists::bribe_dirty_cop(g, &self.state),
            PhoneAction::PayKovacsBribe => specialists::action_pay_kovacs_bribe(g, &self.state),
            PhoneAction::ToggleKovacsPassive => specialists::action_toggle_dirty_cop_passive(g, &self.state),
            PhoneAction::PaySenatorPayroll => specialists::action_pay_or_threaten_senator(g, &self.state),
            PhoneAction::ClearWanted => specialists::call_clear_wanted(g, &self.state),
            PhoneAction::HireAccountant => specialists::hire_accountant(g, &self.state),
            PhoneAction::HireLawyer => specialists::hire_lawyer(g, &self.state),
            PhoneAction::LaunderDirtyCash => specialists::action_launder_dirty_cash(g, &self.state),
            PhoneAction::PinHere => crate::snitch::action_pin_here(g, &self.state),
            PhoneAction::PinAt(x, y) => crate::snitch::action_pin_at(g, &self.state, x as f32, y as f32),
            PhoneAction::WaypointAt(x, y) => crate::snitch::action_waypoint_at(g, &self.state, x as f32, y as f32),
            PhoneAction::PinDelete(idx) => crate::snitch::action_pin_delete(g, &self.state, idx),
            PhoneAction::PinWaypoint(idx) => crate::snitch::action_pin_waypoint(g, &self.state, idx),
            PhoneAction::LaunderAmount(n) => specialists::action_launder_up_to(g, &self.state, Some(n as u64)),
            PhoneAction::EmergencyLaunder => specialists::action_emergency_launder(g, &self.state),
            PhoneAction::AssignManagerLaunder => crate::action_assign_manager_launder(g, &self.state),
            PhoneAction::FallenFamily(idx) => specialists::action_decide_fallen_cut(g, &self.state, idx, true),
            PhoneAction::FallenKeep(idx) => specialists::action_decide_fallen_cut(g, &self.state, idx, false),
            PhoneAction::RehireAssoc(idx) => specialists::action_rehire_associate(g, &self.state, idx),
            PhoneAction::BankIntel => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::Bank, 1),
            PhoneAction::BankElite => heist::train_elite_squad(g, &self.state, heist::HighRiskOp::Bank),
            PhoneAction::BankGetaway => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::Bank, 3),
            PhoneAction::BankLaunch => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::Bank),
            PhoneAction::PrisonHeliRig => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::PrisonBreak, 1),
            PhoneAction::PrisonGuardIntel => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::PrisonBreak, 2),
            PhoneAction::PrisonLaunch => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::PrisonBreak),
            PhoneAction::PrisonLeadLive => heist::launch_live_prison_break(g, &self.state),
            PhoneAction::PrisonSkipFlight => heist::skip_prison_break_flight(g, &self.state).map(|_| ()),
            PhoneAction::JetInside => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::MilitaryJet, 1),
            PhoneAction::JetElite => heist::train_elite_squad(g, &self.state, heist::HighRiskOp::MilitaryJet),
            PhoneAction::JetJammer => heist::buy_prep_step(g, &self.state, heist::HighRiskOp::MilitaryJet, 3),
            PhoneAction::JetLaunch => heist::launch_high_risk_op(g, &self.state, heist::HighRiskOp::MilitaryJet),
            PhoneAction::JetCall => heist::call_military_jet(g, &self.state),
            PhoneAction::JetTravel => heist::travel_to_military_jet(g, &self.state),
            PhoneAction::GarageCall(idx) => empire::action_garage_row(g, &self.state, idx),
            PhoneAction::GarageRide => empire::action_ride(g, &self.state),
            PhoneAction::GarageSkip => empire::action_skip_trip(g, &self.state),
            PhoneAction::GarageWheel => empire::action_take_wheel(g, &self.state),
            PhoneAction::PullOver => empire::action_pull_over(g, &self.state),
            PhoneAction::GarageTune => {
                let mut st = self.state.borrow_mut();
                st.garage_tuned = !st.garage_tuned;
                let on = st.garage_tuned;
                save_store(g, &st);
                drop(st);
                g.notify(if on {
                    "Garage vehicles: Upgraded (tuned + run-flat tyres)."
                } else {
                    "Garage vehicles: Street (stock)."
                })
            }
            PhoneAction::CycleColour => {
                let mut st = self.state.borrow_mut();
                st.colour = ((st.colour as usize + 1) % GANG_COLOURS.len()) as u8;
                let col = st.colour;
                let name = GANG_COLOURS[col as usize].0;
                empire::repaint_all_gang_assets(g, &mut st);
                save_store(g, &st);
                drop(st);
                g.notify(&format!("Gang colour: {name} (Phone UI, vehicles & crew updated)."))
            }
            PhoneAction::PaintCar => empire::action_paint_current(g, &self.state),
            PhoneAction::SetColour(i) if i < GANG_COLOURS.len() => {
                let mut st = self.state.borrow_mut();
                st.colour = i as u8;
                empire::repaint_all_gang_assets(g, &mut st);
                save_store(g, &st);
                drop(st);
                g.notify(&format!("Gang colour: {} (Phone UI, vehicles & crew updated).", GANG_COLOURS[i].0))
            }
            PhoneAction::SetColour(_) => Ok(()),
            PhoneAction::SetPrompts(i) => {
                let mut st = self.state.borrow_mut();
                st.prompt_style = crate::prompts::PromptStyle::from_u8(i as u8);
                PROMPT_STYLE.store(st.prompt_style.to_u8(), core::sync::atomic::Ordering::Relaxed);
                st.resolved_style = prompt_style(g);
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::SetHintMode(i) => {
                let mut st = self.state.borrow_mut();
                st.hint_mode = HintMode::from_u8(i as u8);
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::SetNotify(i) => {
                let mut st = self.state.borrow_mut();
                st.notify = NotifyMode::from_u8(i as u8);
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::SetLethality(i) => {
                let mut st = self.state.borrow_mut();
                st.lethality = LethalityDirective::from_u8(i as u8);
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::SetTextSize(i) => {
                self.state.borrow_mut().phone_text_size = (i as u8).min(2);
                Ok(())
            }
            PhoneAction::CycleTextSize => {
                let mut st = self.state.borrow_mut();
                st.phone_text_size = (st.phone_text_size + 1) % 3;
                let lbl = match st.phone_text_size {
                    1 => "Large",
                    2 => "Extra Large",
                    _ => "Normal",
                };
                drop(st);
                g.notify(&format!("Phone text size: {lbl}."))
            }
            PhoneAction::ToggleHighContrast => {
                let mut st = self.state.borrow_mut();
                st.phone_high_contrast = !st.phone_high_contrast;
                let on = st.phone_high_contrast;
                drop(st);
                g.notify(if on {
                    "Phone high-contrast mode: ON."
                } else {
                    "Phone high-contrast mode: OFF."
                })
            }
            PhoneAction::ToggleHeliCam => {
                let mut st = self.state.borrow_mut();
                st.heli_outside_cam = !st.heli_outside_cam;
                let on = st.heli_outside_cam;
                update_heli_passenger_cam(g, &st);
                save_store(g, &st);
                drop(st);
                g.notify(if on {
                    "Heli passenger camera: Outside 3rd person."
                } else {
                    "Heli passenger camera: Game default."
                })
            }
            PhoneAction::TogglePhoneMode => {
                let mut st = self.state.borrow_mut();
                st.phone_ui_default = !st.phone_ui_default;
                let on = st.phone_ui_default;
                save_store(g, &st);
                drop(st);
                if !on {
                    phone.set_active(false);
                }
                g.notify(if on {
                    "Phone mode: Syndicate OS (press Y / Triangle / Tab anytime for Stock GTA Phone)."
                } else {
                    "Phone mode: Stock GTA Phone (press Y / Triangle / Tab anytime for Syndicate OS)."
                })
            }
            PhoneAction::ToggleStance => {
                let mut st = self.state.borrow_mut();
                st.hang_out = !st.hang_out;
                st.fighting_until_ms = 0;
                let ho = st.hang_out;
                drop(st);
                g.notify(if ho { "Backup stance: Hang Out." } else { "Backup stance: Reinforcements." })
            }
            PhoneAction::CycleLethality => {
                let mut st = self.state.borrow_mut();
                st.lethality = st.lethality.cycle();
                let lbl = st.lethality.label();
                save_store(g, &st);
                drop(st);
                g.notify(&format!("Lethality directive: {lbl}."))
            }
            PhoneAction::CycleNotify => {
                let mut st = self.state.borrow_mut();
                st.notify = st.notify.cycle();
                let lbl = st.notify.label();
                save_store(g, &st);
                drop(st);
                cs_notify(g, &format!("Notifications: {lbl}."))
            }
            PhoneAction::CycleHintMode => {
                let mut st = self.state.borrow_mut();
                st.hint_mode = st.hint_mode.cycle();
                let lbl = st.hint_mode.label();
                save_store(g, &st);
                drop(st);
                cs_notify(g, &format!("Hint notifications: {lbl}."))
            }
            PhoneAction::ToggleSpeech => {
                let mut st = self.state.borrow_mut();
                st.speech = !st.speech;
                let on = st.speech;
                if !on {
                    let _ = viper::speech::clear_mine(g);
                }
                save_store(g, &st);
                drop(st);
                g.notify(if on { "Crew speech bubbles: On." } else { "Crew speech bubbles: Off." })
            }
            PhoneAction::CyclePrompts => {
                let mut st = self.state.borrow_mut();
                st.prompt_style = st.prompt_style.cycle();
                let ps = st.prompt_style;
                PROMPT_STYLE.store(ps.to_u8(), core::sync::atomic::Ordering::Relaxed);
                st.resolved_style = prompt_style(g);
                save_store(g, &st);
                drop(st);
                g.notify(&format!("Button prompts: {}.", ps.label()))
            }
            PhoneAction::CyclePadChord => {
                let mut st = self.state.borrow_mut();
                st.pad_menu_chord = st.pad_menu_chord.cycle();
                let lbl = st.resolved_style.pad_chord(st.pad_menu_chord);
                save_store(g, &st);
                drop(st);
                g.notify(&format!("Classic menu chord: {lbl}."))
            }
            PhoneAction::ToggleMarkers => {
                let mut st = self.state.borrow_mut();
                st.crew_markers = !st.crew_markers;
                let on = st.crew_markers;
                refresh_crew_markers(g, &mut st);
                save_store(g, &st);
                drop(st);
                g.notify(if on { "Crew map markers: On." } else { "Crew map markers: Off." })
            }
            PhoneAction::ToggleHeistMasks => {
                let mut st = self.state.borrow_mut();
                st.heist_masks = !st.heist_masks;
                let on = st.heist_masks;
                save_store(g, &st);
                drop(st);
                g.notify(if on { "Heist Crew Masks: ON." } else { "Heist Crew Masks: OFF." })
            }
            PhoneAction::RicoPendriveLike => {
                let mut st = self.state.borrow_mut();
                let was_bad = st.rico_pendrive_bad_boss;
                st.rico_pendrive_liked = true;
                st.rico_pendrive_bad_boss = false;
                st.rico_pendrive_enabled = true;
                let line = empire::rico_pendrive_line(true, was_bad);
                st.push_log(alloc::format!("[RICO] {line}"));
                save_store(g, &st);
                drop(st);
                g.notify(&alloc::format!("Rico: \"{line}\""))
            }
            PhoneAction::RicoPendriveOff => {
                let mut st = self.state.borrow_mut();
                st.rico_pendrive_bad_boss = true;
                st.rico_pendrive_enabled = false;
                let line = empire::rico_pendrive_line(false, false);
                st.push_log(alloc::format!("[RICO] {line}"));
                save_store(g, &st);
                drop(st);
                g.notify(&alloc::format!("Rico: \"{line}\""))
            }
            PhoneAction::SaveAppOrder(order) => {
                let mut st = self.state.borrow_mut();
                st.app_order = order;
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::RicoPendriveToggle => {
                let mut st = self.state.borrow_mut();
                if !st.rico_pendrive_liked {
                    drop(st);
                    return g.notify("Unlock Rico's Pen Drive first (praise his mix during a ride).");
                }
                st.rico_pendrive_enabled = !st.rico_pendrive_enabled;
                let on = st.rico_pendrive_enabled;
                save_store(g, &st);
                drop(st);
                let msg = empire::pendrive_status_toast(on, 0);
                g.notify(&msg)
            }
            PhoneAction::PropBuyCatalog(idx) => properties::action_buy_catalog_property(g, &self.state, idx),
            PhoneAction::PropBuyHere(kind_idx) => {
                if let Some(&kind) = properties::PropertyKind::BUY_HERE_KINDS.get(kind_idx) {
                    properties::action_buy_current_location(g, &self.state, kind)
                } else {
                    Ok(())
                }
            }
            PhoneAction::PropWaypoint(wire) => properties::action_property_waypoint(g, &self.state, wire),
            PhoneAction::PropTravel(wire) => properties::action_property_travel(g, &self.state, wire),
            PhoneAction::PropSleep => properties::action_property_sleep(g, &self.state),
            PhoneAction::PropPerk => properties::action_trigger_owner_perk(g, &self.state),
            PhoneAction::PropClearNpcs => properties::action_property_clear_npcs(g, &self.state),
            PhoneAction::PropTowerHeli => properties::action_tower_spawn_chopper(g, &self.state),
            PhoneAction::PropToggleGuards => properties::action_toggle_house_guards(g, &self.state),
            PhoneAction::PropWardSave(slot) => properties::action_wardrobe_save(g, &self.state, slot),
            PhoneAction::PropWardWear(slot) => properties::action_wardrobe_wear(g, &self.state, slot),
            PhoneAction::LaunchDiversionAuto => diversion::action_launch_auto_diversion(g, &self.state),
            PhoneAction::LaunchDiversion(idx) => {
                if let Some(mode) = diversion::DiversionMode::from_idx(idx) {
                    diversion::action_launch_diversion(g, &self.state, mode)
                } else {
                    Ok(())
                }
            }
            PhoneAction::CycleManagerReserve => action_cycle_manager_reserve(g, &self.state),
            PhoneAction::BailAll => action_bail_all(g, &self.state),
            PhoneAction::PinPropertyHere(idx) => properties::action_pin_property_here(g, &self.state, idx),
            PhoneAction::ResetPropertyPin(idx) => properties::action_reset_property_pin(g, &self.state, idx),
            PhoneAction::ExportLocations => properties::action_export_locations(g, &self.state),
            PhoneAction::DumpVehicle => crate::vehicle_dump::action_dump_vehicle(g, &self.state),
            PhoneAction::DumpVehicleMem => crate::vehicle_dump::action_dump_vehicle_mem(g, &self.state),
            PhoneAction::SkyfallScanLazers => skyfall::action_scan_base_lazers(g, &self.state),
            PhoneAction::SkyfallFlightRecToggle => skyfall::action_flight_rec_toggle(g, &self.state),
            PhoneAction::SkyfallFlightRecMark => skyfall::action_flight_rec_mark(g, &self.state),
            PhoneAction::SkyfallFlightRecUndo => skyfall::action_flight_rec_undo(g, &self.state),
            PhoneAction::SkyfallFlightRecCycleProfile => skyfall::action_flight_rec_cycle_profile(g, &self.state),
            PhoneAction::SkyfallFlightRecSetProfile(idx) => skyfall::action_flight_rec_set_profile(g, &self.state, idx),
            PhoneAction::DivSandboxStart(idx) => {
                if let Some(kind) = crate::diversion_trainer::DiversionKind::from_u8(idx as u8) {
                    crate::diversion_trainer::action_start_sandbox(g, &self.state, kind)
                } else {
                    Ok(())
                }
            }
            PhoneAction::DivSandboxSaveToggle => crate::diversion_trainer::action_sandbox_save_toggle(g, &self.state),
            PhoneAction::DivSandboxCleanup => crate::diversion_trainer::action_cleanup_sandbox(g, &self.state),
            PhoneAction::UiOpenThread(idx) => {
                let mut st = self.state.borrow_mut();
                st.open_thread = (idx < crate::papergram::THREADS.len()).then_some(idx);
                if let Some(t) = st.open_thread {
                    if crate::papergram::mark_thread_read(&mut st, t) {
                        save_store(g, &st);
                    }
                }
                Ok(())
            }
            PhoneAction::ChatReply(thread, choice, sq) => {
                // v1.0.0-beta.43: the line is spent (unless used often), the action runs, then the
                // contact answers from the game state.
                let (act, ctx) = {
                    let mut st = self.state.borrow_mut();
                    if thread >= crate::papergram::THREADS.len() {
                        return Ok(());
                    }
                    let ctx = crate::papergram::ReplyCtx::capture(&st);
                    viper::log!("[CS-DIAG] chat_reply start thread={} choice={} sq={}", thread, choice, sq);
                    let Some(act) = crate::papergram::apply_reply(&mut st, thread, choice as usize, sq) else {
                        viper::log!("[CS-DIAG] chat_reply skipped_none thread={} choice={} sq={}", thread, choice, sq);
                        return Ok(());
                    };
                    viper::log!("[CS-DIAG] chat_reply act={} thread={} sq={}", act, thread, sq);
                    save_store(g, &st);
                    (act, ctx)
                };
                if !act.is_empty() {
                    self.state.borrow_mut().replying = true;
                    if act == crate::papergram::ACT_DRIVER_SUMMON {
                        let summon = crate::papergram::driver_owned_summon_idx(self.state.borrow().garage, sq);
                        if let Some(gidx) = summon {
                            let _ = self.on_message(g, phone, &format!("{{\"action\":\"garage_call\",\"idx\":{gidx}}}"));
                        }
                    } else {
                        let _ = self.on_message(g, phone, &format!("{{\"action\":\"{act}\"}}"));
                    }
                }
                let mut st = self.state.borrow_mut();
                st.replying = false;
                crate::papergram::answer(&mut st, thread, choice as usize, sq, &ctx);
                viper::log!("[CS-DIAG] chat_reply answered thread={} choice={} sq={}", thread, choice, sq);
                crate::papergram::mark_thread_read(&mut st, thread);
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::PrisonAuto => heist::action_prison_auto(g, &self.state),
            PhoneAction::SetEliteArrest(i) => {
                let mut st = self.state.borrow_mut();
                st.elite_arrest_pct = heist::ELITE_ARREST_CHOICES.get(i).map_or(heist::ELITE_CAPTURE_CHANCE_PCT as u8, |c| c.0);
                save_store(g, &st);
                Ok(())
            }
            PhoneAction::SoldierFace(id) => {
                let mut st = self.state.borrow_mut();
                let female = st
                    .soldiers
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| crate::is_female_model(s.model_hash).unwrap_or(false));
                if let Some(female) = female {
                    crate::papergram::next_soldier_face(&mut st, id, female);
                    save_store(g, &st);
                }
                Ok(())
            }
            PhoneAction::ManagerFace(idx) => {
                let mut st = self.state.borrow_mut();
                if let Some(id) = st.managers.get(idx).map(|m| m.id) {
                    crate::papergram::next_manager_face(&mut st, id);
                    save_store(g, &st);
                }
                Ok(())
            }
            PhoneAction::UiNavDepth(depth) => {
                // Inside an app, B / Circle / Backspace / Esc go back a level, then Home
                // (nav::BACK to the page); on Home they close the phone.
                phone.set_capture_back(depth > 0);
                return Ok(());
            }
            PhoneAction::SkyfallRoute => {
                let next = match self.state.borrow().skyfall.part1_route {
                    skyfall::AirbaseRoute::TrainJetCrew => skyfall::AirbaseRoute::FlyYourself,
                    skyfall::AirbaseRoute::FlyYourself => skyfall::AirbaseRoute::WingmanCoop,
                    _ => skyfall::AirbaseRoute::TrainJetCrew,
                };
                skyfall::action_select_airbase_route(g, &self.state, next)
            }
            PhoneAction::SkyfallTargetCount => skyfall::action_cycle_target_count(g, &self.state),
            PhoneAction::SkyfallTrainJet => skyfall::action_train_jet_crew(g, &self.state),
            PhoneAction::SkyfallLaunchPart1 => skyfall::action_launch_part1(g, &self.state),
            PhoneAction::SkyfallPrep(step) => skyfall::action_start_part2_prep(g, &self.state, step),
            PhoneAction::SkyfallPinVcia => skyfall::action_pin_vcia_spot(g, &self.state),
            PhoneAction::SkyfallPinDrop => skyfall::action_pin_drop_zone(g, &self.state),
            PhoneAction::SkyfallLaunchPart2 => skyfall::action_launch_part2(g, &self.state),
            PhoneAction::SkyfallSkipFlight => skyfall::action_skip_kidnap_flight(g, &self.state),
            PhoneAction::SkyfallToggleCam => skyfall::action_toggle_kidnap_cam(g, &self.state),
            PhoneAction::SkyfallDetonate => skyfall::action_detonate_kidnap_jet(g, &self.state),
            PhoneAction::DebugResetDiversion => debug_action(g, &self.state, ROW_DBG_RESET_DIVERSION),
            PhoneAction::DebugUnlockSkyfall => debug_action(g, &self.state, ROW_DBG_UNLOCK_SKYFALL),
            PhoneAction::DebtPrep(step) => crate::debt_ceiling::action_start_prep(g, &self.state, step),
            PhoneAction::DebtLaunch => crate::debt_ceiling::action_launch_op(g, &self.state),
            PhoneAction::DebtReassureArmstrong => crate::debt_ceiling::action_reassure_armstrong(g, &self.state),
            PhoneAction::DebugUnlockDebtCeiling => debug_action(g, &self.state, ROW_DBG_UNLOCK_DEBT_CEILING),
            PhoneAction::DebugFinishDebtPreps => debug_action(g, &self.state, ROW_DBG_FINISH_DEBT_PREPS),
            PhoneAction::DebugTriggerAmbush => debug_action(g, &self.state, ROW_DBG_TRIGGER_AMBUSH),
            PhoneAction::ToggleHeistBypass => {
                let enabled = {
                    let mut st = self.state.borrow_mut();
                    let next = !(st.heist.force_unlocked && st.debt_ceiling.force_unlocked);
                    st.heist.force_unlocked = next;
                    st.skyfall.force_unlocked = next;
                    st.debt_ceiling.force_unlocked = next;
                    if next {
                        if !st.heist.prison_break_available {
                            st.heist.prison_break_available = true;
                            if st.heist.prison_break_captive_name.is_empty() {
                                st.heist.prison_break_captive_name = String::from("Elite Captive");
                            }
                        }
                        st.heist.jet_owned = true;
                        st.debt_ceiling.lazer_upgraded = true;
                        st.debt_ceiling.prep_lazer_upgrade = 2;
                        st.debt_ceiling.prep_shell_loans = 2;
                        st.debt_ceiling.prep_orbital_telemetry = 2;
                    }
                    save_store(g, &st);
                    next
                };
                crate::cs_notify(
                    g,
                    if enabled {
                        "Playtest Bypass ON — All 5 Ops + Prison Break & Clear Sky unlocked and ready to launch!"
                    } else {
                        "Playtest Bypass OFF — Standard heist progression restored."
                    },
                )
            }
            PhoneAction::DebugAction(idx) => {
                self.state.borrow_mut().playtest.record_debug_shortcut(&format!("Debug #{idx}"));
                debug_action(g, &self.state, idx)
            }
            PhoneAction::Playtest(idx) => {
                self.state.borrow_mut().playtest.record_debug_shortcut(&format!("Playtest #{idx}"));
                run_playtest_action(g, &self.state, idx)
            }
            PhoneAction::QaRandomNext => crate::playtest_missions::action_random_next(g, &self.state),
            PhoneAction::QaStart(idx) => crate::playtest_missions::action_start_mission(g, &self.state, idx),
            PhoneAction::QaSelectTier(tier) => crate::playtest_missions::action_select_tier(g, &self.state, tier),
            PhoneAction::QaToggleCheck(qi) => crate::playtest_missions::action_toggle_check(g, &self.state, qi),
            PhoneAction::QaAnswer(qi, a) => crate::playtest_missions::action_set_check(&self.state, qi, a),
            PhoneAction::QaFinish => crate::playtest_missions::action_finish_and_export(g, &self.state),
            PhoneAction::QaSkip => crate::playtest_missions::action_skip_mission(g, &self.state),
            PhoneAction::QaAbandon => crate::playtest_missions::action_abandon_mission(g, &self.state),
        };
        self.push_state(g, phone, true);
        res
    }

    fn on_tick(&mut self, g: &Game<'_>, phone: &mut PhoneSession) -> Result<()> {
        let now = g.now_ms();
        if now.saturating_sub(self.last_push_ms) >= MENU_REFRESH_MS {
            self.push_state(g, phone, false);
        }
        Ok(())
    }

    fn on_close(&mut self, g: &Game<'_>) -> Result<()> {
        {
            let mut st = self.state.borrow_mut();
            st.talk.phone_open = false;
            crate::snitch::flush_roads(g, &mut st, g.now_ms(), true);
        }
        viper::log!("crime-syndicate: SYNDICATE OS 3D phone closed");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viper_rt::surface::proto::MAX_MESSAGE;

    /// Minimal strict structural JSON validator (balanced braces/brackets, valid strings,
    /// no trailing commas, no unescaped control chars) so host tests guarantee valid JSON
    /// without pulling in serde_json.
    fn assert_valid_json_structure(s: &str) {
        let bytes = s.as_bytes();
        assert!(bytes.first() == Some(&b'{') && bytes.last() == Some(&b'}'), "must be JSON object");
        let mut stack: Vec<u8> = Vec::new();
        let mut in_str = false;
        let mut esc = false;
        let mut prev_non_ws = b' ';
        for (i, &b) in bytes.iter().enumerate() {
            if in_str {
                if esc {
                    esc = false;
                    continue;
                }
                if b == b'\\' {
                    esc = true;
                } else if b == b'"' {
                    in_str = false;
                    prev_non_ws = b'"';
                } else {
                    assert!(b >= 0x20, "unescaped control byte {b:#x} at {i}");
                }
                continue;
            }
            match b {
                b'"' => in_str = true,
                b'{' | b'[' => {
                    stack.push(b);
                    prev_non_ws = b;
                }
                b'}' => {
                    assert_ne!(prev_non_ws, b',', "trailing comma before }} at {i}");
                    assert_eq!(stack.pop(), Some(b'{'), "mismatched }} at {i}");
                    prev_non_ws = b;
                }
                b']' => {
                    assert_ne!(prev_non_ws, b',', "trailing comma before ] at {i}");
                    assert_eq!(stack.pop(), Some(b'['), "mismatched ] at {i}");
                    prev_non_ws = b;
                }
                b' ' | b'\t' | b'\r' | b'\n' => {}
                _ => prev_non_ws = b,
            }
        }
        assert!(!in_str, "unterminated JSON string");
        assert!(stack.is_empty(), "unclosed JSON containers: {stack:?}");
    }

    #[test]
    fn phone_state_json_default_is_valid_and_has_v040_fields() {
        let st = ModState::default();
        let json = build_phone_state_json(&st);
        assert_valid_json_structure(&json);
        assert!(json.len() < MAX_MESSAGE, "payload {} >= MAX_MESSAGE {}", json.len(), MAX_MESSAGE);
        assert_eq!(json_get_str(&json, "type").as_deref(), Some("state"));
        assert_eq!(json_get_str(&json, "version").as_deref(), Some(MOD_VERSION));
        assert!(json.contains("\"heist\":{"));
        assert!(json.contains("\"yachtOwned\":false"));
        assert!(json.contains("\"jetOwned\":false"));
        assert!(json.contains("\"garage\":["));
        assert!(json.contains("\"ride\":null"));
        assert!(json.contains("\"drv\":\"Rico\""), "Sports car comes with Rico");
        assert_eq!(turbo_stage_line(DeliveryStage::Driving), Some("On the way"));
        assert_eq!(turbo_stage_line(DeliveryStage::Fled), None);
        assert!(json.contains("\"upgrades\":["));
        assert!(json.contains("\"fences\":["));
        assert!(json.contains("\"heliCam\":true"));
        assert!(json.contains("\"meeting\":null"));
        assert!(json.contains(r#""missions":[{"i":0,"name":"Gang Base Raid""#));
        assert!(json.contains(r#""payroll":{"crewN":0,"crew":"$0""#));
        assert!(json.contains(r#""opts":{"colours":[{"n":"Stock paint""#));
        assert!(json.contains("\"missions\":[{\"i\":0,\"name\":\"Gang Base Raid\""));
    }

    #[test]
    fn phone_state_json_heavy_roster_heists_and_meeting_stays_valid_and_bounded() {
        let mut st = ModState::default();
        st.rep = 3000;
        st.safe = 1_450_000;
        st.successful_ops = 35;
        st.garage = 0x7FF;
        st.last_called = Some(5);
        st.heist.force_unlocked = true;
        st.heist.yacht_accepted = true;
        st.heist.yacht_approach = heist::YachtApproach::SeaHeli;
        st.heist.yacht_elite_trained = true;
        st.heist.yacht_patrol_bribed = true;
        st.heist.yacht_owned = true;
        st.heist.yacht_spawn_point = true;
        st.heist.jet_accepted = true;
        st.heist.jet_owned = true;
        st.heist.active_op = Some(heist::ActiveHighRiskOp {
            op: heist::HighRiskOp::MilitaryJet,
            soldier_ids: vec![1, 2, 3, 4],
            started_min: 10,
            complete_at_min: 730,
            crew_cuts: vec![(1, 180_000), (2, 180_000), (3, 180_000), (4, 180_000)],
        });
        st.meeting = Some(heist::MeetingRuntime {
            op: heist::HighRiskOp::Yacht,
            stage: heist::MeetingStage::Cruising,
            model: Model::from_hash(1),
            driver_model: Model::from_hash(2),
            manager_models: vec![],
            vehicle: None,
            driver: None,
            managers: vec![],
            manager_target_count: 2,
            blip: None,
            dest: Vec3::new(0.0, 0.0, 0.0),
            started_ms: 0,
            stage_ms: 0,
            last_order_ms: 0,
            beat: 1,
            beat_introduced: true,
            brief_line_idx: 0,
            next_brief_line_ms: 0,
            partner_waited_ms: 0,
            wrong_way: empire::WrongWayWatch::default(),
        });
        for i in 1..=96u32 {
            st.soldiers.push(Soldier {
                id: i,
                codename: format!("Viper \"Quote\" #{i}"),
                elite: i % 3 == 0,
                combat: 8,
                stealth: 7,
                driving: 6,
                cut_pct: 12,
                model_hash: 0x1234,
                look: Vec::new(),
                missions_done: 5,
                status: if i == 1 {
                    SoldierStatus::Imprisoned { bail_cost: 5_000 }
                } else if i == 2 {
                    SoldierStatus::StreetBackup
                } else {
                    SoldierStatus::Available
                },
                elite_ops: if i <= 12 { heist::ELITE_OP_YACHT } else { 0 },
                pending_heist_cut: 0,
            });
        }
        for i in 0..MAX_OPS_LOG {
            st.ops_log.push(format!("[HIGH-RISK] Line #{i} with \"quotes\" & \\slash\\"));
        }
        for i in 0..crate::snitch::MAX_ROAD_SEGMENTS {
            st.road_map.segments.push([i as i32 * 20, 0, i as i32 * 20 + 18, 10]);
        }

        let json = build_phone_state_json(&st);
        assert_valid_json_structure(&json);
        assert!(
            json.len() < MAX_MESSAGE,
            "heavy 96-crew payload {} bytes must stay under MAX_MESSAGE ({})",
            json.len(),
            MAX_MESSAGE
        );
        assert!(json.contains("\"yachtOwned\":true"));
        assert!(json.contains("\"yachtSpawnPoint\":true"));
        assert!(json.contains("\"jetOwned\":true"));
        assert!(json.contains("\"stage\":\"Cruising briefing\""));
        assert!(json.contains("\"lastCalledIdx\":5"));
        assert!(json.contains("\"Call $5,000\""));
        // v0.5.8: all 96 soldiers are serialized for collapsible Squad dropdowns in SYNDICATE OS!
        assert!(json.contains("#1\""));
        assert!(json.contains("#96\""));
    }

    #[test]
    fn phone_action_parser_covers_all_tabs_and_v040_heists() {
        assert_eq!(PhoneAction::parse(r#"{"action":"hello"}"#), Some(PhoneAction::Hello));
        assert_eq!(PhoneAction::parse(r#"{"action":"scan"}"#), Some(PhoneAction::Scan));
        assert_eq!(PhoneAction::parse(r#"{"action":"collect_safe"}"#), Some(PhoneAction::CollectSafe));
        assert_eq!(PhoneAction::parse(r#"{"action":"buy_upgrade","idx":2}"#), Some(PhoneAction::BuyUpgrade(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"recruit","idx":0}"#), Some(PhoneAction::Recruit(0)));
        assert_eq!(PhoneAction::parse(r#"{"action":"soldier_bail","id":42}"#), Some(PhoneAction::SoldierBail(42)));
        assert_eq!(PhoneAction::parse(r#"{"action":"cycle_mgr","idx":1}"#), Some(PhoneAction::CycleManager(1)));
        assert_eq!(PhoneAction::parse(r#"{"action":"cycle_mgr_squad","idx":2}"#), Some(PhoneAction::CycleManagerSquad(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"cycle_hint_mode"}"#), Some(PhoneAction::CycleHintMode));
        assert_eq!(PhoneAction::parse(r#"{"action":"dispatch_now"}"#), Some(PhoneAction::DispatchNow));
        assert_eq!(PhoneAction::parse(r#"{"action":"meet_managers","idx":1}"#), Some(PhoneAction::MeetManagers(1)));
        assert_eq!(PhoneAction::parse(r#"{"action":"brief_reply","idx":0}"#), Some(PhoneAction::BriefReply(0)));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_approach","idx":2}"#), Some(PhoneAction::YachtApproach(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_launch"}"#), Some(PhoneAction::YachtLaunch));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_spawn_toggle"}"#), Some(PhoneAction::YachtSpawnToggle));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_armory"}"#), Some(PhoneAction::YachtArmory));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_relocate"}"#), Some(PhoneAction::YachtRelocate));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_skip_transit"}"#), Some(PhoneAction::YachtSkipTransit));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_radio"}"#), Some(PhoneAction::YachtRadioToggle));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_radio_station"}"#), Some(PhoneAction::YachtRadioStation));
        assert_eq!(PhoneAction::parse(r#"{"action":"yacht_scuba"}"#), Some(PhoneAction::YachtScubaToggle));
        assert_eq!(PhoneAction::parse(r#"{"action":"armory_big1"}"#), Some(PhoneAction::YachtArmoryBig1));
        assert_eq!(PhoneAction::parse(r#"{"action":"mark_gang_base","idx":3}"#), Some(PhoneAction::MarkGangBase(3)));
        assert_eq!(PhoneAction::parse(r#"{"action":"stand_down_crew"}"#), Some(PhoneAction::StandDownCrew));
        assert_eq!(PhoneAction::parse(r#"{"action":"hire_hacker"}"#), Some(PhoneAction::HireHacker));
        assert_eq!(PhoneAction::parse(r#"{"action":"hire_soviet"}"#), Some(PhoneAction::HireSoviet));
        assert_eq!(PhoneAction::parse(r#"{"action":"bribe_dirty_cop"}"#), Some(PhoneAction::BribeDirtyCop));
        assert_eq!(PhoneAction::parse(r#"{"action":"pay_kovacs_bribe"}"#), Some(PhoneAction::PayKovacsBribe));
        assert_eq!(PhoneAction::parse(r#"{"action":"clear_wanted"}"#), Some(PhoneAction::ClearWanted));
        assert_eq!(PhoneAction::parse(r#"{"action":"prison_skip_flight"}"#), Some(PhoneAction::PrisonSkipFlight));
        assert_eq!(PhoneAction::parse(r#"{"action":"hire_accountant"}"#), Some(PhoneAction::HireAccountant));
        assert_eq!(PhoneAction::parse(r#"{"action":"hire_lawyer"}"#), Some(PhoneAction::HireLawyer));
        assert_eq!(PhoneAction::parse(r#"{"action":"launder_dirty_cash"}"#), Some(PhoneAction::LaunderDirtyCash));
        assert_eq!(PhoneAction::parse(r#"{"action":"emergency_launder"}"#), Some(PhoneAction::EmergencyLaunder));
        assert_eq!(PhoneAction::parse(r#"{"action":"assign_mgr_launder"}"#), Some(PhoneAction::AssignManagerLaunder));
        assert_eq!(PhoneAction::parse(r#"{"action":"fallen_family","idx":0}"#), Some(PhoneAction::FallenFamily(0)));
        assert_eq!(PhoneAction::parse(r#"{"action":"fallen_keep","idx":1}"#), Some(PhoneAction::FallenKeep(1)));
        assert_eq!(PhoneAction::parse(r#"{"action":"rehire_assoc","idx":2}"#), Some(PhoneAction::RehireAssoc(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"launch_diversion","idx":0}"#), Some(PhoneAction::LaunchDiversion(0)));
        assert_eq!(PhoneAction::parse(r#"{"action":"launch_diversion","idx":2}"#), Some(PhoneAction::LaunchDiversion(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"cycle_mgr_reserve"}"#), Some(PhoneAction::CycleManagerReserve));
        assert_eq!(PhoneAction::parse(r#"{"action":"bail_all"}"#), Some(PhoneAction::BailAll));
        assert_eq!(PhoneAction::parse(r#"{"action":"pin_prop","idx":2}"#), Some(PhoneAction::PinPropertyHere(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"reset_prop_pin","idx":2}"#), Some(PhoneAction::ResetPropertyPin(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"export_locs"}"#), Some(PhoneAction::ExportLocations));
        assert_eq!(PhoneAction::parse(r#"{"action":"dump_vehicle"}"#), Some(PhoneAction::DumpVehicle));
        assert_eq!(PhoneAction::parse(r#"{"action":"dump_vehicle_mem"}"#), Some(PhoneAction::DumpVehicleMem));
        assert_eq!(PhoneAction::parse(r#"{"action":"skyfall_scan_lazers"}"#), Some(PhoneAction::SkyfallScanLazers));
        assert_eq!(PhoneAction::parse(r#"{"action":"skyfall_rec_toggle"}"#), Some(PhoneAction::SkyfallFlightRecToggle));
        assert_eq!(PhoneAction::parse(r#"{"action":"skyfall_rec_mark"}"#), Some(PhoneAction::SkyfallFlightRecMark));
        assert_eq!(PhoneAction::parse(r#"{"action":"skyfall_rec_undo"}"#), Some(PhoneAction::SkyfallFlightRecUndo));
        assert_eq!(PhoneAction::parse(r#"{"action":"skyfall_rec_profile"}"#), Some(PhoneAction::SkyfallFlightRecCycleProfile));
        assert_eq!(PhoneAction::parse(r#"{"action":"skyfall_rec_set_profile","idx":1}"#), Some(PhoneAction::SkyfallFlightRecSetProfile(1)));
        assert_eq!(PhoneAction::parse(r#"{"action":"div_sandbox_start","idx":0}"#), Some(PhoneAction::DivSandboxStart(0)));
        assert_eq!(PhoneAction::parse(r#"{"action":"div_sandbox_save"}"#), Some(PhoneAction::DivSandboxSaveToggle));
        assert_eq!(PhoneAction::parse(r#"{"action":"div_sandbox_clean"}"#), Some(PhoneAction::DivSandboxCleanup));
        assert_eq!(PhoneAction::parse(r#"{"action":"ui_nav_depth","idx":1}"#), Some(PhoneAction::UiNavDepth(1)));
        assert_eq!(PhoneAction::parse(r#"{"action":"debug_reset_diversion"}"#), Some(PhoneAction::DebugResetDiversion));
        assert_eq!(PhoneAction::parse(r#"{"action":"toggle_dirty_cash_mode"}"#), None);
        assert_eq!(PhoneAction::parse(r#"{"action":"bank_intel"}"#), Some(PhoneAction::BankIntel));
        assert_eq!(PhoneAction::parse(r#"{"action":"bank_elite"}"#), Some(PhoneAction::BankElite));
        assert_eq!(PhoneAction::parse(r#"{"action":"bank_getaway"}"#), Some(PhoneAction::BankGetaway));
        assert_eq!(PhoneAction::parse(r#"{"action":"bank_launch"}"#), Some(PhoneAction::BankLaunch));
        assert_eq!(PhoneAction::parse(r#"{"action":"prison_heli_rig"}"#), Some(PhoneAction::PrisonHeliRig));
        assert_eq!(PhoneAction::parse(r#"{"action":"prison_guard_intel"}"#), Some(PhoneAction::PrisonGuardIntel));
        assert_eq!(PhoneAction::parse(r#"{"action":"prison_launch"}"#), Some(PhoneAction::PrisonLaunch));
        assert_eq!(PhoneAction::parse(r#"{"action":"prison_lead_live"}"#), Some(PhoneAction::PrisonLeadLive));
        assert_eq!(PhoneAction::parse(r#"{"action":"mark_msgs_read"}"#), Some(PhoneAction::MarkMsgsRead));
        assert_eq!(PhoneAction::parse(r#"{"action":"jet_launch"}"#), Some(PhoneAction::JetLaunch));
        assert_eq!(PhoneAction::parse(r#"{"action":"jet_call"}"#), Some(PhoneAction::JetCall));
        assert_eq!(PhoneAction::parse(r#"{"action":"garage_call","idx":9}"#), Some(PhoneAction::GarageCall(9)));
        assert_eq!(PhoneAction::parse(r#"{"action":"pull_over"}"#), Some(PhoneAction::PullOver));
        assert_eq!(PhoneAction::parse(r#"{"action":"toggle_helicam"}"#), Some(PhoneAction::ToggleHeliCam));
        assert_eq!(PhoneAction::parse(r#"{"action":"toggle_phone_mode"}"#), Some(PhoneAction::TogglePhoneMode));
        assert_eq!(PhoneAction::parse(r#"{"action":"dbg","idx":15}"#), Some(PhoneAction::DebugAction(15)));
        assert_eq!(PhoneAction::parse(r#"{"action":"toggle_heist_bypass"}"#), Some(PhoneAction::ToggleHeistBypass));
        // v1.0.0-beta.26: Strictly sequential Heists tab with ZERO duplicate visible "Op 1:" headings!
        assert_eq!(PHONE_UI_HTML.matches(">Op 1:").count(), 1, "Heists tab must have exactly ONE visible Op 1 heading!");
        assert_eq!(PHONE_UI_HTML.matches(">Op 2:").count(), 2, "Op 2 (Yacht Job / Owned Superyacht) present!");
        assert_eq!(PHONE_UI_HTML.matches(">Op 3:").count(), 1);
        assert_eq!(PHONE_UI_HTML.matches(">Op 4:").count(), 1);
        assert_eq!(PHONE_UI_HTML.matches(">Op 5:").count(), 1);
        assert!(PHONE_UI_HTML.contains("Op 3: Military Jet Heist"));
        assert!(PHONE_UI_HTML.contains("Op 4: Operation Skyfall"));
        assert!(PHONE_UI_HTML.contains("Op 5: Operation Clear Sky"));
        assert!(PHONE_UI_HTML.contains("toggle_heist_bypass"));
        assert_eq!(PhoneAction::parse(r#"{"action":"unknown_xyz"}"#), None);
        assert_eq!(PhoneAction::parse(r#"{"action":"garage_call"}"#), None);
    }

    #[test]
    fn phone_html_is_the_app_based_os() {
        // SYNDICATE OS 2: Home grid with the ten apps in deidarazika's order, no bottom tab bar.
        let order = [
            "papergram", "turbo", "gigslist", "pinheist", "washapp", "zillion", "snitch", "wire", "settings", "testfright",
        ];
        let mut last = 0;
        for id in order {
            let at = PHONE_UI_HTML.find(&format!("{{ id: \"{id}\"")).unwrap_or_else(|| panic!("app {id} missing"));
            assert!(at > last, "app {id} out of order");
            last = at;
            assert!(PHONE_UI_HTML.contains(&format!(".ic-{id}{{background-image:url(data:image/webp;base64,")), "icon {id} not embedded");
        }
        assert!(PHONE_UI_HTML.contains("--wallpaper:url(data:image/webp;base64,"));
        assert!(!PHONE_UI_HTML.contains("data-tab="));
        assert!(!PHONE_UI_HTML.contains("class=\"tabs\""));
        // Navigation: one router; B pops a page, an app's root goes Home, Home lets the framework
        // close the phone. No double-tap shortcut.
        assert!(PHONE_UI_HTML.contains("let navStack = [];"));
        assert!(PHONE_UI_HTML.contains("const depth = navStack.length;"));
        assert!(!PHONE_UI_HTML.contains("DOUBLE_BACK_MS"));
        // The page must send the depth as `send(action, extra)` so `PhoneAction::parse` sees
        // `{"action":"ui_nav_depth","idx":N}` (0.9.6 nested it, so B always closed the phone).
        assert!(PHONE_UI_HTML.contains(r#"send("ui_nav_depth", { idx: depth })"#));
        // Boot screen on the first open of a session (the mod sends `boot: true` once).
        assert!(PHONE_UI_HTML.contains("if (msg.boot) startBoot();"));
        assert!(PHONE_UI_HTML.contains("SYNDICATE OS"));
        assert!(PHONE_UI_HTML.contains(r#"send("ui_open_thread", { idx: k })"#));
        assert!(PHONE_UI_HTML.contains("autoOpenInbox"));
        assert!(PHONE_UI_HTML.contains("C. Leek"));
        assert!(!PHONE_UI_HTML.contains("Yacht Win"));
        assert!(!PHONE_UI_HTML.contains("Jet Win"));
        assert!(!PHONE_UI_HTML.contains("Convoy Hit"));
        assert!(PHONE_UI_HTML.contains("Stock Phone"));
        assert!(PHONE_UI_HTML.contains("window.viper.oninput"));
        assert!(PHONE_UI_HTML.contains("window.viper.onmessage"));
        assert!(PHONE_UI_HTML.contains("viper-focus"));
        assert!(PHONE_UI_HTML.contains("ensureVisibleInView"));
        assert!(PHONE_UI_HTML.contains("viper-nav"));
        assert!(PHONE_UI_HTML.contains("data-act=\"pull_over\""));
        assert!(PHONE_UI_HTML.contains("data-act=\"buy_upgrade\""));
        assert!(PHONE_UI_HTML.contains("data-act=\"launch_diversion_auto\""));
        // v0.5.5: no duplicate `msg.type === "tab"` message that could skip 2 tabs at once.
        assert!(!PHONE_UI_HTML.contains("msg.type === \"tab\""));
        assert!(PHONE_UI_HTML.contains("ui_toggle_section"));
        // v0.9.3 [CRITICAL]: `renderHeists()` uses `state` (not `s`) — guard against ReferenceError
        // that previously blocked opening the Heists screen!
        let heists_fn_start = PHONE_UI_HTML.find("function renderHeists()").expect("renderHeists missing");
        let heists_fn_end = PHONE_UI_HTML[heists_fn_start..]
            .find("// Turbo (deidarazika's S30-S34)")
            .expect("Turbo section missing");
        let heists_body = &PHONE_UI_HTML[heists_fn_start..heists_fn_start + heists_fn_end];
        assert!(
            !heists_body.contains("s.debtCeiling"),
            "renderHeists() must use `state.debtCeiling`, never undeclared `s.debtCeiling`!"
        );
        assert!(heists_body.contains("state.debtCeiling"));
        assert!(PHONE_UI_HTML.contains("Alpha Squad"));
        assert!(PHONE_UI_HTML.contains("Foxtrot Squad"));
        // beta.33 (deidarazika's S01 / S50-S56): round 76 px icons, and every heist launch asks first.
        assert!(PHONE_UI_HTML.contains("width: 76px; height: 76px; border-radius: 50%;"));
        assert!(PHONE_UI_HTML.contains("function phConfirmModal()"));
        for act in ["prison_launch", "bank_launch", "yacht_launch", "jet_launch", "skyfall_launch_p1", "skyfall_launch_p2", "debt_launch"] {
            assert!(PHONE_UI_HTML.contains(&format!("phLaunchAttrs(\"{act}\"")), "{act} must go through the launch confirmation");
        }
        // beta.34: one focus outline for every button (the launch pills had none), locked ops hidden.
        assert!(PHONE_UI_HTML.contains("button.btn.focused { outline: 3px solid #fff !important;"));
        assert!(PHONE_UI_HTML.contains("const visible = PH_OPS.filter(phUnlocked);"));
        // beta.35 Papergram: per-contact chats (only the open one is sent), avatars from his sheets.
        assert!(PHONE_UI_HTML.contains("function syncOpenThread()"));
        assert!(PHONE_UI_HTML.contains(".av-s15{background-image:url(data:image/webp;base64,"));
        assert!(PHONE_UI_HTML.contains(".av-m15{background-image:url(data:image/webp;base64,"));
        assert!(PHONE_UI_HTML.contains(r#"data-act="chat_reply""#));
        // v1.0.0-beta.43 (deidarazika): no "1 of N" over the urgent Open Chat button, squad
        // replies carry their squad, the Launder dial keeps focus on Right, Gigslist uses icons,
        // only the wallpaper is dimmed in apps.
        assert!(!PHONE_UI_HTML.contains("stack-chip low"));
        // v1.0.0-beta.45: Turbo pages and his art (17 renders, 5 drivers, 7 news, Snitch pins).
        for k in 1..=10 {
            assert!(PHONE_UI_HTML.contains(&format!("  {k}: [\"data:image/webp;base64,")), "TB_COLOR_ART {k}");
        }
        for k in 11..=17 {
            assert!(PHONE_UI_HTML.contains(&format!(".tv-{k}{{background-image:url(data:image/webp;base64,")), "render {k}");
        }
        for d in ["vega", "rico", "marco", "morales", "carmen"] {
            assert!(PHONE_UI_HTML.contains(&format!(".av-drv-{d}{{")));
        }
        assert!(PHONE_UI_HTML.contains(r#"data-act="ui_tb_page""#) && PHONE_UI_HTML.contains("Pull Over and Stop"));
        // v1.0.0-beta.46: Zillion pages and his 17 property pictures.
        for k in 1..=17 {
            assert!(PHONE_UI_HTML.contains(&format!(".zp-{k}{{background-image:url(data:image/webp;base64,")), "property {k}");
        }
        assert!(PHONE_UI_HTML.contains(r#"data-act="ui_zl_page""#) && PHONE_UI_HTML.contains(r#"data-act="prop_wp""#));
        assert!(PHONE_UI_HTML.contains("data-sq=\"${squadSel}\""));
        assert!(PHONE_UI_HTML.contains(r#"data-sec="dial""#));
        assert!(PHONE_UI_HTML.contains("${glIcon(m.name)}") && !PHONE_UI_HTML.contains(r#"<span class="tag-chip gold">${esc(m.name)}</span>"#));
        assert!(PHONE_UI_HTML.contains(".os.in-app .dim { background: rgba(0, 0, 0, 0.15); }"));
        assert_eq!(PhoneAction::parse(r#"{"action":"ui_open_thread","idx":3}"#), Some(PhoneAction::UiOpenThread(3)));
        assert_eq!(PhoneAction::parse(r#"{"action":"chat_reply","idx":3,"id":1}"#), Some(PhoneAction::ChatReply(3, 1, 0)));
        assert_eq!(PhoneAction::parse(r#"{"action":"chat_reply","idx":1,"id":1,"sq":2}"#), Some(PhoneAction::ChatReply(1, 1, 2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"prison_auto"}"#), Some(PhoneAction::PrisonAuto));
        assert_eq!(PhoneAction::parse(r#"{"action":"set_elite_arrest","idx":0}"#), Some(PhoneAction::SetEliteArrest(0)));
        assert_eq!(PhoneAction::parse(r#"{"action":"soldier_face","id":7}"#), Some(PhoneAction::SoldierFace(7)));
        // beta.36 Gigslist: board picks a mission type, planner pickers set values directly.
        assert_eq!(PhoneAction::parse(r#"{"action":"set_mission","idx":2}"#), Some(PhoneAction::SetMission(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"set_squad_size","idx":7}"#), Some(PhoneAction::SetSquadSize(7)));
        assert!(PHONE_UI_HTML.contains("function renderGigslist()"));
        assert!(!PHONE_UI_HTML.contains("data-act=\"launch_diversion_auto\">Quick Diversion") );
        // beta.37 WashApp: wash a chosen amount.
        assert_eq!(PhoneAction::parse(r#"{"action":"launder_amount","idx":6000}"#), Some(PhoneAction::LaunderAmount(6000)));
        assert!(PHONE_UI_HTML.contains("function renderWashApp()"));
        // beta.38 Snitch saved pins.
        assert_eq!(PhoneAction::parse(r#"{"action":"pin_here"}"#), Some(PhoneAction::PinHere));
        assert_eq!(PhoneAction::parse(r#"{"action":"pin_delete","idx":2}"#), Some(PhoneAction::PinDelete(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"pin_waypoint","idx":0}"#), Some(PhoneAction::PinWaypoint(0)));
        // beta.40 Settings: direct choices.
        assert_eq!(PhoneAction::parse(r#"{"action":"set_colour","idx":7}"#), Some(PhoneAction::SetColour(7)));
        assert_eq!(PhoneAction::parse(r#"{"action":"set_prompts","idx":2}"#), Some(PhoneAction::SetPrompts(2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"set_hint_mode","idx":0}"#), Some(PhoneAction::SetHintMode(0)));
        // beta.41 TestFright report form.
        assert_eq!(PhoneAction::parse(r#"{"action":"qa_answer","idx":1,"id":2}"#), Some(PhoneAction::QaAnswer(1, 2)));
        assert_eq!(PhoneAction::parse(r#"{"action":"pin_at","x":-1158,"y":-141}"#), Some(PhoneAction::PinAt(-1158, -141)));
        assert_eq!(PhoneAction::parse(r#"{"action":"waypoint_at","x":-725,"y":-169}"#), Some(PhoneAction::WaypointAt(-725, -169)));
        // Embedded art stays small (the page is written to disk and kept in the DLL).
        // Raised to 3 MiB for deidarazika's 127/127 pre-rendered WebP vehicle icons (10x12 colors + 7 stock air/sea)
        // and the Snitch <canvas> LiDAR map with 81 world POI coordinates.
        assert!(PHONE_UI_HTML.len() <= 7_500_000, "phone page grew to {} bytes", PHONE_UI_HTML.len());
    }

    #[test]
    fn phone_state_json_is_stable_across_small_in_car_movement() {
        let mut st = ModState::default();
        st.last_player_pos = Some((1050.0, 2050.0));
        let j1 = build_phone_state_json(&st);
        // Moving +80 m inside the same 500 m grid cell MUST produce identical JSON (zero phone jitter!).
        st.last_player_pos = Some((1130.0, 2110.0));
        let j2 = build_phone_state_json(&st);
        assert_eq!(j1, j2, "small in-car movement must not churn phone state JSON");
        assert!(j1.contains("\"cat\":\"bikes\""));
        assert!(j1.contains("\"mgrReserve\":3"));
        assert!(j1.contains("\"emgRem\":50000"));
    }
}
