use super::Outgoing;
use super::users::user_id_message;
use crate::wire::{Reader, WireResult, Writer};

user_id_message!(RentableSpaceRent, RentableSpaceCancelRent);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetRentableSpaceStatus(pub i32);

impl Outgoing for GetRentableSpaceStatus {
    const NAME: &'static str = "RentableSpaceStatus";

    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RentableSpaceStatus {
    pub rented: bool,
    pub refusal: i32,
    pub renter_id: i32,
    pub renter_name: String,
    pub seconds_left: i32,
    pub price: i32,
}

impl RentableSpaceStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            rented: r.bool()?,
            refusal: r.int()?,
            renter_id: r.int()?,
            renter_name: r.string()?,
            seconds_left: r.int()?,
            price: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.rented).int(self.refusal).int(self.renter_id).str(&self.renter_name).int(self.seconds_left).int(self.price);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_keeps_the_order_of_the_wire() {
        let status =
            RentableSpaceStatus { rented: true, refusal: 100, renter_id: 4, renter_name: "Alma".into(), seconds_left: 60, price: 20 };
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 0);
        status.write(&mut w);
        w.finish();
        assert_eq!(buf[6..11], [1, 0, 0, 0, 100]);
        assert_eq!(RentableSpaceStatus::parse(&mut Reader::new(&buf[6..])).unwrap(), status);
    }
}
