pub const DUCKETS: i32 = 0;

#[derive(Debug, Clone, Default)]
pub struct Wallet {
    pub credits: i32,
    points: Vec<(i32, i32)>,
}

impl Wallet {
    pub fn set_points(&mut self, kind: i32, amount: i32) {
        match self.points.iter_mut().find(|(k, _)| *k == kind) {
            Some(entry) => entry.1 = amount,
            None => self.points.push((kind, amount)),
        }
    }

    pub fn points(&self, kind: i32) -> i32 {
        self.points.iter().find(|(k, _)| *k == kind).map_or(0, |(_, v)| *v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_are_kept_per_type() {
        let mut wallet = Wallet::default();
        assert_eq!(wallet.points(DUCKETS), 0);
        wallet.set_points(DUCKETS, 40);
        wallet.set_points(5, 3);
        wallet.set_points(DUCKETS, 12);
        assert_eq!((wallet.points(DUCKETS), wallet.points(5)), (12, 3));
    }
}
