pub mod skeleton;

use framework::{Manifest, Module, ModuleDef};
use render::{DrawList, Quad, TexRect};

use crate::engine::assets::Decoded;
use crate::engine::text::{FontFace, Style};
use crate::host::{Client, Ctx, Frame};

const LOGO: &[u8] = include_bytes!("../../../branding/logo.png");
const LOGO_KEY: &str = "loading_logo";
const BACKGROUND: u32 = 0x0E151C;
const TEXT_SIZE: u16 = 28;
const TEXT_COLOR: u32 = 0xFFFFFF;
const PERCENT_SIZE: u16 = 14;
const PERCENT_COLOR: u32 = 0x999999;
const BAR_WIDTH: f32 = 400.0;
const BAR_HEIGHT: f32 = 25.0;
const BAR_BORDER: f32 = 2.0;
const BAR_SPACING: f32 = 2.0;
const BAR_LINE: u32 = 0xFFFFFF;
const BAR_BACK: u32 = 0x000000;
const BAR_TOP: u32 = 12241619;
const BAR_BOTTOM: u32 = 9216429;
const TEXT_GAP: f32 = 50.0;
const SPACING: f32 = 10.0;
const GUTTER: f32 = 2.0;

#[derive(Default)]
pub struct LoadingScreen {
    adopted: bool,
}

impl ModuleDef<Client> for LoadingScreen {
    const MANIFEST: Manifest = Manifest::new("client_loading").describe("Loading screen until the hotel is ready").autoload(1).layer(250);
}

fn rect(out: &mut DrawList, white: TexRect, [x, y, w, h]: [f32; 4], color: u32, alpha: u8) {
    if w > 0.0 && h > 0.0 {
        out.push(Quad::sprite(white, x, y, false).scaled(w, h).tint(color, alpha));
    }
}

fn bar(out: &mut DrawList, white: TexRect, x: f32, y: f32, progress: f32) {
    rect(out, white, [x + 1.0, y, BAR_WIDTH - 1.0, 1.0], BAR_LINE, 255);
    rect(out, white, [x + BAR_WIDTH, y + 1.0, 1.0, BAR_HEIGHT - 1.0], BAR_LINE, 255);
    rect(out, white, [x + 1.0, y + BAR_HEIGHT, BAR_WIDTH - 1.0, 1.0], BAR_LINE, 255);
    rect(out, white, [x, y + 1.0, 1.0, BAR_HEIGHT - 1.0], BAR_LINE, 255);
    let (ix, iy) = (x + BAR_BORDER + BAR_SPACING, y + BAR_BORDER + BAR_SPACING);
    rect(out, white, [ix - 1.0, iy - 1.0, BAR_WIDTH - BAR_BORDER * 2.0, BAR_HEIGHT - BAR_SPACING * 2.0], BAR_BACK, 255);
    let inner = BAR_HEIGHT - BAR_BORDER * 2.0 - BAR_SPACING * 2.0;
    let fill = ((BAR_WIDTH - BAR_BORDER * 2.0 - BAR_SPACING * 2.0) * progress).floor();
    let half = (inner / 2.0).floor();
    rect(out, white, [ix, iy, fill, half], BAR_TOP, 255);
    rect(out, white, [ix, iy + half, fill, 1.0], BAR_TOP, 255);
    rect(out, white, [ix, iy + half, fill, 1.0], BAR_BOTTOM, 128);
    rect(out, white, [ix, iy + half + 1.0, fill, inner - half], BAR_BOTTOM, 255);
}

impl Module<Client> for LoadingScreen {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if self.adopted {
            return;
        }
        self.adopted = true;
        match assets::image::decode_png_premultiplied(LOGO) {
            Ok(image) => ctx.state.assets.adopt(LOGO_KEY, Decoded::Image(image)),
            Err(e) => log::warn!("loading logo: {e}"),
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if !state.loading.visible {
            return;
        }
        let (w, h) = (state.screen.width as f32, state.screen.height as f32);
        let white = state.screen.white;
        let out = &mut frame.overlay;
        rect(out, white, [0.0, 0.0, w, h], BACKGROUND, 255);
        let logo = state.assets.peek_image(LOGO_KEY);
        let text_style = Style::new(FontFace::UbuntuBold, TEXT_SIZE, TEXT_COLOR);
        let percent_style = Style::new(FontFace::UbuntuBold, PERCENT_SIZE, PERCENT_COLOR);
        let text = state.loading.text.clone();
        let percent = format!("{}%", (state.loading.progress() * 100.0).round() as i32);
        let (text_w, text_h) = (state.text.width(text_style, &text), state.text.line_height(text_style));
        let (percent_w, percent_h) = (state.text.width(percent_style, &percent), state.text.line_height(percent_style));
        let logo_h = logo.map_or(0.0, |t| t.h as f32);
        let bar_h = BAR_HEIGHT + 1.0;
        let mut y = ((h - (logo_h + TEXT_GAP + text_h + SPACING + bar_h + SPACING / 2.0 + percent_h)) / 2.0).round();
        if let Some(tex) = logo {
            out.push(Quad::sprite(tex, ((w - tex.w as f32) / 2.0).floor(), y, false));
        }
        y += logo_h + TEXT_GAP;
        state.text.draw(out, text_style, ((w - text_w) / 2.0).floor() + GUTTER, y + GUTTER, &text);
        y += text_h + SPACING;
        bar(out, white, ((w - (BAR_WIDTH + 1.0)) / 2.0).floor(), y, state.loading.progress());
        y += bar_h + SPACING / 2.0;
        state.text.draw(out, percent_style, ((w - percent_w) / 2.0).floor() + GUTTER, y + GUTTER, &percent);
    }
}
