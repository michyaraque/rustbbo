use proto::messages::{
    LEADERBOARD_MAX_CHOICES, LEADERBOARD_MAX_CHUNK_ROWS, LEADERBOARD_MAX_COLUMNS, LEADERBOARD_MAX_OVERLAYS, LEADERBOARD_PAGE_SIZES,
    LeaderboardDescriptor, VariableLeaderboardChunkUpdate, VariableLeaderboardReplaceSubscription, VariableLeaderboardSnapshot,
};

use super::overlay::Overlay;

pub const NULL_VARIABLE_ID: &str = "0";
const USERNAME_COLUMN: i32 = 0;
const WIDTHS: std::ops::RangeInclusive<i32> = 0..=3;

pub type Subscription = VariableLeaderboardReplaceSubscription;

#[derive(Default)]
pub struct Leaderboards {
    room: Option<i32>,
    snapshot_received: bool,
    host: bool,
    overlays: Vec<Overlay>,
}

pub fn is_valid(d: &LeaderboardDescriptor) -> bool {
    if d.columns.is_empty()
        || d.columns.len() > LEADERBOARD_MAX_COLUMNS
        || d.columns[0].kind != USERNAME_COLUMN
        || d.choices.len() > LEADERBOARD_MAX_CHOICES
        || !(0..LEADERBOARD_PAGE_SIZES.len() as i32).contains(&d.page_size_option)
        || d.columns.iter().any(|c| !WIDTHS.contains(&c.width))
    {
        return false;
    }
    let mut seen: Vec<&str> = Vec::with_capacity(d.choices.len());
    for choice in &d.choices {
        if choice.variable_id.is_empty() || seen.contains(&choice.variable_id.as_str()) {
            return false;
        }
        seen.push(&choice.variable_id);
    }
    if d.choices.is_empty() { d.default_variable_id == NULL_VARIABLE_ID } else { seen.contains(&d.default_variable_id.as_str()) }
}

pub fn resolve_selection(d: &LeaderboardDescriptor, current: Option<&str>) -> Option<String> {
    if d.choices.is_empty() {
        return None;
    }
    match current.filter(|c| d.choices.iter().any(|choice| choice.variable_id == *c)) {
        Some(c) => Some(c.to_string()),
        None => Some(d.default_variable_id.clone()),
    }
}

impl Leaderboards {
    pub fn overlays(&self) -> &[Overlay] {
        &self.overlays
    }

    pub fn overlays_mut(&mut self) -> &mut [Overlay] {
        &mut self.overlays
    }

