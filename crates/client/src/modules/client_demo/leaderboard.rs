use proto::messages::{BadgeLeaderboardEntry, BadgeLeaderboardKind, BadgeLeaderboardResult, GetBadgeLeaderboard};
use proto::wire::Reader;

use super::room::Sink;

const OWN_ID: i32 = 1;
const OWN_NAME: &str = "Demo";
const OWN_FIGURE: &str = "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62";
const NAMES: [&str; 8] = ["Brisa", "Coral", "Duna", "Eco", "Faro", "Gema", "Halo", "Iris"];
const FIGURES: [&str; 4] = [
    "hr-3090-45.hd-600-10.ch-665-92.lg-700-110.sh-725-62",
    "hr-515-33.hd-600-1.ch-635-70.lg-716-66.sh-735-68",
    "hr-545-40.hd-600-10.ch-665-73.lg-695-73.sh-725-62",
    "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62",
];

fn total(kind: BadgeLeaderboardKind, rarity: i32) -> i32 {
    match kind {
        BadgeLeaderboardKind::AchievementLevel => 64,
        BadgeLeaderboardKind::BadgesByRarity => 6 + rarity.max(0) * 4,
        _ => 128,
    }
}

fn own_rank(kind: BadgeLeaderboardKind, rarity: i32) -> i32 {
    match kind {
        BadgeLeaderboardKind::AchievementLevel => 7,
        BadgeLeaderboardKind::BadgesByRarity if rarity >= 5 => -1,
        BadgeLeaderboardKind::BadgesByRarity => 3,
        _ => 42,
    }
}

fn score(top: i32, rank: i32) -> i32 {
    (top - rank * 3).max(1)
}

pub fn result(request: GetBadgeLeaderboard) -> BadgeLeaderboardResult {
    let total = total(request.kind, request.rarity);
    let top = total * 4;
    let own = own_rank(request.kind, request.rarity);
    let first = request.chunk * request.size + 1;
    let last = (first + request.size - 1).min(total);
    let entries = (first..=last)
        .map(|rank| {
            if rank == own {
                return BadgeLeaderboardEntry {
                    user_id: OWN_ID,
                    user_name: OWN_NAME.into(),
                    figure: OWN_FIGURE.into(),
                    rank,
                    score: score(top, rank),
                };
            }
            let i = rank as usize;
            BadgeLeaderboardEntry {
                user_id: 100 + rank,
                user_name: format!("{}{rank}", NAMES[i % NAMES.len()]),
                figure: FIGURES[i % FIGURES.len()].into(),
                rank,
                score: score(top, rank),
            }
        })
        .collect();
    let own_entry = Some(BadgeLeaderboardEntry {
        user_id: OWN_ID,
        user_name: OWN_NAME.into(),
        figure: OWN_FIGURE.into(),
        rank: own,
        score: if own > 0 { score(top, own) } else { 0 },
    });
    BadgeLeaderboardResult {
        kind: request.kind,
        rarity: request.rarity,
        page: request.chunk,
        size: request.size,
        total_entries: total,
        entries,
        own_entry,
    }
}

pub fn handle(out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
    let Ok(request) = GetBadgeLeaderboard::parse(r) else { return Ok(()) };
    let reply = result(request);
    out.send("BadgeLeaderboardResult", |w| reply.write(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_hold_the_requested_ranks_and_stop_at_the_total() {
        let request = GetBadgeLeaderboard { kind: BadgeLeaderboardKind::TotalBadges, rarity: -1, chunk: 2, size: 50 };
        let reply = result(request);
        assert_eq!((reply.total_entries, reply.entries.len()), (128, 28));
        assert_eq!(reply.entries.first().map(|e| e.rank), Some(101));
        let first = result(GetBadgeLeaderboard { chunk: 0, ..request });
        assert_eq!(first.entries.iter().find(|e| e.rank == 42).map(|e| e.user_id), Some(OWN_ID));
    }
}
