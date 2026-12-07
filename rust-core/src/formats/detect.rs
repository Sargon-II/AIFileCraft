use super::DocFormat;

/// Detects document format from magic bytes first, then filename extension, then content heuristics.
pub fn detect_format(filename: &str, header_bytes: &[u8]) -> DocFormat {
    // 1. Binary magic bytes
    if header_bytes.starts_with(b"%PDF-") {
        return DocFormat::Pdf;
    }
    if header_bytes.starts_with(b"AT&TFORM") {
        return DocFormat::Djvu;
    }
    // PalmDOC / MOBI header has "BOOKMOBI" or "TEXtREAd" at offset 60..68
    if header_bytes.len() >= 68 {
        let ident = &header_bytes[60..68];
        if ident == b"BOOKMOBI" || ident == b"TEXtREAd" {
            return DocFormat::Mobi;
        }
    }
    // ZIP container: inspect extension or EPUB mimetype inside header
    if header_bytes.starts_with(b"PK\x03\x04") {
        let lower_name = filename.to_ascii_lowercase();
        if lower_name.ends_with(".epub")
            || header_bytes
                .windows(20)
                .any(|w| w == b"application/epub+zip")
        {
            return DocFormat::Epub;
        }
        if lower_name.ends_with(".skill") {
            return DocFormat::Skill;
        }
        if lower_name.ends_with(".fb2.zip") {
            return DocFormat::Fb2;
        }
    }

    // 2. Filename extension (also handle compound names like foo.skill.txt)
    let lower_name = filename.to_ascii_lowercase();
    if lower_name.ends_with(".skill") || lower_name.contains(".skill.") {
        return DocFormat::Skill;
    }
    let ext = lower_name
        .rsplit('.')
        .next()
        .unwrap_or("");
    match ext {
        "pdf" => return DocFormat::Pdf,
        "djvu" | "djv" => return DocFormat::Djvu,
        "epub" => return DocFormat::Epub,
        "mobi" | "prc" | "azw" => return DocFormat::Mobi,
        "fb2" => return DocFormat::Fb2,
        "md" | "markdown" | "mdown" => return DocFormat::Markdown,
        "json" | "jsonl" => return DocFormat::Json,
        "tex" | "latex" | "ltx" => return DocFormat::Latex,
        "mmd" | "mermaid" => return DocFormat::Mermaid,
        "svg" => return DocFormat::Svg,
        "html" | "htm" | "xhtml" => return DocFormat::Html,
        "abc" => return DocFormat::Abc,
        "skill" => return DocFormat::Skill,
        "tsx" | "jsx" => return DocFormat::Tsx,
        "py" | "pyw" => return DocFormat::Py,
        "xml" | "xsd" | "xsl" | "xslt" | "plist" => return DocFormat::Xml,
        "yaml" | "yml" => return DocFormat::Yaml,
        "txt" | "log" | "csv" | "tsv" | "ini" | "conf" => return DocFormat::Txt,
        _ => {}
    }

    // 3. Text content heuristics
    let head = String::from_utf8_lossy(&header_bytes[..header_bytes.len().min(1024)]);
    let trimmed = head.trim_start();
    if trimmed.contains("<FictionBook") {
        return DocFormat::Fb2;
    }
    if trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && trimmed.contains("<svg")) {
        return DocFormat::Svg;
    }
    if trimmed.starts_with("<?xml") {
        return DocFormat::Xml;
    }
    let lower_head = trimmed.to_ascii_lowercase();
    if lower_head.starts_with("<!doctype html") || lower_head.starts_with("<html") {
        return DocFormat::Html;
    }
    if trimmed.starts_with("X:") && (trimmed.contains("\nT:") || trimmed.contains("\nK:")) {
        return DocFormat::Abc;
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return DocFormat::Json;
    }
    if trimmed.contains("\\documentclass") || trimmed.contains("\\begin{document}") {
        return DocFormat::Latex;
    }
    let mermaid_prefixes = [
        "graph ",
        "flowchart ",
        "sequenceDiagram",
        "classDiagram",
        "stateDiagram",
        "erDiagram",
        "gantt",
        "pie",
        "gitGraph",
        "mindmap",
        "timeline",
    ];
    if mermaid_prefixes.iter().any(|p| trimmed.starts_with(p)) {
        return DocFormat::Mermaid;
    }
    if trimmed.starts_with("---") && (trimmed.contains("\nname:") || trimmed.contains("\ndescription:")) {
        return DocFormat::Skill;
    }
    if !trimmed.is_empty() {
        if trimmed.contains("# ") || trimmed.contains("```") {
            return DocFormat::Markdown;
        }
        return DocFormat::Txt;
    }

    DocFormat::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_binary_magic_and_extensions() {
        assert_eq!(detect_format("doc.bin", b"%PDF-1.7\n"), DocFormat::Pdf);
        assert_eq!(detect_format("scan.bin", b"AT&TFORM\x00\x00\x00\x10DJVM"), DocFormat::Djvu);
        let mut mobi = vec![0u8; 72];
        mobi[60..68].copy_from_slice(b"BOOKMOBI");
        assert_eq!(detect_format("book.dat", &mobi), DocFormat::Mobi);
        assert_eq!(detect_format("notes.md", b"# Hello"), DocFormat::Markdown);
        assert_eq!(detect_format("diagram.mmd", b"flowchart TD\nA-->B"), DocFormat::Mermaid);
        assert_eq!(detect_format("paper.tex", b"\\documentclass{article}"), DocFormat::Latex);
        assert_eq!(detect_format("icon.svg", b"<svg viewBox=\"0 0 10 10\"/>"), DocFormat::Svg);
        assert_eq!(detect_format("data.json", b"{\"ok\":true}"), DocFormat::Json);
    }
}
