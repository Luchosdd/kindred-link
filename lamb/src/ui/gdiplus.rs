use std::ffi::c_void;
use std::sync::OnceLock;

const SMOOTHING_MODE_ANTI_ALIAS: i32 = 4;
const PIXEL_OFFSET_MODE_HIGH_QUALITY: i32 = 2;
const UNIT_PIXEL: i32 = 2;
const FILL_MODE_ALTERNATE: i32 = 0;

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *const c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
}

// Declaraciones Flat API reales de gdiplus.dll
#[link(name = "gdiplus")]
extern "system" {
    fn GdipCreateFromHDC(hdc: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    fn GdipDeletePen(pen: *mut c_void) -> i32;
    fn GdipFillRectangle(
        graphics: *mut c_void,
        brush: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32;
    fn GdipFillEllipse(
        graphics: *mut c_void,
        brush: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32;
    fn GdipDrawLine(
        graphics: *mut c_void,
        pen: *mut c_void,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> i32;
    fn GdipCreatePath(brush_mode: i32, path: *mut *mut c_void) -> i32;
    fn GdipDeletePath(path: *mut c_void) -> i32;
    fn GdipAddPathArc(
        path: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> i32;
    fn GdipClosePathFigure(path: *mut c_void) -> i32;
    fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
    fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;

    #[cfg(test)]
    fn GdipCreateBitmapFromHBITMAP(
        hbm: *mut c_void,
        hpal: *mut c_void,
        bitmap: *mut *mut c_void,
    ) -> i32;
    #[cfg(test)]
    fn GdipSaveImageToFile(
        image: *mut c_void,
        filename: *const u16,
        clsid_encoder: *const Guid,
        encoder_params: *const c_void,
    ) -> i32;
    #[cfg(test)]
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

#[cfg(test)]
#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[cfg(test)]
const PNG_ENCODER_CLSID: Guid = Guid {
    data1: 0x557CF406,
    data2: 0x1A04,
    data3: 0x11D3,
    data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E],
};

/// Color ARGB empaquetado para GDI+ (`0xAARRGGBB`).
pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Color opaco RGB para GDI+.
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    argb(0xFF, r, g, b)
}

/// Convierte un color `0xAARRGGBB` a `COLORREF` (`0x00BBGGRR`) para texto GDI ClearType.
pub const fn to_colorref(argb_color: u32) -> u32 {
    let r = (argb_color >> 16) & 0xFF;
    let g = (argb_color >> 8) & 0xFF;
    let b = argb_color & 0xFF;
    (b << 16) | (g << 8) | r
}

static GDIPLUS_INIT: OnceLock<usize> = OnceLock::new();

pub fn ensure_gdiplus_started() -> bool {
    let token = *GDIPLUS_INIT.get_or_init(|| {
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: std::ptr::null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut tok: usize = 0;
        let status = unsafe { GdiplusStartup(&mut tok, &input, std::ptr::null_mut()) };
        if status == 0 {
            tok
        } else {
            0
        }
    });
    token != 0
}

/// Lienzo GDI+ con antialiasing activado sobre un `HDC` existente.
pub struct GpCanvas {
    graphics: *mut c_void,
}

impl GpCanvas {
    pub fn from_hdc(hdc: *mut c_void) -> Option<Self> {
        if hdc.is_null() || !ensure_gdiplus_started() {
            return None;
        }
        let mut graphics: *mut c_void = std::ptr::null_mut();
        unsafe {
            if GdipCreateFromHDC(hdc, &mut graphics) != 0 || graphics.is_null() {
                return None;
            }
            let _ = GdipSetSmoothingMode(graphics, SMOOTHING_MODE_ANTI_ALIAS);
            let _ = GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_MODE_HIGH_QUALITY);
        }
        Some(Self { graphics })
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        unsafe {
            let mut brush: *mut c_void = std::ptr::null_mut();
            if GdipCreateSolidFill(color, &mut brush) == 0 && !brush.is_null() {
                let _ = GdipFillRectangle(self.graphics, brush, x, y, w, h);
                let _ = GdipDeleteBrush(brush);
            }
        }
    }

    pub fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        unsafe {
            let mut brush: *mut c_void = std::ptr::null_mut();
            if GdipCreateSolidFill(color, &mut brush) == 0 && !brush.is_null() {
                let _ = GdipFillEllipse(self.graphics, brush, x, y, w, h);
                let _ = GdipDeleteBrush(brush);
            }
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
        unsafe {
            let mut pen: *mut c_void = std::ptr::null_mut();
            if GdipCreatePen1(color, width, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                let _ = GdipDrawLine(self.graphics, pen, x1, y1, x2, y2);
                let _ = GdipDeletePen(pen);
            }
        }
    }

    pub fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32) {
        unsafe {
            let path = create_round_rect_path(x, y, w, h, radius);
            if path.is_null() {
                return;
            }
            let mut brush: *mut c_void = std::ptr::null_mut();
            if GdipCreateSolidFill(color, &mut brush) == 0 && !brush.is_null() {
                let _ = GdipFillPath(self.graphics, brush, path);
                let _ = GdipDeleteBrush(brush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_and_stroke_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: u32,
        stroke: u32,
        stroke_width: f32,
    ) {
        unsafe {
            let path = create_round_rect_path(x, y, w, h, radius);
            if path.is_null() {
                return;
            }
            let mut brush: *mut c_void = std::ptr::null_mut();
            if GdipCreateSolidFill(fill, &mut brush) == 0 && !brush.is_null() {
                let _ = GdipFillPath(self.graphics, brush, path);
                let _ = GdipDeleteBrush(brush);
            }
            if stroke_width > 0.0 {
                let mut pen: *mut c_void = std::ptr::null_mut();
                if GdipCreatePen1(stroke, stroke_width, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null()
                {
                    let _ = GdipDrawPath(self.graphics, pen, path);
                    let _ = GdipDeletePen(pen);
                }
            }
            let _ = GdipDeletePath(path);
        }
    }
}

impl Drop for GpCanvas {
    fn drop(&mut self) {
        if !self.graphics.is_null() {
            unsafe {
                let _ = GdipDeleteGraphics(self.graphics);
            }
        }
    }
}

unsafe fn create_round_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> *mut c_void {
    let mut path: *mut c_void = std::ptr::null_mut();
    if GdipCreatePath(FILL_MODE_ALTERNATE, &mut path) != 0 || path.is_null() {
        return std::ptr::null_mut();
    }
    let max_r = (w.min(h) / 2.0).max(0.0);
    let r = radius.clamp(0.0, max_r);
    let d = r * 2.0;
    if d <= 0.01 {
        let _ = GdipDeletePath(path);
        return std::ptr::null_mut();
    }

    let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    let _ = GdipClosePathFigure(path);
    path
}

#[cfg(test)]
pub fn save_hbitmap_as_png(hbitmap: *mut c_void, path: &std::path::Path) -> Result<(), String> {
    if !ensure_gdiplus_started() {
        return Err("no se pudo iniciar GDI+".to_string());
    }
    let wide = crate::ui::to_wide(&path.to_string_lossy());
    unsafe {
        let mut bitmap: *mut c_void = std::ptr::null_mut();
        let status = GdipCreateBitmapFromHBITMAP(hbitmap, std::ptr::null_mut(), &mut bitmap);
        if status != 0 || bitmap.is_null() {
            return Err(format!("GdipCreateBitmapFromHBITMAP falló: {status}"));
        }
        let save_status = GdipSaveImageToFile(
            bitmap,
            wide.as_ptr(),
            &PNG_ENCODER_CLSID,
            std::ptr::null(),
        );
        let _ = GdipDisposeImage(bitmap);
        if save_status != 0 {
            return Err(format!("GdipSaveImageToFile falló: {save_status}"));
        }
    }
    Ok(())
}
