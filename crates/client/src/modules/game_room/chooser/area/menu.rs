use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use proto::messages::UnitKind;
use render::{Clip, Quad};
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::window::{Frame as Desktop, Window};

use crate::engine::pick::Target;
use crate::host::{Frame, State};
use crate::imaging::image_box::centre;
use crate::imaging::pet_image::{PetImages, PetLook, pet_figure};
use crate::imaging::portrait::{FaceIcon, Faces, ICON_SIZE};
use crate::windows::WindowPainter;
use crate::windows::lists::{items, items_mut};
use crate::windows::panel::wheel;

const LIST: &str = "furni_area_menu";
const TEMPLATE: &str = "furni_row";
const NAME: &str = "furni_name";
const ICON: &str = "furni_icon";
const PLACEHOLDER: &str = "placeholder";
const ROW_PREFIX: &str = "area_row_";
const ICON_PREFIX: &str = "area_icon_";
const HOVER_COLOR: (u32, u8) = (0x4E_6470, 0xFF);
const VISIBLE_ROWS: i32 = 8;
const SPACING: i32 = 1;
const MARGIN: (i32, i32) = (12, 6);
const ICON_BOX: (i32, i32) = (36, 34);
const PET_DIRECTION: i32 = 180;
const PET_SCALE: i32 = 64;

pub struct Row {
    target: Target,
    name: String,
    blocked: bool,
    slot: String,
    icon: Vec<Quad>,
    settled: bool,
}

impl Row {
    pub fn new(target: Target, name: String) -> Self {
        Self { target, name, blocked: false, slot: String::new(), icon: Vec::new(), settled: false }
    }

    pub fn blocked(target: Target, name: String) -> Self {
        Self { blocked: true, ..Self::new(target, name) }
    }
}

pub struct AreaMenu {
    pub window: Window,
    rows: Vec<Row>,
    anchor: (i32, i32),
    row_height: i32,
    color: (Option<u32>, u8),
    hovered: Option<Target>,
    composer: Composer,
    pets: PetImages,
    drawn: Option<u64>,
}

fn list_node(template: &Node, index: usize, row: &mut Row) -> Node {
    let mut node = template.clone();
    node.name = format!("{ROW_PREFIX}{index}").into();
    node.vars.insert(TOOL_TIP_CAPTION.into(), row.name.as_str().into());
    if let Some(name) = node.find_mut(NAME) {
        name.caption.clone_from(&row.name);
    }
    if let Some(icon) = node.find_mut(ICON) {
        row.slot = format!("{ICON_PREFIX}{index}");
        icon.name = row.slot.as_str().into();
    }
    node
}

fn place(anchor: (i32, i32), size: (i32, i32), screen: (i32, i32)) -> (i32, i32) {
    let right = anchor.0 + MARGIN.0;
    let x = if right + size.0 <= screen.0 { right } else { anchor.0 - size.0 - MARGIN.0 };
    let above = anchor.1 >= size.1 + MARGIN.1;
    let y = if above { anchor.1 - size.1 - MARGIN.1 } else { anchor.1 + MARGIN.1 };
    (x.max(0), y.min(screen.1 - size.1).max(0))
}

impl AreaMenu {
    pub fn new(mut root: Node, mut rows: Vec<Row>, anchor: (i32, i32), screen: (i32, i32)) -> Option<Self> {
        let list = items_mut(&mut root, LIST)?;
        let at = list.children.iter().position(|child| &*child.name == TEMPLATE)?;
        let template = list.children.remove(at);
        list.children = rows.iter_mut().enumerate().map(|(index, row)| list_node(&template, index, row)).collect();
        let mut menu = Self {
            window: Window::new(root),
            rows,
            anchor,
            row_height: template.rect.h,
            color: (template.color, template.alpha),
            hovered: None,
            composer: Composer::default(),
            pets: PetImages::default(),
            drawn: None,
        };
        menu.layout(screen);
        Some(menu)
    }

