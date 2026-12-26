//! v0.3.12: crew requests and crew morale.
//!
//! During a ride the driver or pilot may ask the boss for something: a cousin who wants in, bail
//! for a relative, a mother's surgery, a funeral, rent, a lawyer. The request is said over their
//! head and a prompt line shows the two answers, "(Right) / [Y] Yes ..." and "(Left) / [N] No",
//! for a minute; it can also be answered on the menu's Crew Requests page for ten minutes. Yes
//! pays (Syndicate Safe first, then the wallet) and does what was asked (the cousin joins the
//! crew); no costs crew morale.
//!
//! Morale (0-100, saved) is the same value and the same rules as the planned Spend Millions page
//! (kept in step with it): jobs won +2, failed -3, every soldier lost -6, every one jailed -3,
//! drifting back toward 55 a few points a game day. It moves job odds by up to +/-5 points, and
//! below 60 a soldier may walk off after a successful job (up to 15% at 0).

use super::*;

// ---- Morale (pure) ---------------------------------------------------------------------------

pub(crate) const MORALE_START: u8 = 60;
/// Where morale drifts back to, a few points a day.
pub(crate) const MORALE_REST: u8 = 55;
const MORALE_DRIFT_PER_DAY: u8 = 3;
/// Morale never falls below this.
pub(crate) const MORALE_FLOOR: u8 = 10;
/// A game day in game minutes.
const DAY_MIN: u64 = 24 * 60;

/// Job odds from morale: -5 at 0, 0 at 50, +5 at 100 (percentage points).
pub(crate) fn morale_odds_bonus(morale: u8) -> i32 {
    (morale.min(100) as i32 - 50) / 10
}

