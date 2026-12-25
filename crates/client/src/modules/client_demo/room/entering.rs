use proto::messages::{FurnitureLabel, LabelEntry, WiredEnvironment, WiredHighlight, WiredTransparency, WiredVisualizationState};
use proto::wire::Writer;

use super::layout::{DOOR, DOORBELL_VISITORS};
use super::walking::Posture;
use super::wired_dialogs::WIRED_UI_FURNI;
use super::{DemoRoom, Sink};

pub(super) const LABEL_ID: i32 = 1008;

pub struct UnitSpec<'a> {
    pub id: i32,
    pub name: &'a str,
    pub motto: &'a str,
    pub figure: &'a str,
    pub index: i32,
    pub at: (i32, i32),
    pub dir: i32,
    pub kind: i32,
}

pub fn unit(w: &mut Writer, u: UnitSpec) {
    w.int(u.id).str(u.name).str(u.motto).str(u.figure).int(u.index).int(u.at.0).int(u.at.1).str("0.0").int(u.dir).int(u.kind);
}

impl DemoRoom {
    fn hang(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("Items", |w| {
            w.int(1).int(1).str("Demo");
            let hung = || self.wall.iter().enumerate().filter(|(_, (type_id, _, _))| *type_id != super::super::stickies::REMOVED);
            w.int(hung().count() as i32);
            for (i, (type_id, at, state)) in hung() {
                w.str(&(2000 + i).to_string()).int(*type_id).str(at).str(state).int(-1).int(2).int(1);
            }
        })
    }

    pub fn ring_doorbell(&self, out: &mut impl Sink) -> Result<(), String> {
        if !self.doorbell {
            return Ok(());
        }
        for visitor in DOORBELL_VISITORS {
            out.send("Doorbell", |w| {
                w.str(visitor);
            })?;
        }
        Ok(())
    }

