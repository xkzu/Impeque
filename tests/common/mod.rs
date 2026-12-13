//! Utilidades compartidas por los tests de integración.

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::fs::{self, File, FileTimes};
use std::os::windows::fs::FileTimesExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use impeque::fs::FileSystem;
use impeque::platform::WindowsFileSystem;
use impeque::walker::{NameFilter, Rules};

pub const DAY: Duration = Duration::from_secs(24 * 3600);

/// Logger que formatea cada mensaje (para que se evalúen sus argumentos) y lo descarta.
struct Sink;
static SINK: Sink = Sink;

impl log::Log for Sink {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        let _ = record.args().to_string();
    }
    fn flush(&self) {}
}

/// Carpeta temporal con su ruta canónica (`\\?\C:\...`), como la usa la aplicación.
pub struct Sandbox {
    _dir: tempfile::TempDir,
    pub root: PathBuf,
}

impl Sandbox {
    pub fn new() -> Self {
        // Logger de prueba: así también se ejercitan los mensajes de log del código.
        if log::set_logger(&SINK).is_ok() {
            log::set_max_level(log::LevelFilter::Trace);
        }
        let dir = tempfile::Builder::new()
            .prefix("tc-test-")
            .tempdir()
            .unwrap();
        let root = WindowsFileSystem.canonicalize(dir.path()).unwrap();
        Self { _dir: dir, root }
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }
}

/// Crea un archivo con contenido y lo envejece `age`.
pub fn write_aged(path: &Path, content: &str, age: Duration) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
    set_age(path, age);
}

/// Cambia las fechas de creación y modificación de un archivo.
pub fn set_age(path: &Path, age: Duration) {
    let when = SystemTime::now() - age;
    let file = File::options().write(true).open(path).unwrap();
    file.set_times(FileTimes::new().set_modified(when).set_created(when))
        .unwrap();
}

/// Crea una junction (no requiere permisos de administrador).
pub fn junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(strip_verbatim(link))
        .arg(strip_verbatim(target))
        .output()
        .unwrap();
    assert!(status.status.success(), "mklink /J falló: {status:?}");
}

/// `cmd` no entiende el prefijo `\\?\`.
fn strip_verbatim(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

/// Reglas de las carpetas temporales con antigüedad mínima de un día.
pub fn temp_rules() -> Rules {
    Rules {
        min_age: Some(DAY),
        name_filter: NameFilter::Any,
        recursive: true,
        remove_empty_dirs: true,
    }
}
