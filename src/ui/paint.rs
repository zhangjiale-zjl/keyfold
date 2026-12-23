//! A single top-down, in-memory Windows DIB provides the entire back buffer.
//! Vector shapes use GDI+ and text uses the system's hinted TrueType fonts.
use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::{Gdi::*, GdiPlus as gp};
use windows_sys::core::w;
use zeroize::{Zeroize, Zeroizing};

pub type Point = (f32, f32);
pub const HALF: f32 = 0.5;
pub const BOTH: f32 = 2.;
const BITS_PER_PIXEL: u16 = 32;
const PIXEL_BYTES: usize = 4;
const CHANNEL: u32 = 0xff;
const ALPHA: u32 = 24;
const RED: u32 = 16;
const GREEN: u32 = 8;
const CORNERS: [f32; 4] = [180., 270., 0., 90.];
const QUARTER_TURN: f32 = 90.;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

pub fn circle(cx: f32, cy: f32, r: f32) -> Rect {
    rect(cx - r, cy - r, r * BOTH, r * BOTH)
}

impl Rect {
    pub fn inset(self, dx: f32, dy: f32) -> Self {
        rect(self.x + dx, self.y + dy, self.w - dx * BOTH, self.h - dy * BOTH)
    }

    pub fn offset(self, dx: f32, dy: f32) -> Self {
        rect(self.x + dx, self.y + dy, self.w, self.h)
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn cx(self) -> f32 {
        self.x + self.w * HALF
    }

    pub fn cy(self) -> f32 {
        self.y + self.h * HALF
    }

    pub fn contains(self, (x, y): Point) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let w = self.right().min(other.right()) - x;
        let h = self.bottom().min(other.bottom()) - y;
        rect(x, y, w.max(0.), h.max(0.))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color(u32);

impl Color {
    pub const fn rgb(value: u32) -> Self {
        Self((CHANNEL << ALPHA) | value)
    }

    pub const fn alpha(self, a: u8) -> Self {
        Self((self.0 & !(CHANNEL << ALPHA)) | ((a as u32) << ALPHA))
    }

    pub fn mix(self, to: Self, t: f32) -> Self {
        let part = |shift: u32| {
            let x = ((self.0 >> shift) & CHANNEL) as f32;
            let y = ((to.0 >> shift) & CHANNEL) as f32;
            ((x + (y - x) * t.clamp(0., 1.)).round() as u32) << shift
        };
        Self(part(ALPHA) | part(RED) | part(GREEN) | part(0))
    }

    fn bgr(self) -> u32 {
        let [_, r, g, b] = self.0.to_be_bytes();
        u32::from_le_bytes([r, g, b, 0])
    }
}

#[derive(Copy, Clone, Debug, Hash, PartialEq, Eq)]
pub enum Font {
    Body(i32),
    Bold(i32),
    Wordmark(i32),
    Number(i32),
    Mono(i32),
}

impl Font {
    fn create(self, scale: f32) -> HFONT {
        let (face, size, weight) = match self {
            Self::Body(n) => (w!("Microsoft YaHei UI"), n, FW_NORMAL),
            Self::Bold(n) => (w!("Microsoft YaHei UI"), n, FW_BOLD),
            Self::Wordmark(n) => (w!("Segoe UI"), n, FW_BOLD),
            Self::Number(n) => (w!("Bahnschrift"), n, FW_NORMAL),
            Self::Mono(n) => (w!("Cascadia Mono"), n, FW_NORMAL),
        };
        // SAFETY: these are static, NUL-terminated face names.
        unsafe {
            CreateFontW(
                -(size as f32 * scale).round() as i32,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                OUT_TT_PRECIS.into(),
                CLIP_DEFAULT_PRECIS.into(),
                CLEARTYPE_QUALITY.into(),
                DEFAULT_PITCH.into(),
                face,
            )
        }
    }
}

#[derive(Copy, Clone)]
pub enum Align {
    Left,
    Center,
    Right,
    Wrap,
    Raw,
}

pub struct Graphics(usize);

impl Graphics {
    pub fn start() -> Option<Self> {
        let mut token = 0;
        let input =
            gp::GdiplusStartupInput { GdiplusVersion: 1, SuppressExternalCodecs: 1, ..Default::default() };
        // SAFETY: the token is retained until the UI and its canvases drop.
        let status = unsafe { gp::GdiplusStartup(&mut token, &input, null_mut()) };
        if status == gp::Ok { Some(Self(token)) } else { None }
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        // SAFETY: startup succeeded and the token has one owner.
        unsafe {
            gp::GdiplusShutdown(self.0);
        }
    }
}

pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    graphics: *mut gp::GpGraphics,
    fonts: RefCell<HashMap<Font, HFONT>>,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
}

fn point((x, y): Point) -> gp::PointF {
    gp::PointF { X: x, Y: y }
}

impl Canvas {
    pub fn new(width: i32, height: i32, scale: f32) -> Option<Self> {
        if width <= 0 || height <= 0 || !scale.is_finite() || scale <= 0. {
            return None;
        }
        // SAFETY: each failed construction releases all handles it acquired.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: BITS_PER_PIXEL,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            let mut graphics = null_mut();
            if previous.is_null() || gp::GdipCreateFromHDC(dc, &mut graphics) != gp::Ok {
                SelectObject(dc, previous);
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            gp::GdipSetSmoothingMode(graphics, gp::SmoothingModeAntiAlias);
            gp::GdipSetPixelOffsetMode(graphics, gp::PixelOffsetModeHalf);
            gp::GdipScaleWorldTransform(graphics, scale, scale, gp::MatrixOrderAppend);
            SetBkMode(dc, TRANSPARENT as i32);
            Some(Self {
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                graphics,
                fonts: RefCell::default(),
                width,
                height,
                scale,
            })
        }
    }

