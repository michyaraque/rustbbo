use ui::skin::Rect;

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
    SeasonalCurrency(i32),
    TargetedOffer,
    ClubPromotion,
    ClubQuests,
    ClubGift,
    TalentPromo,
    MysteryBox,
    Offers,
    PhoneNumber,
    NewFeature(usize),
    SafetyLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Listing {
    #[default]
    Room,
    LandingView,
    Cinematic,
}

impl Listing {
    fn shows(self, extension: Extension) -> bool {
        match self {
            Self::Room => true,
            Self::LandingView => {
                matches!(
                    extension,
                    Extension::Purse
                        | Extension::SeasonalCurrency(_)
                        | Extension::TargetedOffer
                        | Extension::ClubPromotion
                        | Extension::ClubQuests
                        | Extension::TalentPromo
                        | Extension::Offers
                        | Extension::PhoneNumber
                        | Extension::NewFeature(_)
                )
            }
            Self::Cinematic => extension == Extension::Purse,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Extensions {
    attached: Vec<(Extension, i32)>,
    listing: Listing,
}

impl Extensions {
    pub fn attach(&mut self, id: Extension, height: i32) {
        match self.attached.iter_mut().find(|(e, _)| *e == id) {
            Some(entry) => entry.1 = height,
            None => self.attached.push((id, height)),
        }
    }

    pub fn attach_at(&mut self, id: Extension, height: i32, slot: usize) {
        match self.attached.iter_mut().find(|(e, _)| *e == id) {
            Some(entry) => entry.1 = height,
            None => self.attached.insert(slot.min(self.attached.len()), (id, height)),
        }
    }

    pub fn attach_before(&mut self, id: Extension, height: i32, before: impl Fn(Extension) -> bool) {
        match self.attached.iter_mut().find(|(e, _)| *e == id) {
            Some(entry) => entry.1 = height,
            None => match self.attached.iter().position(|(e, _)| before(*e)) {
                Some(index) => self.attached.insert(index, (id, height)),
                None => self.attached.push((id, height)),
            },
        }
    }

    pub fn detach(&mut self, id: Extension) {
        self.attached.retain(|(e, _)| *e != id);
    }

    pub fn set_listing(&mut self, listing: Listing) {
        self.listing = listing;
    }

    fn listed(&self) -> impl Iterator<Item = &(Extension, i32)> {
        self.attached.iter().filter(|(e, _)| self.listing.shows(*e))
    }

    fn first_top(&self) -> i32 {
        let raised = self.listing != Listing::Cinematic && self.listed().any(|(e, _)| *e == Extension::Purse);
        MARGIN + if raised { PURSE_OFFSET } else { 0 }
    }

    pub fn top(&self, id: Extension) -> Option<i32> {
        let mut y = self.first_top();
        for &(e, height) in self.listed() {
            if e == id {
                return Some(y);
            }
            y += height + SPACING;
        }
        None
    }

    pub fn area(&self, id: Extension, screen_width: u32) -> Option<Rect> {
        let height = self.listed().find(|(e, _)| *e == id)?.1;
        Some(Rect::new(Self::left(screen_width), self.top(id)?, WIDTH, height))
    }

    pub fn screen_height(&self) -> i32 {
        let top = self.first_top();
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
        assert_eq!(x.area(Extension::RoomEvent, 800), Some(Rect::new(605, 208, WIDTH, 25)));
        x.detach(Extension::QuestTracker(0));
        assert_eq!(x.top(Extension::RoomEvent), Some(74));
        x.set_listing(Listing::LandingView);
        assert_eq!(x.top(Extension::RoomEvent), None);
        assert_eq!(x.top(Extension::Purse), Some(-5));
    }

    #[test]
    fn a_cinematic_keeps_only_the_purse() {
        let mut x = Extensions::default();
        x.attach(Extension::Purse, 20);
        x.attach(Extension::SeasonalCurrency(5), 30);
        x.set_listing(Listing::Cinematic);
        assert_eq!((x.top(Extension::SeasonalCurrency(5)), x.top(Extension::Purse)), (None, Some(3)));
    }

    #[test]
    fn room_info_goes_before_the_event_and_quest_widgets() {
        let mut x = Extensions::default();
        x.attach(Extension::Purse, 77);
        x.attach(Extension::QuestTracker(1), 100);
        x.attach_before(Extension::RoomEvent, 25, |e| matches!(e, Extension::QuestTracker(_)));
        x.attach_before(Extension::RoomGroupInfo, 60, |e| matches!(e, Extension::QuestTracker(_) | Extension::RoomEvent));
        let order: Vec<Extension> = x.attached.iter().map(|(e, _)| *e).collect();
        assert_eq!(order, [Extension::Purse, Extension::RoomGroupInfo, Extension::RoomEvent, Extension::QuestTracker(1)]);
        x.attach_before(Extension::RoomEvent, 30, |_| true);
        assert_eq!(x.top(Extension::RoomEvent), Some(74 + 62));
    }

    #[test]
    fn currencies_take_the_fixed_slot_below_the_purse() {
        let mut x = Extensions::default();
        x.attach(Extension::Purse, 77);
        x.attach(Extension::RoomEvent, 25);
        x.attach_at(Extension::SeasonalCurrency(5), 36, 1);
        assert_eq!(x.top(Extension::SeasonalCurrency(5)), Some(74));
        assert_eq!(x.top(Extension::RoomEvent), Some(74 + 38));
        x.set_listing(Listing::LandingView);
        assert_eq!(x.top(Extension::SeasonalCurrency(5)), Some(74));
    }
}
