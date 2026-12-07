pub mod abc;
pub mod code;
pub mod detect;
pub mod djvu;
pub mod epub;
pub mod fb2;
pub mod html;
pub mod json_fmt;
pub mod latex;
pub mod markdown;
pub mod mermaid;
pub mod mobi;
pub mod pdf;
pub mod svg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DocFormat {
    Pdf,
    Djvu,
    Epub,
    Mobi,
    Fb2,
    Markdown,
    Json,
    Latex,
    Mermaid,
    Svg,
    Html,
    Abc,
    Skill,
    Tsx,
    Py,
    Xml,
    Yaml,
    Txt,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TocItem {
    pub title: String,
    pub anchor: String,
    pub level: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ParsedDocument {
    pub format: DocFormat,
    pub title: String,
    pub author: Option<String>,
    pub html_body: String,
    pub plain_text: String,
    pub toc: Vec<TocItem>,
    pub page_count: u32,
    pub editable_source: Option<String>,
    pub warnings: Vec<String>,
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn decode_text_with_override(bytes: &[u8], encoding_override: Option<&str>) -> String {
    if let Some(name) = encoding_override {
        let lower = name.trim().to_ascii_lowercase();
        if lower == "utf-8" || lower == "utf8" {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        if let Some(enc) = encoding_rs::Encoding::for_label(lower.as_bytes()) {
            let (cow, _, _) = enc.decode(bytes);
            return cow.into_owned();
        }
    }
    decode_text_smart(bytes)
}

pub fn decode_text_smart(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.strip_prefix('\u{feff}').unwrap_or(s).to_string();
    }
    // Check UTF-16 BOM
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (cow, _, _) = encoding_rs::UTF_16LE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (cow, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    // Check UTF-16 without BOM (lots of 0x00 in odd or even positions)
    if bytes.len() >= 16 {
        let sample = &bytes[..bytes.len().min(512)];
        let even_zeros = sample.iter().step_by(2).filter(|&&b| b == 0).count();
        let odd_zeros = sample.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
        let half = sample.len() / 2;
        if odd_zeros > half / 3 && even_zeros < half / 10 {
            let (cow, _, _) = encoding_rs::UTF_16LE.decode(bytes);
            return cow.into_owned();
        }
        if even_zeros > half / 3 && odd_zeros < half / 10 {
            let (cow, _, _) = encoding_rs::UTF_16BE.decode(bytes);
            return cow.into_owned();
        }
    }
    // Check explicit XML/HTML encoding hint first
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    for (hint, enc) in [
        ("windows-1251", encoding_rs::WINDOWS_1251),
        ("cp1251", encoding_rs::WINDOWS_1251),
        ("koi8-r", encoding_rs::KOI8_R),
        ("koi8-u", encoding_rs::KOI8_U),
        ("ibm866", encoding_rs::IBM866),
        ("cp866", encoding_rs::IBM866),
        ("shift_jis", encoding_rs::SHIFT_JIS),
        ("gbk", encoding_rs::GBK),
        ("gb2312", encoding_rs::GBK),
        ("euc-kr", encoding_rs::EUC_KR),
    ] {
        if head.contains(hint) {
            let (cow, _, _) = enc.decode(bytes);
            return cow.into_owned();
        }
    }
    // If the file is overwhelmingly valid UTF-8 (e.g. only 1-2 stray bytes), preserve UTF-8
    if is_mostly_valid_utf8(bytes) {
        let s = String::from_utf8_lossy(bytes);
        return s.strip_prefix('\u{feff}').unwrap_or(&s).to_string();
    }
    // Use chardetng (Firefox's universal encoding detector) for arbitrary languages
    let mut detector = chardetng::EncodingDetector::new();
    let sample_len = bytes.len().min(64 * 1024);
    detector.feed(&bytes[..sample_len], bytes.len() <= sample_len);
    let mut enc = detector.guess(None, false);
    // Disambiguate Windows-1252 vs Windows-1251 when ASCII dominates (common in .skill/.md/.py)
    if enc == encoding_rs::WINDOWS_1252 && looks_like_cp1251_cyrillic(bytes) {
        enc = encoding_rs::WINDOWS_1251;
    }
    let (cow, _, _) = enc.decode(bytes);
    cow.into_owned()
}

fn looks_like_cp1251_cyrillic(bytes: &[u8]) -> bool {
    let mut high_total = 0usize;
    let mut cyr_range = 0usize; // 0xC0..=0xFF, 0xA8 (Ё), 0xB8 (ё)
    for &b in bytes.iter().take(64 * 1024) {
        if b >= 0x80 {
            high_total += 1;
            if b >= 0xC0 || b == 0xA8 || b == 0xB8 {
                cyr_range += 1;
            }
        }
    }
    high_total >= 4 && cyr_range * 10 >= high_total * 8
}

fn is_mostly_valid_utf8(bytes: &[u8]) -> bool {
    let mut i = 0usize;
    let mut non_ascii_valid = 0usize;
    let mut invalid = 0usize;
    let limit = bytes.len().min(64 * 1024);
    while i < limit {
        let b = bytes[i];
        if b < 0x80 {
            i += 1;
            continue;
        }
        let width = if b & 0xE0 == 0xC0 {
            2
        } else if b & 0xF0 == 0xE0 {
            3
        } else if b & 0xF8 == 0xF0 {
            4
        } else {
            invalid += 1;
            i += 1;
            continue;
        };
        if i + width <= limit && std::str::from_utf8(&bytes[i..i + width]).is_ok() {
            non_ascii_valid += 1;
            i += width;
        } else {
            invalid += 1;
            i += 1;
        }
    }
    non_ascii_valid > 0 && invalid * 20 <= non_ascii_valid
}

pub fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut in_tag = false;
    let mut in_script_or_style = false;
    let lower = html.to_lowercase();
    let bytes = html.as_bytes();
    let lbytes = lower.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if lbytes[i..].starts_with(b"<script") || lbytes[i..].starts_with(b"<style") {
                in_script_or_style = true;
            } else if lbytes[i..].starts_with(b"</script>") || lbytes[i..].starts_with(b"</style>") {
                in_script_or_style = false;
            }
            in_tag = true;
            i += 1;
            continue;
        }
        if bytes[i] == b'>' {
            in_tag = false;
            if !in_script_or_style && !out.ends_with(' ') && !out.ends_with('\n') {
                out.push(' ');
            }
            i += 1;
            continue;
        }
        if !in_tag && !in_script_or_style {
            // Copy next UTF-8 char safely
            let ch = html[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        } else {
            let ch = html[i..].chars().next().unwrap();
            i += ch.len_utf8();
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}
