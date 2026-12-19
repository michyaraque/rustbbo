use crate::messages::users::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

pub const LEADERBOARD_MAX_OVERLAYS: usize = 4;
pub const LEADERBOARD_MAX_COLUMNS: usize = 4;
pub const LEADERBOARD_MAX_CHOICES: usize = 10;
pub const LEADERBOARD_MAX_CHUNK_ROWS: usize = 50;
pub const LEADERBOARD_PAGE_SIZES: [usize; 3] = [10, 15, 20];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeaderboardLocation {
    pub tile_x: i32,
    pub tile_y: i32,
    pub offset_x: i32,
    pub altitude: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardColumn {
    pub kind: i32,
    pub label: String,
    pub width: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardVariable {
    pub variable_id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardDescriptor {
    pub overlay_id: i32,
    pub query_revision: i32,
    pub title: String,
    pub description: String,
    pub location: LeaderboardLocation,
    pub sort_mode: i32,
    pub columns: Vec<LeaderboardColumn>,
    pub choices: Vec<LeaderboardVariable>,
    pub default_variable_id: String,
    pub page_size_option: i32,
}

impl LeaderboardDescriptor {
    fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        let (overlay_id, query_revision) = (r.int()?, r.int()?);
        let (title, description) = (r.string()?, r.string()?);
        let location = LeaderboardLocation { tile_x: r.int()?, tile_y: r.int()?, offset_x: r.int()?, altitude: r.int()? };
        let sort_mode = r.int()?;
        let column_count = r.int()?;
        if !(1..=LEADERBOARD_MAX_COLUMNS as i32).contains(&column_count) {
            return Ok(None);
        }
        let mut columns = Vec::with_capacity(column_count as usize);
        for _ in 0..column_count {
            columns.push(LeaderboardColumn { kind: r.int()?, label: r.string()?, width: r.int()? });
        }
        let choice_count = r.int()?;
        if !(0..=LEADERBOARD_MAX_CHOICES as i32).contains(&choice_count) {
            return Ok(None);
        }
        let mut choices = Vec::with_capacity(choice_count as usize);
        for _ in 0..choice_count {
            choices.push(LeaderboardVariable { variable_id: r.string()?, display_name: r.string()? });
        }
        let default_variable_id = r.string()?;
        let page_size_option = r.int()?;
        Ok(Some(Self {
            overlay_id,
            query_revision,
            title,
            description,
            location,
            sort_mode,
            columns,
            choices,
            default_variable_id,
            page_size_option,
        }))
    }

    pub fn entries_per_page(&self) -> usize {
        usize::try_from(self.page_size_option).ok().and_then(|i| LEADERBOARD_PAGE_SIZES.get(i).copied()).unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableLeaderboardSnapshot {
    pub descriptors: Vec<LeaderboardDescriptor>,
}

impl VariableLeaderboardSnapshot {
    pub fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        let count = r.int()?;
        if !(0..=LEADERBOARD_MAX_OVERLAYS as i32).contains(&count) {
            return Ok(None);
        }
        let mut descriptors = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let Some(descriptor) = LeaderboardDescriptor::parse(r)? else { return Ok(None) };
            descriptors.push(descriptor);
        }
        Ok(Some(Self { descriptors }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardRow {
    pub rank: i32,
    pub user_id: i32,
    pub username: String,
    pub figure: String,
    pub raw_value: String,
    pub creation_time: i64,
    pub last_update_time: i64,
    pub level: Option<String>,
    pub text_connection: Option<String>,
}

impl LeaderboardRow {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (rank, user_id) = (r.int()?, r.int()?);
        let (username, figure, raw_value) = (r.string()?, r.string()?, r.string()?);
        let (creation_time, last_update_time) = (r.long()?, r.long()?);
        let level = if r.bool()? { Some(r.string()?) } else { None };
        let text_connection = if r.bool()? { Some(r.string()?) } else { None };
        Ok(Self { rank, user_id, username, figure, raw_value, creation_time, last_update_time, level, text_connection })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableLeaderboardChunkUpdate {
    pub overlay_id: i32,
    pub query_revision: i32,
    pub selected_variable_id: String,
    pub chunk_index: i32,
    pub total_count: i32,
    pub rows: Vec<LeaderboardRow>,
}

impl VariableLeaderboardChunkUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        let (overlay_id, query_revision) = (r.int()?, r.int()?);
        let selected_variable_id = r.string()?;
        let (chunk_index, total_count) = (r.int()?, r.int()?);
        let count = r.int()?;
        if total_count < 0 || !(0..=LEADERBOARD_MAX_CHUNK_ROWS as i32).contains(&count) {
            return Ok(None);
        }
        let mut rows = Vec::with_capacity(count as usize);
        for _ in 0..count {
            rows.push(LeaderboardRow::parse(r)?);
        }
        Ok(Some(Self { overlay_id, query_revision, selected_variable_id, chunk_index, total_count, rows }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableLeaderboardReplaceSubscription {
    pub overlay_id: i32,
    pub query_revision: i32,
    pub variable_id: String,
    pub chunks: Vec<i32>,
}

impl Outgoing for VariableLeaderboardReplaceSubscription {
    const NAME: &'static str = "VariableLeaderboardReplaceSubscription";
    fn write(&self, w: &mut Writer) {
        w.int(self.overlay_id).int(self.query_revision).str(&self.variable_id).int(self.chunks.len() as i32);
        for &chunk in &self.chunks {
            w.int(chunk);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(build: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        build(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn descriptor(w: &mut Writer, columns: i32) {
        w.int(5).int(2).str("Top players").str("Weekly").int(3).int(4).int(-6).int(12).int(0).int(columns);
        for i in 0..columns {
            w.int(i).str("Col").int(1);
        }
        w.int(2).str("11").str("Points").str("12").str("Coins").str("11").int(1);
    }

    #[test]
    fn snapshots_keep_every_descriptor_and_reject_bad_shapes() {
        let ok = body(|w| {
            w.int(1);
            descriptor(w, 2);
        });
        let snapshot = VariableLeaderboardSnapshot::parse(&mut Reader::new(&ok)).unwrap().unwrap();
        let d = &snapshot.descriptors[0];
        assert_eq!((d.overlay_id, d.query_revision, d.title.as_str(), d.entries_per_page()), (5, 2, "Top players", 15));
        assert_eq!(d.location, LeaderboardLocation { tile_x: 3, tile_y: 4, offset_x: -6, altitude: 12 });
        assert_eq!((d.columns.len(), d.choices[1].display_name.as_str(), d.default_variable_id.as_str()), (2, "Coins", "11"));
        let no_columns = body(|w| {
            w.int(1);
            descriptor(w, 0);
        });
        assert_eq!(VariableLeaderboardSnapshot::parse(&mut Reader::new(&no_columns)).unwrap(), None);
        assert_eq!(
            VariableLeaderboardSnapshot::parse(&mut Reader::new(&body(|w| {
                w.int(5);
            })))
            .unwrap(),
            None
        );
    }

    #[test]
    fn chunks_carry_rows_with_optional_level_and_text() {
        let data = body(|w| {
            w.int(5).int(2).str("11").int(0).int(31).int(2);
            w.int(1).int(7).str("Alma").str("hd-180-1").str("1250").long(1000).long(2000).bool(true).str("3").bool(false);
            w.int(2).int(8).str("Nico").str("").str("-40").long(0).long(0).bool(false).bool(true).str("gold");
        });
        let chunk = VariableLeaderboardChunkUpdate::parse(&mut Reader::new(&data)).unwrap().unwrap();
        assert_eq!((chunk.total_count, chunk.rows.len()), (31, 2));
        assert_eq!((chunk.rows[0].level.as_deref(), chunk.rows[0].text_connection.as_deref()), (Some("3"), None));
        assert_eq!((chunk.rows[1].raw_value.as_str(), chunk.rows[1].text_connection.as_deref()), ("-40", Some("gold")));
        let negative = body(|w| {
            w.int(5).int(2).str("11").int(0).int(-1).int(0);
        });
        assert_eq!(VariableLeaderboardChunkUpdate::parse(&mut Reader::new(&negative)).unwrap(), None);
    }

    #[test]
    fn the_subscription_lists_its_chunks() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        VariableLeaderboardReplaceSubscription { overlay_id: 5, query_revision: 2, variable_id: "11".into(), chunks: vec![0, 1] }
            .write(&mut w);
        w.finish();
        let mut r = Reader::new(&out[6..]);
        assert_eq!((r.int().unwrap(), r.int().unwrap(), r.string().unwrap(), r.int().unwrap()), (5, 2, "11".to_string(), 2));
        assert_eq!((r.int().unwrap(), r.int().unwrap()), (0, 1));
    }
}