    pub fn bounds(&self) -> Rect {
        rect(0., 0., self.width as f32 / self.scale, self.height as f32 / self.scale)
    }

    fn px(&self, n: f32) -> i32 {
        (n * self.scale).round() as i32
    }

    fn native(&self, r: Rect) -> RECT {
        RECT { left: self.px(r.x), top: self.px(r.y), right: self.px(r.right()), bottom: self.px(r.bottom()) }
    }

    fn flush(&self) {
        // SAFETY: handles belong to the current UI thread.
        unsafe {
            gp::GdipFlush(self.graphics, gp::FlushIntentionSync);
            GdiFlush();
        }
    }

    /// # Safety
    /// The destination must be a valid, writable DC for the duration of this call.
    pub unsafe fn present(&self, destination: HDC) {
        self.flush();
        // SAFETY: caller provides a valid target, source is owned by the canvas.
        unsafe {
            BitBlt(destination, 0, 0, self.width, self.height, self.dc, 0, 0, SRCCOPY);
        }
    }

    pub fn blit(&self, source: &Canvas, x: f32, y: f32) {
        // SAFETY: the destination is this canvas's own DC.
        unsafe {
            source.flush();
            BitBlt(self.dc, self.px(x), self.px(y), source.width, source.height, source.dc, 0, 0, SRCCOPY);
        }
    }

    pub fn snapshot_bgra(&self) -> Vec<u8> {
        self.flush();
        // SAFETY: a top-down, 32-bit DIB uses exactly width*height*4 bytes.
        unsafe { std::slice::from_raw_parts(self.bits, self.byte_len()).to_vec() }
    }

    fn byte_len(&self) -> usize {
        self.width as usize * self.height as usize * PIXEL_BYTES
    }

