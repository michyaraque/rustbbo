use std::rc::Rc;

use plugins::events::{ClickableWords, Event as Heard, EventKind, ShownText, TextPlace, WordsClicked};
use plugins::phrases::Phrases;
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::tooltip::Hint;
use ui::window::{Context, WindowId};

use super::Plugins;
use super::desk::things::held;
use super::running::Cause;
use crate::host::{Ctx, Frame};
use crate::windows::WindowPainter;
use crate::windows::words::{Author, Clickable, Clicked, Said};

const MOST_WORDS: usize = 64;
const LONGEST_TIP: usize = 200;
const TIP_OWNER: &str = "button";

fn gather(found: &mut Vec<Clickable>, plugin: &Rc<str>, text: &str, chosen: Vec<ClickableWords>, phrases: &Phrases) {
    for ClickableWords { start, end, look, color, tip } in chosen.into_iter().take(MOST_WORDS) {
        let is_free = found.iter().all(|other| end <= other.range.start || start >= other.range.end);
        if is_free && text.get(start..end).is_some_and(|words| !words.is_empty()) {
            let tip = phrases.say(&tip).chars().take(LONGEST_TIP).collect();
            found.push(Clickable { range: start..end, look, color: color.map(|color| color.number()), tip, plugin: Rc::clone(plugin) });
        }
    }
}

fn told(said: &Said) -> Heard {
    let Said { place, author: Author { name, id, is_mine }, text } = said.clone();
    let shown = ShownText::new(text, place, name, id, is_mine, Vec::new());
    if place == TextPlace::PrivateMessage { Heard::MessageShown(shown) } else { Heard::TextShown(shown) }
}

impl Plugins {
    pub(super) fn chooses_words(&self, index: usize) -> bool {
        [EventKind::TextShown, EventKind::MessageShown].into_iter().any(|kind| self.running[index].hears(kind))
    }

    pub(super) fn show_texts(&mut self, ctx: &mut Ctx) {
        for said in ctx.state.text.words.take_asked() {
            let (event, mut found) = (told(&said), Vec::new());
            for index in 0..self.running.len() {
                if !self.running[index].hears(event.kind()) {
                    continue;
                }
                let (heard, wishes) = self.running[index].hear(ctx, &event);
                let is_cancelled = heard.as_ref().is_some_and(Heard::is_cancelled);
                if let Some(Heard::TextShown(shown) | Heard::MessageShown(shown)) = heard {
                    let plugin = &self.running[index];
                    gather(&mut found, &plugin.about().id.as_str().into(), &said.text, shown.clickable, plugin.cover().phrases());
                }
                self.grant(ctx, index, wishes);
                if is_cancelled {
                    found.clear();
                    break;
                }
            }
            ctx.state.text.words.answer(said, found);
        }
    }

    pub(super) fn takes_click(&mut self, ctx: &mut Ctx, x: f32, y: f32) -> bool {
        let Some(clicked) = ctx.state.text.words.spots.at(&ctx.state.ui, x as i32, y as i32) else { return false };
        self.click_words(ctx, &clicked);
        true
    }

    fn click_words(&mut self, ctx: &mut Ctx, clicked: &Clicked) {
        let Some(Clickable { range, plugin, .. }) = clicked.clickable() else { return };
        let Some(index) = self.index_of(plugin).filter(|&index| self.running[index].hears(EventKind::WordsClicked)) else { return };
        let Said { place, author: Author { name, id: user_id, is_mine }, text } = (*clicked.read.said).clone();
        let (words, start) = (text.get(range.clone()).unwrap_or_default().to_owned(), range.start);
        let event = WordsClicked { words, start, text, place, name, user_id, is_mine, held: held(ctx.state.modifiers) }.into();
        let (_, wishes) = self.running[index].hear_by(ctx, &event, Cause::Player);
        self.grant(ctx, index, wishes);
    }

    pub(super) fn draw_tip(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let owner = *self.tip_owner.get_or_insert_with(WindowId::next);
        let Some(tip) = state.text.words.spots.lit().and_then(Clicked::clickable).map(|lit| &lit.tip).filter(|tip| !tip.is_empty()) else {
            return;
        };
        let mut node = Node { kind: TIP_OWNER.into(), ..Node::default() };
        node.vars.insert(TOOL_TIP_CAPTION.into(), tip.as_str().into());
        let Some(hint) = Hint::of(owner, Vec::new(), &node) else { return };
        state.ui.tips.see(hint.clone());
        if state.ui.tips.shown(owner, state.ui.time) == Some(&hint) {
            let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
            painter.tool_tip(&hint, Context::default(), &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::events::WordLook;

    use super::*;

    #[test]
    fn only_whole_letters_that_nobody_took_can_be_clicked() {
        let words = |start, end| ClickableWords { start, end, look: WordLook::Plain, color: None, tip: String::new() };
        let (mut found, phrases) = (Vec::new(), Phrases::default());
        gather(&mut found, &"first".into(), "di ñu :sit", vec![words(7, 11), words(3, 4), words(5, 90), words(2, 2)], &phrases);
        gather(&mut found, &"second".into(), "di ñu :sit", vec![words(0, 2), words(6, 8)], &phrases);
        let kept: Vec<_> = found.iter().map(|word| (&*word.plugin, word.range.clone())).collect();
        assert_eq!(kept, [("first", 7..11), ("second", 0..2)]);
    }
}
