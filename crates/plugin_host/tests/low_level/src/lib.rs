use plugins::prelude::*;

#[plugin]
struct Pocket {
    dearest: i32,
    #[skip]
    pages: Vec<ShopPage>,
    #[skip]
    rooms: usize,
    #[skip]
    sold: usize,
    #[skip]
    seen: i32,
    #[skip]
    ticks: u32,
    #[skip]
    timer: Timer,
    #[skip]
    page: Option<WebPage>,
}

#[events]
impl Events for Pocket {
    #[packets(Incoming::Chat, Incoming::Shout)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        if let Some((index, text)) = packet.read::<(i32, String)>() {
            self.seen += 1;
            packet.change((index, text.to_uppercase()));
        }
    }

    #[packets(Outgoing::Dance)]
    fn packet_out(&mut self, packet: &mut PacketOut) {
        packet.cancel();
    }

    fn payment(&mut self, payment: &Payment) {
        self.dearest = self.dearest.min(payment.difference());
    }

    fn shop_pages(&mut self, found: &ShopPages) {
        self.pages.clone_from(&found.pages);
    }

    fn shop_offers(&mut self, found: &ShopOffers) {
        if let Some(offer) = found.offers.first() {
            offer.ask_to_buy();
        }
    }

    fn market_found(&mut self, found: &MarketFound) {
        self.sold = found.offers.len();
    }

    fn found_rooms(&mut self, found: &FoundRooms) {
        self.rooms = found.rooms().count();
    }

    fn web_page(&mut self, page: &WebPage) {
        self.page = Some(page.clone());
    }

    fn navigator_results(&mut self, found: &mut NavigatorResults) {
        found.keep(|room| room.door == Door::Open);
    }
}

#[actions]
impl Pocket {
    #[command("look")]
    fn look_around(&mut self) {
        Shop.ask_pages();
        Navigator.ask_list(RoomList::Everyone);
        Market.ask(&MarketSearch::named(""));
        Outgoing::LookTo.send((4, 7));
    }

    #[command("tick")]
    fn tick(&mut self) {
        self.timer.every(Duration::from_millis(200), |plugin: &mut Self| {
            plugin.ticks += 1;
            if plugin.ticks == 3 {
                plugin.timer.stop();
            }
        });
    }

    #[command("page")]
    fn ask_page(&mut self) {
        Web.ask("https://example.com/");
    }

    #[command("flood")]
    fn flood(&mut self) {
        for x in 0..500 {
            Outgoing::LookTo.send((x, 1));
        }
    }

    #[command("save")]
    fn save_pages(&mut self) {
        Storage.save("ticks.json", &self.ticks);
    }

    #[command("buy")]
    fn buy(&mut self) {
        if let Some(page) = self.pages.iter().find(|page| page.offers > 0) {
            page.ask_offers();
        }
    }

    #[window("Pocket", width = 320)]
    #[command("pocket")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.text(format!("{} credits, {} diamonds", Purse.credits(), Currency::Diamonds.amount()));
        ui.text(format!("{} furni, {} badges", Inventory.furni().len(), Inventory.badges().len()));
        if let Some(furni) = Inventory.furni().first() {
            ui.text(format!("{} ({}) x{}", furni.class.name, furni.class.code, Inventory.count(&furni.class.code)));
        }
        ui.text(format!("{} pages, {} rooms, {} sold, {} lines, {} ticks", self.pages.len(), self.rooms, self.sold, self.seen, self.ticks));
        ui.text(format!("{:?} {} {}", Hotel.name(), Hotel.language(), Hotel.version()));
        ui.text(format!("{:?}", Clock.now()));
        ui.text(format!("{:?}", self.page.as_ref().map(|page| page.text().map(|text| text.len()))));
        if ui.button("Read the clipboard").clicked() {
            self.seen = Clipboard.read().map_or(-1, |text| text.len() as i32);
        }
    }
}
