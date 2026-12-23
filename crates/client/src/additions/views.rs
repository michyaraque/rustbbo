use render::Quad;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

const OWN: char = '-';

pub type Bitmap = (String, Vec<Quad>);

#[derive(Default)]
pub struct AddedTab {
    pub id: u32,
    pub title: String,
    pub body: Node,
    pub bitmaps: Vec<Bitmap>,
    pub revision: u32,
}

#[derive(Default)]
pub struct AddedTabs {
    pub tabs: Vec<AddedTab>,
    pub open: Option<u32>,
    pub is_shown: bool,
}

impl AddedTabs {
    pub fn set(&mut self, mut tabs: Vec<AddedTab>) {
        for tab in &mut tabs {
            if let Some(old) = self.tabs.iter_mut().find(|old| old.id == tab.id && old.title == tab.title) {
                *tab = std::mem::take(old);
            }
        }
        self.tabs = tabs;
    }

    pub fn shown_mut(&mut self) -> Option<&mut AddedTab> {
        let open = self.open.filter(|_| self.is_shown)?;
        self.tabs.iter_mut().find(|tab| tab.id == open)
    }

    pub fn shown(&self) -> Option<&AddedTab> {
        let open = self.open.filter(|_| self.is_shown)?;
        self.tabs.iter().find(|tab| tab.id == open)
    }
}

pub fn touched(window: &Window, path: &[String]) -> Option<(String, Rect)> {
    let name = path.iter().rev().find(|name| name.contains(OWN))?;
    Some((name.clone(), window.rect_of(name)?))
}
