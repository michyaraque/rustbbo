use taffy::style::{
    AlignItems, Dimension, Display, FlexDirection, JustifyContent, LengthPercentage, LengthPercentageAuto, Position, Style,
};
use ui::style::DynamicStyle;

use crate::Error;
use crate::css::Declaration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Placement {
    pub absolute: bool,
    pub left: Option<i32>,
    pub top: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub width_limits: (Option<i32>, Option<i32>),
    pub height_limits: (Option<i32>, Option<i32>),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Paint {
    pub color: Option<(u32, u8)>,
    pub background: bool,
    pub blend: Option<f32>,
    pub clipping: Option<bool>,
    pub dynamic: Option<DynamicStyle>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Computed {
    pub layout: Style,
    pub padding: [f32; 4],
    pub visible: bool,
    pub placement: Placement,
    pub paint: Paint,
    pub text_style: Option<Box<str>>,
    pub skin_style: Option<i32>,
    pub text_color: Option<u32>,
    pub font_face: Option<Box<str>>,
    pub font_size: Option<u32>,
    pub wrap: Option<bool>,
    pub margins: Option<[i32; 4]>,
    pub bold: Option<bool>,
    pub italic: bool,
    pub underline: bool,
    pub align: Option<TextAlign>,
}

impl Default for Computed {
    fn default() -> Self {
        Self {
            layout: Style { display: Display::Flex, flex_direction: FlexDirection::Column, ..Style::default() },
            padding: [0.0; 4],
            visible: true,
            placement: Placement::default(),
            paint: Paint::default(),
            text_style: None,
            skin_style: None,
            text_color: None,
            font_face: None,
            font_size: None,
            wrap: None,
            margins: None,
            bold: None,
            italic: false,
            underline: false,
            align: None,
        }
    }
}

fn pixels(value: &str) -> Option<f32> {
    match value {
        "0" => Some(0.0),
        v => v.strip_suffix("px")?.parse::<i32>().ok().map(|n| n as f32),
    }
}

fn percent(value: &str) -> Option<f32> {
    value.strip_suffix('%')?.parse::<f32>().ok().map(|p| p / 100.0)
}

fn length(value: &str) -> Option<LengthPercentage> {
    pixels(value).map(LengthPercentage::length).or_else(|| percent(value).map(LengthPercentage::percent))
}

fn dimension(value: &str) -> Option<Dimension> {
    match value {
        "auto" => Some(Dimension::auto()),
        v => pixels(v).map(Dimension::length).or_else(|| percent(v).map(Dimension::percent)),
    }
}

fn margin(value: &str) -> Option<LengthPercentageAuto> {
    match value {
        "auto" => Some(LengthPercentageAuto::auto()),
        v => pixels(v).map(LengthPercentageAuto::length).or_else(|| percent(v).map(LengthPercentageAuto::percent)),
    }
}

fn sides<T: Copy>(value: &str, parse: impl Fn(&str) -> Option<T>) -> Option<[T; 4]> {
    let v = value.split_whitespace().map(parse).collect::<Option<Vec<T>>>()?;
    match v.as_slice() {
        [a] => Some([*a; 4]),
        [y, x] => Some([*y, *x, *y, *x]),
        [t, x, b] => Some([*t, *x, *b, *x]),
        [t, r, b, l] => Some([*t, *r, *b, *l]),
        _ => None,
    }
}

fn justify(value: &str) -> Option<JustifyContent> {
    Some(match value {
        "start" | "flex-start" => JustifyContent::START,
        "end" | "flex-end" => JustifyContent::END,
        "center" => JustifyContent::CENTER,
        "space-between" => JustifyContent::SPACE_BETWEEN,
        "space-around" => JustifyContent::SPACE_AROUND,
        "space-evenly" => JustifyContent::SPACE_EVENLY,
        _ => return None,
    })
}

fn align(value: &str) -> Option<AlignItems> {
    Some(match value {
        "start" | "flex-start" => AlignItems::START,
        "end" | "flex-end" => AlignItems::END,
        "center" => AlignItems::CENTER,
        "stretch" => AlignItems::STRETCH,
        _ => return None,
    })
}

fn color(value: &str) -> Option<u32> {
    let hex = value.strip_prefix('#')?;
    (hex.len() == 6).then(|| u32::from_str_radix(hex, 16).ok()).flatten()
}

fn color_alpha(value: &str) -> Option<(u32, u8)> {
    let hex = value.strip_prefix('#')?;
    let raw = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some((raw, 255)),
        8 => Some((raw >> 8, raw as u8)),
        _ => None,
    }
}

fn whole(value: &str) -> Option<i32> {
    match value {
        "0" => Some(0),
        v => v.strip_suffix("px")?.parse().ok(),
    }
}

impl Computed {
    pub fn apply(&mut self, d: &Declaration) -> Result<(), Error> {
        let v = &*d.value;
        let unsupported = || Error::Unsupported { property: d.property.to_string(), value: v.to_string() };
        let l = &mut self.layout;
        let at = &mut self.placement;
        match &*d.property {
            "position" => {
                at.absolute = match v {
                    "absolute" => true,
                    "relative" | "static" => false,
                    _ => return Err(unsupported()),
                };
                l.position = if at.absolute { Position::Absolute } else { Position::Relative };
            }
            "left" => {
                at.left = Some(whole(v).ok_or_else(unsupported)?);
                l.inset.left = LengthPercentageAuto::length(at.left.unwrap_or(0) as f32);
            }
            "top" => {
                at.top = Some(whole(v).ok_or_else(unsupported)?);
                l.inset.top = LengthPercentageAuto::length(at.top.unwrap_or(0) as f32);
            }
            "background-color" => {
                self.paint.color = Some(color_alpha(v).ok_or_else(unsupported)?);
                self.paint.background = true;
            }
            "--color" => self.paint.color = Some(color_alpha(v).ok_or_else(unsupported)?),
            "--background" => self.paint.background = v.parse().map_err(|_| unsupported())?,
            "opacity" => self.paint.blend = Some(v.parse().map_err(|_| unsupported())?),
            "overflow" => {
                self.paint.clipping = Some(match v {
                    "hidden" => true,
                    "visible" => false,
                    _ => return Err(unsupported()),
                })
            }
            "--dynamic-style" => self.paint.dynamic = Some(DynamicStyle::parse(v).ok_or_else(unsupported)?),
            "font-weight" => {
                self.bold = Some(match v {
                    "bold" => true,
                    "normal" => false,
                    _ => return Err(unsupported()),
                })
            }
            "font-style" => {
                self.italic = match v {
                    "italic" => true,
                    "normal" => false,
                    _ => return Err(unsupported()),
                }
            }
            "text-decoration" => {
                self.underline = match v {
                    "underline" => true,
                    "none" => false,
                    _ => return Err(unsupported()),
                }
            }
            "display" => match v {
                "flex" => self.visible = true,
                "none" => self.visible = false,
                _ => return Err(unsupported()),
            },
            "visibility" => self.visible = v != "hidden",
            "flex-direction" => {
                l.flex_direction = match v {
                    "row" => FlexDirection::Row,
                    "column" => FlexDirection::Column,
                    _ => return Err(unsupported()),
                }
            }
            "gap" => {
                let g = length(v).ok_or_else(unsupported)?;
                l.gap = taffy::geometry::Size { width: g, height: g };
            }
            "row-gap" => l.gap.height = length(v).ok_or_else(unsupported)?,
            "column-gap" => l.gap.width = length(v).ok_or_else(unsupported)?,
            "padding" => self.padding = sides(v, pixels).ok_or_else(unsupported)?,
            "padding-top" => self.padding[0] = pixels(v).ok_or_else(unsupported)?,
            "padding-right" => self.padding[1] = pixels(v).ok_or_else(unsupported)?,
            "padding-bottom" => self.padding[2] = pixels(v).ok_or_else(unsupported)?,
            "padding-left" => self.padding[3] = pixels(v).ok_or_else(unsupported)?,
            "margin" => {
                let [top, right, bottom, left] = sides(v, margin).ok_or_else(unsupported)?;
                l.margin = taffy::geometry::Rect { left, right, top, bottom };
                self.margins = sides(v, whole).map(|[t, r, b, l]| [l, t, r, b]);
            }
            "width" => {
                l.size.width = dimension(v).ok_or_else(unsupported)?;
                at.width = whole(v);
            }
            "height" => {
                l.size.height = dimension(v).ok_or_else(unsupported)?;
                at.height = whole(v);
            }
            "min-width" => {
                l.min_size.width = margin(v).ok_or_else(unsupported)?;
                at.width_limits.0 = whole(v);
            }
            "min-height" => {
                l.min_size.height = margin(v).ok_or_else(unsupported)?;
                at.height_limits.0 = whole(v);
            }
            "max-width" => {
                l.max_size.width = margin(v).ok_or_else(unsupported)?;
                at.width_limits.1 = whole(v);
            }
            "max-height" => {
                l.max_size.height = margin(v).ok_or_else(unsupported)?;
                at.height_limits.1 = whole(v);
            }
            "justify-content" => l.justify_content = justify(v).ok_or_else(unsupported)?,
            "align-items" => l.align_items = align(v).ok_or_else(unsupported)?,
            "align-self" => l.align_self = Some(align(v).ok_or_else(unsupported)?),
            "flex-grow" => l.flex_grow = v.parse().map_err(|_| unsupported())?,
            "flex-shrink" => l.flex_shrink = v.parse().map_err(|_| unsupported())?,
            "color" => self.text_color = Some(color(v).ok_or_else(unsupported)?),
            "font-family" => self.font_face = Some(v.trim_matches(['"', '\'']).into()),
            "font-size" => self.font_size = Some(pixels(v).ok_or_else(unsupported)? as u32),
            "font" => {
                let (size, face) = v.split_once(' ').ok_or_else(unsupported)?;
                self.font_size = Some(pixels(size).ok_or_else(unsupported)? as u32);
                self.font_face = Some(face.trim().trim_matches(['"', '\'']).into());
            }
            "white-space" => {
                self.wrap = Some(match v {
                    "normal" => true,
                    "nowrap" => false,
                    _ => return Err(unsupported()),
                })
            }
            "text-align" => {
                self.align = Some(match v {
                    "left" => TextAlign::Left,
                    "center" => TextAlign::Center,
                    "right" => TextAlign::Right,
                    _ => return Err(unsupported()),
                })
            }
            "--text-style" => self.text_style = Some(v.into()),
            "--skin-style" => self.skin_style = Some(v.parse().map_err(|_| unsupported())?),
            _ => return Err(unsupported()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(property: &str, value: &str) -> Declaration {
        Declaration { property: property.into(), value: value.into() }
    }

    #[test]
    fn applies_layout_and_text_properties() {
        let mut c = Computed::default();
        for (p, v) in [("padding", "10px 4px"), ("gap", "4px"), ("width", "160px"), ("font", "9px Volter"), ("color", "#000000")] {
            c.apply(&decl(p, v)).unwrap();
        }
        assert_eq!(c.padding, [10.0, 4.0, 10.0, 4.0]);
        assert_eq!(c.layout.size.width, Dimension::length(160.0));
        assert_eq!((c.font_face.as_deref(), c.font_size, c.text_color), (Some("Volter"), Some(9), Some(0)));
    }

    #[test]
    fn rejects_unknown_properties_and_fractional_pixels() {
        let mut c = Computed::default();
        assert!(c.apply(&decl("transform", "rotate(4deg)")).is_err());
        assert!(c.apply(&decl("width", "10.5px")).is_err());
        assert!(c.apply(&decl("width", "10em")).is_err());
    }
}
