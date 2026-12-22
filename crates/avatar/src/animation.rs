use ahash::AHashMap;
use quick_xml::events::Event;

use crate::data::BodyPart;
use crate::kind::PartKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub number: u8,
    pub apd: Option<Box<str>>,
}

fn cycle<T: PartialEq>(list: &[T]) -> usize {
    let repeats = |length: &usize| list.len().is_multiple_of(*length) && list.iter().zip(&list[*length..]).all(|(a, b)| a == b);
    (1..list.len()).find(repeats).unwrap_or(list.len().max(1))
}

#[derive(Debug, Default)]
struct Action {
    parts: AHashMap<PartKind, Vec<Frame>>,
    offsets: AHashMap<i32, Vec<(u8, BodyPart, i32, i32)>>,
    frame_indexes: Vec<i32>,
    frame_count: usize,
}

impl Action {
    fn period(&self) -> usize {
        let varying = |frames: &&Vec<Frame>| frames.iter().any(|frame| *frame != frames[0]);
        let frames = self.parts.values().filter(varying).map(Vec::len).max().unwrap_or(1);
        let moves = !self.offsets.is_empty() && self.frame_indexes.iter().any(|index| *index != self.frame_indexes[0]);
        frames.max(if moves { self.frame_indexes.len() } else { 1 })
    }
}

#[derive(Debug, Default)]
pub struct Animations {
    actions: AHashMap<Box<str>, Action>,
}

impl Animations {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let mut out = Self::default();
        out.append(xml)?;
        Ok(out)
    }

    pub fn append(&mut self, xml: &str) -> Result<(), quick_xml::Error> {
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut action: Option<Box<str>> = None;
        let mut part: Option<PartKind> = None;
        let mut offsets = false;
        let mut offset_frame: Option<i32> = None;
        let mut direction: Option<u8> = None;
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
                    let int = |name: &str| attr(name).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(0);
                    match e.name().as_ref() {
                        "action" => {
                            action = attr("id").map(Into::into);
                            if let Some(a) = &action {
                                self.actions.insert(a.clone(), Action::default());
                            }
                        }
                        "part" => part = attr("set-type").and_then(|t| PartKind::new(&t)),
                        "offsets" => offsets = true,
                        "direction" if offsets => direction = Some(int("id").clamp(0, 7) as u8),
                        "bodypart" if offsets => {
                            let (Some(a), Some(f), Some(d), Some(id)) =
                                (action.as_ref(), offset_frame, direction, attr("id").and_then(|i| BodyPart::parse(&i)))
                            else {
                                continue;
                            };
                            if let Some(act) = self.actions.get_mut(a) {
                                act.offsets.entry(f).or_default().push((d, id, int("dx"), int("dy")));
                            }
                        }
                        "frame" if offsets => {
                            let Some(act) = action.as_ref().and_then(|a| self.actions.get_mut(a)) else { continue };
                            let id = int("id");
                            offset_frame = Some(id);
                            act.frame_count = act.frame_count.max(id.max(0) as usize);
                            let repeats = int("repeats").max(1) as usize;
                            act.frame_indexes.extend(std::iter::repeat_n(id, repeats));
                        }
                        "frame" => {
                            let (Some(a), Some(p)) = (action.as_ref(), part) else { continue };
                            let Some(act) = self.actions.get_mut(a) else { continue };
                            let frame = Frame {
                                number: int("number").clamp(0, 255) as u8,
                                apd: attr("assetpartdefinition").filter(|s| !s.is_empty()).map(Into::into),
                            };
                            let repeats = int("repeats").max(1) as usize;
                            let frames = act.parts.entry(p).or_default();
                            frames.extend(std::iter::repeat_n(frame, repeats));
                            act.frame_count = act.frame_count.max(frames.len());
                        }
                        _ => {}
                    }
                }
                Event::End(e) => match e.name().as_ref() {
                    "action" => action = None,
                    "part" => part = None,
                    "offsets" => offsets = false,
                    "direction" => direction = None,
                    _ => {}
                },
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(())
    }

    pub fn frames(&self, action: &str, part: PartKind) -> Option<&[Frame]> {
        self.actions.get(action)?.parts.get(&part).map(Vec::as_slice)
    }

    pub fn has_action(&self, action: &str) -> bool {
        self.actions.contains_key(action)
    }

    pub fn period(&self, action: &str) -> usize {
        self.actions.get(action).map_or(1, Action::period)
    }

    pub fn cycles(&self, action: &str, holds: impl Fn(PartKind) -> bool) -> impl Iterator<Item = usize> {
        let action = self.actions.get(action);
        let parts = action.into_iter().flat_map(|a| &a.parts).filter(move |(kind, _)| holds(**kind)).map(|(_, frames)| cycle(frames));
        parts.chain(action.map(|a| cycle(&a.frame_indexes)))
    }

    pub fn frame_count(&self, action: &str) -> usize {
        self.actions.get(action).map_or(0, |a| a.frame_count)
    }

    pub fn offset(&self, action: &str, dir: u8, frame: u32, part: BodyPart) -> (i32, i32) {
        let Some(a) = self.actions.get(action) else { return (0, 0) };
        if a.frame_indexes.is_empty() {
            return (0, 0);
        }
        let id = a.frame_indexes[frame as usize % a.frame_indexes.len()];
        a.offsets
            .get(&id)
            .and_then(|list| list.iter().find(|(d, p, _, _)| *d == dir && *p == part))
            .map_or((0, 0), |&(_, _, dx, dy)| (dx, dy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_repeats_after_its_shortest_cycle() {
        assert_eq!((cycle(&[7, 7, 7, 7]), cycle(&[1, 2, 1, 2]), cycle(&[1, 2, 1]), cycle::<u8>(&[])), (1, 2, 3, 1));
    }

    #[test]
    fn parses_frames_with_repeats() {
        let a = Animations::parse(
            r#"<animationSet><action id="Move"><part set-type="bd"><frame number="0" assetpartdefinition="wlk"/><frame number="1" assetpartdefinition="wlk" repeats="2"/></part></action></animationSet>"#,
        )
        .unwrap();
        let f = a.frames("Move", crate::kind!("bd")).unwrap();
        assert_eq!(f.iter().map(|f| f.number).collect::<Vec<_>>(), vec![0, 1, 1]);
        assert_eq!(f[0].apd.as_deref(), Some("wlk"));
        assert!(a.frames("Move", crate::kind!("hd")).is_none());
        assert_eq!(a.frame_count("Move"), 3);
        assert_eq!((a.period("Move"), a.period("Default")), (3, 1));
    }

    #[test]
    fn reads_body_part_offsets_of_the_laugh() {
        let a = Animations::parse(include_str!("../tests/animation.xml")).unwrap();
        assert_eq!(a.offset("Laugh", 2, 0, BodyPart::Head), (0, 1));
        assert_eq!(a.offset("Laugh", 2, 1, BodyPart::Head), (0, 0));
        assert_eq!(a.offset("Laugh", 2, 0, BodyPart::Torso), (0, 0));
        assert_eq!(a.offset("Move", 2, 0, BodyPart::Head), (0, 0));
    }
}
