use crate::error::ReaderError;
use crate::formats::{DocFormat, ParsedDocument, TocItem};

/// Parses EA-IFF85 `AT&TFORM` DjVu headers for metadata, page count (DIRM),
/// and embedded plain-text chunks (`TXTa`) for search. Pixel rasterization is
/// performed offline in Android via the bundled `djvu.js` worker.
pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    if !data.starts_with(b"AT&TFORM") || data.len() < 16 {
        return Err(ReaderError::InvalidData {
            msg: "Not a valid DjVu (AT&TFORM) file".into(),
        });
    }

    let form_type = &data[12..16];
    let mut page_count = 1u32;
    let mut plain_text = String::new();

    if form_type == b"DJVM" {
        // Scan top-level IFF chunks inside DJVM to find DIRM (bundled page directory)
        let mut pos = 16usize;
        while pos + 8 <= data.len() {
            let chunk_id = &data[pos..pos + 4];
            let chunk_len =
                u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
                    as usize;
            let body_start = pos + 8;
            let body_end = (body_start + chunk_len).min(data.len());
            if chunk_id == b"DIRM" && body_end >= body_start + 3 {
                page_count = u16::from_be_bytes([data[body_start + 1], data[body_start + 2]]) as u32;
            } else if chunk_id == b"TXTa" && body_end > body_start + 4 {
                let txt_len = ((data[body_start] as usize) << 16)
                    | ((data[body_start + 1] as usize) << 8)
                    | (data[body_start + 2] as usize);
                let t_end = (body_start + 3 + txt_len).min(body_end);
                plain_text.push_str(&String::from_utf8_lossy(&data[body_start + 3..t_end]));
                plain_text.push('\n');
            }
            let padded = chunk_len + (chunk_len % 2);
            pos = body_start.saturating_add(padded);
            if chunk_len == 0 {
                break;
            }
        }
    }

    let page_count = page_count.max(1);
    let toc = (1..=page_count)
        .map(|p| TocItem {
            title: format!("Страница {p}"),
            anchor: p.to_string(),
            level: 1,
        })
        .collect();

    Ok(ParsedDocument {
        format: DocFormat::Djvu,
        title: filename.to_string(),
        author: None,
        html_body: String::new(),
        plain_text,
        toc,
        page_count,
        editable_source: None,
        warnings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_djvm_dirm_page_count() {
        let mut djvu = Vec::new();
        djvu.extend_from_slice(b"AT&TFORM");
        djvu.extend_from_slice(&20u32.to_be_bytes());
        djvu.extend_from_slice(b"DJVM");
        djvu.extend_from_slice(b"DIRM");
        djvu.extend_from_slice(&3u32.to_be_bytes());
        djvu.push(0x81); // bundled flag
        djvu.extend_from_slice(&7u16.to_be_bytes()); // 7 pages
        djvu.push(0); // pad
        let doc = parse("scan.djvu", &djvu).unwrap();
        assert_eq!(doc.page_count, 7);
    }
}
