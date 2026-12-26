//! v1.0.0-beta.39: The Wire's news store. Stories are written when the syndicate's work makes the
//! news (jobs, busts, heists, arrests); the last `MAX_NEWS` are saved (`syndicate.news`) and shown
//! newest first, ahead of the standing stories from `debt_ceiling::build_news_headlines`.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ModState;

pub(crate) const STORE_NEWS: &str = "syndicate.news";
pub(crate) const MAX_NEWS: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewsEvent {
    pub(crate) tag: String,
    pub(crate) headline: String,
    pub(crate) body: String,
    /// Game minute it happened (the mod's clock).
    pub(crate) min: u64,
}

pub(crate) fn record(st: &mut ModState, tag: &str, headline: String, body: String) {
    let min = st.clock.minutes;
    st.news.insert(0, NewsEvent { tag: String::from(tag), headline, body, min });
    st.news.truncate(MAX_NEWS);
}

/// A regular squad job finished (`kind` = mission label, `place` = target label).
pub(crate) fn on_job(st: &mut ModState, kind: &str, place: &str, success: bool, jailed: usize, kia: usize) {
    let place = if place.is_empty() { "Leonida" } else { place };
    let (tag, headline, body) = if success {
        match kind {
            k if k.contains("Jewelry") => (
                "CRIME",
                format!("Jewelry store hit at {place}"),
                format!("Witnesses at {place} describe a fast, organized crew that was in and out before the first patrol car arrived. Police have no suspects."),
            ),
            k if k.contains("Gang") => (
                "GANGS",
                format!("Gang hideout cleared out in {place}"),
                format!("Residents near {place} reported heavy gunfire overnight. Police found the hideout empty and the stash gone. A turf war is feared."),
            ),
            k if k.contains("Convoy") => (
                "CRIME",
                format!("Armored truck robbed near {place}"),
                format!("An armored cash transport was stopped and emptied near {place}. The security company declined to say how much was taken."),
            ),
            k if k.contains("Ransom") => (
                "CRIME",
                format!("Kidnapping ends in quiet payout near {place}"),
                format!("A wealthy resident near {place} was released after a ransom was paid. The family is not cooperating with investigators."),
            ),
            _ => (
                "ECONOMY",
                format!("Offshore shipment vanishes off {place}"),
                String::from("Port officials confirm a high-value shipment never reached its buyers. Federal agencies are reviewing customs records."),
            ),
        }
    } else {
        let mut detail = String::new();
        if jailed > 0 {
            detail.push_str(&format!(" {jailed} suspect(s) were taken into custody."));
        }
        if kia > 0 {
            detail.push_str(&format!(" {kia} suspect(s) died at the scene."));
        }
        (
            "POLICE",
            format!("Police stop {} at {place}", kind.to_lowercase()),
            format!("Leonida PD says officers interrupted an attempted {} at {place}.{detail}", kind.to_lowercase()),
        )
    };
    record(st, tag, headline, body);
}

/// A high-risk operation finished (`op` = the op's label).
pub(crate) fn on_heist(st: &mut ModState, op: &str, success: bool) {
    if success {
        record(
            st,
            "BREAKING",
            format!("{op}: bold raid rattles the coast"),
            format!("Authorities are still piecing together what happened. Sources describe a large, well-equipped crew behind the {op}, gone before backup arrived."),
        );
    } else {
        record(
            st,
            "POLICE",
            format!("{op} attempt ends in a firefight"),
            String::from("A heavily armed crew was driven off by police and private security. Several suspects are believed to be wounded or in custody."),
        );
    }
}

/// One of the crew's elites was moved to the state pen.
pub(crate) fn on_elite_arrest(st: &mut ModState, name: &str) {
    record(
        st,
        "POLICE",
        String::from("Federal marshals move high-risk inmate to Leonida State Pen"),
        format!("An inmate known on the street as \"{name}\" was transferred to maximum security under heavy escort. No bail was set."),
    );
}

/// "3h ago" in game time.
pub(crate) fn ago(now: u64, then: u64) -> String {
    let d = now.saturating_sub(then);
    if d < 60 {
        format!("{}m ago", d.max(1))
    } else if d < 24 * 60 {
        format!("{}h ago", d / 60)
    } else {
        format!("{}d ago", d / (24 * 60))
    }
}

/// `tag\x1fheadline\x1fbody\x1fmin` records joined by `\x1e`.
pub(crate) fn encode(news: &[NewsEvent]) -> String {
    let clean = |s: &str| -> String { s.chars().map(|c| if c == '\x1e' || c == '\x1f' { ' ' } else { c }).collect() };
    let parts: Vec<String> = news
        .iter()
        .map(|n| format!("{}\x1f{}\x1f{}\x1f{}", clean(&n.tag), clean(&n.headline), clean(&n.body), n.min))
        .collect();
    parts.join("\x1e")
}

pub(crate) fn decode(raw: &str) -> Vec<NewsEvent> {
    raw.split('\x1e')
        .filter_map(|r| {
            let mut it = r.split('\x1f');
            let tag = String::from(it.next()?);
            let headline = String::from(it.next()?);
            let body = String::from(it.next()?);
            let min = it.next()?.parse::<u64>().ok()?;
            Some(NewsEvent { tag, headline, body, min })
        })
        .take(MAX_NEWS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_store_keeps_newest_30_and_round_trips() {
        let mut st = ModState::default();
        for i in 0..40u64 {
            st.clock.minutes = i * 60;
            on_job(&mut st, "Jewelry Heist", "Vice Beach Strip", i % 2 == 0, 1, 0);
        }
        on_heist(&mut st, "Reserve Bank Heist", true);
        on_elite_arrest(&mut st, "Sable-77");
        assert_eq!(st.news.len(), MAX_NEWS);
        assert!(st.news[0].headline.contains("State Pen"));
        assert!(st.news[1].headline.starts_with("Reserve Bank Heist"));
        assert!(st.news.iter().any(|n| n.headline == "Police stop jewelry heist at Vice Beach Strip"));
        let dec = decode(&encode(&st.news));
        assert_eq!(dec, st.news);
        assert_eq!(ago(200, 80), "2h ago");
        assert_eq!(ago(100, 100), "1m ago");
        assert_eq!(ago(3000, 0), "2d ago");
    }
}
