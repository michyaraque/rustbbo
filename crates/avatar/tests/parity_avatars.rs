use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Read;
use std::sync::Arc;

use assets::library::AssetFrame;
use avatar::actions::Actions;
use avatar::animation::Animations;
use avatar::compose::{AssetSource, Carry, Composed, Composer, EffectPose, Expression, Gesture, Inputs, Placed, Pose, Posture};
use avatar::data::Scale;
use avatar::effects::{EffectAnimation, EffectMap, Effects};
use avatar::figure::{FigureData, FigureMap, parse_figure};
use avatar::geometry::AvatarGeometry;
use serde_json::Value;

const GOLDEN: &[u8] = include_bytes!("golden/avatars.json.gz");

fn attributes(element: &Value) -> String {
    let mut out = String::new();
    for (name, value) in element.as_object().unwrap() {
        match value {
            Value::String(text) if name != "content" => write!(out, r#" {name}="{text}""#).unwrap(),
            Value::Number(number) => write!(out, r#" {name}="{number}""#).unwrap(),
            _ => {}
        }
    }
    out
}

fn one_or_many(value: &Value) -> &[Value] {
    match value {
        Value::Array(items) => items,
        Value::Null => &[],
        one => std::slice::from_ref(one),
    }
}

fn figure_xml(figures: &Value) -> String {
    let mut xml = String::from("<figuredata><colors>");
    for palette in one_or_many(&figures["colors"]["palette"]) {
        write!(xml, "<palette{}>", attributes(palette)).unwrap();
        for color in one_or_many(&palette["color"]) {
            write!(xml, "<color{}>{}</color>", attributes(color), color["content"].as_str().unwrap()).unwrap();
        }
        xml.push_str("</palette>");
    }
    xml.push_str("</colors><sets>");
    for kind in one_or_many(&figures["sets"]["settype"]) {
        write!(xml, "<settype{}>", attributes(kind)).unwrap();
        for set in one_or_many(&kind["set"]) {
            write!(xml, "<set{}>", attributes(set)).unwrap();
            for part in one_or_many(&set["part"]) {
                write!(xml, "<part{}/>", attributes(part)).unwrap();
            }
            for layer in one_or_many(&set["hiddenlayers"]["layer"]) {
                write!(xml, "<layer{}/>", attributes(layer)).unwrap();
            }
            xml.push_str("</set>");
        }
        xml.push_str("</settype>");
    }
    xml + "</sets></figuredata>"
}

struct Asset {
    library: String,
    name: String,
}

struct Library {
    assets: Vec<Asset>,
    frames: HashMap<(String, String), AssetFrame>,
    aliases: HashMap<(String, String), String>,
}

impl Library {
    fn parse(golden: &Value) -> Self {
        let names: Vec<&str> = array(&golden["libraries"]).iter().filter_map(Value::as_str).collect();
        let mut out = Self { assets: Vec::new(), frames: HashMap::new(), aliases: HashMap::new() };
        for (index, asset) in array(&golden["assets"]).iter().enumerate() {
            let number = |at: usize| int(&asset[at]);
            let (library, name) = (names[number(0) as usize].to_string(), asset[1].as_str().unwrap().to_string());
            let frame = AssetFrame {
                x: index as u16,
                y: 0,
                w: number(2) as u16,
                h: number(3) as u16,
                reg_x: number(4) as i16,
                reg_y: number(5) as i16,
                flip_h: false,
                flip_v: false,
                uses_palette: false,
            };
            out.frames.insert((library.clone(), name.clone()), frame);
            out.assets.push(Asset { library, name });
        }
        for (library, links) in golden["aliases"].as_object().unwrap() {
            for (name, link) in links.as_object().unwrap() {
                out.aliases.insert((library.clone(), name.clone()), link.as_str().unwrap().to_string());
            }
        }
        out
    }

    fn describe(&self, index: usize) -> String {
        let asset = &self.assets[index];
        format!("{}/{}", asset.library, asset.name)
    }
}

impl AssetSource for Library {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame> {
        let name = if asset.starts_with("sh_") { &asset[1..] } else { asset };
        let key = (library.to_string(), name.to_string());
        let linked = self.aliases.get(&key).map(|link| (library.to_string(), link.clone()));
        self.frames.get(&linked.unwrap_or(key)).copied()
    }
}

struct Reference {
    data: FigureData,
    map: FigureMap,
    animations: Animations,
    actions: Actions,
    geometry: AvatarGeometry,
    effects: Effects,
    effect_map: EffectMap,
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn int(value: &Value) -> i32 {
    value.as_f64().unwrap_or(0.0) as i32
}

impl Reference {
    fn parse(golden: &Value) -> Self {
        let mut libraries: BTreeMap<&str, String> = BTreeMap::new();
        for (part, names) in golden["figuremap"].as_object().unwrap() {
            let (kind, id) = part.split_once(':').unwrap();
            for name in array(names).iter().filter_map(Value::as_str) {
                write!(libraries.entry(name).or_default(), r#"<part id="{id}" type="{kind}"/>"#).unwrap();
            }
        }
        let mut xml = String::from(r#"<map><lib id="hh_human_body" revision="1"/><lib id="hh_human_item" revision="1"/>"#);
        for (name, parts) in &libraries {
            write!(xml, r#"<lib id="{name}" revision="1">{parts}</lib>"#).unwrap();
        }
        let mut map = FigureMap::parse(&(xml + "</map>")).unwrap();
        let mut xml = String::from("<map>");
        for (id, names) in golden["effectmap"].as_object().unwrap() {
            for name in array(names).iter().filter_map(Value::as_str) {
                write!(xml, r#"<effect id="{id}" lib="{name}"/>"#).unwrap();
            }
        }
        let effect_map = EffectMap::parse(&(xml + "</map>"), &mut map).unwrap();
        let mut effects = Effects::default();
        for animations in golden["effects"].as_object().unwrap().values() {
            effects.register(EffectAnimation::from_animations(animations).unwrap());
        }
        let mut data = FigureData::parse(&figure_xml(&golden["figuredata"])).unwrap();
        data.add_built_in(golden["builtin"].as_str().unwrap()).unwrap();
        let text = |key: &str| golden["structure"][key].as_str().unwrap();
        effects.register(EffectAnimation::parse_xml(text("sixseven")).unwrap());
        let mut actions = Actions::parse(text("actions"), text("partsets")).unwrap();
        actions.add_offsets("lay", text("lay")).unwrap();
        actions.add_offsets("swim", text("swim")).unwrap();
        Self {
            data,
            map,
            animations: Animations::parse(text("animation")).unwrap(),
            actions,
            geometry: AvatarGeometry::parse(text("geometry")).unwrap(),
            effects,
            effect_map,
        }
    }

    fn inputs(&self) -> Inputs<'_> {
        Inputs {
            data: &self.data,
            map: &self.map,
            animations: &self.animations,
            actions: &self.actions,
            geometry: &self.geometry,
            effects: &self.effects,
            effect_map: &self.effect_map,
        }
    }
}

fn pose(case: &Value) -> Pose {
    let id = |key: &str| case.get(key).map(int).filter(|&id| id > 0);
    let flag = |key: &str| case[key].as_bool().unwrap_or(false);
    let (body, head) = match &case["dir"] {
        Value::Array(dirs) => (int(&dirs[0]), int(&dirs[1])),
        Value::Null => (2, 2),
        dir => (int(dir), int(dir)),
    };
    Pose {
        posture: match case["posture"].as_str() {
            Some("mv") => Posture::Walk,
            Some("sit") => Posture::Sit,
            Some("lay") => Posture::Lay,
            _ => Posture::Stand,
        },
        gesture: id("gesture").and_then(Gesture::from_id),
        dance: id("dance").map(|id| id as u8),
        sign: id("sign").map(|id| id as u32),
        carry: id("carry").map(|item| Carry { item: item as u32, using: flag("use") }),
        talk: flag("talk"),
        sleep: flag("sleep"),
        expression: id("expression").and_then(Expression::from_id),
        effect: id("fx").map(|id| EffectPose { id: id as u32, start: 0 }),
        body: body as u8,
        head: head as u8,
        counter: case.get("frame").map_or(1, int) as u32,
        ..Pose::default()
    }
}

fn shown(library: &Library, index: usize, x: i32, y: i32, flip: bool, tint: &str) -> String {
    format!("{} {x},{y}{}{tint}", library.describe(index), if flip { " flipped" } else { "" })
}

fn expected(library: &Library, case: &Value) -> Vec<String> {
    let mut out: Vec<String> = array(&case["parts"])
        .iter()
        .map(|part| {
            let tint = match (part.get(4), part.get(5)) {
                (Some(color), alpha) => format!(" #{:06x}/{}", int(color), alpha.map_or(255, int)),
                _ => " #ffffff/255".to_string(),
            };
            shown(library, int(&part[0]) as usize, int(&part[1]), int(&part[2]), int(&part[3]) == 1, &tint)
        })
        .collect();
    let at = |index: usize| int(&case["at"][index]);
    out.push(format!("at {},{} {}x{} {}", at(0), at(1), at(2), at(3), at(5)));
    for extra in array(&case["extras"]) {
        let add = format!(" {}{}", int(&extra[3]), if int(&extra[4]) == 1 { " add" } else { "" });
        out.push(format!("sprite {}", shown(library, int(&extra[0]) as usize, int(&extra[1]), int(&extra[2]), false, &add)));
    }
    if !case["map"].is_null() || !case["ghost"].is_null() {
        out.push(format!("tinted map {} ghost {}", !case["map"].is_null(), !case["ghost"].is_null()));
    }
    out
}

fn composed(library: &Library, composer: &Composer, parts: &[Placed]) -> Vec<String> {
    let canvas = composer.canvas();
    let mut out: Vec<String> = parts
        .iter()
        .map(|p| {
            let tint = format!(" #{:06x}/{}", p.tint.unwrap_or(0xFF_FFFF) & 0xFF_FFFF, p.alpha);
            shown(library, p.frame.x as usize, p.x - canvas.x, p.y - canvas.y, p.mirrored, &tint)
        })
        .collect();
    let shift = composer.avatar_shift();
    let depth = |depth: f64| (depth * 1e6).round() as i32;
    let (x, y) = (canvas.x + shift.0, canvas.y + shift.1);
    out.push(format!("at {x},{y} {}x{} {}", canvas.width, canvas.height, depth(composer.depth())));
    for s in composer.sprites() {
        let add = format!(" {}{}", depth(s.depth), if s.additive { " add" } else { "" });
        out.push(format!("sprite {}", shown(library, s.frame.x as usize, s.x, s.y, s.mirrored, &add)));
    }
    if let Some(tint) = composer.tint() {
        out.push(format!("tinted map {} ghost {}", tint.grayscale(), !tint.grayscale()));
    }
    out
}

fn difference(want: &[String], got: &[String]) -> Option<&'static str> {
    if want == got {
        return None;
    }
    let names = |list: &[String]| list.iter().map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
    let assets = |list: &[String]| list.iter().map(|line| line.split(' ').next().unwrap_or_default().to_string()).collect::<Vec<_>>();
    let sorted = |mut list: Vec<String>| {
        list.sort();
        list
    };
    Some(if sorted(assets(want)) != sorted(assets(got)) {
        "missing or other parts"
    } else if assets(want) != assets(got) {
        "order"
    } else if names(want) != names(got) {
        "position"
    } else {
        "colour or flip"
    })
}

fn golden() -> Value {
    let bytes = std::env::var("AVATAR_GOLDEN").map_or_else(|_| GOLDEN.to_vec(), |path| std::fs::read(path).unwrap());
    let mut json = String::new();
    flate2::read::GzDecoder::new(bytes.as_slice()).read_to_string(&mut json).unwrap();
    serde_json::from_str(&json).unwrap()
}

#[test]
fn avatars_match_the_reference_composer() {
    let golden = golden();
    let (library, reference) = (Library::parse(&golden), Reference::parse(&golden));
    let (mut composer, mut parts) = (Composer::default(), Vec::new());
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut report = String::new();
    let cases = array(&golden["cases"]);
    for case in cases {
        let figure = parse_figure(golden["figures"][case["figure"].as_str().unwrap()].as_str().unwrap());
        let scale = if case["scale"].as_str() == Some("sh") { Scale::Small } else { Scale::Large };
        composer.compose_scaled(&reference.inputs(), &library, &figure, pose(case), scale, &mut parts);
        let (want, got) = (expected(&library, case), composed(&library, &composer, &parts));
        let Some(kind) = difference(&want, &got) else { continue };
        let seen = kinds.entry(kind).or_default();
        *seen += 1;
        let mut described = case.clone();
        for key in ["parts", "at", "extras", "map"] {
            described.as_object_mut().unwrap().remove(key);
        }
        writeln!(report, "{kind}: {described}").unwrap();
        if *seen <= 4 {
            for line in want.iter().filter(|line| !got.contains(line)) {
                writeln!(report, "    - {line}").unwrap();
            }
            for line in got.iter().filter(|line| !want.contains(line)) {
                writeln!(report, "    + {line}").unwrap();
            }
        }
    }
    assert!(report.is_empty(), "{kinds:?} of {} cases\n{report}", cases.len());
}

#[test]
fn a_remembered_avatar_equals_the_one_composed_at_its_moment() {
    let golden = golden();
    let library = Library::parse(&golden);
    let reference = Reference::parse(&golden);
    let inputs = reference.inputs();
    let (mut seen, mut recalled) = (HashSet::new(), 0);
    let (mut remembering, mut fresh) = (Composer::default(), Composer::default());
    for case in array(&golden["cases"]) {
        let resting = Pose { counter: 0, ..pose(case) };
        let name = case["figure"].as_str().unwrap();
        if !seen.insert((name, resting)) {
            continue;
        }
        let figure = parse_figure(golden["figures"][name].as_str().unwrap());
        for (counter, since, start) in (0..45).map(|step| (1000 + step * 7, 1000 - step % 11, 990 + step % 9)) {
            let effect = resting.effect.map(|effect| EffectPose { start, ..effect });
            let pose = Pose { counter, since, effect, ..resting };
            for scale in [Scale::Large, Scale::Small] {
                let mut expected = Composed::default();
                fresh.compose_in_room(&inputs, &library, &figure, (pose, scale), &mut expected);
                let moment = remembering.moment(&inputs, &figure, (pose, scale));
                match remembering.recall_in_room(moment, 1) {
                    Some(remembered) => {
                        recalled += 1;
                        assert_eq!(*remembered, expected, "{pose:?} at {scale:?}");
                    }
                    None => remembering.remember_in_room(moment, 1, Arc::new(expected)),
                }
            }
        }
    }
    assert!(recalled > seen.len(), "{recalled} moments of {} poses came back", seen.len());
}
