use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use fontdue::{Font, FontSettings};

use crate::CartFace;

const SYMBOLS_TTF: &[u8] = include_bytes!("../assets/SymbolsNerdFontMono-Regular.ttf");

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Volume,
    VolumeZero,
    VolumeMuted,
    Brightness,
    BlueLight,
    FastForward,
    FastForwardLatched,
    Rewind,
    Alert,
    Charging,
    Headphones,
    HeadphonesMuted,
    Bluetooth,
    BluetoothMuted,
    Usb,
    UsbMuted,
    Camera,
    Gamepad,
    /// A download in progress (the update meter).
    Download,
}

impl Icon {
    pub const ALL: [Icon; 19] = [
        Icon::Volume,
        Icon::VolumeZero,
        Icon::VolumeMuted,
        Icon::Brightness,
        Icon::BlueLight,
        Icon::FastForward,
        Icon::FastForwardLatched,
        Icon::Rewind,
        Icon::Alert,
        Icon::Charging,
        Icon::Headphones,
        Icon::HeadphonesMuted,
        Icon::Bluetooth,
        Icon::BluetoothMuted,
        Icon::Usb,
        Icon::UsbMuted,
        Icon::Camera,
        Icon::Gamepad,
        Icon::Download,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn glyph(self) -> char {
        match self {
            Icon::Volume => '\u{f028}',
            Icon::VolumeZero => '\u{f026}',
            Icon::VolumeMuted => '\u{f075f}',
            Icon::Brightness => '\u{f185}',
            Icon::BlueLight => '\u{f186}',
            Icon::FastForward => '\u{f06d2}',
            Icon::FastForwardLatched => '\u{f0211}',
            Icon::Rewind => '\u{f04a}',
            Icon::Alert => '\u{f0026}',
            Icon::Charging => '\u{f0e7}',
            Icon::Headphones => '\u{f025}',
            Icon::HeadphonesMuted => '\u{f07ce}',
            Icon::Bluetooth | Icon::BluetoothMuted => '\u{f294}',
            Icon::Usb | Icon::UsbMuted => '\u{f287}',
            Icon::Camera => '\u{f030}',
            Icon::Gamepad => '\u{f11b}',
            Icon::Download => '\u{f019}',
        }
    }
}

const GAMEPAD_PATH: &str = r#"<path fill-rule="evenodd" d="M7 6h10c2.6 0 3.6 2.1 4.2 4.8l1.1 5c.5 2.7-1.5 4-3.3 2.2l-2.1-2H7.1L5 18c-1.8 1.8-3.8.5-3.3-2.2l1.1-5C3.4 8.1 4.4 6 7 6zM6 9v2H4v2h2v2h2v-2h2v-2H8V9zm10 1a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4zm3 3a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4z"/>"#;

/// An arrow down into an open tray, drawn like the other control icons.
const DOWNLOAD_PATH: &str = r#"<path fill="none" stroke="currentColor" stroke-width="2" d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/>"#;

pub const GLYPH_PAD_PX: u32 = 1;

pub const WARNING_INK: [u8; 3] = [0xff, 0xb8, 0x2e];

/// Flat ink and the font's original alpha ramp. Keep the shared padding without
/// expanding the silhouette or baking a contrasting colour into its edges.
pub fn coverage_face(cov: &[u8], cw: u32, ch: u32, colour: [u8; 3]) -> CartFace {
    coverage_face_with(cov, cw, ch, |_, _| colour)
}

pub fn coverage_face_with(
    cov: &[u8], cw: u32, ch: u32,
    colour_at: impl Fn(isize, isize) -> [u8; 3],
) -> CartFace {
    let (w,h)=(cw+2*GLYPH_PAD_PX,ch+2*GLYPH_PAD_PX);
    let mut rgba=vec![0;(w*h*4)as usize];
    for y in 0..ch {for x in 0..cw {
        let i=(((y+GLYPH_PAD_PX)*w+x+GLYPH_PAD_PX)*4)as usize;
        rgba[i..i+3].copy_from_slice(&colour_at(x as isize,y as isize));
        rgba[i+3]=cov[(y*cw+x)as usize];
    }}
    CartFace{rgba,w,h}
}

pub fn icon_face(icon: Icon, px: f32, colour: [u8; 3]) -> CartFace {
    if icon==Icon::Gamepad {
        let (w,h)=icon_box(px);
        let svg=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="#{:02x}{:02x}{:02x}">{GAMEPAD_PATH}</g></svg>"##,colour[0],colour[1],colour[2]);
        let mut rgba=crate::art::render_svg(&svg,w,h).expect("controller icon");
        for pixel in rgba.chunks_exact_mut(4) {pixel[..3].copy_from_slice(&colour);}
        return CartFace{rgba,w,h};
    }
    let Some(r) = raster(icon, px) else {
        return CartFace { rgba: Vec::new(), w: 0, h: 0 };
    };
    coverage_face(&r.cov, r.w, r.h, colour)
}

pub const STATUS_ICON_SIZE:u32=24;
pub const STATUS_ICON_PX:f32=21.0;
// Filled speaker and a diagonal slash, shared by the status bar and volume HUD.
const MUTED_SPEAKER: &str = r#"<path d="M3 9h3l6 6v5l-6-5H3zM12 4 8 8l4 4zM14 7.9v2.8l2.4 2.4A5 5 0 0 0 14 7.9zM14 3.2v2.1a7 7 0 0 1 4.4 9.1l1.5 1.5A9 9 0 0 0 14 3.2zM3.2 2 22 20.8 20.8 22 2 3.2z"/>"#;
/// Flat status glyphs share the floating volume pill's native glyph size.
pub fn status_icon_face(icon:Icon,ink:[u8;3])->CartFace {
    let path=match icon {
        Icon::Gamepad=>GAMEPAD_PATH,
        Icon::Bluetooth|Icon::BluetoothMuted=>r#"<path fill-rule="evenodd" d="M11 1 20 9l-5 3 5 3-9 8V14l-5 5-2-2 6-5-6-5 2-2 5 5z M14 6v4l2-2z M14 14v4l2-2z"/>"#,
        Icon::VolumeMuted|Icon::VolumeZero|Icon::Volume=>MUTED_SPEAKER,
        Icon::Headphones|Icon::HeadphonesMuted=>r#"<path d="M3 12a9 9 0 0 1 18 0v9h-6v-9h3a6 6 0 0 0-12 0h3v9H3z"/>"#,
        Icon::Usb|Icon::UsbMuted=>r#"<path d="m12 1 4 5h-3v7h4V9h-2V5h5v5h-2v4h-5v5a3 3 0 1 1-2 0v-3H6V9a2 2 0 1 1 2 0v5h3V6H8z"/>"#,
        Icon::Charging=>r#"<path d="M13 1 4 14h7l-1 9L20 9h-7z"/>"#,
        _=>return icon_face(icon,STATUS_ICON_PX,ink),
    };
    let svg=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="#{:02x}{:02x}{:02x}" transform="translate(1 1) scale(.9167)">{path}</g></svg>"##,ink[0],ink[1],ink[2]);
    let mut rgba=crate::art::render_svg(&svg,24,24).expect("status vector");
    for pixel in rgba.chunks_exact_mut(4){pixel[..3].copy_from_slice(&ink);}
    CartFace{rgba,w:24,h:24}
}

/// RetroAchievements syncing: a medal on two ribbons, a star cut out of it.
pub fn achievement_badge_face(ink: [u8; 3]) -> CartFace {
    let path = r#"<path fill-rule="evenodd" d="M5.5 1h4.5l3 6.5-3.2 2.2z M18.5 1h-4.5l-3 6.5 3.2 2.2z M12 8a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15z M12 11.3l1.06 2.74 2.94.16-2.29 1.86.76 2.84L12 17.3l-2.47 1.6.76-2.84L8 14.2l2.94-.16z"/>"#;
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="#{:02x}{:02x}{:02x}" transform="translate(1 1) scale(.9167)">{path}</g></svg>"##, ink[0], ink[1], ink[2]);
    let mut rgba = crate::art::render_svg(&svg, 24, 24).expect("badge vector");
    for pixel in rgba.chunks_exact_mut(4) { pixel[..3].copy_from_slice(&ink); }
    CartFace { rgba, w: 24, h: 24 }
}

/// Flat, antialiased control symbols with a common square box and stroke weight.
/// Floating pills provide their own surface, so these need no glyph-font halo.
pub fn control_icon_face(icon:Icon,size:u32,ink:[u8;3])->CartFace {
    let paths=match icon {
        Icon::Volume=>r#"<path d="M11 5 6 9H3v6h3l5 4Z"/><path fill="none" stroke="currentColor" stroke-width="2" d="M15 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14"/>"#,
        Icon::VolumeZero=>r#"<path d="M11 5 6 9H3v6h3l5 4Z"/>"#,
        Icon::VolumeMuted=>MUTED_SPEAKER,
        Icon::Brightness=>r#"<g fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/></g>"#,
        Icon::BlueLight=>r#"<g fill="none" stroke="currentColor" stroke-width="2"><path d="M10 14.5V5a2 2 0 0 1 4 0v9.5a4 4 0 1 1-4 0Zm2-6v9.5M17 6h2m-2 4h3"/></g><circle cx="12" cy="18" r="1.8"/>"#,
        Icon::Bluetooth|Icon::BluetoothMuted=>r#"<path fill="none" stroke="currentColor" stroke-width="2" d="m6 7 12 10-6 5V2l6 5L6 17"/>"#,
        Icon::Headphones|Icon::HeadphonesMuted=>r#"<path fill="none" stroke="currentColor" stroke-width="2" d="M4 14v-2a8 8 0 0 1 16 0v2M4 12h3v8H4Zm13 0h3v8h-3Z"/>"#,
        Icon::Download=>DOWNLOAD_PATH,
        _=>return icon_face(icon,size as f32,ink),
    };
    let svg=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g color="#{:02x}{:02x}{:02x}" fill="currentColor" stroke-linecap="round" stroke-linejoin="round">{paths}</g></svg>"##,ink[0],ink[1],ink[2]);
    let mut rgba=crate::art::render_svg(&svg,size,size).expect("control icon");
    for p in rgba.chunks_exact_mut(4){p[..3].copy_from_slice(&ink);}
    CartFace{rgba,w:size,h:size}
}

pub fn icon_box(px: f32) -> (u32, u32) {
    match raster(Icon::Volume, px) {
        Some(r) => (r.w + 2 * GLYPH_PAD_PX, r.h + 2 * GLYPH_PAD_PX),
        None => (0, 0),
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Badge {
    Link,
    LinkBroken,
}

impl Badge {
    pub fn glyph(self) -> char {
        match self {
            Badge::Link => '\u{f0339}',
            Badge::LinkBroken => '\u{f033a}',
        }
    }
}

/// Antialiased foil artwork; rendered once when textures are loaded.
pub fn star_face(scale: u32, colour: [u8; 3]) -> CartFace {
    let w = 11 * scale.max(1);
    let svg = sticker_svg(include_str!("../assets/favorite-star.svg")).replace(
        "#f6c32c",
        &format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2]),
    );
    // Average full pixel coverage before upload: GL_LINEAR only samples four
    // texels and cannot reliably minify a 4x texture's narrow sticker border.
    let hi = crate::art::render_svg(&svg, w * 4, w * 4).expect("embedded favorite star SVG");
    let rgba = prefilter_star(&hi, w);
    CartFace { rgba, w, h: w }
}

fn sticker_svg(art: &str) -> String {
    art.replace("<!-- sticker-foil -->", include_str!("../assets/sticker-foil.svg"))
}

fn prefilter_star(src: &[u8], w: u32) -> Vec<u8> {
    let mut out = vec![0; (w * w * 4) as usize];
    for y in 0..w {
        for x in 0..w {
            let mut alpha = 0u32;
            let mut colour = [0u32; 3];
            for dy in 0..4 {
                for dx in 0..4 {
                    let i = (((y * 4 + dy) * w * 4 + x * 4 + dx) * 4) as usize;
                    let a = src[i + 3] as u32;
                    alpha += a;
                    for c in 0..3 {
                        colour[c] += src[i + c] as u32 * a;
                    }
                }
            }
            let i = ((y * w + x) * 4) as usize;
            if alpha > 0 {
                for c in 0..3 {
                    out[i + c] = ((colour[c] + alpha / 2) / alpha) as u8;
                }
            }
            out[i + 3] = ((alpha + 8) / 16) as u8;
        }
    }
    // Preserve edge colour when linear filtering blends with transparent pixels.
    let pixels = out.clone();
    for y in 0..w as i32 {
        for x in 0..w as i32 {
            let i = ((y * w as i32 + x) * 4) as usize;
            if pixels[i + 3] != 0 {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (xx, yy) = (x + dx, y + dy);
                if xx < 0 || yy < 0 || xx >= w as i32 || yy >= w as i32 {
                    continue;
                }
                let j = ((yy * w as i32 + xx) * 4) as usize;
                if pixels[j + 3] > 0 {
                    out[i..i + 3].copy_from_slice(&pixels[j..j + 3]);
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod favorite_filter_tests {
    #[test]
    fn averages_coverage_without_darkening_translucent_edges() {
        let mut src = vec![0u8; 4 * 4 * 4];
        src[..4].copy_from_slice(&[240, 220, 180, 255]);
        assert_eq!(super::prefilter_star(&src, 1), vec![240, 220, 180, 16]);
        for p in src.chunks_exact_mut(4) {
            p.copy_from_slice(&[170, 130, 65, 255]);
        }
        assert_eq!(super::prefilter_star(&src, 1), vec![170, 130, 65, 255]);
    }
}

pub fn badge_face(badge: Badge, px: f32, colour: [u8; 3]) -> CartFace {
    let Some(font) = symbols_font() else {
        return CartFace {
            rgba: Vec::new(),
            w: 0,
            h: 0,
        };
    };
    let f = frame(font, px);
    let (m, cov) = font.rasterize(badge.glyph(), px);
    let x0 = m.xmin - f.left;
    let y0 = f.top - (m.ymin + m.height as i32);
    let mut out = vec![0u8; (f.w * f.h) as usize];
    for gy in 0..m.height {
        for gx in 0..m.width {
            let (dx, dy) = (x0 + gx as i32, y0 + gy as i32);
            if dx < 0 || dy < 0 || dx >= f.w as i32 || dy >= f.h as i32 {
                continue;
            }
            out[(dy as u32 * f.w + dx as u32) as usize] = cov[gy * m.width + gx];
        }
    }
    coverage_face(&out, f.w, f.h, colour)
}

struct Raster {
    cov: Vec<u8>,
    w: u32,
    h: u32,
}

type Cache = Mutex<HashMap<(Icon, u32), Arc<Raster>>>;

pub(crate) fn icon_coverage(icon: Icon, px: f32) -> Option<(Vec<u8>, u32, u32)> {
    raster(icon, px).map(|r| (r.cov.clone(), r.w, r.h))
}

fn raster(icon: Icon, px: f32) -> Option<Arc<Raster>> {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    let key = (icon, px.to_bits());
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = cache.get(&key) {
        return Some(r.clone());
    }
    let r = Arc::new(rasterise(icon, px)?);
    cache.insert(key, r.clone());
    Some(r)
}

fn rasterise(icon: Icon, px: f32) -> Option<Raster> {
    let font = symbols_font()?;
    let f = frame(font, px);
    if matches!(icon, Icon::VolumeMuted | Icon::Gamepad | Icon::Download) {
        // drawn from their own paths, in the font's shared frame
        let side=px.round().max(1.0) as u32;
        let svg=match icon {
            Icon::Download=>format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g color="white" fill="none" stroke-linecap="round" stroke-linejoin="round">{DOWNLOAD_PATH}</g></svg>"#),
            Icon::Gamepad=>format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="white">{GAMEPAD_PATH}</g></svg>"#),
            _=>format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="white">{MUTED_SPEAKER}</g></svg>"#),
        };
        let rgba=crate::art::render_svg(&svg,side,side)?;
        let mut out=Raster{cov:vec![0;(f.w*f.h)as usize],w:f.w,h:f.h};
        let (x0,y0)=((f.w-side)/2,(f.h-side)/2);
        for y in 0..side {for x in 0..side {out.cov[((y+y0)*f.w+x+x0)as usize]=rgba[((y*side+x)*4+3)as usize];}}
        return Some(out);
    }
    if matches!(icon, Icon::BluetoothMuted | Icon::HeadphonesMuted) {
        return muted_audio_raster(icon, px);
    }
    if matches!(
        icon,
        Icon::Bluetooth | Icon::BluetoothMuted | Icon::Usb | Icon::UsbMuted
    ) {
        return Some(audio_raster(icon, f.w, f.h, px));
    }

    font_raster(icon,px)
}

fn font_raster(icon:Icon,px:f32)->Option<Raster> {
    let font=symbols_font()?;
    let f=frame(font,px);
    let (m, cov) = font.rasterize(icon.glyph(), px);
    let x0 = m.xmin - f.left;
    let y0 = f.top - (m.ymin + m.height as i32);

    let mut out = vec![0u8; (f.w * f.h) as usize];
    for gy in 0..m.height {
        for gx in 0..m.width {
            let (dx, dy) = ((x0 + gx as i32) as u32, (y0 + gy as i32) as u32);
            out[(dy * f.w + dx) as usize] = cov[gy * m.width + gx];
        }
    }
    Some(Raster {
        cov: out,
        w: f.w,
        h: f.h,
    })
}

// Legacy device-list composites retain their font's separate mute mark.
// Call rasterise directly: the cache mutex is already held here.
fn muted_audio_raster(icon: Icon, px: f32) -> Option<Raster> {
    let speaker = font_raster(Icon::VolumeMuted, px)?;
    let base = rasterise(
        if icon == Icon::BluetoothMuted {
            Icon::Bluetooth
        } else {
            Icon::Headphones
        },
        px,
    )?;
    let font = symbols_font()?;
    let f = frame(font, px);
    let m = font.metrics(Icon::VolumeMuted.glyph(), px);
    // Separate font contours: speaker ends at 972/2048, X starts at 1188/2048.
    let split = (m.xmin - f.left) as u32 + (m.width as u32 * 1080 / 2048);
    let bounds = |r: &Raster, start: u32| {
        let points: Vec<_> = r
            .cov
            .iter()
            .enumerate()
            .filter(|(i, a)| **a > 0 && *i as u32 % r.w >= start)
            .map(|(i, _)| (i as u32 % r.w, i as u32 / r.w))
            .collect();
        (
            points.iter().map(|p| p.0).min().unwrap(),
            points.iter().map(|p| p.0).max().unwrap(),
            points.iter().map(|p| p.1).min().unwrap(),
            points.iter().map(|p| p.1).max().unwrap(),
        )
    };
    let (bl, br, bt, bb) = bounds(&base, 0);
    let (ml, mr, mt, mb) = bounds(&speaker, split);
    let gap = (px / 12.).round().max(1.) as u32;
    let content_w = br - bl + 1 + gap + mr - ml + 1;
    let w = base.w.max(content_w + 2);
    let mut out = Raster {
        cov: vec![0; (w * base.h) as usize],
        w,
        h: base.h,
    };
    let x0 = (w - content_w) / 2;
    let mark_y = ((bt + bb) as i32 - (mt + mb) as i32) / 2;
    for y in 0..base.h {
        for x in bl..=br {
            out.cov[(y * w + x0 + x - bl) as usize] = base.cov[(y * base.w + x) as usize];
        }
        let dy = y as i32 + mark_y;
        if dy >= 0 && dy < out.h as i32 {
            for x in ml..=mr {
                out.cov[(dy as u32 * w + x0 + br - bl + 1 + gap + x - ml) as usize] =
                    speaker.cov[(y * speaker.w + x) as usize];
            }
        }
    }
    Some(out)
}

pub(crate) fn glyph_box(icon: Icon, px: f32) -> (u32, u32) {
    raster(icon, px)
        .map(|r| (r.w + 2 * GLYPH_PAD_PX, r.h + 2 * GLYPH_PAD_PX))
        .unwrap_or((0, 0))
}

// Rasterize in a square design space with uniform scaling and round strokes.
// Supersampling avoids the gaps and horizontal bias of integer line stepping.
fn audio_raster(icon: Icon, w: u32, h: u32, px: f32) -> Raster {
    let usb = matches!(icon, Icon::Usb | Icon::UsbMuted);
    let muted = matches!(icon, Icon::BluetoothMuted | Icon::UsbMuted);
    let mut segments: Vec<((f32, f32), (f32, f32))> = if usb {
        vec![
            ((12., 20.), (12., 3.)),
            ((12., 3.), (9.5, 6.)),
            ((12., 3.), (14.5, 6.)),
            ((12., 14.), (7., 10.)),
            ((7., 10.), (7., 7.)),
            ((12., 17.), (17., 13.)),
            ((17., 13.), (17., 9.)),
            ((15.5, 7.), (18.5, 7.)),
            ((18.5, 7.), (18.5, 10.)),
            ((18.5, 10.), (15.5, 10.)),
            ((15.5, 10.), (15.5, 7.)),
        ]
    } else {
        vec![
            ((10., 3.), (10., 21.)),
            ((10., 3.), (16., 8.)),
            ((16., 8.), (6., 16.)),
            ((10., 21.), (16., 16.)),
            ((16., 16.), (6., 8.)),
        ]
    };
    if muted {
        segments.extend([((19., 17.), (23., 21.)), ((23., 17.), (19., 21.))]);
    }
    let scale = (px / 24.).min(w as f32 / 26.).min(h as f32 / 26.);
    let ox = (w as f32 - 24. * scale) / 2.;
    let oy = (h as f32 - 24. * scale) / 2.;
    let mut cov = vec![0; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut covered = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let qx = (x as f32 + (sx as f32 + 0.5) / 4. - ox) / scale;
                    let qy = (y as f32 + (sy as f32 + 0.5) / 4. - oy) / scale;
                    let stroke = segments.iter().any(|&((ax, ay), (bx, by))| {
                        let (dx, dy) = (bx - ax, by - ay);
                        let t =
                            (((qx - ax) * dx + (qy - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                        (qx - ax - t * dx).powi(2) + (qy - ay - t * dy).powi(2) <= 0.85 * 0.85
                    });
                    let dot = usb
                        && [(7., 7., 1.5), (12., 20., 1.8)]
                            .iter()
                            .any(|&(cx, cy, r)| (qx - cx).powi(2) + (qy - cy).powi(2) <= r * r);
                    covered += u32::from(stroke || dot);
                }
            }
            cov[(y * w + x) as usize] = ((covered * 255 + 8) / 16) as u8;
        }
    }
    Raster { cov, w, h }
}

struct Frame {
    w: u32,
    h: u32,
    left: i32,
    top: i32,
}

fn frame(font: &Font, px: f32) -> Frame {
    let (mut left, mut right, mut top, mut bottom) = (i32::MAX, i32::MIN, i32::MIN, i32::MAX);
    for icon in Icon::ALL {
        let m = font.metrics(icon.glyph(), px);
        left = left.min(m.xmin);
        right = right.max((m.xmin + m.width as i32).max(m.advance_width.ceil() as i32));
        top = top.max(m.ymin + m.height as i32);
        bottom = bottom.min(m.ymin);
    }
    Frame {
        w: (right - left).max(1) as u32,
        h: (top - bottom).max(1) as u32,
        left,
        top,
    }
}

pub fn warm_fonts() {
    let _ = symbols_font();
    let _ = crate::text::label_font();
}

pub(crate) fn symbols_font() -> Option<&'static Font> {
    static FONT: OnceLock<Option<Font>> = OnceLock::new();
    FONT.get_or_init(|| Font::from_bytes(SYMBOLS_TTF, FontSettings::default()).ok())
        .as_ref()
}

#[cfg(test)]
mod mute_tests {
    use super::*;
    fn ink(r: &Raster, start: u32, end: u32) -> (Vec<u8>, u32, u32) {
        let points: Vec<_> = (start..end)
            .flat_map(|x| (0..r.h).map(move |y| (x, y)))
            .filter(|&(x, y)| r.cov[(y * r.w + x) as usize] > 0)
            .collect();
        let l = points.iter().map(|p| p.0).min().unwrap();
        let rr = points.iter().map(|p| p.0).max().unwrap();
        let t = points.iter().map(|p| p.1).min().unwrap();
        let b = points.iter().map(|p| p.1).max().unwrap();
        (
            (t..=b)
                .flat_map(|y| (l..=rr).map(move |x| r.cov[(y * r.w + x) as usize]))
                .collect(),
            t,
            b,
        )
    }
    fn gap(r: &Raster) -> u32 {
        (0..r.w)
            .rev()
            .find(|&x| {
                (0..r.h).all(|y| r.cov[(y * r.w + x) as usize] == 0)
                    && (x + 1..r.w).any(|rx| (0..r.h).any(|y| r.cov[(y * r.w + rx) as usize] > 0))
            })
            .unwrap()
    }
    #[test]
    fn mute_marks_match_speaker_without_shrinking_device_symbols() {
        for px in [20., 24., 32., 40.] {
            let speaker = font_raster(Icon::VolumeMuted, px).unwrap();
            let mark = ink(&speaker, gap(&speaker) + 1, speaker.w).0;
            for (muted, base) in [
                (Icon::BluetoothMuted, Icon::Bluetooth),
                (Icon::HeadphonesMuted, Icon::Headphones),
            ] {
                let r = rasterise(muted, px).unwrap();
                let base = rasterise(base, px).unwrap();
                let split = gap(&r);
                let left = ink(&r, 0, split);
                let right = ink(&r, split + 1, r.w);
                assert_eq!(right.0, mark);
                assert_eq!(left.0, ink(&base, 0, base.w).0);
                assert!(((left.1 + left.2) as i32 - (right.1 + right.2) as i32).abs() <= 2);
            }
        }
    }
}

/// Device rows use equal ink heights, independent of each glyph's font padding.
pub fn sound_device_icon(icon: Icon, ink: [u8; 3]) -> crate::UndoFace {
    let bounds = |r: &Raster| {
        let points: Vec<_> = r
            .cov
            .iter()
            .enumerate()
            .filter(|(_, a)| **a > 0)
            .map(|(i, _)| (i as u32 % r.w, i as u32 / r.w))
            .collect();
        (
            points.iter().map(|p| p.0).min().unwrap_or(0),
            points.iter().map(|p| p.0).max().unwrap_or(0),
            points.iter().map(|p| p.1).min().unwrap_or(0),
            points.iter().map(|p| p.1).max().unwrap_or(0),
        )
    };
    let Some(reference) = raster(Icon::Headphones, 24.) else {
        return crate::UndoFace {
            rgba: vec![],
            w: 0,
            h: 0,
        };
    };
    let Some(source) = raster(icon, 96.) else {
        return crate::UndoFace {
            rgba: vec![],
            w: 0,
            h: 0,
        };
    };
    let (rl, rr, rt, rb) = bounds(&reference);
    let (l, r, t, b) = bounds(&source);
    // equal ink heights; a wide glyph (the gamepad) instead fits the headphones' width, so it
    // does not outgrow the others
    let scale = ((b - t + 1) as f32 / (rb - rt + 1) as f32)
        .max(if icon == Icon::Gamepad { (r - l + 1) as f32 / (rr - rl + 1) as f32 } else { 0. });
    let h = ((b - t + 1) as f32 / scale).round().max(1.) as u32;
    let w = ((r - l + 1) as f32 / scale).ceil() as u32;
    let mut rgba = vec![0; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut alpha = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let bx = l + ((x as f32 + (sx as f32 + 0.5) / 4.) * scale) as u32;
                    let by = t + ((y as f32 + (sy as f32 + 0.5) / 4.) * scale) as u32;
                    if bx <= r && by <= b {
                        alpha += source.cov[(by * source.w + bx) as usize] as u32;
                    }
                }
            }
            let at = ((y * w + x) * 4) as usize;
            rgba[at..at + 4].copy_from_slice(&[ink[0], ink[1], ink[2], ((alpha + 8) / 16) as u8]);
        }
    }
    crate::UndoFace { rgba, w, h }
}

pub(crate) const SMILEY_FEATURES: &str = r#"<circle cx="17" cy="17" r="4"/><circle cx="31" cy="17" r="4"/><path d="M12 26a12 12 0 0 0 24 0h-4a8 8 0 0 1-16 0z"/>"#;
pub(crate) const SMILEY_PATH: &str = r#"<path fill-rule="evenodd" d="M24 4a20 20 0 1 0 0 40 20 20 0 0 0 0-40z M17 13a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M31 13a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M12 26a12 12 0 0 0 24 0h-4a8 8 0 0 1-16 0z"/>"#;

/// Gold foil approval sticker, rendered once at four times native resolution.
pub fn kid_smiley_face() -> CartFace {
    let w = 30;
    let source = include_str!("../assets/kid-smiley.svg").replace("<!-- smiley-features -->", SMILEY_FEATURES);
    let svg = sticker_svg(&source);
    let hi = crate::art::render_svg(&svg, w * 4, w * 4).expect("embedded smiley SVG");
    CartFace {
        rgba: prefilter_star(&hi, w),
        w,
        h: w,
    }
}

/// Flat status symbol, separate from the foil approval sticker.
pub fn kid_status_face()->CartFace {
    let svg=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><g fill="#f6f4ef">{SMILEY_PATH}</g></svg>"##);
    let mut rgba=crate::art::render_svg(&svg,24,24).expect("status smiley");
    for pixel in rgba.chunks_exact_mut(4){pixel[..3].copy_from_slice(&crate::HUD_INK);}
    CartFace{rgba,w:24,h:24}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inked(face: &CartFace) -> usize {
        face.rgba.chunks_exact(4).filter(|p| p[3] > 128).count()
    }

    #[test]
    fn the_download_icon_is_its_own_drawing_at_every_size() {
        let download = control_icon_face(Icon::Download, 24, [255; 3]);
        let gamepad = control_icon_face(Icon::Gamepad, 24, [255; 3]);
        assert_eq!((download.w, download.h), (24, 24));
        assert!(inked(&download) > 40, "an arrow and a tray: {}", inked(&download));
        assert_ne!(download.rgba, gamepad.rgba, "not the controller");
        // The HUD atlas asks icon_face for every icon.
        let small = icon_face(Icon::Download, 21.0, [255; 3]);
        assert!(inked(&small) > 30);
    }
}
