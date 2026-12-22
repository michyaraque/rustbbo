use proto::messages::{Issue, IssueState};

const MINUTE_MS: f64 = 60_000.0;
const HOUR_MINUTES: i64 = 60;
const FIRST_TOPIC: i32 = 1;
const LAST_TOPIC: i32 = 99;

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub issue: Issue,
    pub received_ms: f64,
}

impl Case {
    pub fn open_time(&self, now_ms: f64) -> String {
        let minutes = ((f64::from(self.issue.age_ms) + now_ms - self.received_ms) / MINUTE_MS).floor() as i64;
        format!("{:02}:{:02}", minutes.div_euclid(HOUR_MINUTES), minutes.rem_euclid(HOUR_MINUTES))
    }

    fn has_topic(&self) -> bool {
        (FIRST_TOPIC..=LAST_TOPIC).contains(&self.issue.reported_category_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matching {
    SameHolder,
    AnyHolder,
}

#[derive(Debug, Clone)]
pub struct Bundle {
    pub id: i32,
    pub state: IssueState,
    pub picker_id: i32,
    pub picker_name: String,
    pub reported_id: i32,
    pub age_ms: i32,
    grouping_id: i32,
    cases: Vec<Case>,
    oldest: Option<i32>,
}

impl Bundle {
    pub fn new(id: i32, case: Case) -> Self {
        let issue = &case.issue;
        let mut bundle = Self {
            id,
            state: issue.state,
            picker_id: issue.picker_id,
            picker_name: issue.picker_name.clone(),
            reported_id: issue.reported_id,
            age_ms: 0,
            grouping_id: issue.grouping_id,
            cases: Vec::new(),
            oldest: None,
        };
        bundle.add(case);
        bundle
    }

    pub fn cases(&self) -> &[Case] {
        &self.cases
    }

    pub fn is_empty(&self) -> bool {
        self.cases.is_empty()
    }

    pub fn ids(&self) -> Vec<i32> {
        self.cases.iter().map(|case| case.issue.id).collect()
    }

    pub fn case(&self, issue_id: i32) -> Option<&Case> {
        self.cases.iter().find(|case| case.issue.id == issue_id)
    }

    pub fn contains(&self, issue_id: i32) -> bool {
        self.case(issue_id).is_some()
    }

    pub fn messages(&self) -> usize {
        self.cases.iter().filter(|case| !case.issue.message.is_empty()).count()
    }

    pub fn is_open(&self) -> bool {
        self.state == IssueState::Open
    }

    pub fn is_picked_by(&self, user_id: i32) -> bool {
        self.state == IssueState::Picked && self.picker_id == user_id
    }

    pub fn is_picked_by_other(&self, user_id: i32) -> bool {
        self.state == IssueState::Picked && self.picker_id != user_id
    }

    pub fn matches(&self, issue: &Issue, matching: Matching) -> bool {
        self.grouping_id != 0
            && self.grouping_id == issue.grouping_id
            && self.reported_id == issue.reported_id
            && (matching == Matching::AnyHolder || (self.state == issue.state && self.picker_id == issue.picker_id))
    }

    pub fn first(&self) -> Option<&Case> {
        let most_urgent =
            |with_topic: bool| self.cases.iter().filter(|case| case.has_topic() == with_topic).min_by_key(|case| case.issue.priority);
        most_urgent(true).or_else(|| most_urgent(false))
    }

    pub fn priority(&self) -> i32 {
        self.first().map_or(0, |case| case.issue.priority)
    }

    pub fn open_time(&self, now_ms: f64) -> String {
        self.oldest.and_then(|id| self.case(id)).map(|case| case.open_time(now_ms)).unwrap_or_default()
    }

    fn longest_waiting(&self) -> Option<&Case> {
        self.cases.iter().rev().max_by_key(|case| case.issue.age_ms)
    }

    fn add(&mut self, case: Case) {
        self.age_ms = case.issue.age_ms;
        let oldest_age = self.oldest.and_then(|id| self.case(id)).map(|oldest| oldest.issue.age_ms);
        if oldest_age.is_none_or(|age| case.issue.age_ms > age) {
            self.oldest = Some(case.issue.id);
        }
        self.cases.push(case);
    }

    fn take(&mut self, issue_id: i32) {
        self.cases.retain(|case| case.issue.id != issue_id);
        self.oldest.take_if(|oldest| *oldest == issue_id);
    }

    pub fn update(&mut self, case: Case) {
        self.take(case.issue.id);
        self.add(case);
    }

    pub fn remove(&mut self, issue_id: i32) {
        self.take(issue_id);
        self.oldest = self.oldest.or_else(|| self.longest_waiting().map(|case| case.issue.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(id: i32, category: i32, priority: i32, age_ms: i32) -> Case {
        let issue = Issue { id, reported_category_id: category, priority, age_ms, grouping_id: 4, ..Issue::default() };
        Case { issue, received_ms: 1000.0 }
    }

    #[test]
    fn issues_with_a_topic_go_before_more_urgent_ones_without() {
        let mut bundle = Bundle::new(1, case(1, 101, 1, 0));
        bundle.update(case(2, 6, 9, 0));
        bundle.update(case(3, 7, 5, 0));
        bundle.update(case(4, 7, 5, 0));
        assert_eq!((bundle.first().map(|case| case.issue.id), bundle.priority()), (Some(3), 5));
    }

    #[test]
    fn the_open_time_is_the_one_of_the_oldest_issue() {
        let mut bundle = Bundle::new(1, case(1, 1, 1, 60_000));
        bundle.update(case(2, 1, 1, 3_720_000));
        assert_eq!(bundle.open_time(1000.0), "01:02");
        assert_eq!(bundle.open_time(61_000.0), "01:03");
        bundle.remove(2);
        assert_eq!(bundle.open_time(1000.0), "00:01");
        assert_eq!(bundle.age_ms, 3_720_000);
    }

    #[test]
    fn only_grouped_issues_about_the_same_user_match() {
        let bundle = Bundle::new(1, case(1, 1, 1, 0));
        let mut other = case(2, 1, 1, 0).issue;
        assert!(bundle.matches(&other, Matching::SameHolder));
        other.state = IssueState::Picked;
        assert!(!bundle.matches(&other, Matching::SameHolder) && bundle.matches(&other, Matching::AnyHolder));
        other.reported_id = 8;
        assert!(!bundle.matches(&other, Matching::AnyHolder));
        let alone = Bundle::new(1, Case { issue: Issue::default(), received_ms: 0.0 });
        assert!(!alone.matches(&Issue::default(), Matching::AnyHolder));
    }
}
