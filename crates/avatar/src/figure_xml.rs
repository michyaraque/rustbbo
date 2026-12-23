use quick_xml::events::{BytesStart, Event};

use crate::figure::{FigureData, FigurePart, FigureSet, PaletteColor, SetGender, SetType};
use crate::kind::PartKind;

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    let value = e.try_get_attribute(name).ok().flatten()?;
    value.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned())
}

fn number(e: &BytesStart, name: &str) -> i32 {
    attr(e, name).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

fn flag(e: &BytesStart, name: &str) -> bool {
    number(e, name) != 0
}

fn part_kind(e: &BytesStart, name: &str) -> Option<PartKind> {
    PartKind::new(&attr(e, name)?)
}

fn parse_hex_to_uint32(text: &str) -> u32 {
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

struct OpenType {
    kind: PartKind,
    set_type: SetType,
    sets: Vec<(u32, FigureSet)>,
}

#[derive(Default)]
struct Reading {
    palette: Option<(u32, Vec<PaletteColor>)>,
    set_type: Option<OpenType>,
    set: Option<(u32, FigureSet)>,
}

impl Reading {
    fn start(&mut self, e: &BytesStart) {
        match e.name().as_ref() {
            "palette" => self.palette = Some((number(e, "id") as u32, Vec::new())),
            "color" => {
                if let Some((_, colors)) = self.palette.as_mut() {
                    colors.push(PaletteColor {
                        id: number(e, "id") as u32,
                        index: number(e, "index"),
                        club: number(e, "club"),
                        selectable: flag(e, "selectable"),
                        rgb: 0,
                    });
                }
            }
            "settype" => {
                let set_type = SetType {
                    palette: number(e, "paletteid") as u32,
                    mandatory_male: [flag(e, "mand_m_0"), flag(e, "mand_m_1")],
                    mandatory_female: [flag(e, "mand_f_0"), flag(e, "mand_f_1")],
                    ..SetType::default()
                };
                self.set_type = part_kind(e, "type").map(|kind| OpenType { kind, set_type, sets: Vec::new() });
            }
            "set" => {
                let set = FigureSet {
                    gender: SetGender::parse(&attr(e, "gender").unwrap_or_default()),
                    club: number(e, "club"),
                    colorable: flag(e, "colorable"),
                    selectable: flag(e, "selectable"),
                    preselectable: flag(e, "preselectable"),
                    sellable: flag(e, "sellable"),
                    ..FigureSet::default()
                };
                self.set = Some((number(e, "id") as u32, set));
            }
            "part" => {
                if let (Some((_, set)), Some(kind)) = (self.set.as_mut(), part_kind(e, "type")) {
                    let (color_index, index) = (number(e, "colorindex") as u8, number(e, "index"));
                    set.parts.push(FigurePart { kind, id: number(e, "id") as u32, color_index, index });
                }
            }
            "layer" => {
                if let (Some((_, set)), Some(kind)) = (self.set.as_mut(), part_kind(e, "parttype")) {
                    set.hidden.push(kind);
                }
            }
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        if let Some(color) = self.palette.as_mut().and_then(|(_, colors)| colors.last_mut())
            && !text.trim().is_empty()
        {
            color.rgb = parse_hex_to_uint32(text.trim());
        }
    }

    fn end(&mut self, name: &str, data: &mut FigureData) {
        match name {
            "palette" => {
                if let Some((id, colors)) = self.palette.take() {
                    data.add_colors(id, colors);
                }
            }
            "set" => {
                if let (Some((id, mut set)), Some(open)) = (self.set.take(), self.set_type.as_mut()) {
                    set.parts.sort_by(|a, b| a.kind.cmp(&b.kind).then(b.index.cmp(&a.index)));
                    open.sets.push((id, set));
                }
            }
            "settype" => {
                if let Some(OpenType { kind, set_type, sets }) = self.set_type.take() {
                    data.add_type(kind, set_type, sets);
                }
            }
            _ => {}
        }
    }
}

impl FigureData {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let mut out = Self::default();
        out.add_built_in(xml)?;
        Ok(out)
    }

    pub fn add_built_in(&mut self, xml: &str) -> Result<(), quick_xml::Error> {
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut reading = Reading::default();
        loop {
            match reader.read_event()? {
                Event::Start(e) => reading.start(&e),
                Event::Empty(e) => {
                    reading.start(&e);
                    reading.end(e.name().as_ref(), self);
                }
                Event::Text(t) => reading.text(&t.xml_content(quick_xml::XmlVersion::Implicit1_0)),
                Event::End(e) => reading.end(e.name().as_ref(), self),
                Event::Eof => return Ok(()),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_that_look_like_numbers_keep_their_digits() {
        let data = FigureData::parse(
            r#"<figuredata><colors><palette id="2"><color id="1">1234e5</color><color id="2">135E1F</color><color id="3">012E34</color>
               <color id="4">123456</color><color id="5">AbCdEf</color><color id="6"/></palette></colors><sets/></figuredata>"#,
        )
        .unwrap();
        let colors: Vec<u32> = (1..=6).filter_map(|id| data.color(2, id)).collect();
        assert_eq!(colors, [0x1234E5, 0x135E1F, 0x012E34, 0x123456, 0xABCDEF, 0]);
    }
}
