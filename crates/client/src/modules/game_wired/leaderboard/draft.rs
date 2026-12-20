use proto::messages::{LeaderboardDescriptor, LeaderboardVariable};

use super::board::NULL_VARIABLE_ID;
use crate::modules::game_wired::leaderboard_edit::LeaderboardDraft;

pub fn descriptor(draft: &LeaderboardDraft) -> LeaderboardDescriptor {
    let choices: Vec<LeaderboardVariable> =
        draft.choices.iter().map(|(id, name)| LeaderboardVariable { variable_id: id.clone(), display_name: name.clone() }).collect();
    let default_variable_id = choices.first().map_or_else(|| NULL_VARIABLE_ID.to_string(), |c| c.variable_id.clone());
    LeaderboardDescriptor {
        overlay_id: 0,
        query_revision: 0,
        title: draft.title.clone(),
        description: draft.description.clone(),
        location: draft.location,
        sort_mode: draft.sort_mode,
        columns: draft.columns.clone(),
        choices,
        default_variable_id,
        page_size_option: draft.page_size_option,
    }
}

pub fn edited(published: &LeaderboardDescriptor, draft: &LeaderboardDraft) -> LeaderboardDescriptor {
    let choices = published
        .choices
        .iter()
        .map(|c| {
            let name = draft.choices.iter().find(|(id, _)| *id == c.variable_id).map_or_else(|| c.display_name.clone(), |(_, n)| n.clone());
            LeaderboardVariable { variable_id: c.variable_id.clone(), display_name: name }
        })
        .collect();
    LeaderboardDescriptor {
        title: draft.title.clone(),
        description: draft.description.clone(),
        location: draft.location,
        sort_mode: draft.sort_mode,
        columns: draft.columns.clone(),
        page_size_option: draft.page_size_option,
        choices,
        ..published.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{LeaderboardColumn, LeaderboardLocation};

    fn draft() -> LeaderboardDraft {
        LeaderboardDraft {
            title: "Draft".into(),
            description: "Edited".into(),
            columns: vec![LeaderboardColumn { kind: 0, label: "Name".into(), width: 3 }],
            sort_mode: 1,
            page_size_option: 2,
            location: LeaderboardLocation { tile_x: 2, tile_y: 3, offset_x: 4, altitude: 5 },
            choices: vec![("11".into(), "Gold".into())],
        }
    }

    #[test]
    fn an_unpublished_draft_previews_its_first_variable() {
        let d = descriptor(&draft());
        assert_eq!((d.overlay_id, d.default_variable_id.as_str(), d.choices[0].display_name.as_str()), (0, "11", "Gold"));
        assert_eq!(d.entries_per_page(), 20);
        let empty = descriptor(&LeaderboardDraft { choices: vec![], ..draft() });
        assert_eq!(empty.default_variable_id, NULL_VARIABLE_ID);
    }

    #[test]
    fn a_published_board_shows_the_draft_over_its_own_data() {
        let mut published = descriptor(&draft());
        published.overlay_id = 9;
        published.title = "Live".into();
        published.choices.push(LeaderboardVariable { variable_id: "12".into(), display_name: "Silver".into() });
        let edited = edited(&published, &draft());
        assert_eq!((edited.overlay_id, edited.title.as_str()), (9, "Draft"));
        assert_eq!(edited.choices.iter().map(|c| c.display_name.as_str()).collect::<Vec<_>>(), vec!["Gold", "Silver"]);
    }
}
