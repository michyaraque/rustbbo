use std::path::PathBuf;

const ICON: &str = "branding/icon.png";
const SCALES: [u32; 3] = [1, 2, 4];

struct Image {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn decode(bytes: &[u8]) -> Image {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().expect("icon header");
    let mut rgba = vec![0; reader.output_buffer_size().expect("icon size")];
    let info = reader.next_frame(&mut rgba).expect("icon pixels");
    rgba.truncate(info.buffer_size());
    assert_eq!(info.color_type, png::ColorType::Rgba, "icon must decode to RGBA");
    Image { width: info.width, height: info.height, rgba }
}

fn scaled(image: &Image, factor: u32) -> Image {
    let (width, height) = (image.width * factor, image.height * factor);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let at = (((y / factor) * image.width + x / factor) * 4) as usize;
            rgba.extend_from_slice(&image.rgba[at..at + 4]);
        }
    }
    Image { width, height, rgba }
}

fn encode(image: &Image) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().expect("icon encoder").write_image_data(&image.rgba).expect("icon encode");
    out
}

fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, png) in images {
        let side = if *size >= 256 { 0 } else { *size as u8 };
        out.extend([side, side, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((png.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in images {
        out.extend(png);
    }
    out
}

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let image = decode(&std::fs::read(ICON).expect("read icon"));
    let images: Vec<(u32, Vec<u8>)> = SCALES.iter().map(|&f| (image.width * f, encode(&scaled(&image, f)))).collect();
    let path = PathBuf::from(std::env::var("OUT_DIR").expect("out dir")).join("icon.ico");
    std::fs::write(&path, ico(&images)).expect("write icon");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(path.to_str().expect("icon path"));
    resource.compile().expect("embed icon");
}
