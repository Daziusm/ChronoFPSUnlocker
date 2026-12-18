use crate::engine::UNLIMITED;
use std::ffi::c_void;
use std::mem::zeroed;
use std::ptr::null_mut;
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Shell::SHCreateMemStream;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CAPS: [u32; 6] = [60, 120, 144, 165, 240, UNLIMITED];
pub const AWAY: u32 = 30;

const LEFT: f32 = 22.0;
const TOP: f32 = 18.0;
const WIDTH: f32 = 300.0;
const HEIGHT: f32 = 236.0;
const SHADOW: f32 = 26.0;
const ROUND: f32 = 12.0;

const PARGB: i32 = 0x000E_200B;
const WHITE: u32 = 0xFFFF_FFFF;
const BLACK: u32 = 0xFF0C_0D0E;
const CARD: u32 = 0xFF23_2527;
const TEXT: u32 = 0xFFD5_D7DA;
const GRAY: u32 = 0xFF8D_9196;
const EDGE: u32 = 0xFF3C_4044;

const BLACK_FONT: *const u16 = w!("Segoe UI Black");
const BOLD_FONT: *const u16 = w!("Segoe UI Semibold");
const FONT: *const u16 = w!("Segoe UI");

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Cap(u32),
    Monitor,
    Power,
}

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub fps: Option<u32>,
    pub note: &'static str,
    pub cap: u32,
    pub hertz: u32,
    pub match_monitor: bool,
    pub save_power: bool,
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF {
        X: x,
        Y: y,
        Width: width,
        Height: height,
    }
}

fn button(i: usize) -> RectF {
    rect(16.0 + i as f32 * 45.5, 128.0, 40.5, 31.0)
}

fn row(i: usize) -> RectF {
    rect(16.0, 163.0 + i as f32 * 33.0, 268.0, 33.0)
}

fn hit(x: f32, y: f32) -> Option<Hit> {
    let inside = |area: RectF| {
        (area.X..area.X + area.Width).contains(&x) && (area.Y..area.Y + area.Height).contains(&y)
    };
    if inside(row(0)) {
        return Some(Hit::Monitor);
    }
    if inside(row(1)) {
        return Some(Hit::Power);
    }
    let i = (0..CAPS.len()).find(|i| inside(button(*i)))?;
    Some(Hit::Cap(CAPS[i]))
}

pub struct Panel {
    window: HWND,
    corner: POINT,
    size: SIZE,
    scale: f32,
    shown: Option<(View, Option<Hit>)>,
    gdiplus: usize,
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    image: *mut GpBitmap,
    canvas: *mut GpGraphics,
    logo: *mut GpBitmap,
}

impl Panel {
    pub fn new(window: HWND) -> Panel {
        unsafe {
            let mut area: RECT = zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0);
            let (x, y) = (area.right, area.bottom);
            let flags = SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(window, HWND_TOPMOST, x - 1, y - 1, 0, 0, flags);
            let scale = GetDpiForWindow(window) as f32 / 96.0;
            let cx = ((LEFT * 2.0 + WIDTH) * scale) as i32;
            let cy = ((TOP + HEIGHT + SHADOW) * scale) as i32;

            let mut gdiplus = 0;
            let mut start: GdiplusStartupInput = zeroed();
            start.GdiplusVersion = 1;
            GdiplusStartup(&mut gdiplus, &start, null_mut());

            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = cx;
            info.bmiHeader.biHeight = -cy;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let dc = CreateCompatibleDC(null_mut());
            let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, dib);

