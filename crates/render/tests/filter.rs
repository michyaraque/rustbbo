use render::{ColorMatrix, Filter, InnerGlow, Quad, headless};

const W: usize = 7;
const H: usize = 6;

static BW: ColorMatrix =
    ColorMatrix([0.25, 0.0, 0.0, 0.0, 115.5, 0.0, 0.25, 0.0, 0.0, 141.0, 0.0, 0.0, 0.25, 0.0, 141.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
static TINT: ColorMatrix =
    ColorMatrix([1.13, 0.0, 0.0, 0.0, 35.0, 0.0, 1.13, 0.0, 0.0, 35.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
static GLOW: InnerGlow = InnerGlow { color: 0xFFFFFF, alpha: 1.0, blur_x: 5.0, blur_y: 5.0, strength: 3.0 };
static PICKED: Filter = Filter { before: Some(BW), glow: Some(GLOW), after: [Some(TINT), None, None, None] };

fn q8(v: f64) -> f64 {
    (v.clamp(0.0, 1.0) * 255.0).round() / 255.0
}

fn matrix(c: [f64; 4], m: &ColorMatrix) -> [f64; 4] {
    let s = if c[3] > 0.0 { [c[0] / c[3], c[1] / c[3], c[2] / c[3], c[3]] } else { c };
    let row = |i: usize| (0..4).map(|k| m.0[i + k] as f64 * s[k]).sum::<f64>() + m.0[i + 4] as f64 / 255.0;
    let r = [row(0), row(5), row(10), row(15)];
    [q8(r[0] * r[3]), q8(r[1] * r[3]), q8(r[2] * r[3]), q8(r[3])]
}

fn sprite() -> Vec<[u8; 4]> {
    (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            match (x, y) {
                (0, _) | (_, 0) => [0, 0, 0, 0],
                (6, 5) => [40, 20, 10, 128],
                _ => [(x * 30) as u8, (y * 40) as u8, 200, 255],
            }
        })
        .collect()
}

fn expected(pixels: &[[u8; 4]]) -> Vec<[f64; 4]> {
    let stage: Vec<[f64; 4]> = pixels.iter().map(|p| matrix(p.map(|v| v as f64 / 255.0), &BW)).collect();
    let alpha = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 { 0.0 } else { stage[y as usize * W + x as usize][3] }
    };
    let row = |x: i32, y: i32| ((-2..=2).map(|d| alpha(x + d, y)).sum::<f64>() * 255.0 / 5.0 + 0.00001).floor() / 255.0;
    (0..W * H)
        .map(|i| {
            let (x, y) = ((i % W) as i32, (i / W) as i32);
            let blurred = ((-2..=2).map(|d| row(x, y + d)).sum::<f64>() * 255.0 / 5.0 + 0.00001).floor() / 255.0;
            let glow = (1.0 - blurred) * 3.0;
            let glow = glow.clamp(0.0, 1.0);
            let c = stage[i];
            let out = c.map(|v| q8(glow * c[3] + v * (1.0 - glow)));
            let out = [out[0], out[1], out[2], c[3]];
            matrix(out, &TINT)
        })
        .collect()
}

#[test]
fn inner_glow_highlight_matches_the_reference_filter_chain() {
    let Some(mut r) = headless() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let pixels = sprite();
    let bytes: Vec<u8> = pixels.iter().flatten().copied().collect();
    let owned = r.upload(W as u32, H as u32, &bytes).unwrap();
    let mut list = render::DrawList::default();
    let id = list.filter(&PICKED);
    list.push(Quad::sprite(owned.rect, 0.0, 0.0, false).filter(Some(id)));
    let img = r.render_to_rgba((16, 16), 1, &list);
    for (i, want) in expected(&pixels).iter().enumerate() {
        let (x, y) = (i % W, i / W);
        let at = (y * 16 + x) * 4;
        for c in 0..3 {
            let got = img[at + c] as f64;
            let want = (want[c] * 255.0).round();
            assert_eq!(got, want, "pixel {x},{y} channel {c}");
        }
    }
}
