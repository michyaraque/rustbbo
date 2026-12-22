use avatar::compose::Composer;
use avatar::figure::{FigureEntry, parse_figure};
use render::Quad;
use ui::layout::Node;

use super::bubble::ICON_TAG;
use crate::host::State;
use crate::imaging::portrait::{FaceIcon, Faces};
use crate::session::notification::NotificationIcon;

pub const SLOT: &str = "friend_face";

pub struct FaceImage {
    figure: Vec<FigureEntry>,
    icon: FaceIcon,
    quads: Vec<Quad>,
    epoch: Option<u64>,
}

impl FaceImage {
    pub fn of(icon: &NotificationIcon) -> Option<Self> {
        let (figure, icon) = match icon {
            NotificationIcon::Face(figure) => (figure, FaceIcon::Notice),
            NotificationIcon::Head(figure) => (figure, FaceIcon::AreaMenu),
            _ => return None,
        };
        Some(Self { figure: parse_figure(figure), icon, quads: Vec::new(), epoch: None })
    }

    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    pub fn refresh(&mut self, state: &mut State, composer: &mut Composer) -> bool {
        let epoch = state.assets.epoch();
        if self.epoch != Some(epoch)
            && let Some(boot) = state.boot.clone()
        {
            let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
            self.epoch = faces.icon(composer, &self.figure, self.icon, &mut self.quads).then_some(epoch);
        }
        self.epoch.is_some()
    }
}

pub fn name_slot(root: &mut Node) {
    if let Some(icon) = root.find_tag_mut(ICON_TAG) {
        icon.name = SLOT.into();
    }
}
