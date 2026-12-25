mod hsl;
mod dimmer;

use ahash::AHashMap;
use assets::gamedata::base_class;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::StuffValues;
use render::{Blend, Quad};

use self::hsl::{Transitioner, WHITE, multiply_rounded};
use room::color::hsl_to_rgb;
use self::dimmer::{DimmerState, DimmerWidget};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::scene::painter::RoomColors;
use crate::scene::room_tint::{DimmerEvent, RoomTint};

const BACKGROUND_COLOR_LOGIC: &str = "furniture_background_color";
const DIMMER_LOGIC: &str = "furniture_roomdimmer";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimmer {
    pub id: i32,
    pub is_on: bool,
}

pub fn dimmer(state: &State) -> Option<Dimmer> {
    state.furni.wall.iter().find_map(|(&id, item)| {
        let library = &state.assets.peek(base_class(&item.class))?.library;
        let is_dimmer = library.furni.as_ref().is_some_and(|model| &*model.logic_type == DIMMER_LOGIC);
        is_dimmer.then(|| Dimmer { id, is_on: DimmerState::parse(&item.data).is_some_and(|dimmer| dimmer.state > 0) })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hsl {
    enable: bool,
    hue: i32,
    saturation: i32,
    lightness: i32,
}

pub struct RoomColor {
    seen_revision: Option<u64>,
    loading: bool,
    toners: AHashMap<i32, Hsl>,
    dimmers: AHashMap<i32, String>,
    widget: DimmerWidget,
    planes: Transitioner,
    plane_color: u32,
    view: Transitioner,
    view_color: u32,
    lighting: bool,
    background: Transitioner,
    background_color: u32,
}

impl Default for RoomColor {
    fn default() -> Self {
        Self {
            seen_revision: None,
            loading: false,
            toners: AHashMap::new(),
            dimmers: AHashMap::new(),
            widget: DimmerWidget::default(),
            planes: Transitioner::new(WHITE, 255),
            plane_color: WHITE,
            view: Transitioner::new(WHITE, 255),
            view_color: WHITE,
            lighting: false,
            background: Transitioner::new(0, 0),
            background_color: 0,
        }
    }
}

impl ModuleDef<Client> for RoomColor {
    const MANIFEST: Manifest = Manifest::new("game_room_color")
        .describe("Room background toner and dimmer colouring")
        .deps(&["game_room", "game_furni", "game_furni_wall_items"])
        .layer(-1);
}

fn toner(values: &StuffValues) -> Option<Hsl> {
    let value = |i| values.int(i).unwrap_or(-1);
    let (state, hue, saturation, lightness) = (value(0), value(1), value(2), value(3));
    (state > -1 && hue > -1 && saturation > -1 && lightness > -1).then_some(Hsl { enable: state != 0, hue, saturation, lightness })
}

impl RoomColor {
    fn set_background(&mut self, hsl: Hsl, now: f64) {
        let Hsl { hue, saturation, lightness, .. } =
            if hsl.enable { hsl } else { Hsl { enable: false, hue: 0, saturation: 0, lightness: 0 } };
        let packed = (((hue & 255) << 16) + ((saturation & 255) << 8) + (lightness & 255)) as u32;
        self.background.start(hsl_to_rgb(packed), (lightness & 255) as u8, now);
    }

    fn room_color(&mut self, tint: RoomTint, now: f64) {
        let RoomTint { color, brightness, background_only, keeps_furni_lights } = tint;
        if background_only {
            self.planes.start(color, brightness, now);
            self.lighting = false;
            self.view.start(WHITE, 255, now);
        } else {
            self.planes.start(WHITE, 255, now);
            self.lighting = keeps_furni_lights;
            self.view.start(color, brightness, now);
        }
    }

    fn apply_dimmer(&mut self, id: i32, state: DimmerState, now: f64) -> DimmerEvent {
        let tint = self.widget.on_state(id, state);
        self.room_color(tint, now);
        DimmerEvent::Switched { item_id: id, on: state.state > 0 }
    }

    fn scan(&mut self, ctx: &mut Ctx, now: f64) {
        let mut changes = Vec::new();
        let state = &*ctx.state;
        let assets = &state.assets;
        let logic = |class: &str| {
            let key = base_class(class);
            match assets.peek(key) {
                Some(loaded) => Ok(loaded.library.furni.as_ref().map(|m| &*m.logic_type)),
                None if assets.is_failed(key) || key.is_empty() => Ok(None),
                None => Err(()),
            }
        };
        let mut loading = false;
        let mut toners = Vec::new();
        for (&id, f) in &state.furni.floor {
            match logic(&f.class) {
                Ok(Some(BACKGROUND_COLOR_LOGIC)) => toners.extend(toner(&f.object.data.values).map(|hsl| (id, hsl))),
                Ok(_) => {}
                Err(()) => loading = true,
            }
        }
        let mut dimmers = Vec::new();
        for (&id, w) in &state.furni.wall {
            match logic(&w.class) {
                Ok(Some(DIMMER_LOGIC)) => dimmers.push((id, w.data.clone())),
                Ok(_) => {}
                Err(()) => loading = true,
            }
        }
        self.loading = loading;
        let removed: Vec<i32> = self.toners.keys().copied().filter(|id| !state.furni.floor.contains_key(id)).collect();
        for id in removed {
            self.toners.remove(&id);
            self.set_background(Hsl { enable: false, hue: 0, saturation: 0, lightness: 0 }, now);
        }
        for (id, hsl) in toners {
            if self.toners.insert(id, hsl) != Some(hsl) {
                self.set_background(hsl, now);
            }
        }
        let gone: Vec<i32> = self.dimmers.keys().copied().filter(|id| !state.furni.wall.contains_key(id)).collect();
        for id in gone {
            self.dimmers.remove(&id);
            changes.push(self.apply_dimmer(id, DimmerState::REMOVED, now));
            changes.push(DimmerEvent::Removed { item_id: id });
        }
        for (id, data) in dimmers {
            if self.dimmers.get(&id) == Some(&data) {
                continue;
            }
            if let Some(state) = DimmerState::parse(&data) {
                changes.push(self.apply_dimmer(id, state, now));
            }
            self.dimmers.insert(id, data);
        }
        for change in changes {
            ctx.emit(Event::Dimmer(change));
        }
    }
}

impl Module<Client> for RoomColor {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } => *self = Self::default(),
            Event::Dimmer(DimmerEvent::Preview(tint)) => self.room_color(tint, ctx.time() * 1000.0),
            Event::Dimmer(DimmerEvent::EndPreview) => self.room_color(self.widget.tint(), ctx.time() * 1000.0),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        if self.loading || self.seen_revision != Some(ctx.state.furni.revision) {
            self.seen_revision = Some(ctx.state.furni.revision);
            self.scan(ctx, now);
        }
        if self.planes.update(now) {
            self.plane_color = self.planes.color();
        }
        if self.view.update(now) {
            self.view_color = self.view.color();
        }
        if self.background.update(now) {
            self.background_color = self.background.color();
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &*ctx.state;
        if state.room.as_ref().is_none_or(|v| !v.is_ready()) {
            return;
        }
        let light = state.dressing.light.map(|light| Transitioner::new(light.color, light.brightness).color());
        let view_color = light.unwrap_or(self.view_color);
        let background_color = state.dressing.background.unwrap_or(self.background_color);
        let (w, h) = (state.screen.width as f32, state.screen.height as f32);
        let fill = |rgb: u32, blend: Blend| Quad::sprite(state.screen.white, 0.0, 0.0, false).scaled(w, h).tint(rgb, 255).blend(blend);
        let is_ambient = view_color != WHITE && frame.painter.room_lights.is_on();
        if is_ambient {
            frame.painter.room_lights.dim(view_color);
        }
        let backdrop = (background_color != 0).then(|| {
            let rgb = if self.lighting && !is_ambient { multiply_rounded(background_color, view_color) } else { background_color };
            fill(rgb, Blend::Normal)
        });
        let colorizer = (!self.lighting && !is_ambient && view_color != WHITE).then(|| fill(view_color, Blend::Multiply));
        frame.painter.set_colors(RoomColors {
            planes: self.plane_color,
            sprites: if self.lighting && !is_ambient { view_color } else { WHITE },
            background: background_color,
            backdrop,
            colorizer,
        });
    }
}
