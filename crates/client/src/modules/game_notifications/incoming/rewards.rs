use proto::messages::{ProductClaimResult, TreasureHuntProgress};

use super::Incoming;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

const EMERALD_CONVERTED: i16 = 0;
const EMERALD_ELSEWHERE: i16 = 5;
pub(super) const EMERALD_ELSEWHERE_TEXT: &str = "To convert this Emerald furni, it needs to be in your Collector Wallet";

impl Incoming<'_> {
    pub(super) fn hunt_name(&self, hunt: &str) -> String {
        self.gamedata.texts.get(&format!("treasure_hunt.{hunt}.name")).unwrap_or_else(|| hunt.to_owned())
    }

    pub(super) fn hunt(&self, key: &str, params: &[(&str, &str)]) -> Notification {
        Notification::new(self.with(key, params), NotificationStyle::TreasureHunt)
    }

    pub(super) fn hunt_progress(&self, progress: &TreasureHuntProgress) -> Notification {
        let name = self.hunt_name(&progress.hunt);
        if progress.completed {
            return self.hunt("treasure_hunt.won.desc", &[("hunt_name", &name)]);
        }
        let (done, total) = (progress.done.to_string(), progress.total.to_string());
        self.hunt("treasure_hunt.progress.desc", &[("current", &done), ("total", &total), ("hunt_name", &name)])
    }

    pub(super) fn emerald(&self, result: i16) -> Option<Notification> {
        let text = match result {
            EMERALD_CONVERTED => return None,
            EMERALD_ELSEWHERE => {
                let text = self.gamedata.texts.get("notification.nft.emerald_convert.not_in_collector");
                text.unwrap_or_else(|| EMERALD_ELSEWHERE_TEXT.to_owned())
            }
            _ => self.text("notification.nft.emerald_convert_failed"),
        };
        Some(Notification::new(text, NotificationStyle::Info))
    }

    pub(super) fn chat_style(&self, added: bool, id: i32) -> Notification {
        let text = self.text(if added { "notification.chatstyles.added" } else { "notification.chatstyles.removed" });
        let icon = (self.chat_preview)(id).map(NotificationIcon::Asset).unwrap_or_default();
        Notification::new(text, NotificationStyle::Info).icon(icon)
    }

    pub(super) fn claim(&self, result: &ProductClaimResult) -> Notification {
        let claim = self.gamedata.texts.get(&format!("claim_product.name.{}", result.claim)).unwrap_or_else(|| result.claim.clone());
        let text = self.with(&format!("claim_product.result.{}", result.outcome.to_wire()), &[("claim_name", &claim)]);
        Notification::new(text, NotificationStyle::Info)
    }
}
