const MARGIN: i32 = 3;
const PURSE_OFFSET: i32 = -8;
const SPACING: i32 = 2;
pub const WIDTH: i32 = 192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extension {
    Purse,
    RoomGroupInfo,
    RoomEvent,
    QuestTracker(u32),
}

impl Extension {
    fn listed_on_landing_view(self) -> bool {
        matches!(self, Self::Purse)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Extensions {
    attached: Vec<(Extension, i32)>,
    landing_view: bool,
}

impl Extensions {
    pub fn attach(&mut self, id: Extension, height: i32) {
        match self.attached.iter_mut().find(|(e, _)| *e == id) {
            Some(entry) => entry.1 = height,
            None => self.attached.push((id, height)),
        }
    }

    pub fn detach(&mut self, id: Extension) {
        self.attached.retain(|(e, _)| *e != id);
    }

    pub fn set_landing_view(&mut self, on: bool) {
        self.landing_view = on;
    }

    fn listed(&self) -> impl Iterator<Item = &(Extension, i32)> {
        self.attached.iter().filter(|(e, _)| !self.landing_view || e.listed_on_landing_view())
    }

    pub fn top(&self, id: Extension) -> Option<i32> {
        let purse = self.listed().any(|(e, _)| *e == Extension::Purse);
        let mut y = MARGIN + if purse { PURSE_OFFSET } else { 0 };
        for &(e, height) in self.listed() {
            if e == id {
                return Some(y);
            }
            y += height + SPACING;
        }
        None
    }

    pub fn screen_height(&self) -> i32 {
        let purse = self.listed().any(|(e, _)| *e == Extension::Purse);
        let top = MARGIN + if purse { PURSE_OFFSET } else { 0 };
        let (count, heights) = self.listed().fold((0, 0), |(n, h), (_, height)| (n + 1, h + height));
        top + heights + SPACING * (count - 1).max(0)
    }

    pub fn left(screen_width: u32) -> i32 {
        screen_width as i32 - WIDTH - MARGIN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_stack_in_attach_order_below_the_purse() {
        let mut x = Extensions::default();
        x.attach(Extension::Purse, 77);
        x.attach(Extension::QuestTracker(0), 132);
        assert_eq!(x.top(Extension::Purse), Some(-5));
        assert_eq!(x.top(Extension::QuestTracker(0)), Some(74));
        assert_eq!(x.screen_height(), 74 + 132);
        x.attach(Extension::RoomEvent, 25);
        assert_eq!(x.top(Extension::RoomEvent), Some(74 + 134));
        x.detach(Extension::QuestTracker(0));
        assert_eq!(x.top(Extension::RoomEvent), Some(74));
        x.set_landing_view(true);
        assert_eq!(x.top(Extension::RoomEvent), None);
        assert_eq!(x.top(Extension::Purse), Some(-5));
    }
}
