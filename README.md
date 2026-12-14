# Impeque

> *Impeque*: en Chile, "impecable". Así queda tu disco después de limpiarlo.

Limpiador liviano de archivos temporales para Windows 10 y 11, escrito en Rust.

- Interfaz nativa (egui) con estilo macOS: barra con semáforos, tarjetas agrupadas e
  interruptores. Tema **oscuro** por defecto y opción de tema claro.
- **Español** (latino neutro) e inglés. La primera vez abre en el idioma de Windows (en español si Windows está en español, si no en inglés); después se puede cambiar con el selector ES/EN y queda guardado.
- Un solo `.exe`, sin runtimes externos: ni .NET, ni Visual C++ Redistributable.
- Sin acceso a red ni telemetría.
- Al desinstalar no deja rastro: se borran también las preferencias y el log (ver abajo).

## Qué limpia

| Categoría | Carpeta | Requiere administrador | Marcada por defecto |
|---|---|---|---|
| Temporales de usuario | `%TEMP%` | No | Sí |
| Temporales de Windows | `C:\Windows\Temp` | Sí | Sí |
| Papelera de reciclaje | todas las unidades | No | Sí |
| Caché de miniaturas | `%LOCALAPPDATA%\Microsoft\Windows\Explorer\thumbcache_*.db` | No | Sí |
| Prefetch | `C:\Windows\Prefetch\*.pf` | Sí | No |

En las carpetas temporales solo se borran archivos con más de 24 horas (configurable), para no
interrumpir instalaciones en curso. Los archivos en uso se omiten.

## Seguridad

- **Nunca sigue enlaces**: symlinks, junctions y cualquier reparse point se dejan intactos.
- **Nunca borra fuera de la carpeta de la categoría**: cada archivo se abre sin seguir el último
  enlace, se verifica su ruta real con `GetFinalPathNameByHandleW` y se borra **a través del mismo
  handle**, de modo que nadie puede cambiarlo entre la verificación y el borrado (TOCTOU).
- **Raíces validadas**: si alguien cambia la variable `TEMP` para que apunte a otra carpeta, como
  Documentos, la categoría se niega a limpiar.
- **Mínimo privilegio**: corre como usuario normal y solo se eleva si lo pides con el botón.
- `unsafe` solo en `src/platform/`, con cada bloque justificado (`SAFETY:`).

## Desarrollo

Requisitos: Rust estable (MSVC) y Visual Studio Build Tools con la carga de trabajo de C++.

```powershell
cargo run                      # ejecutar en modo debug
cargo test                     # unitarios, integración, seguridad y propiedades
cargo clippy --all-targets -- -D warnings
cargo build --release          # target\release\impeque.exe
```

Suite de calidad y seguridad:

```powershell
cargo install cargo-audit cargo-deny cargo-geiger cargo-llvm-cov cargo-wix --locked
cargo audit                    # vulnerabilidades conocidas (RustSec)
cargo deny check               # licencias, crates prohibidos (red/telemetría), fuentes
cargo geiger                   # uso de unsafe en dependencias
cargo llvm-cov --ignore-filename-regex "(src[\\/]main\.rs|src[\\/]ui[\\/]|src[\\/]platform[\\/](elevation|recycle_bin)\.rs)"
```

### Instalador MSI

Requiere WiX Toolset 3.14 (`candle.exe` y `light.exe`). En el equipo de desarrollo están los
binarios oficiales en `%LOCALAPPDATA%\Programs\wix314` (se pasan con `--bin-path`).

```powershell
cargo build --release
$ice = '-L', '-sice:ICE38', '-L', '-sice:ICE43', '-L', '-sice:ICE57'
cargo wix --no-build --bin-path "$env:LOCALAPPDATA\Programs\wix314" --culture es-ES @ice --output target\wix\impeque-es.msi
cargo wix --no-build --bin-path "$env:LOCALAPPDATA\Programs\wix314" --culture en-US @ice --output target\wix\impeque-en.msi
```

Por qué se silencian ICE38/43/57: ver el comentario al inicio de `wix/main.wxs`.

La CI (`.github/workflows/ci.yml`) genera ambos MSI, un `.zip` portable y `SHA256SUMS.txt`.

## Qué deja en el equipo y cómo se borra

Fuera de la carpeta de instalación, el programa guarda solo dos cosas:

| Carpeta | Contenido |
|---|---|
| `%APPDATA%\impeque` | Preferencias: tema, idioma, antigüedad mínima y tamaño de la ventana |
| `%LOCALAPPDATA%\impeque` | Log (`impeque.log`, nunca pasa de 1 MB) |

Al desinstalar con el MSI, el instalador ejecuta `impeque.exe --uninstall-cleanup`, que borra
esas dos carpetas. Antes de tocar cada una comprueba que se llama exactamente `impeque`, que
es una ruta razonable y que no es una junction ni un enlace, para que una variable de entorno
manipulada no lleve a borrar otra cosa. En una **actualización** no se ejecuta: las preferencias
se conservan.

Corre con los permisos de quien desinstala, así que limpia **su** perfil. Si otros usuarios del
mismo equipo abrieron el programa, sus preferencias quedan en sus propios perfiles; se pueden
borrar a mano o ejecutando `impeque.exe --uninstall-cleanup` con esa cuenta.

## Licencia

[MIT](LICENSE). Puedes usar, copiar, modificar y distribuir el código libremente, siempre que
incluyas el aviso de copyright. Se entrega sin garantías.
