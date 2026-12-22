mod animator;
mod emotion;
mod logic;
mod random;

use proto::messages::{GetRecyclerStatus, RecycleItems, RecyclerFinished, RecyclerStatus};
use render::Quad;
use ui::layout::Node;
use ui::skin::State as Look;
use ui::window::Window;

use self::animator::{Animator, Temper, Tick};
use self::emotion::Emotions;
pub use self::logic::System;
use self::logic::{Ending, Logic};
use self::random::Random;
use crate::content::localization::fill;
use crate::host::{AlertKind, Ctx, Event, Placement, State};
use crate::imaging::furni_image::{FurniImages, item_class};
use crate::imaging::image_box;
use crate::imaging::turning::Turning;
use crate::modules::game_catalog::product::alert;
use crate::session::recycler::{RecycledItem, RecyclerEvent};
use crate::session::wallet::DUCKETS;

pub const WIDGET: &str = "recyclerWidget";
const VIEW: &str = "recycler_widget";
const MACHINE: &str = "recycle_machine";
const ARROW: &str = "pointer_arrow";
const BUTTON: &str = "recycler_recycle";
const ABORT: &str = "abort_region";
const PAT: &str = "pat_frank_btn";
const DISABLED: &str = "disabled_border";
const EMOTION_TEMPLATE: &str = "emoji_2_template";
const SLOT_ASSET: &str = "ctlg_recycler_slot_bg";
const SLOT: &str = "slot_";
const SLOT_COUNT: &str = "recycler.number_of_slots";
const DUCKET_COST: &str = "recycler.ducket_cost";
const TIMEOUT: &str = "recycler.timeout_seconds";
const DEFAULT_SLOTS: usize = 5;
const DEFAULT_TIMEOUT: i32 = 10;
const RESET_TIMER: &str = "wf_act_reset_timers";
const ABORT_RESET_MS: f64 = 650.0;
const DONE_RESET_MS: f64 = 1000.0;
const COUNT_INTERVAL: f64 = 1.0;
const NOTICE: &str = "${generic.alert.title}";

struct Icon {
    slot: String,
    quads: Vec<Quad>,
}

pub struct Recycler {
    logic: Logic,
    animator: Animator,
    random: Random,
    emotions: Emotions,
    emotion: Node,
    machine_at: (i32, i32),
    arrow: Turning,
    icons: Vec<Icon>,
    furni: FurniImages,
    reset_at: Option<f64>,
    counted_at: Option<f64>,
    in_room: bool,
}

fn number(state: &State, key: &str, default: i32) -> i32 {
    let value = state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(key));
    value.and_then(|value| value.trim().parse().ok()).unwrap_or(default)
}

fn slot_at(path: &[String]) -> Option<usize> {
    let name = path.iter().rev().find(|name| name.starts_with(SLOT) && name.ends_with(|end: char| end.is_ascii_digit()))?;
    name.chars().last()?.to_digit(10)?.checked_sub(1).map(|slot| slot as usize)
}

fn notice(ctx: &mut Ctx, text: &str) {
    ctx.emit(alert(AlertKind::Alert, NOTICE, text));
}

fn image_slot(slot: usize) -> String {
    format!("slot_img_{}", slot + 1)
}

impl Recycler {
    pub fn open(ctx: &mut Ctx, window: &mut Window) -> Option<Self> {
        let mut root = ctx.state.instantiate(VIEW)?;
        let slots = usize::try_from(number(ctx.state, SLOT_COUNT, DEFAULT_SLOTS as i32)).unwrap_or(DEFAULT_SLOTS);
        for slot in 0..slots {
            if let Some(node) = root.find_mut(&format!("slot_bg_{}", slot + 1)) {
                node.kind = "static_bitmap".into();
                node.vars.insert("asset_uri".into(), SLOT_ASSET.into());
            }
        }
        let cost = number(ctx.state, DUCKET_COST, 0);
        for part in ["ducket_cost", "ducket_icon"] {
            if let Some(node) = root.find_mut(part) {
                node.visible = cost != 0;
                if part == "ducket_cost" {
                    node.caption = cost.to_string();
                }
            }
        }
        let mut arrow = Turning::new(ARROW, 0.0);
        arrow.attach(&mut root);
        let mut emotion = root.find_mut(DISABLED).and_then(|board| board.take(EMOTION_TEMPLATE)).unwrap_or_default();
        emotion.visible = true;
        let holder = window.node_mut(WIDGET)?;
        root.resize(holder.rect.w, holder.rect.h);
        (root.rect.x, root.rect.y) = (0, 0);
        holder.children = vec![root];
        window.enable(BUTTON, false);
        let machine_at = window.root.find(MACHINE).map_or((0, 0), |node| (node.rect.x, node.rect.y));
        ctx.post(&GetRecyclerStatus);
        Some(Self {
            logic: Logic::new(slots),
            animator: Animator::default(),
            random: Random::new(platform::clock::unix_millis() as u64),
            emotions: Emotions::default(),
            emotion,
            machine_at,
            arrow,
            icons: Vec::new(),
            furni: FurniImages::default(),
            reset_at: None,
            counted_at: None,
            in_room: ctx.state.room.is_some(),
        })
    }

