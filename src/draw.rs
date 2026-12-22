//! CPU drawing into a 32-bit DIB, as Freyja does: anti-aliased shapes by distance, GDI text used as coverage, premultiplied alpha for layered windows.
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

pub struct Canvas { pub dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u32, pub w: i32, pub h: i32 }

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(None, screen);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
            let old = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT);
            Canvas { dc, bmp, old, bits: bits as *mut u32, w, h }
        }
    }
    pub fn px(&mut self) -> &mut [u32] { if self.bits.is_null() { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) } } }
    /// The pixels as a 32-bit bottom-up BMP file, for checking a render without the screen.
    pub fn save_bmp(&mut self, path: &std::path::Path) -> std::io::Result<()> {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut f = Vec::with_capacity(54 + w * h * 4);
        let size = (54 + w * h * 4) as u32;
        f.extend_from_slice(b"BM"); f.extend_from_slice(&size.to_le_bytes()); f.extend_from_slice(&[0; 4]); f.extend_from_slice(&54u32.to_le_bytes());
        f.extend_from_slice(&40u32.to_le_bytes()); f.extend_from_slice(&(w as i32).to_le_bytes()); f.extend_from_slice(&(h as i32).to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes()); f.extend_from_slice(&32u16.to_le_bytes()); f.extend_from_slice(&[0; 24]);
        let px = self.px().to_vec();
        for y in (0..h).rev() { for p in &px[y * w..(y + 1) * w] { f.extend_from_slice(&p.to_le_bytes()); } }
        std::fs::write(path, f)
    }
    pub fn clear(&mut self, rgb: u32, a: u8) { let c = premul(rgb, a as f32 / 255.); self.px().fill(c); }

    /// Source-over of a color at coverage `a` (0..1), premultiplied.
    pub fn blend(&mut self, x: i32, y: i32, rgb: u32, a: f32) {
        if a <= 0. || x < 0 || y < 0 || x >= self.w || y >= self.h { return; }
        let w = self.w;
        let p = &mut self.px()[(y * w + x) as usize];
        let a = a.min(1.);
        let k = 1. - a;
        let ch = |v: u32, s: u32| ((s as f32 * a) + (v as f32 * k)) as u32;
        let (d, s) = (*p, rgb);
        let r = ch(d >> 16 & 255, s >> 16 & 255);
        let g = ch(d >> 8 & 255, s >> 8 & 255);
        let b = ch(d & 255, s & 255);
        let al = (a * 255. + (d >> 24) as f32 * k) as u32;
        *p = al.min(255) << 24 | r.min(255) << 16 | g.min(255) << 8 | b.min(255);
    }

    /// A decoded picture at (x, y), corners rounded by `r`, faded by `alpha`.
    /// Only corner pixels need the rounding math, and opaque pixels are copied straight: this runs for every icon and card.
    pub fn image(&mut self, x: i32, y: i32, img: &crate::img::Img, r: f32, alpha: f32) {
        let (hw, hh) = (img.w as f32 / 2. - r, img.h as f32 / 2. - r);
        let (w, h) = (self.w, self.h);
        let (x0, x1) = ((-x).max(0), img.w.min(w - x));
        let (y0, y1) = ((-y).max(0), img.h.min(h - y));
        if x0 >= x1 || y0 >= y1 { return; }
        let opaque = alpha >= 1.;
        let px = self.px();
        for iy in y0..y1 {
            let dy = ((iy as f32 + 0.5 - img.h as f32 / 2.).abs() - hh).max(0.);
            let row = ((y + iy) * w + x) as usize;
            let src = (iy * img.w) as usize;
            for ix in x0..x1 {
                let dx = ((ix as f32 + 0.5 - img.w as f32 / 2.).abs() - hw).max(0.);
                let k = if dx > 0. && dy > 0. { alpha * (0.5 - ((dx * dx + dy * dy).sqrt() - r)).clamp(0., 1.) } else { alpha };
                if k <= 0. { continue; }
                let s = img.px[src + ix as usize];
                let d = &mut px[row + ix as usize];
                if opaque && k >= 1. && s >> 24 == 255 { *d = s; continue; }
                let sa = (s >> 24) as f32 / 255. * k;
                if sa <= 0. { continue; }
                let ch = |sh: u32| ((s >> sh & 255) as f32 * k + (*d >> sh & 255) as f32 * (1. - sa)).min(255.) as u32;
                let a = (sa * 255. + (*d >> 24) as f32 * (1. - sa)).min(255.) as u32;
                *d = a << 24 | ch(16) << 16 | ch(8) << 8 | ch(0);
            }
        }
    }

    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, a: f32) {
        let r = r.min(w / 2.).min(h / 2.);
        let (cx, cy, hw, hh) = (x + w / 2., y + h / 2., w / 2. - r, h / 2. - r);
        for py in y.floor() as i32..(y + h).ceil() as i32 {
            for px in x.floor() as i32..(x + w).ceil() as i32 {
                let (dx, dy) = (((px as f32 + 0.5 - cx).abs() - hw).max(0.), ((py as f32 + 0.5 - cy).abs() - hh).max(0.));
                let dist = (dx * dx + dy * dy).sqrt() - r;
                self.blend(px, py, rgb, a * (0.5 - dist).clamp(0., 1.));
            }
        }
    }

    /// A rectangle with its top-left and bottom-right corners cut at 45°, Blue's panel shape.
    /// The same shape, its color going from `top` to `bottom`.
    pub fn notch_v(&mut self, x: f32, y: f32, w: f32, h: f32, tl: f32, br: f32, top: u32, bottom: u32, a: f32) {
        const K: f32 = std::f32::consts::FRAC_1_SQRT_2;
        for py in y.floor() as i32..(y + h).ceil() as i32 {
            let rgb = lerp(top, bottom, ((py as f32 + 0.5 - y) / h).clamp(0., 1.));
            for px in x.floor() as i32..(x + w).ceil() as i32 {
                let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
                let edge = (cx - x).min(x + w - cx).min(cy - y).min(y + h - cy) + 0.5;
                let cut_tl = ((cx - x) + (cy - y) - tl) * K + 0.5;
                let cut_br = ((x + w - cx) + (y + h - cy) - br) * K + 0.5;
                self.blend(px, py, rgb, a * edge.min(cut_tl).min(cut_br).clamp(0., 1.));
            }
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, rgb: u32, a: f32) {
        for py in (cy - r - 1.) as i32..(cy + r + 2.) as i32 {
            for px in (cx - r - 1.) as i32..(cx + r + 2.) as i32 {
                let d = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt() - r;
                self.blend(px, py, rgb, a * (0.5 - d).clamp(0., 1.));
            }
        }
    }

    /// A convex polygon, anti-aliased on its edges, whatever its winding.
    pub fn poly(&mut self, p: &[(f32, f32)], rgb: u32, a: f32) {
        let (x0, x1) = (p.iter().map(|q| q.0).fold(f32::MAX, f32::min), p.iter().map(|q| q.0).fold(f32::MIN, f32::max));
        let (y0, y1) = (p.iter().map(|q| q.1).fold(f32::MAX, f32::min), p.iter().map(|q| q.1).fold(f32::MIN, f32::max));
        let area: f32 = (0..p.len()).map(|k| { let (u, v) = (p[k], p[(k + 1) % p.len()]); u.0 * v.1 - v.0 * u.1 }).sum();
        let sign = if area < 0. { -1. } else { 1. };
        for py in y0 as i32 - 1..y1 as i32 + 2 {
            for px in x0 as i32 - 1..x1 as i32 + 2 {
                let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                let mut d = f32::MAX;
                for k in 0..p.len() {
                    let (a0, b0) = (p[k], p[(k + 1) % p.len()]);
                    let (ex, ey) = (b0.0 - a0.0, b0.1 - a0.1);
                    let len = (ex * ex + ey * ey).sqrt().max(0.001);
                    d = d.min(sign * (ex * (y - a0.1) - ey * (x - a0.0)) / len);
                }
                self.blend(px, py, rgb, a * (d + 0.5).clamp(0., 1.));
            }
        }
    }

    /// Blue's mark: a husky head as one flat silhouette in `fg`, its details cut out (drawn in `cut`, the color behind it at height y):
    /// hollow ears, forehead blaze, slanted eyes, nose, cheek tufts. Bold enough to read at 16 px.
    pub fn husky(&mut self, cx: f32, cy: f32, r: f32, blink: f32, fg: u32, cut: &dyn Fn(f32) -> u32, alpha: f32) {
        let at = |v: &[(f32, f32)]| v.iter().map(|q| (cx + q.0 * r, cy + q.1 * r)).collect::<Vec<_>>();
        let mirror = |v: &[(f32, f32)]| v.iter().map(|q| (-q.0, q.1)).collect::<Vec<_>>();
        let hole = |c: &mut Canvas, v: &[(f32, f32)]| {
            let my = v.iter().map(|q| q.1).sum::<f32>() / v.len() as f32;
            c.poly(&at(v), cut(cy + my * r), alpha);
        };
        let ear = [(-0.90, -0.10), (-0.76, -1.08), (-0.22, -0.56)];
        self.poly(&at(&ear), fg, alpha);
        self.poly(&at(&mirror(&ear)), fg, alpha);
        self.poly(&at(&[(-0.60, -0.58), (0.60, -0.58), (0.92, -0.08), (0.74, 0.44), (0.0, 1.02), (-0.74, 0.44), (-0.92, -0.08)]), fg, alpha);
        let inner = [(-0.70, -0.36), (-0.68, -0.82), (-0.42, -0.55)];
        let tuft = [(-1.0, 0.12), (-0.80, 0.22), (-0.96, 0.30)];
        // The cap's edge above each eye: what makes it a husky, and gives the look its intent.
        let brow = [(-0.22, -0.27), (-0.60, -0.43), (-0.62, -0.36), (-0.24, -0.21)];
        let eye = [(-0.62, -0.06), (-0.44, -0.21), (-0.18, -0.12), (-0.36, 0.01)];
        let slit = [(-0.62, -0.06), (-0.18, -0.12), (-0.18, -0.07), (-0.62, -0.01)];
        for v in [&inner[..], &tuft[..], &brow[..], if blink > 0.6 { &slit[..] } else { &eye[..] }] { hole(self, v); hole(self, &mirror(v)); }
        hole(self, &[(0.0, -0.52), (0.09, -0.24), (0.0, -0.06), (-0.09, -0.24)]);
        hole(self, &[(-0.16, 0.40), (0.16, 0.40), (0.0, 0.60)]);
    }

    /// The app icon: the mark in white on a blue gradient tile with cut corners.
    pub fn emblem(&mut self, x: f32, y: f32, size: f32, alpha: f32) {
        const TOP: u32 = 0x5CC6F5;
        const BOTTOM: u32 = 0x1E5BD8;
        let cut = size * 0.18;
        self.notch_v(x, y, size, size, cut, cut, TOP, BOTTOM, alpha);
        let grad = |py: f32| lerp(TOP, BOTTOM, ((py - y) / size).clamp(0., 1.));
        self.husky(x + size / 2., y + size * 0.54, size * 0.36, 0., 0xF6FAFD, &grad, alpha);
    }

    /// A pane of glass: a translucent fill and a hairline edge, brighter at the top where light would catch it.
    pub fn pane(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: u32, fa: f32, edge: u32, ea: f32, line: f32) {
        let r = r.min(w / 2.).min(h / 2.);
        let (cx, cy, hw, hh) = (x + w / 2., y + h / 2., w / 2. - r, h / 2. - r);
        for py in y.floor() as i32..(y + h).ceil() as i32 {
            let t = ((py as f32 + 0.5 - y) / h).clamp(0., 1.);
            let light = 1. - 0.65 * t;
            // A thin pane catches more light at its top; a nearly solid one stays even.
            let body = if fa < 0.4 { fa * (1.35 - 0.6 * t) } else { fa };
            for px in x.floor() as i32..(x + w).ceil() as i32 {
                let (dx, dy) = ((px as f32 + 0.5 - cx).abs() - hw, (py as f32 + 0.5 - cy).abs() - hh);
                let dist = (dx.max(0.).powi(2) + dy.max(0.).powi(2)).sqrt() + dx.max(dy).min(0.) - r;
                let cov = (0.5 - dist).clamp(0., 1.);
                if cov <= 0. { continue; }
                self.blend(px, py, fill, body * cov);
                self.blend(px, py, edge, ea * light * (cov - (0.5 - dist - line).clamp(0., 1.)));
            }
        }
    }

    /// The soft shadow of a rounded box, `blur` pixels wide.
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, blur: f32, a: f32) {
        let r = r.min(w / 2.).min(h / 2.);
        let (cx, cy, hw, hh) = (x + w / 2., y + h / 2., w / 2. - r, h / 2. - r);
        for py in (y - blur) as i32..(y + h + blur) as i32 {
            for px in (x - blur) as i32..(x + w + blur) as i32 {
                let (dx, dy) = (((px as f32 + 0.5 - cx).abs() - hw).max(0.), ((py as f32 + 0.5 - cy).abs() - hh).max(0.));
                let t = (1. - ((dx * dx + dy * dy).sqrt() - r) / blur).clamp(0., 1.);
                self.blend(px, py, 0, a * t * t);
            }
        }
    }

    /// A thin line with round ends.
    pub fn stroke(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, rgb: u32, a: f32) {
        let (vx, vy) = (x1 - x0, y1 - y0);
        let len2 = (vx * vx + vy * vy).max(0.001);
        for py in (y0.min(y1) - w - 1.) as i32..=(y0.max(y1) + w + 1.) as i32 {
            for px in (x0.min(x1) - w - 1.) as i32..=(x0.max(x1) + w + 1.) as i32 {
                let (qx, qy) = (px as f32 + 0.5 - x0, py as f32 + 0.5 - y0);
                let t = ((qx * vx + qy * vy) / len2).clamp(0., 1.);
                let d = ((qx - t * vx).powi(2) + (qy - t * vy).powi(2)).sqrt() - w / 2.;
                self.blend(px, py, rgb, a * (0.5 - d).clamp(0., 1.));
            }
        }
    }
    /// The close and minimize signs, `k` half their size, in the same thin line.
    pub fn sign(&mut self, close: bool, cx: f32, cy: f32, k: f32, w: f32, rgb: u32) {
        if close { self.stroke(cx - k, cy - k, cx + k, cy + k, w, rgb, 1.); self.stroke(cx - k, cy + k, cx + k, cy - k, w, rgb, 1.); } else { self.stroke(cx - k, cy, cx + k, cy, w, rgb, 1.); }
    }

    /// Text, over opaque or translucent pixels alike: GDI would erase the alpha it writes on, so it draws white on black in a
    /// scratch bitmap, and that becomes the coverage of `rgb`. The mean of ClearType's three channels gives smooth gray edges.
    pub fn text(&mut self, s: &str, font: HFONT, rgb: u32, r: RECT, flags: DRAW_TEXT_FORMAT) {
        // DrawTextW with an empty buffer and an ellipsis flag crashes: nothing to draw anyway.
        if s.is_empty() { return; }
        thread_local! { static SCRATCH: std::cell::RefCell<Option<Canvas>> = const { std::cell::RefCell::new(None) }; }
        // A single line is never cut at the top or bottom by a tight box.
        let single = flags.0 & DT_SINGLELINE.0 != 0;
        let (mx, my) = if single { (4, 14) } else { (2, 2) };
        let (x0, y0) = ((r.left - mx).max(0), (r.top - my).max(0));
        let (w, h) = ((r.right + mx).min(self.w) - x0, (r.bottom + my).min(self.h) - y0);
        if w <= 0 || h <= 0 { return; }
        let t = crate::i18n::tr(s);
        let mut wide: Vec<u16> = t.encode_utf16().collect();
        SCRATCH.with(|c| {
            let mut c = c.borrow_mut();
            if !c.as_ref().is_some_and(|c| c.w >= w && c.h >= h) {
                let (pw, ph) = c.as_ref().map(|c| (c.w, c.h)).unwrap_or((0, 0));
                *c = Some(Canvas::new(w.max(pw), h.max(ph)));
            }
            let m = c.as_mut().unwrap();
            let stride = m.w as usize;
            for y in 0..h as usize { m.px()[y * stride..y * stride + w as usize].fill(0); }
            let mut at = RECT { left: r.left - x0, top: r.top - y0, right: r.right - x0, bottom: r.bottom - y0 };
            unsafe {
                SelectObject(m.dc, font);
                SetTextColor(m.dc, COLORREF(0xFFFFFF));
                DrawTextW(m.dc, &mut wide, &mut at, if single { flags | DT_NOCLIP } else { flags } | DT_NOPREFIX);
                let _ = GdiFlush();
            }
            for y in 0..h {
                for x in 0..w {
                    let p = m.px()[y as usize * stride + x as usize] & 0xFFFFFF;
                    if p != 0 { self.blend(x0 + x, y0 + y, rgb, ((p >> 16) + (p >> 8 & 255) + (p & 255)) as f32 / 765.); }
                }
            }
        });
    }
}

