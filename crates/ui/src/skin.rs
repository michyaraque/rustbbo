use ahash::AHashMap;

use crate::dom::{self, Element};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn intersect(self, other: Rect) -> Rect {
        let (x0, y0) = (self.x.max(other.x), self.y.max(other.y));
        let (x1, y1) = ((self.x + self.w).min(other.x + other.w), (self.y + self.h).min(other.y + other.h));
        Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    }

    fn from_element(e: &Element, variables: &AHashMap<&str, &str>) -> Option<Self> {
        let r = e.child("region")?.child("Rectangle")?;
        let num = |key: &str| {
            let raw = r.attr(key)?.trim();
            raw.strip_prefix('$').map_or(Some(raw), |k| variables.get(k).copied())?.parse::<f64>().ok().map(|v| v as i32)
        };
        Some(Self::new(num("x")?, num("y")?, num("width")?, num("height")?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scale {
    #[default]
    Fixed,
    Move,
    Stretch,
    Tiled,
    Center,
}

impl Scale {
    pub fn parse(v: Option<&str>) -> Self {
        match v {
            Some("move") => Scale::Move,
            Some("strech" | "stretch") => Scale::Stretch,
            Some("tiled") => Scale::Tiled,
            Some("center") => Scale::Center,
            _ => Scale::Fixed,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Scale::Fixed => "fixed",
            Scale::Move => "move",
            Scale::Stretch => "stretch",
            Scale::Tiled => "tiled",
            Scale::Center => "center",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkinEntity {
    pub name: Box<str>,
    pub colorize: bool,
    pub region: Rect,
    pub horizontal: Scale,
    pub vertical: Scale,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkinLayout {
    pub entities: Vec<SkinEntity>,
    pub size: (i32, i32),
}

impl SkinLayout {
    pub fn new(entities: Vec<SkinEntity>) -> Self {
        let size = entities.iter().fold((0, 0), |(w, h), e| (w.max(e.region.x + e.region.w), h.max(e.region.y + e.region.h)));
        Self { entities, size }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub asset: Box<str>,
    pub sources: AHashMap<Box<str>, Rect>,
}

pub type StateMap = AHashMap<Box<str>, (Box<str>, Box<str>)>;
pub type StateList = Vec<(Box<str>, Box<str>, Box<str>)>;

fn state_list(e: &Element) -> StateList {
    e.child("states")
        .into_iter()
        .flat_map(|s| s.children_named("state"))
        .filter_map(|s| Some((s.attr("name")?.into(), s.attr("layout")?.into(), s.attr("template")?.into())))
        .collect()
}

fn state_map(e: &Element) -> StateMap {
    state_list(e).into_iter().map(|(name, layout, template)| (name, (layout, template))).collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Description {
    pub asset: Box<str>,
    pub window_layout: Option<Box<str>>,
    pub color: Option<u32>,
    pub layout: Option<Box<str>>,
    pub states: StateMap,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    pub asset: Box<str>,
    pub states: StateList,
    pub templates: AHashMap<Box<str>, Template>,
    pub layouts: AHashMap<Box<str>, SkinLayout>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub source: Rect,
    pub dest: Rect,
    pub tiled: bool,
    pub colorize: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum State {
    #[default]
    Default,
    Hovering,
    Pressed,
    Disabled,
    Selected,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Default => "default",
            State::Hovering => "hovering",
            State::Pressed => "pressed",
            State::Disabled => "disabled",
            State::Selected => "selected",
        }
    }
}

impl Skin {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let root = dom::parse(xml)?;
        let variables: AHashMap<&str, &str> = root
            .child("variables")
            .into_iter()
            .flat_map(|v| v.children_named("variable"))
            .filter_map(|v| Some((v.attr("key")?, v.attr("value")?)))
            .collect();
        let resolve = |a: &str| a.strip_prefix('$').map_or(a, |k| variables.get(k).copied().unwrap_or(a)).to_string();
        let states = state_list(&root);
        let templates: Vec<(Box<str>, Template)> = root
            .child("templates")
            .into_iter()
            .flat_map(|t| t.children_named("template"))
            .filter_map(|t| {
                let sources = t
                    .child("entities")
                    .into_iter()
                    .flat_map(|e| e.children_named("entity"))
                    .filter_map(|e| Some((e.attr("name")?.into(), Rect::from_element(e, &variables)?)))
                    .collect();
                Some((t.attr("name")?.into(), Template { asset: resolve(t.attr("asset").unwrap_or_default()).into(), sources }))
            })
            .collect();
        let layouts = root
            .child("layouts")
            .into_iter()
            .flat_map(|l| l.children_named("layout"))
            .filter_map(|l| {
                let entities = l
                    .child("entities")
                    .into_iter()
                    .flat_map(|e| e.children_named("entity"))
                    .filter_map(|e| {
                        let scale = e.child("scale");
                        Some(SkinEntity {
                            name: e.attr("name")?.into(),
                            colorize: e.attr("colorize") != Some("false"),
                            region: Rect::from_element(e, &variables)?,
                            horizontal: Scale::parse(scale.and_then(|s| s.attr("horizontal"))),
                            vertical: Scale::parse(scale.and_then(|s| s.attr("vertical"))),
                        })
                    })
                    .collect();
                Some((l.attr("name")?.into(), SkinLayout::new(entities)))
            })
            .collect();
        Ok(Self::new(states, templates, layouts))
    }

    pub fn new(states: StateList, templates: Vec<(Box<str>, Template)>, layouts: AHashMap<Box<str>, SkinLayout>) -> Self {
        let asset = templates.iter().map(|(_, t)| t.asset.clone()).find(|a| !a.is_empty()).unwrap_or_default();
        Self { asset, states, templates: templates.into_iter().collect(), layouts }
    }

    fn resolve(&self, description: Option<&Description>, state: State) -> Option<(&Template, &SkinLayout)> {
        let pick = |map: &'_ StateMap| map.get(state.name()).or_else(|| map.get("default")).map(|(l, t)| (l.clone(), t.clone()));
        let only = description.and_then(|d| d.layout.as_deref()).filter(|o| self.states.iter().any(|(_, l, _)| &**l == *o));
        let own = |name: &str| {
            self.states
                .iter()
                .rev()
                .find(|(n, l, _)| &**n == name && only.is_none_or(|o| o == &**l))
                .map(|(_, l, t)| (l.clone(), t.clone()))
        };
        let first = || self.states.iter().find(|(_, l, _)| only.is_none_or(|o| o == &**l)).map(|(_, l, t)| (l.clone(), t.clone()));
        let (layout, template) =
            description.and_then(|d| pick(&d.states)).or_else(|| own(state.name())).or_else(|| own("default")).or_else(first)?;
        Some((self.templates.get(&template)?, self.layouts.get(&layout)?))
    }

    pub fn asset_for(&self, description: Option<&Description>, state: State) -> &str {
        self.resolve(description, state).map_or(&self.asset, |(t, _)| &t.asset)
    }

    pub fn size(&self) -> (i32, i32) {
        self.resolve(None, State::Default).map_or((0, 0), |(_, l)| l.size)
    }

    pub fn described_size(&self, description: &Description) -> Option<(i32, i32)> {
        self.resolve(Some(description), State::Default).map(|(_, layout)| layout.size)
    }

    pub fn layout(&self, description: Option<&Description>, state: State, target: Rect, out: &mut Vec<Piece>) {
        let Some((template, SkinLayout { entities, size })) = self.resolve(description, state) else { return };
        let (dw, dh) = (target.w - size.0, target.h - size.1);
        for e in entities {
            let Some(&source) = template.sources.get(&e.name) else { continue };
            let mut r = Rect::new(e.region.x + target.x, e.region.y + target.y, e.region.w, e.region.h);
            match e.horizontal {
                Scale::Move => r.x += dw,
                Scale::Stretch | Scale::Tiled => r.w += dw,
                Scale::Center => r.x = target.x + target.w / 2 - r.w / 2,
                Scale::Fixed => {}
            }
            match e.vertical {
                Scale::Move => r.y += dh,
                Scale::Stretch | Scale::Tiled => r.h += dh,
                Scale::Center => r.y = target.y + target.h / 2 - r.h / 2,
                Scale::Fixed => {}
            }
            if !matches!(e.horizontal, Scale::Stretch | Scale::Tiled) {
                r.w = source.w;
            }
            if !matches!(e.vertical, Scale::Stretch | Scale::Tiled) {
                r.h = source.h;
            }
            if r.w >= 1 && r.h >= 1 {
                out.push(Piece {
                    source,
                    dest: r,
                    tiled: e.horizontal == Scale::Tiled || e.vertical == Scale::Tiled,
                    colorize: e.colorize,
                });
            }
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Descriptions {
    skins: AHashMap<(Box<str>, i32), Description>,
}

impl Descriptions {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let root = dom::parse(xml)?;
        let mut skins = AHashMap::new();
        fn walk(e: &Element, out: &mut AHashMap<(Box<str>, i32), Description>) {
            if e.name == "window"
                && let Some(kind) = e.attr("type")
            {
                let description = Description {
                    asset: e.attr("asset").filter(|_| e.attr("renderer") == Some("skin")).unwrap_or_default().into(),
                    window_layout: e.attr("window_layout").map(Into::into),
                    color: e.num("color").map(|c| (c & 0xFF_FFFF) as u32),
                    layout: e.attr("layout").map(Into::into),
                    states: state_map(e),
                };
                out.insert((kind.into(), e.num("style").unwrap_or(0) as i32), description);
            }
            e.children.iter().for_each(|c| walk(c, out));
        }
        walk(&root, &mut skins);
        Ok(Self { skins })
    }

    pub fn insert(&mut self, kind: &str, style: i32, description: Description) {
        self.skins.insert((kind.into(), style), description);
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, i32, &Description)> {
        self.skins.iter().map(|((kind, style), d)| (&**kind, *style, d))
    }

    pub fn get(&self, kind: &str, style: i32) -> Option<&Description> {
        self.skins.get(&(Box::from(kind), style)).or_else(|| self.skins.get(&(Box::from(kind), 0)))
    }

    pub fn has_kind(&self, kind: &str) -> bool {
        self.skins.keys().any(|(k, _)| &**k == kind)
    }

    pub fn skin_asset(&self, kind: &str, style: i32) -> Option<&str> {
        self.get(kind, style).map(|d| &*d.asset).filter(|a| !a.is_empty())
    }

    pub fn window_layouts(&self) -> impl Iterator<Item = &str> {
        self.skins.values().filter_map(|d| d.window_layout.as_deref())
    }

    pub fn len(&self) -> usize {
        self.skins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.skins.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKIN: &str = r#"<skin name="border_8"><variables><variable key="asset" value="sheet_png" type="String"/></variables>
      <states><state name="default" layout="b" template="b"/></states>
      <templates><template name="b" asset="$asset"><entities>
        <entity name="l" type="bitmap"><region><Rectangle x="10" y="140" width="10" height="10"/></region></entity>
        <entity name="c" type="bitmap"><region><Rectangle x="20" y="140" width="14" height="10"/></region></entity>
        <entity name="r" type="bitmap"><region><Rectangle x="34" y="140" width="10" height="10"/></region></entity></entities></template></templates>
      <layouts><layout name="b"><entities>
        <entity name="l" id="0"><region><Rectangle x="0" y="0" width="10" height="10"/></region><scale horizontal="fixed" vertical="fixed"/></entity>
        <entity name="c" id="0"><region><Rectangle x="10" y="0" width="14" height="10"/></region><scale horizontal="strech" vertical="fixed"/></entity>
        <entity name="r" id="0"><region><Rectangle x="24" y="0" width="10" height="10"/></region><scale horizontal="move" vertical="fixed"/></entity>
      </entities></layout></layouts></skin>"#;

    #[test]
    fn lays_out_fixed_stretch_and_move() {
        let skin = Skin::parse(SKIN).unwrap();
        assert_eq!(&*skin.asset, "sheet_png");
        assert_eq!(skin.size(), (34, 10));
        let mut out = Vec::new();
        skin.layout(None, State::Hovering, Rect::new(100, 50, 100, 10), &mut out);
        assert_eq!(out[0].dest, Rect::new(100, 50, 10, 10));
        assert_eq!(out[1].dest, Rect::new(110, 50, 80, 10));
        assert_eq!(out[2].dest, Rect::new(190, 50, 10, 10));
        assert_eq!(out[2].source, Rect::new(34, 140, 10, 10));
    }

    #[test]
    fn description_layout_picks_its_own_default_state() {
        let xml = r#"<skin><states><state name="default" layout="frame" template="t"/><state name="default" layout="item" template="t"/></states>
          <templates><template name="t" asset="a"><entities><entity name="e"><region><Rectangle x="0" y="0" width="1" height="1"/></region></entity></entities></template></templates>
          <layouts><layout name="frame"><entities><entity name="e"><region><Rectangle x="0" y="0" width="3" height="3"/></region></entity></entities></layout>
          <layout name="item"><entities><entity name="e"><region><Rectangle x="0" y="0" width="5" height="5"/></region></entity></entities></layout></layouts></skin>"#;
        let skin = Skin::parse(xml).unwrap();
        let d = Descriptions::parse(
            r#"<skin><windows><window type="dropmenu" style="0" renderer="skin" asset="s" layout="frame"/></windows></skin>"#,
        )
        .unwrap();
        let mut out = Vec::new();
        skin.layout(d.get("dropmenu", 0), State::Default, Rect::new(0, 0, 3, 3), &mut out);
        assert_eq!(out[0].dest, Rect::new(0, 0, 1, 1));
        assert_eq!(skin.size(), (5, 5));
    }

    #[test]
    fn descriptions_map_type_and_style() {
        let d = Descriptions::parse(r#"<skin><windows><window type="border" style="8" renderer="skin" asset="habbo_skin_border_8_xml" layout="border_8"/></windows></skin>"#).unwrap();
        assert_eq!(d.skin_asset("border", 8), Some("habbo_skin_border_8_xml"));
        assert_eq!(d.skin_asset("border", 99), None);
    }
}
