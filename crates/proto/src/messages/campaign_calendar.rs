use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CampaignCalendar {
    pub name: String,
    pub image: String,
    pub current_day: i32,
    pub days: i32,
    pub opened: Vec<i32>,
    pub missed: Vec<i32>,
}

fn parse_days(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

impl CampaignCalendar {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            name: r.string()?,
            image: r.string()?,
            current_day: r.int()?,
            days: r.int()?,
            opened: parse_days(r)?,
            missed: parse_days(r)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.name).str(&self.image).int(self.current_day).int(self.days);
        for days in [&self.opened, &self.missed] {
            w.int(days.len() as i32);
            for &day in days {
                w.int(day);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarDoorOpened {
    pub opened: bool,
    pub product: String,
    pub image: String,
    pub furni_class: String,
}

impl CalendarDoorOpened {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { opened: r.bool()?, product: r.string()?, image: r.string()?, furni_class: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.opened).str(&self.product).str(&self.image).str(&self.furni_class);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCalendarDoor {
    pub campaign: String,
    pub day: i32,
}

impl OpenCalendarDoor {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { campaign: r.string()?, day: r.int()? })
    }
}

impl Outgoing for OpenCalendarDoor {
    const NAME: &'static str = "OpenCampaignCalendarDoor";

    fn write(&self, w: &mut Writer) {
        w.str(&self.campaign).int(self.day);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCalendarDoorAsStaff(pub OpenCalendarDoor);

impl Outgoing for OpenCalendarDoorAsStaff {
    const NAME: &'static str = "OpenCampaignCalendarDoorAsStaff";

    fn write(&self, w: &mut Writer) {
        self.0.write(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn the_calendar_keeps_its_opened_and_missed_days() {
        let calendar =
            CampaignCalendar { name: "winter".into(), image: String::new(), current_day: 4, days: 24, opened: vec![0, 2], missed: vec![1] };
        let bytes = body(|w| calendar.write(w));
        assert_eq!(CampaignCalendar::parse(&mut Reader::new(&bytes)).unwrap(), calendar);
        assert!(CampaignCalendar::parse(&mut Reader::new(&bytes[..bytes.len() - 1])).is_err());
    }

    #[test]
    fn doors_round_trip() {
        let opened = CalendarDoorOpened { opened: true, product: "lamp".into(), image: String::new(), furni_class: "lamp_a".into() };
        assert_eq!(CalendarDoorOpened::parse(&mut Reader::new(&body(|w| opened.write(w)))).unwrap(), opened);
        let door = OpenCalendarDoor { campaign: "winter".into(), day: 3 };
        let bytes = body(|w| door.write(w));
        assert_eq!(bytes, body(|w| OpenCalendarDoorAsStaff(door.clone()).write(w)));
        assert_eq!(OpenCalendarDoor::parse(&mut Reader::new(&bytes)).unwrap(), door);
    }
}
