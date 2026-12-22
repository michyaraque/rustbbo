use std::path::PathBuf;
use std::time::{Duration, Instant};

use client::engine::Engine;
use client::host::{Event, Settings, ToolbarIcon};
use client::modules;
use render::{Renderer, headless_alone};

const SIZE: (u32, u32) = (1280, 800);
const QUIET: &str = "demo.quiet=true";
const STEP: f32 = 1.0 / 60.0;
const SETTLING_FRAMES: usize = 480;
const PATIENCE: Duration = Duration::from_secs(120);

fn frame(engine: &mut Engine, renderer: &mut Renderer, dt: f32) {
    engine.frame(renderer, SIZE, dt);
    std::thread::sleep(Duration::from_secs_f32(STEP));
}

fn picture(engine: &mut Engine, renderer: &mut Renderer) -> Vec<u8> {
    engine.draw(renderer, 0.0);
    renderer.render_to_rgba(SIZE, engine.state.screen.zoom, &engine.list)
}

fn save(name: &str, rgba: &[u8]) {
    let Some(folder) = std::env::var_os("LOSS_PICTURES").map(PathBuf::from) else { return };
    let file = std::fs::File::create(folder.join(format!("{name}.png"))).expect("a picture file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), SIZE.0, SIZE.1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().and_then(|mut writer| writer.write_image_data(rgba)).expect("a written picture");
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).filter(|(a, b)| a != b).count()
}

fn check(name: &str, variables: &[&str], opened: &[Event]) -> Result<(), String> {
    let mut renderer = headless_alone().ok_or("no graphics adapter")?;
    let settings = Settings {
        client_assets: client::content::DEFAULT_CLIENT_ASSETS.into(),
        cache_dir: std::env::var_os("OC_CACHE").map(PathBuf::from),
        demo: true,
        variables: variables.iter().map(|line| line.to_string()).collect(),
        ..Default::default()
    };
    let mut engine = Engine::new(settings, modules::register);
    engine.forget_options();
    engine.start();
    let start = Instant::now();
    while engine.state.loading.visible || !engine.state.room.as_ref().is_some_and(|room| room.is_ready()) {
        if start.elapsed() > PATIENCE {
            return Err(format!("{name}: the room was not ready"));
        }
        frame(&mut engine, &mut renderer, STEP);
    }
    for event in opened {
        engine.emit(event.clone());
        frame(&mut engine, &mut renderer, STEP);
    }
    for _ in 0..SETTLING_FRAMES {
        frame(&mut engine, &mut renderer, STEP);
    }
    frame(&mut engine, &mut renderer, 0.0);
    let before = picture(&mut engine, &mut renderer);
    let again = picture(&mut engine, &mut renderer);
    let own = differing(&before, &again);

    renderer.device.destroy();
    renderer.device.poll(wgpu::PollType::Poll).map_err(|e| e.to_string())?;
    let is_still = variables.contains(&QUIET);
    for _ in 0..if is_still { 3 } else { 0 } {
        engine.tick(&mut renderer, SIZE, 0.0);
    }
    let begun = Instant::now();
    let mut renewed = headless_alone().ok_or("no second device")?;
    let opened = begun.elapsed();
    renewed.inherit(renderer);
    engine.refill(&mut renewed);
    let refilled = begun.elapsed();
    while engine.state.assets.is_refilling() || (is_still && engine.is_refilling()) {
        if begun.elapsed() > PATIENCE {
            return Err(format!("{name}: the images did not come back"));
        }
        if is_still {
            engine.tick(&mut renewed, SIZE, 0.0);
        } else {
            engine.state.assets.pump(&mut renewed);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let back = begun.elapsed();
    picture(&mut engine, &mut renewed);
    let after = picture(&mut engine, &mut renewed);
    let changed = differing(&before, &after);
    let (ready, _) = engine.state.assets.stats();
    eprintln!(
        "{name}: {ready} assets, device {opened:?}, start of the refill {refilled:?}, images back {back:?}, {changed} pixels differ ({own} without a loss)"
    );
    save(&format!("{name}-before"), &before);
    save(&format!("{name}-after"), &after);
    engine.shutdown();
    if changed > own { Err(format!("{name}: {changed} pixels differ")) } else { Ok(()) }
}

#[test]
#[ignore = "downloads the public files of the hotel"]
fn the_demo_looks_the_same_after_a_new_device() {
    let open = Event::Toolbar;
    let link = |link: &str| Event::ClientLink(link.to_string());
    let failures: Vec<String> = [
        check("room", &[QUIET], &[]),
        check("windows", &[QUIET], &[open(ToolbarIcon::Inventory), open(ToolbarIcon::Catalogue)]),
        check("navigator", &[QUIET], &[open(ToolbarIcon::Navigator), link("friendlist/open")]),
        check("wired", &[QUIET, "demo.overlays=true", "demo.stack.layers=3"], &[open(ToolbarIcon::WiredMenu)]),
        check("crowd", &["demo.crowd=40", "demo.pile=100"], &[open(ToolbarIcon::Progression)]),
        check("camera", &[QUIET], &[open(ToolbarIcon::Camera), link("questengine/achievements")]),
        check("avatar", &[QUIET], &[link("avatareditor/open"), open(ToolbarIcon::MeMenu)]),
        check("messenger", &[QUIET], &[link("friendlist/openchat/2"), link("collectibles/open"), link("groupforum/list/my")]),
    ]
    .into_iter()
    .filter_map(Result::err)
    .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}
