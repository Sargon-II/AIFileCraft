import os
import struct
import zipfile

OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "test-samples")
os.makedirs(OUT_DIR, exist_ok=True)


def write_file(name: str, data: bytes | str):
    path = os.path.join(OUT_DIR, name)
    mode = "wb" if isinstance(data, bytes) else "w"
    kwargs = {} if isinstance(data, bytes) else {"encoding": "utf-8"}
    with open(path, mode, **kwargs) as f:
        f.write(data)
    print(f"Generated {name} ({os.path.getsize(path)} bytes)")


def make_markdown():
    write_file(
        "sample.md",
        """# StarGate Reader: Тест Markdown

Проверка **кириллицы**, таблиц, формул KaTeX и диаграмм Mermaid в оффлайне.

## Формула и таблица
Энергия фотона: $E = h\\nu = \\frac{hc}{\\lambda}$, а в блоке:

$$\\int_0^1 x^2 \\, dx = \\frac{1}{3}$$

| Формат | Движок | Редактирование |
| --- | --- | --- |
| PDF / DjVu | Тайлы + лупа | Поиск / закладки |
| MD / LaTeX | Rust + KaTeX | Live-превью |

## Схема Mermaid
```mermaid
flowchart LR
  File[Файл] --> Rust[Rust Core]
  Rust --> UI[Compose UI]
```
""",
    )


def make_json():
    write_file(
        "sample.json",
        """{
  "app": "StarGate Reader",
  "version": "1.0.0",
  "offline": true,
  "formats": ["djvu", "mobi", "epub", "svg", "md", "json", "pdf", "fb2", "latex", "mermaid"],
  "tablet": {
    "twoPageSpread": true,
    "splitEditor": true,
    "columnMode": true
  }
}
""",
    )


def make_latex():
    write_file(
        "sample.tex",
        r"""\documentclass{article}
\title{Квантовая механика: Конспект}
\author{Тестовый Автор}
\begin{document}
\section{Уравнение Шрёдингера}
Волновая функция $\psi(x, t)$ удовлетворяет уравнению:
$$i\hbar \frac{\partial \psi}{\partial t} = \hat{H}\psi$$
\begin{itemize}
\item Линейность и суперпозиция состояний.
\item Нормировка $\int |\psi|^2 dx = 1$.
\end{itemize}
\end{document}
""",
    )


def make_mermaid():
    write_file(
        "sample.mmd",
        """sequenceDiagram
    participant User as Пользователь
    participant App as Compose UI
    participant Core as Rust Core
    User->>App: Открыть файл
    App->>Core: parse_document()
    Core-->>App: ParsedDocument + TOC
    App-->>User: Отрисовка
""",
    )


def make_svg():
    write_file(
        "sample.svg",
        """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 220">
  <rect x="10" y="10" width="340" height="200" rx="18" fill="#0f172a"/>
  <circle cx="110" cy="110" r="60" fill="#2563eb" opacity="0.85"/>
  <circle cx="170" cy="110" r="60" fill="#14b8a6" opacity="0.75"/>
  <text x="180" y="195" text-anchor="middle" fill="#f8fafc" font-size="18" font-family="sans-serif">StarGate SVG Test</text>
</svg>
""",
    )


def make_fb2():
    write_file(
        "sample.fb2",
        """<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0">
  <description>
    <title-info>
      <author><first-name>Иван</first-name><last-name>Тестов</last-name></author>
      <book-title>Путешествие к Звёздным Вратам</book-title>
    </title-info>
  </description>
  <body>
    <section>
      <title><p>Глава 1. Пробуждение</p></title>
      <p>Книга формата FB2 открыта полностью через <strong>Rust</strong>-парсер.</p>
      <p>Поддерживается <emphasis>адаптивный размер шрифта</emphasis>, темы и поиск.</p>
    </section>
    <section>
      <title><p>Глава 2. Переход</p></title>
      <p>Вторая глава проверяет оглавление и навигацию по секциям.</p>
    </section>
  </body>
</FictionBook>
""",
    )


def make_epub():
    path = os.path.join(OUT_DIR, "sample.epub")
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
        zf.writestr(
            "META-INF/container.xml",
            """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>""",
        )
        zf.writestr(
            "OEBPS/content.opf",
            """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>StarGate EPUB Sample</dc:title>
    <dc:creator>Antigravity QA</dc:creator>
  </metadata>
  <manifest>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="ch1"/>
  </spine>
</package>""",
        )
        zf.writestr(
            "OEBPS/toc.ncx",
            """<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <navMap>
    <navPoint id="p1" playOrder="1"><navLabel><text>Глава 1</text></navLabel><content src="ch1.xhtml"/></navPoint>
  </navMap>
</ncx>""",
        )
        zf.writestr(
            "OEBPS/ch1.xhtml",
            """<html xmlns="http://www.w3.org/1999/xhtml">
<body>
  <h1>Глава 1: EPUB Тест</h1>
  <p>Этот EPUB-файл распакован и собран в оффлайн HTML внутри Rust-ядра.</p>
</body>
</html>""",
        )
    print(f"Generated sample.epub ({os.path.getsize(path)} bytes)")


