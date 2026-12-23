use super::super::click::Click;
use super::super::parts::{self, Mood, Push, Words};
use super::super::shelf::Condition;
use super::super::shop::List;
use super::{Content, Sight};

impl Sight<'_> {
    pub(super) fn installed(&self) -> Content {
        let texts = self.texts;
        let mut content = Content::default();
        let is_for_developers = self.shelf.is_for_developers();
        if self.shelf.installed().is_empty() {
            let look = parts::button(&Click::Discover, texts.see_list, Push::Main);
            let detail = if is_for_developers { texts.no_plugins_detail } else { "" };
            content.elements.push(parts::empty(texts.no_plugins, detail, [vec![look], self.folder_button()].concat()));
        } else {
            content.elements.push(parts::section(texts.yours));
        }
        for installed in self.shelf.installed() {
            let (note, mood) = self.note(installed);
            let Some(summary) = &installed.summary else {
                let file = installed.path.file_name().unwrap_or_default().to_string_lossy();
                content.elements.push(parts::row(Words::titled(&file).note(&note, mood), self.discard_button(installed)));
                continue;
            };
            let id = &summary.about.id;
            if self.shelf.condition(installed) == Condition::On {
                content.on.push(Click::Switch(id.clone()).name());
            }
            let words = self.introduction(&summary.about).note(&note, mood);
            content.elements.push(parts::card(&Click::Card(id.clone()), self.icons.of(id), words, self.controls(installed, summary)));
        }
        content.elements.push(parts::section(texts.options));
        if *self.shop.list() != List::Closed {
            let daily = Click::LookDaily;
            if self.shelf.records.looks_daily {
                content.on.push(daily.name());
            }
            content.elements.push(parts::row(Words::titled(texts.daily).note(texts.daily_detail, Mood::Calm), vec![parts::switch(&daily)]));
        }
        let mut controls = vec![parts::switch(&Click::Develop)];
        if is_for_developers {
            content.on.push(Click::Develop.name());
            controls.insert(0, parts::button(&Click::Workbench, texts.open, Push::Other));
        }
        content.elements.push(parts::row(Words::titled(texts.developer).note(texts.developer_detail, Mood::Calm), controls));
        content
    }
}
