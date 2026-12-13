//! Papelera de reciclaje mediante la API del shell.

use std::io;

use windows::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO,
    SHQueryRecycleBinW,
};
use windows::core::PCWSTR;

use crate::categories::RecycleBin;
use crate::walker::ScanSummary;

/// Código que devuelve `SHEmptyRecycleBinW` cuando la papelera ya estaba vacía (`E_UNEXPECTED`).
const ALREADY_EMPTY: i32 = 0x8000_FFFF_u32.cast_signed();

/// Papelera de reciclaje real de todas las unidades.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsRecycleBin;

impl RecycleBin for WindowsRecycleBin {
    fn query(&self) -> io::Result<ScanSummary> {
        let mut info = SHQUERYRBINFO {
            cbSize: super::win_size_of::<SHQUERYRBINFO>(),
            ..SHQUERYRBINFO::default()
        };
        // SAFETY: una ruta nula consulta todas las unidades; `info` tiene `cbSize` correcto y
        // vive durante la llamada.
        unsafe { SHQueryRecycleBinW(PCWSTR::null(), &raw mut info) }.map_err(to_io)?;
        Ok(ScanSummary {
            files: u64::try_from(info.i64NumItems).unwrap_or(0),
            bytes: u64::try_from(info.i64Size).unwrap_or(0),
        })
    }

    fn empty(&self) -> io::Result<()> {
        // SAFETY: sin ventana dueña y con ruta nula (todas las unidades); las banderas evitan
        // cualquier diálogo, de modo que la llamada no bloquea esperando al usuario.
        let result = unsafe {
            SHEmptyRecycleBinW(
                None,
                PCWSTR::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        match result {
            Err(e) if e.code().0 == ALREADY_EMPTY => Ok(()),
            other => other.map_err(to_io),
        }
    }
}

fn to_io(error: windows::core::Error) -> io::Error {
    io::Error::other(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_works_without_modifying_the_bin() {
        // Solo consulta: los tests nunca vacían la papelera real del usuario.
        WindowsRecycleBin.query().unwrap();
    }
}
