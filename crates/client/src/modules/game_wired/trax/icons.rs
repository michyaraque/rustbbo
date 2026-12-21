use ahash::AHashMap;
use assets::gamedata::Gamedata;
use render::Quad;
use sound::trax::packs::SAMPLES_PER_PACK;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use super::super::form::{Control, ControlId, Form};
use super::super::hit::Hit;
use super::super::layout::SCROLL_VIEW;
use super::class;
use super::layout::ICON_SIZE;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::imaging::furni_image::FurniImages;

const NOTES: &str = "traxeditor_module_icons";
const NOTE_SIZE: u16 = 19;
const PLACEHOLDER: &str = "placeholder_furni_small_png";

#[derive(Default)]
pub struct PackIcons {
    images: FurniImages,
    ready: AHashMap<i32, Vec<Quad>>,
    epoch: u64,
}

fn centred(mut quads: Vec<Quad>) -> Vec<Quad> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for q in &quads {
        (x0, y0) = (x0.min(q.origin[0]), y0.min(q.origin[1]));
        (x1, y1) = (x1.max(q.origin[0] + q.axis_x[0]), y1.max(q.origin[1] + q.axis_y[1]));
    }
    let offset = |low: f32, high: f32| ((ICON_SIZE as f32 - (high - low)) / 2.0).trunc() - low;
    let (dx, dy) = (offset(x0, x1), offset(y0, y1));
    for q in &mut quads {
        *q = q.translated(dx, dy);
    }
    quads
}

fn shown_packs(window: &Window, id: ControlId) -> Vec<i32> {
    fn overlaps(a: Rect, b: Rect) -> bool {
        a.y < b.y + b.h && b.y < a.y + a.h
    }
    fn walk(node: &Node, origin: (i32, i32), id: ControlId, view: Option<Rect>, out: &mut Vec<i32>) {
        let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
        let view = if &*node.name == SCROLL_VIEW { Some(r) } else { view };
        if let Some(Hit::Pack(owner, pack)) = Hit::parse(&node.name)
            && owner == id
        {
            if view.is_some_and(|v| overlaps(v, r)) {
                out.push(pack);
            }
            return;
        }
        for child in &node.children {
            walk(child, (r.x, r.y), id, view, out);
        }
    }
    let mut out = Vec::new();
    walk(&window.root, window.origin, id, None, &mut out);
    out
}

impl PackIcons {
    fn icon(&mut self, pack: i32, ui: &UiContent, gamedata: &Gamedata, assets: &mut AssetStore) -> Vec<Quad> {
        if let Some(quads) = self.ready.get(&pack) {
            return quads.clone();
        }
        let mut quads = Vec::new();
        self.images.icon(assets, gamedata, &class(pack), 0, [0.0; 2], &mut quads);
        if quads.is_empty() {
            let placeholder = assets.image(PLACEHOLDER, || ui.url(PLACEHOLDER));
            return centred(placeholder.map(|tex| Quad::sprite(tex, 0.0, 0.0, false)).into_iter().collect());
        }
        let quads = centred(quads);
        self.ready.insert(pack, quads.clone());
        quads
    }

    pub fn bitmaps(
        &mut self,
        form: &Form,
        windows: &[Option<Window>],
        ui: &UiContent,
        gamedata: &Gamedata,
        assets: &mut AssetStore,
        out: &mut Vec<(String, Vec<Quad>)>,
    ) {
        if self.epoch != assets.epoch() {
            self.epoch = assets.epoch();
            self.ready.clear();
        }
        for (i, control) in form.controls.iter().enumerate() {
            let id = ControlId(i);
            match control {
                Control::PackIcon(pack) => out.push((Hit::pack_icon(id, *pack), self.icon(*pack, ui, gamedata, assets))),
                Control::Packs(_) => {
                    for pack in windows.iter().flatten().flat_map(|w| shown_packs(w, id)) {
                        out.push((Hit::pack_icon(id, pack), self.icon(pack, ui, gamedata, assets)));
                    }
                }
                Control::Samples(_) => {
                    let Some(sheet) = assets.image(NOTES, || ui.url(NOTES)) else { continue };
                    for index in 1..=SAMPLES_PER_PACK {
                        let note = sheet.sub((index as u16 - 1) * NOTE_SIZE, 0, NOTE_SIZE, NOTE_SIZE);
                        out.push((Hit::sample_note(id, index), note.map(|tex| Quad::sprite(tex, 0.0, 0.0, false)).into_iter().collect()));
                    }
                }
                _ => {}
            }
        }
    }
}
