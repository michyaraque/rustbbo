use plugin_host::is_page;
use plugins::api::WebHost;

use super::{Desk, Wish, short};

const LONGEST_TOLD: usize = 200;

impl Desk<'_, '_> {
    fn ask_page(&mut self, address: &str, sent: Option<&str>) {
        let about = &self.package.about;
        if let Err(why) = self.kept.errands.ask(address, sent, about.hosts()) {
            let address = short(address, LONGEST_TOLD);
            self.kept.diary.trouble(&about.id, &format!("it cannot ask for {address}: {why}"), self.ctx.time());
        }
    }
}

impl WebHost for Desk<'_, '_> {
    fn ask(&mut self, address: &str) {
        self.ask_page(address, None);
    }

    fn send_json(&mut self, address: &str, json: &str) {
        self.ask_page(address, Some(json));
    }

    fn open(&mut self, address: &str) {
        if is_page(address) && self.kept.allowance.may_interrupt(self.ctx.time()) {
            self.wishes.push(Wish::Visit { address: address.to_owned() });
        }
    }
}
