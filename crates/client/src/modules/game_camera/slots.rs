use std::rc::Rc;

use assets::image::Rgba;
use proto::messages::{PictureZoom, RoomPicture};

pub const SLOTS: usize = 5;

#[derive(Clone)]
pub struct Photo {
    pub image: Rc<Rgba>,
    pub picture: Rc<RoomPicture>,
    pub zoom: PictureZoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    Next(usize),
    Full,
}

#[derive(Default)]
pub struct PhotoSlots {
    photos: [Option<Photo>; SLOTS],
    active: usize,
}

impl PhotoSlots {
    pub fn active(&self) -> usize {
        self.active
    }

    pub fn activate(&mut self, index: usize) {
        self.active = index.min(SLOTS - 1);
    }

    pub fn photo(&self, index: usize) -> Option<&Photo> {
        self.photos.get(index)?.as_ref()
    }

    pub fn current(&self) -> Option<&Photo> {
        self.photo(self.active)
    }

    pub fn is_empty(&self) -> bool {
        self.photos.iter().all(Option::is_none)
    }

    pub fn count(&self) -> usize {
        self.photos.iter().flatten().count()
    }

    pub fn store(&mut self, photo: Photo) -> Stored {
        self.photos[self.active] = Some(photo);
        match self.photos.iter().position(Option::is_none) {
            Some(free) => {
                self.active = free;
                Stored::Next(free)
            }
            None => Stored::Full,
        }
    }

    pub fn delete_current(&mut self) {
        self.photos[self.active] = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo() -> Photo {
        let picture = RoomPicture::new(&[], &[], 1, 0, 0).unwrap();
        Photo { image: Rc::new(Rgba { width: 1, height: 1, pixels: vec![0; 4] }), picture: Rc::new(picture), zoom: PictureZoom::Normal }
    }

    #[test]
    fn photos_fill_the_first_free_slot_and_replace_the_active_one_when_full() {
        let mut slots = PhotoSlots::default();
        assert!(slots.is_empty());
        for next in 1..SLOTS {
            assert_eq!(slots.store(photo()), Stored::Next(next));
        }
        assert_eq!(slots.store(photo()), Stored::Full);
        assert_eq!(slots.active(), SLOTS - 1);
        slots.activate(2);
        slots.delete_current();
        assert!(slots.current().is_none());
        slots.activate(0);
        assert_eq!(slots.store(photo()), Stored::Next(2));
    }
}
