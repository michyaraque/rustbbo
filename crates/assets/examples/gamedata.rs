use assets::fetch::Http;
use assets::gamedata::Gamedata;
use assets::library::Library;
use platform::task::block_on;

fn main() {
    let http = Http::new(None);
    let start = std::time::Instant::now();
    let g = block_on(Gamedata::load(&http, "https://www.habbo.com")).expect("gamedata");
    println!("gamedata in {:?}: vars={} texts={} furni={}", start.elapsed(), g.variables.len(), g.texts.len(), g.furnidata.len());
    let url = g.furni_url("chair_norja*2", &Default::default()).unwrap();
    let lib = Library::from_hab(block_on(http.get(&url)).expect("furni")).expect("lib");
    println!("{url} -> {} assets", lib.assets.len());
    let url = g.figure_url("hh_human_body", "0").unwrap();
    let lib = Library::from_hab(block_on(http.get(&url)).expect("figure")).expect("lib");
    println!("{url} -> {} assets", lib.assets.len());
    println!("figuremap {:?} figuredata {:?}", g.figure_map_url(), g.figure_data_url());
}
