use assets::gamedata::Variables;
use ui::window::Window;

use super::view::prepare_bitmap;
use crate::content::localization::Params;
use crate::engine::browser;
use crate::host::{Ctx, Frame};
use crate::windows::WindowPainter;

const VIEW: &str = "opened_to_web_popup";
const ICON: &str = "opened_to_web";
const SHOWN_FOR: f32 = 2.0;
const PREFERENCES: &str = "link.format.friendlist.pref";
const USER_PAGE: &str = "link.format.userpage";
const COMPOSE: &str = "link.format.mail.compose";
const MAX_RECIPIENTS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebPage {
    Preferences,
    Home { id: i32, name: String },
    Compose { recipients: Vec<i32> },
}

impl WebPage {
    fn address(&self, variables: &Variables) -> String {
        let format = |key: &str| variables.get(key).unwrap_or_default();
        match self {
            Self::Preferences => format(PREFERENCES),
            Self::Home { id, name } => format(USER_PAGE).fill_param("ID", &id.to_string()).fill_param("username", name),
            Self::Compose { recipients } => {
                let ids: Vec<String> = recipients.iter().take(MAX_RECIPIENTS).map(i32::to_string).collect();
                format(COMPOSE).fill_param("recipientid", &ids.join(","))
            }
        }
    }
}

#[derive(Default)]
pub struct WebPopup {
    window: Option<Window>,
    left: f32,
}

impl WebPopup {
    pub fn open(&mut self, ctx: &mut Ctx, page: &WebPage) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        browser::open_link(&boot.gamedata.variables, &page.address(&boot.gamedata.variables));
        let mouse = ctx.state.ui.mouse;
        self.window = ctx.state.instantiate(VIEW).map(|mut root| {
            if let Some(icon) = root.find_mut(ICON) {
                prepare_bitmap(icon, ICON);
            }
            let mut window = Window::new(root);
            window.arrange();
            window.origin = (mouse.0 - window.root.rect.x, mouse.1 - window.root.rect.y);
            window
        });
        self.left = SHOWN_FOR;
    }

    pub fn update(&mut self, dt: f32) {
        if self.window.is_some() {
            self.left -= dt;
            if self.left <= 0.0 {
                self.window = None;
            }
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.clone()) else { return };
        let state = &mut *ctx.state;
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_take_the_selected_friends() {
        let variables = Variables::parse(
            "link.format.userpage=https://site.test/profile/%username%\nlink.format.mail.compose=https://site.test/me#mail/compose/%recipientid%",
        );
        let home = WebPage::Home { id: 4, name: "Vera".into() };
        assert_eq!(home.address(&variables), "https://site.test/profile/Vera");
        let compose = WebPage::Compose { recipients: (1..=60).collect() };
        let address = compose.address(&variables);
        assert!(address.starts_with("https://site.test/me#mail/compose/1,2,") && address.ends_with(",50"));
        assert_eq!(WebPage::Preferences.address(&variables), "");
    }
}
