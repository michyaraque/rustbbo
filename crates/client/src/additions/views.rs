use render::Quad;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

const OWN: char = '-';

/// A picture of a view and the name of the node where it goes.
pub type Bitmap = (String, Vec<Quad>);

/// A page added to a window of the client: its title and everything it shows.
#[derive(Default)]
pub struct AddedTab {
    pub id: u32,
    pub title: String,
    pub body: Node,
    pub bitmaps: Vec<Bitmap>,
    pub revision: u32,
}

/// The pages added to a window, and the one that is open.
#[derive(Default)]
pub struct AddedTabs {
    pub tabs: Vec<AddedTab>,
    pub open: Option<u32>,
    pub is_shown: bool,
}

impl AddedTabs {
    /// Changes which pages there are. The ones that stay keep what they show.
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

/// The part of an added view the mouse is over, and where it is. Its names are the only ones with a dash.
pub fn touched(window: &Window, path: &[String]) -> Option<(String, Rect)> {
    let name = path.iter().rev().find(|name| name.contains(OWN))?;
    Some((name.clone(), window.rect_of(name)?))
}