def make_mobi():
    # Minimal uncompressed PalmDB + PalmDOC + MOBI header
    body = b"<html><body><h1>StarGate MOBI</h1><p>PalmDOC uncompressed test book in MOBI format.</p></body></html>"
    title = b"StarGate MOBI Book"
    rec0 = bytearray(128)
    struct.pack_into(">HHIHH", rec0, 0, 1, 0, len(body), 1, 4096)  # compression=1 (none), text_recs=1
    rec0[16:20] = b"MOBI"
    struct.pack_into(">IIII", rec0, 20, 112, 2, 65001, 0)  # UTF-8
    struct.pack_into(">II", rec0, 84, 128, len(title))
    rec0.extend(title)

    num_recs = 2
    header_size = 78 + num_recs * 8 + 2
    pdb = bytearray(header_size)
    pdb[0:14] = b"StarGate_MOBI_"
    pdb[60:68] = b"BOOKMOBI"
    struct.pack_into(">H", pdb, 76, num_recs)
    off0 = header_size
    off1 = off0 + len(rec0)
    struct.pack_into(">IB3x", pdb, 78, off0, 0)
    struct.pack_into(">IB3x", pdb, 86, off1, 0)
    pdb.extend(rec0)
    pdb.extend(body)
    write_file("sample.mobi", bytes(pdb))


def make_pdf():
    # Valid 2-page PDF with wide margins (good for auto-crop test) and Helvetica text
    objs = []
    objs.append(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")
    objs.append(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>\nendobj\n")

    s1 = b"BT /F1 22 Tf 110 660 Td (StarGate PDF Page 1) Tj 0 -34 Td /F1 14 Tf (Rust search + PdfRenderer + AutoCrop test.) Tj ET\n"
    objs.append(b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n")
    objs.append(f"4 0 obj\n<< /Length {len(s1)} >>\nstream\n".encode() + s1 + b"endstream\nendobj\n")
    objs.append(b"5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n")

    s2 = b"BT /F1 22 Tf 110 660 Td (StarGate PDF Page 2) Tj 0 -34 Td /F1 14 Tf (Second page for spread and navigation.) Tj ET\n"
    objs.append(b"6 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 7 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n")
    objs.append(f"7 0 obj\n<< /Length {len(s2)} >>\nstream\n".encode() + s2 + b"endstream\nendobj\n")

    pdf = bytearray(b"%PDF-1.4\n")
    offsets = [0]
    for obj in objs:
        offsets.append(len(pdf))
        pdf.extend(obj)
    xref_off = len(pdf)
    pdf.extend(f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode())
    for off in offsets[1:]:
        pdf.extend(f"{off:010d} 00000 n \n".encode())
    pdf.extend(f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref_off}\n%%EOF\n".encode())
    write_file("sample.pdf", bytes(pdf))


def make_djvu():
    # Minimal valid AT&TFORM DJVM with 1 BG44-like/INFO page (so djvu.js & Rust DIRM both parse)
    info = struct.pack(">HHBBBB", 300, 400, 24, 0, 100 & 0xFF, 0)
    # Build INFO chunk: 10 bytes: w(2), h(2), minor(1), major(1), dpi(2 LE), gamma(1), flags(1)
    info = struct.pack("<HH", 300, 400)  # wait: DjVu INFO width/height are big-endian, dpi little-endian
    info = struct.pack(">HHBB", 300, 400, 24, 0) + struct.pack("<H", 150) + struct.pack("BB", 22, 1)
    info_chunk = b"INFO" + struct.pack(">I", len(info)) + info
    page_body = b"DJVU" + info_chunk
    page_form = b"FORM" + struct.pack(">I", len(page_body)) + page_body
    # DIRM bundled with 1 page
    dirm_body = bytes([0x81]) + struct.pack(">H", 1) + struct.pack(">I", 0)
    dirm_chunk = b"DIRM" + struct.pack(">I", len(dirm_body)) + dirm_body + (b"\x00" if len(dirm_body) % 2 else b"")
    djvm_body = b"DJVM" + dirm_chunk + page_form
    full = b"AT&TFORM" + struct.pack(">I", len(djvm_body)) + djvm_body
    write_file("sample.djvu", full)


def make_html():
    write_file(
        "sample.html",
        """<!DOCTYPE html>
<html lang="ru">
<head><meta charset="utf-8"><title>Античная философия (HTML)</title></head>
<body>
  <h1>Введение в античную риторику</h1>
  <p>Этот локальный HTML-документ безопасно очищен от скриптов и адаптирован под тему читалки.</p>
  <h2>Основные разделы</h2>
  <ul>
    <li>Логос — структура аргументации.</li>
    <li>Этос — доверие к автору.</li>
    <li>Пафос — эмоциональный отклик.</li>
  </ul>
</body>
</html>
""",
    )


def make_abc():
    write_file(
        "sample.abc",
        """X:1
T:Песнь Эвтерпы
C:DigitalHumanitiesCraft
M:4/4
L:1/8
K:G
"G"G2 AB d2 B2 | "C"c2 e2 "G"d4 | "D"A2 Bc d2 cB | "G"A2 G2 G4 |]
w: Му-за вдох-но-вень-я, све-том о-за-ри наш путь!
""",
    )


if __name__ == "__main__":
    make_markdown()
    make_json()
    make_latex()
    make_mermaid()
    make_svg()
    make_html()
    make_abc()
    make_fb2()
    make_epub()
    make_mobi()
    make_pdf()
    make_djvu()
