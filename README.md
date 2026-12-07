# AIFileCraft

> **100% Offline Multi-Format Android Reader & Lightweight Editor** powered by a **Rust (`UniFFI`)** core and **Jetpack Compose** UI.

Built for researchers, engineers, and digital humanities workflows that need fast, deterministic, zero-network rendering and editing across **18 document, ebook, scan, markup, diagram, music-notation, and source-code formats**.

---

## Architecture

```mermaid
flowchart LR
    SAF["Android SAF / ACTION_VIEW"] --> Repo["DocumentRepository (Kotlin)"]
    Repo -->|"UniFFI (JNA)"| Rust["stargate_reader_core (Rust)"]
    Rust -->|"Detect & Parse"| Formats["18 Format Parsers + chardetng"]
    Rust -->|"RGBA Processing"| Imaging["Auto-Crop · Columns · Night Invert"]
    Rust -->|"Full-Text Search"| Search["Unicode & PDF Search"]
    Formats -->|"PDF / DjVu"| Scan["ScanViewer (Scroll · Loupe · 2-Page)"]
    Formats -->|"Large >512KB"| Large["LargeTextViewer (LazyColumn)"]
    Formats -->|"HTML / Reflow"| Web["ReflowWebViewer (Offline WebViewAssetLoader)"]
    Web --> Assets["KaTeX · Mermaid · abcjs · djvu.js"]
    Formats -->|"Editable"| Editor["SourceEditorPanel (Split / Live Preview)"]
```

---

## Supported Formats (18)

| Category | Formats | Engine & Capabilities |
| :--- | :--- | :--- |
| **Scans & Fixed Layout** | `PDF`, `DjVu` | Native `PdfRenderer` + offline `djvu.js` rasterizer; **continuous scroll mode (default)** with `LruCache`, pinch-zoom & pan, Rust auto-crop & centering, long-press 2.5x loupe, tablet two-page spread, column/article stepping, and forced night-mode inversion |
| **E-Books** | `EPUB`, `FB2`, `MOBI` | Pure-Rust ZIP/OPF/NCX, FictionBook2, and PalmDB/PalmDOC LZ77 decompression; embedded base64 images, TOC drawer, adaptive typography, Light / Sepia / Dark themes |
| **Markup & Docs** | `MD`, `HTML`, `LaTeX`, `SKILL`, `TXT` | `pulldown-cmark` + offline `KaTeX` math; sanitized HTML preserving `<style>` blocks & `<body>` attributes; `.skill` / `.skill.txt` + ZIP skill bundles; no-wrap horizontal scroll toggle |
| **Data & Code** | `JSON`, `XML`, `YAML`, `TSX`, `PY` | Validated JSON tree + virtualized `LazyColumn` for 20+ MB files + non-fatal syntax-error banner for LLM-generated JSON; lightweight Rust syntax highlighting, line numbers, and TOC anchors |
| **Diagrams & Music** | `Mermaid`, `SVG`, `ABC` | Offline `Mermaid.js` diagrams; responsive `SVG` viewer with `Light / Dark / Checker` backgrounds + Code toggle; offline `abcjs` sheet-music SVG rendering for `.abc` notation |

---

## Key Technical Highlights

- **Zero-Network Offline WebView:** All web assets (`KaTeX 0.16.11` + `.woff2` fonts, `Mermaid 11.4.1`, `abcjs 6.4.4`, `djvu.js`) are served locally via `WebViewAssetLoader` with `blockNetworkLoads = true` and `allowFileAccess = false`.
- **Universal Encoding Detection:** Uses Mozilla's `chardetng` + `encoding_rs` with UTF-16 (with/without BOM), Cyrillic CP1251 disambiguation, mostly-valid UTF-8 recovery, and a manual 1-tap encoding override in Reader Settings.
- **5-Language Localization:** `English`, `Русский`, `Español`, `中文`, `Français`, plus `Auto` system locale detection (`Locale.getDefault()`).
- **Adaptive Phone & Tablet UX:** Wide screens (`>= 600dp`) unlock split-screen Editor/Preview, two-page scan spreads, and column/article stepping; touch-activated `FastEdgeScrollbar` works across all viewers.
- **SQLite Persistence:** Lightweight `SQLiteOpenHelper` tracks recent files, page/scroll progress, and bookmarks without heavy ORM/KSP overhead.

---

## Project Structure

```text
├── rust-core/                 # Rust UniFFI library (cdylib + rlib + uniffi-bindgen)
│   └── src/
│       ├── lib.rs             # UniFFI exports & skill archive/text router
│       ├── imaging.rs         # Auto-crop, 2-column gutter detection, night inversion
│       ├── search.rs          # Unicode & PDF full-text search
│       └── formats/           # detect, pdf, djvu, epub, fb2, mobi, html, md, json, latex, abc, mermaid, svg, code
├── android/                   # Jetpack Compose Android app (minSdk 26, targetSdk 35)
│   └── app/src/main/
│       ├── assets/web/        # Offline KaTeX, Mermaid, abcjs, djvu.js, reader.html/css/js
│       └── java/com/stargate/reader/
│           ├── MainActivity.kt
│           ├── data/          # DocumentRepository (SAF, PdfRenderer, DjvuPageSession), ReaderDbHelper
│           └── ui/            # ShelfScreen, ReaderScreen, ScanViewer, ReflowWebViewer, LargeTextViewer, SourceEditorPanel, FastEdgeScrollbar, AppStrings
└── scripts/
    ├── build-rust-android.ps1 # Cross-compiles arm64-v8a, armeabi-v7a, x86_64 .so + generates UniFFI Kotlin bindings
    └── gen_test_samples.py    # Generates sample files for format verification
```

---

## Building from Source

### Prerequisites
- **Rust** (`rustup` stable) with Android targets:
  ```powershell
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
  cargo install cargo-ndk --locked
  ```
- **Android SDK & NDK** (`NDK 27.2.12479018`, `compileSdk 36`, `minSdk 26`, JDK 17+).

### 1. Run Rust Unit Tests
```powershell
cd rust-core
cargo test
```

### 2. Build Native `.so` Libraries & UniFFI Kotlin Bindings
```powershell
.\scripts\build-rust-android.ps1
```

### 3. Assemble Android Debug APK
```powershell
cd android
.\gradlew.bat assembleDebug
```
Output: `android/app/build/outputs/apk/debug/app-debug.apk`
