use ahash::AHashMap;
use quick_xml::events::Event;

use crate::data::{BodyPart, DIRECTION_TO_ANGLE, Geometry, Scale};
use crate::kind::PartKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub dx: i32,
    pub dy: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AvatarSet {
    Full,
    Head,
}

#[derive(Debug, Clone)]
struct Item {
    kind: PartKind,
    location: [f64; 3],
    radius: f64,
}

#[derive(Debug, Clone)]
struct Part {
    id: BodyPart,
    location: [f64; 3],
    radius: f64,
    items: Vec<Item>,
}

#[derive(Debug, Default)]
pub struct AvatarGeometry {
    camera: [f64; 3],
    canvases: AHashMap<(Scale, Geometry), Canvas>,
    full: Vec<BodyPart>,
    head: Vec<BodyPart>,
    main: Vec<BodyPart>,
    types: AHashMap<Geometry, Vec<Part>>,
    order_before: Vec<(BodyPart, BodyPart)>,
    order_after: Vec<(BodyPart, BodyPart)>,
    orders: AHashMap<(Geometry, bool, u8), Vec<BodyPart>>,
    items: AHashMap<(Geometry, BodyPart, u8), Vec<(PartKind, f64)>>,
}

const DYNAMIC_RADIUS: f64 = 0.01;

fn rotate(location: [f64; 3], angle: f64) -> [f64; 3] {
    if location == [0.0; 3] {
        return location;
    }
    let (sin, cos) = angle.to_radians().sin_cos();
    let [x, y, z] = location;
    [x * cos - z * sin, y, x * sin + z * cos]
}

fn distance(camera: [f64; 3], location: [f64; 3], radius: f64) -> f64 {
    let a = (camera[2] - location[2] - radius).abs();
    let b = (camera[2] - location[2] + radius).abs();
    a.min(b)
}

fn attr(e: &quick_xml::events::BytesStart, name: &str) -> Option<String> {
    e.try_get_attribute(name)
        .ok()
        .flatten()
        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
        .map(|v| v.into_owned())
}

fn float(e: &quick_xml::events::BytesStart, name: &str) -> f64 {
    attr(e, name).and_then(|v| v.trim().parse().ok()).unwrap_or(0.0)
}

