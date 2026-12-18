#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Inputs {
    pub has_event: bool,
    pub owner: bool,
    pub modifier: bool,
    pub expanded: bool,
    pub can_extend: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Panel {
    pub owner_background: bool,
    pub visitor_background: bool,
    pub contracted_background: bool,
    pub modify: bool,
    pub extend: bool,
    pub get_event: bool,
    pub in_progress: bool,
    pub description: bool,
    pub header: bool,
    pub visible: bool,
    pub tall: bool,
}

impl Panel {
    pub fn of(i: Inputs) -> Option<Self> {
        if !i.has_event && !i.owner && !i.modifier {
            return None;
        }
        let open = i.expanded && i.has_event;
        let owner_background = open && i.owner;
        let visitor_background = open && !i.owner;
        let contracted_background = !i.expanded || !i.has_event;
        let modify = open && i.modifier;
        let in_progress = open && !i.modifier;
        let description = open;
        let get_event = !i.has_event && i.modifier;
        let shown = owner_background || visitor_background || contracted_background || modify || in_progress || description;
        Some(Self {
            owner_background,
            visitor_background,
            contracted_background,
            modify,
            extend: modify && i.can_extend,
            get_event,
            in_progress,
            description,
            header: i.has_event,
            visible: (i.has_event && shown) || get_event,
            tall: open,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdLimits {
    pub limit_total_time: bool,
    pub duration_minutes: i32,
    pub maximum_total_minutes: i32,
}

impl AdLimits {
    pub fn can_extend(self, now_ms: f64, expires_ms: f64) -> bool {
        if !self.limit_total_time {
            return true;
        }
        expires_ms + f64::from(self.duration_minutes) * 60_000.0 < now_ms + f64::from(self.maximum_total_minutes) * 60_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitors_without_rights_see_nothing_when_no_event_runs() {
        assert_eq!(Panel::of(Inputs { expanded: true, ..Inputs::default() }), None);
    }

    #[test]
    fn owners_without_an_event_get_the_contracted_promotion_link() {
        let p = Panel::of(Inputs { owner: true, modifier: true, expanded: true, ..Inputs::default() }).unwrap();
        assert!(p.visible && p.get_event && p.contracted_background && !p.header && !p.tall);
        assert!(!p.owner_background && !p.description && !p.modify);
    }

    #[test]
    fn an_expanded_event_shows_its_text_and_the_rights_decide_the_links() {
        let visitor = Panel::of(Inputs { has_event: true, expanded: true, ..Inputs::default() }).unwrap();
        assert!(visitor.visible && visitor.visitor_background && visitor.in_progress && visitor.description && visitor.tall);
        assert!(!visitor.modify && !visitor.get_event && !visitor.contracted_background);
        let owner = Panel::of(Inputs { has_event: true, owner: true, modifier: true, expanded: true, can_extend: true }).unwrap();
        assert!(owner.owner_background && owner.modify && owner.extend && !owner.in_progress);
    }

    #[test]
    fn a_contracted_event_keeps_only_its_header() {
        let p = Panel::of(Inputs { has_event: true, modifier: true, ..Inputs::default() }).unwrap();
        assert!(p.visible && p.header && p.contracted_background && !p.tall);
        assert!(!p.description && !p.modify && !p.extend && !p.get_event);
    }

    #[test]
    fn extending_is_bounded_by_the_maximum_total_time() {
        let limits = AdLimits { limit_total_time: true, duration_minutes: 120, maximum_total_minutes: 10080 };
        let minutes = |m: f64| m * 60_000.0;
        assert!(limits.can_extend(0.0, minutes(9959.0)));
        assert!(!limits.can_extend(0.0, minutes(9960.0)));
        assert!(AdLimits { limit_total_time: false, ..limits }.can_extend(0.0, minutes(1e6)));
    }
}
