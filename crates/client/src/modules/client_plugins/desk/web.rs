use plugin_host::is_link;
use plugins::api::{Request, WebHost};
use plugins::events::WebReply;

use super::super::kept::{Sending, outgoing};
use super::{Desk, Wish, short};

const LONGEST_TOLD: usize = 200;

impl Desk<'_, '_> {
    fn ask_page(&mut self, address: &str, sent: Option<&str>) {
        let kept = &mut *self.kept;
        if let Err(why) = kept.errands.ask(address, sent, &kept.reach.network, self.ctx.time()) {
            let address = short(address, LONGEST_TOLD);
            kept.diary.trouble(&self.package.about.id, &format!("it cannot ask for {address}: {why}"), self.ctx.time());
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
        if is_link(address) && self.kept.allowance.may_interrupt(self.ctx.time()) {
            self.wishes.push(Wish::Visit { address: address.to_owned() });
        }
    }

    fn request(&mut self, request: &Request) {
        let told = WebReply { address: request.address.clone(), tag: request.tag.clone(), ..WebReply::default() };
        let kept = &mut *self.kept;
        let sent = match kept.reach.network.request_refusal(request) {
            None => kept.errands.send(Sending { call: outgoing::call(request), told: told.clone() }, self.ctx.time()),
            Some(why) => {
                kept.errands.refuse(told.clone(), &why);
                Err(why)
            }
        };
        if let Err(why) = sent {
            let address = short(&told.address, LONGEST_TOLD);
            kept.diary.trouble(&self.package.about.id, &format!("it cannot send its request to {address}: {why}"), self.ctx.time());
        }
    }
}