impl Drop for Canvas {
    fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); let _ = DeleteObject(self.bmp); let _ = DeleteDC(self.dc); } }
}

pub fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| { let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32); ((x + (y - x) * t) as u32).min(255) };
    ch(16) << 16 | ch(8) << 8 | ch(0)
}
pub fn premul(rgb: u32, a: f32) -> u32 {
    let ch = |s: u32| ((rgb >> s & 255) as f32 * a) as u32;
    ((a * 255.) as u32) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// Blue's typeface, Outfit (SIL Open Font License, assets/fonts/OFL.txt), carried inside the exe and seen by this process only.
/// Each weight is its own family for GDI, which would otherwise thicken the regular one by itself.
pub fn font(px: i32, weight: i32) -> HFONT {
    static LOADED: std::sync::Once = std::sync::Once::new();
    LOADED.call_once(|| {
        for f in [&include_bytes!("../assets/fonts/Outfit-Light.ttf")[..], include_bytes!("../assets/fonts/Outfit-Regular.ttf"), include_bytes!("../assets/fonts/Outfit-Medium.ttf")] {
            let n = 0u32;
            unsafe { AddFontMemResourceEx(f.as_ptr() as _, f.len() as u32, None, &n); }
        }
    });
    let (face, w) = match weight { ..=300 => (windows::core::w!("Outfit Light"), 300), 301..=499 => (windows::core::w!("Outfit"), 400), _ => (windows::core::w!("Outfit Medium"), 500) };
    // 6: CLEARTYPE_NATURAL_QUALITY, letters spaced as designed.
    unsafe { CreateFontW(-px, 0, 0, 0, w, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_DEFAULT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, 6, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, face) }
}

/// Windows' own icon font (Segoe MDL2 Assets, on every Windows 10 and 11): crisp glyphs, nothing to ship.
pub fn icon_font(px: i32) -> HFONT {
    let face: Vec<u16> = "Segoe MDL2 Assets\0".encode_utf16().collect();
    unsafe { CreateFontW(-px, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_DEFAULT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, CLEARTYPE_QUALITY.0 as u32, DEFAULT_PITCH.0 as u32, PCWSTR(face.as_ptr())) }
}

/// Width of one line of text.
pub fn text_width(dc: HDC, s: &str, font: HFONT) -> i32 {
    // Measured in the language it is drawn in.
    let s = &*crate::i18n::tr(s);
    let t: Vec<u16> = s.encode_utf16().collect();
    let mut sz = SIZE::default();
    unsafe { SelectObject(dc, font); let _ = GetTextExtentPoint32W(dc, &t, &mut sz); }
    sz.cx
}

/// Height the text needs at width `w`.
pub fn measure(dc: HDC, s: &str, font: HFONT, w: i32) -> i32 {
    // Measured in the language it is drawn in.
    let s = &*crate::i18n::tr(s);
    let mut t: Vec<u16> = s.encode_utf16().collect();
    let mut r = RECT { left: 0, top: 0, right: w, bottom: 0 };
    unsafe { SelectObject(dc, font); DrawTextW(dc, &mut t, &mut r, DT_WORDBREAK | DT_CALCRECT | DT_NOPREFIX); }
    r.bottom
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blob_and_text_draw_something() {
        let mut c = Canvas::new(120, 80);
        c.clear(0, 0);
        c.emblem(12., 16., 56., 1.);
        let f = font(16, 500);
        c.text("Blue", f, 0xFFFFFF, RECT { left: 70, top: 30, right: 120, bottom: 60 }, DT_LEFT);
        let px = c.px();
        assert!(px[40 * 120 + 40] >> 24 == 255, "body is opaque");
        assert!(px[0] == 0, "outside stays transparent");
        assert!(px[30 * 120 + 70..60 * 120].iter().any(|p| p >> 24 > 0));
    }
}
