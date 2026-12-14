//! Elección del motor de dibujo según lo que ofrece el equipo.
//!
//! OpenGL es lo más liviano (~77 MB contra ~106 MB con DirectX 12), pero no está en todos lados:
//! en máquinas virtuales, escritorio remoto o con el adaptador básico de Microsoft, Windows solo
//! ofrece "GDI Generic", un OpenGL 1.1 por software que no alcanza. La decisión se toma **antes**
//! de abrir la ventana porque eframe, ante algunas fallas de OpenGL, termina el proceso en vez
//! de devolver un error, y entonces no habría segunda oportunidad.

/// Versión mínima que exige el renderer de egui para OpenGL.
const MIN_GL_MAJOR: u32 = 2;
/// Nombre con el que Windows reporta su OpenGL 1.1 por software.
const GDI_GENERIC: &str = "gdi generic";

/// Lo que reporta el driver al crear un contexto OpenGL de prueba.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlInfo {
    /// `GL_VERSION`, p. ej. `"4.6.0 NVIDIA 560.94"`.
    pub version: String,
    /// `GL_RENDERER`, p. ej. `"NVIDIA GeForce RTX 3060/PCIe/SSE2"`.
    pub renderer: String,
}

/// Motor con el que se dibuja la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// OpenGL: el de menor consumo.
    OpenGl,
    /// DirectX 12; sin GPU usable recurre a WARP, el render por software de Windows.
    Direct3D12,
}

/// Elige el motor a partir del resultado de la sonda de OpenGL (`None` si la sonda falló).
#[must_use]
pub fn choose(probe: Option<&GlInfo>) -> Backend {
    match probe {
        Some(info) if is_usable(info) => Backend::OpenGl,
        _ => Backend::Direct3D12,
    }
}

fn is_usable(info: &GlInfo) -> bool {
    let generic = info.renderer.to_ascii_lowercase().contains(GDI_GENERIC);
    !generic && major_version(&info.version).is_some_and(|major| major >= MIN_GL_MAJOR)
}

/// Versión mayor de un `GL_VERSION`. El formato es `"<mayor>.<menor>[.<parche>] [texto]"`;
/// en OpenGL ES va precedido de `"OpenGL ES "`.
fn major_version(version: &str) -> Option<u32> {
    let numbers = version.trim().trim_start_matches("OpenGL ES").trim_start();
    let (major, _) = numbers.split_once('.')?;
    major.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(version: &str, renderer: &str) -> GlInfo {
        GlInfo {
            version: version.to_owned(),
            renderer: renderer.to_owned(),
        }
    }

    #[test]
    fn modern_driver_uses_opengl() {
        let nvidia = info("4.6.0 NVIDIA 560.94", "NVIDIA GeForce RTX 3060/PCIe/SSE2");
        assert_eq!(choose(Some(&nvidia)), Backend::OpenGl);
        let intel = info("4.6.0 - Build 31.0.101.5186", "Intel(R) UHD Graphics 620");
        assert_eq!(choose(Some(&intel)), Backend::OpenGl);
    }

    #[test]
    fn opengl_two_is_the_minimum() {
        assert_eq!(choose(Some(&info("2.0", "Algo"))), Backend::OpenGl);
        assert_eq!(choose(Some(&info("1.5.0", "Algo"))), Backend::Direct3D12);
    }

    #[test]
    fn gdi_generic_falls_back_to_direct3d() {
        let generic = info("1.1.0", "GDI Generic");
        assert_eq!(choose(Some(&generic)), Backend::Direct3D12);
        // Aunque reportara una versión alta, el renderer genérico se descarta igual.
        let odd = info("3.0", "gdi generic");
        assert_eq!(choose(Some(&odd)), Backend::Direct3D12);
    }

    #[test]
    fn failed_probe_falls_back_to_direct3d() {
        assert_eq!(choose(None), Backend::Direct3D12);
    }

    #[test]
    fn unreadable_versions_fall_back_to_direct3d() {
        for version in ["", "   ", "cuatro.seis", "4", "x.1", "-1.0"] {
            assert_eq!(
                choose(Some(&info(version, "Algo"))),
                Backend::Direct3D12,
                "versión {version:?}"
            );
        }
    }

    #[test]
    fn opengl_es_prefix_is_understood() {
        assert_eq!(major_version("OpenGL ES 3.2 Mesa 24.0"), Some(3));
        assert_eq!(major_version(" 4.6.0 NVIDIA"), Some(4));
        assert_eq!(
            choose(Some(&info("OpenGL ES 2.0", "ANGLE"))),
            Backend::OpenGl
        );
    }
}
