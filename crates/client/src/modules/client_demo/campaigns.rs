use proto::messages::{
    AchievementResolutionCompleted, AchievementResolutionProgress, AchievementResolutions, CalendarDoorOpened, CampaignCalendar,
    CatalogOffer, CatalogProduct, CompetitionEntrySubmitResult, CompetitionVotingInfo, EntryResult, GetResolutionAchievements,
    NotificationDialog, OpenCalendarDoor, QuestData, ResolutionAchievement, SeasonalCalendarDailyOffer, VotingResult,
    write_seasonal_quests,
};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 8] = [
    "GetResolutionAchievements",
    "ResetResolutionAchievement",
    "GetSeasonalQuestsOnly",
    "GetSeasonalCalendarDaily",
    "OpenCampaignCalendarDoor",
    "OpenCampaignCalendarDoorAsStaff",
    "SubmitRoomToCompetition",
    "VoteForRoom",
];

const SEASON: &str = "xmas2013";
const SEASON_DAYS: i32 = 12;
const UNFINISHED_DAYS: [i32; 3] = [4, 11, 12];
const DAY_SECONDS: i32 = 86_400;
const GOAL: &str = "africaJungle";
const PRODUCTS: [(&str, &str); 3] = [("LT_throne", "throne"), ("DEV rclr_sofa", "rclr_sofa"), ("Ecotron Moon Lamp", "ecotron_moon")];
const DOOR_IMAGE: &str = "reception/vote_placeholder.png";
const CALENDAR_LINK: &str = "event:openView/calendar";
const PAGE: i32 = 1;
const OFFER: i32 = 1;
const CHAIR: i32 = 18;

pub struct DemoCampaigns {
    resolution: Option<i32>,
    votes: i32,
}

impl Default for DemoCampaigns {
    fn default() -> Self {
        Self { resolution: None, votes: 3 }
    }
}

fn season() -> Vec<QuestData> {
    let quest = |day: i32| QuestData {
        campaign_code: format!("{SEASON}_{day}"),
        completed_quests_in_campaign: i32::from(!UNFINISHED_DAYS.contains(&day)),
        quest_count_in_campaign: 1,
        id: if UNFINISHED_DAYS.contains(&day) { 900 + day } else { 0 },
        kind: "FIND_STUFF".into(),
        reward_currency_amount: 5,
        localization_code: "FINDSTUFF".into(),
        total_steps: 1,
        sort_order: day,
        chain_code: day.to_string(),
        seasonal: true,
        seconds_left: DAY_SECONDS,
        ..QuestData::default()
    };
    (1..=SEASON_DAYS).map(quest).collect()
}

fn daily_offer() -> SeasonalCalendarDailyOffer {
    let product = CatalogProduct { kind: "s".into(), class_id: CHAIR, extra: String::new(), count: 1, limited: None };
    let offer = CatalogOffer {
        id: OFFER,
        localization: PRODUCTS[0].0.into(),
        rent: false,
        credits: 0,
        points: 5,
        points_type: 1,
        silver: 0,
        giftable: false,
        products: vec![product],
        club_level: 0,
        bundle_allowed: false,
        preview_image: String::new(),
    };
    SeasonalCalendarDailyOffer { page_id: PAGE, offer }
}

fn offered(furni_id: i32) -> AchievementResolutions {
    let achievement = |id: i32, badge: &str, level: i32, state: i32| ResolutionAchievement {
        id,
        level,
        badge_id: format!("ACH_{badge}{}", level + 1),
        required_level: level + 1,
        state,
    };
    let achievements = vec![
        achievement(1, "Login", 4, 0),
        achievement(5, "RoomEntry", 2, 0),
        achievement(7, "RespectGiven", 1, 2),
        achievement(10, "RoomDecoFurniCount", 2, 0),
        achievement(13, "BattleBallPlayer", 0, 0),
        achievement(2, "Motto", 1, 1),
    ];
    AchievementResolutions { furni_id, achievements, seconds_left: 5 * DAY_SECONDS }
}

fn progress(furni_id: i32, achievement_id: i32) -> AchievementResolutionProgress {
    let badge = offered(furni_id).achievements.into_iter().find(|achievement| achievement.id == achievement_id);
    AchievementResolutionProgress {
        furni_id,
        achievement_id,
        badge_code: badge.map(|achievement| achievement.badge_id).unwrap_or_default(),
        progress: 41,
        total: 65,
        seconds_left: 5 * DAY_SECONDS,
    }
}

