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

fn engine(file: &std::path::Path) -> Engine {
    let settings = Settings { gamedata: format!("file://{}", file.display()), ..Settings::default() };
    let mut engine = Engine::new(settings, |modules| {
        modules.register::<Pictures>();
    });
    engine.start();
    engine
}

fn wait(engine: &mut Engine, renderer: &mut Renderer, what: &str, done: impl Fn(&Engine) -> bool) {
    let start = Instant::now();
    while !done(engine) {
        assert!(start.elapsed() < PATIENCE, "{what}");
        engine.frame(renderer, SIZE, 0.0);
        std::thread::sleep(Duration::from_millis(1));
    }
    engine.tick(renderer, SIZE, 0.0);
}

fn load(engine: &mut Engine, renderer: &mut Renderer) {
    wait(engine, renderer, "the picture was not loaded", |engine| engine.state.assets.peek_image(LOADED).is_some());
}

fn come_back(engine: &mut Engine, renderer: &mut Renderer) {
    wait(engine, renderer, "the images did not come back", |engine| !engine.is_refilling());
}

fn replaced(engine: &mut Engine, mut renderer: Renderer) -> Renderer {
    renderer.device.destroy();
    renderer.device.poll(wgpu::PollType::Poll).expect("a destroyed device answers");
    assert!(renderer.is_lost());
    for _ in 0..3 {
        engine.tick(&mut renderer, SIZE, 0.0);
    }
    assert!(renderer.emptied().is_lost());
    let mut renewed = headless_alone().expect("another device");
    renewed.inherit(renderer);
    engine.refill(&mut renewed);
    renewed
}

#[test]
fn the_picture_survives_a_loss_while_loading_after_loading_and_during_the_recovery() {
    let Some(mut renderer) = headless_alone() else { return };
    let file = picture_file();
    let mut played = engine(&file);
    load(&mut played, &mut renderer);
    let expected = picture(&mut played, &mut renderer);
    assert!(expected.as_chunks::<4>().0.iter().filter(|pixel| pixel[..3] != [0; 3]).count() > 300);

    let mut renderer = replaced(&mut played, renderer);
    come_back(&mut played, &mut renderer);
    assert!(picture(&mut played, &mut renderer) == expected, "a loss after loading changes the picture");

    let renderer = replaced(&mut played, renderer);
    assert!(played.is_refilling());
    let mut renderer = replaced(&mut played, renderer);
    come_back(&mut played, &mut renderer);
    assert!(picture(&mut played, &mut renderer) == expected, "a loss during the recovery changes the picture");

    let mut loading = engine(&file);
    let mut renderer = headless_alone().expect("another device");
    loading.frame(&mut renderer, SIZE, 0.0);
    let mut renderer = replaced(&mut loading, renderer);
    load(&mut loading, &mut renderer);
    come_back(&mut loading, &mut renderer);
    assert!(picture(&mut loading, &mut renderer) == expected, "a loss while loading changes the picture");
    let _ = std::fs::remove_file(file);
}