/// Chance (percent) that a soldier walks off after a job: none from 60 morale up, then a point
/// per 4 below (15% at 0). The family fund (Spend Millions, not in this version) halves it.
pub(crate) fn betrayal_chance_pct(morale: u8, fund: bool) -> u32 {
    let base = (60i32 - morale.min(100) as i32).max(0) as u32 / 4;
    if fund {
        base / 2
    } else {
        base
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

/// What a finished job does to morale, and whether a soldier walks off (the index into the squad).
/// `roll` is any random number.
#[cfg(test)]
pub(crate) fn job_morale(morale: u8, succeeded: bool, kia: usize, jailed: usize, squad: usize, roll: u64) -> (i32, Option<usize>) {
    job_morale_fund(morale, succeeded, kia, jailed, squad, roll, false)
}

/// [`job_morale`] with the family fund (it halves the walk-off chance).
pub(crate) fn job_morale_fund(morale: u8, succeeded: bool, kia: usize, jailed: usize, squad: usize, roll: u64, fund: bool) -> (i32, Option<usize>) {
    let delta = if succeeded { 2 } else { -3 } - 6 * kia as i32 - 3 * jailed as i32;
    let walk = (succeeded && squad > 0 && (roll % 100) < betrayal_chance_pct(morale, fund) as u64)
        .then(|| ((roll / 100) % squad as u64) as usize);
    (delta, walk)
}

pub(crate) fn add_morale(st: &mut ModState, delta: i32) {
    st.morale = morale_after(st.morale, delta, morale_floor(st));
}

// ---- What morale costs (from the planned Spend Millions page, kept in step with it) ------------

const WEEK_MIN: u64 = 7 * DAY_MIN;
/// The family fund raises the morale floor this much.
const FUND_FLOOR: u8 = 35;

/// Morale never falls below this: 10, 45 with the family fund.
pub(crate) fn morale_floor(st: &ModState) -> u8 {
    MORALE_FLOOR + if st.fund_on { FUND_FLOOR } else { 0 }
}

/// The family fund's monthly cost for a crew of `crew`: healthcare, housing and a legal fund.
pub(crate) fn family_fund_monthly(crew: usize) -> u32 {
    25_000 + 4_000 * crew as u32
}

/// Billed weekly: a quarter of the month.
pub(crate) fn family_fund_weekly(crew: usize) -> u32 {
    family_fund_monthly(crew) / 4
}

/// Bail with the family fund's legal fund (half).
pub(crate) fn bail_with_fund(cost: u32, fund: bool) -> u32 {
    if fund {
        cost / 2
    } else {
        cost
    }
}

/// A soldier is mourned with a funeral when they were a veteran: elite or 3+ jobs.
pub(crate) fn is_veteran(elite: bool, missions_done: u16) -> bool {
    elite || missions_done >= 3
}

pub(crate) const FUNERALS: [(&str, u32, i32); 3] = [("Simple burial", 50_000, 8), ("Church service", 150_000, 15), ("Procession", 400_000, 25)];
/// Fallen veterans waiting for a funeral, at most.
const FALLEN_MAX: usize = 6;

/// The all-night party: price for a crew of `crew`, morale +30, once a game day.
pub(crate) fn party_price(crew: usize) -> u32 {
    100_000 + 5_000 * crew as u32
}
pub(crate) const PARTY_MORALE: i32 = 30;

/// A soldier died (their morale hit is counted with the job or the street death): a veteran
/// waits for a funeral.
pub(crate) fn mourn(st: &mut ModState, name: &str, elite: bool, missions_done: u16) {
    if is_veteran(elite, missions_done) {
        st.fallen.push(String::from(name));
        if st.fallen.len() > FALLEN_MAX {
            st.fallen.remove(0);
        }
    }
}

/// Once a second: the family fund's weekly bill (Safe first, then the wallet). Unpaid, the fund
/// stops and morale drops.
pub(crate) fn tick_fund(g: &Game<'_>, st: &mut ModState) {
    if !st.fund_on {
        return;
    }
    let now_min = st.clock.minutes;
    if st.fund_next_min == 0 || st.fund_next_min > now_min + WEEK_MIN {
        st.fund_next_min = now_min + WEEK_MIN;
        return;
    }
    if now_min < st.fund_next_min {
        return;
    }
    st.fund_next_min = now_min + WEEK_MIN;
    let bill = family_fund_weekly(st.soldiers.len());
    match empire::spend(g, st, bill) {
        Ok(()) => {
            st.push_log(format!("[FUND] Weekly {}", fmt_money(bill as u64)));
            crate::cs_notify_or_defer(g, st, format!("Family fund: this week's {} paid.", fmt_money(bill as u64)));
        }
        Err(_) => {
            st.fund_on = false;
            add_morale(st, -10);
            st.push_log(format!("[FUND] Couldn't pay {}: fund stopped", fmt_money(bill as u64)));
            let morale_now = st.morale;
            crate::cs_notify_or_defer(
                g,
                st,
                format!(
                    "Couldn't pay the family fund this week ({}): it stopped. Crew morale {} (-10).",
                    fmt_money(bill as u64),
                    morale_now
                ),
            );
        }
    }
}

/// Crew > Crew Requests > Family fund: on (the first week up front) / off.
pub(crate) fn action_toggle_fund(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let crew = st.soldiers.len();
    if !st.fund_on {
        let first = family_fund_weekly(crew);
        if let Err(msg) = empire::spend(g, &mut st, first) {
            drop(st);
            return g.notify(&msg);
        }
        st.fund_on = true;
        st.fund_next_min = st.clock.minutes + WEEK_MIN;
        let floor = morale_floor(&st);
        st.morale = st.morale.max(floor);
        st.push_log(format!("[FUND] On ({} a month)", fmt_money(family_fund_monthly(crew) as u64)));
    } else {
        st.fund_on = false;
        st.push_log(String::from("[FUND] Off"));
    }
    let on = st.fund_on;
    let floor = morale_floor(&st);
    save_store(g, &st);
    drop(st);
    g.notify(&if on {
        format!(
            "Family fund on: {} a month for your crew of {crew} (healthcare, housing, a legal fund), billed weekly. Morale never falls under {floor}, the walk-off chance is halved and bail is half price.",
            fmt_money(family_fund_monthly(crew) as u64)
        )
    } else {
        String::from("Family fund off. Morale can fall further, and bail is full price again.")
    })
}

/// Says one of `lines` from a crew member near the boss (a follower), if one is around.
fn speak_near(g: &Game<'_>, st: &mut ModState, lines: &[&str], seed: u64) -> bool {
    let Ok(me) = g.player() else { return false };
    let Ok(mp) = me.position() else { return false };
    let on = st.speech;
    let who = st.backup_members.iter().find_map(|b| {
        let p = g.ped_from_handle(b.handle)?;
        (is_ped_living(&p) && p.position().is_ok_and(|q| q.distance(mp) < 25.0)).then_some((p, b.soldier_id))
    });
    let Some((p, sid)) = who else { return false };
    let name = st.soldiers.iter().find(|s| s.id == sid).map(|s| s.codename.clone()).unwrap_or_default();
    let line = lines[(mix64(seed) % lines.len() as u64) as usize];
    talk::say(g, &mut st.talk, on, &p, &name, line, viper::speech::Priority::High, viper::speech::Mode::Auto)
}

/// Crew > Crew Requests > All-night party: morale +30, once a game day.
pub(crate) fn action_party(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let now_min = st.clock.minutes;
    if st.party_min != 0 && now_min < st.party_min + DAY_MIN {
        drop(st);
        return g.notify("The crew is still sleeping off the last party. One a day.");
    }
    let price = party_price(st.soldiers.len());
    if let Err(msg) = empire::spend(g, &mut st, price) {
        drop(st);
        return g.notify(&msg);
    }
    st.party_min = now_min.max(1);
    add_morale(&mut st, PARTY_MORALE);
    let m = st.morale;
    st.push_log(format!("[PARTY] All night ({})", fmt_money(price as u64)));
    let spoke = speak_near(g, &mut st, &["Best night ever, boss!", "Now THAT was a party.", "We ride for you, boss!"], g.now_ms());
    save_store(g, &st);
    drop(st);
    let msg = format!("All-night party for the whole crew: {}. Morale {m}.", fmt_money(price as u64));
    if spoke {
        g.notify(&msg)
    } else {
        g.subtitle(&msg, 5000).map(|_| ())
    }
}

/// Crew > Crew Requests > a funeral for the first fallen veteran.
pub(crate) fn action_funeral(g: &Game<'_>, state: &Rc<RefCell<ModState>>, tier: usize) -> Result<()> {
    let Some(&(label, price, morale)) = FUNERALS.get(tier) else { return Ok(()) };
    let mut st = state.borrow_mut();
    let Some(name) = st.fallen.first().cloned() else {
        drop(st);
        return g.notify("No fallen veteran waits for a funeral.");
    };
    if let Err(msg) = empire::spend(g, &mut st, price) {
        drop(st);
        return g.notify(&msg);
    }
    st.fallen.remove(0);
    add_morale(&mut st, morale);
    let m = st.morale;
    st.push_log(format!("[FUNERAL] {label} for {name} ({})", fmt_money(price as u64)));
    let rip = format!("Rest easy, {name}.");
    let spoke = speak_near(g, &mut st, &[rip.as_str(), "We won't forget.", "Gone too soon."], g.now_ms());
    save_store(g, &st);
    drop(st);
    let msg = format!("{label} for {name}: {}. The crew saw you pay your respects. Morale {m}.", fmt_money(price as u64));
    if spoke {
        g.notify(&msg)
    } else {
        g.subtitle(&msg, 5000).map(|_| ())
    }
}

/// Once a second: a game day's drift.
pub(crate) fn tick_morale(st: &mut ModState) {
    let now_min = st.clock.minutes;
    if st.morale_day_min == 0 || now_min < st.morale_day_min {
        st.morale_day_min = now_min.max(1);
    } else if now_min >= st.morale_day_min + DAY_MIN {
        st.morale_day_min = now_min;
        st.morale = morale_drift(st.morale, morale_floor(st));
    }
}

/// After a job: morale moves, and at low morale one of the squad may walk off. Returns a note.
pub(crate) fn after_job(st: &mut ModState, squad: &[u32], succeeded: bool, kia: usize, jailed: usize, seed: u64) -> Option<String> {
    let roll = mix64(seed ^ 0x5EED_B7A1);
    let (delta, walk) = job_morale_fund(st.morale, succeeded, kia, jailed, squad.len(), roll, st.fund_on);
    add_morale(st, delta);
    let sid = walk.and_then(|i| squad.get(i).copied())?;
    let idx = st.soldiers.iter().position(|s| s.id == sid)?;
    let name = st.soldiers.remove(idx).codename;
    add_morale(st, -5);
    st.push_log(format!("[BETRAYAL] {name} walked off after the job (morale {})", st.morale));
    Some(format!(
        "{name} walked off after the job: crew morale is low ({}). Saying yes to your people's requests, a party, funerals and the family fund keep them loyal.",
        st.morale
    ))
}

pub(crate) fn morale_label(m: u8) -> &'static str {
    match m {
        0..=24 => "Mutinous",
        25..=44 => "Unhappy",
        45..=64 => "Steady",
        65..=84 => "Loyal",
        _ => "Fanatical",
    }
}

// ---- Requests --------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FavourKind {
    /// A cousin wants in: yes hires him as a soldier (signing money).
    Recruit,
    Bail,
    Surgery,
    Funeral,
    Rent,
    Lawyer,
    /// v0.5.8: shop lien / custom parts for the crew's personal ride.
    GarageDebt,
    /// v0.5.8: underground street race / air-show buy-in.
    TrackEntry,
    /// v0.5.8: overdue marina slip / hangar clearance fee.
    HarborSlip,
    /// v0.5.8: rival shakedown on a relative's bodega / diner.
    FamilyBusiness,
}

