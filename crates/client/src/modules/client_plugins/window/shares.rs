/// What a widget asks of the line where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    /// The least it can have.
    pub least: i32,
    /// What it takes when there is enough, or nothing when it fills whatever there is.
    pub wanted: Option<i32>,
    pub can_grow: bool,
}

/// How wide each widget of a line is: what it needs, and what is left for those that fill it. When none does, the last one that
/// can grow has it, so that what comes after a text is always on the right.
pub fn shares(line: &[Asked], width: i32) -> Vec<i32> {
    let mut rooms: Vec<i32> = line.iter().map(|asked| asked.least).collect();
    let mut spare = width - rooms.iter().sum::<i32>();
    loop {
        let lacks = |(asked, room): (&Asked, &i32)| asked.wanted.map_or(0, |wanted| wanted - room).max(0);
        let lacking: Vec<i32> = line.iter().zip(&rooms).map(lacks).collect();
        let count = lacking.iter().filter(|lack| **lack > 0).count() as i32;
        let share = spare.checked_div(count).unwrap_or_default();
        if share <= 0 {
            break;
        }
        for (room, lack) in rooms.iter_mut().zip(lacking) {
            *room += lack.min(share);
            spare -= lack.min(share);
        }
    }
    let fills = line.iter().filter(|asked| asked.wanted.is_none()).count() as i32;
    if let Some(share) = spare.checked_div(fills) {
        line.iter().zip(&mut rooms).filter(|(asked, _)| asked.wanted.is_none()).for_each(|(_, room)| *room += share);
    } else if let Some(last) = line.iter().rposition(|asked| asked.can_grow) {
        rooms[last] += spare;
    }
    rooms
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAST: i32 = 150;

    fn text(wanted: i32) -> Asked {
        Asked { least: wanted.min(LEAST), wanted: Some(wanted), can_grow: true }
    }

    fn button(width: i32) -> Asked {
        Asked { least: width, wanted: Some(width), can_grow: false }
    }

    const FIELD: Asked = Asked { least: LEAST, wanted: None, can_grow: true };

    #[test]
    fn a_short_text_leaves_its_room_to_the_others() {
        assert_eq!(shares(&[text(30), text(80)], 300), [30, 270]);
        assert_eq!(shares(&[text(30), text(400)], 300), [30, 270]);
        assert_eq!(shares(&[text(400), text(400)], 340), [170, 170]);
    }

    #[test]
    fn a_button_keeps_its_width_and_is_on_the_right_of_a_text() {
        assert_eq!(shares(&[text(40), button(60)], 300), [240, 60]);
        assert_eq!(shares(&[button(60), text(30), button(50)], 300), [60, 190, 50]);
        assert_eq!(shares(&[button(60), button(50)], 300), [60, 50]);
    }

    #[test]
    fn a_field_fills_what_the_rest_does_not_need() {
        assert_eq!(shares(&[text(40), FIELD, button(60)], 300), [40, 200, 60]);
        assert_eq!(shares(&[FIELD, FIELD], 400), [200, 200]);
    }
}
