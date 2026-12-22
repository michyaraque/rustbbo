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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SetGender {
    Male,
    Female,
    #[default]
    Unisex,
}

impl SetGender {
    pub fn parse(code: &str) -> Self {
        match code {
            "M" | "m" => Self::Male,
            "F" | "f" => Self::Female,
            _ => Self::Unisex,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FigureSet {
    pub parts: Vec<FigurePart>,
    pub hidden: Vec<PartKind>,
    pub gender: SetGender,
    pub club: i32,
    pub colorable: bool,
    pub selectable: bool,
    pub preselectable: bool,
    pub sellable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SetType {
    pub palette: u32,
    pub sets: AHashMap<u32, FigureSet>,
    pub mandatory_male: [bool; 2],
    pub mandatory_female: [bool; 2],
    pub(crate) order: Vec<u32>,
}

impl SetType {
    fn mandatory(&self, gender: SetGender) -> Option<[bool; 2]> {
        match gender {
            SetGender::Male => Some(self.mandatory_male),
            SetGender::Female => Some(self.mandatory_female),
            SetGender::Unisex => None,
        }
    }

    pub fn default_set(&self, gender: SetGender) -> Option<u32> {
        let fits = |set: &FigureSet| set.club == 0 && (set.gender == gender || set.gender == SetGender::Unisex);
        self.order.iter().rev().copied().find(|id| self.sets.get(id).is_some_and(fits))
    }

    pub fn ordered(&self) -> impl Iterator<Item = (u32, &FigureSet)> {
        self.order.iter().filter_map(|id| Some((*id, self.sets.get(id)?)))
    }

    pub fn optional_from(&self, gender: SetGender) -> Option<i32> {
        self.mandatory(gender)?.iter().position(|mandatory| !mandatory).map(|level| level as i32)
    }

    pub fn is_mandatory(&self, gender: SetGender, club_level: i32) -> bool {
        self.mandatory(gender).is_some_and(|flags| flags[club_level.clamp(0, 1) as usize])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteColor {
    pub id: u32,
    pub index: i32,
    pub club: i32,
    pub selectable: bool,
    pub rgb: u32,
}

#[derive(Debug, Default)]
pub struct FigureData {
    types: AHashMap<PartKind, SetType>,
    palettes: AHashMap<u32, AHashMap<u32, u32>>,
    palette_colors: AHashMap<u32, Vec<PaletteColor>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

fn color_rgb(v: Option<&Value>) -> u32 {
    match v {
        Some(Value::String(s)) => parse_hex_to_uint32(s.trim()),
        Some(Value::Number(n)) => match (n.as_u64(), n.as_f64()) {
            (Some(u), _) => parse_hex_to_uint32(&u.to_string()),
            (None, Some(f)) => parse_hex_to_uint32(&number_text(f)),
            _ => 0,
        },
        _ => 0,
    }
}

fn number_text(f: f64) -> String {
    if f.abs() < 1e21 {
        return format!("{f}");
    }
    let e = format!("{f:e}");
    match e.split_once('e') {
        Some((m, x)) if !x.starts_with('-') => format!("{m}e+{x}"),
        _ => e,
    }
}

pub(crate) fn parse_hex_to_uint32(text: &str) -> u32 {
    let (negative, rest) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let rest = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")).unwrap_or(rest);
    let digits = rest.find(|c: char| !c.is_ascii_hexdigit()).map_or(rest, |end| &rest[..end]);
    if digits.is_empty() {
        return 0;
    }
    let significant = digits.trim_start_matches('0');
    if significant.len() > 32 {
        return 0;
    }
    let value = u128::from_str_radix(if significant.is_empty() { "0" } else { significant }, 16).unwrap_or(0) as f64;
    let value = if negative { -value } else { value };
    value.rem_euclid(4_294_967_296.0) as u32
}

impl FigureData {
    pub fn parse_json(text: &str) -> Result<Self, serde_json::Error> {
        let root: Value = serde_json::from_str(text)?;
        let data = root.get("figuredata").unwrap_or(&root);
        let mut out = Self::default();
        for palette in list(data.get("colors").and_then(|c| c.get("palette"))) {
            let Some(id) = num(palette.get("id")) else { continue };
            let ordered: Vec<PaletteColor> = list(palette.get("color"))
                .into_iter()
                .filter_map(|c| {
                    Some(PaletteColor {
                        id: num(c.get("id"))? as u32,
                        index: num(c.get("index")).unwrap_or(0) as i32,
                        club: num(c.get("club")).unwrap_or(0) as i32,
                        selectable: num(c.get("selectable")).unwrap_or(0) != 0,
                        rgb: color_rgb(c.get("content")),
                    })
                })
                .collect();
            out.palettes.insert(id as u32, ordered.iter().map(|c| (c.id, c.rgb)).collect());
            out.palette_colors.insert(id as u32, ordered);
        }
        for settype in list(data.get("sets").and_then(|s| s.get("settype"))) {
            let Some(kind) = settype.get("type").and_then(Value::as_str).and_then(PartKind::new) else { continue };
            let flag = |key: &str| num(settype.get(key)).unwrap_or(0) != 0;
            let mut entry = SetType {
                palette: num(settype.get("paletteid")).unwrap_or(0) as u32,
                sets: AHashMap::new(),
                mandatory_male: [flag("mand_m_0"), flag("mand_m_1")],
                mandatory_female: [flag("mand_f_0"), flag("mand_f_1")],
                order: Vec::new(),
            };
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
                let flag = |key: &str| num(set.get(key)).unwrap_or(0) != 0;
                entry.order.push(id as u32);
                entry.sets.insert(
                    id as u32,
                    FigureSet {
                        parts,
                        hidden,
                        gender: SetGender::parse(set.get("gender").and_then(Value::as_str).unwrap_or_default()),
                        club: num(set.get("club")).unwrap_or(0) as i32,
                        colorable: flag("colorable"),
                        selectable: flag("selectable"),
                        preselectable: flag("preselectable"),
                        sellable: flag("sellable"),
                    },
                );
            }
            out.types.insert(kind, entry);
        }
        Ok(out)
    }

    pub fn set(&self, kind: PartKind, id: u32) -> Option<(&SetType, &FigureSet)> {
        let t = self.types.get(&kind)?;
        Some((t, t.sets.get(&id)?))
    }

    pub fn find_set(&self, id: u32) -> Option<(PartKind, &FigureSet)> {
        self.types.iter().find_map(|(kind, t)| t.sets.get(&id).map(|s| (*kind, s)))
    }

    pub fn set_type(&self, kind: PartKind) -> Option<&SetType> {
        self.types.get(&kind)
    }

    pub fn palette_colors(&self, palette: u32) -> &[PaletteColor] {
        self.palette_colors.get(&palette).map_or(&[], Vec::as_slice)
    }

    pub fn mandatory_kinds(&self, gender: SetGender, club_level: i32) -> impl Iterator<Item = PartKind> + '_ {
        self.mandatory_types(gender, club_level).map(|(kind, _)| kind)
    }

    pub(crate) fn mandatory_types(&self, gender: SetGender, club_level: i32) -> impl Iterator<Item = (PartKind, &SetType)> + '_ {
        self.types.iter().filter(move |(_, t)| t.is_mandatory(gender, club_level)).map(|(kind, t)| (*kind, t))
    }

    pub(crate) fn add_colors(&mut self, palette: u32, colors: Vec<PaletteColor>) {
        let known = self.palettes.entry(palette).or_default();
        let mut added: Vec<PaletteColor> = colors.into_iter().filter(|color| !known.contains_key(&color.id)).collect();
        known.extend(added.iter().map(|color| (color.id, color.rgb)));
        let ordered = self.palette_colors.entry(palette).or_default();
        added.append(ordered);
        *ordered = added;
    }

    pub(crate) fn add_type(&mut self, kind: PartKind, mut added: SetType, sets: Vec<(u32, FigureSet)>) {
        let entry = self.types.entry(kind).or_insert_with(|| std::mem::take(&mut added));
        let mut order: Vec<u32> = sets.iter().map(|(id, _)| *id).filter(|id| !entry.sets.contains_key(id)).collect();
        order.append(&mut entry.order);
        entry.order = order;
        for (id, set) in sets {
            entry.sets.entry(id).or_insert(set);
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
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
        assert_eq!(s.gender, SetGender::Unisex);
        let editor = FigureData::parse_json(
            r#"{"figuredata":{"colors":{"palette":[{"id":3,"color":[{"id":61,"index":2,"club":2,"selectable":1,"content":"119911"},{"id":62,"index":1,"club":0,"selectable":0,"content":"222222"}]}]},
               "sets":{"settype":[{"type":"ch","paletteid":3,"mand_m_0":1,"mand_m_1":0,"mand_f_0":1,"mand_f_1":1,
                                   "set":[{"id":215,"gender":"M","club":2,"colorable":1,"selectable":1,"preselectable":1,"sellable":1,"part":{"type":"ch","id":215,"colorindex":1}}]}]}}}"#,
        )
        .unwrap();
        let (shirts, shirt) = editor.set(crate::kind!("ch"), 215).unwrap();
        assert_eq!(
            (shirt.gender, shirt.club, shirt.colorable, shirt.selectable, shirt.preselectable, shirt.sellable),
            (SetGender::Male, 2, true, true, true, true)
        );
        assert!(
            shirts.is_mandatory(SetGender::Male, 0)
                && !shirts.is_mandatory(SetGender::Male, 2)
                && shirts.is_mandatory(SetGender::Female, 1)
        );
        assert_eq!(editor.mandatory_kinds(SetGender::Female, 2).collect::<Vec<_>>(), vec![crate::kind!("ch")]);
        let colors = editor.palette_colors(3);
        assert_eq!((colors[0].id, colors[0].index, colors[0].club, colors[0].selectable, colors[0].rgb), (61, 2, 2, true, 0x119911));
        assert!(!colors[1].selectable);
        assert_eq!(editor.color(3, 62), Some(0x222222));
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

    #[test]
    fn numeric_colour_contents_read_like_the_reference() {
        let data = FigureData::parse_json(
            r#"{"figuredata":{"colors":{"palette":[{"id":3,"color":[{"id":1,"content":"AbCdEf"},{"id":2,"content":123456},{"id":3,"content":1234E5},{"id":4,"content":7.5e40},{"id":5}]}]},"sets":{"settype":[]}}}"#,
        )
        .unwrap();
        let colors: Vec<u32> = (1..=5).map(|id| data.color(3, id).unwrap()).collect();
        assert_eq!(colors, vec![0xABCDEF, 0x123456, 0x23400000, 7, 0]);
    }
}
