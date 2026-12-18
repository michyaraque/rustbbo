use ahash::AHashMap;
use ui::skin::{Description, Descriptions, Rect, Scale, Skin, SkinEntity, SkinLayout, StateList, Template};

use crate::Error;
use crate::css::{self, Compound, Rule};

const STYLE: &str = "style-";
const STATE: &str = "--state-";

fn values(rule: &Rule) -> AHashMap<&str, &str> {
    rule.declarations.iter().map(|d| (&*d.property, &*d.value)).collect()
}

fn unquote(value: &str) -> &str {
    value.trim_matches('"')
}

fn color(value: &str) -> Result<u32, Error> {
    let hex = value.strip_prefix('#').filter(|h| h.len() == 8).ok_or_else(|| Error::Css(format!("bad colour `{value}`")))?;
    let raw = u32::from_str_radix(hex, 16).map_err(|_| Error::Css(format!("bad colour `{value}`")))?;
    Ok(raw >> 8)
}

fn element(compound: &Compound) -> Option<(String, i32)> {
    let kind = compound.tag.as_deref()?.strip_prefix(crate::tags::PREFIX)?.replace('-', "_");
    let [class] = compound.classes.as_slice() else { return None };
    Some((kind, class.strip_prefix(STYLE)?.parse().ok()?))
}

pub fn descriptions(source: &str) -> Result<Descriptions, Error> {
    let mut out = Descriptions::default();
    for rule in css::parse(source)?.rules {
        let [compound] = rule.selector.as_slice() else { return Err(Error::Css("element rules name one element".into())) };
        let (kind, style) = element(compound).ok_or_else(|| Error::Css("element rules read ui-<kind>.style-<n>".into()))?;
        let v = values(&rule);
        let skin_renderer = v.get("--renderer").is_none_or(|r| *r == "skin");
        let states = rule
            .declarations
            .iter()
            .filter_map(|d| {
                let name = d.property.strip_prefix(STATE)?;
                let (layout, template) = d.value.split_once(' ')?;
                Some((name.into(), (layout.into(), template.trim().into())))
            })
            .collect();
        let description = Description {
            asset: v.get("--skin").filter(|_| skin_renderer).copied().unwrap_or_default().into(),
            window_layout: v.get("--control").map(|c| (*c).into()),
            color: v.get("--color").map(|c| color(c)).transpose()?,
            layout: v.get("--layout").map(|l| (*l).into()),
            states,
        };
        out.insert(&kind, style, description);
    }
    Ok(out)
}

fn whole(value: Option<&&str>) -> Result<i32, Error> {
    match value.copied() {
        None | Some("0") => Ok(0),
        Some(v) => v.strip_suffix("px").and_then(|n| n.parse().ok()).ok_or_else(|| Error::Css(format!("bad length `{v}`"))),
    }
}

fn source(value: &str) -> Result<Rect, Error> {
    let parts = value.split_whitespace().map(|p| whole(Some(&p))).collect::<Result<Vec<_>, _>>()?;
    let [x, y, w, h] = parts.as_slice() else { return Err(Error::Css(format!("bad source `{value}`"))) };
    Ok(Rect::new(*x, *y, *w, *h))
}

fn named<'a>(compound: &'a Compound, tag: &str) -> Option<&'a str> {
    let [class] = compound.classes.as_slice() else { return None };
    (compound.tag.as_deref() == Some(tag)).then_some(&**class)
}

fn entity(compound: &Compound) -> Option<&str> {
    let [class] = compound.classes.as_slice() else { return None };
    compound.tag.is_none().then_some(&**class)
}

