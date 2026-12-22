const PENDING_TIMEOUT_MS: f64 = 5000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub furni_class: String,
    pub figure: String,
    pub gender: String,
    pub at_ms: f64,
}

impl Pending {
    pub fn fresh(&self, now_ms: f64) -> bool {
        now_ms - self.at_ms <= PENDING_TIMEOUT_MS
    }

    pub fn bound_by(&self, bound: &[String]) -> bool {
        bound.contains(&self.furni_class)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avatar::kind::PartKind;

    #[test]
    fn dressing_replaces_the_part_and_keeps_its_colours() {
        let ch = PartKind::new("ch").unwrap();
        let ha = PartKind::new("ha").unwrap();
        let figure = crate::imaging::figure_container::dressed("hd-180-1.ch-215-66.lg-270-82", "M", &[(ch, 3002), (ha, 4001)]);
        assert_eq!(figure, "hd-180-1.ch-3002-66.lg-270-82.ha-4001");
    }

    #[test]
    fn a_pending_request_waits_five_seconds_for_its_furni() {
        let pending = Pending { furni_class: "clothing_cap".into(), figure: String::new(), gender: "M".into(), at_ms: 1000.0 };
        assert!(pending.fresh(6000.0) && !pending.fresh(6001.0));
        assert!(pending.bound_by(&["other".into(), "clothing_cap".into()]));
        assert!(!pending.bound_by(&[]));
    }
}
