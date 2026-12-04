# PS4 PKG Organizer — by Pirka

Aplicación de escritorio moderna para Windows 10 y Windows 11 construida con **Tauri v2 (Rust) + React + TypeScript + Tailwind CSS**, diseñada para analizar, identificar, clasificar, renombrar y organizar visualmente colecciones de archivos PKG de PlayStation 4.

> **Regla fundamental (Compatibilidad GoldHEN):** Todos los archivos `.pkg` permanecen siempre en una **única carpeta raíz**. La aplicación nunca crea subcarpetas, nunca mueve archivos a otros directorios, nunca elimina paquetes y nunca modifica el contenido interno de un PKG.

---

## Capturas de pantalla

### Biblioteca visual estilo PS5
![Biblioteca PS5](docs/screenshots/library-grid.png)

### Panel deslizable de juego, orden GoldHEN y Verificador de DLCs faltantes
![Verificador de DLCs faltantes](docs/screenshots/game-drawer-dlc.png)

### Temas PlayStation en vivo y formato de renombrado
![Configuración y temas](docs/screenshots/settings-themes.png)

---

## Características principales

- **Análisis binario nativo en Rust:** lee encabezados PS4 (`0x7FCNT`), tabla de entradas, `param.sfo` (`0x00PSF`), firmware mínimo (`SYSTEM_VER`) y extrae carátulas (`icon0.png`) sin cargar archivos completos en memoria.
- **Biblioteca visual estilo PlayStation 5:**
  - Fondo ambiental dinámico difuminado con la carátula del juego activo.
  - Vista **Cuadrícula PS5** y vista **Lista**.
  - Panel deslizable por juego con orden sugerido de instalación para GoldHEN (`1. BASE` → `2. UPDATE` → `3. DLC / MOD`).
  - 3 temas seleccionables en vivo: *PS5 Midnight*, *PS5 Glacier Blue* y *Obsidian Studio*.
- **Clasificación automática y detección de alertas:**
  - Identifica `BASE`, `UPDATE`, `DLC`, `MOD` (incluyendo Mod Menus como `-V0MENU`), `PORT` (PS2/PS1/PSP), `DEMO`, `HOMEBREW`, `APLICACIÓN` y `HERRAMIENTA`.
  - Detecta juegos con `UPDATE`/`DLC` sin paquete `BASE` y múltiples actualizaciones.
- **Verificador de DLCs faltantes:** consulta el catálogo oficial de PlayStation Store por `Title ID` (`CUSAxxxxx`) para comparar los DLCs que ya tienes frente a los que te faltan por descargar.
- **Protección estricta de archivos desconocidos:** cualquier PKG sin metadatos legibles o con baja confianza conserva intacto su nombre original y queda excluido automáticamente de los renombrados masivos hasta ser revisado manualmente.
- **Renombrado inteligente con vista previa e historial:**
  - Soporta orden **Nombre primero** (`GOD OF WAR RAGNARÖK [CUSA34390] [BASE].pkg`) o **Tipo primero** (`[BASE] GOD OF WAR RAGNARÖK [CUSA34390].pkg`).
  - Prevención de sobrescrituras, resolución automática de colisiones, modo simulación y **deshacer renombrados** con un clic.
- **Detector de duplicados por SHA-256:** streaming nativo por bloques de 4 MB en Rust.
- **Base de datos local SQLite:** persistencia automática en `%LOCALAPPDATA%` con exportación a CSV y JSON.

---

## Tecnologías

- **Backend:** Rust, Tauri v2, `rusqlite` (SQLite embebido), `reqwest`, `sha2`
- **Frontend:** React 19, TypeScript, Tailwind CSS v4, Framer Motion, Lucide Icons, Vite

---

## Requisitos para compilar desde el código fuente

1. [Node.js](https://nodejs.org/) (v20+)
2. [Rust](https://rustup.rs/) (toolchain estable MSVC en Windows)
3. [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (Windows)

---

## Instalación y compilación

```bash
# 1. Instalar dependencias del frontend
npm install

# 2. Ejecutar en modo desarrollo
npm run tauri dev

# 3. Compilar ejecutable portable de Windows (.exe)
npx tauri build --no-bundle
```

El ejecutable final se genera en:
`src-tauri/target/release/ps4-pkg-organizer.exe`

### Ejecutar pruebas del motor Rust

```bash
cd src-tauri
cargo test
```

---

## Licencia

Distribuido bajo la licencia **MIT**. Consulta [LICENSE](LICENSE) para más información.