            let (mut image, mut canvas) = (null_mut(), null_mut());
            GdipCreateBitmapFromScan0(cx, cy, cx * 4, PARGB, bits.cast(), &mut image);
            GdipGetImageGraphicsContext(image.cast(), &mut canvas);
            GdipSetSmoothingMode(canvas, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(canvas, PixelOffsetModeHalf);
            GdipSetTextRenderingHint(canvas, TextRenderingHintAntiAlias);
            GdipSetInterpolationMode(canvas, InterpolationModeHighQualityBicubic);
            GdipScaleWorldTransform(canvas, scale, scale, MatrixOrderPrepend);
            GdipTranslateWorldTransform(canvas, LEFT, TOP, MatrixOrderPrepend);

            Panel {
                window,
                corner: POINT {
                    x: x - cx,
                    y: y - cy,
                },
                size: SIZE { cx, cy },
                scale,
                shown: None,
                gdiplus,
                dc,
                dib,
                old,
                image,
                canvas,
                logo: logo(),
            }
        }
    }

    pub fn hit(&self, x: i16, y: i16) -> Option<Hit> {
        hit(x as f32 / self.scale - LEFT, y as f32 / self.scale - TOP)
    }

    pub fn draw(&mut self, view: View) {
        let mut mouse = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut mouse) };
        let (x, y) = (mouse.x - self.corner.x, mouse.y - self.corner.y);
        let hover = self.hit(x as i16, y as i16);
        if self.shown == Some((view, hover)) {
            return;
        }
        self.shown = Some((view, hover));

        self.card();
        match view.fps {
            Some(fps) => self.number(&fps.to_string()),
            None => {
                let area = rect(96.0, 26.0, 190.0, 56.0);
                self.text(
                    view.note,
                    area,
                    BOLD_FONT,
                    15.0,
                    WHITE,
                    StringAlignmentCenter,
                );
            }
        }
        for (i, cap) in CAPS.into_iter().enumerate() {
            let (ink, color) = match (cap == view.cap, hover == Some(Hit::Cap(cap))) {
                (true, _) => (BLACK, WHITE),
                (_, true) => (WHITE, EDGE),
                _ => (TEXT, BLACK),
            };
            self.round(button(i), 7.0, color, EDGE);
            let name = match cap {
                UNLIMITED => "∞".into(),
                _ => cap.to_string(),
            };
            self.text(
                &name,
                button(i),
                BOLD_FONT,
                13.5,
                ink,
                StringAlignmentCenter,
            );
        }
        let ink = |hit| if hover == Some(hit) { WHITE } else { TEXT };
        let hertz = format!("{} Hz", view.hertz);
        let away = format!("{AWAY} FPS");
        self.switch(
            0,
            "Match my monitor",
            &hertz,
            view.match_monitor,
            ink(Hit::Monitor),
        );
        self.switch(
            1,
            "Save power when tabbed out",
            &away,
            view.save_power,
            ink(Hit::Power),
        );
        self.show();
    }

    fn show(&self) {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let (to, size, from) = (&self.corner, &self.size, &POINT { x: 0, y: 0 });
        let screen = null_mut();
        unsafe {
            UpdateLayeredWindow(
                self.window,
                screen,
                to,
                size,
                self.dc,
                from,
                0,
                &blend,
                ULW_ALPHA,
            )
        };
    }

    fn card(&self) {
        unsafe { GdipGraphicsClear(self.canvas, 0) };
        for step in 0..11 {
            let grow = 20.0 - step as f32 * 2.0;
            let (width, height) = (WIDTH + grow * 2.0, HEIGHT + grow * 2.0);
            let area = rect(-grow, 6.0 - grow, width, height);
            self.round(area, ROUND + grow, 0x0500_0000, 0);
        }
        let panel = rect(0.0, 0.0, WIDTH, HEIGHT);
        unsafe {
            let path = outline(panel, ROUND);
            let (from, to) = (PointF { X: 0.0, Y: 0.0 }, PointF { X: 200.0, Y: 157.0 });
            let mut brush = null_mut();
            GdipCreateLineBrush(&from, &to, EDGE, BLACK, WrapModeTileFlipXY, &mut brush);
            GdipFillPath(self.canvas, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
            GdipDeletePath(path);

            let (d, low) = (ROUND * 2.0, HEIGHT - ROUND * 2.0);
            let mut path = null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            GdipAddPathLine(path, 0.0, 124.0, WIDTH, 102.0);
            GdipAddPathArc(path, WIDTH - d, low, d, d, 0.0, 90.0);
            GdipAddPathArc(path, 0.0, low, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
            self.paint(path, CARD);
            GdipDeletePath(path);
            GdipDrawImageRect(self.canvas, self.logo.cast(), 24.0, 15.0, 57.0, 76.2);
        }
        self.round(
            rect(0.5, 0.5, WIDTH - 1.0, HEIGHT - 1.0),
            ROUND,
            0,
            0x22FF_FFFF,
        );
    }

    fn number(&self, number: &str) {
        let mut state = 0;
        unsafe {
            GdipSaveGraphics(self.canvas, &mut state);
            GdipTranslateWorldTransform(self.canvas, 230.0, 60.0, MatrixOrderPrepend);
            GdipRotateWorldTransform(self.canvas, -4.0, MatrixOrderPrepend);
        }
        let area = rect(-140.0, -44.0, 204.0, 80.0);
        self.text(number, area, BLACK_FONT, 58.0, WHITE, StringAlignmentFar);
        unsafe { GdipRestoreGraphics(self.canvas, state) };
    }

    fn switch(&self, i: usize, name: &str, detail: &str, on: bool, ink: u32) {
        let area = row(i);
        let left = RectF { X: 13.0, ..area };
        self.text(name, left, BOLD_FONT, 13.5, ink, StringAlignmentNear);
        let right = RectF {
            Width: 230.0,
            ..area
        };
        self.text(detail, right, FONT, 12.0, GRAY, StringAlignmentFar);
        let (x, track, knob) = if on {
            (268.0, WHITE, CARD)
        } else {
            (254.0, 0xFF45_494D, 0xFFA9_ADB2)
        };
        self.round(rect(252.0, area.Y + 7.0, 32.0, 18.0), 9.0, track, 0);
        self.round(rect(x, area.Y + 9.0, 14.0, 14.0), 7.0, knob, 0);
    }

    fn round(&self, area: RectF, radius: f32, color: u32, edge: u32) {
        unsafe {
            let path = outline(area, radius);
            self.paint(path, color);
            let mut pen = null_mut();
            GdipCreatePen1(edge, 1.0, UnitWorld, &mut pen);
            GdipDrawPath(self.canvas, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }

    unsafe fn paint(&self, path: *mut GpPath, color: u32) {
        let mut brush = null_mut();
        GdipCreateSolidFill(color, &mut brush);
        GdipFillPath(self.canvas, brush.cast(), path);
        GdipDeleteBrush(brush.cast());
    }

    fn text(
        &self,
        text: &str,
        area: RectF,
        font: *const u16,
        size: f32,
        color: u32,
        align: StringAlignment,
    ) {
        let text: Vec<u16> = text.encode_utf16().collect();
        let (at, len) = (text.as_ptr(), text.len() as i32);
        unsafe {
            let (family, format) = (family(font), format(align));
            let (mut font, mut brush) = (null_mut(), null_mut());
            GdipCreateFont(family, size, FontStyleRegular, UnitWorld, &mut font);
            GdipCreateSolidFill(color, &mut brush);
            GdipDrawString(self.canvas, at, len, font, &area, format, brush.cast());
            GdipDeleteBrush(brush.cast());
            GdipDeleteFont(font);
            GdipDeleteStringFormat(format);
            GdipDeleteFontFamily(family);
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.logo.cast());
            GdipDeleteGraphics(self.canvas);
            GdipDisposeImage(self.image.cast());
            SelectObject(self.dc, self.old);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
            GdiplusShutdown(self.gdiplus);
        }
    }
}

unsafe fn outline(area: RectF, radius: f32) -> *mut GpPath {
    let (x, y, d) = (area.X, area.Y, radius * 2.0);
    let (right, low) = (x + area.Width - d, y + area.Height - d);
    let mut path = null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, right, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, right, low, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, low, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    path
}

unsafe fn logo() -> *mut GpBitmap {
    let file = include_bytes!("../assets/logo.png");
    let mut logo = null_mut();
    let stream: *mut c_void = SHCreateMemStream(file.as_ptr(), file.len() as u32).cast();
    GdipCreateBitmapFromStream(stream.cast(), &mut logo);
    let methods = *(stream as *const *const unsafe extern "system" fn(*mut c_void) -> u32);
    let release = *methods.add(2);
    release(stream);
    logo
}

unsafe fn family(name: *const u16) -> *mut GpFontFamily {
    let mut family = null_mut();
    if GdipCreateFontFamilyFromName(name, null_mut(), &mut family) != Ok {
        GdipGetGenericFontFamilySansSerif(&mut family);
    }
    family
}

unsafe fn format(align: StringAlignment) -> *mut GpStringFormat {
    let mut format = null_mut();
    GdipCreateStringFormat(0, 0, &mut format);
    GdipSetStringFormatAlign(format, align);
    GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
    format
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits() {
        let at = |area: RectF| hit(area.X + area.Width / 2.0, area.Y + area.Height / 2.0);
        for (i, cap) in CAPS.into_iter().enumerate() {
            assert_eq!(at(button(i)), Some(Hit::Cap(cap)));
        }
        assert_eq!(at(row(0)), Some(Hit::Monitor));
        assert_eq!(at(row(1)), Some(Hit::Power));
        assert_eq!(hit(150.0, 60.0), None);
        assert_eq!(hit(-5.0, 130.0), None);
    }
}
