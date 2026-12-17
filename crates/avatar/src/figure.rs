use ahash::AHashMap;
use serde_json::Value;

use crate::kind::PartKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FigurePart {
    pub kind: PartKind,
    pub id: u32,
    pub color_index: u8,
    pub index: i32,
}

#[derive(Debug, Clone, Default)]
pub struct FigureSet {
    pub parts: Vec<FigurePart>,
    pub hidden: Vec<PartKind>,
}

#[derive(Debug, Clone, Default)]
pub struct SetType {
    pub palette: u32,
    pub sets: AHashMap<u32, FigureSet>,
}

#[derive(Debug, Default)]
pub struct FigureData {
    types: AHashMap<PartKind, SetType>,
    palettes: AHashMap<u32, AHashMap<u32, u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FigureEntry {
    pub kind: PartKind,
    pub set: u32,
    pub colors: Vec<u32>,
}

pub fn parse_figure(figure: &str) -> Vec<FigureEntry> {
    figure
        .split('.')
        .filter_map(|item| {
            let mut fields = item.split('-');
            let kind = PartKind::new(fields.next()?)?;
            let set = fields.next()?.trim().parse().ok()?;
            let colors = fields.filter_map(|c| c.trim().parse().ok()).collect();
            Some(FigureEntry { kind, set, colors })
        })
        .collect()
}

fn list(v: Option<&Value>) -> Vec<&Value> {
    match v {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(o @ Value::Object(_)) => vec![o],
        _ => Vec::new(),
    }
}

fn num(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

impl FigureData {
    pub fn parse_json(text: &str) -> Result<Self, serde_json::Error> {
        let root: Value = serde_json::from_str(text)?;
        let data = root.get("figuredata").unwrap_or(&root);
        let mut out = Self::default();
        for palette in list(data.get("colors").and_then(|c| c.get("palette"))) {
            let Some(id) = num(palette.get("id")) else { continue };
            let colors = list(palette.get("color"))
                .into_iter()
                .filter_map(|c| Some((num(c.get("id"))? as u32, u32::from_str_radix(c.get("content")?.as_str()?.trim(), 16).ok()?)))
                .collect();
            out.palettes.insert(id as u32, colors);
        }
        for settype in list(data.get("sets").and_then(|s| s.get("settype"))) {
            let Some(kind) = settype.get("type").and_then(Value::as_str).and_then(PartKind::new) else { continue };
            let mut entry = SetType { palette: num(settype.get("paletteid")).unwrap_or(0) as u32, sets: AHashMap::new() };
            for set in list(settype.get("set")) {
                let Some(id) = num(set.get("id")) else { continue };
                let mut parts: Vec<FigurePart> = list(set.get("part"))
                    .into_iter()
                    .filter_map(|p| {
                        Some(FigurePart {
                            kind: PartKind::new(p.get("type")?.as_str()?)?,
                            id: num(p.get("id"))? as u32,
                            color_index: num(p.get("colorindex")).unwrap_or(0) as u8,
                            index: num(p.get("index")).unwrap_or(0) as i32,
                        })
                    })
                    .collect();
                parts.sort_by(|a, b| a.kind.cmp(&b.kind).then(b.index.cmp(&a.index)));
                let hidden = list(set.get("hiddenlayers").and_then(|h| h.get("layer")))
                    .into_iter()
                    .filter_map(|l| l.get("parttype").and_then(Value::as_str).and_then(PartKind::new))
                    .collect();
                entry.sets.insert(id as u32, FigureSet { parts, hidden });
            }
            out.types.insert(kind, entry);
        }
        Ok(out)
    }

    pub fn set(&self, kind: PartKind, id: u32) -> Option<(&SetType, &FigureSet)> {
        let t = self.types.get(&kind)?;
        Some((t, t.sets.get(&id)?))
    }

    pub fn has_palette(&self, palette: u32) -> bool {
        self.palettes.contains_key(&palette)
    }

    pub fn color(&self, palette: u32, id: u32) -> Option<u32> {
        self.palettes.get(&palette)?.get(&id).copied()
    }

    pub fn part_color(&self, figure: &[FigureEntry], kind: PartKind) -> Option<u32> {
        let entry = figure.iter().find(|e| e.kind == kind)?;
        let settype = self.types.get(&kind)?;
        self.color(settype.palette, *entry.colors.first()?)
    }

    pub fn set_count(&self) -> usize {
        self.types.values().map(|t| t.sets.len()).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LibraryId(u16);

#[derive(Debug, Default)]
pub struct FigureMap {
    libraries: Vec<(Box<str>, Box<str>)>,
    names: AHashMap<Box<str>, u16>,
    parts: AHashMap<(PartKind, u32), u16>,
    extra: AHashMap<(PartKind, u32), Vec<u16>>,
}

impl FigureMap {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        use quick_xml::events::Event;
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut out = Self::default();
        loop {
            match reader.read_event()? {
                Event::Start(e) | Event::Empty(e) => {
                    let attr = |name: &str| {
                        e.try_get_attribute(name)
                            .ok()
                            .flatten()
                            .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
                            .map(|v| v.into_owned())
                    };
                    match e.name().as_ref() {
                        "lib" => {
                            if let Some(id) = attr("id") {
                                out.add_library(&id, &attr("revision").unwrap_or_default());
                            }
                        }
                        "part" => {
                            let (Some(kind), Some(id)) =
                                (attr("type").and_then(|k| PartKind::new(&k)), attr("id").and_then(|i| i.parse().ok()))
                            else {
                                continue;
                            };
                            if let Some(lib) = out.libraries.len().checked_sub(1) {
                                let lib = lib as u16;
                                match out.parts.get(&(kind, id)) {
                                    None => {
                                        out.parts.insert((kind, id), lib);
                                    }
                                    Some(&first) if first != lib => {
                                        let extra = out.extra.entry((kind, id)).or_default();
                                        if !extra.contains(&lib) {
                                            extra.push(lib);
                                        }
                                    }
                                    Some(_) => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        out.parts.shrink_to_fit();
        Ok(out)
    }

    pub fn add_library(&mut self, name: &str, revision: &str) -> LibraryId {
        if let Some(&i) = self.names.get(name) {
            return LibraryId(i);
        }
        self.libraries.push((name.into(), revision.into()));
        let id = (self.libraries.len() - 1) as u16;
        self.names.insert(name.into(), id);
        LibraryId(id)
    }

    pub fn library(&self, kind: PartKind, id: u32) -> Option<LibraryId> {
        self.parts.get(&(kind, id)).map(|&i| LibraryId(i))
    }

    pub fn libraries(&self, kind: PartKind, id: u32) -> impl Iterator<Item = LibraryId> + '_ {
        let first = self.parts.get(&(kind, id)).copied();
        let extra = self.extra.get(&(kind, id)).map(Vec::as_slice).unwrap_or_default();
        first.into_iter().chain(extra.iter().copied()).map(LibraryId)
    }

    pub fn name(&self, id: LibraryId) -> &str {
        self.libraries.get(id.0 as usize).map_or("", |(n, _)| n)
    }

    pub fn revision(&self, id: LibraryId) -> &str {
        self.libraries.get(id.0 as usize).map_or("", |(_, r)| r)
    }

    pub fn find(&self, name: &str) -> Option<LibraryId> {
        self.names.get(name).map(|&i| LibraryId(i))
    }

    pub fn len(&self) -> usize {
        self.libraries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.libraries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_figures_sets_and_maps() {
        assert_eq!(
            parse_figure("hd-180-1.hr-115-42.wa-2007-"),
            vec![
                FigureEntry { kind: crate::kind!("hd"), set: 180, colors: vec![1] },
                FigureEntry { kind: crate::kind!("hr"), set: 115, colors: vec![42] },
                FigureEntry { kind: crate::kind!("wa"), set: 2007, colors: vec![] },
            ]
        );
        let data = FigureData::parse_json(
            r#"{"figuredata":{"colors":{"palette":[{"id":1,"color":[{"id":1,"content":"FFCB98"}]}]},
               "sets":{"settype":[{"type":"hd","paletteid":1,"set":[{"id":180,"part":[{"type":"hd","id":1,"colorindex":1},{"type":"bd","id":1,"colorindex":1}]}]},
                                  {"type":"ha","paletteid":1,"set":{"id":5,"part":{"type":"ha","id":5,"colorindex":0},"hiddenlayers":{"layer":{"parttype":"hr"}}}}]}}}"#,
        )
        .unwrap();
        let (t, s) = data.set(crate::kind!("hd"), 180).unwrap();
        assert_eq!(s.parts.len(), 2);
        assert_eq!(data.color(t.palette, 1), Some(0xFFCB98));
        assert_eq!(data.set(crate::kind!("ha"), 5).unwrap().1.hidden, vec![crate::kind!("hr")]);
        let map = FigureMap::parse(r#"<map><lib id="hh_human_body" revision="1"><part id="1" type="bd"/><part id="1" type="hd"/></lib><lib id="hair_M_x" revision="7"><part id="115" type="hr"/></lib></map>"#).unwrap();
        let hair = map.library(crate::kind!("hr"), 115).unwrap();
        assert_eq!((map.name(hair), map.revision(hair)), ("hair_M_x", "7"));
        assert_eq!(map.library(crate::kind!("bd"), 1), map.find("hh_human_body"));
        let multi = FigureMap::parse(
            r#"<map><lib id="a" revision="1"><part id="7" type="ea"/></lib><lib id="b" revision="2"><part id="7" type="ea"/></lib></map>"#,
        )
        .unwrap();
        let names: Vec<&str> = multi.libraries(crate::kind!("ea"), 7).map(|l| multi.name(l)).collect();
        assert_eq!(names, vec!["a", "b"]);
    }
}
