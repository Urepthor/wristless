//! Renders a face (template + values) into premultiplied RGBA pixels with resvg.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, PixmapPaint, Transform};
use resvg::usvg::{self, fontdb};

use crate::config::ClockCfg;
use crate::face::Face;

pub struct Renderer {
    fontdb: Arc<fontdb::Database>,
    loaded_fonts: HashSet<PathBuf>,
    mapped: HashSet<fontdb::ID>,
}

impl Renderer {
    pub fn new() -> Renderer {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        if cfg!(windows) {
            db.set_sans_serif_family("Segoe UI");
            db.set_monospace_family("Consolas");
        } else if cfg!(target_os = "macos") {
            db.set_sans_serif_family("Helvetica Neue");
            db.set_monospace_family("Menlo");
        } else {
            db.set_sans_serif_family("DejaVu Sans");
            db.set_monospace_family("DejaVu Sans Mono");
        }
        Renderer { fontdb: Arc::new(db), loaded_fonts: HashSet::new(), mapped: HashSet::new() }
    }

    /// Fill the face's placeholders for this clock and moment into `out` (the final SVG text).
    /// `[computed]` values are worked out first, in order, so later ones can use earlier ones.
    pub fn fill(
        face: &Face,
        clock: &ClockCfg,
        tokens: &HashMap<&'static str, String>,
        now: &jiff::ZonedDateTime,
        out: &mut String,
    ) -> Result<(), String> {
        let vars: BTreeMap<String, String> = face.var_values(&clock.vars);
        let mut computed: HashMap<&str, String> = HashMap::new();
        for (name, expr) in &face.computed {
            let lookup = |n: &str| computed.get(n).cloned().or_else(|| vars.get(n).cloned()).or_else(|| tokens.get(n).cloned());
            let value = expr.eval(&lookup, now).map_err(|e| format!("face.toml [computed] {name}: {e}"))?;
            computed.insert(name, value.to_text());
        }
        let lookup = |n: &str| computed.get(n).cloned().or_else(|| vars.get(n).cloned()).or_else(|| tokens.get(n).cloned());
        face.template.render(&lookup, now, out).map_err(|e| format!("face.svg: {e}"))
    }

    /// Render SVG text at `scale` (1.0 = the SVG's own size in pixels).
    pub fn render(&mut self, face: &Face, svg: &str, scale: f32) -> Result<Pixmap, String> {
        for font in face.font_files() {
            if self.loaded_fonts.insert(font.clone()) {
                let _ = Arc::make_mut(&mut self.fontdb).load_font_file(&font);
            }
        }
        let opt = usvg::Options { resources_dir: face.dir.clone(), fontdb: self.fontdb.clone(), ..Default::default() };
        let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| format!("face.svg: {e}"))?;
        let size = tree.size();
        let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return Err(format!("face size {w}x{h} px is out of range"));
        }
        let mut pixmap = Pixmap::new(w, h).ok_or("could not allocate image")?;
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        self.keep_fonts_mapped(&tree);
        Ok(pixmap)
    }

    /// Fonts are read from disk on every use by default. Keep the few fonts a face actually uses
    /// memory-mapped instead: this makes each redraw ~5x cheaper.
    fn keep_fonts_mapped(&mut self, tree: &usvg::Tree) {
        fn collect(g: &usvg::Group, out: &mut HashSet<fontdb::ID>) {
            for node in g.children() {
                match node {
                    usvg::Node::Group(g) => collect(g, out),
                    usvg::Node::Text(t) => out.extend(t.layouted().iter().flat_map(|s| s.positioned_glyphs.iter().map(|g| g.font))),
                    _ => {}
                }
            }
        }
        let mut used = HashSet::new();
        collect(tree.root(), &mut used);
        let new: Vec<_> = used.into_iter().filter(|id| !self.mapped.contains(id)).collect();
        if new.is_empty() {
            return;
        }
        let db = Arc::make_mut(&mut self.fontdb);
        for id in new {
            // Safety: system and face font files aren't expected to change while we run.
            unsafe { db.make_shared_face_data(id) };
            self.mapped.insert(id);
        }
    }

    /// A small red badge shown in place of a broken face, so the user knows what went wrong.
    pub fn error_badge(&mut self, face_id: &str, message: &str, scale: f32) -> Pixmap {
        let mut msg: String = message.chars().take(70).collect();
        if message.chars().count() > 70 {
            msg.push('…');
        }
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="420" height="56">
  <rect x="1" y="1" width="418" height="54" rx="12" fill="#3a1114" stroke="#ef6b6b"/>
  <text x="16" y="23" font-family="sans-serif" font-size="13" font-weight="700" fill="#ffb4b4">Watch face "{}" has a problem</text>
  <text x="16" y="42" font-family="sans-serif" font-size="11.5" fill="#ffdede">{}</text>
</svg>"##,
            esc(face_id),
            esc(&msg)
        );
        let opt = usvg::Options { fontdb: self.fontdb.clone(), ..Default::default() };
        let tree = usvg::Tree::from_str(&svg, &opt).expect("badge svg is valid");
        let mut pixmap = Pixmap::new((420.0 * scale) as u32, (56.0 * scale) as u32).expect("badge size");
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        pixmap
    }
}

