use rustbbo_assets::fetch::Http;
use rustbbo_assets::gamedata::{DEFAULT_COPY, Gamedata};
use rustbbo_assets::library::Library;

fn main() {
    let http = Http::new(None);
    let start = std::time::Instant::now();
    let g = Gamedata::load(&http, DEFAULT_COPY, "com").expect("gamedata");
    println!("gamedata in {:?}: vars={} texts={} furni={}", start.elapsed(), g.variables.len(), g.texts.len(), g.furnidata.len());
    let url = g.furni_url("chair_norja*2").unwrap();
    let lib = Library::from_hab(http.get(&url).expect("furni")).expect("lib");
    println!("{url} -> {} assets", lib.assets.len());
    let url = g.figure_url("hh_human_body", "0").unwrap();
    let lib = Library::from_hab(http.get(&url).expect("figure")).expect("lib");
    println!("{url} -> {} assets", lib.assets.len());
    println!("figuremap {:?} figuredata {:?}", g.figure_map_url(), g.figure_data_url());
}
