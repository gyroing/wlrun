//! رندر ترمینالی پرسرعت با پشتیبانی از Octant (2x4)، Sextant (2x3) و Braille (2x4)
//! شامل حالت سریع O(N) بدون تقسیم (RECIP)، حالت دقیق (--exact)،
//! خروجی TrueColor / 256 / 16 و حالت Mono با الگوریتم دقیق C99 (octant1bit.c)

pub const EMPTY_CHAR: u32 = 0x20;
pub const MONO_PREFIX: &[u8] = b"\x1B[38;2;255;241;204;48;2;7;59;99m";

const DITHER_AMP: f32 = 20.0;
const LINE_MIN_RESPONSE: f64 = 12.0;
const LIGHT_LINE_MIN_RESPONSE: f64 = 24.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    Octant,
    Sextant,
    Braille,
}

impl RenderMode {
    pub fn cell_h(self) -> i32 {
        match self {
            RenderMode::Octant | RenderMode::Braille => 4,
            RenderMode::Sextant => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RenderMode::Octant => "octant",
            RenderMode::Sextant => "sextant",
            RenderMode::Braille => "braille",
        }
    }
}

pub fn parse_render_mode(s: &str) -> Option<RenderMode> {
    match s.to_ascii_lowercase().as_str() {
        "octant" | "oct" | "2x4" => Some(RenderMode::Octant),
        "sextant" | "sexant" | "sex" | "2x3" => Some(RenderMode::Sextant),
        "braille" | "brail" | "br" => Some(RenderMode::Braille),
        _ => None,
    }
}

const fn build_octant_table() -> [u32; 256] {
    const SPECIAL_MASKS: [u8; 26] = [
        0x00, 0x01, 0x02, 0x03, 0x05, 0x0A, 0x0F,
        0x14, 0x28, 0x3F, 0x40, 0x50, 0x55,
        0x5A, 0x5F, 0x80, 0xA0, 0xA5, 0xAA,
        0xAF, 0xC0, 0xF0, 0xF5, 0xFA, 0xFC, 0xFF,
    ];

    let mut table = [0u32; 256];
    let mut mask = 0usize;

    while mask < 256 {
        table[mask] = match mask as u8 {
            0x00 => 0x0020,
            0x01 => 0x1CEA8,
            0x02 => 0x1CEAB,
            0x03 => 0x1FB82,
            0x05 => 0x2598,
            0x0A => 0x259D,
            0x0F => 0x2580,
            0x14 => 0x1FBE6,
            0x28 => 0x1FBE7,
            0x3F => 0x1FB85,
            0x40 => 0x1CEA3,
            0x50 => 0x2596,
            0x55 => 0x258C,
            0x5A => 0x259E,
            0x5F => 0x259B,
            0x80 => 0x1CEA0,
            0xA0 => 0x2597,
            0xA5 => 0x259A,
            0xAA => 0x2590,
            0xAF => 0x259C,
            0xC0 => 0x2582,
            0xF0 => 0x2584,
            0xF5 => 0x2599,
            0xFA => 0x259F,
            0xFC => 0x2586,
            0xFF => 0x2588,
            _ => {
                let mut skipped = 0usize;
                let mut i = 0usize;

                while i < SPECIAL_MASKS.len() {
                    if SPECIAL_MASKS[i] < mask as u8 {
                        skipped += 1;
                    }
                    i += 1;
                }

                0x1CD00 + (mask - skipped) as u32
            }
        };

        mask += 1;
    }

    table
}

pub const OCTANT_TABLE: [u32; 256] = build_octant_table();

pub const SEXTANT_TABLE: [u32; 64] = [
    0x20, 0x1FB00, 0x1FB01, 0x1FB02, 0x1FB03, 0x1FB04, 0x1FB05, 0x1FB06,
    0x1FB07, 0x1FB08, 0x1FB09, 0x1FB0A, 0x1FB0B, 0x1FB0C, 0x1FB0D, 0x1FB0E,
    0x1FB0F, 0x1FB10, 0x1FB11, 0x1FB12, 0x1FB13, 0x258C, 0x1FB14, 0x1FB15,
    0x1FB16, 0x1FB17, 0x1FB18, 0x1FB19, 0x1FB1A, 0x1FB1B, 0x1FB1C, 0x1FB1D,
    0x1FB1E, 0x1FB1F, 0x1FB20, 0x1FB21, 0x1FB22, 0x1FB23, 0x1FB24, 0x1FB25,
    0x1FB26, 0x1FB27, 0x2590, 0x1FB28, 0x1FB29, 0x1FB2A, 0x1FB2B, 0x1FB2C,
    0x1FB2D, 0x1FB2E, 0x1FB2F, 0x1FB30, 0x1FB31, 0x1FB32, 0x1FB33, 0x1FB34,
    0x1FB35, 0x1FB36, 0x1FB37, 0x1FB38, 0x1FB39, 0x1FB3A, 0x1FB3B, 0x2588,
];

const fn build_bayer8() -> [[u8; 8]; 8] {
    let mut m = [[0u8; 8]; 8];
    let mut size = 1usize;
    while size < 8 {
        let mut y = 0usize;
        while y < size {
            let mut x = 0usize;
            while x < size {
                let v = m[y][x];
                m[y][x] = 4 * v;
                m[y][x + size] = 4 * v + 2;
                m[y + size][x] = 4 * v + 3;
                m[y + size][x + size] = 4 * v + 1;
                x += 1;
            }
            y += 1;
        }
        size *= 2;
    }
    m
}

const BAYER8: [[u8; 8]; 8] = build_bayer8();

#[inline]
pub fn mask_to_octant(mask: u8) -> u32 {
    OCTANT_TABLE[mask as usize]
}

#[inline]
pub fn mask_to_sextant(mask: u8) -> u32 {
    SEXTANT_TABLE[(mask & 0x3F) as usize]
}

#[inline]
pub fn mask_to_braille(mask: u8) -> u32 {
    if mask == 0 {
        return EMPTY_CHAR;
    }
    let b = (mask & 0x01)
        | ((mask & 0x02) << 2)
        | ((mask & 0x04) >> 1)
        | ((mask & 0x08) << 1)
        | ((mask & 0x10) >> 2)
        | (mask & 0x20)
        | (mask & 0x40)
        | (mask & 0x80);
    0x2800 + b as u32
}

