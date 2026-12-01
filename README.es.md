<p align="center">
  <img src="assets/icon/swab.svg" alt="" width="112">
</p>

<h1 align="center">Swab</h1>

<p align="center">
  Libera espacio en tu Mac, sin riesgos.<br>
  Te enseña qué puede irse y solo borra lo que marques. Escrito en Rust. De código abierto.
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.fr.md">Français</a> · <b>Español</b> · <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <a href="https://evanpluchart.github.io/swab/?lang=es">Web y demo para probar</a> ·
  <a href="https://github.com/EvanPluchart/swab/releases/latest">Descargar</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/v3-panel-dark.png">
  <img src="docs/screenshots/v3-panel-light.png" alt="El panel de Swab: indicadores de memoria, CPU y GPU, espacio libre y lo que puede irse, las categorías para marcar y las apps que más consumen" width="440">
</picture>

Swab vive en la barra de menús, con el espacio libre junto a su icono. Un clic abre su panel: indicadores
de memoria, CPU y GPU, cuánto espacio queda y cuánto puede liberarse, una frase que dice de dónde sale y
la lista para marcar. No se borra nada hasta que lo confirmas, y los archivos de las apps abiertas no se
tocan.

Es ligero: con el panel cerrado, 0,03 % de CPU y 31 MB de memoria (37 MB como máximo); con el panel abierto, 0,95 % de CPU y 72 MB. Medias de 5 minutos en un MacBook Pro con chip de Apple, compilación release.

## Índice

