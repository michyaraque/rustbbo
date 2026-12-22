mod days;
mod shade;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{CalendarDoorOpened, CampaignCalendar, OpenCalendarDoor, OpenCalendarDoorAsStaff};
use proto::wire::{Reader, WireResult};

use self::view::{CalendarView, Click, Picture};
use crate::host::{Boot, Client, Ctx, Event, Frame};

const LINK: &str = "openView/calendar";
const RECEIVED_KEY: &str = "campaign.calendar.heading.product.received";
const NO_DAY: i32 = -1;
const MSECS: f64 = 1000.0;

#[derive(Default)]
pub struct Campaigns {
    calendar: Option<CampaignCalendar>,
    view: Option<CalendarView>,
    pending_day: Option<i32>,
}

impl ModuleDef<Client> for Campaigns {
    const MANIFEST: Manifest = Manifest::new("game_campaign")
        .views(views::VIEWS)
        .describe("Campaign calendar with a present behind each door")
        .autoload(42)
        .layer(150)
        .packets(&["CampaignCalendarData", "CampaignCalendarDoorOpened"]);
}

fn picture(boot: &Boot, door: &CalendarDoorOpened) -> Option<Picture> {
    if !door.image.is_empty() {
        return Some(Picture::Image(format!("${{image.library.url}}{}", door.image)));
    }
    let furnidata = &boot.gamedata.furnidata;
    let furni = furnidata.find_floor(&door.furni_class).or_else(|| furnidata.find_wall(&door.furni_class))?;
    Some(Picture::Furni(furni.classname.to_string()))
}

impl Campaigns {
    fn show(&mut self, ctx: &mut Ctx) {
        let (None, Some(calendar)) = (self.view.as_ref(), self.calendar.as_ref()) else { return };
        self.view = CalendarView::open(ctx.state, calendar);
        self.select(ctx, calendar.current_day);
    }

    fn select(&mut self, ctx: &Ctx, day: i32) {
        if let (Some(view), Some(calendar), Some(boot)) = (self.view.as_mut(), self.calendar.as_ref(), ctx.state.boot.as_ref()) {
            view.select(&boot.gamedata.texts, calendar, day);
        }
    }

    fn door(&mut self, day: i32) -> Option<OpenCalendarDoor> {
        self.pending_day = Some(day);
        self.calendar.as_ref().map(|calendar| OpenCalendarDoor { campaign: calendar.name.clone(), day })
    }

    fn door_opened(&mut self, ctx: &Ctx, door: &CalendarDoorOpened) {
        let Some(boot) = ctx.state.boot.as_ref().filter(|_| door.opened) else { return };
        let (Some(product), Some(view), Some(calendar)) =
            (boot.content.products.name(&door.product), self.view.as_mut(), self.calendar.as_mut())
        else {
            return;
        };
        calendar.opened.push(self.pending_day.take().unwrap_or(NO_DAY));
        if door.image.is_empty() && door.furni_class.is_empty() {
            return;
        }
        view.receive(boot.gamedata.texts.get(RECEIVED_KEY).unwrap_or_default(), product, picture(boot, door));
    }

    fn receive(&mut self, ctx: &Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "CampaignCalendarData" => self.calendar = Some(CampaignCalendar::parse(r)?),
            _ => self.door_opened(ctx, &CalendarDoorOpened::parse(r)?),
        }
        Ok(())
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref() else { return };
        let selected = view.selected();
        let Some(click) = view.press(ctx.state, x, y) else { return };
        match click {
            Click::Close => {
                if let Some(mut view) = self.view.take() {
                    view.close(ctx.state);
                }
            }
            Click::Back => self.select(ctx, selected - 1),
            Click::Forward => self.select(ctx, selected + 1),
            Click::Day(day) if day != selected => self.select(ctx, day),
            Click::Day(day) => {
                if let Some(door) = self.door(day) {
                    ctx.post(&door);
                }
            }
            Click::Force => {
                if let Some(door) = self.door(selected) {
                    ctx.post(&OpenCalendarDoorAsStaff(door));
                }
            }
        }
    }
}

impl Module<Client> for Campaigns {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ClientLink(ref link) if link.split('/').take(2).eq(LINK.split('/')) => self.show(ctx),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Hover { x, y } => {
                if let Some(view) = self.view.as_mut() {
                    view.hover(x as i32, y as i32);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(view) = self.view.as_mut() else { return };
        view.update(f64::from(dt) * MSECS);
        if view.needs_resize(ctx.state) {
            view.follow_desktop(ctx.state);
            let selected = view.selected();
            self.select(ctx, selected);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(view) = self.view.as_mut() {
            view.draw(ctx.state, frame);
        }
    }
}
