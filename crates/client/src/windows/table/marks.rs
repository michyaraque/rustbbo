use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

const COLOR: u32 = 0xFF_DD78;
const TOP: i32 = 2;
const HEIGHT: i32 = 16;
const SIDE: i32 = 1;

fn lowered(text: &str) -> Vec<char> {
    text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

pub(super) fn spans(text: &str, words: &[String]) -> Vec<(usize, usize)> {
    let text = lowered(text);
    let mut found: Vec<(usize, usize)> = Vec::new();
    for word in words.iter().map(|word| lowered(word)).filter(|word| !word.is_empty()) {
        let places = text.windows(word.len()).enumerate().filter(|(_, part)| *part == word);
        found.extend(places.map(|(start, _)| (start, start + word.len())));
    }
    found.sort_unstable();
    let mut joined: Vec<(usize, usize)> = Vec::with_capacity(found.len());
    for (start, end) in found {
        match joined.last_mut().filter(|last| start <= last.1) {
            Some(last) => last.1 = last.1.max(end),
            None => joined.push((start, end)),
        }
    }
    joined
}

pub(super) fn nodes(text: &str, words: &[String], left: i32, mut measure: impl FnMut(&str) -> i32) -> Vec<Node> {
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
    let mark = |(start, end): (usize, usize)| {
        let (from, to) = (measure(&text[..ends[start]]), measure(&text[..ends[end]]));
        let rect = Rect::new(left + from - SIDE, TOP, to - from + 2 * SIDE, HEIGHT);
        Node { kind: "container".into(), params: PARENT_CONTEXT, rect, background: true, color: Some(COLOR), ..Node::default() }
    };
    spans(text, words).into_iter().map(mark).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn every_place_of_a_word_is_marked_once() {
        assert_eq!(spans("Player_Score.score", &words(&["score"])), [(7, 12), (13, 18)]);
        assert_eq!(spans("creation", &words(&["crea", "eat"])), [(0, 5)]);
        assert!(spans("pos_y", &words(&["score", ""])).is_empty());
    }

    #[test]
    fn a_mark_goes_behind_its_word() {
        let marks = nodes("a\u{f1}o_time", &words(&["time"]), 6, |text| text.chars().count() as i32 * 5);
        assert_eq!(marks.iter().map(|mark| mark.rect).collect::<Vec<_>>(), [Rect::new(25, 2, 22, 16)]);
    }
}
