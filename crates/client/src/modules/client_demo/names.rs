use proto::messages::{
    NameCheck, NameReservation, NameResult, PaidNameChangeOffer, PaidNameChangeResult, PurchaseNameChangeResult, UserNameChanged,
    write_name_reservations,
};
use proto::wire::Reader;

use super::room::Sink;

const OWN_ID: i32 = 1;
const TAKEN: [&str; 3] = ["Alma", "Ruth", "Vera"];
const MIN_LENGTH: usize = 3;
const MAX_LENGTH: usize = 15;
const ALLOWED: &str = "_-=?!@:.";
const OFFER: PaidNameChangeOffer =
    PaidNameChangeOffer { days_left: 0, reservation_limit: 3, credits: 10, currency: 5, activity_point_type: 5, banned: false };
const COOLDOWN_DAYS: i32 = 30;

pub const HANDLED: [&str; 5] = ["CheckUserName", "ChangeUserName", "ChangeUserNameInRoom", "PurchaseNameChange", "ReleaseNameReservation"];

pub struct DemoNames {
    name: String,
    offer: PaidNameChangeOffer,
    reservations: Vec<NameReservation>,
    next_id: i32,
}

impl Default for DemoNames {
    fn default() -> Self {
        Self { name: "Demo".into(), offer: OFFER, reservations: vec![NameReservation { id: 1, name: "DemoAntes".into() }], next_id: 2 }
    }
}

fn verdict(name: &str, current: &str) -> NameResult {
    let length = name.chars().count();
    if name.is_empty() {
        NameResult::Required
    } else if length < MIN_LENGTH {
        NameResult::TooShort
    } else if length > MAX_LENGTH {
        NameResult::TooLong
    } else if !name.chars().all(|c| c.is_ascii_alphanumeric() || ALLOWED.contains(c)) {
        NameResult::NotValid
    } else if TAKEN.iter().any(|t| t.eq_ignore_ascii_case(name)) || current.eq_ignore_ascii_case(name) {
        NameResult::InUse
    } else {
        NameResult::Ok
    }
}

fn suggestions(name: &str, result: NameResult) -> Vec<String> {
    match result {
        NameResult::InUse | NameResult::NotValid => {
            let base: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).take(MAX_LENGTH - 2).collect();
            (1..=3).map(|i| format!("{base}{i}")).collect()
        }
        _ => Vec::new(),
    }
}

impl DemoNames {
    pub fn send_login(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("PaidNameChangeOffer", |w| self.offer.write(w))?;
        out.send("UserNameReservations", |w| write_name_reservations(w, &self.reservations))
    }

    fn check(&self, name: &str) -> NameCheck {
        let result = verdict(name, &self.name);
        NameCheck { result, name: name.to_string(), suggestions: suggestions(name, result) }
    }

    fn rename(&mut self, out: &mut impl Sink, name: &str) -> Result<(), String> {
        let previous = std::mem::replace(&mut self.name, name.to_string());
        let changed = UserNameChanged { web_id: OWN_ID, id: OWN_ID, new_name: name.to_string() };
        out.send("UserNameChanged", |w| changed.write(w))?;
        self.reservations.push(NameReservation { id: self.next_id, name: previous });
        self.next_id += 1;
        Ok(())
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "CheckUserName" => {
                let check = self.check(&r.string().unwrap_or_default());
                out.send("CheckUserNameResult", |w| check.write(w))
            }
            "ChangeUserName" | "ChangeUserNameInRoom" => {
                let check = self.check(&r.string().unwrap_or_default());
                out.send("ChangeUserNameResult", |w| check.write(w))?;
                if check.result == NameResult::Ok {
                    self.rename(out, &check.name)?;
                }
                Ok(())
            }
            "PurchaseNameChange" => {
                let wanted = r.string().unwrap_or_default();
                let result = match verdict(&wanted, &self.name) {
                    NameResult::Ok => PaidNameChangeResult::Success,
                    NameResult::InUse => PaidNameChangeResult::NameInUse,
                    _ => PaidNameChangeResult::InvalidName,
                };
                let reply = PurchaseNameChangeResult { result, name: wanted.clone() };
                out.send("PurchaseNameChangeResult", |w| reply.write(w))?;
                if result != PaidNameChangeResult::Success {
                    return Ok(());
                }
                self.rename(out, &wanted)?;
                self.offer.days_left = COOLDOWN_DAYS;
                self.send_login(out)
            }
            "ReleaseNameReservation" => {
                let id = r.int().unwrap_or(0);
                self.reservations.retain(|n| n.id != id);
                out.send("UserNameReservations", |w| write_name_reservations(w, &self.reservations))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_judged_like_the_hotel_rules() {
        assert_eq!(verdict("Al", "Demo"), NameResult::TooShort);
        assert_eq!(verdict("alma", "Demo"), NameResult::InUse);
        assert_eq!(verdict("Brisa Azul", "Demo"), NameResult::NotValid);
        assert_eq!(verdict("Brisa", "Demo"), NameResult::Ok);
        assert_eq!(suggestions("Alma", NameResult::InUse), vec!["Alma1", "Alma2", "Alma3"]);
    }
}
