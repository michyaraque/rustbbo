#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    Back,
    Installed,
    Discover,
    Catalogue,
    OpenFolder,
    AddFile,
    LookAgain,
    LookDaily,
    Develop,
    Workbench,
    FloorEditor,
    SwitchFloorEditor,
    Search,
    Categories,
    PreviousPicture,
    NextPicture,
    Enlarge,
    Visit(String),
    Discard(String),
    Card(String),
    Switch(String),
    Install(String),
    Accept(String),
    StartAgain(String),
    Remove(String),
    Run {
        id: String,
        action: usize,
    },
    Key {
        id: String,
        slot: String,
    },
    FirstKey {
        id: String,
        slot: String,
    },
}

impl Click {
    pub fn name(&self) -> String {
        match self {
            Self::Close => "header_button_close".into(),
            Self::Back => "back".into(),
            Self::Installed => "page_installed".into(),
            Self::Discover => "page_discover".into(),
            Self::Catalogue => "page_catalogue".into(),
            Self::OpenFolder => "open_folder".into(),
            Self::AddFile => "add_file".into(),
            Self::LookAgain => "look_again".into(),
            Self::LookDaily => "look_daily".into(),
            Self::Develop => "developer_mode".into(),
            Self::Workbench => "workbench".into(),
            Self::FloorEditor => "floor_editor_open".into(),
            Self::SwitchFloorEditor => "floor_editor_switch".into(),
            Self::Search => "search".into(),
            Self::Categories => "categories".into(),
            Self::PreviousPicture => "picture_previous".into(),
            Self::NextPicture => "picture_next".into(),
            Self::Enlarge => "picture_enlarge".into(),
            Self::Visit(id) => format!("visit:{id}"),
            Self::Discard(file) => format!("discard:{file}"),
            Self::Card(id) => format!("card:{id}"),
            Self::Switch(id) => format!("switch:{id}"),
            Self::Install(id) => format!("install:{id}"),
            Self::Accept(id) => format!("accept:{id}"),
            Self::StartAgain(id) => format!("again:{id}"),
            Self::Remove(id) => format!("remove:{id}"),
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
            Self::Catalogue,
            Self::OpenFolder,
            Self::AddFile,
            Self::LookAgain,
            Self::LookDaily,
            Self::Develop,
            Self::Workbench,
            Self::FloorEditor,
            Self::SwitchFloorEditor,
            Self::Search,
            Self::Categories,
            Self::PreviousPicture,
            Self::NextPicture,
            Self::Enlarge,
        ];
        if let Some(click) = plain.into_iter().find(|click| click.name() == name) {
            return Some(click);
        }
        let (kind, rest) = name.split_once(':')?;
        if kind == "discard" {
            return Some(Self::Discard(rest.to_owned()));
        }
        let (id, more) = rest.split_once(':').unwrap_or((rest, ""));
        let (id, slot) = (id.to_owned(), more.to_owned());
        Some(match kind {
            "visit" => Self::Visit(id),
            "card" => Self::Card(id),
            "switch" => Self::Switch(id),
            "install" => Self::Install(id),
            "accept" => Self::Accept(id),
            "again" => Self::StartAgain(id),
            "remove" => Self::Remove(id),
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
            Click::FloorEditor,
            Click::SwitchFloorEditor,
            Click::Visit(id()),
            Click::Discard("a:b.plugin".into()),
            Click::Card(id()),
            Click::Switch(id()),
            Click::Run { id: id(), action: 3 },
            Click::Key { id: id(), slot: "still/1".into() },
        ] {
            assert_eq!(Click::of(&["plugins_window".into(), "card:other".into(), click.name()]), Some(click));
        }
        assert_eq!(Click::of(&["rows".into(), "run:night-light:x".into()]), None);
    }
}
