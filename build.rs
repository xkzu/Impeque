//! Incrusta en el ejecutable el ícono, el manifiesto (sin elevación, DPI por monitor, rutas
//! largas) y la información de versión.
//!
//! `resources.rc` es una plantilla: la versión se toma de `Cargo.toml` en cada compilación, así
//! que las propiedades del `.exe` nunca quedan desfasadas respecto del paquete.

#![allow(clippy::print_stdout)] // las directivas `cargo:` se emiten por stdout

use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=resources.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    let root = env::var("CARGO_MANIFEST_DIR")?.replace('\\', "/");
    let version = env::var("CARGO_PKG_VERSION")?;
    let commas = format!(
        "{},{},{},0",
        env::var("CARGO_PKG_VERSION_MAJOR")?,
        env::var("CARGO_PKG_VERSION_MINOR")?,
        env::var("CARGO_PKG_VERSION_PATCH")?
    );
    let rc = fs::read_to_string("resources.rc")?
        .replace("@RAIZ@", &root)
        .replace("@VERSION_COMAS@", &commas)
        .replace("@VERSION@", &version);
    let generated = PathBuf::from(env::var("OUT_DIR")?).join("resources.rc");
    fs::write(&generated, rc)?;
    embed_resource::compile(&generated, embed_resource::NONE).manifest_required()?;
    Ok(())
}
