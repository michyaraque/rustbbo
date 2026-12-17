use assets::image::Rgba;
use proto::messages::{BadgePart, GroupEditorData};

pub const SIZE: u32 = 39;
const CELL: f64 = 13.0;
const LATER: [(i32, i32); 4] = [(114, 210), (141, 209), (155, 212), (158, 211)];
const CENTER: u32 = 4;
const HASH_LEN: usize = 32;
pub const PARTS_URL: &str = "https://images.habbo.com/c_images/Badgeparts/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    Base,
    Symbol,
    ExtraSymbol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layer {
    pub kind: LayerKind,
    pub id: i32,
    pub color: i32,
    pub position: u32,
}

impl Layer {
    pub fn code(&self) -> i32 {
        self.id + if self.kind == LayerKind::ExtraSymbol { 100 } else { 0 }
    }
}

pub fn symbol_id(code: i32) -> i32 {
    if code <= 44 {
        return code + 20;
    }
    if code <= 67 {
        return code + 24;
    }
    if code <= 103 {
        return code + 105;
    }
    if let Some(&(_, id)) = LATER.iter().find(|(at, _)| *at == code) {
        return id;
    }
    122 + (104..code).filter(|at| !LATER.iter().any(|(later, _)| later == at)).count() as i32
}

fn strip_hash(code: &str) -> &str {
    let bytes = code.as_bytes();
    if bytes.len() >= HASH_LEN && bytes[bytes.len() - HASH_LEN..].iter().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b)) {
        &code[..code.len() - HASH_LEN]
    } else {
        code
    }
}

fn two_digits(bytes: &[u8]) -> Option<i32> {
    match bytes {
        [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => Some(((a - b'0') * 10 + (b - b'0')) as i32),
        _ => None,
    }
}

pub fn layers(code: &str) -> Vec<Layer> {
    let lower = code.to_ascii_lowercase();
    let bytes = strip_hash(&lower).as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 6 <= bytes.len() {
        let kind = match bytes[i] {
            b'b' => Some(LayerKind::Base),
            b's' => Some(LayerKind::Symbol),
            b't' => Some(LayerKind::ExtraSymbol),
            _ => None,
        };
        let position = bytes[i + 5];
        let word = position.is_ascii_alphanumeric() || position == b'_';
        match (kind, two_digits(&bytes[i + 1..i + 3]), two_digits(&bytes[i + 3..i + 5]), word) {
            (Some(kind), Some(id), Some(color), true) => {
                let position = if position.is_ascii_digit() { (position - b'0') as u32 } else { CENTER };
                out.push(Layer { kind, id, color, position });
                i += 6;
            }
            _ => i += 1,
        }
    }
    out
}

pub fn part<'a>(data: &'a GroupEditorData, layer: &Layer) -> Option<&'a BadgePart> {
    let code = layer.code();
    let found = match layer.kind {
        LayerKind::Base => {
            let mut bases: Vec<&BadgePart> = data.base_parts.iter().collect();
            bases.sort_by_key(|p| p.id);
            usize::try_from(code - 1).ok().and_then(|i| bases.get(i).copied())
        }
        LayerKind::Symbol | LayerKind::ExtraSymbol => {
            let id = symbol_id(code);
            data.layer_parts.iter().rev().find(|p| p.id == id).or_else(|| data.base_parts.iter().rev().find(|p| p.id == id))
        }
    };
    found.filter(|p| !p.file_name.is_empty())
}

pub fn tint(data: &GroupEditorData, layer: &Layer) -> Option<u32> {
    data.badge_colors.iter().rev().find(|c| c.id == layer.color).map(|c| c.color)
}

pub fn part_url(file: &str) -> String {
    let name = file.strip_suffix(".gif").or_else(|| file.strip_suffix(".png")).unwrap_or(file);
    format!("{PARTS_URL}badgepart_{name}.png")
}

pub fn place(size: (u32, u32), position: u32) -> (i32, i32) {
    let clamp = |value: f64, size: u32| value.max(0.0).min(SIZE as f64 - size as f64).floor() as i32;
    let (w, h) = (size.0 as f64, size.1 as f64);
    (clamp(CELL * (position % 3) as f64 + CELL / 2.0 - w / 2.0, size.0), clamp(CELL * (position / 3) as f64 + CELL / 2.0 - h / 2.0, size.1))
}

pub struct Piece<'a> {
    pub image: &'a Rgba,
    pub mask: Option<&'a Rgba>,
    pub tint: Option<u32>,
    pub position: u32,
}

fn multiplied(image: &Rgba, tint: u32) -> Rgba {
    let mut pixels = image.pixels.clone();
    let source = [(tint >> 16) & 0xFF, (tint >> 8) & 0xFF, tint & 0xFF].map(|c| c as f64 / 255.0);
    for px in pixels.as_chunks_mut::<4>().0 {
        let alpha = px[3] as f64 / 255.0;
        for (c, s) in px[..3].iter_mut().zip(source) {
            let backdrop = *c as f64 / 255.0;
            *c = (((1.0 - alpha) * s + alpha * s * backdrop) * 255.0).round() as u8;
        }
    }
    Rgba { width: image.width, height: image.height, pixels }
}

