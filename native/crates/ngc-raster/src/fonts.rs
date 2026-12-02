//! The machine's fonts, found as a browser's canvas finds them: by family name from the `font` string, the first
//! family that is installed, generic names (`sans-serif`, `monospace`) through the browser's usual defaults.
//!
//! The JS game draws its lettering with whatever Arial / Consolas / Liberation the machine has; so does this. No
//! font file is part of the repository.

use crate::css::{self, FontSpec};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ttf_parser::{Face, GlyphId, name_id};

/// File-name prefixes worth opening: the families the game names and what the generic names fall back to.
const WANTED: [&str; 13] = [
    "arial",
    "consola",
    "cour",
    "liberation",
    "dejavu",
    "helvet",
    "nimbus",
    "freesans",
    "freemono",
    "segoeui",
    "tahoma",
    "verdana",
    "times",
];
const SANS: [&str; 9] = [
    "arial",
    "liberation sans",
    "helvetica",
    "dejavu sans",
    "nimbus sans",
    "freesans",
    "segoe ui",
    "tahoma",
    "verdana",
];
const MONO: [&str; 6] =
    ["consolas", "liberation mono", "courier new", "dejavu sans mono", "nimbus mono ps", "freemono"];
const SERIF: [&str; 3] = ["times new roman", "liberation serif", "dejavu serif"];

struct FaceData {
    data: Arc<[u8]>,
    index: u32,
    family: String,
    bold: bool,
    italic: bool,
    file: String,
}

/// The fonts found on this machine.
#[derive(Default)]
pub struct Fonts {
    faces: Vec<FaceData>,
}

/// A line of text set in one face: where each glyph goes and the line's measures, in px.
pub(crate) struct Layout<'a> {
    pub face: Face<'a>,
    /// px per font unit
    pub scale: f64,
    /// (glyph, pen x) from the line's left edge
    pub glyphs: Vec<(GlyphId, f64)>,
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    /// The em box above and below the baseline, as Blink's `NormalizedTypoAscentAndDescent`: the OS/2 typographic
    /// ascender and descender (the line metrics if the font has none) scaled so that together they are one em.
    pub em_ascent: f64,
    pub em_descent: f64,
    /// bold was asked for and the family has no bold face
    pub fake_bold: bool,
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, out);
            }
            continue;
        }
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
        let font_file = name.ends_with(".ttf") || name.ends_with(".otf") || name.ends_with(".ttc");
        if font_file && WANTED.iter().any(|w| name.starts_with(w)) {
            out.push(p);
        }
    }
}

