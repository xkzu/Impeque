//! Incrusta en el ejecutable el ícono, el manifiesto (sin elevación, DPI por monitor, rutas
//! largas) y la información de versión.

#![allow(clippy::print_stdout)] // las directivas `cargo:` se emiten por stdout

fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo:rerun-if-changed=resources.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    embed_resource::compile("resources.rc", embed_resource::NONE).manifest_required()
}