#[inline]
fn mask_to_glyph(mode: RenderMode, mask: u8) -> u32 {
    match mode {
        RenderMode::Octant => mask_to_octant(mask),
        RenderMode::Sextant => mask_to_sextant(mask),
        RenderMode::Braille => mask_to_braille(mask),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ColorBackend {
    TrueColor,
    Color256,
    Color16,
    Mono,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveColor {
    None,
    Rgb(u8, u8, u8),
    Ansi256(u8),
    Ansi16(u8),
}

pub fn parse_color_backend(s: &str) -> Option<ColorBackend> {
    match s.to_ascii_lowercase().as_str() {
        "true" | "truecolor" | "24bit" | "rgb" => Some(ColorBackend::TrueColor),
        "256" => Some(ColorBackend::Color256),
        "16" => Some(ColorBackend::Color16),
        "mono" | "1" | "1bit" => Some(ColorBackend::Mono),
        _ => None,
    }
}

pub fn detect_color_backend() -> ColorBackend {
    if let Ok(v) = std::env::var("WLRUN_COLOR") {
        if let Some(b) = parse_color_backend(&v) {
            return b;
        }
    }
    if let Ok(ct) = std::env::var("COLORTERM") {
        let ct = ct.to_ascii_lowercase();
        if ct.contains("truecolor") || ct.contains("24bit") {
            return ColorBackend::TrueColor;
        }
    }
    if std::env::var_os("TERMUX_VERSION").is_some()
        || std::env::var_os("KITTY_WINDOW_ID").is_some()
        || std::env::var_os("WT_SESSION").is_some()
    {
        return ColorBackend::TrueColor;
    }
    if let Ok(term) = std::env::var("TERM") {
        let t = term.to_ascii_lowercase();
        if t == "linux" || t == "vt100" || t == "dumb" {
            return ColorBackend::Color16;
        }
    }
    ColorBackend::TrueColor
}

#[inline]
pub fn write_usize(out: &mut Vec<u8>, mut n: usize) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[i..]);
}

const U8_LUT: [[u8; 4]; 256] = {
    let mut t = [[0u8; 4]; 256];
    let mut i = 0usize;
    while i < 256 {
        if i >= 100 {
            t[i] = [
                3,
                b'0' + (i / 100) as u8,
                b'0' + ((i / 10) % 10) as u8,
                b'0' + (i % 10) as u8,
            ];
        } else if i >= 10 {
            t[i] = [2, b'0' + (i / 10) as u8, b'0' + (i % 10) as u8, 0];
        } else {
            t[i] = [1, b'0' + i as u8, 0, 0];
        }
        i += 1;
    }
    t
};

#[inline(always)]
fn write_u8(out: &mut Vec<u8>, n: u8) {
    let e = U8_LUT[n as usize];
    out.extend_from_slice(&e[1..1 + e[0] as usize]);
}

#[inline]
fn rgb_to_ansi256(r: u8, g: u8, b: u8) -> u8 {
    if r == g && g == b {
        if r < 8 {
            return 16;
        }
        if r > 248 {
            return 231;
        }
        return 232 + (((r as u16 - 8) * 24) / 247) as u8;
    }
    let ri = ((r as u16 * 5 + 127) / 255) as u8;
    let gi = ((g as u16 * 5 + 127) / 255) as u8;
    let bi = ((b as u16 * 5 + 127) / 255) as u8;
    16 + 36 * ri + 6 * gi + bi
}

#[inline]
fn rgb_to_ansi16(r: u8, g: u8, b: u8) -> u8 {
    const PAL: [[u8; 3]; 16] = [
        [0, 0, 0], [170, 0, 0], [0, 170, 0], [170, 85, 0],
        [0, 0, 170], [170, 0, 170], [0, 170, 170], [170, 170, 170],
        [85, 85, 85], [255, 85, 85], [85, 255, 85], [255, 255, 85],
        [85, 85, 255], [255, 85, 255], [85, 255, 255], [255, 255, 255],
    ];
    let mut best = 0u8;
    let mut best_d = u32::MAX;
    for (idx, p) in PAL.iter().enumerate() {
        let dr = r as i32 - p[0] as i32;
        let dg = g as i32 - p[1] as i32;
        let db = b as i32 - p[2] as i32;
        let d = (dr * dr + dg * dg + db * db) as u32;
        if d < best_d {
            best_d = d;
            best = idx as u8;
        }
    }
    best
}

#[inline]
pub fn apply_color(
    out: &mut Vec<u8>,
    backend: ColorBackend,
    last: &mut ActiveColor,
    r: u8,
    g: u8,
    b: u8,
    is_bg: bool,
    tol: u8,
) {
    match backend {
        ColorBackend::Mono => {
            if *last == ActiveColor::Rgb(255, 241, 204) {
                return;
            }
            *last = ActiveColor::Rgb(255, 241, 204);
            out.extend_from_slice(MONO_PREFIX);
        }
        ColorBackend::TrueColor => {
            if let ActiveColor::Rgb(lr, lg, lb) = *last {
                if lr.abs_diff(r) <= tol && lg.abs_diff(g) <= tol && lb.abs_diff(b) <= tol {
                    return;
                }
            }
            *last = ActiveColor::Rgb(r, g, b);
            out.extend_from_slice(if is_bg { b"\x1B[48;2;" } else { b"\x1B[38;2;" });
            write_u8(out, r);
            out.push(b';');
            write_u8(out, g);
            out.push(b';');
            write_u8(out, b);
            out.push(b'm');
        }
        ColorBackend::Color256 => {
            let idx = rgb_to_ansi256(r, g, b);
            if *last == ActiveColor::Ansi256(idx) {
                return;
            }
            *last = ActiveColor::Ansi256(idx);
            out.extend_from_slice(if is_bg { b"\x1B[48;5;" } else { b"\x1B[38;5;" });
            write_u8(out, idx);
            out.push(b'm');
        }
        ColorBackend::Color16 => {
            let idx = rgb_to_ansi16(r, g, b);
            if *last == ActiveColor::Ansi16(idx) {
                return;
            }
            *last = ActiveColor::Ansi16(idx);
            let code = if is_bg {
                if idx < 8 { 40 + idx } else { 100 + (idx - 8) }
            } else if idx < 8 {
                30 + idx
            } else {
                90 + (idx - 8)
            };
            out.extend_from_slice(b"\x1B[");
            write_u8(out, code);
            out.push(b'm');
        }
    }
}

#[inline]
pub fn apply_colors_pair(
    out: &mut Vec<u8>,
    backend: ColorBackend,
    last_fg: &mut ActiveColor,
    last_bg: &mut ActiveColor,
    fg: (u8, u8, u8),
    bg: (u8, u8, u8),
    need_fg: bool,
    tol: u8,
) {
    match backend {
        ColorBackend::Mono => {
            if *last_fg != ActiveColor::Rgb(255, 241, 204) {
                *last_fg = ActiveColor::Rgb(255, 241, 204);
                *last_bg = ActiveColor::Rgb(7, 59, 99);
                out.extend_from_slice(MONO_PREFIX);
            }
        }
        ColorBackend::TrueColor => {
            let fg_chg = need_fg
                && !matches!(
                    *last_fg,
                    ActiveColor::Rgb(lr, lg, lb)
                        if lr.abs_diff(fg.0) <= tol
                            && lg.abs_diff(fg.1) <= tol
                            && lb.abs_diff(fg.2) <= tol
                );
            let bg_chg = !matches!(
                *last_bg,
                ActiveColor::Rgb(lr, lg, lb)
                    if lr.abs_diff(bg.0) <= tol
                        && lg.abs_diff(bg.1) <= tol
                        && lb.abs_diff(bg.2) <= tol
            );
            if !fg_chg && !bg_chg {
                return;
            }
            out.extend_from_slice(b"\x1B[");
            if fg_chg {
                *last_fg = ActiveColor::Rgb(fg.0, fg.1, fg.2);
                out.extend_from_slice(b"38;2;");
                write_u8(out, fg.0);
                out.push(b';');
                write_u8(out, fg.1);
                out.push(b';');
                write_u8(out, fg.2);
                if bg_chg {
                    out.push(b';');
                }
            }
            if bg_chg {
                *last_bg = ActiveColor::Rgb(bg.0, bg.1, bg.2);
                out.extend_from_slice(b"48;2;");
                write_u8(out, bg.0);
                out.push(b';');
                write_u8(out, bg.1);
                out.push(b';');
                write_u8(out, bg.2);
            }
            out.push(b'm');
        }
        ColorBackend::Color256 => {
            let fi = if need_fg { rgb_to_ansi256(fg.0, fg.1, fg.2) } else { 0 };
            let bi = rgb_to_ansi256(bg.0, bg.1, bg.2);
            let fg_chg = need_fg && *last_fg != ActiveColor::Ansi256(fi);
            let bg_chg = *last_bg != ActiveColor::Ansi256(bi);
            if !fg_chg && !bg_chg {
                return;
            }
            out.extend_from_slice(b"\x1B[");
            if fg_chg {
                *last_fg = ActiveColor::Ansi256(fi);
                out.extend_from_slice(b"38;5;");
                write_u8(out, fi);
                if bg_chg {
                    out.push(b';');
                }
            }
            if bg_chg {
                *last_bg = ActiveColor::Ansi256(bi);
                out.extend_from_slice(b"48;5;");
                write_u8(out, bi);
            }
            out.push(b'm');
        }
        ColorBackend::Color16 => {
            let fi = if need_fg { rgb_to_ansi16(fg.0, fg.1, fg.2) } else { 0 };
            let bi = rgb_to_ansi16(bg.0, bg.1, bg.2);
            let fg_chg = need_fg && *last_fg != ActiveColor::Ansi16(fi);
            let bg_chg = *last_bg != ActiveColor::Ansi16(bi);
            if !fg_chg && !bg_chg {
                return;
            }
            out.extend_from_slice(b"\x1B[");
            if fg_chg {
                *last_fg = ActiveColor::Ansi16(fi);
                let fc = if fi < 8 { 30 + fi } else { 90 + (fi - 8) };
                write_u8(out, fc);
                if bg_chg {
                    out.push(b';');
                }
            }
            if bg_chg {
                *last_bg = ActiveColor::Ansi16(bi);
                let bc = if bi < 8 { 40 + bi } else { 100 + (bi - 8) };
                write_u8(out, bc);
            }
            out.push(b'm');
        }
    }
}

#[inline]
fn cluster_fast_n(px: &[[u8; 3]], n: usize) -> (u8, (u8, u8, u8), (u8, u8, u8)) {
    const RECIP: [u32; 9] = [0, 65536, 32768, 21846, 16384, 13108, 10923, 9363, 8192];
    let p0 = px[0];
    let (mut min_r, mut max_r) = (p0[0], p0[0]);
    let (mut min_g, mut max_g) = (p0[1], p0[1]);
    let (mut min_b, mut max_b) = (p0[2], p0[2]);

    for &p in &px[1..n] {
        if p[0] < min_r { min_r = p[0]; } else if p[0] > max_r { max_r = p[0]; }
        if p[1] < min_g { min_g = p[1]; } else if p[1] > max_g { max_g = p[1]; }
        if p[2] < min_b { min_b = p[2]; } else if p[2] > max_b { max_b = p[2]; }
    }

    let dr = max_r - min_r;
    let dg = max_g - min_g;
    let db = max_b - min_b;
    if dr <= 6 && dg <= 6 && db <= 6 {
        let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
        for &p in &px[..n] {
            sr += p[0] as u32;
            sg += p[1] as u32;
            sb += p[2] as u32;
        }
        let half = (n as u32) >> 1;
        let rc = RECIP[n];
        let c = (
            (((sr + half) * rc) >> 16) as u8,
            (((sg + half) * rc) >> 16) as u8,
            (((sb + half) * rc) >> 16) as u8,
        );
        return (0, c, c);
    }

    let axis = if dg >= dr && dg >= db { 1 } else if dr >= db { 0 } else { 2 };
    let mid = match axis {
        0 => (min_r as u16 + max_r as u16) >> 1,
        1 => (min_g as u16 + max_g as u16) >> 1,
        _ => (min_b as u16 + max_b as u16) >> 1,
    } as u8;

    let (mut r1, mut g1, mut b1, mut n1) = (0u32, 0u32, 0u32, 0usize);
    let (mut r2, mut g2, mut b2, mut n2) = (0u32, 0u32, 0u32, 0usize);
    let mut mask = 0u8;

    for (k, &p) in px[..n].iter().enumerate() {
        if p[axis] > mid {
            mask |= 1u8 << k;
            r1 += p[0] as u32; g1 += p[1] as u32; b1 += p[2] as u32; n1 += 1;
        } else {
            r2 += p[0] as u32; g2 += p[1] as u32; b2 += p[2] as u32; n2 += 1;
        }
    }
    if n1 == 0 || n2 == 0 {
        let c = (p0[0], p0[1], p0[2]);
        return (0, c, c);
    }

    let rc1 = RECIP[n1];
    let h1 = (n1 as u32) >> 1;
    let fg = (
        (((r1 + h1) * rc1) >> 16) as u8,
        (((g1 + h1) * rc1) >> 16) as u8,
        (((b1 + h1) * rc1) >> 16) as u8,
    );
    let rc2 = RECIP[n2];
    let h2 = (n2 as u32) >> 1;
    let bg = (
        (((r2 + h2) * rc2) >> 16) as u8,
        (((g2 + h2) * rc2) >> 16) as u8,
        (((b2 + h2) * rc2) >> 16) as u8,
    );
    if fg == bg {
        return (0, bg, bg);
    }
    (mask, fg, bg)
}

#[inline]
pub fn cluster_octant_fast(px: &[[u8; 3]; 8]) -> (u8, (u8, u8, u8), (u8, u8, u8)) {
    let (mask, fg, bg) = cluster_fast_n(px, 8);
    if matches!(mask, 0x01 | 0x02 | 0x14 | 0x28 | 0x40 | 0x80) {
        return (!mask, bg, fg);
    }
    (mask, fg, bg)
}

#[inline]
pub fn cluster_sextant_fast(px: &[[u8; 3]; 6]) -> (u8, (u8, u8, u8), (u8, u8, u8)) {
    cluster_fast_n(px, 6)
}

#[inline]
pub fn cluster_braille_fast(px: &[[u8; 3]; 8]) -> (u8, (u8, u8, u8), (u8, u8, u8)) {
    let (mask, fg, bg) = cluster_fast_n(px, 8);
    if mask.count_ones() > 4 {
        return (!mask, bg, fg);
    }
    (mask, fg, bg)
}

#[inline]
pub fn cluster_braille_exact(px: &[[u8; 3]; 8]) -> (u8, (u8, u8, u8), (u8, u8, u8)) {
    let (mask, fg, bg) = cluster_octant_exact(px);
    if mask.count_ones() > 4 {
        return (!mask, bg, fg);
    }
    (mask, fg, bg)
}

#[inline]
pub fn cluster_octant_exact(px: &[[u8; 3]; 8]) -> (u8, (u8, u8, u8), (u8, u8, u8)) {
    const INV420: [u64; 8] = [0, 420, 210, 140, 105, 84, 70, 60];
    let p0 = px[0];
    let mut flat = true;
    let (mut tot_r, mut tot_g, mut tot_b) = (0u64, 0u64, 0u64);
    for p in px {
        if *p != p0 { flat = false; }
        tot_r += p[0] as u64; tot_g += p[1] as u64; tot_b += p[2] as u64;
    }
    if flat {
        let c = (p0[0], p0[1], p0[2]);
        return (0, c, c);
    }

    let (mut best_mask, mut best_score, mut best_s1, mut best_n1) = (0u8, 0u64, (0u64, 0u64, 0u64), 1u64);
    for mask in 1u8..=127u8 {
        let (mut r1, mut g1, mut b1, mut n1) = (0u64, 0u64, 0u64, 0usize);
        let mut m = mask;
        while m != 0 {
            let k = m.trailing_zeros() as usize;
            let p = px[k];
            r1 += p[0] as u64; g1 += p[1] as u64; b1 += p[2] as u64; n1 += 1;
            m &= m - 1;
        }
        let n2 = 8 - n1;
        let (r2, g2, b2) = (tot_r - r1, tot_g - g1, tot_b - b1);
        let score = (r1 * r1 + g1 * g1 + b1 * b1) * INV420[n1] + (r2 * r2 + g2 * g2 + b2 * b2) * INV420[n2];
        if score > best_score {
            best_score = score; best_mask = mask; best_s1 = (r1, g1, b1); best_n1 = n1 as u64;
        }
    }
    let n2 = 8 - best_n1;
    let fg = (((best_s1.0 + best_n1 / 2) / best_n1) as u8, ((best_s1.1 + best_n1 / 2) / best_n1) as u8, ((best_s1.2 + best_n1 / 2) / best_n1) as u8);
    let bg = ((((tot_r - best_s1.0) + n2 / 2) / n2) as u8, (((tot_g - best_s1.1) + n2 / 2) / n2) as u8, (((tot_b - best_s1.2) + n2 / 2) / n2) as u8);
    if fg == bg { return (0, bg, bg); }
    if matches!(best_mask, 0x01 | 0x02 | 0x14 | 0x28 | 0x40 | 0x80) {
        return (!best_mask, bg, fg);
    }
    (best_mask, fg, bg)
}

#[inline]
pub fn cluster_sextant_exact(px: &[[u8; 3]; 6]) -> (u8, (u8, u8, u8), (u8, u8, u8)) {
    const INV60: [u64; 6] = [0, 60, 30, 20, 15, 12];
    let p0 = px[0];
    let mut flat = true;
    let (mut tot_r, mut tot_g, mut tot_b) = (0u64, 0u64, 0u64);
    for p in px {
        if *p != p0 { flat = false; }
        tot_r += p[0] as u64; tot_g += p[1] as u64; tot_b += p[2] as u64;
    }
    if flat {
        let c = (p0[0], p0[1], p0[2]);
        return (0, c, c);
    }

    let (mut best_mask, mut best_score, mut best_s1, mut best_n1) = (0u8, 0u64, (0u64, 0u64, 0u64), 1u64);
    for mask in 1u8..=31u8 {
        let (mut r1, mut g1, mut b1, mut n1) = (0u64, 0u64, 0u64, 0usize);
        let mut m = mask;
        while m != 0 {
            let k = m.trailing_zeros() as usize;
            let p = px[k];
            r1 += p[0] as u64; g1 += p[1] as u64; b1 += p[2] as u64; n1 += 1;
            m &= m - 1;
        }
        let n2 = 6 - n1;
        let (r2, g2, b2) = (tot_r - r1, tot_g - g1, tot_b - b1);
        let score = (r1 * r1 + g1 * g1 + b1 * b1) * INV60[n1] + (r2 * r2 + g2 * g2 + b2 * b2) * INV60[n2];
        if score > best_score {
            best_score = score; best_mask = mask; best_s1 = (r1, g1, b1); best_n1 = n1 as u64;
        }
    }
    let n2 = 6 - best_n1;
    let fg = (((best_s1.0 + best_n1 / 2) / best_n1) as u8, ((best_s1.1 + best_n1 / 2) / best_n1) as u8, ((best_s1.2 + best_n1 / 2) / best_n1) as u8);
    let bg = ((((tot_r - best_s1.0) + n2 / 2) / n2) as u8, (((tot_g - best_s1.1) + n2 / 2) / n2) as u8, (((tot_b - best_s1.2) + n2 / 2) / n2) as u8);
    if fg == bg { return (0, bg, bg); }
    (best_mask, fg, bg)
}

/* ---------------------------------------------------------------------------
 * موتور مونو ۱ بیتی دقیقاً مطابق با الگوریتم C99 (`octant1bit.c`)
 * فقط زمانی اجرا می‌شود که `--color mono` فعال باشد؛ حالت‌های رنگی بدون تغییر و حداکثر سرعت باقی می‌مانند.
 * --------------------------------------------------------------------------- */

fn percentile_u8(bytes: &[u8], p: f64) -> u8 {
    let mut hist = [0usize; 256];
    for &b in bytes {
        hist[b as usize] += 1;
    }
    let target = (((bytes.len() as f64) * p / 100.0).ceil() as usize).max(1);
    let mut acc = 0usize;
    for v in 0..256 {
        acc += hist[v];
        if acc >= target {
            return v as u8;
        }
    }
    255
}

fn clahe_8x8_into(src: &[u8], w: usize, h: usize, clip_limit: f32, out: &mut Vec<u8>) {
    const TILES_X: usize = 8;
    const TILES_Y: usize = 8;
    let mut cdfs = [[0u8; 256]; TILES_X * TILES_Y];

    for ty in 0..TILES_Y {
        let y0 = ty * h / TILES_Y;
        let y1 = (((ty + 1) * h / TILES_Y).max(y0 + 1)).min(h);
        for tx in 0..TILES_X {
            let x0 = tx * w / TILES_X;
            let x1 = (((tx + 1) * w / TILES_X).max(x0 + 1)).min(w);

            let mut hist = [0u32; 256];
            let area = ((x1 - x0) * (y1 - y0)) as u32;
            for y in y0..y1 {
                let row = y * w;
                for x in x0..x1 {
                    hist[src[row + x] as usize] += 1;
                }
            }

            let limit = ((clip_limit * area as f32 / 256.0).round() as u32).max(1);
            let mut excess = 0u32;
            for hv in &mut hist {
                if *hv > limit {
                    excess += *hv - limit;
                    *hv = limit;
                }
            }
            let redist = excess / 256;
            let rem = (excess % 256) as usize;
            for i in 0..256 {
                hist[i] += redist + if i < rem { 1 } else { 0 };
            }

            let mut acc = 0u32;
            let cdf = &mut cdfs[ty * TILES_X + tx];
            let area_f = area.max(1) as f32;
            for i in 0..256 {
                acc += hist[i];
                cdf[i] = ((acc as f32 * 255.0) / area_f).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    out.resize(w * h, 0);
    let wf = w as f32;
    let hf = h as f32;

    for y in 0..h {
        let fy = (y as f32 + 0.5) * (TILES_Y as f32) / hf - 0.5;
        let ty0_i = (fy.floor() as i32).clamp(0, (TILES_Y - 1) as i32);
        let ty0 = ty0_i as usize;
        let ty1 = (ty0 + 1).min(TILES_Y - 1);
        let wy = (fy - ty0_i as f32).clamp(0.0, 1.0);
        let inv_wy = 1.0 - wy;
        let row = y * w;

        for x in 0..w {
            let fx = (x as f32 + 0.5) * (TILES_X as f32) / wf - 0.5;
            let tx0_i = (fx.floor() as i32).clamp(0, (TILES_X - 1) as i32);
            let tx0 = tx0_i as usize;
            let tx1 = (tx0 + 1).min(TILES_X - 1);
            let wx = (fx - tx0_i as f32).clamp(0.0, 1.0);
            let inv_wx = 1.0 - wx;

            let v = src[row + x] as usize;
            let c00 = cdfs[ty0 * TILES_X + tx0][v] as f32;
            let c10 = cdfs[ty0 * TILES_X + tx1][v] as f32;
            let c01 = cdfs[ty1 * TILES_X + tx0][v] as f32;
            let c11 = cdfs[ty1 * TILES_X + tx1][v] as f32;

            let top = c00 * inv_wx + c10 * wx;
            let bot = c01 * inv_wx + c11 * wx;
            out[row + x] = (top * inv_wy + bot * wy).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[inline]
fn reflect101(mut idx: isize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let n = len as isize;
    while idx < 0 || idx >= n {
        if idx < 0 {
            idx = -idx;
        }
        if idx >= n {
            idx = 2 * n - 2 - idx;
        }
    }
    idx as usize
}

fn gaussian_blur_into(
    src: &[u8],
    w: usize,
    h: usize,
    sigma: f64,
    tmp: &mut Vec<f32>,
    out: &mut Vec<u8>,
) {
    let radius = ((sigma * 3.0).ceil() as isize).max(1);
    let ksize = (radius * 2 + 1) as usize;
    let mut kernel = [0.0f32; 17];
    let mut sum = 0.0f32;
    let denom = 2.0 * sigma * sigma;
    for i in -radius..=radius {
        let v = ((-(i * i) as f64) / denom).exp() as f32;
        kernel[(i + radius) as usize] = v;
        sum += v;
    }
    for k in &mut kernel[..ksize] {
        *k /= sum;
    }

    tmp.resize(w * h, 0.0);
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for k in -radius..=radius {
                let sx = reflect101(x as isize + k, w);
                acc += src[row + sx] as f32 * kernel[(k + radius) as usize];
            }
            tmp[row + x] = acc;
        }
    }

    out.resize(w * h, 0);
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for k in -radius..=radius {
                let sy = reflect101(y as isize + k, h);
                acc += tmp[sy * w + x] * kernel[(k + radius) as usize];
            }
            out[row + x] = acc.round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn morph_cross_3x3_into(src: &[u8], w: usize, h: usize, dilate: bool, out: &mut Vec<u8>) {
    out.resize(w * h, 0);
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut best = src[row + x];
            if dilate {
                if x > 0 { best = best.max(src[row + x - 1]); }
                if x + 1 < w { best = best.max(src[row + x + 1]); }
                if y > 0 { best = best.max(src[row - w + x]); }
                if y + 1 < h { best = best.max(src[row + w + x]); }
            } else {
                if x > 0 { best = best.min(src[row + x - 1]); }
                if x + 1 < w { best = best.min(src[row + x + 1]); }
                if y > 0 { best = best.min(src[row - w + x]); }
                if y + 1 < h { best = best.min(src[row + w + x]); }
            }
            out[row + x] = best;
        }
    }
}

fn otsu_threshold(src: &[u8]) -> f64 {
    let mut hist = [0u64; 256];
    for &b in src {
        hist[b as usize] += 1;
    }
    let total = src.len() as f64;
    if total == 0.0 {
        return 0.0;
    }
    let mut sum_all = 0.0f64;
    for i in 0..256 {
        sum_all += (i as f64) * (hist[i] as f64);
    }
    let mut w_b = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut max_var = -1.0f64;
    let mut best_t = 0usize;

    for t in 0..256 {
        w_b += hist[t] as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += (t as f64) * (hist[t] as f64);
        let m_b = sum_b / w_b;
        let m_f = (sum_all - sum_b) / w_f;
        let diff = m_b - m_f;
        let var = w_b * w_f * diff * diff;
        if var > max_var {
            max_var = var;
            best_t = t;
        }
    }
    best_t as f64
}

#[allow(clippy::too_many_arguments)]
fn keep_coherent_strokes_into(
    mask: &[u8],
    w: usize,
    h: usize,
    min_area: usize,
    min_span: usize,
    visited: &mut Vec<u8>,
    qx: &mut Vec<usize>,
    qy: &mut Vec<usize>,
    comp: &mut Vec<usize>,
    out: &mut Vec<u8>,
) {
    let n = w * h;
    visited.clear();
    visited.resize(n, 0);
    out.clear();
    out.resize(n, 0);

    for y in 0..h {
        for x in 0..w {
            let start = y * w + x;
            if mask[start] == 0 || visited[start] != 0 {
                continue;
            }
            visited[start] = 1;
            qx.clear();
            qy.clear();
            comp.clear();
            qx.push(x);
            qy.push(y);
            let mut head = 0usize;
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (x, x, y, y);

            while head < qx.len() {
                let cx = qx[head];
                let cy = qy[head];
                head += 1;
                comp.push(cy * w + cx);
                if cx < min_x { min_x = cx; }
                if cx > max_x { max_x = cx; }
                if cy < min_y { min_y = cy; }
                if cy > max_y { max_y = cy; }

                let y0 = cy.saturating_sub(1);
                let y1 = (cy + 1).min(h - 1);
                let x0 = cx.saturating_sub(1);
                let x1 = (cx + 1).min(w - 1);
                for ny in y0..=y1 {
                    let nrow = ny * w;
                    for nx in x0..=x1 {
                        let ni = nrow + nx;
                        if mask[ni] != 0 && visited[ni] == 0 {
                            visited[ni] = 1;
                            qx.push(nx);
                            qy.push(ny);
                        }
                    }
                }
            }

            if comp.len() >= min_area && (max_x - min_x + 1).max(max_y - min_y + 1) >= min_span {
                for &idx in comp.iter() {
                    out[idx] = 1;
                }
            }
        }
    }
}

#[inline]
fn flush_mono_spaces(buf: &mut Vec<u8>, run: &mut usize) {
    let n = *run;
    if n == 0 {
        return;
    }
    *run = 0;
    if n <= 5 {
        for _ in 0..n {
            buf.push(b' ');
        }
    } else {
        buf.push(b' ');
        buf.extend_from_slice(b"\x1B[");
        write_usize(buf, n - 1);
        buf.push(b'b');
    }
}

#[inline]
fn mono_cursor_pixel(mx: i32, my: i32, kind: u8, scale: i32, x: i32, y: i32) -> Option<u8> {
    const ARROW: [&[u8]; 12] = [
        b"o.......", b"oo......", b"ooo.....", b"oooo....", b"ooooo...", b"oooooo..",
        b"ooooooo.", b"oooooooo", b"ooooo...", b"oo.oo...", b"o...oo..", b"....oo..",
    ];
    const IBEAM: [&[u8]; 12] = [
        b"ooooo", b"..o..", b"..o..", b"..o..", b"..o..", b"..o..",
        b"..o..", b"..o..", b"..o..", b"..o..", b"..o..", b"ooooo",
    ];
    let (shape, hx, hy, sw): (&[&[u8]; 12], i32, i32, i32) = match kind {
        2 => return None,
        1 => (&IBEAM, 2, 6, 5),
        _ => (&ARROW, 0, 0, 8),
    };
    let s = scale.max(1);
    let bx = (x - mx).div_euclid(s) + hx;
    let by = (y - my).div_euclid(s) + hy;
    if bx < -1 || by < -1 || bx > sw || by > 12 {
        return None;
    }
    if bx >= 0 && by >= 0 && bx < sw && by < 12 && shape[by as usize][bx as usize] == b'o' {
        return Some(255);
    }
    for dy in -1..=1 {
        let ny = by + dy;
        if ny < 0 || ny >= 12 {
            continue;
        }
        for dx in -1..=1 {
            let nx = bx + dx;
            if nx >= 0 && nx < sw && shape[ny as usize][nx as usize] == b'o' {
                return Some(0);
            }
        }
    }
    None
}

#[derive(Default)]
pub struct MonoC99Renderer {
    gray: Vec<u8>,
    leveled: Vec<u8>,
    tone: Vec<u8>,
    bits: Vec<u8>,
    before_bits: Vec<u8>,
    blur_tmp: Vec<f32>,
    smooth: Vec<u8>,
    morph_t1: Vec<u8>,
    morph_t2: Vec<u8>,
    blackhat: Vec<u8>,
    tophat: Vec<u8>,
    dark_lines: Vec<u8>,
    light_lines: Vec<u8>,
    dark_strokes: Vec<u8>,
    light_strokes: Vec<u8>,
    bfs_visited: Vec<u8>,
    bfs_qx: Vec<usize>,
    bfs_qy: Vec<usize>,
    bfs_comp: Vec<usize>,
    prev_cps: Vec<u32>,
    last_cols: usize,
    last_rows: usize,
}

impl MonoC99Renderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self) {
        self.prev_cps.fill(u32::MAX);
    }

    /// اجرای دقیق پایپ‌لاین مونو C99 (`octant1bit.c`) روی بافر BGRA و تولید خروجی تفاضلی ANSI.
    #[allow(clippy::too_many_arguments)]
    pub fn present_bgra(
        &mut self,
        src: &[u8],
        stride: usize,
        w: usize,
        h: usize,
        mode: RenderMode,
        cursor: Option<(i32, i32, u8, i32)>,
        full_redraw: &mut bool,
        has_presented: &mut bool,
        out_buf: &mut Vec<u8>,
    ) -> bool {
        let ch = mode.cell_h() as usize;
        let cols = w / 2;
        let rows = h / ch;
        let px_w = cols * 2;
        let px_h = rows * ch;
        if cols == 0
            || rows == 0
            || stride < px_w * 4
            || src.len() < (px_h - 1) * stride + px_w * 4
        {
            return false;
        }

        let ncells = cols * rows;
        if self.last_cols != cols || self.last_rows != rows {
            self.last_cols = cols;
            self.last_rows = rows;
            self.prev_cps.clear();
            self.prev_cps.resize(ncells, u32::MAX);
            *full_redraw = true;
        }

        // ۱. تبدیل مستقیم BGRA -> Grayscale (با اعمال کرسر بومی در صورت وجود)
        let n_px = px_w * px_h;
        self.gray.resize(n_px, 0);
        let (c_min_x, c_max_x, c_min_y, c_max_y) = if let Some((mx, my, _, s)) = cursor {
            let s = s.max(1);
            (mx - 4 * s, mx + 10 * s, my - 8 * s, my + 14 * s)
        } else {
            (1, 0, 1, 0)
        };

        for y in 0..px_h {
            let srow = y * stride;
            let drow = y * px_w;
            let row_in_cur = cursor.is_some() && (y as i32) >= c_min_y && (y as i32) <= c_max_y;
            for x in 0..px_w {
                if row_in_cur && (x as i32) >= c_min_x && (x as i32) <= c_max_x {
                    if let Some((mx, my, ckind, cscale)) = cursor {
                        if let Some(cv) = mono_cursor_pixel(mx, my, ckind, cscale, x as i32, y as i32) {
                            self.gray[drow + x] = cv;
                            continue;
                        }
                    }
                }
                let si = srow + x * 4;
                let r = src[si + 2] as f32;
                let g = src[si + 1] as f32;
                let b = src[si] as f32;
                self.gray[drow + x] = (0.299 * r + 0.587 * g + 0.114 * b).round().clamp(0.0, 255.0) as u8;
            }
        }

        // ۲. کشش هیستوگرام ۱٪–۹۹٪ (دقیقاً مطابق C99)
        let lo = percentile_u8(&self.gray, 1.0) as i32;
        let p99 = percentile_u8(&self.gray, 99.0) as i32;
        let hi = p99.max(lo + 32);
        let flat = ((hi - lo) < 40) && ((p99 - lo) < 8);

        self.leveled.resize(n_px, 0);
        if flat {
            self.leveled.copy_from_slice(&self.gray);
        } else {
            let denom = hi - lo;
            for (dst, &g) in self.leveled.iter_mut().zip(self.gray.iter()) {
                *dst = (((g as i32 - lo) * 255) / denom).clamp(0, 255) as u8;
            }
        }

        // ۳. CLAHE 8x8 (clip_limit = 2.0)
        clahe_8x8_into(&self.leveled, px_w, px_h, 2.0, &mut self.tone);

        // ۴. دیترینگ Bayer 8x8 (DITHER_AMP = 20.0)
        self.bits.resize(n_px, 0);
        for y in 0..px_h {
            let row = y * px_w;
            let brow = &BAYER8[y & 7];
            for x in 0..px_w {
                let b = brow[x & 7] as f32;
                let threshold = 127.5 + DITHER_AMP * 2.0 * ((b + 0.5) / 64.0 - 0.5);
                self.bits[row + x] = if (self.tone[row + x] as f32) > threshold { 1 } else { 0 };
            }
        }

        // ۵. استخراج خطوط تیره و روشن با گوسی 0.6 + Blackhat/Tophat 3x3 + Otsu + Coherent Strokes
        gaussian_blur_into(&self.tone, px_w, px_h, 0.6, &mut self.blur_tmp, &mut self.smooth);

        morph_cross_3x3_into(&self.smooth, px_w, px_h, true, &mut self.morph_t1);
        morph_cross_3x3_into(&self.morph_t1, px_w, px_h, false, &mut self.morph_t2);
        self.blackhat.resize(n_px, 0);
        for i in 0..n_px {
            self.blackhat[i] = self.morph_t2[i].saturating_sub(self.smooth[i]);
        }

        morph_cross_3x3_into(&self.smooth, px_w, px_h, false, &mut self.morph_t1);
        morph_cross_3x3_into(&self.morph_t1, px_w, px_h, true, &mut self.morph_t2);
        self.tophat.resize(n_px, 0);
        for i in 0..n_px {
            self.tophat[i] = self.smooth[i].saturating_sub(self.morph_t2[i]);
        }

        let d_t = otsu_threshold(&self.blackhat).max(LINE_MIN_RESPONSE).floor() as u8;
        let l_t = otsu_threshold(&self.tophat).max(LIGHT_LINE_MIN_RESPONSE).floor() as u8;
        self.dark_lines.resize(n_px, 0);
        self.light_lines.resize(n_px, 0);
        for i in 0..n_px {
            self.dark_lines[i] = if self.blackhat[i] > d_t { 255 } else { 0 };
            self.light_lines[i] = if self.tophat[i] > l_t { 255 } else { 0 };
        }

        keep_coherent_strokes_into(
            &self.dark_lines, px_w, px_h, 3, 3,
            &mut self.bfs_visited, &mut self.bfs_qx, &mut self.bfs_qy, &mut self.bfs_comp,
            &mut self.dark_strokes,
        );
        keep_coherent_strokes_into(
            &self.light_lines, px_w, px_h, 3, 3,
            &mut self.bfs_visited, &mut self.bfs_qx, &mut self.bfs_qy, &mut self.bfs_comp,
            &mut self.light_strokes,
        );

        for i in 0..n_px {
            if self.dark_strokes[i] != 0 {
                self.bits[i] = 0;
            } else if self.light_strokes[i] != 0 {
                self.bits[i] = 1;
            }
        }

        // ۶. حذف نویز نقطه‌ای تک‌سلولی 3x3
        self.before_bits.resize(n_px, 0);
        self.before_bits.copy_from_slice(&self.bits);
        if px_h >= 2 && px_w >= 2 {
            for y in 1..(px_h - 1) {
                let r_prev = (y - 1) * px_w;
                let r_cur = y * px_w;
                let r_next = (y + 1) * px_w;
                for x in 1..(px_w - 1) {
                    let sum = self.before_bits[r_prev + x - 1]
                        + self.before_bits[r_prev + x]
                        + self.before_bits[r_prev + x + 1]
                        + self.before_bits[r_cur + x - 1]
                        + self.before_bits[r_cur + x]
                        + self.before_bits[r_cur + x + 1]
                        + self.before_bits[r_next + x - 1]
                        + self.before_bits[r_next + x]
                        + self.before_bits[r_next + x + 1];
                    let i = r_cur + x;
                    let b = self.before_bits[i];
                    if b == 1 && sum == 1 {
                        self.bits[i] = 0;
                    } else if b == 0 && sum == 8 {
                        self.bits[i] = 1;
                    }
                }
            }
        }

        // ۷. تولید خروجی تفاضلی ANSI با تم ثابت C99
        out_buf.clear();
        out_buf.extend_from_slice(b"\x1B[?2026h");
        let force = *full_redraw || !*has_presented;
        if force {
            out_buf.extend_from_slice(b"\x1B[0m\x1B[2J\x1B[H");
        }
        let header_len = out_buf.len();

        let mut mono_set = false;
        let (mut ly, mut lx) = (usize::MAX, usize::MAX);
        let mut space_run = 0usize;

        for cy in 0..rows {
            let row_off = cy * cols;
            for cx in 0..cols {
                let mut mask = 0u8;
                for dy in 0..ch {
                    let row_px = (cy * ch + dy) * px_w + cx * 2;
                    if self.bits[row_px] != 0 {
                        mask |= 1u8 << (dy * 2);
                    }
                    if self.bits[row_px + 1] != 0 {
                        mask |= 1u8 << (dy * 2 + 1);
                    }
                }
                let cp = mask_to_glyph(mode, mask);
                let idx = row_off + cx;
                if !force && self.prev_cps[idx] == cp {
                    flush_mono_spaces(out_buf, &mut space_run);
                    continue;
                }
                self.prev_cps[idx] = cp;

                if space_run > 0 {
                    if cp == EMPTY_CHAR && ly == cy && cx == lx.wrapping_add(1) {
                        space_run += 1;
                        lx = cx;
                        continue;
                    }
                    flush_mono_spaces(out_buf, &mut space_run);
                }

                if ly == cy {
                    let next_x = lx.wrapping_add(1);
                    if cx != next_x {
                        if cx > next_x {
                            let dx = cx - next_x;
                            out_buf.extend_from_slice(b"\x1B[");
                            if dx > 1 {
                                write_usize(out_buf, dx);
                            }
                            out_buf.push(b'C');
                        } else {
                            out_buf.extend_from_slice(b"\x1B[");
                            write_usize(out_buf, cy + 1);
                            out_buf.push(b';');
                            write_usize(out_buf, cx + 1);
                            out_buf.push(b'H');
                        }
                    }
                } else {
                    out_buf.extend_from_slice(b"\x1B[");
                    write_usize(out_buf, cy + 1);
                    out_buf.push(b';');
                    write_usize(out_buf, cx + 1);
                    out_buf.push(b'H');
                }
                ly = cy;
                lx = cx;

                if !mono_set {
                    out_buf.extend_from_slice(MONO_PREFIX);
                    mono_set = true;
                }

                if cp == EMPTY_CHAR {
                    space_run = 1;
                } else {
                    let ch_u = std::char::from_u32(cp).unwrap_or(' ');
                    let mut cb = [0u8; 4];
                    out_buf.extend_from_slice(ch_u.encode_utf8(&mut cb).as_bytes());
                }
            }
            flush_mono_spaces(out_buf, &mut space_run);
        }

        *full_redraw = false;
        *has_presented = true;
        if !force && out_buf.len() == header_len {
            return false;
        }
        out_buf.extend_from_slice(b"\x1B[?2026l");
        true
    }
}

pub fn draw_splash(cols: i32, rows: i32, backend: ColorBackend) {
    use std::io::Write;
    const BIG_LOGO: &[&str] = &[
        " ██████╗ ██╗   ██╗██████╗  ██████╗ ██╗███╗   ██╗ ██████╗ ",
        "██╔════╝ ╚██╗ ██╔╝██╔══██╗██╔═══██╗██║████╗  ██║██╔════╝ ",
        "██║  ███╗ ╚████╔╝ ██████╔╝██║   ██║██║██╔██╗ ██║██║  ███╗",
        "██║   ██║  ╚██╔╝  ██╔══██╗██║   ██║██║██║╚██╗██║██║   ██║",
        "╚██████╔╝   ██║   ██║  ██║╚██████╔╝██║██║ ╚████║╚██████╔╝",
        " ╚═════╝    ╚═╝   ╚═╝  ╚═╝ ╚═════╝ ╚═╝╚═╝  ╚═══╝ ╚═════╝ ",
    ];
    const SMALL_LOGO: &[&str] = &[
        "  ___ _   _ ___  ___ ___ _  _  ___ ",
        r" / __| | | | _ \/ _ \_ _| \| |/ __|",
        "| (_ | |_| |   / (_) | || .` | (_ |",
        r" \___|\__, |_|_\\___/___|_|\_|\___|",
        "      |___/                        ",
    ];
    let logo = if cols >= 60 { BIG_LOGO } else { SMALL_LOGO };
    let sub1 = "wayland text graphic buffer";
    let sub2 = "@gyroing : github";

    let total_h = logo.len() as i32 + 3;
    let start_y = ((rows - total_h) / 2).max(1);

    let mut out = Vec::with_capacity(4096);
    out.extend_from_slice(b"\x1B[?2026h\x1B[0m\x1B[2J\x1B[H");

    let grad: &[(u8, u8, u8)] = &[
        (137, 220, 235),
        (116, 199, 236),
        (137, 180, 250),
        (180, 190, 254),
        (203, 166, 247),
        (245, 194, 231),
    ];

    let mut last_fg = ActiveColor::None;
    for (idx, line) in logo.iter().enumerate() {
        let w = line.chars().count() as i32;
        let x = ((cols - w) / 2).max(0) as usize + 1;
        let y = (start_y + idx as i32) as usize + 1;
        let (r, g, b) = grad[idx % grad.len()];
        out.extend_from_slice(b"\x1B[");
        write_usize(&mut out, y);
        out.push(b';');
        write_usize(&mut out, x);
        out.push(b'H');
        apply_color(&mut out, backend, &mut last_fg, r, g, b, false, 0);
        out.extend_from_slice(b"\x1B[1m");
        out.extend_from_slice(line.as_bytes());
    }

    let y1 = (start_y + logo.len() as i32 + 1) as usize + 1;
    let x1 = ((cols - sub1.len() as i32) / 2).max(0) as usize + 1;
    out.extend_from_slice(b"\x1B[0m\x1B[");
    write_usize(&mut out, y1);
    out.push(b';');
    write_usize(&mut out, x1);
    out.push(b'H');
    last_fg = ActiveColor::None;
    apply_color(&mut out, backend, &mut last_fg, 205, 214, 244, false, 0);
    out.extend_from_slice(sub1.as_bytes());

    let y2 = (start_y + logo.len() as i32 + 2) as usize + 1;
    let x2 = ((cols - sub2.len() as i32) / 2).max(0) as usize + 1;
    out.extend_from_slice(b"\x1B[");
    write_usize(&mut out, y2);
    out.push(b';');
    write_usize(&mut out, x2);
    out.push(b'H');
    last_fg = ActiveColor::None;
    apply_color(&mut out, backend, &mut last_fg, 166, 227, 161, false, 0);
    out.extend_from_slice(sub2.as_bytes());

    out.extend_from_slice(b"\x1B[0m\x1B[?2026l");
    let so = std::io::stdout();
    let mut so = so.lock();
    let _ = so.write_all(&out);
    let _ = so.flush();
}