impl Fonts {
    /// The fonts in the system's font folders (and `NGC_FONT_DIR` if set). On WSL the Windows folder counts.
    pub fn system() -> Fonts {
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Ok(d) = std::env::var("NGC_FONT_DIR") {
            dirs.push(d.into());
        }
        if cfg!(windows) {
            let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            dirs.push(Path::new(&win).join("Fonts"));
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                dirs.push(Path::new(&local).join("Microsoft").join("Windows").join("Fonts"));
            }
        } else {
            dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts", "/mnt/c/Windows/Fonts"].map(PathBuf::from));
            if let Ok(home) = std::env::var("HOME") {
                dirs.push(Path::new(&home).join(".fonts"));
                dirs.push(Path::new(&home).join(".local/share/fonts"));
            }
        }
        Fonts::from_dirs(&dirs)
    }

    /// The fonts in these folders (searched four levels deep).
    pub fn from_dirs(dirs: &[PathBuf]) -> Fonts {
        let mut files = Vec::new();
        for d in dirs {
            walk(d, 4, &mut files);
        }
        files.sort();
        let mut faces = Vec::new();
        for f in files {
            let Ok(bytes) = std::fs::read(&f) else { continue };
            let data: Arc<[u8]> = bytes.into();
            let n = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
            for index in 0..n {
                let Ok(face) = Face::parse(&data, index) else { continue };
                let name = |id: u16| {
                    face.names().into_iter().filter(|n| n.name_id == id && n.is_unicode()).find_map(|n| n.to_string())
                };
                // the family a browser matches on: the legacy family name ("Arial"), not the typographic one
                let Some(family) = name(name_id::FAMILY).or_else(|| name(name_id::TYPOGRAPHIC_FAMILY)) else {
                    continue;
                };
                faces.push(FaceData {
                    data: data.clone(),
                    index,
                    family: family.to_ascii_lowercase(),
                    bold: face.is_bold(),
                    italic: face.is_italic(),
                    file: f.display().to_string(),
                });
            }
        }
        Fonts { faces }
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    /// The families found, sorted.
    pub fn families(&self) -> Vec<String> {
        let mut v: Vec<String> = self.faces.iter().map(|f| f.family.clone()).collect();
        v.sort();
        v.dedup();
        v
    }

    /// The face a `font` string gets: (family, file), for reports.
    pub fn resolve(&self, font: &str) -> Option<(String, String)> {
        let spec = css::font(font)?;
        self.pick(&spec).map(|(f, _)| (f.family.clone(), f.file.clone()))
    }

    /// The first installed family of the list, generic names through their defaults; within it the face nearest
    /// the asked weight and slant. The flag says bold was asked and is missing.
    fn pick(&self, spec: &FontSpec) -> Option<(&FaceData, bool)> {
        let mut names: Vec<&str> = Vec::new();
        for f in &spec.families {
            match f.as_str() {
                "sans-serif" | "system-ui" | "ui-sans-serif" => names.extend(SANS),
                "monospace" | "ui-monospace" => names.extend(MONO),
                "serif" => names.extend(SERIF),
                other => names.push(other),
            }
        }
        names.extend(SANS); // a list with nothing installed still draws, as a browser's last resort does
        for n in names {
            let best = self
                .faces
                .iter()
                .filter(|f| f.family == n)
                .min_by_key(|f| (f.bold != spec.bold) as u8 * 2 + (f.italic != spec.italic) as u8);
            if let Some(f) = best {
                return Some((f, spec.bold && !f.bold));
            }
        }
        self.faces.first().map(|f| (f, spec.bold && !f.bold))
    }

    /// One line of text in the font a spec asks for: glyphs along the baseline with the font's own pair kerning
    /// (the `kern` table; no shaping engine: the game's lettering is unaccented Latin and digits).
    pub(crate) fn layout(&self, spec: &FontSpec, text: &str) -> Option<Layout<'_>> {
        let (fd, fake_bold) = self.pick(spec)?;
        let face = Face::parse(&fd.data, fd.index).ok()?;
        let scale = spec.size / face.units_per_em() as f64;
        let kern: Vec<_> = face
            .tables()
            .kern
            .map(|k| k.subtables.into_iter().filter(|s| s.horizontal && !s.variable && !s.has_state_machine).collect())
            .unwrap_or_default();
        let mut glyphs = Vec::new();
        let mut x = 0.0;
        let mut prev: Option<GlyphId> = None;
        for ch in text.chars() {
            let g = face.glyph_index(ch).unwrap_or(GlyphId(0));
            if let Some(p) = prev {
                let k: i32 = kern.iter().filter_map(|s| s.glyphs_kerning(p, g)).map(i32::from).sum();
                x += k as f64 * scale;
            }
            glyphs.push((g, x));
            x += face.glyph_hor_advance(g).unwrap_or(0) as f64 * scale;
            prev = Some(g);
        }
        let (ascent, descent) = (face.ascender() as f64 * scale, -(face.descender() as f64) * scale);
        let typo = match (face.typographic_ascender(), face.typographic_descender()) {
            (Some(a), Some(d)) if a > 0 && (a as f64 - d as f64) > 0.0 && d <= 0 => (a as f64, -(d as f64)),
            _ => (ascent, descent),
        };
        let em_ascent = typo.0 * spec.size / (typo.0 + typo.1);
        let em_descent = spec.size - em_ascent;
        Some(Layout { face, scale, glyphs, width: x, ascent, descent, em_ascent, em_descent, fake_bold })
    }

    /// `measureText(text).width` for a `font` string, in px (0 when nothing can be drawn).
    pub fn measure(&self, font: &str, text: &str) -> f64 {
        let spec = css::font(font).unwrap_or_default();
        self.layout(&spec, text).map_or(0.0, |l| l.width)
    }
}
