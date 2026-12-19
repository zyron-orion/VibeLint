//! Renders docs/assets/social-preview.png (1280x640) locally with the bundled
//! fonts. Run with: cargo run --release --example render_social_preview

use resvg::usvg;
use std::fs;

const FONT_REG: &[u8] = include_bytes!("../src/assets/fonts/Vazirmatn-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../src/assets/fonts/Vazirmatn-Bold.ttf");
const FONT_MONO: &[u8] = include_bytes!("../src/assets/fonts/JetBrainsMono-Regular.ttf");

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[allow(clippy::too_many_arguments)]
fn text(x: f32, y: f32, size: f32, weight: u32, fill: &str, family: &str, content: &str) -> String {
    format!(
        "<text x=\"{x}\" y=\"{y}\" font-family=\"{family}\" font-size=\"{size}\" font-weight=\"{weight}\" fill=\"{fill}\">{}</text>",
        esc(content)
    )
}

fn build_svg() -> String {
    let cream = "#FFF8EF";
    let ink = "#241B16";
    let orange = "#FF7A21";
    let muted = "#D6CCC3";
    let panel = "#2F251F";
    let border = "#3D312A";
    let track = "#3D312A";
    let sans = "Vazirmatn";
    let mono = "JetBrains Mono";
    let mut s = String::new();
    s.push_str(&format!(
        "<rect width=\"1280\" height=\"640\" fill=\"{ink}\"/>"
    ));
    // Brand
    s.push_str(&format!(
        "<rect x=\"72\" y=\"62\" width=\"56\" height=\"56\" rx=\"16\" fill=\"{orange}\"/>"
    ));
    s.push_str(&format!(
        "<path d=\"M2 5l7 14L16 5M14 19l7-14\" transform=\"translate({}, {}) scale(1.34)\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"2.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
        72.0 + 11.3,
        62.0 + 12.0
    ));
    s.push_str(&text(146.0, 92.0, 34.0, 700, cream, sans, "VibeLint"));
    s.push_str(&text(148.0, 114.0, 14.0, 400, muted, mono, "v0.3.0"));
    // Headline
    s.push_str(&text(
        72.0,
        262.0,
        68.0,
        700,
        cream,
        sans,
        "Your AI writes code.",
    ));
    s.push_str(&text(
        72.0,
        346.0,
        68.0,
        700,
        orange,
        sans,
        "Who cleans up the mess?",
    ));
    s.push_str(&text(
        72.0,
        408.0,
        23.0,
        400,
        "#E6D8CB",
        sans,
        "Offline static analysis for codebases after an AI coding session.",
    ));
    s.push_str(&text(
        72.0,
        470.0,
        16.0,
        400,
        muted,
        mono,
        "dead code · duplicates · complexity · dependency cycles · health score",
    ));
    s.push_str(&text(
        72.0,
        500.0,
        16.0,
        400,
        muted,
        mono,
        "diff-aware · offline dashboard · share cards · roast mode · MCP",
    ));
    // Footer
    s.push_str(&text(
        72.0,
        590.0,
        17.0,
        400,
        orange,
        mono,
        "github.com/zyron-orion/VibeLint",
    ));
    s.push_str(&format!(
        "<text x=\"1208\" y=\"590\" text-anchor=\"end\" font-family=\"{mono}\" font-size=\"16\" fill=\"{muted}\">Rust CLI · MIT · runs on your machine</text>"
    ));
    // Right score card illustration
    let px = 908.0;
    let py = 86.0;
    let pw = 300.0;
    let ph = 468.0;
    s.push_str(&format!(
        "<rect x=\"{px}\" y=\"{py}\" width=\"{pw}\" height=\"{ph}\" rx=\"28\" fill=\"{panel}\" stroke=\"{border}\" stroke-width=\"1.5\"/>"
    ));
    s.push_str(&text(
        px + 28.0,
        py + 46.0,
        17.0,
        400,
        muted,
        sans,
        "Project health score",
    ));
    // Ring at 94%
    let cx = px + pw / 2.0;
    let cy = py + 150.0;
    let r = 66.0f32;
    let circ = 2.0 * std::f32::consts::PI * r;
    let dash = circ * 0.94;
    s.push_str(&format!(
        "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"none\" stroke=\"{track}\" stroke-width=\"16\"/>"
    ));
    s.push_str(&format!(
        "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"none\" stroke=\"{orange}\" stroke-width=\"16\" stroke-linecap=\"round\" stroke-dasharray=\"{dash:.2} {circ:.2}\" transform=\"rotate(-90 {cx} {cy})\"/>"
    ));
    s.push_str(&text(cx, cy + 15.0, 46.0, 700, cream, sans, "94"));
    s.push_str(&format!(
        "<rect x=\"{}\" y=\"{}\" width=\"64\" height=\"40\" rx=\"11\" fill=\"{orange}\"/>",
        cx - 32.0,
        cy + 86.0
    ));
    s.push_str(&text(cx, cy + 114.0, 22.0, 700, ink, sans, "A+"));
    // Bars
    let bars = [
        ("Dead code", 98.0f32),
        ("Duplicates", 92.0),
        ("Complexity", 100.0),
        ("Dependencies", 96.0),
    ];
    for (i, (label, value)) in bars.iter().enumerate() {
        let y = py + 318.0 + i as f32 * 34.0;
        s.push_str(&text(px + 28.0, y, 14.0, 400, cream, sans, label));
        s.push_str(&text(
            px + pw - 28.0,
            y,
            13.0,
            400,
            muted,
            mono,
            &format!("{}", *value as u32),
        ));
        s.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"5\" rx=\"2.5\" fill=\"{track}\"/>",
            px + 28.0,
            y + 8.0,
            pw - 56.0
        ));
        s.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{:.1}\" height=\"5\" rx=\"2.5\" fill=\"{orange}\"/>",
            px + 28.0,
            y + 8.0,
            (pw - 56.0) * value / 100.0
        ));
    }
    s
}

fn main() {
    let svg = build_svg();
    let full = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1280\" height=\"640\" viewBox=\"0 0 1280 640\">{svg}</svg>"
    );
    let resolver = usvg::FontdbResolver::new(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(FONT_REG.to_vec());
        db.load_font_data(FONT_BOLD.to_vec());
        db.load_font_data(FONT_MONO.to_vec());
        db
    });
    let resolvers = usvg::Resolvers {
        font: &resolver,
        ..Default::default()
    };
    let options = usvg::Options {
        font_family: "Vazirmatn".to_string(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(full.as_bytes(), &options, &resolvers)
        .expect("social preview SVG parses");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(1280, 640).expect("pixmap");
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let mut out: Vec<u8> = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 1280, 640);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(pixmap.data()).expect("png data");
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/assets");
    fs::create_dir_all(&dir).expect("docs/assets exists");
    let path = dir.join("social-preview.png");
    fs::write(&path, &out).expect("write social preview");
    println!("wrote {} ({} bytes)", path.display(), out.len());
}
