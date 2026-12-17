//! App icon: generated from `assets/icon/hexabit.svg`.
//!
//! Regenerate the PNG and ICO files after changing the SVG:
//!
//! ```sh
//! cargo test --test icons -- --ignored
//! ```

use std::path::PathBuf;

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{ExtendedColorType, ImageReader};

/// Sizes stored in the Windows `.ico` file.
const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
/// Stand-alone PNG sizes (window icon, README, macOS/Linux packaging).
const PNG_SIZES: [u32; 2] = [256, 512];
/// Icons of the web version (PWA): file name, size and whether the
/// background fills the whole square. Full-bleed icons are for systems that
/// cut their own shape (iOS home screen, Android "maskable" icons); the
/// transparent corners would otherwise turn black.
const WEB_ICONS: [(&str, u32, bool); 4] = [
    ("icon-192.png", 192, false),
    ("icon-512.png", 512, false),
    ("icon-maskable-512.png", 512, true),
    ("apple-touch-icon.png", 180, true),
];

fn icon_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icon")
}

fn web_icon_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web/icons")
}

fn parse(svg: &[u8]) -> resvg::usvg::Tree {
    resvg::usvg::Tree::from_data(
        svg,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .expect("parse SVG")
}

fn render(tree: &resvg::usvg::Tree, size: u32) -> Vec<u8> {
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia stores premultiplied alpha; PNG/ICO expect straight alpha.
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

#[test]
#[ignore = "regenerates the icon files from the SVG source"]
fn generate_icons() {
    let svg = std::fs::read(icon_dir().join("hexabit.svg")).expect("read SVG");
    let tree = parse(&svg);

    for size in PNG_SIZES {
        let path = icon_dir().join(format!("hexabit-{size}.png"));
        image::save_buffer(
            &path,
            &render(&tree, size),
            size,
            size,
            ExtendedColorType::Rgba8,
        )
        .expect("save PNG");
        println!("saved: {}", path.display());
    }

    let frames: Vec<IcoFrame> = ICO_SIZES
        .iter()
        .map(|&size| {
            IcoFrame::as_png(&render(&tree, size), size, size, ExtendedColorType::Rgba8)
                .expect("ICO frame")
        })
        .collect();
    let file = std::fs::File::create(icon_dir().join("hexabit.ico")).expect("create ICO");
    IcoEncoder::new(file)
        .encode_images(&frames)
        .expect("write ICO");

    // Web icons; the full-bleed variant simply has no rounded corners.
    let square = String::from_utf8(svg)
        .expect("SVG is UTF-8")
        .replacen(r#" rx="112""#, "", 1);
    let square = parse(square.as_bytes());
    std::fs::create_dir_all(web_icon_dir()).expect("create web/icons");
    for (name, size, full_bleed) in WEB_ICONS {
        let path = web_icon_dir().join(name);
        let source = if full_bleed { &square } else { &tree };
        image::save_buffer(
            &path,
            &render(source, size),
            size,
            size,
            ExtendedColorType::Rgba8,
        )
        .expect("save PNG");
        println!("saved: {}", path.display());
    }
}

#[test]
fn web_icons_have_their_sizes() {
    for (name, size, full_bleed) in WEB_ICONS {
        let image = ImageReader::open(web_icon_dir().join(name))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .decode()
            .expect("valid PNG");
        assert_eq!((image.width(), image.height()), (size, size), "{name}");
        let corner = image.to_rgba8().get_pixel(0, 0)[3];
        assert_eq!(corner, if full_bleed { 255 } else { 0 }, "{name}");
    }
}

#[test]
fn window_icon_is_a_square_png() {
    let image = ImageReader::open(icon_dir().join("hexabit-256.png"))
        .expect("icon present")
        .decode()
        .expect("valid PNG");
    assert_eq!((image.width(), image.height()), (256, 256));
    // Rounded corners must be transparent, the centre opaque.
    let rgba = image.to_rgba8();
    assert_eq!(rgba.get_pixel(0, 0)[3], 0);
    assert_eq!(rgba.get_pixel(128, 128)[3], 255);
}

#[test]
fn windows_icon_contains_all_sizes() {
    let data = std::fs::read(icon_dir().join("hexabit.ico")).expect("icon present");
    // ICONDIR header: reserved (0), type (1 = icon), image count.
    assert_eq!(&data[0..4], &[0, 0, 1, 0]);
    let count = u16::from_le_bytes([data[4], data[5]]) as usize;
    assert_eq!(count, ICO_SIZES.len());
    // Each ICONDIRENTRY starts with width and height (0 means 256).
    let sizes: Vec<u32> = (0..count)
        .map(|i| match data[6 + 16 * i] {
            0 => 256,
            w => w as u32,
        })
        .collect();
    assert_eq!(sizes, ICO_SIZES);
}