    fn layout(&mut self, screen: (i32, i32)) {
        let shown = (self.rows.len() as i32).min(VISIBLE_ROWS);
        let height = (shown * self.row_height + (shown - 1) * SPACING).min(screen.1);
        let width = self.window.root.rect.w.min(screen.0);
        self.window.root.resize(width, height);
        self.window.arrange();
        if let Some(list) = items_mut(&mut self.window.root, LIST) {
            let width = list.rect.w;
            for row in &mut list.children {
                row.resize(width, row.rect.h);
            }
        }
        (self.window.root.rect.x, self.window.root.rect.y) = (0, 0);
        self.window.origin = place(self.anchor, (width, height), screen);
    }

    fn node_mut(&mut self, target: Target) -> Option<&mut Node> {
        let index = self.rows.iter().position(|row| row.target == target)?;
        items_mut(&mut self.window.root, LIST)?.children.get_mut(index)
    }

    pub fn hovered(&self) -> Option<Target> {
        self.hovered
    }

    pub fn hover(&mut self, over: Option<Target>) -> Option<Target> {
        let left = std::mem::replace(&mut self.hovered, over);
        let color = self.color;
        if let Some(row) = left.and_then(|target| self.node_mut(target)) {
            (row.color, row.alpha) = color;
        }
        if let Some(row) = over.and_then(|target| self.node_mut(target)) {
            (row.color, row.alpha) = (Some(HOVER_COLOR.0), HOVER_COLOR.1);
        }
        left
    }

    pub fn row_at(&self, ui: &Desktop, x: i32, y: i32) -> Option<Target> {
        if !self.window.accepts(ui, x, y) {
            return None;
        }
        let path = self.window.hit(x, y)?;
        let name = path.iter().find(|part| part.starts_with(ROW_PREFIX))?;
        let index = items(&self.window.root, LIST)?.children.iter().position(|row| *row.name == **name)?;
        self.rows.get(index).map(|row| row.target)
    }

    pub fn scroll(&mut self, ui: &Desktop, steps: i32, x: i32, y: i32) -> bool {
        if !self.window.accepts(ui, x, y) {
            return false;
        }
        wheel(&mut self.window, steps, x, y);
        true
    }

    pub fn has_lost(&self, gone: impl Fn(Target) -> bool) -> bool {
        self.rows.iter().any(|row| gone(row.target))
    }

    pub fn keep(&mut self, screen: (i32, i32), exists: impl Fn(Target) -> bool) -> bool {
        for index in (0..self.rows.len()).rev().filter(|&index| !exists(self.rows[index].target)).collect::<Vec<_>>() {
            self.rows.remove(index);
            if let Some(list) = items_mut(&mut self.window.root, LIST) {
                list.children.remove(index);
            }
        }
        if self.rows.is_empty() {
            return false;
        }
        self.layout(screen);
        true
    }

    fn draw_icons(&mut self, state: &mut State) {
        let epoch = state.assets.epoch();
        if self.drawn != Some(epoch) {
            self.drawn = Some(epoch);
            self.rows.iter_mut().for_each(|row| row.settled = row.blocked);
        }
        if self.rows.iter().all(|row| row.settled) {
            return;
        }
        for row in self.rows.iter_mut().filter(|row| !row.settled) {
            row.icon.clear();
            row.settled = picture(state, row.target, &mut self.composer, &mut self.pets, &mut row.icon);
        }
        let Some(list) = items_mut(&mut self.window.root, LIST) else { return };
        for (node, row) in list.children.iter_mut().zip(&self.rows) {
            if let Some(placeholder) = node.find_mut(PLACEHOLDER) {
                placeholder.visible = row.icon.is_empty();
            }
        }
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame) {
        self.draw_icons(state);
        let Some(boot) = state.boot.as_ref() else { return };
        let icons: Vec<(&str, &[Quad])> = self.rows.iter().map(|row| (row.slot.as_str(), row.icon.as_slice())).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&icons)
            .window(&mut self.window, &mut state.ui);
    }
}

fn face(state: &mut State, figure: &[FigureEntry], composer: &mut Composer, out: &mut Vec<Quad>) -> bool {
    let Some(boot) = state.boot.as_ref() else { return true };
    let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
    let ready = faces.icon(composer, figure, FaceIcon::AreaMenu, out);
    if !ready {
        out.clear();
    }
    let (x, y) = ((ICON_BOX.0 - ICON_SIZE) / 2, (ICON_BOX.1 - ICON_SIZE) / 2);
    let clip = Clip::Rect { x: 0.0, y: 0.0, w: ICON_BOX.0 as f32, h: ICON_BOX.1 as f32 };
    for quad in out {
        *quad = quad.translated(x as f32, y as f32).clip(clip);
    }
    ready
}

