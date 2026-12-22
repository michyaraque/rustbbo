use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteMembershipUpdate {
    pub room_index: i32,
    pub group_id: i32,
    pub status: i32,
    pub group_name: String,
}

impl FavoriteMembershipUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_index: r.int()?, group_id: r.int()?, status: r.int()?, group_name: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_index).int(self.group_id).int(self.status).str(&self.group_name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_favourite_group_names_its_member() {
        let update = FavoriteMembershipUpdate { room_index: 3, group_id: 12, status: 1, group_name: "Builders".into() };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        update.write(&mut w);
        w.finish();
        assert_eq!(FavoriteMembershipUpdate::parse(&mut Reader::new(&out[6..])).unwrap(), update);
    }
}