    pub fn overlay_mut(&mut self, id: i32) -> Option<&mut Overlay> {
        self.overlays.iter_mut().find(|o| o.id() == id)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn on_room_entry(&mut self, room_id: i32, out: &mut Vec<Subscription>) {
        if room_id == 0 || self.room == Some(room_id) {
            return;
        }
        self.clear();
        self.room = Some(room_id);
        out.push(Subscription { overlay_id: 0, query_revision: 0, variable_id: NULL_VARIABLE_ID.into(), chunks: Vec::new() });
    }

    pub fn bind_host(&mut self, out: &mut Vec<Subscription>) {
        if self.host || self.room.is_none() {
            return;
        }
        self.host = true;
        for i in 0..self.overlays.len() {
            let o = &self.overlays[i];
            if o.selected.is_some() && o.subscribed_variable.is_none() {
                self.bootstrap(i, out);
            }
        }
    }

    pub fn on_snapshot(&mut self, snapshot: VariableLeaderboardSnapshot, out: &mut Vec<Subscription>) {
        if self.room.is_none() {
            return;
        }
        self.snapshot_received = true;
        let present: Vec<i32> = snapshot.descriptors.iter().map(|d| d.overlay_id).collect();
        for descriptor in snapshot.descriptors {
            self.apply_descriptor(descriptor, out);
        }
        self.overlays.retain(|o| present.contains(&o.id()));
    }

    fn apply_descriptor(&mut self, d: LeaderboardDescriptor, out: &mut Vec<Subscription>) {
        if !is_valid(&d) {
            return;
        }
        match self.overlays.iter().position(|o| o.id() == d.overlay_id) {
            None => {
                if self.overlays.len() >= LEADERBOARD_MAX_OVERLAYS {
                    return;
                }
                let selection = resolve_selection(&d, None);
                let mut overlay = Overlay::new(d);
                overlay.reset_query_scope(selection);
                self.overlays.push(overlay);
                if self.host {
                    self.bootstrap(self.overlays.len() - 1, out);
                }
            }
            Some(i) => {
                let overlay = &mut self.overlays[i];
                if d.query_revision < overlay.descriptor.query_revision {
                    return;
                }
                let (revision, selected) = (overlay.descriptor.query_revision, overlay.selected.clone());
                let selection = resolve_selection(&d, selected.as_deref());
                let new_revision = d.query_revision;
                overlay.apply_descriptor(d);
                if new_revision != revision || selection != selected {
                    overlay.reset_query_scope(selection);
                    if self.host {
                        self.bootstrap(i, out);
                    }
                }
                self.sync_page_size(i, out);
            }
        }
    }

    pub fn on_chunk(&mut self, chunk: VariableLeaderboardChunkUpdate, out: &mut Vec<Subscription>) {
        if self.room.is_none() || !self.snapshot_received {
            return;
        }
        let Some(i) = self.overlays.iter().position(|o| o.id() == chunk.overlay_id) else { return };
        let overlay = &mut self.overlays[i];
        if chunk.query_revision != overlay.descriptor.query_revision
            || overlay.selected.as_deref() != Some(chunk.selected_variable_id.as_str())
            || !overlay.has_requested(chunk.chunk_index)
            || chunk.rows.len() > LEADERBOARD_MAX_CHUNK_ROWS
        {
            return;
        }
        let Some(target) = overlay.chunk_mut(chunk.chunk_index) else { return };
        target.apply(chunk.rows);
        overlay.paging.apply_exact_total(chunk.total_count);
        overlay.dirty = true;
        self.reconcile(i, out);
    }

    pub fn select(&mut self, overlay_id: i32, variable: &str, out: &mut Vec<Subscription>) -> bool {
        let Some(i) = self.overlays.iter().position(|o| o.id() == overlay_id) else { return false };
        let overlay = &mut self.overlays[i];
        if overlay.selected.as_deref() == Some(variable) || !overlay.offers(variable) {
            return false;
        }
        overlay.reset_query_scope(Some(variable.to_string()));
        self.bootstrap(i, out);
        true
    }

    pub fn move_page(&mut self, overlay_id: i32, delta: i32, out: &mut Vec<Subscription>) -> bool {
        let Some(i) = self.overlays.iter().position(|o| o.id() == overlay_id) else { return false };
        let overlay = &mut self.overlays[i];
        let page = overlay.paging.client_page() + delta;
        if !overlay.paging.move_to(page) {
            return false;
        }
        overlay.dirty = true;
        self.reconcile(i, out);
        true
    }

    pub fn edit_entries(&mut self, overlay_id: i32, entries: Option<i32>, out: &mut Vec<Subscription>) {
        let Some(i) = self.overlays.iter().position(|o| o.id() == overlay_id) else { return };
        self.overlays[i].edited_entries = entries;
        self.sync_page_size(i, out);
    }

    fn sync_page_size(&mut self, i: usize, out: &mut Vec<Subscription>) {
        let overlay = &mut self.overlays[i];
        let entries = overlay.entries();
        if overlay.paging.entries_per_page() != entries {
            overlay.paging.set_entries_per_page(entries);
            overlay.dirty = true;
            self.reconcile(i, out);
        }
    }

    fn bootstrap(&mut self, i: usize, out: &mut Vec<Subscription>) {
        if self.overlays[i].selected.is_none() {
            self.overlays[i].clear_subscription();
            return;
        }
        self.reconcile(i, out);
    }

    fn reconcile(&mut self, i: usize, out: &mut Vec<Subscription>) {
        if self.room.is_none() || !self.snapshot_received {
            return;
        }
        let overlay = &mut self.overlays[i];
        let Some(variable) = overlay.selected.clone() else { return };
        let chunks = overlay.paging.desired_chunks();
        if overlay.replace_subscription(chunks) {
            out.push(Subscription {
                overlay_id: overlay.id(),
                query_revision: overlay.descriptor.query_revision,
                variable_id: variable,
                chunks: overlay.paging.subscribed().to_vec(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{LeaderboardColumn, LeaderboardLocation, LeaderboardRow, LeaderboardVariable};

    fn descriptor(id: i32, revision: i32, choices: &[&str]) -> LeaderboardDescriptor {
        LeaderboardDescriptor {
            overlay_id: id,
            query_revision: revision,
            title: "Top".into(),
            description: String::new(),
            location: LeaderboardLocation::default(),
            sort_mode: 0,
            columns: vec![
                LeaderboardColumn { kind: 0, label: "Name".into(), width: 3 },
                LeaderboardColumn { kind: 1, label: "Points".into(), width: 0 },
            ],
            choices: choices.iter().map(|c| LeaderboardVariable { variable_id: c.to_string(), display_name: format!("var {c}") }).collect(),
            default_variable_id: choices.first().map_or(NULL_VARIABLE_ID.to_string(), |c| c.to_string()),
            page_size_option: 0,
        }
    }

    fn row(rank: i32) -> LeaderboardRow {
        LeaderboardRow {
            rank,
            user_id: rank,
            username: format!("user{rank}"),
            figure: String::new(),
            raw_value: (100 - rank).to_string(),
            creation_time: 0,
            last_update_time: 0,
            level: None,
            text_connection: None,
        }
    }

    fn entered() -> (Leaderboards, Vec<Subscription>) {
        let mut boards = Leaderboards::default();
        let mut out = Vec::new();
        boards.on_room_entry(9, &mut out);
        boards.bind_host(&mut out);
        (boards, out)
    }

    #[test]
    fn entering_a_room_sends_the_open_request_and_a_snapshot_subscribes_its_first_chunk() {
        let (mut boards, mut out) = entered();
        assert_eq!(out.remove(0), Subscription { overlay_id: 0, query_revision: 0, variable_id: "0".into(), chunks: vec![] });
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 1, &["11", "12"])] }, &mut out);
        assert_eq!(out, vec![Subscription { overlay_id: 5, query_revision: 1, variable_id: "11".into(), chunks: vec![0] }]);
        assert_eq!(boards.overlays()[0].body(), super::super::overlay::Body::Loading);
    }

    #[test]
    fn chunks_fill_the_page_and_paging_resubscribes() {
        let (mut boards, mut out) = entered();
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 1, &["11"])] }, &mut out);
        out.clear();
        let rows = (1..=50).map(row).collect();
        boards.on_chunk(
            VariableLeaderboardChunkUpdate {
                overlay_id: 5,
                query_revision: 1,
                selected_variable_id: "11".into(),
                chunk_index: 0,
                total_count: 120,
                rows,
            },
            &mut out,
        );
        let overlay = &boards.overlays()[0];
        assert_eq!(overlay.row(0).map(|r| r.rank), Some(1));
        assert_eq!(overlay.row(10), None);
        assert!(out.is_empty());
        for _ in 0..3 {
            assert!(boards.move_page(5, 1, &mut out));
        }
        assert_eq!(out.last().map(|s| s.chunks.clone()), Some(vec![0, 1]));
        assert!(!boards.move_page(7, 1, &mut out));
    }

    #[test]
    fn stale_or_foreign_chunks_are_ignored_and_removed_overlays_go() {
        let (mut boards, mut out) = entered();
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 2, &["11"])] }, &mut out);
        boards.on_chunk(
            VariableLeaderboardChunkUpdate {
                overlay_id: 5,
                query_revision: 1,
                selected_variable_id: "11".into(),
                chunk_index: 0,
                total_count: 3,
                rows: vec![row(1)],
            },
            &mut out,
        );
        assert_eq!(boards.overlays()[0].row(0), None);
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![] }, &mut out);
        assert!(boards.overlays().is_empty());
    }

    fn update(revision: i32, total: i32, rows: Vec<LeaderboardRow>) -> VariableLeaderboardChunkUpdate {
        VariableLeaderboardChunkUpdate {
            overlay_id: 5,
            query_revision: revision,
            selected_variable_id: "11".into(),
            chunk_index: 0,
            total_count: total,
            rows,
        }
    }

    #[test]
    fn every_pushed_chunk_replaces_the_shown_rows() {
        let (mut boards, mut out) = entered();
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 1, &["11"])] }, &mut out);
        out.clear();
        boards.on_chunk(update(1, 2, vec![row(1), row(2)]), &mut out);
        boards.overlays_mut()[0].dirty = false;
        let mut leader = row(1);
        leader.raw_value = "500".into();
        boards.on_chunk(update(1, 3, vec![leader, row(2), row(3)]), &mut out);
        let overlay = &boards.overlays()[0];
        assert!(overlay.dirty);
        assert_eq!(overlay.row(0).map(|r| r.raw_value.as_str()), Some("500"));
        assert_eq!(overlay.row(2).map(|r| r.rank), Some(3));
        boards.on_chunk(update(1, 0, Vec::new()), &mut out);
        assert_eq!(boards.overlays()[0].body(), super::super::overlay::Body::NoEntries);
        assert!(out.is_empty());
    }

    #[test]
    fn a_new_revision_restarts_the_query_and_the_same_one_keeps_the_rows() {
        let (mut boards, mut out) = entered();
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 1, &["11"])] }, &mut out);
        boards.on_chunk(update(1, 1, vec![row(1)]), &mut out);
        out.clear();
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 1, &["11"])] }, &mut out);
        assert!(out.is_empty());
        assert_eq!(boards.overlays()[0].row(0).map(|r| r.rank), Some(1));
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 2, &["11"])] }, &mut out);
        assert_eq!(out, vec![Subscription { overlay_id: 5, query_revision: 2, variable_id: "11".into(), chunks: vec![0] }]);
        assert_eq!(boards.overlays()[0].body(), super::super::overlay::Body::Loading);
    }

    #[test]
    fn a_descriptor_received_while_editing_keeps_the_drafts_page_size() {
        let (mut boards, mut out) = entered();
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 1, &["11"])] }, &mut out);
        boards.edit_entries(5, Some(20), &mut out);
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 2, &["11"])] }, &mut out);
        assert_eq!(boards.overlays()[0].paging.entries_per_page(), 20);
        boards.edit_entries(5, None, &mut out);
        assert_eq!(boards.overlays()[0].paging.entries_per_page(), 10);
    }

    #[test]
    fn selecting_another_variable_restarts_the_query() {
        let (mut boards, mut out) = entered();
        boards.on_snapshot(VariableLeaderboardSnapshot { descriptors: vec![descriptor(5, 1, &["11", "12"])] }, &mut out);
        out.clear();
        assert!(boards.select(5, "12", &mut out));
        assert_eq!(out, vec![Subscription { overlay_id: 5, query_revision: 1, variable_id: "12".into(), chunks: vec![0] }]);
        assert!(!boards.select(5, "99", &mut out));
    }

    #[test]
    fn descriptors_must_start_with_the_username_column_and_name_their_default() {
        assert!(is_valid(&descriptor(1, 1, &["11"])));
        assert!(is_valid(&descriptor(1, 1, &[])));
        let mut bad = descriptor(1, 1, &["11"]);
        bad.columns[0].kind = 1;
        assert!(!is_valid(&bad));
        let mut bad = descriptor(1, 1, &["11"]);
        bad.default_variable_id = "13".into();
        assert!(!is_valid(&bad));
        assert_eq!(resolve_selection(&descriptor(1, 1, &["11", "12"]), Some("12")), Some("12".into()));
        assert_eq!(resolve_selection(&descriptor(1, 1, &["11"]), Some("12")), Some("11".into()));
    }
}
