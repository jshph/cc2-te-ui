//! Pure-Rust 532x300 0x00RRGGBB vector & Swiss typography renderer for cc2-te-ui.
//! Designed for OP-1 Field / OP-XY aesthetic: pure black OLED canvas, Inter Light/Regular/Medium,
//! anti-aliased mechanical vector graphics (rotating spools, bezier PTFE tubes, rotary dials, spinning fans).

use fontdue::{Font, FontSettings};
use std::collections::HashMap;

pub const WIDTH: usize = 532;
pub const HEIGHT: usize = 300;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontId {
    Light,
    Regular,
    Medium,
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

struct CachedGlyph {
    width: usize,
    height: usize,
    xmin: i32,
    ymin: i32,
    advance_width: f32,
    bitmap: Vec<u8>,
}

pub struct FontAtlas {
    light: Font,
    regular: Font,
    medium: Font,
    cache: HashMap<(FontId, u16, char), CachedGlyph>,
}

impl FontAtlas {
    pub fn new() -> Self {
        let settings = FontSettings {
            scale: 48.0,
            ..FontSettings::default()
        };
        let light = Font::from_bytes(
            include_bytes!("../assets/fonts/Inter-Light.ttf") as &[u8],
            settings,
        )
        .expect("Inter-Light");
        let regular = Font::from_bytes(
            include_bytes!("../assets/fonts/Inter-Regular.ttf") as &[u8],
            settings,
        )
        .expect("Inter-Regular");
        let medium = Font::from_bytes(
            include_bytes!("../assets/fonts/Inter-Medium.ttf") as &[u8],
            settings,
        )
        .expect("Inter-Medium");

        Self {
            light,
            regular,
            medium,
            cache: HashMap::with_capacity(512),
        }
    }

    fn font(&self, id: FontId) -> &Font {
        match id {
            FontId::Light => &self.light,
            FontId::Regular => &self.regular,
            FontId::Medium => &self.medium,
        }
    }

    fn glyph(&mut self, id: FontId, px: u16, ch: char) -> &CachedGlyph {
        let key = (id, px, ch);
        if !self.cache.contains_key(&key) {
            let (metrics, bitmap) = self.font(id).rasterize(ch, px as f32);
            self.cache.insert(
                key,
                CachedGlyph {
                    width: metrics.width,
                    height: metrics.height,
                    xmin: metrics.xmin,
                    ymin: metrics.ymin,
                    advance_width: metrics.advance_width,
                    bitmap,
                },
            );
        }
        self.cache.get(&key).unwrap()
    }

    pub fn measure(&mut self, id: FontId, px: u16, text: &str, tracking: f32) -> i32 {
        let mut x = 0.0f32;
        let mut first = true;
        for ch in text.chars() {
            if !first {
                x += tracking;
            }
            first = false;
            x += self.glyph(id, px, ch).advance_width;
        }
        x.ceil() as i32
    }
}

pub struct Canvas {
    pub pixels: Vec<u32>,
}

impl Canvas {
    pub fn new() -> Self {
        Self {
            pixels: vec![0; WIDTH * HEIGHT],
        }
    }

    pub fn clear(&mut self, color: u32) {
        self.pixels.fill(color);
    }

    #[inline(always)]
    pub fn set_px(&mut self, x: i32, y: i32, color: u32) {
        if x >= 0 && y >= 0 && (x as usize) < WIDTH && (y as usize) < HEIGHT {
            self.pixels[y as usize * WIDTH + x as usize] = color;
        }
    }

    #[inline(always)]
    pub fn blend_px(&mut self, x: i32, y: i32, color: u32, alpha: u8) {
        if alpha == 0 || x < 0 || y < 0 || (x as usize) >= WIDTH || (y as usize) >= HEIGHT {
            return;
        }
        let idx = y as usize * WIDTH + x as usize;
        if alpha == 255 {
            self.pixels[idx] = color;
            return;
        }
        let dst = self.pixels[idx];
        let a = alpha as u32;
        let inv = 255 - a;
        let sr = (color >> 16) & 0xFF;
        let sg = (color >> 8) & 0xFF;
        let sb = color & 0xFF;
        let dr = (dst >> 16) & 0xFF;
        let dg = (dst >> 8) & 0xFF;
        let db = dst & 0xFF;
        let r = (sr * a + dr * inv) / 255;
        let g = (sg * a + dg * inv) / 255;
        let b = (sb * a + db * inv) / 255;
        self.pixels[idx] = (r << 16) | (g << 8) | b;
    }

    pub fn fill_rect(&mut self, r: Rect, color: u32) {
        let x0 = r.x.max(0) as usize;
        let y0 = r.y.max(0) as usize;
        let x1 = (r.x + r.w).min(WIDTH as i32).max(0) as usize;
        let y1 = (r.y + r.h).min(HEIGHT as i32).max(0) as usize;
        for y in y0..y1 {
            let row = y * WIDTH;
            for x in x0..x1 {
                self.pixels[row + x] = color;
            }
        }
    }

    pub fn fill_rect_alpha(&mut self, r: Rect, color: u32, alpha: u8) {
        let x0 = r.x.max(0);
        let y0 = r.y.max(0);
        let x1 = (r.x + r.w).min(WIDTH as i32);
        let y1 = (r.y + r.h).min(HEIGHT as i32);
        for y in y0..y1 {
            for x in x0..x1 {
                self.blend_px(x, y, color, alpha);
            }
        }
    }

    pub fn hline(&mut self, x: i32, y: i32, w: i32, color: u32) {
        self.fill_rect(Rect::new(x, y, w, 1), color);
    }

    pub fn vline(&mut self, x: i32, y: i32, h: i32, color: u32) {
        self.fill_rect(Rect::new(x, y, 1, h), color);
    }

    pub fn stroke_rect(&mut self, r: Rect, color: u32) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        self.hline(r.x, r.y, r.w, color);
        self.hline(r.x, r.y + r.h - 1, r.w, color);
        self.vline(r.x, r.y, r.h, color);
        self.vline(r.x + r.w - 1, r.y, r.h, color);
    }

    /// Clean rounded pill / minimal key (2px radius).
    pub fn pill(&mut self, r: Rect, fill: Option<u32>, border: Option<u32>) {
        if r.w < 4 || r.h < 4 {
            return;
        }
        if let Some(bg) = fill {
            self.fill_rect(Rect::new(r.x + 2, r.y, r.w - 4, r.h), bg);
            self.fill_rect(Rect::new(r.x, r.y + 2, r.w, r.h - 4), bg);
            self.set_px(r.x + 1, r.y + 1, bg);
            self.set_px(r.x + r.w - 2, r.y + 1, bg);
            self.set_px(r.x + 1, r.y + r.h - 2, bg);
            self.set_px(r.x + r.w - 2, r.y + r.h - 2, bg);
        }
        if let Some(bd) = border {
            self.hline(r.x + 2, r.y, r.w - 4, bd);
            self.hline(r.x + 2, r.y + r.h - 1, r.w - 4, bd);
            self.vline(r.x, r.y + 2, r.h - 4, bd);
            self.vline(r.x + r.w - 1, r.y + 2, r.h - 4, bd);
            self.set_px(r.x + 1, r.y + 1, bd);
            self.set_px(r.x + r.w - 2, r.y + 1, bd);
            self.set_px(r.x + 1, r.y + r.h - 2, bd);
            self.set_px(r.x + r.w - 2, r.y + r.h - 2, bd);
        }
    }

    pub fn dotted_grid(&mut self, r: Rect, step: i32, color: u32) {
        let mut y = r.y + step / 2;
        while y < r.y + r.h {
            let mut x = r.x + step / 2;
            while x < r.x + r.w {
                self.set_px(x, y, color);
                x += step;
            }
            y += step;
        }
    }

    /// Xiaolin Wu anti-aliased line.
    pub fn line_aa(&mut self, mut x0: f32, mut y0: f32, mut x1: f32, mut y1: f32, color: u32) {
        let steep = (y1 - y0).abs() > (x1 - x0).abs();
        if steep {
            std::mem::swap(&mut x0, &mut y0);
            std::mem::swap(&mut x1, &mut y1);
        }
        if x0 > x1 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut y0, &mut y1);
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        let gradient = if dx.abs() < 1e-4 { 1.0 } else { dy / dx };

        let mut plot = |x: i32, y: i32, c: f32| {
            let a = (c.clamp(0.0, 1.0) * 255.0) as u8;
            if steep {
                self.blend_px(y, x, color, a);
            } else {
                self.blend_px(x, y, color, a);
            }
        };

        let xend = x0.round();
        let yend = y0 + gradient * (xend - x0);
        let xgap = 1.0 - (x0 + 0.5).fract();
        let xpxl1 = xend as i32;
        let ypxl1 = yend.floor() as i32;
        plot(xpxl1, ypxl1, (1.0 - yend.fract()) * xgap);
        plot(xpxl1, ypxl1 + 1, yend.fract() * xgap);
        let mut intery = yend + gradient;

        let xend = x1.round();
        let yend = y1 + gradient * (xend - x1);
        let xgap = (x1 + 0.5).fract();
        let xpxl2 = xend as i32;
        let ypxl2 = yend.floor() as i32;
        plot(xpxl2, ypxl2, (1.0 - yend.fract()) * xgap);
        plot(xpxl2, ypxl2 + 1, yend.fract() * xgap);

        for x in (xpxl1 + 1)..xpxl2 {
            let yi = intery.floor() as i32;
            let f = intery.fract();
            plot(x, yi, 1.0 - f);
            plot(x, yi + 1, f);
            intery += gradient;
        }
    }

    pub fn cubic_bezier_aa(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        p3: (f32, f32),
        steps: usize,
        color: u32,
        dash_phase: Option<f32>,
    ) {
        let eval = |t: f32| -> (f32, f32) {
            let u = 1.0 - t;
            let tt = t * t;
            let uu = u * u;
            let uuu = uu * u;
            let ttt = tt * t;
            let x = uuu * p0.0 + 3.0 * uu * t * p1.0 + 3.0 * u * tt * p2.0 + ttt * p3.0;
            let y = uuu * p0.1 + 3.0 * uu * t * p1.1 + 3.0 * u * tt * p2.1 + ttt * p3.1;
            (x, y)
        };
        let mut prev = p0;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let cur = eval(t);
            let draw = match dash_phase {
                None => true,
                Some(phase) => {
                    let s = (t * 7.0 - phase).rem_euclid(1.0);
                    s < 0.45
                }
            };
            if draw {
                self.line_aa(prev.0, prev.1, cur.0, cur.1, color);
            }
            prev = cur;
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: u32) {
        let min_x = (cx - r - 1.0).floor() as i32;
        let max_x = (cx + r + 1.0).ceil() as i32;
        let min_y = (cy - r - 1.0).floor() as i32;
        let max_y = (cy + r + 1.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = ((x as f32 - cx).hypot(y as f32 - cy)) - r;
                if d <= -0.5 {
                    self.set_px(x, y, color);
                } else if d < 0.5 {
                    let a = ((0.5 - d) * 255.0) as u8;
                    self.blend_px(x, y, color, a);
                }
            }
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, thickness: f32, color: u32) {
        let half = thickness * 0.5;
        let outer = r + half;
        let min_x = (cx - outer - 1.0).floor() as i32;
        let max_x = (cx + outer + 1.0).ceil() as i32;
        let min_y = (cy - outer - 1.0).floor() as i32;
        let max_y = (cy + outer + 1.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dist = (x as f32 - cx).hypot(y as f32 - cy);
                let edge = (dist - r).abs() - half;
                if edge <= -0.5 {
                    self.set_px(x, y, color);
                } else if edge < 0.5 {
                    let a = ((0.5 - edge) * 255.0) as u8;
                    self.blend_px(x, y, color, a);
                }
            }
        }
    }

    pub fn stroke_arc(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        start_rad: f32,
        sweep_rad: f32,
        thickness: f32,
        color: u32,
    ) {
        if sweep_rad.abs() < 0.001 {
            return;
        }
        let steps = ((r * sweep_rad.abs()) * 0.9).clamp(10.0, 140.0) as usize;
        let mut px = cx + r * start_rad.cos();
        let mut py = cy + r * start_rad.sin();
        for i in 1..=steps {
            let a = start_rad + sweep_rad * (i as f32 / steps as f32);
            let nx = cx + r * a.cos();
            let ny = cy + r * a.sin();
            self.line_aa(px, py, nx, ny, color);
            if thickness > 1.5 {
                let a0 = start_rad + sweep_rad * ((i - 1) as f32 / steps as f32);
                let r2 = r - 1.0;
                self.line_aa(
                    cx + r2 * a0.cos(),
                    cy + r2 * a0.sin(),
                    cx + r2 * a.cos(),
                    cy + r2 * a.sin(),
                    color,
                );
            }
            px = nx;
            py = ny;
        }
    }

    /// Clean thin 2px horizontal bar (replaces chunky LED blocks).
    pub fn thin_bar_h(&mut self, x: i32, y: i32, w: i32, h: i32, frac: f32, fg: u32, bg: u32) {
        self.fill_rect(Rect::new(x, y, w, h), bg);
        let fw = ((w as f32) * frac.clamp(0.0, 1.0)).round() as i32;
        if fw > 0 {
            self.fill_rect(Rect::new(x, y, fw, h), fg);
        }
    }

    /// Authentic OP-1 tape-reel / filament spool vector graphic with rotating spokes & windings.
    pub fn draw_spool(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        angle: f32,
        filament_color: u32,
        rim_color: u32,
        active: bool,
        present: bool,
    ) {
        // Outer flange
        self.stroke_circle(cx, cy, r, 1.2, rim_color);

        // Filament coil rings (concentric hairlines like OP-1 tape reel)
        if present {
            let coil_col = if filament_color < 0x242428 {
                0x3E3E46
            } else {
                filament_color
            };
            self.stroke_circle(cx, cy, r * 0.78, (r * 0.16).max(2.5), coil_col);
            self.stroke_circle(cx, cy, r * 0.56, 1.0, if active { rim_color } else { 0x28282E });
        } else {
            self.stroke_circle(cx, cy, r * 0.72, 1.0, 0x1A1A1E);
        }

        // Rotating reel spokes + 3 geometric cutouts (classic OP-1 tape reel motion!)
        let spoke_col = if active { 0xF5F5F2 } else if present { 0x6E6E76 } else { 0x26262C };
        for k in 0..3 {
            let a = angle + (k as f32) * (std::f32::consts::TAU / 3.0);
            let r_in = r * 0.26;
            let r_out = r * 0.92;
            self.line_aa(
                cx + r_in * a.cos(),
                cy + r_in * a.sin(),
                cx + r_out * a.cos(),
                cy + r_out * a.sin(),
                spoke_col,
            );
            // Tiny rotating index dot on flange
            let dot_a = a + std::f32::consts::FRAC_PI_3;
            self.fill_circle(
                cx + (r * 0.42) * dot_a.cos(),
                cy + (r * 0.42) * dot_a.sin(),
                (r * 0.07).max(1.5),
                if active { rim_color } else { spoke_col },
            );
        }

        // Center spindle hub
        self.fill_circle(cx, cy, r * 0.24, 0x000000);
        self.stroke_circle(cx, cy, r * 0.24, 1.2, if active { rim_color } else { 0x4A4A52 });
        self.fill_circle(cx, cy, (r * 0.08).max(2.0), if active { rim_color } else { 0x2C2C32 });
    }

    /// Animated 3-blade geometric fan rotor (spins proportional to fan speed).
    pub fn draw_fan_rotor(&mut self, cx: f32, cy: f32, r: f32, angle: f32, color: u32) {
        self.stroke_circle(cx, cy, r, 1.0, 0x242428);
        for k in 0..3 {
            let a = angle + (k as f32) * (std::f32::consts::TAU / 3.0);
            let a2 = a + 0.55;
            let x1 = cx + r * 0.85 * a.cos();
            let y1 = cy + r * 0.85 * a.sin();
            let x2 = cx + r * 0.85 * a2.cos();
            let y2 = cy + r * 0.85 * a2.sin();
            self.line_aa(cx, cy, x1, y1, color);
            self.line_aa(x1, y1, x2, y2, color);
            self.line_aa(x2, y2, cx, cy, color);
        }
        self.fill_circle(cx, cy, 2.5, 0x000000);
        self.stroke_circle(cx, cy, 2.5, 1.0, color);
    }

    /// OP-1 rotary encoder dial (270-degree sweep from bottom-left to bottom-right).
    pub fn draw_dial(&mut self, cx: f32, cy: f32, r: f32, frac: f32, accent: u32, track: u32) {
        let start = std::f32::consts::FRAC_PI_2 + 0.55; // ~121 deg
        let total = std::f32::consts::TAU - 1.10; // ~297 deg
        self.stroke_arc(cx, cy, r, start, total, 1.2, track);
        let f = frac.clamp(0.0, 1.0);
        if f > 0.005 {
            self.stroke_arc(cx, cy, r, start, total * f, 2.2, accent);
        }
        // Pointer dot on perimeter
        let pa = start + total * f;
        let px = cx + r * pa.cos();
        let py = cy + r * pa.sin();
        self.fill_circle(px, py, 3.0, accent);
    }

    pub fn text(
        &mut self,
        fonts: &mut FontAtlas,
        id: FontId,
        px: u16,
        x: i32,
        y_baseline: i32,
        color: u32,
        tracking: f32,
        s: &str,
    ) -> i32 {
        let mut cursor = x as f32;
        for ch in s.chars() {
            let g = fonts.glyph(id, px, ch);
            let gx = cursor.round() as i32 + g.xmin;
            let gy = y_baseline - g.height as i32 - g.ymin;
            for row in 0..g.height {
                for col in 0..g.width {
                    let a = g.bitmap[row * g.width + col];
                    if a > 0 {
                        self.blend_px(gx + col as i32, gy + row as i32, color, a);
                    }
                }
            }
            cursor += g.advance_width + tracking;
        }
        cursor.round() as i32
    }

    pub fn text_centered(
        &mut self,
        fonts: &mut FontAtlas,
        id: FontId,
        px: u16,
        cx: i32,
        y_baseline: i32,
        color: u32,
        tracking: f32,
        s: &str,
    ) {
        let w = fonts.measure(id, px, s, tracking);
        self.text(fonts, id, px, cx - w / 2, y_baseline, color, tracking, s);
    }

    pub fn text_right(
        &mut self,
        fonts: &mut FontAtlas,
        id: FontId,
        px: u16,
        rx: i32,
        y_baseline: i32,
        color: u32,
        tracking: f32,
        s: &str,
    ) {
        let w = fonts.measure(id, px, s, tracking);
        self.text(fonts, id, px, rx - w, y_baseline, color, tracking, s);
    }
}
