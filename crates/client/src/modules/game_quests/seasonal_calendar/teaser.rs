use assets::gamedata::Variables;
use ui::window::Window;

use crate::content::localization::Params;

const DAYS: &str = "quests.seasonalcalendar.rareteaser.days";
const IMAGES: &str = "quests.seasonalcalendar.rareteaser.images";
const PAGES: &str = "quests.seasonalcalendar.rareteaser.pages";
const INFO: &str = "quests.seasonalcalendar.rareteaser.info";
const INFO_LABEL: &str = "teaser_info";
const SLOT_PREFIX: &str = "rare_cont_";
const REGION: &str = "click_region";
const PICTURE: &str = "furni_pic";
const LOCKED: [&str; 2] = ["locked_icon", "locked_bg"];
const OPEN: [&str; 3] = [PICTURE, "open_bg", REGION];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Teaser {
    days: Vec<i32>,
    pages: Vec<String>,
}

fn list(texts: &Variables, key: &str) -> Vec<String> {
    texts.get(key).unwrap_or_default().split(',').filter(|entry| !entry.is_empty()).map(str::to_owned).collect()
}

fn slot(index: usize) -> String {
    format!("{SLOT_PREFIX}{}", index + 1)
}

impl Teaser {
    pub fn new(window: &mut Window, texts: &Variables, gallery: &str) -> Self {
        for (index, image) in list(texts, IMAGES).iter().enumerate() {
            if let Some(picture) = window.node_at_mut(&[&slot(index), PICTURE]) {
                picture.vars.insert("asset_uri".into(), format!("{gallery}{image}.png").into());
            }
        }
        Self { days: list(texts, DAYS).iter().filter_map(|day| day.trim().parse().ok()).collect(), pages: list(texts, PAGES) }
    }

    fn days_until_next(&self, today: i32) -> Option<i32> {
        self.days.iter().find(|&&day| day > today).map(|day| day - today)
    }

    pub fn refresh(&self, window: &mut Window, texts: &Variables, today: i32) {
        for (index, &day) in self.days.iter().enumerate() {
            let Some(slot) = window.node_mut(&slot(index)) else { continue };
            let locked = day > today;
            for (names, visible) in [(LOCKED.as_slice(), locked), (OPEN.as_slice(), !locked)] {
                for node in slot.children.iter_mut().filter(|node| names.contains(&&*node.name)) {
                    node.visible = visible;
                }
            }
        }
        let left = self.days_until_next(today);
        window.show(INFO_LABEL, left.is_some());
        if let Some(left) = left {
            window.caption(INFO_LABEL, texts.get(INFO).unwrap_or_default().fill_param("days", &left.to_string()));
        }
    }

    pub fn page_at(&self, path: &[String]) -> Option<&str> {
        if !path.iter().any(|name| name == REGION) {
            return None;
        }
        let slot: usize = path.iter().find_map(|name| name.strip_prefix(SLOT_PREFIX)?.parse().ok())?;
        self.pages.get(slot.checked_sub(1)?).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_unlock_on_their_day_and_open_their_page() {
        let teaser = Teaser { days: vec![8, 16, 24], pages: vec!["first".into(), "second".into()] };
        assert_eq!([0, 8, 20, 24].map(|today| teaser.days_until_next(today)), [Some(8), Some(8), Some(4), None]);
        let path = |slot: &str| ["", "rare_teaser_cont", slot, REGION].map(String::from).to_vec();
        assert_eq!(teaser.page_at(&path("rare_cont_2")), Some("second"));
        assert_eq!(teaser.page_at(&path("rare_cont_3")), None);
        assert_eq!(teaser.page_at(&["rare_cont_1".to_owned()]), None);
    }
}