- [Instalación](#instalación)
- [Qué hace](#qué-hace)
- [Qué limpia](#qué-limpia)
- [Seguridad](#seguridad)
- [Compilar desde el código fuente](#compilar-desde-el-código-fuente)
- [Licencia](#licencia)

## Instalación

Descarga `Swab-<version>-macos-arm64.dmg` (la primera versión es la 2026.11.1) desde la [última versión](https://github.com/EvanPluchart/swab/releases/latest).
Necesita macOS 11 o posterior en un Mac con chip de Apple.

1. Abre el `.dmg` y arrastra Swab a Aplicaciones.
2. La primera vez, macOS dice que no puede verificar la app, porque no está notarizada por Apple. Abre
   Ajustes del Sistema ▸ Privacidad y seguridad y haz clic en **Abrir igualmente**. Desde un terminal:
   `xattr -dr com.apple.quarantine /Applications/Swab.app`.
3. Swab no tiene icono en el Dock: está en la barra de menús, junto al espacio libre, y su panel se abre
   al momento.
4. Para ver lo que hay en la Papelera, macOS pide acceso total al disco. Swab lo avisa en una línea, con
   los pasos y un botón que lo vuelve a abrir.

## Qué hace

1. Analiza el disco al abrir el panel (salvo que el último análisis tenga menos de 5 minutos), solo
   leyendo: las categorías aparecen a medida que las encuentra.
2. Da primero la respuesta: cuánto espacio queda, cuánto puede liberarse, qué categorías pesan más y un
   solo botón para limpiar.
3. Muestra cada categoría con un nombre sencillo, cuántos elementos tiene, cuándo se usaron por última vez
   y su tamaño; (i) explica qué es y qué pasa al borrarlo. Al abrir una categoría, cada app aparece con
   su nombre y su icono, y **Show in Finder** enseña dónde está.
4. No toca los archivos de las apps abiertas y te pide que cierres la app primero.
5. Pregunta antes de borrar nada: cuántos elementos, cuánto espacio y qué es definitivo. Intro y Esc
   cancelan; solo un clic en **Clean Up**, o ⌘⌫, limpia.
6. Muestra la limpieza mientras avanza, con **Stop**, y después el espacio liberado, el espacio libre
   antes y después según macOS, lo que fue a la Papelera y lo que se quedó, con palabras sencillas.
7. Muestra el uso de memoria, CPU y GPU, y las cinco apps que más memoria o CPU consumen, solo para
   consultar. Si el controlador gráfico no informa de su uso, el indicador de GPU lo indica.

Teclado: ↑/↓ para moverte, Espacio para marcar, →/Intro para abrir, ← para cerrar, ⌘R para volver a
analizar, ⌘⌫ para limpiar, Esc para cerrar el panel, ⌘Q para salir.

| Análisis | Una categoría de apps | Confirmación | Limpieza | Resultado |
| --- | --- | --- | --- | --- |
| ![](docs/screenshots/v2-scanning-light.png) | ![](docs/screenshots/v2-expanded-light.png) | ![](docs/screenshots/v2-confirmation-light.png) | ![](docs/screenshots/v2-cleaning-light.png) | ![](docs/screenshots/v2-result-light.png) |

La interfaz está en inglés.

## Qué limpia

| Categoría (nombre en la app) | Dónde | Nivel | Qué pasa |
| --- | --- | --- | --- |
| Papelera (Trash) | `~/.Trash` | Revisar antes | se borra para siempre |
| Archivos temporales de las apps (App temporary files) | `~/Library/Caches/*` | Seguro | se borra para siempre |
| Registros e informes de fallos (Activity and crash reports) | `~/Library/Logs/*` | Seguro | se borra para siempre |
| Archivos de compilación de Xcode (Xcode build files) | DerivedData, DeviceSupport de iOS/watchOS/tvOS/visionOS, cachés de CoreSimulator | Seguro | se borra para siempre |
| Compilaciones de Xcode archivadas (Saved Xcode builds) | `~/Library/Developer/Xcode/Archives/*` | Revisar antes | va a la Papelera |
| Descargas de desarrollo (Developer downloads) | npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle, Cargo | Seguro | se vacía, la carpeta se queda |
| Instaladores viejos (Old installers) | `.dmg`, `.pkg`, `.zip` de `~/Downloads` sin tocar desde hace 30 días | Revisar antes | va a la Papelera |

Lo «seguro» se regenera solo y viene marcado; lo que hay que «revisar antes» es tuyo y viene sin marcar.

Swab nunca borra nada fuera de estas carpetas, nunca las carpetas en sí, nunca sigue un enlace simbólico
y nunca toca un elemento que no hayas marcado. No desinstala apps, no las cierra y nunca limpia por su
cuenta.

## Seguridad

- **Solo lo que marcas, tras una confirmación.** El motor rechaza cualquier ruta fuera de las carpetas de
  una regla y cualquier enlace simbólico; cada una de estas comprobaciones tiene su prueba.
- **Las apps abiertas no se tocan.** Sus cachés vienen sin marcar, no se pueden marcar y se saltan aunque
  se hayan marcado de otra forma.
- **Tus archivos van a la Papelera.** Lo que se regenera se borra para siempre; los instaladores y los
  archivos de Xcode van a la Papelera, desde donde puedes recuperarlos.
- **Los tamaños son lo que se libera al borrar.** Un archivo que también tiene un enlace físico, o un clon
  (como instala pnpm sus paquetes), fuera del elemento no cuenta. La pantalla de resultado compara la
  cifra de Swab con el espacio libre que indica macOS.
- **Nada de tu Mac sale de él.** Sin cuenta y sin telemetría. La única petición de red es la búsqueda de
  actualizaciones: al abrir el panel, como mucho cada seis horas, Swab pregunta a GitHub por su última
  versión, indicando solo la suya.

## Compilar desde el código fuente

Necesitas la versión de Rust fijada en `rust-toolchain.toml` (rustup la instala) y las herramientas de
línea de comandos de Xcode.

```sh
cargo run --release -p swab        # ejecutarlo
cargo test                         # pruebas del motor y de la ventana, solo en carpetas temporales
scripts/bundle-macos.sh            # dist/Swab.app (perfil release-lto), abierto una vez para comprobarlo
scripts/timing.sh                  # primer fotograma y duración del análisis del binario release
scripts/capture.sh out.png         # analizar este Mac (solo lectura) y capturar la ventana
```

Las decisiones están en [docs/DECISIONS.md](docs/DECISIONS.md) y las mediciones en
[docs/BENCH.md](docs/BENCH.md) (en inglés). La web está en [`site/`](site/), en HTML, CSS y JavaScript
sencillos.

## Licencia

MIT OR Apache-2.0, a tu elección: [LICENSE-MIT](LICENSE-MIT) y [LICENSE-APACHE](LICENSE-APACHE). Los
iconos de las categorías son de [Lucide](https://lucide.dev) (ISC).
