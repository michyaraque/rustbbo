use proto::messages::HighScore;
use ui::layout::Node;
use ui::window::Window;

use super::table;

const TITLE: &str = "title";
const SCORE_HEADER: &str = "score_header";
const ENTRIES: &str = "entries";
const TEMPLATE: &str = "entry_template";
const USERNAMES: &str = "usernames";
const SCORE: &str = "score";
const CAPTION: &str = "high.score.display.caption";
const TIME_HEADER: &str = "high.score.display.time.header";
const SCORE_HEADER_TEXT: &str = "high.score.display.score.header";
const INVALID: i32 = -1;
const NAME_SEPARATOR: &str = ", ";

fn holder<'a>(node: &'a mut Node, child: &str) -> Option<&'a mut Node> {
    if node.children.iter().any(|c| &*c.name == child) {
        return Some(node);
    }
    node.children.iter_mut().find_map(|c| holder(c, child))
}

fn caption(node: &mut Node, name: &str, text: String) {
    if let Some(n) = node.find_mut(name) {
        n.caption = text;
    }
}

pub fn fill(window: &mut Window, table: &HighScore, text: impl Fn(&str) -> String) {
    let time = table::is_time(table.score_type);
    let root = &mut window.root;
    if table.clear_type != INVALID && table.score_type != INVALID {
        let title = crate::content::localization::fill(&text(CAPTION), "cleartype", &text(&table::clear_type_key(table.clear_type)));
        let title = crate::content::localization::fill(&title, "scoretype", &text(&table::score_type_key(table.score_type)));
        if let Some(label) = root.find_mut(TITLE).and_then(|t| t.children.first_mut()) {
            label.caption = title;
        }
    }
    caption(root, SCORE_HEADER, text(if time { TIME_HEADER } else { SCORE_HEADER_TEXT }));
    let Some(list) = root.find_mut(ENTRIES).and_then(|entries| holder(entries, TEMPLATE)) else { return };
    let Some(at) = list.children.iter().position(|c| &*c.name == TEMPLATE) else { return };
    let template = list.children.remove(at);
    for entry in &table.entries {
        let mut row = template.clone();
        caption(&mut row, USERNAMES, entry.users.join(NAME_SEPARATOR));
        caption(&mut row, SCORE, table::score_text(entry.score, time));
        list.children.push(row);
    }
    window.arrange();
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::HighScoreEntry;

    fn named(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    fn window() -> Window {
        let row = named(TEMPLATE, vec![named(USERNAMES, vec![]), named(SCORE, vec![])]);
        let content = named("_CONTENT", vec![row]);
        let root = named("", vec![named(TITLE, vec![named("", vec![])]), named(SCORE_HEADER, vec![]), named(ENTRIES, vec![content])]);
        Window::new(root)
    }

    fn texts(key: &str) -> String {
        match key {
            CAPTION => "%scoretype% - %cleartype%".into(),
            "high.score.display.scoretype.fastesttime" => "Fastest".into(),
            "high.score.display.cleartype.weekly" => "Weekly".into(),
            TIME_HEADER => "Time".into(),
            other => other.into(),
        }
    }

    #[test]
    fn one_row_per_entry_with_names_joined_and_times_formatted() {
        let mut w = window();
        let entries = vec![
            HighScoreEntry { score: 95, users: vec!["Alma".into(), "Nico".into()] },
            HighScoreEntry { score: 3725, users: vec!["Vera".into()] },
        ];
        fill(&mut w, &HighScore { score_type: 3, clear_type: 2, entries }, texts);
        let root = &w.root;
        assert_eq!(root.find(TITLE).unwrap().children[0].caption, "Fastest - Weekly");
        assert_eq!(root.find(SCORE_HEADER).unwrap().caption, "Time");
        let rows = &root.find(ENTRIES).unwrap().children[0].children;
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].find(USERNAMES).unwrap().caption.as_str(), rows[0].find(SCORE).unwrap().caption.as_str()),
            ("Alma, Nico", "01:35")
        );
        assert_eq!(rows[1].find(SCORE).unwrap().caption, "1:02:05");
    }
}
