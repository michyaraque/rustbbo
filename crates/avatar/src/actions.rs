use ahash::AHashMap;
use quick_xml::events::{BytesStart, Event};

use crate::data::{Geometry, Scale};
use crate::kind::PartKind;
use crate::param::Param;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionType {
    pub animated: bool,
    pub prevents: Vec<Box<str>>,
    pub prevent_head_turn: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionDef {
    pub id: Box<str>,
    pub state: Box<str>,
    pub precedence: i32,
    pub main: bool,
    pub default: bool,
    pub animation: bool,
    pub start_from_zero: bool,
    pub geometry: Geometry,
    pub part_set: Box<str>,
    pub apd: Box<str>,
    pub prevents: Vec<Box<str>>,
    pub prevent_head_turn: bool,
    types: AHashMap<Box<str>, ActionType>,
    params: AHashMap<Box<str>, Box<str>>,
    default_param: Box<str>,
    offsets: Vec<(Scale, u8, [i32; 2], f64)>,
}

impl ActionDef {
    pub fn parameter(&self, value: &str) -> Param {
        if value.is_empty() {
            return Param::default();
        }
        Param::new(self.params.get(value).map_or(&*self.default_param, |v| &**v))
    }

    pub fn type_prevents(&self, param: &str) -> &[Box<str>] {
        if param.is_empty() { &[] } else { self.types.get(param).map_or(&[], |t| t.prevents.as_slice()) }
    }

    pub fn prevents_head_turn(&self, param: &str) -> bool {
        if param.is_empty() {
            return self.prevent_head_turn;
        }
        self.types.get(param).map_or(self.prevent_head_turn, |t| t.prevent_head_turn)
    }

    pub fn is_animated(&self, param: &str) -> bool {
        param.is_empty() || self.types.get(param).is_none_or(|t| t.animated)
    }

    pub fn offsets(&self, scale: Scale, dir: u8) -> Option<([i32; 2], f64)> {
        self.offsets.iter().find(|(s, d, _, _)| *s == scale && *d == dir).map(|(_, _, xy, z)| (*xy, *z))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionId(pub u16);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartDefinition {
    pub flipped: Option<PartKind>,
    pub append_to_figure: bool,
    pub static_id: Option<u32>,
}

#[derive(Debug, Default)]
pub struct Actions {
    defs: Vec<ActionDef>,
    by_state: AHashMap<Box<str>, u16>,
    part_sets: AHashMap<Box<str>, Vec<PartKind>>,
    parts: AHashMap<PartKind, PartDefinition>,
}

fn attributes(e: &BytesStart) -> AHashMap<String, String> {
    e.attributes()
        .flatten()
        .filter_map(|a| Some((a.key.as_ref().to_string(), a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()?.into_owned())))
        .collect()
}

fn flag(a: &AHashMap<String, String>, key: &str) -> bool {
    a.get(key).is_some_and(|v| v == "1" || v == "true")
}

fn list(value: Option<&String>) -> Vec<Box<str>> {
    value.filter(|v| !v.is_empty()).map(|v| v.split(',').map(Into::into).collect()).unwrap_or_default()
}

const BUILT_IN: &str = include_str!("snow_actions.xml");

impl Actions {
    pub fn parse(actions_xml: &str, part_sets_xml: &str) -> Result<Self, quick_xml::Error> {
        let mut out = Self::default();
        out.read_actions(BUILT_IN)?;
        out.read_actions(actions_xml)?;
        out.read_part_sets(part_sets_xml)?;
        Ok(out)
    }

    fn read_actions(&mut self, xml: &str) -> Result<(), quick_xml::Error> {
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut current: Option<usize> = None;
        loop {
            let (e, empty) = match reader.read_event()? {
                Event::Start(e) => (e, false),
                Event::Empty(e) => (e, true),
                Event::End(e) if e.name().as_ref() == "action" => {
                    current = None;
                    continue;
                }
                Event::Eof => return Ok(()),
                _ => continue,
            };
            let a = attributes(&e);
            match e.name().as_ref() {
                "action" => {
                    let Some(state) = a.get("state").filter(|s| !s.is_empty()) else { continue };
                    let def = ActionDef {
                        id: a.get("id").map_or("", String::as_str).into(),
                        state: state.as_str().into(),
                        precedence: a.get("precedence").and_then(|p| p.trim().parse().ok()).unwrap_or(0),
                        main: flag(&a, "main"),
                        default: flag(&a, "isdefault"),
                        animation: flag(&a, "animation"),
                        start_from_zero: a.get("startfromframezero").is_some_and(|v| v == "true"),
                        geometry: a.get("geometrytype").and_then(|g| Geometry::parse(g)).unwrap_or_default(),
                        part_set: a.get("activepartset").map_or("", String::as_str).into(),
                        apd: a.get("assetpartdefinition").map_or("", String::as_str).into(),
                        prevents: list(a.get("prevents")),
                        prevent_head_turn: a.get("preventheadturn").is_some_and(|v| v == "true"),
                        types: AHashMap::new(),
                        params: AHashMap::new(),
                        default_param: "".into(),
                        offsets: Vec::new(),
                    };
                    let index = match self.by_state.get(state.as_str()) {
                        Some(&i) => {
                            self.defs[i as usize] = def;
                            i as usize
                        }
                        None => {
                            self.defs.push(def);
                            self.by_state.insert(state.as_str().into(), (self.defs.len() - 1) as u16);
                            self.defs.len() - 1
                        }
                    };
                    current = (!empty).then_some(index);
                }
                "param" => {
                    let (Some(i), Some(id)) = (current, a.get("id")) else { continue };
                    let value: Box<str> = a.get("value").map_or("", String::as_str).into();
                    if id == "default" {
                        self.defs[i].default_param = value;
                    } else {
                        self.defs[i].params.insert(id.as_str().into(), value);
                    }
                }
                "type" => {
                    let (Some(i), Some(id)) = (current, a.get("id")) else { continue };
                    let kind = ActionType {
                        animated: a.get("animated").is_none_or(|v| v != "false"),
                        prevents: list(a.get("prevents")),
                        prevent_head_turn: a.get("preventheadturn").filter(|v| !v.is_empty()).is_none_or(|v| v == "true" || v == "1"),
                    };
                    self.defs[i].types.insert(id.as_str().into(), kind);
                }
                _ => {}
            }
        }
    }

    fn read_part_sets(&mut self, xml: &str) -> Result<(), quick_xml::Error> {
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut set: Option<Box<str>> = None;
        loop {
            match reader.read_event()? {
                Event::Start(e) | Event::Empty(e) => {
                    let a = attributes(&e);
                    match e.name().as_ref() {
                        "activePartSet" => set = a.get("id").map(|i| i.as_str().into()),
                        "activePart" => {
                            if let (Some(s), Some(kind)) = (set.clone(), a.get("set-type").and_then(|k| PartKind::new(k))) {
                                self.part_sets.entry(s).or_default().push(kind);
                            }
                        }
                        "part" => {
                            let Some(kind) = a.get("set-type").and_then(|k| PartKind::new(k)) else { continue };
                            let flipped = a.get("flipped-set-type").and_then(|k| PartKind::new(k));
                            self.parts.insert(kind, PartDefinition { flipped, append_to_figure: false, static_id: None });
                        }
                        _ => {}
                    }
                }
                Event::End(e) if e.name().as_ref() == "activePartSet" => set = None,
                Event::Eof => break,
                _ => {}
            }
        }
        for kind in [crate::kind!("ri"), crate::kind!("li")] {
            if let Some(p) = self.parts.get_mut(&kind) {
                p.append_to_figure = true;
            }
        }
        Ok(())
    }

    pub fn add_offsets(&mut self, state: &str, xml: &str) -> Result<(), quick_xml::Error> {
        let Some(&i) = self.by_state.get(state) else { return Ok(()) };
        let mut reader = quick_xml::Reader::from_str(xml);
        loop {
            match reader.read_event()? {
                Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "offset" => {
                    let a = attributes(&e);
                    let Some(scale) = a.get("size").and_then(|s| Scale::parse(s)) else { continue };
                    let num = |k: &str| a.get(k).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(0);
                    let z = a.get("z").and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
                    let dir = num("direction").clamp(0, 7) as u8;
                    let offsets = &mut self.defs[i as usize].offsets;
                    offsets.retain(|(s, d, _, _)| !(*s == scale && *d == dir));
                    offsets.push((scale, dir, [num("x"), num("y")], z));
                }
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(())
    }

    pub fn def(&self, id: ActionId) -> &ActionDef {
        &self.defs[id.0 as usize]
    }

    pub fn get(&self, state: &str) -> Option<&ActionDef> {
        self.state(state).map(|i| self.def(i))
    }

    pub fn state(&self, state: &str) -> Option<ActionId> {
        self.by_state.get(state).map(|&i| ActionId(i))
    }

    pub fn by_id(&self, id: &str) -> Option<ActionId> {
        self.defs.iter().position(|d| &*d.id == id).map(|i| ActionId(i as u16))
    }

    pub fn default_action(&self) -> Option<ActionId> {
        self.defs.iter().position(|d| d.default).map(|i| ActionId(i as u16))
    }

    pub fn active_parts(&self, set: &str) -> &[PartKind] {
        self.part_sets.get(set).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn part(&self, kind: PartKind) -> Option<&PartDefinition> {
        self.parts.get(&kind)
    }

    pub fn flipped(&self, kind: PartKind) -> PartKind {
        self.parts.get(&kind).and_then(|p| p.flipped).unwrap_or(kind)
    }

    pub fn len(&self) -> usize {
        self.defs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind;

    #[test]
    fn parses_actions_types_params_and_part_sets() {
        let mut a = Actions::parse(
            r#"<actions><action id="Wave" state="wave" precedence="205" geometrytype="vertical" activepartset="handLeft" assetpartdefinition="wav" prevents="dance"/>
               <action id="Lay" state="lay" precedence="100" main="1" geometrytype="horizontal" activepartset="figure" assetpartdefinition="lay"/>
               <action id="AvatarEffect" state="fx" precedence="220" animation="1" assetpartdefinition="std" prevents="dance">
                 <type id="5" prevents="usei,cri"/><type id="11" animated="false"/><type id="32" animated="false" preventheadturn="true"/></action>
               <action id="CarryItem" state="cri" precedence="205" activepartset="handRight" assetpartdefinition="crr">
                 <param id="default" value="1"/><param id="2" value="2"/></action></actions>"#,
            include_str!("../tests/partsets.xml"),
        )
        .unwrap();
        a.add_offsets("lay", include_str!("../tests/action_offset_lay.xml")).unwrap();
        let wave = a.get("wave").unwrap();
        assert_eq!((&*wave.apd, wave.precedence, wave.main, wave.prevents.len()), ("wav", 205, false, 1));
        let lay = a.get("lay").unwrap();
        assert_eq!(lay.geometry, Geometry::Horizontal);
        assert_eq!(lay.offsets(Scale::Large, 4), Some(([-17, 17], -0.9)));
        let fx = a.get("fx").unwrap();
        assert_eq!(fx.type_prevents("5").len(), 2);
        assert!(!fx.is_animated("11") && fx.is_animated("2"));
        assert!(fx.prevents_head_turn("32") && fx.prevents_head_turn("5") && !fx.prevents_head_turn("2"));
        let carry = a.get("cri").unwrap();
        assert_eq!((carry.parameter("2").as_str(), carry.parameter("44").as_str(), carry.parameter("").as_str()), ("2", "1", ""));
        assert!(a.active_parts("handLeft").contains(&kind!("lh")));
        assert_eq!(a.flipped(kind!("rh")), kind!("lh"));
        assert!(a.part(kind!("ri")).unwrap().append_to_figure);
    }
}
