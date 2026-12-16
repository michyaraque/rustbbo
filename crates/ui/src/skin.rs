use ahash::AHashMap;

use crate::dom::{self, Element};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

    fn from_element(e: &Element) -> Option<Self> {
        let r = e.child("region")?.child("Rectangle")?;
        Some(Self::new(r.num("x")? as i32, r.num("y")? as i32, r.num("width")? as i32, r.num("height")? as i32))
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
    fn parse(v: Option<&str>) -> Self {
        match v {
            Some("move") => Scale::Move,
            Some("strech" | "stretch") => Scale::Stretch,
            Some("tiled") => Scale::Tiled,
            Some("center") => Scale::Center,
            _ => Scale::Fixed,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SkinEntity {
    pub source: Rect,
    pub region: Rect,
    pub horizontal: Scale,
    pub vertical: Scale,
}

#[derive(Debug, Clone)]
pub struct Skin {
    pub asset: Box<str>,
    pub entities: Vec<SkinEntity>,
    pub size: (i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub source: Rect,
    pub dest: Rect,
    pub tiled: bool,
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
        let state = root.child("states").and_then(|s| s.children_named("state").find(|s| s.attr("name") == Some("default")));
        let (layout_name, template_name) = (state.and_then(|s| s.attr("layout")), state.and_then(|s| s.attr("template")));
        let template = root
            .child("templates")
            .and_then(|t| t.children_named("template").find(|t| template_name.is_none_or(|n| t.attr("name") == Some(n))));
        let asset = template
            .and_then(|t| t.attr("asset"))
            .map(|a| a.strip_prefix('$').map_or(a, |k| variables.get(k).copied().unwrap_or(a)))
            .unwrap_or_default();
        let sources: AHashMap<&str, Rect> = template
            .and_then(|t| t.child("entities"))
            .into_iter()
            .flat_map(|e| e.children_named("entity"))
            .filter_map(|e| Some((e.attr("name")?, Rect::from_element(e)?)))
            .collect();
        let layout =
            root.child("layouts").and_then(|l| l.children_named("layout").find(|l| layout_name.is_none_or(|n| l.attr("name") == Some(n))));
        let mut entities = Vec::new();
        let mut size = (0, 0);
        for e in layout.and_then(|l| l.child("entities")).into_iter().flat_map(|e| e.children_named("entity")) {
            let (Some(name), Some(region)) = (e.attr("name"), Rect::from_element(e)) else { continue };
            let Some(&source) = sources.get(name) else { continue };
            let scale = e.child("scale");
            size = (size.0.max(region.x + region.w), size.1.max(region.y + region.h));
            entities.push(SkinEntity {
                source,
                region,
                horizontal: Scale::parse(scale.and_then(|s| s.attr("horizontal"))),
                vertical: Scale::parse(scale.and_then(|s| s.attr("vertical"))),
            });
        }
        Ok(Self { asset: asset.into(), entities, size })
    }

    pub fn layout(&self, target: Rect, out: &mut Vec<Piece>) {
        let (dw, dh) = (target.w - self.size.0, target.h - self.size.1);
        for e in &self.entities {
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
            if r.w >= 1 && r.h >= 1 {
                out.push(Piece { source: e.source, dest: r, tiled: e.horizontal == Scale::Tiled || e.vertical == Scale::Tiled });
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct Descriptions {
    skins: AHashMap<(Box<str>, i32), Box<str>>,
}

impl Descriptions {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let root = dom::parse(xml)?;
        let mut skins = AHashMap::new();
        fn walk(e: &Element, out: &mut AHashMap<(Box<str>, i32), Box<str>>) {
            if e.name == "window"
                && e.attr("renderer") == Some("skin")
                && let (Some(kind), Some(asset)) = (e.attr("type"), e.attr("asset"))
            {
                out.insert((kind.into(), e.num("style").unwrap_or(0) as i32), asset.into());
            }
            e.children.iter().for_each(|c| walk(c, out));
        }
        walk(&root, &mut skins);
        Ok(Self { skins })
    }

    pub fn skin_asset(&self, kind: &str, style: i32) -> Option<&str> {
        self.skins.get(&(Box::from(kind), style)).or_else(|| self.skins.get(&(Box::from(kind), 0))).map(|s| &**s)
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
        assert_eq!(skin.size, (34, 10));
        let mut out = Vec::new();
        skin.layout(Rect::new(100, 50, 100, 10), &mut out);
        assert_eq!(out[0].dest, Rect::new(100, 50, 10, 10));
        assert_eq!(out[1].dest, Rect::new(110, 50, 80, 10));
        assert_eq!(out[2].dest, Rect::new(190, 50, 10, 10));
        assert_eq!(out[2].source, Rect::new(34, 140, 10, 10));
    }

    #[test]
    fn descriptions_map_type_and_style() {
        let d = Descriptions::parse(r#"<skin><windows><window type="border" style="8" renderer="skin" asset="habbo_skin_border_8_xml" layout="border_8"/></windows></skin>"#).unwrap();
        assert_eq!(d.skin_asset("border", 8), Some("habbo_skin_border_8_xml"));
        assert_eq!(d.skin_asset("border", 99), None);
    }
}