fn furni_icon(state: &mut State, class: &str, out: &mut Vec<Quad>) -> bool {
    let Some(boot) = state.boot.as_ref() else { return true };
    let Some(url) = boot.gamedata.furni_icon_url(class, &state.assets.aliases) else { return true };
    let image = state.assets.image(&url, || Some(url.clone()));
    out.extend(image.map(|image| Quad::sprite(image, 0.0, 0.0, false)));
    centre(out, ICON_BOX);
    image.is_some() || state.assets.is_failed(&url)
}

fn picture(state: &mut State, target: Target, composer: &mut Composer, pets: &mut PetImages, out: &mut Vec<Quad>) -> bool {
    let class = match target {
        Target::Furni(id) => state.furni.floor.get(&id).map(|furni| furni.class.clone()),
        Target::WallItem(id) => state.furni.wall.get(&id).map(|item| item.class.clone()),
        Target::Unit(index) => {
            let Some(unit) = state.units.get(index) else { return true };
            if unit.info.kind != UnitKind::Pet {
                let figure = unit.figure.clone();
                return face(state, &figure, composer, out);
            }
            let Some(boot) = state.boot.as_ref() else { return true };
            let figure = pet_figure(&unit.info.figure);
            let look = PetLook { figure: &figure, direction: PET_DIRECTION, scale: PET_SCALE, full_body: true, posture: None };
            let ready = pets.render(&mut state.assets, &boot.gamedata, look, out).is_some();
            if !ready {
                out.clear();
            }
            centre(out, ICON_BOX);
            return ready;
        }
    };
    class.is_none_or(|class| furni_icon(state, &class, out))
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    fn menu(count: i32) -> AreaMenu {
        let template = Node { name: TEMPLATE.into(), rect: Rect::new(0, 0, 218, 38), color: Some(5), alpha: 9, ..Node::default() };
        let list = Node { tags: vec!["_ITEMLIST".into()], children: vec![template], ..Node::default() };
        let root = Node { name: LIST.into(), rect: Rect::new(0, 0, 218, 38), children: vec![list], ..Node::default() };
        let rows = (0..count).map(|id| Row::new(Target::Furni(id), format!("Chair {id}"))).collect();
        AreaMenu::new(root, rows, (400, 500), (1000, 700)).unwrap()
    }

    #[test]
    fn the_menu_grows_to_eight_rows_above_the_pointer() {
        assert_eq!(menu(2).window.bounds(), Rect::new(412, 500 - 77 - 6, 218, 77));
        assert_eq!(menu(20).window.bounds().h, 8 * 38 + 7);
    }

    #[test]
    fn the_menu_stays_inside_the_screen() {
        assert_eq!(place((900, 20), (218, 77), (1000, 700)), (670, 26));
        assert_eq!(place((5, 690), (218, 800), (1000, 700)), (17, 0));
    }

    #[test]
    fn only_the_hovered_row_is_highlighted() {
        let mut menu = menu(2);
        assert_eq!(menu.hover(Some(Target::Furni(1))), None);
        assert_eq!(menu.node_mut(Target::Furni(1)).map(|row| (row.color, row.alpha)), Some((Some(HOVER_COLOR.0), HOVER_COLOR.1)));
        assert_eq!(menu.hover(None), Some(Target::Furni(1)));
        assert_eq!(menu.node_mut(Target::Furni(1)).map(|row| (row.color, row.alpha)), Some((Some(5), 9)));
    }

    #[test]
    fn removed_furni_leave_the_menu_until_it_is_empty() {
        let mut menu = menu(3);
        assert!(menu.keep((1000, 700), |target| target != Target::Furni(1)));
        assert_eq!(menu.rows.iter().map(|row| row.target).collect::<Vec<_>>(), [Target::Furni(0), Target::Furni(2)]);
        assert_eq!(menu.window.bounds().h, 77);
        assert!(!menu.keep((1000, 700), |_| false));
    }
}
