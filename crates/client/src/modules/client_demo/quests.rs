use proto::messages::{QuestCancelled, QuestCompleted, QuestData, QuestList};

use super::room::Sink;

type DemoQuest = (&'static str, &'static str, i32);

const CAMPAIGNS: [(&str, &[DemoQuest]); 3] = [
    (
        "room_builder",
        &[
            ("PLACEITEM", "PLACE_ITEM", 1),
            ("ROTATEITEM", "ROTATE_ITEM", 3),
            ("PLACEFLOOR", "PLACE_FLOOR", 1),
            ("PLACEWALLPAPER", "PLACE_WALLPAPER", 1),
        ],
    ),
    ("identity", &[("CHANGEMOTTO", "CHANGE_MOTTO", 1), ("WEARBADGE", "WEAR_BADGE", 1)]),
    ("dec26_games", &[("1795686837869", "PLAY_GAME", 8)]),
];
const DUCKETS: i32 = 0;
const REWARD: i32 = 10;
const TICKS_PER_STEP: u32 = 10;

#[derive(Clone, Default)]
struct Progress {
    done: usize,
    steps: i32,
    accepted: bool,
}

#[derive(Clone, Default)]
pub struct DemoQuests {
    campaigns: [Progress; CAMPAIGNS.len()],
    ticks: u32,
}

fn id_of(campaign: usize, quest: usize) -> i32 {
    (campaign * 100 + quest + 1) as i32
}

impl DemoQuests {
    fn quest(&self, c: usize) -> QuestData {
        let (code, quests) = CAMPAIGNS[c];
        let p = &self.campaigns[c];
        let finished = p.done >= quests.len();
        let (loc, kind, total) = quests[p.done.min(quests.len() - 1)];
        QuestData {
            campaign_code: code.into(),
            completed_quests_in_campaign: p.done as i32,
            quest_count_in_campaign: quests.len() as i32,
            activity_point_type: DUCKETS,
            id: if finished { 0 } else { id_of(c, p.done) },
            accepted: p.accepted && !finished,
            kind: kind.into(),
            image_version: String::new(),
            reward_currency_amount: REWARD,
            localization_code: loc.into(),
            completed_steps: p.steps,
            total_steps: total,
            sort_order: c as i32,
            catalog_page_name: String::new(),
            chain_code: String::new(),
            easy: false,
            seasonal: false,
            seconds_left: 0,
        }
    }

    fn campaign_of(&self, id: i32) -> Option<usize> {
        (0..CAMPAIGNS.len()).find(|&c| self.quest(c).id == id && id > 0)
    }

    fn active(&self) -> Option<usize> {
        (0..CAMPAIGNS.len()).find(|&c| self.quest(c).accepted)
    }

    pub fn send_list(&self, out: &mut impl Sink) -> Result<(), String> {
        let list = QuestList { quests: (0..CAMPAIGNS.len()).map(|c| self.quest(c)).collect(), open_window: true };
        out.send("Quests", |w| list.write(w))
    }

    pub fn accept(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(c) = self.campaign_of(id) else { return Ok(()) };
        for p in &mut self.campaigns {
            p.accepted = false;
        }
        self.campaigns[c] = Progress { accepted: true, steps: 0, ..self.campaigns[c] };
        let q = self.quest(c);
        out.send("Quest", |w| q.write(w))?;
        self.send_list(out)
    }

    pub fn reject(&mut self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(c) = self.campaign_of(id) else { return Ok(()) };
        self.campaigns[c].accepted = false;
        self.campaigns[c].steps = 0;
        let cancelled = QuestCancelled { expired: false, quest: self.quest(c) };
        out.send("QuestCancelled", |w| cancelled.write(w))?;
        self.send_list(out)
    }

    pub fn open_tracker(&self, out: &mut impl Sink) -> Result<(), String> {
        let Some(c) = self.active() else { return Ok(()) };
        let q = self.quest(c);
        out.send("Quest", |w| q.write(w))
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        let Some(c) = self.active() else { return Ok(()) };
        self.ticks += 1;
        if !self.ticks.is_multiple_of(TICKS_PER_STEP) {
            return Ok(());
        }
        self.campaigns[c].steps += 1;
        let q = self.quest(c);
        if q.completed_steps < q.total_steps {
            return out.send("Quest", |w| q.write(w));
        }
        let quests = CAMPAIGNS[c].1.len();
        let p = &mut self.campaigns[c];
        p.done += 1;
        p.steps = 0;
        p.accepted = p.done < quests;
        let mut done = q;
        done.completed_quests_in_campaign = p.done as i32;
        let completed = QuestCompleted { quest: done, show_dialog: true };
        out.send("QuestCompleted", |w| completed.write(w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{parse_quest_completed, parse_quests};
    use proto::wire::{Reader, Writer};

    #[derive(Default)]
    struct Capture(Vec<(String, Vec<u8>)>);

    impl Sink for Capture {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
            let mut buf = Vec::new();
            let mut w = Writer::begin(&mut buf, 0);
            body(&mut w);
            w.finish();
            self.0.push((name.into(), buf[6..].to_vec()));
            Ok(())
        }
    }

    #[test]
    fn accepting_and_progressing_completes_the_quest() {
        let mut demo = DemoQuests::default();
        let mut out = Capture::default();
        demo.send_list(&mut out).unwrap();
        let list = parse_quests(&mut Reader::new(&out.0[0].1)).unwrap();
        assert_eq!(list.quests.len(), CAMPAIGNS.len());
        let first = list.quests[0].id;
        demo.accept(&mut out, first).unwrap();
        assert_eq!(out.0[1].0, "Quest");
        for _ in 0..TICKS_PER_STEP {
            demo.tick(&mut out).unwrap();
        }
        let (name, body) = out.0.last().unwrap();
        assert_eq!(name, "QuestCompleted");
        let done = parse_quest_completed(&mut Reader::new(body)).unwrap();
        assert_eq!((done.quest.id, done.quest.completed_quests_in_campaign), (first, 1));
        assert!(demo.quest(0).accepted);
    }
}
