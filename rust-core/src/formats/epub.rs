use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, strip_html_tags, DocFormat, ParsedDocument, TocItem};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let reader = Cursor::new(data);
    let mut zip = ZipArchive::new(reader).map_err(|e| ReaderError::Archive {
        msg: format!("Invalid EPUB zip: {e}"),
    })?;

    let container_xml = read_zip_string(&mut zip, "META-INF/container.xml")?;
    let opf_path = parse_container_opf_path(&container_xml).ok_or_else(|| ReaderError::InvalidData {
        msg: "EPUB META-INF/container.xml missing rootfile".into(),
    })?;

    let opf_dir = match opf_path.rfind('/') {
        Some(pos) => &opf_path[..=pos],
        None => "",
    };
    let opf_xml = read_zip_string(&mut zip, &opf_path)?;
    let opf = parse_opf(&opf_xml);

    // Preload images from manifest as data URIs for offline WebView rendering
    let mut img_data_uris: HashMap<String, String> = HashMap::new();
    for item in opf.manifest.values() {
        if item.media_type.starts_with("image/") {
            let full_path = resolve_rel(opf_dir, &item.href);
            if let Ok(bytes) = read_zip_bytes(&mut zip, &full_path) {
                let uri = format!("data:{};base64,{}", item.media_type, B64.encode(&bytes));
                img_data_uris.insert(full_path, uri);
            }
        }
    }

    let mut toc = Vec::new();
    if let Some(ncx_item) = opf.manifest.values().find(|m| m.media_type == "application/x-dtbncx+xml") {
        let ncx_path = resolve_rel(opf_dir, &ncx_item.href);
        if let Ok(ncx_xml) = read_zip_string(&mut zip, &ncx_path) {
            toc = parse_ncx_toc(&ncx_xml);
        }
    }

    let mut warnings = Vec::new();
    let mut html_body = String::from("<article class=\"ebook-doc\">");
    let mut plain_text = String::new();

    for (idx, idref) in opf.spine.iter().enumerate() {
        let Some(item) = opf.manifest.get(idref) else {
            warnings.push(format!("Missing spine item: {idref}"));
            continue;
        };
        let chap_path = resolve_rel(opf_dir, &item.href);
        let chap_dir = match chap_path.rfind('/') {
            Some(pos) => &chap_path[..=pos],
            None => "",
        };
        let Ok(raw_xhtml) = read_zip_string(&mut zip, &chap_path) else {
            warnings.push(format!("Cannot read chapter: {chap_path}"));
            continue;
        };

        let body_inner = extract_html_body(&raw_xhtml);
        let with_images = rewrite_img_srcs(&body_inner, chap_dir, &img_data_uris);
        let anchor_id = format!("epub-sec-{idx}");
        if toc.is_empty() {
            toc.push(TocItem {
                title: format!("Раздел {}", idx + 1),
                anchor: anchor_id.clone(),
                level: 1,
            });
        }
        html_body.push_str(&format!("<section id=\"{anchor_id}\" class=\"epub-chapter\">{with_images}</section><hr class=\"chap-sep\"/>"));
        plain_text.push_str(&strip_html_tags(&body_inner));
        plain_text.push('\n');
    }
    html_body.push_str("</article>");

    Ok(ParsedDocument {
        format: DocFormat::Epub,
        title: opf.title.unwrap_or_else(|| filename.to_string()),
        author: opf.author,
        html_body,
        plain_text,
        toc,
        page_count: opf.spine.len().max(1) as u32,
        editable_source: None,
        warnings,
    })
}

fn read_zip_bytes(zip: &mut ZipArchive<Cursor<&[u8]>>, path: &str) -> Result<Vec<u8>, ReaderError> {
    let mut entry = zip.by_name(path).map_err(|e| ReaderError::Archive {
        msg: format!("Missing '{path}' in EPUB: {e}"),
    })?;
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut buf).map_err(|e| ReaderError::Archive {
        msg: format!("Failed reading '{path}': {e}"),
    })?;
    Ok(buf)
}

fn read_zip_string(zip: &mut ZipArchive<Cursor<&[u8]>>, path: &str) -> Result<String, ReaderError> {
    let bytes = read_zip_bytes(zip, path)?;
    Ok(decode_text_smart(&bytes))
}

fn resolve_rel(base_dir: &str, href: &str) -> String {
    let combined = format!("{base_dir}{href}");
    let mut parts: Vec<&str> = Vec::new();
    for p in combined.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(p),
        }
    }
    parts.join("/")
}

