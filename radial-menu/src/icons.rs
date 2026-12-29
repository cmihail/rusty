//! Finds and loads icons as cairo surfaces: built-in stroke icons, absolute paths, and names looked
//! up in the icon theme the same way a .desktop file's Icon= is.

use gtk4::cairo::{Format, ImageSurface};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::presets::{builtin_icon, builtin_svg};

fn gtk_icon_theme() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    ["gtk-4.0", "gtk-3.0"].iter().find_map(|v| {
        let content = std::fs::read_to_string(format!("{home}/.config/{v}/settings.ini")).ok()?;
        content
            .lines()
            .find_map(|l| l.strip_prefix("gtk-icon-theme-name="))
            .map(|s| s.trim().to_string())
    })
}

const SUBDIRS: &[&str] = &[
    "scalable/apps",
    "256x256/apps",
    "256x256@2x/apps",
    "512x512/apps",
    "128x128/apps",
    "96x96/apps",
    "64x64/apps",
    "48x48@2x/apps",
    "48x48/apps",
    "32x32/apps",
    "apps/scalable",
    "apps/48",
    "scalable/actions",
    "scalable/places",
    "48x48/places",
    "scalable/devices",
    "scalable/status",
    "symbolic/apps",
    "symbolic/devices",
    "symbolic/status",
    "symbolic/legacy",
];

/// Icons rusty-de bundles because icon themes do not have them.
const BUNDLED_ICONS: &[(&str, &[u8])] = &[
    (
        "audio-headphones-muted-symbolic",
        include_bytes!("../icons/audio-headphones-muted-symbolic.svg"),
    ),
    (
        "audio-headset-muted-symbolic",
        include_bytes!("../icons/audio-headset-muted-symbolic.svg"),
    ),
    (
        "audio-headset-mic-symbolic",
        include_bytes!("../icons/audio-headset-mic-symbolic.svg"),
    ),
    (
        "audio-headset-mic-muted-symbolic",
        include_bytes!("../icons/audio-headset-mic-muted-symbolic.svg"),
    ),
    (
        "display-brightness-off-symbolic",
        include_bytes!("../icons/display-brightness-off-symbolic.svg"),
    ),
    (
        "display-brightness-low-symbolic",
        include_bytes!("../icons/display-brightness-low-symbolic.svg"),
    ),
    (
        "display-brightness-medium-symbolic",
        include_bytes!("../icons/display-brightness-medium-symbolic.svg"),
    ),
    (
        "display-brightness-high-symbolic",
        include_bytes!("../icons/display-brightness-high-symbolic.svg"),
    ),
    (
        "display-brightness-full-symbolic",
        include_bytes!("../icons/display-brightness-full-symbolic.svg"),
    ),
];

fn load_bundled(name: &str, px: i32) -> Option<ImageSurface> {
    let (_, svg) = BUNDLED_ICONS.iter().find(|(n, _)| *n == name)?;
    render_svg(svg, px)
}

pub struct IconFinder {
    base_dirs: Vec<PathBuf>,
    themes: Vec<String>,
    cache: HashMap<String, Option<PathBuf>>,
}

impl IconFinder {
    pub fn new(theme: &str) -> Self {
        let mut base_dirs = Vec::new();
        if let Ok(home) = std::env::var("HOME") {
            base_dirs.push(PathBuf::from(format!("{home}/.local/share/icons")));
            base_dirs.push(PathBuf::from(format!("{home}/.icons")));
            base_dirs.push(PathBuf::from(format!(
                "{home}/.local/share/flatpak/exports/share/icons"
            )));
        }
        if let Ok(dirs) = std::env::var("XDG_DATA_DIRS") {
            base_dirs.extend(
                dirs.split(':')
                    .filter(|d| !d.is_empty())
                    .map(|d| PathBuf::from(d).join("icons")),
            );
        }
        for d in [
            "/usr/local/share/icons",
            "/usr/share/icons",
            "/var/lib/flatpak/exports/share/icons",
        ] {
            let d = PathBuf::from(d);
            if !base_dirs.contains(&d) {
                base_dirs.push(d);
            }
        }

        let mut finder = Self {
            base_dirs,
            themes: Vec::new(),
            cache: HashMap::new(),
        };
        let theme = if theme.is_empty() {
            gtk_icon_theme().unwrap_or_default()
        } else {
            theme.to_string()
        };
        let mut seen = HashSet::new();
        for t in [theme.as_str(), "Adwaita", "hicolor"] {
            finder.add_theme(t, &mut seen);
        }
        finder
    }

    fn add_theme(&mut self, theme: &str, seen: &mut HashSet<String>) {
        if theme.is_empty() || !seen.insert(theme.to_string()) {
            return;
        }
        self.themes.push(theme.to_string());
        let parents = self.base_dirs.iter().find_map(|base| {
            let index = std::fs::read_to_string(base.join(theme).join("index.theme")).ok()?;
            index
                .lines()
                .find_map(|l| l.strip_prefix("Inherits="))
                .map(|s| {
                    s.split(',')
                        .map(|p| p.trim().to_string())
                        .collect::<Vec<_>>()
                })
        });
        for parent in parents.unwrap_or_default() {
            self.add_theme(&parent, seen);
        }
    }