pub fn skin(source_css: &str) -> Result<Skin, Error> {
    let mut states: StateList = Vec::new();
    let mut templates: Vec<(Box<str>, Template)> = Vec::new();
    let mut layouts: Vec<(Box<str>, Vec<SkinEntity>)> = Vec::new();
    let unknown = |rule: &Rule| Error::Css(format!("unknown skin rule with {} parts", rule.selector.len()));
    for rule in css::parse(source_css)?.rules {
        let v = values(&rule);
        match rule.selector.as_slice() {
            [s] if named(s, "state").is_some() => {
                let layout = v.get("--layout").ok_or_else(|| Error::Css("state without --layout".into()))?;
                let template = v.get("--template").ok_or_else(|| Error::Css("state without --template".into()))?;
                states.push((named(s, "state").unwrap_or_default().into(), (*layout).into(), (*template).into()));
            }
            [l] if named(l, "layout").is_some() => layouts.push((named(l, "layout").unwrap_or_default().into(), Vec::new())),
            [l, e] if named(l, "layout").is_some() && entity(e).is_some() => {
                let name = named(l, "layout").unwrap_or_default();
                let at = layouts.iter().position(|(n, _)| &**n == name).ok_or_else(|| Error::Css(format!("layout {name} used before its rule")))?;
                let region = Rect::new(whole(v.get("left"))?, whole(v.get("top"))?, whole(v.get("width"))?, whole(v.get("height"))?);
                layouts[at].1.push(SkinEntity {
                    name: entity(e).unwrap_or_default().into(),
                    colorize: v.get("--colorize") != Some(&"false"),
                    region,
                    horizontal: Scale::parse(v.get("--horizontal").copied()),
                    vertical: Scale::parse(v.get("--vertical").copied()),
                });
            }
            [t] if named(t, "template").is_some() => {
                let asset = v.get("--image").map(|i| unquote(i)).unwrap_or_default();
                templates.push((named(t, "template").unwrap_or_default().into(), Template { asset: asset.into(), sources: AHashMap::new() }));
            }
            [t, e] if named(t, "template").is_some() && entity(e).is_some() => {
                let name = named(t, "template").unwrap_or_default();
                let at = templates.iter().position(|(n, _)| &**n == name).ok_or_else(|| Error::Css(format!("template {name} used before its rule")))?;
                let rect = source(v.get("--source").ok_or_else(|| Error::Css("entity without --source".into()))?)?;
                templates[at].1.sources.insert(entity(e).unwrap_or_default().into(), rect);
            }
            _ => return Err(unknown(&rule)),
        }
    }
    let layouts = layouts.into_iter().map(|(name, entities)| (name, SkinLayout::new(entities))).collect();
    Ok(Skin::new(states, templates, layouts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_element_rules_into_descriptions() {
        let css = "ui-button.style-1 { --intent: \"black\"; --skin: skin_button; --control: window_layout_button; --layout: button; --color: #418db0ff; --state-default: icon16 icon_0 }\
                   ui-null.style-0 { --renderer: null; --skin: skin_frame }";
        let d = descriptions(css).unwrap();
        let button = d.get("button", 1).unwrap();
        assert_eq!((&*button.asset, button.window_layout.as_deref(), button.color), ("skin_button", Some("window_layout_button"), Some(0x418db0)));
        assert_eq!(button.states.get("default").map(|(l, t)| (&**l, &**t)), Some(("icon16", "icon_0")));
        assert_eq!(&*d.get("null", 0).unwrap().asset, "");
    }

    #[test]
    fn reads_states_layouts_and_templates_into_a_skin() {
        let css = "state.default { --layout: b; --template: t }\
                   layout.b {} layout.b .l { width: 10px; height: 10px } layout.b .c { left: 10px; width: 14px; height: 10px; --horizontal: stretch }\
                   template.t { --image: sheet_png } template.t .l { --source: 10px 140px 10px 10px } template.t .c { --source: 20px 140px 14px 10px }";
        let skin = skin(css).unwrap();
        assert_eq!((&*skin.asset, skin.size()), ("sheet_png", (24, 10)));
        let mut out = Vec::new();
        skin.layout(None, ui::skin::State::Default, Rect::new(0, 0, 30, 10), &mut out);
        assert_eq!(out[1].dest, Rect::new(10, 0, 20, 10));
    }
}