    pub fn activate(&mut self, ctx: &mut Ctx, window: &mut Window, system: System) {
        self.logic.activate(system);
        ctx.state.recycling.set_running(self.logic.is_ready(system));
        self.refresh_button(ctx, window, system);
    }

    pub fn close(&mut self, ctx: &mut Ctx, system: System) {
        self.release_all(ctx, system);
        self.logic.turn_off();
        self.animator.stop();
        ctx.state.recycling.set_running(false);
    }

    fn release_all(&mut self, ctx: &mut Ctx, system: System) {
        if !self.logic.is_ready(system) {
            return;
        }
        for slot in 0..self.logic.slots().len() {
            if let Some(id) = self.logic.item(slot).map(|item| item.id) {
                ctx.state.recycling.release(id);
                self.logic.clear(slot);
            }
        }
        self.draw_slots(ctx.state);
    }

    fn release(&mut self, ctx: &mut Ctx, window: &mut Window, system: System, slot: usize) {
        if !self.logic.is_ready(system) {
            return;
        }
        if let Some(id) = self.logic.item(slot).map(|item| item.id)
            && ctx.state.recycling.release(id)
        {
            self.logic.clear(slot);
            self.draw_slots(ctx.state);
            self.refresh_button(ctx, window, system);
        }
    }

    pub fn receive_status(&mut self, ctx: &mut Ctx, window: &mut Window, system: &mut System, status: RecyclerStatus) {
        system.set(status, ctx.time());
        window.show(DISABLED, !system.is_open());
        if system.is_open() {
            self.logic.activate(*system);
            ctx.state.recycling.set_running(true);
            self.check_room(ctx, *system);
            self.draw_slots(ctx.state);
        }
        self.refresh_button(ctx, window, *system);
    }

    fn check_room(&self, ctx: &mut Ctx, system: System) {
        if ctx.state.room.is_none() && self.logic.is_ready(system) {
            notice(ctx, "${recycler.alert.privateroom}");
        }
    }

    pub fn receive_result(&mut self, ctx: &mut Ctx, window: &mut Window, system: System, finished: RecyclerFinished) {
        match self.logic.finish(finished, system) {
            Ending::Ignored => return,
            Ending::Refused => notice(ctx, "${recycler.info.closed}"),
            Ending::Done => {}
        }
        self.release_all(ctx, system);
        self.refresh_button(ctx, window, system);
    }

    fn can_recycle(&self, ctx: &mut Ctx, system: System) -> bool {
        if !self.logic.is_ready(system) || ctx.state.room.is_none() {
            return false;
        }
        if ctx.state.recycling.trading {
            notice(ctx, "${recycler.alert.trading}");
            return false;
        }
        self.logic.is_full()
    }

    fn refresh_button(&mut self, ctx: &mut Ctx, window: &mut Window, system: System) {
        let now = ctx.time();
        let wait = system.wait(now);
        let texts = |key: &str| ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default();
        let caption = match wait {
            0 => texts("catalog.recycler.button.recycle"),
            wait => fill(&texts("catalog.recycler.button.wait"), "s", &wait.to_string()),
        };
        self.counted_at = (wait > 0).then_some(now);
        let enabled = self.can_recycle(ctx, system) && !self.animator.is_busy() && wait <= 0;
        if let Some(button) = window.node_mut(BUTTON) {
            button.set_caption(&caption);
            button.state = if enabled { Look::Default } else { Look::Disabled };
        }
    }

    fn draw_slots(&mut self, state: &mut State) {
        self.icons.clear();
        for (slot, item) in self.logic.slots().iter().enumerate() {
            if item.is_some() {
                self.icons.push(Icon { slot: image_slot(slot), quads: Vec::new() });
            }
        }
        self.paint_icons(state);
    }

    fn class_of(state: &State, item: &RecycledItem) -> Option<String> {
        item_class(&state.boot.as_ref()?.gamedata.furnidata, item.wall, item.type_id, &item.extra)
    }

    fn paint_icons(&mut self, state: &mut State) {
        let Some(boot) = state.boot.clone() else { return };
        let items = self.logic.slots().iter().flatten();
        for (icon, item) in self.icons.iter_mut().zip(items) {
            icon.quads.clear();
            let Some(class) = Self::class_of(state, item) else { continue };
            let color = assets::gamedata::color_index(&class);
            self.furni.icon(&mut state.assets, &boot.gamedata, &class, color, [0.0, 0.0], &mut icon.quads);
        }
    }

