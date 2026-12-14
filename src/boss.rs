//! v0.3.15: the boss talks too. Jason or Lucia (whoever the player is) answers crew requests in a
//! speech bubble before the crew member reacts, and says a word at a few other moments (asking the
//! driver for news, boarding, taking the wheel, the bail-out jump). Lines fit each character:
//! Jason dry and protective, Lucia quick, warm to her people and sharp with everyone else. Same
//! shared speech renderer as the drivers (`talk::say`), off with Crew speech.

use viper::speech::{Mode, Priority};
use viper::Game;

use crate::favours::FavourKind;
use crate::mix64;
use crate::talk::{self, Talk};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BossMoment {
    Yes(FavourKind),
    No(FavourKind),
    AskNews,
    BoardRide,
    TakeWheel,
    NoLanding,
    Jump,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Who {
    Jason,
    Lucia,
}

impl Who {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Who::Jason => "Jason",
            Who::Lucia => "Lucia",
        }
    }
}

/// Who the player is (the story's two leads; anyone else says nothing).
pub(crate) fn who(g: &Game<'_>) -> Option<Who> {
    let m = g.player().ok()?.model().ok()?;
    if m == crate::JASON_MODEL {
        Some(Who::Jason)
    } else if m == crate::LUCIA_MODEL {
        Some(Who::Lucia)
    } else {
        None
    }
}

pub(crate) fn lines(who: Who, m: BossMoment) -> &'static [&'static str] {
    use BossMoment as B;
    use FavourKind as K;
    match (who, m) {
        (Who::Jason, B::Yes(K::Recruit)) => &["Bring him by. If he's like you, he's in.", "Fine. He screws up, that's on you."],
        (Who::Jason, B::Yes(K::Bail)) => &["Get him out. Tell him to keep his head down.", "Done. Nobody of ours sits in a cell."],
        (Who::Jason, B::Yes(K::Surgery)) => &["Your mom gets the surgery. End of story.", "Pay it. Family comes first."],
        (Who::Jason, B::Yes(K::Funeral)) => &["Give him a proper send-off.", "Sorry for your loss. It's covered."],
        (Who::Jason, B::Yes(K::Rent)) => &["Your sister stays put. I'll handle it.", "Covered. Tell her to breathe."],
        (Who::Jason, B::Yes(K::Lawyer)) => &["Get him a real lawyer. Not some kid.", "Paid. Tell your brother to say nothing."],
        (Who::Jason, B::Yes(K::GarageDebt)) => &["Clear the shop bill. Nobody touches our wheels.", "Paid. Go get your ride back."],
        (Who::Jason, B::Yes(K::TrackEntry)) => &["Fronted. Just make sure you win.", "You're in. Don't embarrass us out there."],
        (Who::Jason, B::Yes(K::HarborSlip)) => &["Keep the dock quiet. It's covered.", "Paid. Keep our boats off the ledger."],
        (Who::Jason, B::Yes(K::FamilyBusiness)) => &["Nobody shakes down our people. Covered.", "Shop's safe. Tell your uncle we got him."],
        (Who::Jason, B::No(K::Recruit)) => &["We're not taking on cousins right now.", "Not now. Tell him to wait."],
        (Who::Jason, B::No(_)) => &["Not this time.", "Can't do it. Money's tight.", "No. You'll figure it out."],
        (Who::Jason, B::AskNews) => &["So. What's new?", "Talk to me. What've you heard?", "Anything I should know?"],
        (Who::Jason, B::BoardRide) => &["Let's move.", "Drive.", "Go. I'll tell you if I see trouble."],
        (Who::Jason, B::TakeWheel) => &["Slide over. I got this.", "I'll drive."],
        (Who::Jason, B::NoLanding) => &["Then get us up high.", "Guess we're jumping."],
        (Who::Jason, B::Jump) => &["See you on the ground.", "Here goes nothing."],
        (Who::Lucia, B::Yes(K::Recruit)) => &["Bring him. But he answers to me.", "If he's family, he's in. Don't make me regret it."],
        (Who::Lucia, B::Yes(K::Bail)) => &["I know what a cell feels like. Get him out.", "Bail's on me. Tell him he owes us."],
        (Who::Lucia, B::Yes(K::Surgery)) => &["Your mom comes first. Always.", "Pay it. Tell her I said get well soon."],
        (Who::Lucia, B::Yes(K::Funeral)) => &["Bury him right. Flowers, everything.", "Lo siento. It's handled."],
        (Who::Lucia, B::Yes(K::Rent)) => &["Nobody's putting your sister on the street.", "Done. Landlords, I swear."],
        (Who::Lucia, B::Yes(K::Lawyer)) => &["No public defender. Get him the best.", "Paid. And tell him to keep his mouth shut."],
        (Who::Lucia, B::Yes(K::GarageDebt)) => &["Go grab your keys. Bill's handled.", "Nobody strips our crew's cars. Paid."],
        (Who::Lucia, B::Yes(K::TrackEntry)) => &["Go smoke 'em! Buy-in's on me.", "Paid. Bring home the trophy!"],
        (Who::Lucia, B::Yes(K::HarborSlip)) => &["Dockmaster's paid. Keep the slip open.", "Covered. Smooth water from here."],
        (Who::Lucia, B::Yes(K::FamilyBusiness)) => &["Touch one of ours and we shut 'em down.", "Shop's ours to protect now. Paid."],
        (Who::Lucia, B::No(K::Recruit)) => &["We don't need more mouths right now.", "Not yet. Tell him to be patient."],
        (Who::Lucia, B::No(_)) => &["Not now, okay? I can't.", "Sorry. We're stretched thin.", "No. Maybe next time."],
        (Who::Lucia, B::AskNews) => &["Okay, spill. What's going on?", "Talk to me. What's the word?", "Anything I should know about?"],
        (Who::Lucia, B::BoardRide) => &["Vámonos.", "Let's go, let's go.", "Drive. I'll tell you where."],
        (Who::Lucia, B::TakeWheel) => &["Move over, I'm driving.", "My turn. Out."],
        (Who::Lucia, B::NoLanding) => &["Seriously? Okay. Up we go.", "You better have parachutes."],
        (Who::Lucia, B::Jump) => &["Don't look down. Don't look down.", "See you down there!"],
    }
}

