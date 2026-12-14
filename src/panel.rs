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
const HEIGHT: f32 = 232.0;
const SHADOW: f32 = 26.0;
const CLOUDS: [(f32, f32, f32); 8] = [
    (10.0, 46.0, 30.0),
    (52.0, 34.0, 34.0),
    (98.0, 44.0, 28.0),
    (138.0, 30.0, 36.0),
    (188.0, 40.0, 32.0),
    (232.0, 28.0, 36.0),
    (278.0, 42.0, 32.0),
    (306.0, 50.0, 24.0),
];

const PARGB: i32 = 0x000E_200B;
const WHITE: u32 = 0xFFFF_FFFF;
const BLUE: u32 = 0xFF1C_7DF0;
const SKY: u32 = 0xFF8F_D3FF;
const INK: u32 = 0xFF14_345F;
const GRAY: u32 = 0xFF7C_8EA6;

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
    rect(16.0 + i as f32 * 45.5, 122.0, 40.5, 31.0)
}

fn row(i: usize) -> RectF {
    rect(16.0, 159.0 + i as f32 * 32.0, 268.0, 32.0)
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

        self.sky();
        match view.fps {
            Some(fps) => self.number(&fps.to_string()),
            None => {
                let area = rect(108.0, 14.0, 178.0, 56.0);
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
            let (ink, top, bottom) = match (cap == view.cap, hover == Some(Hit::Cap(cap))) {
                (true, _) => (WHITE, 0xFF3D_9BFF, 0xFF0F_62D8),
                (_, true) => (0xFF1B_5FB8, 0xFFCB_E5FF, 0xFFCB_E5FF),
                _ => (0xFF1B_5FB8, 0xFFE6_F3FF, 0xFFE6_F3FF),
            };
            self.fill(button(i), 9.0, top, bottom);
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
        let ink = |hit| if hover == Some(hit) { BLUE } else { INK };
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

    fn sky(&self) {
        unsafe { GdipGraphicsClear(self.canvas, 0) };
        for step in 0..11 {
            let grow = 20.0 - step as f32 * 2.0;
            let (width, height) = (WIDTH + grow * 2.0, HEIGHT + grow * 2.0);
            let area = rect(-grow, 6.0 - grow, width, height);
            self.fill(area, 14.0 + grow, 0x0500_0000, 0x0500_0000);
        }
        self.fill(rect(0.0, 0.0, WIDTH, HEIGHT), 14.0, BLUE, SKY);
        unsafe { GdipSetClipRect(self.canvas, 0.0, 0.0, WIDTH, HEIGHT, CombineModeReplace) };
        self.clouds(-16.0, 66.0, 0x59FF_FFFF);
        self.clouds(0.0, 84.0, WHITE);
        unsafe { GdipResetClip(self.canvas) };
        self.fill(rect(0.0, 118.0, WIDTH, 40.0), 0.0, WHITE, WHITE);
        self.fill(rect(0.0, 130.0, WIDTH, HEIGHT - 130.0), 14.0, WHITE, WHITE);
        unsafe { GdipDrawImageRect(self.canvas, self.logo.cast(), 14.0, 13.0, 84.0, 70.0) };
    }

    fn clouds(&self, left: f32, top: f32, color: u32) {
        unsafe {
            let mut path = null_mut();
            GdipCreatePath(FillModeWinding, &mut path);
            for (x, y, r) in CLOUDS {
                GdipAddPathEllipse(path, left + x - r, top + y - r, r * 2.0, r * 2.0);
            }
            self.paint(path, color);
            GdipDeletePath(path);
        }
    }

    fn number(&self, number: &str) {
        let text: Vec<u16> = number.encode_utf16().collect();
        let (len, area) = (text.len() as i32, rect(90.0, 2.0, 204.0, 76.0));
        unsafe {
            let (family, format) = (family(BLACK_FONT), format(StringAlignmentFar));
            let (mut path, mut pen) = (null_mut(), null_mut());
            GdipCreatePath(FillModeWinding, &mut path);
            GdipAddPathString(
                path,
                text.as_ptr(),
                len,
                family,
                FontStyleBold,
                54.0,
                &area,
                format,
            );
            GdipCreatePen1(0xFF0A_4FC4, 9.0, UnitWorld, &mut pen);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawPath(self.canvas, pen, path);
            self.paint(path, WHITE);
            GdipDeletePen(pen);
            GdipDeletePath(path);
            GdipDeleteStringFormat(format);
            GdipDeleteFontFamily(family);
        }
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
        let (x, color) = if on {
            (268.0, BLUE)
        } else {
            (254.0, 0xFFBC_D3EA)
        };
        self.fill(rect(252.0, area.Y + 7.0, 32.0, 18.0), 9.0, color, color);
        self.fill(rect(x, area.Y + 9.0, 14.0, 14.0), 7.0, WHITE, WHITE);
    }

    fn fill(&self, area: RectF, radius: f32, top: u32, bottom: u32) {
        let (x, y, d) = (area.X, area.Y, radius * 2.0);
        let (right, low) = (x + area.Width - d, y + area.Height - d);
        unsafe {
            let mut path = null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            if radius == 0.0 {
                GdipAddPathRectangle(path, x, y, area.Width, area.Height);
            } else {
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, right, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, right, low, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, low, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
            }
            if top == bottom {
                self.paint(path, top);
            } else {
                let from = PointF { X: 0.0, Y: y - 1.0 };
                let to = PointF {
                    X: 0.0,
                    Y: y + area.Height + 1.0,
                };
                let mut brush = null_mut();
                GdipCreateLineBrush(&from, &to, top, bottom, WrapModeTileFlipXY, &mut brush);
                GdipFillPath(self.canvas, brush.cast(), path);
                GdipDeleteBrush(brush.cast());
            }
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