impl FavourKind {
    pub(crate) const ALL: [FavourKind; 10] = [
        Self::Recruit,
        Self::Bail,
        Self::Surgery,
        Self::Funeral,
        Self::Rent,
        Self::Lawyer,
        Self::GarageDebt,
        Self::TrackEntry,
        Self::HarborSlip,
        Self::FamilyBusiness,
    ];

    /// Cost range (dollars).
    fn cost_range(self) -> (u32, u32) {
        match self {
            Self::Recruit => (2_500, 6_000),
            Self::Bail => (3_000, 8_000),
            Self::Surgery => (8_000, 18_000),
            Self::Funeral => (4_000, 9_000),
            Self::Rent => (2_000, 5_000),
            Self::Lawyer => (5_000, 12_000),
            Self::GarageDebt => (3_000, 7_500),
            Self::TrackEntry => (2_500, 6_500),
            Self::HarborSlip => (3_500, 8_500),
            Self::FamilyBusiness => (4_500, 11_000),
        }
    }

    /// Morale for yes / for no.
    pub(crate) fn morale(self) -> (i32, i32) {
        match self {
            Self::Recruit => (3, -3),
            Self::Bail => (4, -4),
            Self::Surgery => (6, -6),
            Self::Funeral => (5, -5),
            Self::Rent => (3, -3),
            Self::Lawyer => (4, -4),
            Self::GarageDebt => (4, -3),
            Self::TrackEntry => (3, -2),
            Self::HarborSlip => (4, -3),
            Self::FamilyBusiness => (5, -4),
        }
    }

