use ahash::{AHashMap, AHashSet};
use quick_xml::events::Event;

use crate::data::Geometry;
use crate::kind::PartKind;

#[derive(Debug, Clone, PartialEq)]
pub struct ActionDef {
    pub id: Box<str>,
    pub state: Box<str>,
    pub precedence: i32,
    pub main: bool,
    pub geometry: Geometry,
    pub part_set: Box<str>,
    pub apd: Box<str>,
    pub lay_apd: Option<Box<str>>,
}

#[derive(Debug, Default)]
pub struct Actions {
    by_state: AHashMap<Box<str>, ActionDef>,
    state_by_id: AHashMap<Box<str>, Box<str>>,
    part_sets: AHashMap<Box<str>, AHashSet<PartKind>>,
}

fn attributes(e: &quick_xml::events::BytesStart) -> AHashMap<String, String> {
    e.attributes()
        .flatten()
        .filter_map(|a| Some((a.key.as_ref().to_string(), a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()?.into_owned())))
        .collect()
}

fn geometry(name: &str) -> Geometry {
    match name {
        "sitting" => Geometry::Sitting,
        "horizontal" => Geometry::Horizontal,
        _ => Geometry::Vertical,
    }
}

impl Actions {
    pub fn parse(actions_xml: &str, part_sets_xml: &str) -> Result<Self, quick_xml::Error> {
        let mut out = Self::default();
        let mut reader = quick_xml::Reader::from_str(actions_xml);
        loop {
            match reader.read_event()? {
                Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "action" => {
                    let a = attributes(&e);
                    let (Some(id), Some(state)) = (a.get("id"), a.get("state")) else { continue };
                    let def = ActionDef {
                        id: id.as_str().into(),
                        state: state.as_str().into(),
                        precedence: a.get("precedence").and_then(|p| p.parse().ok()).unwrap_or(1000),
                        main: a.get("main").is_some_and(|m| m == "1"),
                        geometry: geometry(a.get("geometrytype").map_or("vertical", String::as_str)),
                        part_set: a.get("activepartset").map_or("figure", String::as_str).into(),
                        apd: a.get("assetpartdefinition").map_or("std", String::as_str).into(),
                        lay_apd: a.get("lay").map(|l| l.as_str().into()),
                    };
                    out.state_by_id.insert(def.id.clone(), def.state.clone());
                    out.by_state.insert(def.state.clone(), def);
                }
                Event::Eof => break,
                _ => {}
            }
        }
        let mut reader = quick_xml::Reader::from_str(part_sets_xml);
        let mut current: Option<Box<str>> = None;
        loop {
            match reader.read_event()? {
                Event::Start(e) | Event::Empty(e) => {
                    let a = attributes(&e);
                    match e.name().as_ref() {
                        "activePartSet" => current = a.get("id").map(|i| i.as_str().into()),
                        "activePart" => {
                            if let (Some(set), Some(kind)) = (current.clone(), a.get("set-type").and_then(|k| PartKind::new(k))) {
                                out.part_sets.entry(set).or_default().insert(kind);
                            }
                        }
                        _ => {}
                    }
                }
                Event::End(e) if e.name().as_ref() == "activePartSet" => current = None,
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(out)
    }

    pub fn get(&self, state: &str) -> Option<&ActionDef> {
        self.by_state.get(state)
    }

    pub fn by_id(&self, id: &str) -> Option<&ActionDef> {
        self.by_state.get(self.state_by_id.get(id)?)
    }

    pub fn active_parts(&self, set: &str) -> Option<&AHashSet<PartKind>> {
        self.part_sets.get(set)
    }

    pub fn len(&self) -> usize {
        self.by_state.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_state.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind;

    #[test]
    fn parses_actions_and_part_sets() {
        let a = Actions::parse(
            r#"<actions><action id="Wave" state="wave" precedence="205" geometrytype="vertical" activepartset="handLeft" assetpartdefinition="wav"/>
               <action id="Sit" state="sit" precedence="103" main="1" geometrytype="sitting" activepartset="sit" assetpartdefinition="sit"/></actions>"#,
            r#"<partSets><activePartSet id="handLeft"><activePart set-type="lh"/><activePart set-type="ls"/></activePartSet></partSets>"#,
        )
        .unwrap();
        let wave = a.get("wave").unwrap();
        assert_eq!((&*wave.apd, wave.precedence, wave.main), ("wav", 205, false));
        assert_eq!(a.get("sit").unwrap().geometry, Geometry::Sitting);
        assert!(a.active_parts("handLeft").unwrap().contains(&kind!("lh")));
    }
}
