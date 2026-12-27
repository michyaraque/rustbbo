use plugin_host::is_link;
use plugins::api::{Request, WebHost};
use plugins::events::WebReply;
use plugins::{hosts, requests};

use super::super::kept::{Sending, outgoing};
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

    fn sending(&self, request: &Request, told: WebReply) -> Result<Sending, String> {
        let hosts = self.package.about.hosts();
        if let Some(why) = requests::refusal(request).or_else(|| hosts::refusal(&request.address, hosts)) {
            return Err(why);
        }
        Ok(Sending { call: outgoing::call(request), told })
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
        let sent = match self.sending(request, told.clone()) {
            Ok(sending) => self.kept.errands.send(sending),
            Err(why) => {
                self.kept.errands.refuse(told.clone(), &why);
                Err(why)
            }
        };
        if let Err(why) = sent {
            let address = short(&told.address, LONGEST_TOLD);
            self.kept.diary.trouble(&self.package.about.id, &format!("it cannot send its request to {address}: {why}"), self.ctx.time());
        }
    }
}
