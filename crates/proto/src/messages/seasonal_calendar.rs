use crate::messages::{CatalogOffer, Outgoing};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq)]
pub struct SeasonalCalendarDailyOffer {
    pub page_id: i32,
    pub offer: CatalogOffer,
}

impl SeasonalCalendarDailyOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { page_id: r.int()?, offer: CatalogOffer::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.page_id);
        self.offer.write(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetSeasonalCalendarDaily;

impl Outgoing for GetSeasonalCalendarDaily {
    const NAME: &'static str = "GetSeasonalCalendarDaily";

    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetSeasonalQuestsOnly;

impl Outgoing for GetSeasonalQuestsOnly {
    const NAME: &'static str = "GetSeasonalQuestsOnly";

    fn write(&self, _: &mut Writer) {}
}
