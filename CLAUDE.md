# impeque

> La carpeta local sigue llamándose `temp-cleaner` (nombre original); el proyecto, el crate, el
> `.exe` y el repo se llaman `impeque`.

Impeque: limpiador de temporales para Windows en Rust (eframe/egui + crate `windows`). Proyecto personal de
Álvaro, independiente de la red social: comparte con ella solo la regla de idioma.

## Idioma

Español latino neutro con "tú", **nunca voseo** — en comentarios, commits, documentación y,
sobre todo, en los textos de la interfaz (`src/i18n.rs`). El test
`i18n::tests::spanish_never_uses_voseo` lo vigila palabra por palabra.

## Arquitectura

```
src/
├── lib.rs          # núcleo, sin UI; #![deny(unsafe_code)]
├── app_data.rs     # carpetas del programa en el perfil y su borrado al desinstalar
├── fs.rs           # trait FileSystem (DIP: el núcleo no conoce Windows)
├── walker.rs       # recorrido + scan/clean puros, probados con un FS en memoria
├── path_guard.rs   # validación de rutas y raíces — la última defensa
├── category.rs     # traits Scanner / Cleaner / Category
├── categories.rs   # DirectoryCategory, RecycleBinCategory (+ trait RecycleBin)
├── registry.rs     # lista de categorías: agregar una nueva = tocar solo este archivo
├── i18n.rs         # textos ES/EN como constantes (faltar uno no compila)
├── settings.rs     # tema, idioma y antigüedad mínima (persistidos por eframe)
├── format.rs       # tamaños con coma decimal en español
├── platform/       # ÚNICO lugar con unsafe: borrado por handle, papelera, UAC
└── ui/             # binario: app.rs (pantalla), style.rs (paleta y fuentes),
                    # widgets.rs (semáforos, interruptor, segmentado), worker.rs (hilo)
```

## Reglas que no se negocian

- Nada se borra sin pasar por `FileSystem::remove`, que verifica la ruta final del handle.
- Nunca seguir reparse points. Una raíz se valida en cada operación (`validate_root`).
- Sin dependencias de red: `deny.toml` las prohíbe.
- Sin `unwrap`/`expect`/`panic` fuera de tests (clippy en `deny`).
- Cada bloque `unsafe` lleva comentario `// SAFETY:` (clippy `undocumented_unsafe_blocks`).

## Antes de dar algo por terminado

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo llvm-cov --ignore-filename-regex "(src[\\/]main\.rs|src[\\/]ui[\\/]|src[\\/]platform[\\/](elevation|recycle_bin)\.rs)"   # 100 %
cargo audit && cargo deny check
cargo build --release && ejecutar el .exe y probar el cambio en la ventana
```

Fuera de la cobertura: `main.rs` y `ui/` (dibujo), `platform/elevation.rs` (lanza el aviso de UAC)
y `platform/recycle_bin.rs` (`empty` vaciaría la papelera real de quien corre los tests).

## Trampa al probar desde Claude Code (app de escritorio)

La app de Claude corre empaquetada (MSIX): lo que sus procesos escriben en `%APPDATA%` y
`%LOCALAPPDATA%` va a `%LOCALAPPDATA%\Packages\Claude_*\LocalCache\`, invisible para el resto
del sistema. Si se abre impeque desde esa sesión, sus preferencias quedan ahí y el
desinstalador (que mira el perfil real) "no las borra". Para probar la desinstalación, abrir el
programa con `explorer.exe <acceso directo>`, que lo lanza fuera del paquete.

## Pendientes

- MSI probado de verdad el 2026-12-13: instalar, abrir, desinstalar, y verificado que no queda
  nada (programa, accesos directos, registro, preferencias y log). Falta probar la actualización entre versiones y en una máquina limpia (Windows Sandbox).
- La limpieza al desinstalar solo cubre el perfil de quien desinstala (ver README).
- Firma de código (SmartScreen).