    pub fn clip(&self, r: Rect, draw: impl FnOnce()) {
        let clip = self.native(r);
        // SAFETY: saved state is restored on the same UI thread.
        unsafe {
            let saved = SaveDC(self.dc);
            let mut state = 0;
            gp::GdipSaveGraphics(self.graphics, &mut state);
            IntersectClipRect(self.dc, clip.left, clip.top, clip.right, clip.bottom);
            gp::GdipSetClipRect(self.graphics, r.x, r.y, r.w, r.h, gp::CombineModeIntersect);
            draw();
            gp::GdipRestoreGraphics(self.graphics, state);
            RestoreDC(self.dc, saved);
        }
    }

    fn font(&self, face: Font) -> HFONT {
        *self.fonts.borrow_mut().entry(face).or_insert_with(|| face.create(self.scale))
    }

    pub fn measure(&self, text: &str, face: Font) -> f32 {
        if text.is_empty() {
            return 0.;
        }
        let text = utf16(text);
        let mut size = SIZE::default();
        // SAFETY: GDI only reads the provided number of UTF-16 code units.
        unsafe {
            let prev = SelectObject(self.dc, self.font(face));
            GetTextExtentPoint32W(self.dc, text.as_ptr(), text.len() as i32, &mut size);
            SelectObject(self.dc, prev);
        }
        size.cx as f32 / self.scale
    }

    pub fn text(&self, text: &str, r: Rect, face: Font, color: Color, align: Align) {
        if text.is_empty() || r.w <= 0. || r.h <= 0. {
            return;
        }
        let mut area = self.native(r);
        let single = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
        let flags = DT_NOPREFIX
            | match align {
                Align::Left => single,
                Align::Center => single | DT_CENTER,
                Align::Right => single | DT_RIGHT,
                Align::Wrap => DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS,
                Align::Raw => DT_SINGLELINE | DT_VCENTER,
            };
        let wide = utf16(text);
        // SAFETY: no DT_MODIFYSTRING, the buffer stays alive for DrawTextW.
        unsafe {
            let prev = SelectObject(self.dc, self.font(face));
            SetTextColor(self.dc, color.bgr());
            DrawTextW(self.dc, wide.as_ptr(), wide.len() as i32, &mut area, flags);
            SelectObject(self.dc, prev);
        }
    }

    fn solid(&self, color: Color, draw: impl FnOnce(*mut gp::GpBrush)) {
        let mut brush = null_mut();
        // SAFETY: a GpSolidFill is a GpBrush. No handles escape the callback.
        unsafe {
            if gp::GdipCreateSolidFill(color.0, &mut brush) == gp::Ok {
                draw(brush.cast());
                gp::GdipDeleteBrush(brush.cast());
            }
        }
    }

    fn gradient(&self, from: Point, to: Point, a: Color, b: Color, draw: impl FnOnce(*mut gp::GpBrush)) {
        let mut brush = null_mut();
        // SAFETY: GDI+ copies the points and the brush lives for the callback.
        unsafe {
            if gp::GdipCreateLineBrush(&point(from), &point(to), a.0, b.0, gp::WrapModeTileFlipXY, &mut brush)
                == gp::Ok
            {
                draw(brush.cast());
                gp::GdipDeleteBrush(brush.cast());
            }
        }
    }

    fn stroke(&self, color: Color, width: f32, draw: impl FnOnce(*mut gp::GpPen)) {
        let mut pen = null_mut();
        // SAFETY: pens are created and freed on this thread.
        unsafe {
            if gp::GdipCreatePen1(color.0, width, gp::UnitWorld, &mut pen) == gp::Ok {
                gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
                gp::GdipSetPenLineCap197819(pen, gp::LineCapRound, gp::LineCapRound, gp::DashCapRound);
                draw(pen);
                gp::GdipDeletePen(pen);
            }
        }
    }

