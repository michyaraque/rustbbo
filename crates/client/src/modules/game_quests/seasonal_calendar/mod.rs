mod arrow;
mod calendar;
mod days;
mod promo;
mod strip;
mod teaser;
mod views;

use framework::{Manifest, Module, ModuleDef};
use jiff::ZonedDateTime;
use proto::messages::{
    GetSeasonalCalendarDaily, GetSeasonalQuestsOnly, QuestData, SeasonalCalendarDailyOffer, parse_quest_completed, parse_seasonal_quests,
};
use proto::wire::{Reader, WireResult};

use self::calendar::Calendar;
use self::promo::BUY;
use super::locale::Locale;
use super::{CALENDAR_ENABLED, QuestsEvent};
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::panel::{self, Drag};

const DATE_CHECK_SECONDS: f64 = 300.0;
const MSECS: f64 = 1000.0;

struct DateCheck {
    day: i8,
    next: f64,
}

impl DateCheck {
    fn new(day: i8, now: f64) -> Self {
        Self { day, next: now + DATE_CHECK_SECONDS }
    }

    fn day_changed(&mut self, now: f64, today: impl FnOnce() -> i8) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + DATE_CHECK_SECONDS;
        let today = today();
        std::mem::replace(&mut self.day, today) != today
    }
}

fn today() -> i8 {
    ZonedDateTime::now().day()
}

#[derive(Default)]
pub struct SeasonalCalendar {
    calendar: Option<Calendar>,
    drag: Drag,
    date: Option<DateCheck>,
    greeted: bool,
    opening: bool,
}

impl ModuleDef<Client> for SeasonalCalendar {
    const MANIFEST: Manifest = Manifest::new("game_quests_seasonal_calendar")
        .views(views::VIEWS)
        .describe("Seasonal quest calendar with its featured furni and the rare teasers")
        .deps(&["game_quests"])
        .autoload(42)
        .layer(110)
        .packets(&["SeasonalQuests", "QuestCompleted", "SeasonalCalendarDailyOffer", "CatalogPublished"]);
}

impl SeasonalCalendar {
    fn shown(&mut self) -> Option<&mut Calendar> {
        self.calendar.as_mut().filter(|calendar| calendar.window.visible)
    }

    fn close(&mut self) {
        if let Some(calendar) = self.calendar.as_mut() {
            calendar.window.visible = false;
        }
    }

    fn request(&mut self, ctx: &mut Ctx) {
        self.opening = true;
        ctx.post(&GetSeasonalQuestsOnly);
    }

    fn show(&mut self, ctx: &mut Ctx, mut quests: Vec<QuestData>) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let opening = std::mem::take(&mut self.opening);
        if self.calendar.is_none() && opening {
            self.calendar = Calendar::open(ctx.state);
            if self.calendar.is_some() {
                self.date = Some(DateCheck::new(today(), ctx.time()));
                ctx.post(&GetSeasonalCalendarDaily);
            }
        }
        let Some(calendar) = self.calendar.as_mut() else { return };
        let locale = Locale::new(&boot.gamedata);
        quests.retain(|quest| locale.is_seasonal(quest));
        quests.sort_by_key(|quest| quest.sort_order);
        calendar.receive(quests, &boot.gamedata);
        if opening {
            calendar.window.visible = true;
            ctx.state.ui.activate(calendar.window.id());
        }
    }

    fn toggle(&mut self, ctx: &mut Ctx) {
        match self.shown().map(|calendar| calendar.window.id()) {
            Some(id) if ctx.state.ui.hidden_by_others(id) => ctx.state.ui.activate(id),
            Some(_) => self.close(),
            None => self.request(ctx),
        }
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "SeasonalQuests" => {
                let quests = parse_seasonal_quests(r)?;
                self.show(ctx, quests);
            }
            "QuestCompleted" => {
                let quest = parse_quest_completed(r)?.quest;
                if ctx.state.boot.as_ref().is_some_and(|boot| Locale::new(&boot.gamedata).is_seasonal(&quest)) {
                    ctx.post(&GetSeasonalQuestsOnly);
                }
            }
            "SeasonalCalendarDailyOffer" => {
                let offer = SeasonalCalendarDailyOffer::parse(r)?;
                if let (Some(calendar), Some(boot)) = (self.calendar.as_mut(), ctx.state.boot.as_ref()) {
                    calendar.receive_offer(boot, &offer);
                }
            }
            _ if self.calendar.is_some() => ctx.post(&GetSeasonalCalendarDaily),
            _ => {}
        }
        Ok(())
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(calendar) = self.shown() else { return };
        let Some(path) = panel::clicked(&calendar.window, &ctx.state.ui, x, y) else { return };
        if panel::is_close(&path) {
            calendar.window.visible = false;
        } else if panel::has(&path, BUY) {
            if let Some((page_id, offer_id)) = calendar.promo.page_and_offer() {
                ctx.emit(Event::OpenCatalogPageById { page_id, offer_id });
            }
        } else if let Some(page) = calendar.teaser.page_at(&path) {
            ctx.emit(Event::OpenCatalogPage(page.to_owned()));
        } else if let Some(quest) = calendar.quest_at(&path) {
            ctx.emit(Event::Quests(QuestsEvent::ShowDetails(Box::new(quest.clone()))));
        }
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some(calendar) = self.calendar.as_mut().filter(|calendar| calendar.window.visible) else { return };
        if self.drag.press(&calendar.window, &ctx.state.ui, x, y)
            && let Some(path) = calendar.window.hit(x, y)
        {
            calendar.press(&path);
        }
    }

    fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some(calendar) = self.calendar.as_mut().filter(|calendar| calendar.window.visible) else { return };
        self.drag.hover(&mut calendar.window, x, y);
        let path = calendar.window.accepts(&ctx.state.ui, x, y).then(|| calendar.window.hit(x, y)).flatten().unwrap_or_default();
        calendar.hover(&path);
    }
}

impl Module<Client> for SeasonalCalendar {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Quests(QuestsEvent::ToggleCalendar) => self.toggle(ctx),
            Event::Quests(QuestsEvent::CloseCalendar) | Event::RoomLeft => self.close(),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Release { .. } => {
                self.drag.release();
                if let Some(calendar) = self.shown() {
                    calendar.release();
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if !self.greeted && ctx.state.hotel.first_login_of_day {
            let Some(boot) = ctx.state.boot.as_ref() else { return };
            self.greeted = true;
            if boot.gamedata.variables.boolean(CALENDAR_ENABLED) {
                self.request(ctx);
            }
        }
        let now = ctx.time();
        if self.date.as_mut().is_some_and(|date| date.day_changed(now, today)) {
            ctx.post(&GetSeasonalQuestsOnly);
        }
        if let Some(calendar) = self.shown() {
            calendar.update(ctx.state, f64::from(dt) * MSECS);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(calendar) = self.shown() {
            calendar.draw(ctx.state, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_day_is_noticed_at_the_next_check() {
        let mut date = DateCheck::new(4, 0.0);
        assert!(!date.day_changed(10.0, || 5));
        assert!(date.day_changed(300.0, || 5));
        assert!(!date.day_changed(600.0, || 5));
    }
}
