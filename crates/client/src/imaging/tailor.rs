use avatar::kind;
use avatar::kind::PartKind;
use render::Garment;

const SHAPED: [PartKind; 24] = [
    kind!("ch"),
    kind!("cc"),
    kind!("cp"),
    kind!("ca"),
    kind!("ls"),
    kind!("rs"),
    kind!("lc"),
    kind!("rc"),
    kind!("lg"),
    kind!("sh"),
    kind!("wa"),
    kind!("ha"),
    kind!("he"),
    kind!("ea"),
    kind!("fa"),
    kind!("hr"),
    kind!("hrb"),
    kind!("hd"),
    kind!("fc"),
    kind!("ey"),
    kind!("bd"),
    kind!("bds"),
    kind!("lh"),
    kind!("rh"),
];

fn garment(kind: PartKind) -> PartKind {
    if kind == kind!("cp") {
        kind!("ch")
    } else if kind == kind!("hrb") {
        kind!("hr")
    } else if kind == kind!("fc") || kind == kind!("ey") {
        kind!("hd")
    } else {
        kind
    }
}

#[derive(Default)]
pub struct Tailor {
    order: u8,
    last: Option<PartKind>,
}

impl Tailor {
    pub fn next(&mut self, kind: PartKind) -> Garment {
        let worn = garment(kind);
        if self.last.replace(worn) != Some(worn) {
            self.order = self.order.saturating_add(1);
        }
        Garment { order: self.order, is_shaped: SHAPED.contains(&kind) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_print_belongs_to_its_shirt_the_eyes_to_the_head_and_only_what_is_held_stays_flat() {
        let mut tailor = Tailor::default();
        let worn = [kind!("bd"), kind!("ch"), kind!("cp"), kind!("hd"), kind!("ey"), kind!("hr"), kind!("hrb"), kind!("ri")]
            .map(|kind| tailor.next(kind));
        let shaped = |order| Garment { order, is_shaped: true };
        let held = Garment { order: 5, is_shaped: false };
        assert_eq!(worn, [shaped(1), shaped(2), shaped(2), shaped(3), shaped(3), shaped(4), shaped(4), held]);
    }
}
