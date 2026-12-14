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
cargo llvm-cov --ignore-filename-regex "(src[\\/]main\.rs|src[\\/]ui[\\/]|src[\\/]platform[\\/](elevation|opengl|recycle_bin)\.rs)"   # 100 %
cargo audit && cargo deny check
cargo build --release && ejecutar el .exe y probar el cambio en la ventana
```

Fuera de la cobertura: `main.rs` y `ui/` (dibujo), `platform/elevation.rs` (lanza el aviso de UAC),
`platform/recycle_bin.rs` (`empty` vaciaría la papelera real de quien corre los tests) y
`platform/opengl.rs` (sus ramas de error solo ocurren sin driver de video; la decisión que se
toma con su resultado está en `renderer.rs`, al 100 %).

Si la cobertura marca como no cubiertas líneas que son comentarios, hay binarios viejos en
`target/llvm-cov-target` (p. ej. del crate cuando se llamaba `temp-cleaner`): `cargo llvm-cov
clean` (sin `--workspace`) y volver a medir.

## Trampa al probar desde Claude Code (app de escritorio)

La app de Claude corre empaquetada (MSIX): lo que sus procesos escriben en `%APPDATA%` y
`%LOCALAPPDATA%` va a `%LOCALAPPDATA%\Packages\Claude_*\LocalCache\`, invisible para el resto
del sistema. Si se abre impeque desde esa sesión, sus preferencias quedan ahí y el
desinstalador (que mira el perfil real) "no las borra". Para probar la desinstalación, abrir el
programa con `explorer.exe <acceso directo>`, que lo lanza fuera del paquete.

## Versión

La versión vive **solo** en `Cargo.toml`. `resources.rc` es una plantilla (`@VERSION@`,
`@VERSION_COMAS@`, `@RAIZ@`) que `build.rs` completa en cada compilación, así las propiedades
del `.exe` siempre coinciden con el MSI. Antes estaba escrita a mano y se habría desfasado en la
primera actualización (corregido el 2026-12-13).

## Estado y pendientes (al cierre del 2026-12-14)

**Siguiente paso:** el PR #5 `dev` → `main` (https://github.com/xkzu/Impeque/pull/5) lleva la
versión 0.1.1 y el idioma de Windows al primer arranque. Álvaro ya aprobó mergearlo y publicar
el release v0.1.1 con el procedimiento de abajo, cuando los 4 checks estén en verde.

Repo: https://github.com/xkzu/Impeque — **release v0.1.0 publicado**
(https://github.com/xkzu/Impeque/releases/tag/v0.1.0): tag anotado sobre `949ee44` (merge del
PR #4 `dev` → `main`), con los dos MSI, el portable y `SHA256SUMS.txt` tomados del CI de `main`.
Antes de publicar: sumas verificadas, Defender sin amenazas, el `.exe` dice 0.1.0 y el portable
abre con OpenGL en 77 MB. Después de publicar se bajaron los archivos del release y las sumas
coinciden.

Los PR de Dependabot #1, #2 y #3 (checkout v7, upload-artifact v7, gitleaks-action v3) se
mergearon en `dev` por encargo de Álvaro antes de promover: solo suben la versión de la acción
y su CI pasó los 4 jobs.

**`main` protegida (2026-12-14):** solo entra por PR (0 aprobaciones, para poder mergear los
propios), con los 4 checks del CI en verde (`Formato, lints y tests`, `Cadena de suministro`,
`Secretos (GitLeaks)`, `Build de release + MSI`); sin force-push ni borrado, y vale también para
administradores. Sin "rama al día" (strict): al mergear con merge commit, `dev` nunca contiene
el commit de merge de `main` y esa regla bloquearía cada promoción. Si se renombra un job del
CI, hay que actualizar la protección o los PR quedan esperando un check que ya no existe.

Cómo se publica un release (no hay workflow de tags): mergear `dev` → `main` con merge commit
(no squash, para que no diverjan), esperar el CI de `main`, `gh run download <run> --name
instaladores`, verificar `SHA256SUMS.txt`, `git tag -a vX.Y.Z <sha>` + push, y `gh release
create vX.Y.Z --verify-tag` con los cuatro archivos.

**Validación previa al release v0.1.0 ya hecha (2026-12-13):**
- Artefactos del CI: SHA-256 coinciden con `SHA256SUMS.txt`; el portable abre.
- `dumpbin /dependents`: solo DLLs del sistema (sin VC++ Redistributable).
- Microsoft Defender: sin amenazas en `.exe`, MSI ES/EN y portable.
- Sin GPU: forzando WARP (render por software) analiza y limpia bien. (Esa prueba fue con wgpu
  y todos sus backends; ahora el motor principal es OpenGL y wgpu solo trae DX12.)
- `%TEMP%` con tildes/ñ/espacios y en ruta corta 8.3: borra lo viejo, respeta lo reciente.
- 20.000 archivos: análisis 0,3 s, limpieza 1,7 s, la ventana nunca dejó de responder.
- Reposo: ~16 ms de CPU cada 10 s.

**Consumo de memoria (2026-12-13).** El consumo mínimo es requisito del proyecto: se
eligió Rust por eso. Medido en reposo, promedio de corridas en caliente, GPU NVIDIA:

| Versión | Working Set | Memoria privada | Hilos | `.exe` |
|---|---|---|---|---|
| Antes (wgpu con todos los backends) | 158 MB | 372 MB | 34 | 10,68 MB |
| Solo backend DX12 | 166 MB | 330 MB | 20 | 9,40 MB |
| + `MemoryHints` de bajo consumo | 106 MB | 148 MB | 20 | 9,40 MB |
| + sin fuentes de egui (solo las de Windows) | 106 MB | 148 MB | 20 | 8,75 MB |
| + heap de 4096 descriptores (no 1.000.000) | 106 MB | 117 MB | 20 | 8,75 MB |
| + bloques de GPU de 4–16 MiB (respaldo DX12) | 106 MB | 114 MB | 20 | 8,75 MB |
| **OpenGL (glow) con sonda (actual)** | **77 MB** | **77 MB** | **12** | **9,01 MB** |

Lo que muestra el Administrador de tareas (working set privado, en caliente): **~44 MB**; el
resto del Working Set son páginas de DLL compartidas. Casi todo es el driver OpenGL de NVIDIA
(`nvoglv64.dll`, `nvgpucomp64.dll`). **Álvaro decidió (2026-12-14) que este es el punto final:**
la única palanca grande restante sería dibujar por CPU sin GPU (estimado 15–25 MB, sin medir;
egui no trae backend por software oficial) y no se hará por ahora. Recortar el working set en
reposo (`EmptyWorkingSet`) se descartó por cosmético.

Después de analizar (en caliente): glow 85 / 82 MB; DX12 110 / 116; la versión original 163 / 372.
La primera apertura tras compilar pesa ~140 MB (el driver arma su caché de shaders). CPU en
reposo: 0–16 ms en 30 s (un tick del reloj de Windows), igual con o sin sonda.

**Cómo elige el motor** (`ui::run`): `platform::probe_opengl` crea un contexto WGL de prueba en
una ventana oculta y lee `GL_VERSION`/`GL_RENDERER`; `renderer::choose` decide (núcleo, sin
`unsafe`, 100 % cubierto). OpenGL si es ≥ 2.0 (lo que exige egui_glow) y no es "GDI Generic"
(el OpenGL 1.1 por software de Windows: VMs, escritorio remoto, adaptador básico). Si no,
DX12, que sin GPU recurre a WARP (89 / 96 MB). La sonda va **antes** de eframe porque eframe
0.38 tiene `expect`/`unwrap` en el arranque de OpenGL (p. ej. `glow_integration.rs:1266`) y con
`panic = "abort"` no habría reintento; se reprodujo forzando un multisampling imposible. Si aun
así eframe *devuelve* un error de OpenGL, `ui::run` reintenta con DX12.

Probado en vivo: con GPU elige OpenGL y Analizar funciona; con la sonda forzada a `None` usa
DX12 y no carga el driver OpenGL. **No probado:** un equipo real sin driver OpenGL (VM o
escritorio remoto); conviene hacerlo en Windows Sandbox cuando se habilite.

`src/ui/mod.rs` tenía BOM y tildes con doble codificación desde el primer commit (incluido el
log "ícono inválido"); corregido en este mismo cambio.

Cómo se midió: `Process.WorkingSet64` y `PrivateMemorySize64` a los 6 s de abrir, CPU durante
los 10 s siguientes, 3 corridas por versión. Las ventanas de prueba se abren en el monitor
secundario (Álvaro trabaja en el principal) y se capturan con `PrintWindow`.

**Pruebas con UAC, hechas el 2026-12-13 con el código de `4d8cea2` (OpenGL):**
1. Instalar 0.1.0 (MSI español): una entrada, `.exe` 0.1.0, acceso directo en el menú Inicio.
   Abierta con `explorer.exe <lnk>`, el tema Claro se guardó en el `%APPDATA%` real.
2. Actualizar a 0.1.1 (versión subida solo para la prueba, sin commit): una sola entrada
   (0.1.1), `.exe` 0.1.1 (confirma que `build.rs` toma la versión de `Cargo.toml`),
   preferencias intactas y `PurgeUserData` saltada ("condition is false").
3. "Reiniciar como administrador": UAC, se cierra la instancia normal y abre la elevada
   ("administrador: true"); Temporales de Windows y Prefetch habilitados. Álvaro pulsó
   Analizar a mano: una ventana elevada no acepta UI Automation, `PrintWindow` ni cierre desde
   un proceso sin elevar (hay que capturarla con `CopyFromScreen`).
4. Desinstalar: `PurgeUserData` corre; no queda entrada, carpeta, acceso directo, clave
   `HKLM\Software\impeque` ni preferencias.
5. MSI en inglés: instala (ProductLanguage 1033), la app abre y desinstala limpio. La app abre
   en español: el idioma es una preferencia propia y no depende del MSI (desde el 2026-12-14 la
   primera vez toma el idioma de Windows).

Cómo regenerar los MSI de prueba: `cargo wix` con el `.exe` actual (ver README); para la
0.1.1, subir la versión en `Cargo.toml`, compilar, `cargo wix` y `git checkout -- Cargo.toml
Cargo.lock`.

**Pendientes:** probar en un equipo sin driver OpenGL (Windows Sandbox: no está habilitado,
requiere admin y reinicio); la limpieza al
desinstalar solo cubre el perfil de quien desinstala (ver README); renombrar la carpeta local.

**Firma de código: sin firmar por ahora (decisión de Álvaro, 2026-12-14).** No afecta el
funcionamiento; el costo es fricción: aviso de SmartScreen, UAC con "Editor desconocido", más
falsos positivos de antivirus y, con Smart App Control activo en Windows 11, posible bloqueo.
Se puede agregar en cualquier release sin romper actualizaciones (el MSI se reemplaza por
`UpgradeCode`, no por la firma); solo se reinicia la reputación de SmartScreen al cambiar de
certificado. Opciones evaluadas:
- **SignPath Foundation (gratis, recomendado para empezar).** Condiciones en
  https://signpath.org/terms: licencia OSI sin componentes propietarios, build verificable en
  GitHub Actions (runners de GitHub), 2FA en GitHub y SignPath, **aprobación manual de cada
  release**, y una página "Code signing policy" enlazada desde el README y los releases con la
  atribución literal "Free code signing provided by [SignPath.io](https://about.signpath.io),
  certificate by [SignPath Foundation](https://signpath.org)", los roles (autores, revisores,
  aprobadores) y la frase de privacidad "This program will not transfer any information to
  other networked systems unless specifically requested by the user or the person installing
  or operating it". El editor que muestra Windows es "SignPath Foundation". Integración:
  `actions/upload-artifact` + `signpath/github-action-submit-signing-request@v3` con
  `organization-id`, `project-slug`, `signing-policy-slug`, `github-artifact-id` y el secreto
  `SIGNPATH_API_TOKEN`. La postulación (https://signpath.org/apply) la envía Álvaro.
- **Certum Open Source Code Signing en la nube:** ~49 €/año (~$50.000–65.000 CLP con impuestos),
  a nombre de Álvaro, firma vía SimplySign (más difícil de automatizar en CI).
- Azure Artifact Signing no sirve: para personas, solo EE. UU. y Canadá.

**En `dev` (versión 0.1.1), aún no en `main`:** idioma de Windows en el primer arranque (`Lang::from_windows_langid`:
Windows en español → ES; cualquier otro → EN; lo guardado manda). Probado en vivo: con Windows
en-US y sin preferencias abre en inglés; tras elegir ES y cerrar, reabre en español.