fn int(e: &quick_xml::events::BytesStart, name: &str) -> i32 {
    attr(e, name).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

impl AvatarGeometry {
    pub fn parse(xml: &str) -> Result<Self, quick_xml::Error> {
        let mut out = Self { camera: [0.0, 0.0, 10.0], ..Self::default() };
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut camera_axis: Option<usize> = None;
        let mut scale: Option<Scale> = None;
        let mut sets: Vec<(String, bool)> = Vec::new();
        let mut geometry: Option<Geometry> = None;
        let mut part: Option<Part> = None;
        loop {
            let (e, empty) = match reader.read_event()? {
                Event::Start(e) => (e, false),
                Event::Empty(e) => (e, true),
                Event::Text(t) => {
                    if let Some(axis) = camera_axis
                        && let Ok(v) = t.xml_content(quick_xml::XmlVersion::Implicit1_0).trim().parse::<f64>()
                    {
                        out.camera[axis] = v;
                    }
                    continue;
                }
                Event::End(e) => {
                    match e.name().as_ref() {
                        "x" | "y" | "z" => camera_axis = None,
                        "avatarset" => {
                            sets.pop();
                        }
                        "type" => geometry = None,
                        "bodypart" => {
                            if let (Some(g), Some(p)) = (geometry, part.take()) {
                                out.types.entry(g).or_default().push(p);
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                Event::Eof => break,
                _ => continue,
            };
            match e.name().as_ref() {
                "x" => camera_axis = Some(0),
                "y" => camera_axis = Some(1),
                "z" => camera_axis = Some(2),
                "canvas" => scale = attr(&e, "scale").and_then(|s| Scale::parse(&s)),
                "geometry" => {
                    if let (Some(scale), Some(g)) = (scale, attr(&e, "id").and_then(|i| Geometry::parse(&i))) {
                        let canvas = Canvas { width: int(&e, "width"), height: int(&e, "height"), dx: int(&e, "dx"), dy: int(&e, "dy") };
                        out.canvases.insert((scale, g), canvas);
                    }
                }
                "avatarset" => {
                    let main = attr(&e, "main").is_some_and(|m| m == "1" || m == "true");
                    if !empty {
                        sets.push((attr(&e, "id").unwrap_or_default(), main));
                    }
                }
                "type" => geometry = attr(&e, "id").and_then(|i| Geometry::parse(&i)),
                "bodypart" => {
                    let Some(id) = attr(&e, "id").and_then(|i| BodyPart::parse(&i)) else { continue };
                    let Some(g) = geometry else {
                        if sets.iter().any(|(_, main)| *main) {
                            out.main.push(id);
                        }
                        if sets.iter().any(|(s, _)| s == "head") {
                            out.head.push(id);
                        }
                        if sets.iter().any(|(s, _)| s == "full") {
                            out.full.push(id);
                        }
                        continue;
                    };
                    let parsed = Part {
                        id,
                        location: [float(&e, "x"), float(&e, "y"), float(&e, "z")],
                        radius: float(&e, "radius"),
                        items: Vec::new(),
                    };
                    if let Some(b) = attr(&e, "order-before").and_then(|b| BodyPart::parse(&b))
                        && !out.order_before.iter().any(|(p, _)| *p == id)
                    {
                        out.order_before.push((id, b));
                    }
                    if let Some(a) = attr(&e, "order-after").and_then(|a| BodyPart::parse(&a))
                        && !out.order_after.iter().any(|(p, _)| *p == id)
                    {
                        out.order_after.push((id, a));
                    }
                    if empty {
                        out.types.entry(g).or_default().push(parsed);
                    } else {
                        part = Some(parsed);
                    }
                }
                "item" => {
                    if let (Some(p), Some(kind)) = (part.as_mut(), attr(&e, "id").and_then(|i| PartKind::new(&i))) {
                        p.items.push(Item {
                            kind,
                            location: [float(&e, "x"), float(&e, "y"), float(&e, "z")],
                            radius: float(&e, "radius"),
                        });
                    }
                }
                _ => {}
            }
        }
        out.precompute();
        Ok(out)
    }

    fn precompute(&mut self) {
        let geometries: Vec<Geometry> = self.types.keys().copied().collect();
        for g in geometries {
            for dir in 0..8u8 {
                for head in [false, true] {
                    let order = self.compute_order(g, head, dir);
                    self.orders.insert((g, head, dir), order);
                }
                let angle = DIRECTION_TO_ANGLE[dir as usize];
                let parts = self.types.get(&g).map(Vec::as_slice).unwrap_or_default();
                let mut computed = Vec::new();
                for p in parts {
                    let mut items: Vec<(PartKind, f64)> =
                        p.items.iter().map(|i| (i.kind, distance(self.camera, rotate(i.location, angle), i.radius))).collect();
                    items.sort_by(|a, b| a.1.total_cmp(&b.1));
                    computed.push(((g, p.id, dir), items));
                }
                self.items.extend(computed);
            }
        }
    }

    fn compute_order(&self, geometry: Geometry, head: bool, dir: u8) -> Vec<BodyPart> {
        let Some(parts) = self.types.get(&geometry) else { return Vec::new() };
        let set = if head { &self.head } else { &self.full };
        let angle = DIRECTION_TO_ANGLE[dir as usize];
        let mut sorted: Vec<(f64, BodyPart)> = set
            .iter()
            .filter_map(|id| parts.iter().find(|p| p.id == *id))
            .map(|p| (distance(self.camera, rotate(p.location, angle), p.radius), p.id))
            .collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut order: Vec<BodyPart> = sorted.into_iter().map(|(_, id)| id).collect();
        for &(part, before) in &self.order_before {
            if let Some(i) = order.iter().position(|p| *p == part) {
                order.remove(i);
                if let Some(j) = order.iter().position(|p| *p == before) {
                    order.insert(j, part);
                }
            }
        }
        for &(part, after) in &self.order_after {
            if let Some(i) = order.iter().position(|p| *p == part) {
                order.remove(i);
                if let Some(j) = order.iter().position(|p| *p == after) {
                    order.insert(j + 1, part);
                }
            }
        }
        order
    }

    pub fn canvas(&self, scale: Scale, geometry: Geometry) -> Option<Canvas> {
        self.canvases.get(&(scale, geometry)).copied()
    }

    pub fn body_parts(&self, set: AvatarSet, geometry: Geometry, dir: u8) -> &[BodyPart] {
        self.orders.get(&(geometry, set == AvatarSet::Head, dir % 8)).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn is_main(&self, part: BodyPart) -> bool {
        self.main.contains(&part)
    }

    pub fn in_head_set(&self, part: BodyPart) -> bool {
        self.head.contains(&part)
    }

    pub fn body_part_of(&self, geometry: Geometry, kind: PartKind, dynamic: &[DynamicItem]) -> Option<BodyPart> {
        let parts = self.types.get(&geometry)?;
        parts
            .iter()
            .rfind(|p| p.items.iter().any(|i| i.kind == kind))
            .map(|p| p.id)
            .or_else(|| dynamic.iter().find(|d| d.geometry == geometry && d.kind == kind).map(|d| d.part))
    }

    pub fn has_body_part(&self, geometry: Geometry, part: BodyPart) -> bool {
        self.types.get(&geometry).is_some_and(|parts| parts.iter().any(|p| p.id == part))
    }

    pub fn has_item(&self, geometry: Geometry, part: BodyPart, kind: PartKind) -> bool {
        self.types
            .get(&geometry)
            .and_then(|parts| parts.iter().find(|p| p.id == part))
            .is_some_and(|p| p.items.iter().any(|i| i.kind == kind))
    }

    pub fn items(&self, geometry: Geometry, part: BodyPart, dir: u8, dynamic: &[DynamicItem], out: &mut Vec<PartKind>) {
        out.clear();
        let fixed = self.items.get(&(geometry, part, dir % 8)).map(Vec::as_slice).unwrap_or_default();
        let dynamic_distance = distance(self.camera, [0.0; 3], DYNAMIC_RADIUS);
        let mut extra = dynamic.iter().filter(|d| d.geometry == geometry && d.part == part).map(|d| d.kind).peekable();
        for &(kind, dist) in fixed {
            if dist > dynamic_distance {
                out.extend(extra.by_ref());
            }
            out.push(kind);
        }
        out.extend(extra);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicItem {
    pub geometry: Geometry,
    pub part: BodyPart,
    pub kind: PartKind,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind;
    use BodyPart::*;

    pub const GEOMETRY: &str = include_str!("../tests/geometry.xml");

    #[test]
    fn orders_body_parts_like_the_reference_tables() {
        let g = AvatarGeometry::parse(GEOMETRY).unwrap();
        let drawn = |dir: u8| g.body_parts(AvatarSet::Full, Geometry::Vertical, dir).iter().rev().copied().collect::<Vec<_>>();
        assert_eq!(drawn(2), vec![Bottom, LeftArm, PetL, Behind, Torso, Head, RightItem, LeftItem, RightArm, PetR, Top]);
        assert_eq!(drawn(0), vec![LeftArm, PetL, Bottom, RightItem, LeftItem, Torso, Behind, Head, RightArm, PetR, Top]);
        assert_eq!(drawn(7), vec![RightArm, PetR, LeftArm, PetL, Bottom, RightItem, LeftItem, Torso, Head, Behind, Top]);
        assert_eq!(g.body_parts(AvatarSet::Head, Geometry::Vertical, 2), &[Head]);
        let h = g.body_parts(AvatarSet::Full, Geometry::Horizontal, 4).iter().rev().copied().collect::<Vec<_>>();
        assert_eq!(h, vec![RightArm, PetR, Bottom, Torso, Head, RightItem, LeftItem, LeftArm, PetL, Top]);
        assert_eq!(g.canvas(Scale::Large, Geometry::Horizontal), Some(Canvas { width: 128, height: 80, dx: 30, dy: 0 }));
        assert_eq!(g.canvas(Scale::Small, Geometry::Vertical), Some(Canvas { width: 45, height: 72, dx: 0, dy: 0 }));
        assert!(g.canvas(Scale::Large, Geometry::Swim).is_none());
    }

    #[test]
    fn orders_items_and_inserts_dynamic_ones_below() {
        let g = AvatarGeometry::parse(GEOMETRY).unwrap();
        let mut out = Vec::new();
        g.items(Geometry::Vertical, Torso, 2, &[], &mut out);
        let drawn: Vec<&str> = out.iter().rev().map(|k| k.as_str()).collect();
        assert_eq!(drawn, vec!["bds", "bd", "sh", "lg", "ss", "ch", "cp", "wa", "cc", "mc", "pt", "ca"]);
        let dynamic = [DynamicItem { geometry: Geometry::Vertical, part: Torso, kind: kind!("fx9") }];
        g.items(Geometry::Vertical, Torso, 2, &dynamic, &mut out);
        assert_eq!(out.last(), Some(&kind!("fx9")));
        assert_eq!(g.body_part_of(Geometry::Vertical, kind!("fx9"), &dynamic), Some(Torso));
        assert_eq!(g.body_part_of(Geometry::Sitting, kind!("ri"), &[]), Some(RightItem));
    }
}