    /// The yes answer, short (the prompt line and the menu).
    pub(crate) fn yes_label(self) -> &'static str {
        match self {
            Self::Recruit => "Hire the cousin",
            Self::Bail => "Pay the bail",
            Self::Surgery => "Pay for the surgery",
            Self::Funeral => "Pay for the funeral",
            Self::Rent => "Cover the rent",
            Self::Lawyer => "Pay the lawyer",
            Self::GarageDebt => "Clear the shop bill",
            Self::TrackEntry => "Front the buy-in",
            Self::HarborSlip => "Pay the dock fee",
            Self::FamilyBusiness => "Save the family shop",
        }
    }

    /// What was asked, for the menu and the log.
    pub(crate) fn summary(self) -> &'static str {
        match self {
            Self::Recruit => "their cousin wants to join the crew",
            Self::Bail => "bail for their cousin",
            Self::Surgery => "their ma's surgery",
            Self::Funeral => "their uncle's funeral",
            Self::Rent => "their sister's back rent",
            Self::Lawyer => "a lawyer for their brother",
            Self::GarageDebt => "a mechanic lien on their personal ride",
            Self::TrackEntry => "an underground race buy-in",
            Self::HarborSlip => "dock & hangar clearance fees",
            Self::FamilyBusiness => "saving their uncle's bodega",
        }
    }

    /// The ask, said over a few lines.
    /// v1.0.0-beta.7: Alignment-reactive request lines based on the player's real-time GTA VI
    /// Criminal Profile (`Professional` = calm/respectful, `Street` = regular crew, `Psycho` =
    /// visibly nervous and scared of setting you off!).
    pub(crate) fn ask_lines_for_tone(self, cost: &str, tone: crate::natives::ProfileTone) -> Vec<String> {
        let mut lines = self.ask_lines(cost);
        match tone {
            crate::natives::ProfileTone::Professional => {
                if let Some(first) = lines.first_mut() {
                    *first = format!("Boss, quick word — {first}");
                }
            }
            crate::natives::ProfileTone::Street => {}
            crate::natives::ProfileTone::Psycho => {
                if let Some(first) = lines.first_mut() {
                    *first = format!("Uh, boss—don't get mad, please... {first}");
                }
                if let Some(second) = lines.get_mut(1) {
                    *second = format!("{second} I swear I wouldn't ask if I had another choice!");
                }
            }
        }
        lines
    }

    fn ask_lines(self, cost: &str) -> Vec<String> {
        let v: [String; 2] = match self {
            Self::Recruit => [
                String::from("My cousin wants in, boss."),
                format!("He's solid. Drives, shoots, keeps quiet. {cost} gets him set up. Yes or no?"),
            ],
            Self::Bail => [
                String::from("Boss, my cousin got picked up last night."),
                format!("Bail's {cost}. Can you help him out?"),
            ],
            Self::Surgery => [
                String::from("Can I ask you something, boss? My ma needs surgery."),
                format!("Insurance won't cover it. {cost}. I'll work it off."),
            ],
            Self::Funeral => [
                String::from("My uncle passed on Sunday, boss."),
                format!("Family can't cover the funeral. {cost}. Could you help?"),
            ],
            Self::Rent => [
                String::from("Landlord's throwing my sister out, boss."),
                format!("Three months behind. {cost} and she's good."),
            ],
            Self::Lawyer => [
                String::from("My little brother's got court next week."),
                format!("A real lawyer's {cost}. Public defender's a joke, boss."),
            ],
            Self::GarageDebt => [
                String::from("Boss, a crooked shop put a lien on my personal ride."),
                format!("Need {cost} to clear the parts bill before they strip it."),
            ],
            Self::TrackEntry => [
                String::from("Midnight street-circuit buy-in is tonight, boss."),
                format!("Entry's {cost}. Front me and I'll fly our colors out front."),
            ],
            Self::HarborSlip => [
                String::from("Harbor master's threatening to impound our spare slip."),
                format!("{cost} keeps the dockmaster smiling and off our logs, boss."),
            ],
            Self::FamilyBusiness => [
                String::from("Rival hoods are squeezing my uncle's bodega, boss."),
                format!("{cost} covers his arrears and puts our people on the door."),
            ],
        };
        v.into_iter().collect()
    }

    fn thanks(self) -> &'static [&'static str] {
        match self {
            Self::Recruit => &["He won't let you down, boss.", "I'll tell him tonight. Thanks, boss."],
            Self::Surgery => &["You're good people, boss. Ma will light a candle for you.", "I won't forget this, boss."],
            Self::GarageDebt => &["Saved my baby, boss! I owe you big.", "First tune-up is on me, boss!"],
            Self::TrackEntry => &["Watch me smoke 'em tonight, boss!", "Our name's going on top of the board!"],
            Self::HarborSlip => &["Dock's locked in, boss. Smooth sailing.", "Harbor master won't say a word now."],
            Self::FamilyBusiness => &["My uncle's in tears, boss. You saved the shop.", "Best boss in Leonida. Free cafecito for life!"],
            _ => &["Thank you, boss. Really.", "I won't forget this, boss.", "Family won't forget this, boss."],
        }
    }

    fn hurt(self) -> &'static [&'static str] {
        match self {
            Self::Recruit => &["Your call, boss. I'll tell him.", "Okay. He'll be disappointed."],
            Self::TrackEntry => &["Alright, boss. Maybe next weekend.", "Fair enough. I'll sit this one out."],
            _ => &["...Okay, boss. I understand.", "Right. I'll figure something out.", "Sure, boss. Forget I asked."],
        }
    }
}

/// v0.5.8: frustrated lines spoken when the boss accepts a request but Wallet, BuckMe, and the
/// Gang Vault are ALL too dry to cover it!
pub(crate) const BROKE_LINES: &[&str] = &[
    "Seriously, boss? Wallet, BuckMe, and the Vault are all dry?!",
    "Come on, boss... you don't have enough in your wallet, BuckMe, or the Vault!",
    "You're running a syndicate and we're flat broke?! Forget I asked!",
    "Not even BuckMe can cover it? Man, what are we doing out here, boss?!",
];

/// An open request.
#[derive(Clone, Debug)]
pub(crate) struct Favour {
    pub(crate) kind: FavourKind,
    pub(crate) cost: u32,
    /// Who asked (the driver's name) and their ped while they are around.
    pub(crate) asker: &'static str,
    pub(crate) asker_ped: Option<ScriptHandle>,
    pub(crate) asked_ms: u64,
    pub(crate) seed: u64,
}

/// The prompt line shows for this long after the ask (then the menu only).
pub(crate) const PROMPT_MS: u64 = 60_000;
/// An open request is dropped (as a no, at half the morale) after this long.
pub(crate) const OPEN_MS: u64 = 600_000;
/// At least this long between two requests (real time).
const GAP_MS: u64 = 300_000;
/// Chance (percent) that a ride's chat is a request once the gap is over.
const ASK_PCT: u64 = 60;

pub(crate) const PROMPT_YES: &str = "syndicate_yes";
/// v0.3.12: "Ask the driver" during a ride, this many times a trip.
pub(crate) const PROMPT_CHAT: &str = "syndicate_chat";
/// v0.5.3: easy "Pull Over & Stop" passenger prompt while chauffeured.
pub(crate) const PROMPT_STOP: &str = "syndicate_stop";
pub(crate) const CHAT_ASKS_PER_RIDE: u8 = 3;
pub(crate) const PROMPT_NO: &str = "syndicate_no";

/// Whether this ride's next chat should be a request (at most one per ride).
pub(crate) fn should_ask(st: &ModState, ride_ms: u64, seed: u64, now: u64) -> bool {
    if st.favour.is_some() || st.favour_ride_ms == ride_ms {
        return false;
    }
    if st.favour_last_ms != 0 && now.saturating_sub(st.favour_last_ms) < GAP_MS {
        return false;
    }
    mix64(seed ^ ride_ms ^ 0xFA70) % 100 < ASK_PCT || st.favour_last_ms == 0
}

