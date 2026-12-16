use ahash::AHashMap;
use quick_xml::events::Event;

use crate::kind::PartKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub number: u8,
    pub apd: Option<Box<str>>,
}

#[derive(Debug, Default)]
pub struct Animations {
    actions: AHashMap<Box<str>, AHashMap<PartKind, Vec<Frame>>>,
}

impl Animations {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut out = Self::default();
        let mut action: Option<Box<str>> = None;
        let mut part: Option<PartKind> = None;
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
                        "action" => action = attr("id").map(Into::into),
                        "part" => part = attr("set-type").and_then(|t| PartKind::new(&t)),
                        "frame" => {
                            let (Some(a), Some(p)) = (action.clone(), part) else { continue };
                            let frame = Frame {
                                number: attr("number").and_then(|n| n.parse().ok()).unwrap_or(0),
                                apd: attr("assetpartdefinition").filter(|s| !s.is_empty()).map(Into::into),
                            };
                            let repeats = attr("repeats").and_then(|n| n.parse::<usize>().ok()).unwrap_or(1).max(1);
                            let frames = out.actions.entry(a).or_default().entry(p).or_default();
                            frames.extend(std::iter::repeat_n(frame, repeats));
                        }
                        _ => {}
                    }
                }
                Event::End(e) => match e.name().as_ref() {
                    "action" => action = None,
                    "part" => part = None,
                    _ => {}
                },
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(out)
    }

    pub fn frames(&self, action: &str, part: PartKind) -> Option<&[Frame]> {
        self.actions.get(action)?.get(&part).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
