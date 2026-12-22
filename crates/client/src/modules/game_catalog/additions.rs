use assets::gamedata::Variables;

use super::mode::CatalogType;
use crate::host::Ctx;

pub const PAGE: &str = "new_additions";
const NOTIFIED: &str = "toolbar.new_additions.notification.enabled";
const PAGE_DISABLED: &str = "catalog.new.additions.page.open.disabled";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NewAdditions {
    unseen: bool,
    opening: bool,
}

fn opens(variables: &Variables) -> bool {
    variables.boolean(NOTIFIED) && !variables.boolean(PAGE_DISABLED)
}

impl NewAdditions {
    pub fn report(&mut self, available: bool) {
        self.unseen = available;
    }

    pub fn offer_page(&mut self, variables: &Variables, mode: CatalogType) -> bool {
        self.opening = self.unseen && mode == CatalogType::Normal && opens(variables);
        self.opening
    }

    pub fn take_page(&mut self) -> bool {
        std::mem::take(&mut self.opening)
    }

    pub fn catalog_shown(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.unseen) {
            ctx.send("MarkCatalogNewAdditionsPageOpened", |_| {});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_opens_once_when_there_is_something_new() {
        let enabled = Variables::parse("toolbar.new_additions.notification.enabled=true");
        let mut additions = NewAdditions::default();
        assert!(!additions.offer_page(&enabled, CatalogType::Normal));
        additions.report(true);
        assert!(!additions.offer_page(&Variables::default(), CatalogType::Normal));
        assert!(!additions.offer_page(&enabled, CatalogType::Builder));
        assert!(additions.offer_page(&enabled, CatalogType::Normal));
        assert_eq!((additions.take_page(), additions.take_page()), (true, false));
        let disabled = "toolbar.new_additions.notification.enabled=true\ncatalog.new.additions.page.open.disabled=true";
        assert!(!additions.offer_page(&Variables::parse(disabled), CatalogType::Normal));
    }
}