/// Render a static, text-free SVG (the app icon) at `px` pixels wide.
/// Burn-in protection, the "pixel shift" that OLED TVs and always-on watch displays use: the clock
/// is drawn inside a transparent border of `r` pixels and moves one pixel per minute along a path
/// that visits every spot of that (2r+1)² square and then walks back. So it never jumps, and no edge
/// of the face lights the same pixels for long.
pub fn pixel_shift(minute: u64, r: i32) -> (i32, i32) {
    let n = (2 * r + 1) as u64;
    let spots = n * n;
    let k = minute % (2 * (spots - 1)).max(1);
    let k = if k < spots { k } else { 2 * (spots - 1) - k };
    let (row, col) = (k / n, k % n);
    let col = if row % 2 == 1 { n - 1 - col } else { col };
    (col as i32 - r, row as i32 - r)
}

/// `pixmap` with a transparent border of `r` pixels, drawn at `shift` from the middle.
pub fn with_border(pixmap: &Pixmap, r: i32, (dx, dy): (i32, i32)) -> Pixmap {
    let (w, h) = (pixmap.width() + 2 * r as u32, pixmap.height() + 2 * r as u32);
    let mut out = Pixmap::new(w, h).expect("clock size");
    out.draw_pixmap(r + dx, r + dy, pixmap.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    out
}

/// Scale the whole clock's opacity (premultiplied pixels, so every channel scales).
pub fn fade(pixmap: &mut Pixmap, opacity: f32) {
    let k = (opacity.clamp(0.0, 1.0) * 256.0) as u32;
    pixmap.data_mut().iter_mut().for_each(|b| *b = ((*b as u32 * k + 128) >> 8) as u8);
}

pub fn render_static(svg: &str, px: u32) -> Pixmap {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("static svg is valid");
    let s = px as f32 / tree.size().width();
    let mut pixmap = Pixmap::new(px, (tree.size().height() * s).round() as u32).expect("icon size");
    resvg::render(&tree, Transform::from_scale(s, s), &mut pixmap.as_mut());
    pixmap
}

/// The app icon as straight RGBA: (bytes, width, height).
pub fn icon_rgba(px: u32) -> (Vec<u8>, u32, u32) {
    let p = render_static(ICON_SVG, px);
    (unpremultiply(&p), p.width(), p.height())
}

/// Straight (non-premultiplied) RGBA bytes, as tray icons and window icons expect.
pub fn unpremultiply(p: &Pixmap) -> Vec<u8> {
    p.pixels()
        .iter()
        .flat_map(|c| {
            let c = c.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

pub const ICON_SVG: &str = include_str!("../assets/icon.svg");

#[cfg(test)]
mod bench {
    use super::*;
    use crate::face::Library;

    /// `cargo test --release bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn render_speed() {
        let t0 = std::time::Instant::now();
        let mut r = Renderer::new();
        println!("font db load: {:?}", t0.elapsed());
        let lib = Library::load(std::path::Path::new("does-not-exist"));
        let c = ClockCfg { seconds: true, ..ClockCfg::default() };
        for id in
            ["pill", "classic", "mono", "flip", "segment", "binary", "solar", "progress", "vibes", "weekend", "melty", "sky", "countdown"]
        {
            let face = lib.get(id);
            let now = crate::clock::now_in("");
            let tokens = crate::clock::tokens(&now, &c);
            let mut svg = String::new();
            Renderer::fill(face, &c, &tokens, &now, &mut svg).unwrap();
            let _ = r.render(face, &svg, 1.0).unwrap();
            let t = std::time::Instant::now();
            for _ in 0..50 {
                let opt = usvg::Options { fontdb: r.fontdb.clone(), ..Default::default() };
                let _tree = usvg::Tree::from_str(&svg, &opt).unwrap();
            }
            let parse = t.elapsed() / 50;
            let t = std::time::Instant::now();
            for _ in 0..50 {
                let _ = r.render(face, &svg, 1.0).unwrap();
            }
            println!("{id:8} parse {:?}  parse+render {:?}", parse, t.elapsed() / 50);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{fade, pixel_shift};
    use resvg::tiny_skia::{Color, Pixmap};

    #[test]
    fn fade_scales_every_channel() {
        let mut p = Pixmap::new(1, 1).unwrap();
        p.fill(Color::from_rgba8(255, 255, 255, 255));
        fade(&mut p, 0.25);
        assert_eq!(p.data(), &[64, 64, 64, 64]);
        fade(&mut p, 1.0);
        assert_eq!(p.data(), &[64, 64, 64, 64]);
    }

    #[test]
    fn pixel_shift_visits_every_spot_one_pixel_at_a_time() {
        let r = 3;
        let mut seen = std::collections::HashSet::new();
        let mut last = pixel_shift(0, r);
        for minute in 0..200 {
            let (x, y) = pixel_shift(minute, r);
            assert!(x.abs() <= r && y.abs() <= r);
            assert!((x - last.0).abs() + (y - last.1).abs() <= 1, "jumped at minute {minute}");
            seen.insert((x, y));
            last = (x, y);
        }
        assert_eq!(seen.len(), 49);
    }
}