/// Picks a request that fits (no cousin when the crew is full) and its cost.
pub(crate) fn new_favour(st: &ModState, asker: &'static str, asker_ped: Option<ScriptHandle>, seed: u64, now: u64) -> Favour {
    let full = st.soldiers.len() >= max_soldiers_for_rep(st.rep);
    let kinds: Vec<FavourKind> = FavourKind::ALL
        .iter()
        .copied()
        .filter(|k| !(full && *k == FavourKind::Recruit) && Some(*k) != st.favour_last_kind)
        .collect();
    let kind = kinds[(mix64(seed ^ 0x0F1) % kinds.len() as u64) as usize];
    Favour { kind, cost: favour_cost(kind, seed), asker, asker_ped, asked_ms: now, seed }
}

/// A cost in the kind's range, in hundreds.
pub(crate) fn favour_cost(kind: FavourKind, seed: u64) -> u32 {
    let (lo, hi) = kind.cost_range();
    let steps = (hi - lo) / 100 + 1;
    lo + (mix64(seed ^ 0xC057) % steps as u64) as u32 * 100
}

/// The lines of the ask.
pub(crate) fn ask_lines(f: &Favour) -> Vec<String> {
    f.kind.ask_lines(&fmt_money(f.cost as u64))
}

/// v1.0.0-beta.7: Real-time alignment-reactive driver request lines.
pub(crate) fn ask_lines_live(g: &Game<'_>, fallback_alignment: i32, f: &Favour) -> Vec<String> {
    let tone = crate::natives::read_profile_tone(g, fallback_alignment);
    f.kind.ask_lines_for_tone(&fmt_money(f.cost as u64), tone)
}

/// Starts a request (the lines are said by the caller): remembered and logged.
pub(crate) fn open(st: &mut ModState, f: Favour, ride_ms: u64) {
    st.favour_ride_ms = ride_ms;
    st.favour_last_ms = f.asked_ms;
    st.favour_last_kind = Some(f.kind);
    viper::log!("crime-syndicate: request from {}: {:?} {} ({})", f.asker, f.kind, f.cost, f.kind.summary());
    st.push_log(format!("[REQUEST] {}: {} ({})", f.asker, f.kind.summary(), fmt_money(f.cost as u64)));
    st.favour = Some(f);
}

/// The prompt labels while the request's prompt is up: the yes label counts down so the line
/// comes back after another hint took the box.
pub(crate) fn prompt_labels(f: &Favour, now: u64) -> Option<(String, &'static str)> {
    let left = PROMPT_MS.checked_sub(now.saturating_sub(f.asked_ms))?;
    let secs = (left / 1000).div_ceil(5) * 5;
    Some((format!("{} ({}) {}s", f.kind.yes_label(), fmt_money(f.cost as u64), secs), "Say no"))
}

/// Every 250 ms: the prompts for an open request (or none), and "Ask the driver" during a ride.
pub(crate) fn tick_prompts(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let now = g.now_ms();
    let (chat, stop_ride) = {
        let st = state.borrow();
        let c = st.chat_offer.filter(|(_, until)| *until > now && st.chat_asks_left > 0).map(|(name, _)| (name, st.chat_asks_left));
        let r = st.ride_stop_offer.filter(|(_, until)| *until > now).map(|(lbl, _)| lbl);
        (c, r)
    };
    match chat {
        Some((name, left)) => {
            let _ = g.offer_prompt(PROMPT_CHAT, &format!("Ask {name} what's new ({left} left)"));
        }
        None => {
            g.withdraw_prompt(PROMPT_CHAT);
        }
    }
    match stop_ride {
        Some(_) => {
            let _ = g.offer_prompt(PROMPT_STOP, "Pull over & stop");
        }
        None => {
            g.withdraw_prompt(PROMPT_STOP);
        }
    }
    let labels = {
        let st = state.borrow();
        st.favour.as_ref().and_then(|f| prompt_labels(f, now))
    };
    let mut st = state.borrow_mut();
    let mut parts: Vec<String> = Vec::new();
    match &labels {
        Some((yes, no)) => {
            let a = g.offer_prompt(PROMPT_YES, yes);
            let b = g.offer_prompt(PROMPT_NO, no);
            if !st.favour_prompt_up {
                st.favour_prompt_up = true;
                viper::log!("crime-syndicate: request prompt up: yes {a:?}, no {b:?}");
            }
        }
        None => {
            if st.favour_prompt_up {
                st.favour_prompt_up = false;
                g.withdraw_prompt(PROMPT_YES);
                g.withdraw_prompt(PROMPT_NO);
            }
        }
    }
    // v0.3.18: if the player explicitly chose Keyboard / PlayStation / Xbox in Settings -> Button
    // prompts and that differs from VIper's auto-detected device (e.g. DualSense where XInput only
    // sees Keyboard, or testing Xbox/PS prompts on keyboard), show the styled prompt line so glyphs
    // always match their chosen setting while keeping `offer_prompt` active for key/bus handling.
    let explicit = st.prompt_style != crate::prompts::PromptStyle::Auto;
    let style = crate::prompt_style(g);
    let bus_is_pad = g.input_device() == viper::button_prompt::InputDevice::Controller;
    // Route two-option prompts cleanly through the Vice-City Vector Choice HUD (no stacked bottom help text!).
    if let Some((yes, no)) = &labels {
        let mut cd_txt = String::new();
        let yes_clean: String = yes
            .split_whitespace()
            .filter(|tok| {
                let b = tok.as_bytes();
                let is_cd = b.len() >= 2 && b[b.len() - 1] == b's' && b[..b.len() - 1].iter().all(|c| c.is_ascii_digit());
                if is_cd && cd_txt.is_empty() { cd_txt = String::from(*tok); }
                !is_cd
            })
            .collect::<Vec<_>>()
            .join(" ");
        crate::speech_ui::choice_show(style.is_controller(), no, &yes_clean, &cd_txt);
    } else {
        crate::speech_ui::choice_hide();
    }
    if explicit && style.is_controller() != bus_is_pad {
        if let Some((name, left)) = chat {
            parts.push(format!("{} Ask {name} what's new ({left} left)", style.prompt_token(style.ask(), "K")));
        }
        if stop_ride.is_some() {
            parts.push(format!("{} Pull over & stop", style.prompt_token(style.pull_over(), "Space")));
        }
    }
    let styled_line = parts.join("   ");
    // CS_PROMPT_DEDUPE: strip countdown tokens (e.g. 60s / 5s / 0s) so VIper's subtitle queue never stacks.
    let skip_zero = styled_line.contains(" 0s");
    let prompt_key: String = styled_line
        .split_whitespace()
        .filter(|tok| {
            let b = tok.as_bytes();
            !(b.len() >= 2 && b[b.len() - 1] == b's' && b[..b.len() - 1].iter().all(|c| c.is_ascii_digit()))
        })
        .collect::<Vec<_>>()
        .join(" ");
    if !skip_zero && prompt_key != st.last_styled_prompt {
        if !styled_line.is_empty() {
            crate::cs_help_text(g, &styled_line, 4_500);
        }
        st.last_styled_prompt = prompt_key;
    }
}