fn entry(out: &mut impl Sink, result: EntryResult) -> Result<(), String> {
    let furnis = |names: &[&str]| -> Vec<String> { names.iter().map(|name| name.to_string()).collect() };
    let needs = result == EntryResult::PrerequisitesNotMet;
    let result = CompetitionEntrySubmitResult {
        goal_id: 1,
        goal_code: GOAL.into(),
        result,
        required_furnis: if needs { furnis(&["throne", "chair_plasty*2", "table_plasto_square*3"]) } else { Vec::new() },
        missing_furnis: if needs { furnis(&["throne"]) } else { Vec::new() },
    };
    out.send("CompetitionEntrySubmitResult", |w| result.write(w))
}

impl DemoCampaigns {
    pub fn send_login(&self, out: &mut impl Sink) -> Result<(), String> {
        let calendar =
            CampaignCalendar { name: "demo".into(), image: String::new(), current_day: 4, days: 24, opened: vec![0, 2], missed: vec![1] };
        out.send("CampaignCalendarData", |w| calendar.write(w))
    }

    fn vote(&self, out: &mut impl Sink) -> Result<(), String> {
        let info = CompetitionVotingInfo { goal_id: 1, goal_code: GOAL.into(), result: VotingResult::Allowed, votes_left: self.votes };
        out.send("CompetitionVotingInfo", |w| info.write(w))
    }

    fn resolution(&mut self, out: &mut impl Sink, request: GetResolutionAchievements) -> Result<(), String> {
        self.resolution = request.achievement_id.or(self.resolution);
        match self.resolution {
            Some(achievement) => out.send("AchievementResolutionProgress", |w| progress(request.furni_id, achievement).write(w)),
            None => out.send("AchievementResolutions", |w| offered(request.furni_id).write(w)),
        }
    }

    fn open_door(out: &mut impl Sink, door: &OpenCalendarDoor) -> Result<(), String> {
        let (product, class) = PRODUCTS[door.day.unsigned_abs() as usize % PRODUCTS.len()];
        let image = if door.day % 2 == 0 { "" } else { DOOR_IMAGE };
        let opened = CalendarDoorOpened { opened: true, product: product.into(), image: image.into(), furni_class: class.into() };
        out.send("CampaignCalendarDoorOpened", |w| opened.write(w))
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let malformed = |e: proto::wire::WireError| format!("{name}: {e}");
        match name {
            "GetResolutionAchievements" => self.resolution(out, GetResolutionAchievements::parse(r).map_err(malformed)?),
            "ResetResolutionAchievement" => {
                self.resolution = None;
                Ok(())
            }
            "GetSeasonalQuestsOnly" => out.send("SeasonalQuests", |w| write_seasonal_quests(w, &season())),
            "GetSeasonalCalendarDaily" => out.send("SeasonalCalendarDailyOffer", |w| daily_offer().write(w)),
            "SubmitRoomToCompetition" => {
                r.string().map_err(malformed)?;
                match r.int().map_err(malformed)? {
                    1 => entry(out, EntryResult::AskForSubmit),
                    2 => entry(out, EntryResult::AskForConfirm),
                    3 => entry(out, EntryResult::Submitted),
                    _ => Ok(()),
                }
            }
            "VoteForRoom" => {
                self.votes = (self.votes - 1).max(0);
                self.vote(out)
            }
            _ => Self::open_door(out, &OpenCalendarDoor::parse(r).map_err(malformed)?),
        }
    }

    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        match text.trim() {
            ":resolution" => self.resolution(out, GetResolutionAchievements { furni_id: 1, achievement_id: None })?,
            ":resolved" => {
                let completed =
                    AchievementResolutionCompleted { furni_class: "ach_resolution_test".into(), badge_code: "ACH_Login5".into() };
                out.send("AchievementResolutionCompleted", |w| completed.write(w))?;
            }
            ":competition" => entry(out, EntryResult::AskForAcceptRules)?,
            ":competition furni" => entry(out, EntryResult::PrerequisitesNotMet)?,
            ":competition door" => entry(out, EntryResult::DoorNotOpen)?,
            ":vote" => self.vote(out)?,
            ":vote perk" => {
                let info = CompetitionVotingInfo { goal_id: 1, goal_code: GOAL.into(), result: VotingResult::PerkMissing, votes_left: 0 };
                out.send("CompetitionVotingInfo", |w| info.write(w))?;
            }
            ":broadcast" => out.send("Broadcast", |w| {
                w.str("This is an invented message for everybody in the demo hotel.");
            })?,
            ":broadcast link" => {
                let dialog = NotificationDialog {
                    kind: "cfh.created".into(),
                    parameters: vec![
                        ("message".into(), "The link of this invented notice opens the campaign calendar.".into()),
                        ("linkUrl".into(), CALENDAR_LINK.into()),
                    ],
                };
                out.send("NotificationDialog", |w| dialog.write(w))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
