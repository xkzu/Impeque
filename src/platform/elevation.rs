//! Detección de privilegios y relanzamiento como administrador.

use std::io;
use std::os::windows::io::{FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

/// `ShellExecuteW` devuelve un valor mayor que este cuando tuvo éxito.
const SHELL_EXECUTE_OK_THRESHOLD: isize = 32;

/// `true` si el proceso actual corre elevado.
#[must_use]
pub fn is_elevated() -> bool {
    query_elevation().unwrap_or_else(|e| {
        log::warn!("no se pudo consultar la elevación: {e}");
        false
    })
}

fn query_elevation() -> io::Result<bool> {
    let mut raw = HANDLE::default();
    // SAFETY: `GetCurrentProcess` devuelve un pseudo-handle que no se cierra; `raw` recibe un
    // token nuevo que se entrega a `OwnedHandle` para cerrarlo.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut raw) }
        .map_err(io::Error::other)?;
    // SAFETY: `raw` es un handle válido recién abierto, sin otro dueño.
    let token = unsafe { OwnedHandle::from_raw_handle(raw.0) };
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0_u32;
    // SAFETY: el buffer es una `TOKEN_ELEVATION` del tamaño declarado; `token` sigue abierto.
    unsafe {
        GetTokenInformation(
            HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&token)),
            TokenElevation,
            Some((&raw mut elevation).cast()),
            super::win_size_of::<TOKEN_ELEVATION>(),
            &raw mut returned,
        )
    }
    .map_err(io::Error::other)?;
    Ok(elevation.TokenIsElevated != 0)
}

/// Vuelve a abrir este mismo ejecutable pidiendo elevación (aparece el aviso de UAC).
///
/// Si tiene éxito, quien llama debe cerrar la instancia actual.
///
/// # Errors
/// Si no se encuentra el ejecutable o el usuario cancela el aviso de UAC.
pub fn relaunch_as_admin() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let exe = HSTRING::from(exe.as_path());
    // SAFETY: todas las cadenas son UTF-16 terminadas en nulo que viven durante la llamada.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            &exe,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > SHELL_EXECUTE_OK_THRESHOLD {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_query_succeeds() {
        query_elevation().unwrap();
        let _ = is_elevated();
    }
}