/// Every 50 ms while a request's prompt is up: D-pad right / left read straight from the game's
/// own pad devices (any controller under any runtime: an Xbox pad, a DualSense, a runtime's
/// keyboard pad). The prompt's own button reading covers XInput pads and the keyboard; whichever
/// sees the press first answers, the other finds the request gone and stays quiet.
pub(crate) fn poll_pad(g: &Game<'_>, state: &Rc<RefCell<ModState>>) {
    let now = g.now_ms();
    let (up, chat, stop_up) = {
        let st = state.borrow();
        (
            st.favour_prompt_up,
            st.chat_offer.is_some_and(|(_, until)| until > now) && st.chat_asks_left > 0,
            st.ride_stop_offer.is_some_and(|(_, until)| until > now),
        )
    };
    // v0.3.15/v0.5.3: presses the latch thread saw between ticks (a tap shorter than the gap between
    // two ticks was lost), plus what this tick sees go down.
    let want_mask = viper_rt::pad::BTN_DPAD_RIGHT
        | viper_rt::pad::BTN_DPAD_LEFT
        | viper_rt::pad::BTN_DPAD_DOWN
        | viper_rt::pad::BTN_X
        | crate::padlatch::KEY_SPACE;
    // v0.6.3: suppress & drain raw pad prompts during Photo Mode, Pause Menu, Cutscenes, Menus, or Phone.
    if g.player().ok().is_some_and(|me| !crate::empire::is_gameplay_pad_allowed(g, &me, now)) {
        let _ = crate::padlatch::take(want_mask);
        state.borrow_mut().favour_pad_held = 0;
        return;
    }
    let latched = crate::padlatch::take(want_mask).unwrap_or(0);
    let any = up || chat || stop_up;
    let mut buttons = if any { viper_rt::pad::read_game_devices().map_or(0, |p| p.buttons) } else { 0 };
    if stop_up && viper_rt::keys::read_game_keyboard().vk_down(0x20) {
        buttons |= crate::padlatch::KEY_SPACE;
    }
    let pressed = {
        let mut st = state.borrow_mut();
        let was = st.favour_pad_held;
        st.favour_pad_held = buttons;
        if any {
            (buttons & !was) | latched
        } else {
            0
        }
    };
    if stop_up && pressed & (viper_rt::pad::BTN_X | crate::padlatch::KEY_SPACE) != 0 {
        viper::log!("crime-syndicate: ride: Pull over & stop triggered");
        let _ = crate::empire::action_pull_over(g, state);
    }
    if chat && pressed & viper_rt::pad::BTN_DPAD_DOWN != 0 {
        viper::log!("crime-syndicate: ride: D-pad down (game pad device)");
        let _ = ask_driver(g, state);
    }
    if !up {
        return;
    }
    if pressed & viper_rt::pad::BTN_DPAD_RIGHT != 0 {
        viper::log!("crime-syndicate: request: D-pad right (game pad device)");
        let _ = answer_yes(g, state);
    } else if pressed & viper_rt::pad::BTN_DPAD_LEFT != 0 {
        viper::log!("crime-syndicate: request: D-pad left (game pad device)");
        let _ = answer_no(g, state);
    }
}

/// "Ask the driver": the next ride chat comes now (a story, small talk, or a request).
pub(crate) fn ask_driver(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    let now = g.now_ms();
    let riding = st.chat_offer.is_some_and(|(_, until)| until > now);
    // Two readers of one press (the prompt's and the game pad devices'): counted once.
    if !riding || st.chat_asks_left == 0 || st.talk.chat_now || now.saturating_sub(st.chat_asked_ms) < 800 {
        return Ok(());
    }
    st.chat_asked_ms = now;
    // v0.3.15: counted when the driver's line is out (the ride's tick), not at the press.
    st.talk.chat_now = true;
    viper::log!("crime-syndicate: the boss asks the driver to talk ({} left this trip)", st.chat_asks_left);
    boss_line(g, &mut st, BossMoment::AskNews);
    Ok(())
}

/// A second reader of the same press finds the request answered a moment ago: nothing to say.
fn just_answered(st: &ModState, now: u64) -> bool {
    st.favour.is_none() && st.favour_answered_ms != 0 && now.saturating_sub(st.favour_answered_ms) < 1_500
}

/// Once a second: a request nobody answered for `OPEN_MS` counts as a no (half the morale).
pub(crate) fn tick_open(g: &Game<'_>, st: &mut ModState, now: u64) {
    let Some(f) = st.favour.as_ref() else { return };
    if now.saturating_sub(f.asked_ms) < OPEN_MS {
        return;
    }
    let f = st.favour.take().expect("checked");
    talk::drop_request_lines(&mut st.talk);
    let delta = f.kind.morale().1 / 2;
    add_morale(st, delta);
    st.push_log(format!("[REQUEST] No answer to {} ({}): morale {} ({delta:+})", f.asker, f.kind.summary(), st.morale));
    let morale_now = st.morale;
    crate::cs_notify_or_defer(g, st, format!("You never answered {} ({}). Crew morale {} ({delta:+}).", f.asker, f.kind.summary(), morale_now));
}