/// The player says a line for `m` (a bubble over their head in Jason's or Lucia's distinct colour).
pub(crate) fn say(g: &Game<'_>, talk: &mut Talk, on: bool, m: BossMoment, seed: u64) -> bool {
    let Some(w) = who(g) else { return false };
    let Ok(me) = g.player() else { return false };
    let pool = lines(w, m);
    let line = pool[(mix64(seed ^ 0xB055) % pool.len() as u64) as usize];
    let role = match w {
        Who::Jason => talk::SpeakerRole::Jason,
        Who::Lucia => talk::SpeakerRole::Lucia,
    };
    talk::say_role(g, talk, on, &me, w.name(), line, role, Priority::High, Mode::Auto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_moment_has_short_lines_for_both() {
        let moments = [
            BossMoment::AskNews,
            BossMoment::BoardRide,
            BossMoment::TakeWheel,
            BossMoment::NoLanding,
            BossMoment::Jump,
        ];
        for w in [Who::Jason, Who::Lucia] {
            let all = FavourKind::ALL.iter().flat_map(|k| [BossMoment::Yes(*k), BossMoment::No(*k)]).chain(moments);
            for m in all {
                let l = lines(w, m);
                assert!(!l.is_empty(), "{w:?} {m:?}");
                assert!(l.iter().all(|s| s.len() <= 60), "{w:?} {m:?}: a bubble line under 60 chars");
            }
        }
        // Different people, different words.
        assert_ne!(lines(Who::Jason, BossMoment::Yes(FavourKind::Bail)), lines(Who::Lucia, BossMoment::Yes(FavourKind::Bail)));
    }
}
