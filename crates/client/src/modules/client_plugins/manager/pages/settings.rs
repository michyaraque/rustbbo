use super::super::click::Click;
use super::super::parts::{self, Mood, Push, Words};
use super::super::shop::List;
use super::super::window::GUIDE_ICON;
use super::{Content, Sight};

impl Sight<'_> {
    pub(super) fn settings(&self) -> Content {
        let texts = self.texts;
        let mut content = Content::default();
        let about = Words::titled(texts.about_title).detail(texts.about_detail).detail(texts.discover_note);
        content.elements.push(parts::tip(GUIDE_ICON, about));
        content.elements.push(parts::section(texts.options));
        if *self.shop.list() != List::Closed {
            let daily = Click::LookDaily;
            if self.shelf.records.looks_daily {
                content.on.push(daily.name());
            }
            let controls = vec![parts::button(&Click::LookAgain, texts.refresh, Push::Other), parts::switch(&daily)];
            content.elements.push(parts::row(Words::titled(texts.daily).note(texts.daily_detail, Mood::Calm), controls));
        }
        if !platform::RUNS_IN_A_PAGE {
            let helper = self.assistant;
            let words = Words::titled(helper.texts.title).note(&helper.general(), Mood::Calm);
            content.elements.push(parts::row(words, vec![parts::button(&Click::ChooseAssistant, helper.texts.choose, Push::Other)]));
        }
        let is_for_developers = self.shelf.is_for_developers();
        let mut controls = vec![parts::switch(&Click::Develop)];
        if is_for_developers {
            content.on.push(Click::Develop.name());
            controls.insert(0, parts::button(&Click::Workbench, texts.open, Push::Other));
        }
        content.elements.push(parts::row(Words::titled(texts.developer).note(texts.developer_detail, Mood::Calm), controls));
        let folder = self.folder_button();
        if !folder.is_empty() {
            content.elements.push(parts::row(Words::default().detail(texts.folder_detail), folder));
        }
        content
    }
}