fn parse_container_opf_path(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e)) if e.local_name().as_ref() == b"rootfile" => {
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == b"full-path" {
                        return Some(String::from_utf8_lossy(&attr.value).into_owned());
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    None
}

struct ManifestItem {
    href: String,
    media_type: String,
}

struct OpfData {
    title: Option<String>,
    author: Option<String>,
    manifest: HashMap<String, ManifestItem>,
    spine: Vec<String>,
}

fn parse_opf(xml: &str) -> OpfData {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut title = None;
    let mut author = None;
    let mut manifest = HashMap::new();
    let mut spine = Vec::new();
    let mut cur_tag = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "item" {
                    insert_manifest_item(&e, &mut manifest);
                } else if name == "itemref" {
                    push_spine_ref(&e, &mut spine);
                }
                cur_tag = name;
            }
            Ok(Event::Empty(e)) => {
                let name = e.local_name();
                if name.as_ref() == b"item" {
                    insert_manifest_item(&e, &mut manifest);
                } else if name.as_ref() == b"itemref" {
                    push_spine_ref(&e, &mut spine);
                }
            }
            Ok(Event::Text(t)) => {
                let text = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    if cur_tag == "title" && title.is_none() {
                        title = Some(trimmed.to_string());
                    } else if cur_tag == "creator" && author.is_none() {
                        author = Some(trimmed.to_string());
                    }
                }
            }
            Ok(Event::End(_)) => cur_tag.clear(),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    OpfData {
        title,
        author,
        manifest,
        spine,
    }
}

fn insert_manifest_item(
    e: &quick_xml::events::BytesStart<'_>,
    manifest: &mut HashMap<String, ManifestItem>,
) {
    let mut id = String::new();
    let mut href = String::new();
    let mut media_type = String::new();
    for attr in e.attributes().flatten() {
        let val = String::from_utf8_lossy(&attr.value).into_owned();
        match attr.key.as_ref() {
            b"id" => id = val,
            b"href" => href = val,
            b"media-type" => media_type = val,
            _ => {}
        }
    }
    if !id.is_empty() && !href.is_empty() {
        manifest.insert(id, ManifestItem { href, media_type });
    }
}

fn push_spine_ref(e: &quick_xml::events::BytesStart<'_>, spine: &mut Vec<String>) {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref() == b"idref" {
            spine.push(String::from_utf8_lossy(&attr.value).into_owned());
        }
    }
}

fn parse_ncx_toc(xml: &str) -> Vec<TocItem> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut toc = Vec::new();
    let mut in_text = false;
    let mut pending_title = String::new();
    let mut depth = 0u32;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"navPoint" => depth += 1,
                b"text" => {
                    in_text = true;
                    pending_title.clear();
                }
                b"content" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"src" && !pending_title.is_empty() {
                            toc.push(TocItem {
                                title: pending_title.trim().to_string(),
                                anchor: String::from_utf8_lossy(&attr.value).into_owned(),
                                level: depth.max(1),
                            });
                            pending_title.clear();
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Empty(e)) if e.local_name().as_ref() == b"content" => {
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == b"src" && !pending_title.is_empty() {
                        toc.push(TocItem {
                            title: pending_title.trim().to_string(),
                            anchor: String::from_utf8_lossy(&attr.value).into_owned(),
                            level: depth.max(1),
                        });
                        pending_title.clear();
                    }
                }
            }
            Ok(Event::Text(t)) if in_text => {
                if let Ok(s) = t.unescape() {
                    pending_title.push_str(&s);
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"text" => in_text = false,
                b"navPoint" => depth = depth.saturating_sub(1),
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    toc
}

fn extract_html_body(xhtml: &str) -> String {
    let lower = xhtml.to_ascii_lowercase();
    if let Some(b_start) = lower.find("<body") {
        if let Some(gt) = lower[b_start..].find('>') {
            let content_start = b_start + gt + 1;
            let content_end = lower[content_start..]
                .find("</body>")
                .map(|r| content_start + r)
                .unwrap_or(xhtml.len());
            return xhtml[content_start..content_end].to_string();
        }
    }
    format!("<p>{}</p>", escape_html(&strip_html_tags(xhtml)))
}

fn rewrite_img_srcs(html: &str, chap_dir: &str, map: &HashMap<String, String>) -> String {
    if map.is_empty() {
        return html.to_string();
    }
    let mut out = html.to_string();
    for (path, data_uri) in map {
        let filename_only = path.rsplit('/').next().unwrap_or(path);
        let rel_from_chap = path.strip_prefix(chap_dir).unwrap_or(path);
        for candidate in [path.as_str(), rel_from_chap, filename_only] {
            if !candidate.is_empty() {
                out = out.replace(&format!("src=\"{candidate}\""), &format!("src=\"{data_uri}\""));
                out = out.replace(&format!("src='{candidate}'"), &format!("src=\"{data_uri}\""));
                out = out.replace(&format!("xlink:href=\"{candidate}\""), &format!("xlink:href=\"{data_uri}\""));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn parses_minimal_epub() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zw.start_file("META-INF/container.xml", opts).unwrap();
            zw.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();
            zw.start_file("OEBPS/content.opf", opts).unwrap();
            zw.write_all(br#"<package><metadata><dc:title>Test Book</dc:title><dc:creator>Rust Author</dc:creator></metadata><manifest><item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/></spine></package>"#).unwrap();
            zw.start_file("OEBPS/ch1.xhtml", opts).unwrap();
            zw.write_all(br#"<html><body><h1>Chapter One</h1><p>Hello EPUB world</p></body></html>"#).unwrap();
            zw.finish().unwrap();
        }
        let doc = parse("book.epub", buf.get_ref()).unwrap();
        assert_eq!(doc.title, "Test Book");
        assert_eq!(doc.author.as_deref(), Some("Rust Author"));
        assert!(doc.html_body.contains("Hello EPUB world"));
        assert!(doc.plain_text.contains("Chapter One"));
    }
}
