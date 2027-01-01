use plugin_host::Category;
use ui::window::CLOSE_BUTTON;

const EVERY: &str = "all";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    Settings,
    #[default]
    About,
    Permissions,
    News,
}

impl Tab {
    pub const ALL: [Self; 4] = [Self::Settings, Self::About, Self::Permissions, Self::News];

    fn name(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::About => "about",
            Self::Permissions => "permissions",
            Self::News => "news",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    Back,
    Installed,
    Discover,
    Settings,
    Catalogue,
    OpenFolder,
    AddFile,
    LookAgain,
    LookDaily,
    Develop,
    Workbench,
    ChooseAssistant,
    Search,
    Sort,
    ClearFilters,
    UpdateAll,
    Enlarge,
    Category(Option<Category>),
    Feature(usize),
    Picture(usize),
    Tab(Tab),
    More(String),
    Visit(String),
    Discard(String),
    Card(String),
    Switch(String),
    Bar(String),
    Install(String),
    Accept(String),
    StartAgain(String),
    Remove(String),
    StopAssistant(String),
    ForgetTalks(String),
    ChooseModel(String),
    Run { id: String, action: usize },
    Key { id: String, slot: String },
    FirstKey { id: String, slot: String },
}

impl Click {
    pub fn name(&self) -> String {
        match self {
            Self::Close => CLOSE_BUTTON.into(),
            Self::Back => "back".into(),
            Self::Installed => "page_installed".into(),
            Self::Discover => "page_discover".into(),
            Self::Settings => "page_settings".into(),
            Self::Catalogue => "page_catalogue".into(),
            Self::OpenFolder => "open_folder".into(),
            Self::AddFile => "add_file".into(),
            Self::LookAgain => "look_again".into(),
            Self::LookDaily => "look_daily".into(),
            Self::Develop => "developer_mode".into(),
            Self::Workbench => "workbench".into(),
            Self::ChooseAssistant => "choose_assistant".into(),
            Self::Search => "search".into(),
            Self::Sort => "sort".into(),
            Self::ClearFilters => "clear_filters".into(),
            Self::UpdateAll => "update_all".into(),
            Self::Enlarge => "picture_enlarge".into(),
            Self::Category(category) => format!("category:{}", category.map_or(EVERY, Category::name)),
            Self::Feature(at) => format!("feature:{at}"),
            Self::Picture(at) => format!("picture:{at}"),
            Self::Tab(tab) => format!("tab:{}", tab.name()),
            Self::More(id) => format!("more:{id}"),
            Self::Visit(id) => format!("visit:{id}"),
            Self::Discard(file) => format!("discard:{file}"),
            Self::Card(id) => format!("card:{id}"),
            Self::Switch(id) => format!("switch:{id}"),
            Self::Bar(id) => format!("bar:{id}"),
            Self::Install(id) => format!("install:{id}"),
            Self::Accept(id) => format!("accept:{id}"),
            Self::StartAgain(id) => format!("again:{id}"),
            Self::Remove(id) => format!("remove:{id}"),
            Self::StopAssistant(id) => format!("quiet:{id}"),
            Self::ForgetTalks(id) => format!("fresh:{id}"),
            Self::ChooseModel(id) => format!("model:{id}"),
            Self::Run { id, action } => format!("run:{id}:{action}"),
            Self::Key { id, slot } => format!("key:{id}:{slot}"),
            Self::FirstKey { id, slot } => format!("first:{id}:{slot}"),
        }
    }

    fn read(name: &str) -> Option<Self> {
        let plain = [
            Self::Close,
            Self::Back,
            Self::Installed,
            Self::Discover,
            Self::Settings,
            Self::Catalogue,
            Self::OpenFolder,
            Self::AddFile,
            Self::LookAgain,
            Self::LookDaily,
            Self::Develop,
            Self::Workbench,
            Self::ChooseAssistant,
            Self::Search,
            Self::Sort,
            Self::ClearFilters,
            Self::UpdateAll,
            Self::Enlarge,
        ];
        if let Some(click) = plain.into_iter().find(|click| click.name() == name) {
            return Some(click);
        }
        let (kind, rest) = name.split_once(':')?;
        match kind {
            "discard" => return Some(Self::Discard(rest.to_owned())),
            "category" if rest == EVERY => return Some(Self::Category(None)),
            "category" => return Category::ALL.into_iter().find(|category| category.name() == rest).map(|found| Self::Category(Some(found))),
            "tab" => return Tab::ALL.into_iter().find(|tab| tab.name() == rest).map(Self::Tab),
            _ => {}
        }
        let (id, more) = rest.split_once(':').unwrap_or((rest, ""));
        let (id, slot) = (id.to_owned(), more.to_owned());
        Some(match kind {
            "feature" => Self::Feature(id.parse().ok()?),
            "picture" => Self::Picture(id.parse().ok()?),
            "more" => Self::More(id),
            "visit" => Self::Visit(id),
            "card" => Self::Card(id),
            "switch" => Self::Switch(id),
            "bar" => Self::Bar(id),
            "install" => Self::Install(id),
            "accept" => Self::Accept(id),
            "again" => Self::StartAgain(id),
            "remove" => Self::Remove(id),
            "quiet" => Self::StopAssistant(id),
            "fresh" => Self::ForgetTalks(id),
            "model" => Self::ChooseModel(id),
            "run" => Self::Run { id, action: more.parse().ok()? },
            "key" => Self::Key { id, slot },
            "first" => Self::FirstKey { id, slot },
            _ => return None,
        })
    }

    pub fn of(path: &[String]) -> Option<Self> {
        path.iter().rev().find_map(|name| Self::read(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_click_is_read_from_its_name() {
        let id = || "night-light".to_owned();
        for click in [
            Click::Close,
            Click::Search,
            Click::Back,
            Click::Enlarge,
            Click::Settings,
            Click::Category(None),
            Click::Category(Some(Category::Tools)),
            Click::Feature(2),
            Click::Picture(1),
            Click::Tab(Tab::Permissions),
            Click::More(id()),
            Click::Visit(id()),
            Click::Discard("a:b.plugin".into()),
            Click::Card(id()),
            Click::Switch(id()),
            Click::Bar(id()),
            Click::ChooseAssistant,
            Click::StopAssistant(id()),
            Click::ForgetTalks(id()),
            Click::ChooseModel(id()),
            Click::Run { id: id(), action: 3 },
            Click::Key { id: id(), slot: "still/1".into() },
        ] {
            assert_eq!(Click::of(&["plugins_window".into(), "card:other".into(), click.name()]), Some(click));
        }
        assert_eq!(Click::of(&["rows".into(), "run:night-light:x".into()]), None);
    }
}