fn draw(canvas: &mut [f64], image: &Rgba, at: (i32, i32)) {
    for y in 0..image.height as i32 {
        for x in 0..image.width as i32 {
            let (cx, cy) = (at.0 + x, at.1 + y);
            if cx < 0 || cy < 0 || cx >= SIZE as i32 || cy >= SIZE as i32 {
                continue;
            }
            let src = &image.pixels[((y as u32 * image.width + x as u32) * 4) as usize..][..4];
            let sa = src[3] as f64 / 255.0;
            if sa <= 0.0 {
                continue;
            }
            let dst = &mut canvas[((cy as u32 * SIZE + cx as u32) * 4) as usize..][..4];
            let da = dst[3];
            let out = sa + da * (1.0 - sa);
            for i in 0..3 {
                let s = src[i] as f64 / 255.0;
                dst[i] = (s * sa + dst[i] * da * (1.0 - sa)) / out;
            }
            dst[3] = out;
        }
    }
}

pub fn compose(pieces: &[Piece]) -> Rgba {
    let mut canvas = vec![0.0f64; (SIZE * SIZE * 4) as usize];
    for piece in pieces {
        let at = place((piece.image.width, piece.image.height), piece.position);
        match piece.tint {
            Some(tint) => draw(&mut canvas, &multiplied(piece.image, tint), at),
            None => draw(&mut canvas, piece.image, at),
        }
        if let Some(mask) = piece.mask {
            draw(&mut canvas, mask, at);
        }
    }
    let mut pixels: Vec<u8> = canvas.iter().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8).collect();
    assets::image::premultiply(&mut pixels);
    Rgba { width: SIZE, height: SIZE, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::GroupColor;

    #[test]
    fn symbol_ids_follow_the_reference_table() {
        assert_eq!([symbol_id(1), symbol_id(44), symbol_id(45), symbol_id(67), symbol_id(68), symbol_id(103)], [21, 64, 69, 91, 173, 208]);
        assert_eq!(
            [symbol_id(104), symbol_id(113), symbol_id(114), symbol_id(115), symbol_id(141), symbol_id(158)],
            [122, 131, 210, 132, 209, 211]
        );
    }

    #[test]
    fn codes_split_into_layers_and_drop_the_hash() {
        let code = format!("b0503Xs09114t01015{}", "0123456789abcdef0123456789abcdef");
        assert_eq!(
            layers(&code),
            vec![
                Layer { kind: LayerKind::Base, id: 5, color: 3, position: CENTER },
                Layer { kind: LayerKind::Symbol, id: 9, color: 11, position: 4 },
                Layer { kind: LayerKind::ExtraSymbol, id: 1, color: 1, position: 5 },
            ]
        );
        assert_eq!(layers("zzb0102"), vec![]);
        assert_eq!(layers("zb01020"), vec![Layer { kind: LayerKind::Base, id: 1, color: 2, position: 0 }]);
    }

    #[test]
    fn parts_resolve_bases_by_order_and_symbols_by_table() {
        let p = |id: i32, file: &str| BadgePart { id, file_name: file.into(), mask_file_name: String::new() };
        let data = GroupEditorData {
            base_parts: vec![p(3, "base_c.gif"), p(1, "base_a.gif"), p(2, "")],
            layer_parts: vec![p(21, "symbol_1.gif")],
            badge_colors: vec![GroupColor { id: 2, color: 0x102030 }],
            ..Default::default()
        };
        let base = |id| Layer { kind: LayerKind::Base, id, color: 2, position: 4 };
        assert_eq!(part(&data, &base(1)).map(|p| p.id), Some(1));
        assert_eq!(part(&data, &base(2)).map(|p| p.id), None);
        assert_eq!(part(&data, &base(3)).map(|p| p.id), Some(3));
        assert_eq!(part(&data, &Layer { kind: LayerKind::Symbol, id: 1, color: 9, position: 0 }).map(|p| p.id), Some(21));
        assert_eq!((tint(&data, &base(1)), tint(&data, &Layer { color: 9, ..base(1) })), (Some(0x102030), None));
        assert_eq!(part_url("base_a.gif"), format!("{PARTS_URL}badgepart_base_a.png"));
    }

    #[test]
    fn parts_are_centred_in_their_cell_and_kept_inside() {
        assert_eq!(place((39, 39), 4), (0, 0));
        assert_eq!(place((13, 13), 0), (0, 0));
        assert_eq!(place((10, 8), 4), (14, 15));
        assert_eq!(place((10, 8), 8), (27, 28));
        assert_eq!(place((20, 20), 2), (19, 0));
    }

    #[test]
    fn tinted_layers_multiply_and_masks_paint_over() {
        let solid = |w: u32, h: u32, px: [u8; 4]| Rgba { width: w, height: h, pixels: px.repeat((w * h) as usize) };
        let grey = solid(39, 39, [128, 128, 128, 255]);
        let mask = solid(1, 1, [0, 0, 255, 255]);
        let out = compose(&[Piece { image: &grey, mask: Some(&mask), tint: Some(0xFF0000), position: 4 }]);
        assert_eq!(&out.pixels[..4], &[0, 0, 255, 255]);
        assert_eq!(&out.pixels[4..8], &[128, 0, 0, 255]);
    }
}