pub(crate) use crate::boss::BossMoment;

/// v0.3.15: the boss (Jason or Lucia) says a line for `m`.
pub(crate) fn boss_line(g: &Game<'_>, st: &mut ModState, m: BossMoment) -> bool {
    let on = st.speech;
    let seed = g.now_ms();
    crate::boss::say(g, &mut st.talk, on, m, seed)
}

/// v0.3.15: the crew member's reaction comes a moment after the boss's answer (both bubbles at once
/// were hard to read).
const REPLY_AFTER_MS: u64 = 1_800;

fn reply_later(g: &Game<'_>, state: &Rc<RefCell<ModState>>, f: Favour, yes: bool) {
    let st = Rc::clone(state);
    g.after(REPLY_AFTER_MS, move |g| {
        let lines = if yes { f.kind.thanks() } else { f.kind.hurt() };
        say_back(g, &mut st.borrow_mut(), &f, lines);
        Ok(())
    });
}

fn say_back(g: &Game<'_>, st: &mut ModState, f: &Favour, lines: &[&'static str]) {
    let on = st.speech;
    let line = lines[(mix64(f.seed ^ 0x7A) % lines.len() as u64) as usize];
    let me = g.player().ok();
    let ped = f.asker_ped.and_then(|h| g.ped_from_handle(h)).filter(|p| {
        let near = me.as_ref().and_then(|m| m.position().ok()).zip(p.position().ok()).is_some_and(|(a, b)| a.distance(b) < 40.0);
        is_ped_living(p) && near
    });
    match ped {
        Some(p) => {
            talk::say(g, &mut st.talk, on, &p, f.asker, line, viper::speech::Priority::High, viper::speech::Mode::Auto);
        }
        None => {
            if let Some(m) = &me {
                talk::say(g, &mut st.talk, on, m, f.asker, line, viper::speech::Priority::High, viper::speech::Mode::Subtitle);
            }
        }
    }
}

/// Yes: pays and does it. Err(message) when it can't be done (the request stays open).
// UNIFIED-ACTIVE-PROMPT-START
/// Unified two-option gameplay prompt kinds sharing poll_pad() + padlatch (D-pad Left/Right, Y/N).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActivePrompt {
    Favour,
    RicoPendrive,
    ManagerMeeting,
}

/// Canonical D-pad Left/N and D-pad Right/Y labels (all <= 64 bytes pure ASCII).
#[allow(dead_code)]
pub(crate) fn active_prompt_labels(kind: ActivePrompt) -> (&'static str, &'static str) {
    match kind {
        ActivePrompt::Favour => ("Yes", "No"),
        ActivePrompt::RicoPendrive => ("I like it. Turn it up.", "Turn that off."),
        ActivePrompt::ManagerMeeting => ("Accept Plan", "Hold Off"),
    }
}
// UNIFIED-ACTIVE-PROMPT-END

pub(crate) fn answer_yes(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    if just_answered(&st, g.now_ms()) {
        return Ok(());
    }
    let Some(f) = st.favour.clone() else {
        drop(st);
        return g.notify("Nobody is asking you for anything right now.");
    };
    crate::speech_ui::choice_pick(g, 2);
    if f.kind == FavourKind::Recruit {
        let cap = max_soldiers_for_rep(st.rep);
        if st.soldiers.len() >= cap {
            drop(st);
            viper::log!("crime-syndicate: request: yes refused, the crew is full ({cap})");
            return g.notify(&format!("The crew is full ({cap}). Earn Rep or cut someone loose first, or say no."));
        }
    }
    // v0.5.8: strict 3-tier request payment chain:
    // (1) Player Wallet -> (2) BuckMe Bank -> (3) Gang Vault -> else frustrated refusal!
    let paid = match empire::spend_request_chain(g, &mut st, f.cost) {
        Ok(plan) => plan,
        Err(e) => {
            viper::log!("crime-syndicate: request: yes refused (broke across Wallet/BuckMe/Vault): {e}");
            say_back(g, &mut st, &f, BROKE_LINES);
            drop(st);
            return g.notify(&format!("Not enough funds — {e}"));
        }
    };
    st.favour = None;
    st.favour_answered_ms = g.now_ms();
    talk::drop_request_lines(&mut st.talk);
    let (up, _) = f.kind.morale();
    add_morale(&mut st, up);
    // v1.0.0-beta.6: Paying driver/crew requests positively nudges real GTA VI Criminal Profile
    // toward Professional!
    st.alignment = apply_alignment_shift(st.alignment, -4);
    sync_criminal_profile_by(g, &st, -4);
    let paid_via = paid.summary();
    let mut msg = match f.kind {
        FavourKind::Recruit => {
            let p = roll_recruiter_find(f.seed, st.rep, gang_model_hash(f.seed));
            let id = st.next_id;
            st.next_id += 1;
            let elite = p.disposition == Disposition::EliteSoldier;
            st.soldiers.push(Soldier {
                id,
                codename: p.codename.clone(),
                elite,
                combat: p.combat,
                stealth: p.stealth,
                driving: p.driving,
                cut_pct: p.cut_pct,
                model_hash: p.model_hash,
                look: Vec::new(),
                missions_done: 0,
                status: SoldierStatus::Available,
                elite_ops: 0,
                pending_heist_cut: 0,
            });
            st.push_log(format!("[RECRUIT {}] +Soldier {} (their cousin, {} via {})", f.asker, p.codename, fmt_money(f.cost as u64), paid_via));
            format!(
                "{}'s cousin {} joined the crew (CMB {} STL {} DRV {}, cut {}%) — paid {}.",
                f.asker,
                p.codename,
                p.combat,
                p.stealth,
                p.driving,
                p.cut_pct,
                paid_via
            )
        }
        k => {
            st.push_log(format!("[REQUEST] Paid {} ({}) for {}: {}", fmt_money(f.cost as u64), paid_via, f.asker, k.summary()));
            format!("Paid {} ({}) for {}.", fmt_money(f.cost as u64), paid_via, k.summary())
        }
    };
    msg.push_str(&format!(" Morale {} ({up:+}).", st.morale));
    viper::log!("crime-syndicate: request {:?} answered yes: {msg}", f.kind);
    boss_line(g, &mut st, BossMoment::Yes(f.kind));
    save_store(g, &st);
    drop(st);
    reply_later(g, state, f.clone(), true);
    g.withdraw_prompt(PROMPT_YES);
    g.withdraw_prompt(PROMPT_NO);
    g.notify(&msg)
}

