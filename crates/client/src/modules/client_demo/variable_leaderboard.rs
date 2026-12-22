use platform::clock::{Duration, Instant};

use proto::wire::{Reader, Writer};

use super::room::Sink;

pub const REQUEST: &str = "VariableLeaderboardReplaceSubscription";
const OVERLAY: i32 = 1;
const REVISION: i32 = 1;
const TILE: (i32, i32) = (5, 10);
const TOTAL: i32 = 23;
const CHUNK: i32 = 50;
const VARIABLES: [(&str, &str); 2] = [("21", "Points"), ("22", "Coins")];
const COLUMNS: [(i32, &str, i32); 4] = [(0, "Player", 3), (1, "Score", 0), (2, "Updated", 1), (4, "Level", 0)];
const NAMES: [&str; 8] = ["Brisa", "Coral", "Duna", "Eco", "Faro", "Gema", "Halo", "Iris"];
const FIGURES: [&str; 3] = [
    "hr-3090-45.hd-600-10.ch-665-92.lg-700-110.sh-725-62",
    "hr-515-33.hd-600-1.ch-635-70.lg-716-66.sh-735-68",
    "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62",
];
const MINUTE_MS: i64 = 60_000;
const PUSH_INTERVAL: Duration = Duration::from_secs(3);

fn snapshot(w: &mut Writer) {
    w.int(1).int(OVERLAY).int(REVISION).str("Top builders").str("Wired demo leaderboard");
    w.int(TILE.0).int(TILE.1).int(0).int(0).int(0).int(COLUMNS.len() as i32);
    for (kind, label, width) in COLUMNS {
        w.int(kind).str(label).int(width);
    }
    w.int(VARIABLES.len() as i32);
    for (id, name) in VARIABLES {
        w.str(id).str(name);
    }
    w.str(VARIABLES[0].0).int(0);
}

fn chunk(w: &mut Writer, variable: &str, index: i32, round: i32, now_ms: i64) {
    let first = index * CHUNK;
    let rows = (TOTAL - first).clamp(0, CHUNK);
    let factor = if variable == VARIABLES[1].0 { 7 } else { 113 };
    w.int(OVERLAY).int(REVISION).str(variable).int(index).int(TOTAL).int(rows);
    for i in first..first + rows {
        let name = format!("{}{}", NAMES[i as usize % NAMES.len()], i / NAMES.len() as i32 + 1);
        let value = ((TOTAL - i) * factor + round * (TOTAL - i)).to_string();
        let updated = if round > 0 { now_ms } else { now_ms - (i as i64 * 17 + 2) * MINUTE_MS };
        w.int(i + 1).int(100 + i).str(&name).str(FIGURES[i as usize % FIGURES.len()]).str(&value);
        w.long(updated - 86_400_000).long(updated).bool(true).str(&(i % 9 + 1).to_string()).bool(false);
    }
}

#[derive(Default)]
pub struct DemoVariableLeaderboard {
    subscribed: Option<(String, Vec<i32>)>,
    round: i32,
    pushed: Option<Instant>,
}

impl DemoVariableLeaderboard {
    pub fn handle(&mut self, out: &mut impl Sink, r: &mut Reader, shown: bool) -> Result<(), String> {
        let (overlay, _revision) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
        let variable = r.string().unwrap_or_default();
        let count = r.int().unwrap_or(0).max(0);
        let chunks: Vec<i32> = (0..count).filter_map(|_| r.int().ok()).collect();
        if overlay == 0 && chunks.is_empty() {
            self.subscribed = None;
            return if shown { out.send("VariableLeaderboardSnapshot", snapshot) } else { Ok(()) };
        }
        self.subscribed = Some((variable, chunks));
        self.pushed = Some(Instant::now());
        self.push(out)
    }

    fn push(&self, out: &mut impl Sink) -> Result<(), String> {
        let Some((variable, chunks)) = self.subscribed.as_ref() else { return Ok(()) };
        let now_ms = jiff::Timestamp::now().as_millisecond();
        for &index in chunks {
            out.send("VariableLeaderboardChunkUpdate", |w| chunk(w, variable, index, self.round, now_ms))?;
        }
        Ok(())
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        if self.subscribed.is_none() || self.pushed.is_none_or(|at| at.elapsed() < PUSH_INTERVAL) {
            return Ok(());
        }
        self.pushed = Some(Instant::now());
        self.round += 1;
        self.push(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{VariableLeaderboardChunkUpdate, VariableLeaderboardSnapshot};

    fn body(build: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        build(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn the_demo_board_parses_and_holds_every_rank() {
        let snapshot = VariableLeaderboardSnapshot::parse(&mut Reader::new(&body(snapshot))).unwrap().unwrap();
        assert_eq!((snapshot.descriptors[0].columns.len(), snapshot.descriptors[0].choices.len()), (4, 2));
        let update = VariableLeaderboardChunkUpdate::parse(&mut Reader::new(&body(|w| chunk(w, "21", 0, 0, 10_000_000)))).unwrap().unwrap();
        assert_eq!((update.total_count, update.rows.len(), update.rows[0].rank), (TOTAL, TOTAL as usize, 1));
    }
}
