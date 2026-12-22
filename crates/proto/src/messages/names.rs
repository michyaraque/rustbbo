use crate::messages::Outgoing;
use crate::messages::users::empty_message;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NameResult {
    #[default]
    Ok,
    Required,
    TooShort,
    TooLong,
    NotValid,
    InUse,
    ChangeNotAllowed,
    MergeHotelDown,
    Other(i32),
}

impl NameResult {
    pub fn from_wire(code: i32) -> Self {
        match code {
            0 => Self::Ok,
            1 => Self::Required,
            2 => Self::TooShort,
            3 => Self::TooLong,
            4 => Self::NotValid,
            5 => Self::InUse,
            6 => Self::ChangeNotAllowed,
            7 => Self::MergeHotelDown,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::Ok => 0,
            Self::Required => 1,
            Self::TooShort => 2,
            Self::TooLong => 3,
            Self::NotValid => 4,
            Self::InUse => 5,
            Self::ChangeNotAllowed => 6,
            Self::MergeHotelDown => 7,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NameCheck {
    pub result: NameResult,
    pub name: String,
    pub suggestions: Vec<String>,
}

impl NameCheck {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (code, name) = (r.int()?, r.string()?);
        let suggestions = (0..r.int()?.max(0)).map(|_| r.string()).collect::<WireResult<_>>()?;
        Ok(Self { result: NameResult::from_wire(code), name, suggestions })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.result.to_wire()).str(&self.name).int(self.suggestions.len() as i32);
        for s in &self.suggestions {
            w.str(s);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserNameChanged {
    pub web_id: i32,
    pub id: i32,
    pub new_name: String,
}

impl UserNameChanged {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { web_id: r.int()?, id: r.int()?, new_name: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.web_id).int(self.id).str(&self.new_name);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaidNameChangeOffer {
    pub days_left: i32,
    pub reservation_limit: i32,
    pub credits: i32,
    pub currency: i32,
    pub activity_point_type: i32,
    pub banned: bool,
}

impl PaidNameChangeOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            days_left: r.int()?,
            reservation_limit: r.int()?,
            credits: r.int()?,
            currency: r.int()?,
            activity_point_type: r.int()?,
            banned: r.bool()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.days_left).int(self.reservation_limit).int(self.credits).int(self.currency);
        w.int(self.activity_point_type).bool(self.banned);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NameReservation {
    pub id: i32,
    pub name: String,
}

pub fn parse_name_reservations(r: &mut Reader) -> WireResult<Vec<NameReservation>> {
    (0..r.int()?.max(0)).map(|_| Ok(NameReservation { id: r.int()?, name: r.string()? })).collect()
}

pub fn write_name_reservations(w: &mut Writer, reservations: &[NameReservation]) {
    w.int(reservations.len() as i32);
    for n in reservations {
        w.int(n.id).str(&n.name);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaidNameChangeResult {
    #[default]
    Success,
    InvalidName,
    NameInUse,
    NameReserved,
    NotAllowed,
    NoClub,
    Banned,
    Other(i16),
}

impl PaidNameChangeResult {
    pub fn from_wire(code: i16) -> Self {
        match code {
            1 => Self::Success,
            2 => Self::InvalidName,
            3 => Self::NameInUse,
            4 => Self::NameReserved,
            5 => Self::NotAllowed,
            6 => Self::NoClub,
            9 => Self::Banned,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i16 {
        match self {
            Self::Success => 1,
            Self::InvalidName => 2,
            Self::NameInUse => 3,
            Self::NameReserved => 4,
            Self::NotAllowed => 5,
            Self::NoClub => 6,
            Self::Banned => 9,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PurchaseNameChangeResult {
    pub result: PaidNameChangeResult,
    pub name: String,
}

impl PurchaseNameChangeResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let result = PaidNameChangeResult::from_wire(r.short()?);
        let name = if r.remaining() > 0 { r.string()? } else { String::new() };
        Ok(Self { result, name })
    }

    pub fn write(&self, w: &mut Writer) {
        w.short(self.result.to_wire()).str(&self.name);
    }
}

macro_rules! name_message {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $ty(pub String);

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, w: &mut Writer) {
                w.str(&self.0);
            }
        }
    )*};
}

name_message!(CheckUserName, ChangeUserName, ChangeUserNameInRoom, PurchaseNameChange);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseNameReservation(pub i32);

impl Outgoing for ReleaseNameReservation {
    const NAME: &'static str = "ReleaseNameReservation";
    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

empty_message!(InfoRetrieve);

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn name_checks_carry_their_suggestions() {
        let check = NameCheck { result: NameResult::InUse, name: "Lumo".into(), suggestions: vec!["Lumo1".into(), "Lumo2".into()] };
        assert_eq!(NameCheck::parse(&mut Reader::new(&body(|w| check.write(w)))).unwrap(), check);
        assert_eq!(NameResult::from_wire(9), NameResult::Other(9));
        assert_eq!(NameResult::from_wire(7).to_wire(), 7);
    }

    #[test]
    fn paid_offers_follow_the_reference_order() {
        let b = body(|w| {
            w.int(3).int(5).int(20).int(2).int(5).bool(true);
        });
        let offer = PaidNameChangeOffer::parse(&mut Reader::new(&b)).unwrap();
        assert_eq!(
            offer,
            PaidNameChangeOffer { days_left: 3, reservation_limit: 5, credits: 20, currency: 2, activity_point_type: 5, banned: true }
        );
        assert_eq!(body(|w| offer.write(w)), b);
    }

    #[test]
    fn reservations_round_trip() {
        let list = vec![NameReservation { id: 4, name: "Brisa".into() }, NameReservation { id: 9, name: "Nube".into() }];
        assert_eq!(parse_name_reservations(&mut Reader::new(&body(|w| write_name_reservations(w, &list)))).unwrap(), list);
    }

    #[test]
    fn purchase_results_read_a_short_and_an_optional_name() {
        let b = body(|w| {
            w.short(3);
        });
        let parsed = PurchaseNameChangeResult::parse(&mut Reader::new(&b)).unwrap();
        assert_eq!(parsed, PurchaseNameChangeResult { result: PaidNameChangeResult::NameInUse, name: String::new() });
        let full = PurchaseNameChangeResult { result: PaidNameChangeResult::Success, name: "Coral".into() };
        assert_eq!(PurchaseNameChangeResult::parse(&mut Reader::new(&body(|w| full.write(w)))).unwrap(), full);
        assert_eq!(PaidNameChangeResult::from_wire(9), PaidNameChangeResult::Banned);
    }

    #[test]
    fn composers_write_their_single_argument() {
        assert_eq!(
            body(|w| CheckUserName("Lumo".into()).write(w)),
            body(|w| {
                w.str("Lumo");
            })
        );
        assert_eq!(
            body(|w| ReleaseNameReservation(7).write(w)),
            body(|w| {
                w.int(7);
            })
        );
        assert_eq!(
            (PurchaseNameChange::NAME, ChangeUserNameInRoom::NAME, InfoRetrieve::NAME),
            ("PurchaseNameChange", "ChangeUserNameInRoom", "InfoRetrieve")
        );
    }

    #[test]
    fn name_changes_carry_both_ids() {
        let changed = UserNameChanged { web_id: 11, id: 3, new_name: "Coral".into() };
        assert_eq!(UserNameChanged::parse(&mut Reader::new(&body(|w| changed.write(w)))).unwrap(), changed);
    }
}
