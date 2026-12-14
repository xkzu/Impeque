//! Sonda de OpenGL: crea un contexto de prueba en una ventana oculta y lee qué driver responde.
//!
//! La decisión de qué hacer con el resultado vive en [`crate::renderer`], que no tiene `unsafe`.
//! Aquí solo se habla con Windows, y cada recurso se libera con una guarda aunque un paso falle.

use std::ffi::CStr;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{GetDC, HDC, ReleaseDC};
use windows::Win32::Graphics::OpenGL::{
    ChoosePixelFormat, GL_RENDERER, GL_VERSION, HGLRC, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW,
    PFD_MAIN_PLANE, PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR, SetPixelFormat,
    glGetString, wglCreateContext, wglDeleteContext, wglMakeCurrent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
};
use windows::core::w;

use crate::renderer::GlInfo;

/// Bits de color del formato de pixel de prueba (RGBA de 8 bits por canal).
const COLOR_BITS: u8 = 32;

/// Crea un contexto OpenGL de prueba y devuelve versión y renderer del driver.
///
/// `None` si cualquier paso falla: sin driver, sin formato de pixel compatible o sin contexto.
/// La ventana nunca se muestra y se destruye antes de volver.
#[must_use]
pub fn probe_opengl() -> Option<GlInfo> {
    let window = HiddenWindow::new()?;
    let dc = WindowDc::new(window.0)?;
    set_pixel_format(dc.hdc)?;
    let context = GlContext::new(dc.hdc)?;
    let info = GlInfo {
        version: gl_string(GL_VERSION)?,
        renderer: gl_string(GL_RENDERER)?,
    };
    drop(context);
    Some(info)
}

fn set_pixel_format(hdc: HDC) -> Option<()> {
    let pfd = PIXELFORMATDESCRIPTOR {
        nSize: u16::try_from(size_of::<PIXELFORMATDESCRIPTOR>()).ok()?,
        nVersion: 1,
        dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
        iPixelType: PFD_TYPE_RGBA,
        cColorBits: COLOR_BITS,
        iLayerType: PFD_MAIN_PLANE.0.cast_unsigned(),
        ..Default::default()
    };
    // SAFETY: `hdc` es el DC vivo de la ventana de prueba y `pfd` vive durante la llamada.
    let format = unsafe { ChoosePixelFormat(hdc, &raw const pfd) };
    if format == 0 {
        log::info!("OpenGL: sin formato de pixel compatible");
        return None;
    }
    // SAFETY: igual que arriba; `format` lo acaba de devolver `ChoosePixelFormat` para este DC.
    unsafe { SetPixelFormat(hdc, format, &raw const pfd) }
        .inspect_err(|e| log::info!("OpenGL: no se pudo fijar el formato de pixel: {e}"))
        .ok()
}

/// Lee una cadena de `glGetString` con el contexto de prueba activo.
fn gl_string(name: u32) -> Option<String> {
    // SAFETY: solo se llama con un contexto actual (lo garantiza `probe_opengl`).
    let ptr = unsafe { glGetString(name) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: OpenGL devuelve una cadena terminada en nulo, válida mientras viva el contexto;
    // se copia de inmediato.
    let text = unsafe { CStr::from_ptr(ptr.cast()) };
    Some(text.to_string_lossy().into_owned())
}

/// Ventana emergente de 1×1 que nunca se muestra (sin `WS_VISIBLE`).
struct HiddenWindow(HWND);

impl HiddenWindow {
    fn new() -> Option<Self> {
        // SAFETY: "STATIC" es una clase predefinida del sistema; las cadenas son literales
        // terminados en nulo y no hay ventana padre ni parámetros extra.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("impeque-opengl"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
        };
        hwnd.inspect_err(|e| log::info!("OpenGL: no se pudo crear la ventana de prueba: {e}"))
            .ok()
            .map(Self)
    }
}

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: la ventana la creó este mismo hilo y se destruye una sola vez.
        if let Err(e) = unsafe { DestroyWindow(self.0) } {
            log::warn!("OpenGL: no se pudo destruir la ventana de prueba: {e}");
        }
    }
}

/// DC de la ventana de prueba; se libera antes que la ventana (orden inverso de creación).
struct WindowDc {
    hwnd: HWND,
    hdc: HDC,
}

impl WindowDc {
    fn new(hwnd: HWND) -> Option<Self> {
        // SAFETY: `hwnd` es una ventana viva de este hilo.
        let hdc = unsafe { GetDC(Some(hwnd)) };
        if hdc.is_invalid() {
            log::info!("OpenGL: sin DC para la ventana de prueba");
            return None;
        }
        Some(Self { hwnd, hdc })
    }
}

impl Drop for WindowDc {
    fn drop(&mut self) {
        // SAFETY: `hdc` se obtuvo con `GetDC` de esta misma ventana y se libera una sola vez.
        unsafe { ReleaseDC(Some(self.hwnd), self.hdc) };
    }
}

/// Contexto OpenGL de prueba, activo en este hilo mientras vive.
struct GlContext(HGLRC);

impl GlContext {
    fn new(hdc: HDC) -> Option<Self> {
        // SAFETY: `hdc` ya tiene un formato de pixel con soporte de OpenGL.
        let hglrc = unsafe { wglCreateContext(hdc) }
            .inspect_err(|e| log::info!("OpenGL: no se pudo crear el contexto: {e}"))
            .ok()?;
        let context = Self(hglrc);
        // SAFETY: el contexto y el DC son válidos y compatibles (mismo formato de pixel).
        unsafe { wglMakeCurrent(hdc, hglrc) }
            .inspect_err(|e| log::info!("OpenGL: no se pudo activar el contexto: {e}"))
            .ok()?;
        Some(context)
    }
}

impl Drop for GlContext {
    fn drop(&mut self) {
        // SAFETY: se desactiva el contexto de este hilo (si lo estaba) y luego se borra; el
        // contexto lo creó `GlContext::new` y se borra una sola vez.
        unsafe {
            if let Err(e) = wglMakeCurrent(HDC::default(), HGLRC::default()) {
                log::warn!("OpenGL: no se pudo desactivar el contexto: {e}");
            }
            if let Err(e) = wglDeleteContext(self.0) {
                log::warn!("OpenGL: no se pudo borrar el contexto: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La sonda nunca debe hacer panic ni dejar el hilo con un contexto activo, haya o no
    /// driver (en CI no hay GPU). Si responde, las cadenas no vienen vacías.
    #[test]
    fn probe_returns_driver_strings_or_none() {
        if let Some(info) = probe_opengl() {
            assert_ne!(info.version.trim(), "");
            assert_ne!(info.renderer.trim(), "");
        }
        // Una segunda sonda en el mismo hilo funciona igual: no quedó nada colgado.
        let _ = probe_opengl();
    }
}
