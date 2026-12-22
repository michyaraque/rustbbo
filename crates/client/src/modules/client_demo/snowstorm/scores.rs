use proto::messages::games::*;
use proto::wire::{Reader, Writer};

use super::super::room::Sink;
use super::lobby::GUESTS;
use super::{OWN_USER, Sent};

pub(super) fn write_offers(w: &mut Writer) {
    let packs = [("GET_SNOWWAR_TOKENS", 2), ("GET_SNOWWAR_TOKENS2", 15), ("GET_SNOWWAR_TOKENS3", 40)];
    w.int(packs.len() as i32);
    for (index, (pack, credits)) in packs.into_iter().enumerate() {
        GameTokenOffer { offer_id: 700 + index as i32, localization_id: pack.into(), credits, ..Default::default() }.write(w);
    }
}

pub(super) fn send_scores(out: &mut impl Sink, name: &str, r: &mut Reader) -> Sent {
    let is_weekly = name.contains("Weekly");
    let is_group = name.contains("Group");
    let mut next = || r.int().unwrap_or(0);
    let game_type = next();
    let offset = if is_weekly { next() } else { 0 };
    let first = next().max(1);
    let total = 64;
    let entry = |rank: i32| ScoreEntry {
        owner_id: if rank == 12 { OWN_USER } else { 2000 + rank },
        score: (total + 1 - rank) * 25,
        rank,
        name: if is_group { format!("Snow club {rank}") } else { format!("Player {rank}") },
        figure: if is_group { "b05114s06114".into() } else { GUESTS[rank as usize % GUESTS.len()].2.into() },
        gender: if is_group { "g" } else { "M" }.into(),
    };
    let mut entries: Vec<ScoreEntry> = (first..=(first + 49).min(total)).map(entry).collect();
    if is_group || !name.contains("Friends") {
        entries.push(entry(12));
    }
    let scores = ScoreList { entries, total, game_type };
    let week = ScoreWeek { year: 2030, week: 20 - offset, maximum_offset: 3, current_offset: offset, minutes_until_reset: 4000 };
    let favourite_group = OWN_USER;
    match name {
        "Game2GetFriendsLeaderboard" => out.send("Game2FriendsLeaderboard", |w| scores.write(w)),
        "Game2GetTotalLeaderboard" => out.send("Game2TotalLeaderboard", |w| scores.write(w)),
        "Game2GetTotalGroupLeaderboard" => out.send("Game2TotalGroupLeaderboard", |w| GroupScoreList { scores, favourite_group }.write(w)),
        "Game2GetWeeklyFriendsLeaderboard" => out.send("Game2WeeklyFriendsLeaderboard", |w| WeeklyScoreList { week, scores }.write(w)),
        "Game2GetWeeklyLeaderboard" => out.send("Game2WeeklyLeaderboard", |w| WeeklyScoreList { week, scores }.write(w)),
        _ => {
            let groups = GroupScoreList { scores, favourite_group };
            out.send("Game2WeeklyGroupLeaderboard", |w| WeeklyGroupScoreList { week, groups }.write(w))
        }
    }
}
