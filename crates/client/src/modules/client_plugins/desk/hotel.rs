use plugins::api::{HotelHost, HotelName};

use super::{Desk, Wish};
use crate::modules::client_plugins::variables::VariableChange;
use crate::modules::client_plugins::{manager, people};

fn end_of_address(hotel: HotelName) -> &'static str {
    match hotel {
        HotelName::Com => "com",
        HotelName::Nl => "nl",
        HotelName::De => "de",
        HotelName::Fr => "fr",
        HotelName::It => "it",
        HotelName::Es => "es",
        HotelName::Fi => "fi",
        HotelName::ComBr => "com.br",
        HotelName::ComTr => "com.tr",
        _ => "",
    }
}

impl HotelHost for Desk<'_, '_> {
    fn name(&mut self) -> Option<HotelName> {
        let hotel = self.ctx.state.net.hotel.as_deref()?;
        HotelName::ALL.iter().copied().find(|&name| end_of_address(name) == hotel)
    }

    fn language(&mut self) -> String {
        manager::language(self.ctx.state).tag().to_owned()
    }

    fn translate(&mut self, text: &str) -> String {
        self.phrases.say_choice(text)
    }

    fn online(&mut self) -> Option<i32> {
        self.kept.records.borrow().online
    }

    fn ping(&mut self) -> Option<u32> {
        self.ctx.state.net.latency_ms
    }

    fn fps(&mut self) -> u32 {
        self.ctx.state.stats.fps.round() as u32
    }

    fn version(&mut self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }

    fn text(&mut self, key: &str) -> Option<String> {
        people::text(self.ctx.state, key)
    }

    fn external_variable(&mut self, name: &str) -> Option<String> {
        self.ctx.state.boot.as_ref()?.gamedata.variables.get(name)
    }

    fn set_external_variable(&mut self, name: &str, value: &str) {
        self.wishes.push(Wish::Variable(VariableChange { name: name.to_owned(), value: Some(value.to_owned()) }));
    }

    fn reset_external_variable(&mut self, name: &str) {
        self.wishes.push(Wish::Variable(VariableChange { name: name.to_owned(), value: None }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::client_login::hotel::HOTELS;

    #[test]
    fn every_hotel_of_the_client_has_a_name() {
        let names: Vec<&str> = HotelName::ALL.iter().map(|&name| end_of_address(name)).collect();
        assert_eq!(names, HOTELS);
    }
}
