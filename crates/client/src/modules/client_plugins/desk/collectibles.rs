use plugins::api::CollectiblesHost;
use plugins::events::EventKind;
use proto::messages::GetCollectibleWalletAddresses;

use super::Desk;
use crate::modules::client_plugins::records::collectibles::Collectibles;
use crate::modules::client_plugins::translate::answers::MINE;

impl CollectiblesHost for Desk<'_, '_> {
    fn ask(&mut self) {
        let is_watched = self.kept.records.borrow_mut().collectibles.as_mut().map(Collectibles::want).is_some();
        if is_watched {
            self.ctx.post(&GetCollectibleWalletAddresses);
            self.await_answer(EventKind::Collections, MINE);
        }
    }
}
