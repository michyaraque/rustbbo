use rustbbo_assets::image::decode_png_premultiplied;
use rustbbo_assets::library::Library;

fn main() {
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).expect("read");
        let lib = Library::from_hab(bytes.into()).expect("library");
        let sheet = lib.sheet.as_deref().map(|s| decode_png_premultiplied(s).expect("png"));
        println!(
            "{path}: {} assets={} sheet={:?} heap~{}B",
            lib.name,
            lib.assets.len(),
            sheet.as_ref().map(|s| (s.width, s.height)),
            lib.heap_bytes()
        );
        let mut names: Vec<_> = lib.assets.keys().collect();
        names.sort();
        for n in names.iter().take(4) {
            println!("  {n} {:?}", lib.assets[*n]);
        }
        if let Some(f) = &lib.furni {
            for s in &f.sizes {
                println!(
                    "  size {} layers {} dirs {:?} colors {} anims {}",
                    s.size,
                    s.layer_count(),
                    s.directions.iter().map(|d| d.0).collect::<Vec<_>>(),
                    s.colors.len(),
                    s.animations.len()
                );
            }
        }
    }
}