    /// Path of the best file for name, preferring scalable art and then the largest size.
    pub fn find(&mut self, name: &str) -> Option<PathBuf> {
        if name.is_empty() {
            return None;
        }
        if name.starts_with('/') {
            let p = PathBuf::from(name);
            return p.exists().then_some(p);
        }
        if let Some(found) = self.cache.get(name) {
            return found.clone();
        }
        let found = self
            .themes
            .iter()
            .find_map(|theme| {
                self.base_dirs.iter().find_map(|base| {
                    let root = base.join(theme);
                    SUBDIRS.iter().find_map(|sub| {
                        ["svg", "png"].iter().find_map(|ext| {
                            let p = root.join(sub).join(format!("{name}.{ext}"));
                            p.exists().then_some(p)
                        })
                    })
                })
            })
            .or_else(|| {
                ["svg", "png"].iter().find_map(|ext| {
                    let p = PathBuf::from(format!("/usr/share/pixmaps/{name}.{ext}"));
                    p.exists().then_some(p)
                })
            });
        self.cache.insert(name.to_string(), found.clone());
        found
    }
}

/// Renders SVG data into a square px-sized surface, keeping the aspect ratio.
pub fn render_svg(data: &[u8], px: i32) -> Option<ImageSurface> {
    let tree = resvg::usvg::Tree::from_data(
        data,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .ok()?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px as u32, px as u32)?;
    let dx = (px as f32 - size.width() * scale) / 2.0;
    let dy = (px as f32 - size.height() * scale) / 2.0;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy),
        &mut pixmap.as_mut(),
    );
    // tiny-skia is premultiplied RGBA, cairo ARGB32 is premultiplied BGRA in memory.
    rgba_to_surface(pixmap.data(), px, px, px as usize * 4, true)
}

fn rgba_to_surface(
    src: &[u8],
    w: i32,
    h: i32,
    src_stride: usize,
    premultiplied: bool,
) -> Option<ImageSurface> {
    let mut surf = ImageSurface::create(Format::ARgb32, w, h).ok()?;
    let stride = surf.stride() as usize;
    {
        let mut dst = surf.data().ok()?;
        for y in 0..h as usize {
            for x in 0..w as usize {
                let s = &src[y * src_stride + x * 4..y * src_stride + x * 4 + 4];
                let a = s[3] as u32;
                let pm = |c: u8| {
                    if premultiplied {
                        c
                    } else {
                        (c as u32 * a / 255) as u8
                    }
                };
                let d = &mut dst[y * stride + x * 4..y * stride + x * 4 + 4];
                d[0] = pm(s[2]);
                d[1] = pm(s[1]);
                d[2] = pm(s[0]);
                d[3] = s[3];
            }
        }
    }
    surf.mark_dirty();
    Some(surf)
}

fn load_raster(path: &Path, px: i32) -> Option<ImageSurface> {
    let pb = gdk_pixbuf::Pixbuf::from_file_at_scale(path, px, px, true).ok()?;
    let pb = if pb.has_alpha() {
        pb
    } else {
        pb.add_alpha(false, 0, 0, 0).ok()?
    };
    let bytes = pb.read_pixel_bytes();
    rgba_to_surface(
        &bytes,
        pb.width(),
        pb.height(),
        pb.rowstride() as usize,
        false,
    )
}

pub fn load_icon_file(path: &Path, px: i32) -> Option<ImageSurface> {
    if path.extension().is_some_and(|e| e == "svg") {
        render_svg(&std::fs::read(path).ok()?, px)
    } else {
        load_raster(path, px)
    }
}

/// Paints every pixel in the rgb_hex color, keeping its alpha, as GTK does for symbolic icons.
pub fn tint(mut surf: ImageSurface, rgb_hex: &str) -> Option<ImageSurface> {
    let rgb = u32::from_str_radix(rgb_hex, 16).ok()?;
    let [_, r, g, b] = rgb.to_be_bytes();
    {
        let mut data = surf.data().ok()?;
        for px in data.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            let pm = |c: u8| (c as u32 * a / 255) as u8;
            // cairo ARGB32 is premultiplied BGRA in memory.
            px[0] = pm(b);
            px[1] = pm(g);
            px[2] = pm(r);
        }
    }
    surf.mark_dirty();
    Some(surf)
}

/// Loaded surfaces, keyed by name, pixel size and stroke color.
pub struct IconCache {
    finder: IconFinder,
    surfaces: HashMap<(String, i32, String), Option<ImageSurface>>,
}

impl IconCache {
    pub fn new(theme: &str) -> Self {
        Self {
            finder: IconFinder::new(theme),
            surfaces: HashMap::new(),
        }
    }

    /// None when nothing could be loaded; the caller then draws a fallback.
    pub fn get(&mut self, name: &str, px: i32, stroke_hex: &str) -> Option<ImageSurface> {
        let key = (name.to_string(), px, stroke_hex.to_string());
        if let Some(s) = self.surfaces.get(&key) {
            return s.clone();
        }
        let surf = if let Some(path) = builtin_icon(name) {
            render_svg(builtin_svg(path, stroke_hex).as_bytes(), px)
        } else {
            let surf = self
                .finder
                .find(name)
                .and_then(|p| load_icon_file(&p, px))
                .or_else(|| load_bundled(name, px));
            if name.ends_with("-symbolic") {
                surf.and_then(|s| tint(s, stroke_hex))
            } else {
                surf
            }
        };
        self.surfaces.insert(key, surf.clone());
        surf
    }
}
