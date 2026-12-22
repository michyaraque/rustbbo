#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RentedItem {
    Placed(i32),
    Stored(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RentRequest {
    Extend,
    Buyout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RentOrder {
    pub item: RentedItem,
    pub type_id: i32,
    pub wall: bool,
    pub request: RentRequest,
}
