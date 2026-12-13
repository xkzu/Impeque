//! Limpieza contra el disco real con `WindowsFileSystem`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs::{self, File};
use std::os::windows::fs::OpenOptionsExt;
use std::time::{Duration, SystemTime};

use common::{DAY, Sandbox, set_age, temp_rules, write_aged};
use impeque::platform::WindowsFileSystem;
use impeque::walker;

#[test]
fn removes_old_files_and_keeps_recent_ones() {
    let sb = Sandbox::new();
    write_aged(&sb.path("old.tmp"), "basura", 2 * DAY);
    write_aged(&sb.path(r"sub\deep\old.log"), "basura", 3 * DAY);
    write_aged(
        &sb.path("recent.tmp"),
        "instalador en curso",
        Duration::from_secs(60),
    );

    let scan = walker::scan(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(scan.files, 2);
    assert_eq!(scan.bytes, 12);

    let report = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(report.removed_files, 2);
    assert_eq!(report.freed_bytes, 12);
    assert!(!sb.path("old.tmp").exists());
    assert!(!sb.path(r"sub\deep\old.log").exists());
    assert!(sb.path("recent.tmp").exists());
    assert!(sb.root.exists(), "la raíz nunca se borra");
}

#[test]
fn removes_old_empty_dirs_bottom_up_but_keeps_recent_ones() {
    let sb = Sandbox::new();
    fs::create_dir_all(sb.path(r"a\b\c")).unwrap();
    fs::create_dir_all(sb.path("fresh")).unwrap();
    // Las fechas de carpetas se cambian igual que las de archivos, abriéndolas como directorio.
    for dir in [r"a\b\c", r"a\b", "a"] {
        age_dir(&sb.path(dir), 2 * DAY);
    }
    let report = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(report.removed_dirs, 3);
    assert!(!sb.path("a").exists());
    assert!(sb.path("fresh").exists());
}

#[test]
fn locked_files_are_skipped_not_errors() {
    let sb = Sandbox::new();
    let path = sb.path("locked.tmp");
    write_aged(&path, "en uso", 2 * DAY);
    // Otro proceso lo tiene abierto sin compartir: así se ve un archivo en uso.
    let _lock = File::options()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();

    let report = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(report.removed_files, 0);
    assert_eq!(report.skipped_in_use, 1);
    assert_eq!(report.errors, 0);
    assert!(path.exists());
}

#[test]
fn read_only_files_are_removed() {
    let sb = Sandbox::new();
    let path = sb.path("readonly.tmp");
    write_aged(&path, "x", 2 * DAY);
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&path, perms).unwrap();

    let report = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(report.removed_files, 1);
    assert!(!path.exists());
}

#[test]
fn paths_longer_than_max_path_are_removed() {
    let sb = Sandbox::new();
    let mut relative = String::new();
    for _ in 0..8 {
        relative.push_str(&"carpeta_larga_".repeat(3));
        relative.push('\\');
    }
    relative.push_str("archivo.tmp");
    let path = sb.path(&relative);
    assert!(path.as_os_str().len() > 260);
    write_aged(&path, "x", 2 * DAY);

    let report = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(report.removed_files, 1);
    assert!(!path.exists());
}

#[test]
fn unreadable_root_counts_as_error() {
    let sb = Sandbox::new();
    let missing = sb.path("no-existe");
    let report = walker::clean(
        &WindowsFileSystem,
        &missing,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(report.errors, 1);
}

#[test]
fn set_age_helper_really_ages_files() {
    let sb = Sandbox::new();
    let path = sb.path("f.tmp");
    write_aged(&path, "x", Duration::ZERO);
    set_age(&path, 5 * DAY);
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    assert!(SystemTime::now().duration_since(modified).unwrap() >= 4 * DAY);
}

fn age_dir(path: &std::path::Path, age: Duration) {
    use std::fs::FileTimes;
    use std::os::windows::fs::FileTimesExt;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let when = SystemTime::now() - age;
    let dir = File::options()
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap();
    dir.set_times(FileTimes::new().set_modified(when).set_created(when))
        .unwrap();
}