/// No: morale.
pub(crate) fn answer_no(g: &Game<'_>, state: &Rc<RefCell<ModState>>) -> Result<()> {
    let mut st = state.borrow_mut();
    if just_answered(&st, g.now_ms()) {
        return Ok(());
    }
    let Some(f) = st.favour.take() else {
        drop(st);
        return g.notify("Nobody is asking you for anything right now.");
    };
    crate::speech_ui::choice_pick(g, 1);
    st.favour_answered_ms = g.now_ms();
    let (_, down) = f.kind.morale();
    talk::drop_request_lines(&mut st.talk);
    add_morale(&mut st, down);
    // v1.0.0-beta.6: Refusing/stiffing a driver/crew request gently nudges alignment toward ruthless.
    st.alignment = apply_alignment_shift(st.alignment, 2);
    sync_criminal_profile_by(g, &st, 2);
    let m = st.morale;
    st.push_log(format!("[REQUEST] Said no to {}: {} (morale {m})", f.asker, f.kind.summary()));
    let msg = format!("Said no to {}. Morale {} ({down:+}).", f.asker, st.morale);
    viper::log!("crime-syndicate: request {:?} answered no: {msg}", f.kind);
    boss_line(g, &mut st, BossMoment::No(f.kind));
    save_store(g, &st);
    drop(st);
    reply_later(g, state, f.clone(), false);
    g.withdraw_prompt(PROMPT_YES);
    g.withdraw_prompt(PROMPT_NO);
    g.notify(&msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morale_bounds_and_drift() {
        assert_eq!(morale_after(20, -50, MORALE_FLOOR), MORALE_FLOOR);
        assert_eq!(morale_after(90, 50, MORALE_FLOOR), 100);
        assert_eq!(morale_drift(90, MORALE_FLOOR), 87);
        assert_eq!(morale_drift(56, MORALE_FLOOR), 55);
        assert_eq!(morale_drift(30, MORALE_FLOOR), 33);
        assert_eq!(morale_odds_bonus(0), -5);
        assert_eq!(morale_odds_bonus(100), 5);
        assert_eq!(betrayal_chance_pct(60, false), 0);
        assert_eq!(betrayal_chance_pct(0, false), 15);
    }

    #[test]
    fn job_morale_moves() {
        assert_eq!(job_morale(80, true, 0, 0, 3, 7).0, 2);
        assert_eq!(job_morale(80, false, 1, 2, 3, 7).0, -3 - 6 - 6);
        // High morale: nobody walks.
        assert!((0..500).all(|r| job_morale(80, true, 0, 0, 3, r).1.is_none()));
        // Low morale: someone sometimes does, from the squad.
        assert!((0..500).any(|r| job_morale(0, true, 0, 0, 3, r).1.is_some_and(|i| i < 3)));
    }

    #[test]
    fn costs_in_range_and_round() {
        for k in FavourKind::ALL {
            let (lo, hi) = k.cost_range();
            for s in 0..200u64 {
                let c = favour_cost(k, s);
                assert!(c >= lo && c <= hi && c % 100 == 0, "{k:?} {c}");
            }
            let lines = k.ask_lines("$1,000");
            assert!(lines.iter().any(|l| l.contains("$1,000")), "{k:?} names the cost");
            for l in lines {
                assert!(l.len() <= 90, "{k:?}: {l}");
            }
        }
    }

    #[test]
    fn prompt_counts_down_then_goes() {
        let f = Favour { kind: FavourKind::Bail, cost: 4200, asker: "Tito", asker_ped: None, asked_ms: 1000, seed: 1 };
        let (yes, no) = prompt_labels(&f, 1000).unwrap();
        assert_eq!(yes, "Pay the bail ($4,200) 60s");
        assert_eq!(no, "Say no");
        assert_eq!(prompt_labels(&f, 1000 + 12_000).unwrap().0, "Pay the bail ($4,200) 50s");
        assert!(prompt_labels(&f, 1000 + PROMPT_MS + 1).is_none());
    }

    #[test]
    fn requests_spread_out() {
        let mut st = ModState::default();
        assert!(should_ask(&st, 5, 1, 10_000), "the first request of a session comes on the first ride");
        st.favour_last_ms = 10_000;
        st.favour_ride_ms = 5;
        assert!(!should_ask(&st, 5, 1, 900_000), "one per ride");
        assert!(!should_ask(&st, 6, 1, 20_000), "not right after the last");
        let f = new_favour(&st, "Tito", None, 3, 0);
        assert!(f.cost > 0);
        // A full crew is never offered a cousin.
        st.rep = 0;
        for i in 0..max_soldiers_for_rep(0) as u32 {
            st.soldiers.push(Soldier {
                id: i,
                codename: String::from("x"),
                elite: false,
                combat: 1,
                stealth: 1,
                driving: 1,
                cut_pct: 10,
                model_hash: 0,
                look: Vec::new(),
                missions_done: 0,
                status: SoldierStatus::Available,
                elite_ops: 0,
                pending_heist_cut: 0,
            });
        }
        for s in 0..100 {
            assert_ne!(new_favour(&st, "Tito", None, s, 0).kind, FavourKind::Recruit);
        }
    }
}