    fn rounded(&self, r: Rect, radius: f32, draw: impl FnOnce(*mut gp::GpPath)) {
        let mut path = null_mut();
        let d = (radius * BOTH).min(r.w).min(r.h);
        let points =
            [(r.x, r.y), (r.right() - d, r.y), (r.right() - d, r.bottom() - d), (r.x, r.bottom() - d)];
        // SAFETY: the path is fully owned and disposed here.
        unsafe {
            if gp::GdipCreatePath(gp::FillModeWinding, &mut path) == gp::Ok {
                for ((x, y), angle) in points.into_iter().zip(CORNERS) {
                    gp::GdipAddPathArc(path, x, y, d, d, angle, QUARTER_TURN);
                }
                gp::GdipClosePathFigure(path);
                draw(path);
                gp::GdipDeletePath(path);
            }
        }
    }

    pub fn fill(&self, r: Rect, color: Color) {
        self.solid(color, |b| unsafe {
            gp::GdipFillRectangle(self.graphics, b, r.x, r.y, r.w, r.h);
        });
    }

    pub fn round(&self, r: Rect, radius: f32, color: Color) {
        self.rounded(r, radius, |p| {
            self.solid(color, |b| unsafe {
                gp::GdipFillPath(self.graphics, b, p);
            })
        });
    }

    pub fn border(&self, r: Rect, radius: f32, color: Color, width: f32) {
        self.rounded(r, radius, |p| {
            self.stroke(color, width, |s| unsafe {
                gp::GdipDrawPath(self.graphics, s, p);
            })
        });
    }

    pub fn fade(&self, r: Rect, from: Color, to: Color) {
        self.gradient((r.cx(), r.y), (r.cx(), r.bottom()), from, to, |b| unsafe {
            gp::GdipFillRectangle(self.graphics, b, r.x, r.y, r.w, r.h);
        });
    }

    pub fn disc(&self, r: Rect, color: Color) {
        self.solid(color, |b| unsafe {
            gp::GdipFillEllipse(self.graphics, b, r.x, r.y, r.w, r.h);
        });
    }

    pub fn metal(&self, r: Rect, from: Color, to: Color) {
        self.gradient((r.x, r.y), (r.right(), r.bottom()), from, to, |b| unsafe {
            gp::GdipFillEllipse(self.graphics, b, r.x, r.y, r.w, r.h);
        });
    }

    pub fn ring(&self, r: Rect, color: Color, width: f32) {
        self.stroke(color, width, |s| unsafe {
            gp::GdipDrawEllipse(self.graphics, s, r.x, r.y, r.w, r.h);
        });
    }

    pub fn arc(&self, r: Rect, start: f32, sweep: f32, color: Color, width: f32) {
        self.stroke(color, width, |s| unsafe {
            gp::GdipDrawArc(self.graphics, s, r.x, r.y, r.w, r.h, start, sweep);
        });
    }

    pub fn line(&self, from: Point, to: Point, color: Color, width: f32) {
        self.stroke(color, width, |s| unsafe {
            gp::GdipDrawLine(self.graphics, s, from.0, from.1, to.0, to.1);
        });
    }

    pub fn path(&self, vertices: &[Point], color: Color, width: f32) {
        let points: Vec<_> = vertices.iter().copied().map(point).collect();
        self.stroke(color, width, |s| unsafe {
            gp::GdipDrawLines(self.graphics, s, points.as_ptr(), points.len() as i32);
        });
    }

    pub fn polygon(&self, vertices: &[Point], color: Color) {
        let points: Vec<_> = vertices.iter().copied().map(point).collect();
        self.solid(color, |b| unsafe {
            gp::GdipFillPolygon2(self.graphics, b, points.as_ptr(), points.len() as i32);
        });
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        self.flush();
        // SAFETY: release objects in reverse construction order after wiping
        // the DIB, which may contain a short-lived rendering of a secret.
        unsafe {
            gp::GdipDeleteGraphics(self.graphics);
            std::slice::from_raw_parts_mut(self.bits, self.byte_len()).zeroize();
            for &font in self.fonts.get_mut().values() {
                DeleteObject(font);
            }
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub fn utf16(text: &str) -> Zeroizing<Vec<u16>> {
    let mut result = Zeroizing::new(Vec::with_capacity(text.len() + 1));
    result.extend(text.encode_utf16());
    result
}
