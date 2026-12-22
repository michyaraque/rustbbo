use ahash::{AHashMap, AHashSet};
use proto::messages::{FailedPick, Issue, IssueState};

use super::bundle::{Bundle, Case, Matching};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Pick { issues: Vec<i32>, retry: Retry, reason: String },
    Release(Vec<i32>),
    Handle(i32),
    Drop(i32),
    Refresh(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Retry {
    pub enabled: bool,
    pub count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Nobody,
    Me,
    Others,
}

#[derive(Debug, Default)]
pub struct IssueBook {
    known: AHashSet<i32>,
    bundles: Vec<Bundle>,
    bundle_of: AHashMap<i32, i32>,
    picked: Vec<i32>,
    released: Vec<i32>,
    last_bundle: i32,
}

impl IssueBook {
    pub fn knows(&self, issue_id: i32) -> bool {
        self.known.contains(&issue_id)
    }

    pub fn bundle(&self, id: i32) -> Option<&Bundle> {
        self.bundles.iter().find(|bundle| bundle.id == id)
    }

    fn bundle_mut(&mut self, id: i32) -> Option<&mut Bundle> {
        self.bundles.iter_mut().find(|bundle| bundle.id == id)
    }

    pub fn holding(&self, issue_id: i32) -> impl Iterator<Item = &Bundle> {
        self.bundles.iter().filter(move |bundle| bundle.contains(issue_id))
    }

    pub fn held_by(&self, holder: Holder, me: i32) -> impl Iterator<Item = &Bundle> {
        self.bundles.iter().filter(move |bundle| match holder {
            Holder::Nobody => bundle.is_open(),
            Holder::Me => bundle.is_picked_by(me),
            Holder::Others => bundle.is_picked_by_other(me),
        })
    }

    pub fn ranked(&self, holder: Holder, me: i32, limit: usize) -> Vec<i32> {
        let mut ranked: Vec<(i32, i32, i32)> =
            self.held_by(holder, me).map(|bundle| (bundle.priority(), bundle.age_ms, bundle.id)).collect();
        ranked.sort_by_key(|&(priority, age, _)| (priority, age));
        ranked.truncate(limit);
        ranked.into_iter().map(|(.., id)| id).collect()
    }

    fn known_bundle(&mut self, case: &Case, orders: &mut Vec<Order>) -> Option<i32> {
        let issue = &case.issue;
        let id = self.bundle_of.get(&issue.id).copied()?;
        let bundle = self.bundle_mut(id)?;
        if bundle.matches(issue, Matching::SameHolder) {
            bundle.update(case.clone());
            return Some(id);
        }
        bundle.remove(issue.id);
        if bundle.is_empty() {
            self.bundles.retain(|bundle| bundle.id != id);
            orders.push(Order::Drop(id));
        }
        self.bundle_of.remove(&issue.id);
        None
    }

    fn joined_bundle(&mut self, case: &Case) -> Option<i32> {
        let bundle = self.bundles.iter_mut().find(|bundle| bundle.matches(&case.issue, Matching::SameHolder))?;
        bundle.update(case.clone());
        let id = bundle.id;
        self.bundle_of.entry(case.issue.id).or_insert(id);
        Some(id)
    }

    fn new_bundle(&mut self, case: Case) -> i32 {
        self.last_bundle += 1;
        let id = self.last_bundle;
        self.bundle_of.entry(case.issue.id).or_insert(id);
        self.bundles.push(Bundle::new(id, case));
        id
    }

    pub fn update(&mut self, issue: Issue, me: i32, now_ms: f64) -> Vec<Order> {
        let mut orders = Vec::new();
        let (issue_id, state, picker_id) = (issue.id, issue.state, issue.picker_id);
        let case = Case { issue, received_ms: now_ms };
        self.known.insert(issue_id);
        let known = self.known_bundle(&case, &mut orders);
        if state == IssueState::Closed {
            self.known.remove(&issue_id);
            return orders;
        }
        let joined = known.or_else(|| self.joined_bundle(&case));
        let grouped = match state {
            IssueState::Open => self.held_by(Holder::Me, me).find(|bundle| bundle.matches(&case.issue, Matching::AnyHolder)),
            _ => None,
        };
        let wanted = grouped.map(|bundle| bundle.first().map_or(0, |first| first.issue.id));
        let id = joined.unwrap_or_else(|| self.new_bundle(case));
        if self.picked.contains(&issue_id) {
            orders.push(Order::Handle(id));
            if picker_id != me && state == IssueState::Picked {
                orders.push(Order::Drop(id));
            }
        }
        if state == IssueState::Open {
            let released = self.released.iter().position(|released| *released == issue_id);
            match (released, wanted) {
                (None, Some(first)) => {
                    let reason = format!("matches bundle with issue: {first}");
                    orders.push(Order::Pick { issues: vec![issue_id], retry: Retry::default(), reason });
                }
                (Some(index), _) => {
                    self.released.remove(index);
                }
                (None, None) => {}
            }
        }
        orders.push(Order::Refresh(id));
        orders
    }

    pub fn handled(&mut self, bundle_id: i32) {
        let Some(bundle) = self.bundles.iter().find(|bundle| bundle.id == bundle_id) else { return };
        self.picked.retain(|issue| !bundle.contains(*issue));
    }

    pub fn forget(&mut self, issue_id: i32) {
        if let Some(&id) = self.bundle_of.get(&issue_id)
            && let Some(bundle) = self.bundle_mut(id)
        {
            bundle.remove(issue_id);
            if bundle.is_empty() {
                self.bundles.retain(|bundle| bundle.id != id);
            }
        }
        self.known.remove(&issue_id);
    }

    pub fn pick(&mut self, bundle_id: i32, reason: &str, retry: Retry) -> Option<Order> {
        let issues = self.bundle(bundle_id)?.ids();
        self.picked.extend(&issues);
        Some(Order::Pick { issues, retry, reason: reason.into() })
    }

    pub fn pick_next(&mut self, reason: &str, retry: Retry) -> Option<Order> {
        let next = self.bundles.iter().filter(|bundle| bundle.is_open()).min_by_key(|bundle| (bundle.priority(), bundle.age_ms))?;
        self.pick(next.id, reason, retry)
    }

    fn release_issues(&mut self, issues: Vec<i32>) -> Option<Order> {
        if issues.is_empty() {
            return None;
        }
        self.released.extend(&issues);
        Some(Order::Release(issues))
    }

    pub fn release(&mut self, bundle_id: i32) -> Option<Order> {
        let issues = self.bundle(bundle_id)?.ids();
        self.release_issues(issues)
    }

    pub fn release_all(&mut self, me: i32) -> Option<Order> {
        let issues = self.held_by(Holder::Me, me).flat_map(Bundle::ids).collect();
        self.release_issues(issues)
    }

    pub fn pick_failed(&mut self, failed: &[FailedPick]) -> Vec<Order> {
        let mut orders = Vec::new();
        for pick in failed {
            let Some(id) = self.holding(pick.issue_id).next().map(|bundle| bundle.id) else { continue };
            orders.push(Order::Drop(id));
            orders.extend(self.release(id));
        }
        orders
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: i32 = 1;
    const OTHER: i32 = 2;

    fn issue(id: i32, state: IssueState, picker_id: i32) -> Issue {
        Issue { id, state, picker_id, grouping_id: 5, reported_id: 30, ..Issue::default() }
    }

    fn bundles(book: &IssueBook, holder: Holder) -> Vec<Vec<i32>> {
        book.held_by(holder, ME).map(Bundle::ids).collect()
    }

    #[test]
    fn issues_of_the_same_group_share_a_bundle_until_somebody_picks_one() {
        let mut book = IssueBook::default();
        assert_eq!(book.update(issue(10, IssueState::Open, 0), ME, 0.0), [Order::Refresh(1)]);
        assert_eq!(book.update(issue(11, IssueState::Open, 0), ME, 0.0), [Order::Refresh(1)]);
        assert_eq!(bundles(&book, Holder::Nobody), [[10, 11]]);
        assert_eq!(book.update(issue(10, IssueState::Picked, OTHER), ME, 0.0), [Order::Refresh(2)]);
        assert_eq!((bundles(&book, Holder::Nobody), bundles(&book, Holder::Others)), (vec![vec![11]], vec![vec![10]]));
    }

    #[test]
    fn a_picked_bundle_opens_its_handler_once() {
        let mut book = IssueBook::default();
        book.update(issue(10, IssueState::Open, 0), ME, 0.0);
        let order = book.pick(1, "pick button", Retry::default());
        assert_eq!(order, Some(Order::Pick { issues: vec![10], retry: Retry::default(), reason: "pick button".into() }));
        let orders = book.update(issue(10, IssueState::Picked, ME), ME, 0.0);
        assert_eq!(orders, [Order::Drop(1), Order::Handle(2), Order::Refresh(2)]);
        book.handled(2);
        assert_eq!(book.update(issue(10, IssueState::Picked, ME), ME, 0.0), [Order::Refresh(2)]);
    }

    #[test]
    fn a_bundle_picked_by_somebody_else_closes_its_handler() {
        let mut book = IssueBook::default();
        book.update(issue(10, IssueState::Open, 0), ME, 0.0);
        book.pick(1, "", Retry::default());
        let orders = book.update(issue(10, IssueState::Picked, OTHER), ME, 0.0);
        assert_eq!(orders, [Order::Drop(1), Order::Handle(2), Order::Drop(2), Order::Refresh(2)]);
    }

    #[test]
    fn new_issues_of_my_group_are_picked_unless_i_released_them() {
        let mut book = IssueBook::default();
        book.update(issue(10, IssueState::Picked, ME), ME, 0.0);
        let orders = book.update(issue(11, IssueState::Open, 0), ME, 0.0);
        let reason = "matches bundle with issue: 10".to_owned();
        assert_eq!(orders, [Order::Pick { issues: vec![11], retry: Retry::default(), reason }, Order::Refresh(2)]);
        book.update(issue(11, IssueState::Picked, ME), ME, 0.0);
        assert_eq!(book.release_all(ME), Some(Order::Release(vec![10, 11])));
        assert!(!book.update(issue(11, IssueState::Open, 0), ME, 0.0).iter().any(|order| matches!(order, Order::Pick { .. })));
    }

    #[test]
    fn the_next_bundle_is_the_most_urgent_and_then_the_youngest() {
        let mut book = IssueBook::default();
        for (id, priority, age_ms) in [(1, 5, 10), (2, 3, 90), (3, 3, 40)] {
            book.update(Issue { id, priority, age_ms, ..Issue::default() }, ME, 0.0);
        }
        assert_eq!(book.ranked(Holder::Nobody, ME, 200), [3, 2, 1]);
        assert_eq!(book.ranked(Holder::Nobody, ME, 1), [3]);
        assert!(matches!(book.pick_next("next", Retry::default()), Some(Order::Pick { issues, .. }) if issues == [3]));
    }

    #[test]
    fn closed_and_deleted_issues_leave_their_bundles() {
        let mut book = IssueBook::default();
        book.update(issue(10, IssueState::Open, 0), ME, 0.0);
        assert!(book.knows(10));
        assert_eq!(book.update(issue(10, IssueState::Closed, 0), ME, 0.0), [Order::Drop(1)]);
        assert!(!book.knows(10) && bundles(&book, Holder::Nobody).is_empty());
        book.update(issue(12, IssueState::Open, 0), ME, 0.0);
        book.forget(12);
        assert!(!book.knows(12) && bundles(&book, Holder::Nobody).is_empty());
    }

    #[test]
    fn a_failed_pick_releases_the_bundle() {
        let mut book = IssueBook::default();
        book.update(issue(10, IssueState::Open, 0), ME, 0.0);
        let failed = [FailedPick { issue_id: 10, picker_id: OTHER }, FailedPick { issue_id: 99, picker_id: OTHER }];
        assert_eq!(book.pick_failed(&failed), [Order::Drop(1), Order::Release(vec![10])]);
    }
}
