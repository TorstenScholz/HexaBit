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

fn icon_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icon")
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
    let tree = resvg::usvg::Tree::from_data(
        &svg,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .expect("parse SVG");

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
