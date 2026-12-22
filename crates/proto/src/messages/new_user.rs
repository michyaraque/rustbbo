use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const NAME_CHANGE: i16 = 0;
const ROOM_SELECT: i16 = 1;
const INTS_PER_SELECTION: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoginActions {
    pub change_name: bool,
    pub select_room: bool,
}

impl LoginActions {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut actions = Self::default();
        for _ in 0..r.int()? {
            match r.short()? {
                NAME_CHANGE => actions.change_name = true,
                ROOM_SELECT => actions.select_room = true,
                _ => {}
            }
        }
        Ok(actions)
    }

    pub fn write(self, w: &mut Writer) {
        let codes = [(self.change_name, NAME_CHANGE), (self.select_room, ROOM_SELECT)];
        w.int(codes.iter().filter(|(wanted, _)| *wanted).count() as i32);
        for (_, code) in codes.into_iter().filter(|(wanted, _)| *wanted) {
            w.short(code);
        }
    }

    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewUserProduct {
    pub code: String,
    pub text_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewUserGift {
    pub thumbnail: Option<String>,
    pub products: Vec<NewUserProduct>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewUserGiftStep {
    pub day: i32,
    pub step: i32,
    pub gifts: Vec<NewUserGift>,
}

fn optional(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

fn list<T>(r: &mut Reader, mut item: impl FnMut(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..r.int()?).map(|_| item(r)).collect()
}

impl NewUserGift {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let thumbnail = optional(r.string()?);
        let products = list(r, |r| Ok(NewUserProduct { code: r.string()?, text_key: optional(r.string()?) }))?;
        Ok(Self { thumbnail, products })
    }
}

pub fn parse_new_user_gifts(r: &mut Reader) -> WireResult<Vec<NewUserGiftStep>> {
    list(r, |r| Ok(NewUserGiftStep { day: r.int()?, step: r.int()?, gifts: list(r, NewUserGift::parse)? }))
}

pub fn write_new_user_gifts(w: &mut Writer, steps: &[NewUserGiftStep]) {
    w.int(steps.len() as i32);
    for step in steps {
        w.int(step.day).int(step.step).int(step.gifts.len() as i32);
        for gift in &step.gifts {
            w.str(gift.thumbnail.as_deref().unwrap_or_default()).int(gift.products.len() as i32);
            for product in &gift.products {
                w.str(&product.code).str(product.text_key.as_deref().unwrap_or_default());
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewUserGiftChoice {
    pub day: i32,
    pub step: i32,
    pub gift: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetNewUserGifts(pub Vec<NewUserGiftChoice>);

impl Outgoing for GetNewUserGifts {
    const NAME: &'static str = "NewUserExperienceGetGifts";
    fn write(&self, w: &mut Writer) {
        w.int((self.0.len() * INTS_PER_SELECTION) as i32);
        for choice in &self.0 {
            w.int(choice.day).int(choice.step).int(choice.gift);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectInitialRoom(pub String);

impl Outgoing for SelectInitialRoom {
    const NAME: &'static str = "SelectInitialRoom";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InitialRoomSelected {
    pub status: i16,
    pub room_id: i32,
}

impl InitialRoomSelected {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { status: r.short()?, room_id: r.int()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn login_actions_ignore_unknown_codes() {
        let read = |codes: &[i16]| {
            let sent = body(|w| {
                w.int(codes.len() as i32);
                for &code in codes {
                    w.short(code);
                }
            });
            LoginActions::parse(&mut Reader::new(&sent)).unwrap()
        };
        assert!(read(&[]).is_empty() && read(&[7]).is_empty());
        assert_eq!(read(&[1, 0]), LoginActions { change_name: true, select_room: true });
        let actions = LoginActions { change_name: false, select_room: true };
        assert_eq!(LoginActions::parse(&mut Reader::new(&body(|w| actions.write(w)))).unwrap(), actions);
    }

    #[test]
    fn gift_steps_keep_their_options_and_empty_strings_mean_nothing() {
        let steps = vec![NewUserGiftStep {
            day: 1,
            step: 2,
            gifts: vec![
                NewUserGift {
                    thumbnail: Some("nux/lamp.png".into()),
                    products: vec![NewUserProduct { code: "lamp".into(), text_key: Some("nux.gift.lamp".into()) }],
                },
                NewUserGift { thumbnail: None, products: vec![NewUserProduct { code: "sofa".into(), text_key: None }] },
            ],
        }];
        let sent = body(|w| write_new_user_gifts(w, &steps));
        assert_eq!(parse_new_user_gifts(&mut Reader::new(&sent)).unwrap(), steps);
    }

    #[test]
    fn the_chosen_gifts_are_counted_by_their_numbers() {
        let choices = vec![NewUserGiftChoice { day: 1, step: 2, gift: 0 }, NewUserGiftChoice { day: 1, step: 3, gift: 2 }];
        let sent = body(|w| GetNewUserGifts(choices).write(w));
        let mut r = Reader::new(&sent);
        let numbers: Vec<i32> = std::iter::from_fn(|| r.int().ok()).collect();
        assert_eq!(numbers, [6, 1, 2, 0, 1, 3, 2]);
    }

    #[test]
    fn the_initial_room_answer_is_a_short_and_the_room() {
        let sent = body(|w| {
            w.short(0).int(44);
        });
        assert_eq!(InitialRoomSelected::parse(&mut Reader::new(&sent)).unwrap(), InitialRoomSelected { status: 0, room_id: 44 });
    }
}
