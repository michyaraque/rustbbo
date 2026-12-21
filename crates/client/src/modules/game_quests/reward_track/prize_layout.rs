use proto::messages::RewardTrackPrize;

const EPSILON: f64 = 1e-4;
const DOUBLING_STEPS: usize = 32;
const BISECTION_STEPS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measures {
    pub visible_width: f64,
    pub prize_width: f64,
    pub spacing: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrizeLayout {
    visible_width: f64,
    first_center: f64,
    least_points: f64,
    points_per_page: f64,
    distance_per_point: f64,
    zero: f64,
    pages: usize,
}

fn smallest_gap(prizes: &[RewardTrackPrize], premium: bool) -> Option<i32> {
    let points: Vec<i32> = prizes.iter().filter(|prize| prize.premium == premium).map(|prize| prize.required_points).collect();
    points.windows(2).map(|pair| pair[1] - pair[0]).filter(|gap| *gap > 0).min()
}

fn page_of(points: f64, points_per_page: f64) -> usize {
    if points <= 0.0 { 0 } else { (((points - EPSILON) / points_per_page).ceil() - 1.0).max(0.0) as usize }
}

impl PrizeLayout {
    pub fn new(prizes: &[RewardTrackPrize], measures: Measures) -> Self {
        let Measures { visible_width, prize_width, spacing } = measures;
        let most = prizes.iter().map(|prize| prize.required_points).max().unwrap_or(0).max(0);
        let least = prizes.iter().map(|prize| prize.required_points).min().unwrap_or(0).max(0);
        let gap = smallest_gap(prizes, false).into_iter().chain(smallest_gap(prizes, true)).min().unwrap_or(most.max(1));
        let gap = f64::from(gap);
        let closest = (prize_width + spacing) / gap;
        let mut layout = Self {
            visible_width,
            first_center: prize_width / 2.0 + spacing,
            least_points: f64::from(least),
            points_per_page: 1.0,
            distance_per_point: closest,
            zero: 0.0,
            pages: 1,
        };
        layout.points_per_page = ((layout.usable_width(closest) / closest / gap).floor().max(1.0) * gap).max(1.0);
        layout.distance_per_point = layout.widest_distance(closest);
        layout.zero = layout.zero_offset(layout.distance_per_point);
        layout.pages = prizes.iter().map(|prize| page_of(f64::from(prize.required_points), layout.points_per_page)).max().unwrap_or(0) + 1;
        layout
    }

    fn zero_offset(&self, distance: f64) -> f64 {
        (self.first_center - self.least_points * distance).max(0.0)
    }

    fn usable_width(&self, distance: f64) -> f64 {
        (self.visible_width - self.first_center - self.zero_offset(distance)).max(1.0)
    }

    fn fits(&self, distance: f64) -> bool {
        self.points_per_page * distance <= self.usable_width(distance) + EPSILON
    }

    fn widest_distance(&self, start: f64) -> f64 {
        let (mut fitting, mut candidate) = (start, start);
        for _ in 0..DOUBLING_STEPS {
            candidate *= 2.0;
            if !self.fits(candidate) {
                break;
            }
            fitting = candidate;
        }
        for _ in 0..BISECTION_STEPS {
            let middle = (fitting + candidate) / 2.0;
            if self.fits(middle) {
                fitting = middle;
            } else {
                candidate = middle;
            }
        }
        fitting
    }

    pub fn x(&self, points: i32, page: usize) -> f64 {
        self.zero + (f64::from(points) - page as f64 * self.points_per_page) * self.distance_per_point
    }

    pub fn page(&self, points: i32) -> usize {
        page_of(f64::from(points), self.points_per_page).min(self.pages - 1)
    }

    pub fn pages(&self) -> usize {
        self.pages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEASURES: Measures = Measures { visible_width: 598.0, prize_width: 80.0, spacing: 15.0 };

    fn prizes(points: &[i32]) -> Vec<RewardTrackPrize> {
        points.iter().map(|&required_points| RewardTrackPrize { required_points, ..RewardTrackPrize::default() }).collect()
    }

    #[test]
    fn prizes_are_spread_over_pages_without_touching() {
        let points = [10, 20, 30, 40, 50, 60, 70, 80];
        let layout = PrizeLayout::new(&prizes(&points), MEASURES);
        assert_eq!(layout.pages(), 2);
        assert_eq!((layout.page(0), layout.page(50), layout.page(60), layout.page(500)), (0, 0, 1, 1));
        let gap = layout.x(20, 0) - layout.x(10, 0);
        assert!(gap >= 95.0, "gap {gap}");
        assert!(layout.x(50, 0) <= 598.0 - 55.0 + 0.01);
    }

    #[test]
    fn a_single_prize_uses_its_own_points_as_the_scale() {
        let layout = PrizeLayout::new(&prizes(&[40]), MEASURES);
        assert_eq!((layout.pages(), layout.page(40)), (1, 0));
        assert!(layout.x(40, 0) > 0.0);
        assert_eq!(PrizeLayout::new(&[], MEASURES).pages(), 1);
    }
}