    pub fn offered(&mut self, ctx: &mut Ctx, window: &mut Window, system: System, event: &RecyclerEvent) {
        match event {
            RecyclerEvent::Offer { slot } => {
                if !self.logic.is_ready(system) {
                    return;
                }
                if let Some(slot) = *slot {
                    self.release(ctx, window, system, slot);
                }
                if let Some(slot) = slot.or_else(|| self.logic.free_slot()) {
                    ctx.emit(Event::Recycler(RecyclerEvent::Pick { slot }));
                }
            }
            RecyclerEvent::Picked { slot, item: Some(item) } => {
                self.logic.put(*slot, item.clone());
                self.draw_slots(ctx.state);
                self.refresh_button(ctx, window, system);
            }
            RecyclerEvent::Picked { item: None, .. } => notice(ctx, "${recycler.alert.non.recyclable}"),
            RecyclerEvent::Pick { .. } => {}
        }
    }

    pub fn dropped(&mut self, ctx: &mut Ctx, window: &mut Window, system: System, path: &[String]) {
        let Some(slot) = slot_at(path) else { return };
        match ctx.state.placing {
            Some(Placement::Inventory { .. }) => {
                ctx.state.placing = None;
                self.offered(ctx, window, system, &RecyclerEvent::Offer { slot: Some(slot) });
            }
            Some(Placement::Move(_) | Placement::MoveWall(_)) => notice(ctx, "${catalog.alert.recycler.inventory}"),
            _ => self.release(ctx, window, system, slot),
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, window: &mut Window, system: System, path: &[String]) {
        let has = |name: &str| path.iter().any(|part| part == name);
        let now_ms = ctx.time() * 1000.0;
        if has(BUTTON) && window.root.find(BUTTON).is_some_and(|button| button.state != Look::Disabled) {
            if ctx.state.wallet.points(DUCKETS) < number(ctx.state, DUCKET_COST, 0) {
                return notice(ctx, "${catalog.alert.notenough.activitypoints.title.0}");
            }
            let wild = self.logic.slots().iter().flatten().any(|item| Self::class_of(ctx.state, item).as_deref() == Some(RESET_TIMER));
            self.animator.start(if wild { Temper::Wild } else { Temper::Calm }, now_ms, &mut self.random);
            self.reset_at = None;
            self.refresh_button(ctx, window, system);
            window.show(ABORT, true);
        } else if has(ABORT) {
            window.show(ABORT, false);
            self.animator.stop();
            self.refresh_button(ctx, window, system);
            self.reset_at = Some(now_ms + ABORT_RESET_MS);
        } else if has(PAT) {
            self.emotions.show(&self.emotion, ctx.time(), &mut self.random);
        }
    }

    fn complete(&mut self, ctx: &mut Ctx, window: &mut Window, system: &mut System) {
        if self.can_recycle(ctx, *system) {
            ctx.post(&RecycleItems(self.logic.send()));
        }
        let now = ctx.time();
        system.wait_until(now + f64::from(number(ctx.state, TIMEOUT, DEFAULT_TIMEOUT)), now);
        self.refresh_button(ctx, window, *system);
        self.reset_at = Some(now * 1000.0 + DONE_RESET_MS);
        window.show(ABORT, false);
    }

    pub fn update(&mut self, ctx: &mut Ctx, window: &mut Window, system: &mut System) {
        let now = ctx.time();
        if self.in_room != ctx.state.room.is_some() {
            self.in_room = !self.in_room;
            if !self.in_room {
                for slot in 0..self.logic.slots().len() {
                    self.release(ctx, window, *system, slot);
                }
                self.check_room(ctx, *system);
            }
            self.refresh_button(ctx, window, *system);
        }
        if self.counted_at.is_some_and(|at| now - at >= COUNT_INTERVAL) {
            self.refresh_button(ctx, window, *system);
        }
        if self.reset_at.is_some_and(|at| now * 1000.0 >= at) {
            self.reset_at = None;
            self.animator.reset(now * 1000.0);
        }
        if self.animator.tick(now * 1000.0, &mut self.random) == Tick::Finished {
            self.complete(ctx, window, system);
        }
        if let Some(machine) = window.node_mut(MACHINE) {
            let (dx, dy) = self.animator.shake;
            (machine.rect.x, machine.rect.y) = (self.machine_at.0 + dx, self.machine_at.1 + dy);
        }
        if !self.emotions.is_empty()
            && let Some(board) = window.node_mut(DISABLED)
        {
            self.emotions.update(board, &self.emotion, now);
        }
        self.arrow.turn_to(ctx.state, self.animator.angle);
        self.paint_icons(ctx.state);
        for icon in &mut self.icons {
            if let Some(area) = window.rect_of(&icon.slot) {
                image_box::centre(&mut icon.quads, (area.w, area.h));
            }
        }
    }

    pub fn slots<'a>(&'a self, slots: &mut Vec<(&'a str, &'a [Quad])>) {
        slots.push(self.arrow.bitmap());
        slots.extend(self.icons.iter().map(|icon| (icon.slot.as_str(), icon.quads.as_slice())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_told_by_the_end_of_their_name() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(slot_at(&path(&["slots_wrapper", "slots", "slot_img_4"])), Some(3));
        assert_eq!(slot_at(&path(&["slots_wrapper", "slots", "slot_bg_1"])), Some(0));
        assert_eq!(slot_at(&path(&["slots_wrapper", "slots"])), None);
        assert_eq!(slot_at(&path(&["slot_img_10"])), None);
    }
}