    pub fn enter(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.me = DOOR;
        self.path.clear();
        self.posture = Posture::Stand;
        out.send("OpenConnection", |w| {
            w.int(1);
        })?;
        out.send("RoomReady", |w| {
            w.str("model_demo").int(1);
        })?;
        for (key, value) in [("floor", "111"), ("wallpaper", "201"), ("landscape", self.showcase.landscape.as_str())] {
            out.send("RoomProperty", |w| {
                w.str(key).str(value);
            })?;
        }
        let (width, height) = (self.map.width as i32, self.map.height as i32);
        out.send("HeightMap", |w| {
            w.int(width).int(width * height);
            for y in 0..height {
                for x in 0..width {
                    let h = self.map.get(x, y);
                    w.short(if h < 0 { -1 } else { (h * 256) as i16 });
                }
            }
        })?;
        out.send("FloorHeightMap", |w| {
            w.bool(false).int(-1).str(&self.model).int(0).int(-1).int(-1).float(0.0);
        })?;
        if self.guest == super::super::furni_dialogs::Guest::Owner {
            out.send("YouAreOwner", |w| {
                w.int(1);
            })?;
            out.send("YouAreController", |w| {
                w.int(1).int(4);
            })?;
        }
        let is_mine = self.guest == super::super::furni_dialogs::Guest::Owner;
        super::super::room_widgets::rate(out, super::super::room_widgets::LIKES, !is_mine)?;
        out.send("Objects", |w| {
            w.int(1).int(1).str("Demo");
            w.int(self.furni.len() as i32);
            for (i, f) in self.furni.iter().enumerate() {
                Self::object(w, i, f);
            }
        })?;
        if self.quiet {
            self.crowd.enter_alone(out, self.me)?;
            if self.is_lit {
                self.hang(out)?;
                super::super::lamps::visit(out)?;
            }
            return self.status(out, None);
        }
        super::super::wired_variable_fx::enter(out, &self.wired.boxes)?;
        super::super::room_selectors::enter(out, &self.wired)?;
        self.wired.contracts.enter(out)?;
        self.hang(out)?;
        out.send("Users", |w| {
            w.int(6);
            let figure = "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62";
            unit(w, UnitSpec { id: 1, name: "Demo", motto: "Rust", figure, index: 0, at: self.me, dir: 2, kind: 1 });
            w.str("M")
                .int(super::super::groups::DEMO_GROUP_ID)
                .int(0)
                .str(super::super::groups::DEMO_GROUP_NAME)
                .str("")
                .int(0)
                .bool(false)
                .str("")
                .str("")
                .int(0)
                .int(-1)
                .int(1);
            let figure = "hr-890-42.hd-600-1.ch-635-73.lg-716-66.sh-735-68";
            unit(w, UnitSpec { id: -2, name: "Bot", motto: "beep", figure, index: 1, at: (9, 8), dir: 2, kind: 3 });
            let figure = "hr-3090-45.hd-600-10.ch-665-92.lg-700-110.sh-725-62";
            unit(
                w,
                UnitSpec {
                    id: 2,
                    name: "Alma",
                    motto: "Un lema largo que ocupa las dos lineas",
                    figure,
                    index: 2,
                    at: (11, 4),
                    dir: 6,
                    kind: 1,
                },
            );
            w.str("F").int(0).int(0).str("").str("").int(0).bool(false).str("").str("").int(0).int(-1).int(0);
            let figure = "hr-515-33.hd-600-1.ch-635-70.lg-716-66.sh-735-68.cc-6573-73-90.ha-1003-88";
            unit(w, UnitSpec { id: 3, name: "Ruth", motto: "robe", figure, index: 5, at: (12, 4), dir: 2, kind: 1 });
            w.str("F").int(0).int(0).str("").str("").int(0).bool(false).str("");
            super::super::collectibles::write_worn(w, &self.worn_sets);
            w.int(-1).int(0);
            let figure = "hr-100-61.hd-190-1.ch-215-66.lg-275-82.sh-290-80";
            unit(
                w,
                UnitSpec {
                    id: -3,
                    name: "Rolly",
                    motto: "rolling",
                    figure,
                    index: super::super::rollers::RIDER_INDEX,
                    at: super::super::rollers::RIDER_START,
                    dir: 2,
                    kind: 3,
                },
            );
            let figure = "hr-831-45.hd-180-1.ch-210-66.lg-270-82.sh-290-80";
            unit(w, UnitSpec { id: 7, name: "Helper", motto: "bip", figure, index: 6, at: (8, 9), dir: 4, kind: 4 });
            w.str("M").int(1).str("Demo").int(5);
            for skill in [1, 2, 3, 4, 5] {
                w.short(skill);
            }
        })?;
        self.crowd.enter(out)?;
        super::super::pets::enter_room(out)?;
        let label = LabelEntry::Label(self.label.clone());
        out.send("FurnitureLabelsAndRegions", |w| {
            w.int(1);
            label.write(w);
        })?;
        out.send("WiredEnvironment", |w| {
            WiredEnvironment {
                has_click_user_wired: true,
                enabled_achievements: vec!["ACH_DemoWiredGame1".into()],
                ..WiredEnvironment::default()
            }
            .write(w);
        })?;
        out.send("WiredFurniVisualizationState", |w| {
            let state = WiredVisualizationState {
                transparencies: vec![(1006, WiredTransparency { transparency: 50, allow_click_through: false, easing: 0 })],
                highlights: [
                    (1004, WiredHighlight { highlight_type: 3, strength: 60, color: 0x3399FF, animation: 0, easing: 0 }),
                    (1007, WiredHighlight { highlight_type: 2, strength: 100, color: 0, animation: 0, easing: 0 }),
                    (1003, WiredHighlight { highlight_type: 0, strength: 100, color: 0xFFCC00, animation: 0, easing: 0 }),
                    (1002, WiredHighlight { highlight_type: 5, strength: 80, color: 0xFF3366, animation: 0, easing: 0 }),
                    (-2002, WiredHighlight { highlight_type: 1, strength: 100, color: 0x66FFCC, animation: 0, easing: 0 }),
                ]
                .into_iter()
                .chain(self.glows())
                .collect(),
            };
            state.write(w);
        })?;
        out.send("WiredUserVisualizationState", |w| {
            let state = WiredVisualizationState {
                transparencies: vec![(2, WiredTransparency { transparency: 40, allow_click_through: false, easing: 0 })],
                highlights: vec![(1, WiredHighlight { highlight_type: 0, strength: 100, color: 0x33FF66, animation: 0, easing: 0 })],
            };
            state.write(w);
        })?;
        out.send("Dance", |w| {
            w.int(2).int(1);
        })?;
        if let Some(ui) = &self.wired_ui {
            out.send("WiredUiShow", |w| ui.write(w))?;
        }
        if self.wired_ui_config.is_some() {
            out.send("WiredUiOpenConfiguration", |w| {
                w.int(WIRED_UI_FURNI);
            })?;
        }
        out.send("CarryObject", |w| {
            w.int(1).int(2);
        })?;
        self.status(out, None)
    }

    pub fn update_label(&mut self, out: &mut impl Sink, change: impl FnOnce(&mut FurnitureLabel)) -> Result<(), String> {
        change(&mut self.label);
        let update =
            proto::messages::FurnitureLabelsUpdate { added_or_updated: vec![LabelEntry::Label(self.label.clone())], removed: vec![] };
        out.send("FurnitureLabelsAndRegionsUpdate", |w| update.write(w))
    }

    pub fn with_overlays(mut self, shown: bool) -> Self {
        self.overlays = shown;
        self.label.always_open = shown;
        for f in self.furni.iter_mut().filter(|f| matches!(f.stuff, super::super::special::Stuff::HighScore { .. })) {
            f.state = if shown { "1" } else { "0" }.into();
        }
        self
    }
}
