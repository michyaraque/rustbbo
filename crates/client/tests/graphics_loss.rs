use std::path::PathBuf;
use std::time::{Duration, Instant};

use client::engine::Engine;
use client::engine::assets::Decoded;
use client::engine::compose::ImageKey;
use client::host::{Client, Ctx, Frame, Settings};
use framework::{Manifest, Module, ModuleDef};
use render::{ComposeKind, Quad, Renderer, headless_alone};

const SIZE: (u32, u32) = (320, 200);
const PATIENCE: Duration = Duration::from_secs(20);
const LOADED: &str = "loaded";
const GENERATED: &str = "generated";
const PICTURE: ImageKey = ImageKey(1);
const SIDE: u32 = 16;

fn checkered(rgb: [u8; 3]) -> assets::image::Rgba {
    let dark = |x: u32, y: u32| (x / 4 + y / 4).is_multiple_of(2);
    let texel = |x: u32, y: u32| if dark(x, y) { [0, 0, 0, 255] } else { [rgb[0], rgb[1], rgb[2], 255] };
    let pixels = (0..SIDE).flat_map(|y| (0..SIDE).flat_map(move |x| texel(x, y))).collect();
    assets::image::Rgba { width: SIDE, height: SIDE, pixels }
}

fn picture_file() -> PathBuf {
    let path = std::env::temp_dir().join(format!("graphics-loss-{}.png", std::process::id()));
    let mut encoder = png::Encoder::new(std::fs::File::create(&path).expect("a temporary file"), SIDE, SIDE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().and_then(|mut writer| writer.write_image_data(&checkered([255, 128, 0]).pixels)).expect("a picture");
    path
}

#[derive(Default)]
struct Pictures {
    updates: u32,
}

impl Module<Client> for Pictures {
    fn load(&mut self, ctx: &mut Ctx) {
        ctx.state.assets.adopt(GENERATED, Decoded::Image(checkered([0, 128, 255])));
    }

    fn update(&mut self, _ctx: &mut Ctx, _dt: f32) {
        self.updates += 1;
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let url = &ctx.state.settings.gamedata;
        let (Some(loaded), Some(generated)) =
            (ctx.state.assets.image(LOADED, || Some(url.clone())), ctx.state.assets.peek_image(GENERATED))
        else {
            return;
        };
        let sources = [Quad::sprite(loaded, 0.0, 0.0, false), Quad::sprite(generated, 8.0, 8.0, false)];
        let composed = ctx.state.compositions.request_image(PICTURE, (24, 24), ComposeKind::Image, &sources);
        for (x, picture) in [(10.0, loaded), (40.0, generated), (70.0, composed)] {
            frame.overlay.push(Quad::sprite(picture, x, 10.0, false));
        }
    }
}

impl ModuleDef<Client> for Pictures {
    const MANIFEST: Manifest = Manifest::new("pictures").autoload(0);
}

fn picture(engine: &mut Engine, renderer: &mut Renderer) -> Vec<u8> {
    engine.draw(renderer, 0.0);
    renderer.render_to_rgba(SIZE, 1, &engine.list)
}

#[test]
fn the_picture_after_a_new_device_is_the_one_before_the_loss() {
    let Some(mut renderer) = headless_alone() else { return };
    let file = picture_file();
    let settings = Settings { gamedata: format!("file://{}", file.display()), ..Settings::default() };
    let mut engine = Engine::new(settings, |modules| {
        modules.register::<Pictures>();
    });
    engine.start();
    let start = Instant::now();
    while engine.state.assets.peek_image(LOADED).is_none() {
        assert!(start.elapsed() < PATIENCE, "the picture was not loaded");
        engine.frame(&mut renderer, SIZE, 0.0);
        std::thread::sleep(Duration::from_millis(1));
    }
    engine.tick(&mut renderer, SIZE, 0.0);
    let before = picture(&mut engine, &mut renderer);
    assert!(before.as_chunks::<4>().0.iter().filter(|pixel| pixel[..3] != [0; 3]).count() > 300);

    renderer.device.destroy();
    renderer.device.poll(wgpu::PollType::Poll).expect("a destroyed device answers");
    assert!(renderer.is_lost());
    for _ in 0..3 {
        engine.tick(&mut renderer, SIZE, 0.0);
    }
    assert!(renderer.emptied().is_lost());

    let mut renewed = headless_alone().expect("a second device");
    renewed.inherit(renderer);
    engine.refill(&mut renewed);
    let start = Instant::now();
    while engine.is_refilling() {
        assert!(start.elapsed() < PATIENCE, "the images did not come back");
        engine.tick(&mut renewed, SIZE, 0.0);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(picture(&mut engine, &mut renewed) == before, "the picture is another one");
    let _ = std::fs::remove_file(file);
}
