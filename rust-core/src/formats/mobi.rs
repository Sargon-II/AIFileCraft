use crate::error::ReaderError;
use crate::formats::{escape_html, strip_html_tags, DocFormat, ParsedDocument};

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    if data.len() < 86 {
        return Err(ReaderError::InvalidData {
            msg: "MOBI file too short".into(),
        });
    }

    let num_records = u16::from_be_bytes([data[76], data[77]]) as usize;
    let rec_table_end = 78 + num_records * 8;
    if num_records < 2 || data.len() < rec_table_end {
        return Err(ReaderError::InvalidData {
            msg: "Invalid PalmDB record table".into(),
        });
    }

    let mut offsets = Vec::with_capacity(num_records);
    for i in 0..num_records {
        let base = 78 + i * 8;
        let off = u32::from_be_bytes([data[base], data[base + 1], data[base + 2], data[base + 3]]) as usize;
        offsets.push(off);
    }

    let rec0 = slice_record(data, &offsets, 0)?;
    if rec0.len() < 16 {
        return Err(ReaderError::InvalidData {
            msg: "Invalid PalmDOC header".into(),
        });
    }

    let compression = u16::from_be_bytes([rec0[0], rec0[1]]);
    let text_record_count = u16::from_be_bytes([rec0[8], rec0[9]]) as usize;
    let max_rec = (text_record_count + 1).min(num_records);

    // Optional MOBI header inside record 0
    let mut title = filename.to_string();
    let mut is_utf8 = true;
    let mut warnings = Vec::new();
    if rec0.len() >= 96 && &rec0[16..20] == b"MOBI" {
        let encoding = u32::from_be_bytes([rec0[28], rec0[29], rec0[30], rec0[31]]);
        is_utf8 = encoding == 65001;
        let full_name_off = u32::from_be_bytes([rec0[84], rec0[85], rec0[86], rec0[87]]) as usize;
        let full_name_len = u32::from_be_bytes([rec0[88], rec0[89], rec0[90], rec0[91]]) as usize;
        if full_name_off + full_name_len <= rec0.len() && full_name_len > 0 {
            let t = decode_mobi_bytes(&rec0[full_name_off..full_name_off + full_name_len], is_utf8);
            if !t.trim().is_empty() {
                title = t.trim().to_string();
            }
        }
    }

    let mut raw_text = Vec::new();
    for idx in 1..max_rec {
        let rec = slice_record(data, &offsets, idx)?;
        match compression {
            1 => raw_text.extend_from_slice(rec),
            2 => raw_text.extend_from_slice(&decompress_palmdoc_lz77(rec)),
            other => {
                warnings.push(format!("Unsupported MOBI compression code {other} (HUFF/CDIC not supported)"));
                break;
            }
        }
    }

    let decoded = decode_mobi_bytes(&raw_text, is_utf8);
    let html_body = if decoded.contains("<html") || decoded.contains("<p") || decoded.contains("<div") {
        format!("<article class=\"ebook-doc mobi-doc\">{decoded}</article>")
    } else {
        let paras: String = decoded
            .split("\n\n")
            .map(|p| format!("<p>{}</p>\n", escape_html(p.trim())))
            .collect();
        format!("<article class=\"ebook-doc mobi-doc\">{paras}</article>")
    };
    let plain_text = strip_html_tags(&html_body);

    Ok(ParsedDocument {
        format: DocFormat::Mobi,
        title,
        author: None,
        html_body,
        plain_text,
        toc: Vec::new(),
        page_count: text_record_count.max(1) as u32,
        editable_source: None,
        warnings,
    })
}

fn slice_record<'a>(data: &'a [u8], offsets: &[usize], idx: usize) -> Result<&'a [u8], ReaderError> {
    let start = offsets[idx];
    let end = if idx + 1 < offsets.len() {
        offsets[idx + 1]
    } else {
        data.len()
    };
    if start > end || end > data.len() {
        return Err(ReaderError::InvalidData {
            msg: format!("Corrupt MOBI record {idx} bounds"),
        });
    }
    Ok(&data[start..end])
}

fn decode_mobi_bytes(bytes: &[u8], utf8: bool) -> String {
    if utf8 {
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        let (cow, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
        cow.into_owned()
    }
}

/// Standard PalmDOC LZ77 decompression used by MOBI/PRC.
pub fn decompress_palmdoc_lz77(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() * 2);
    let mut i = 0usize;
    while i < input.len() {
        let b = input[i];
        i += 1;
        match b {
            0x00 => out.push(0x00),
            0x01..=0x08 => {
                let count = b as usize;
                let end = (i + count).min(input.len());
                out.extend_from_slice(&input[i..end]);
                i = end;
            }
            0x09..=0x7F => out.push(b),
            0x80..=0xBF => {
                if i >= input.len() {
                    break;
                }
                let b2 = input[i];
                i += 1;
                let pair = (((b as usize) << 8) | (b2 as usize)) & 0x3FFF;
                let dist = pair >> 3;
                let len = (pair & 0x07) + 3;
                if dist == 0 || dist > out.len() {
                    continue;
                }
                for _ in 0..len {
                    let src = out.len() - dist;
                    out.push(out[src]);
                }
            }
            0xC0..=0xFF => {
                out.push(b' ');
                out.push(b ^ 0x80);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decompresses_palmdoc_literal_and_space_pair() {
        // 0xC0|'a' -> " a", 0x03 'b','c','d' -> "bcd"
        let compressed = [b'a' ^ 0x80, 0x03, b'b', b'c', b'd'];
        let dec = decompress_palmdoc_lz77(&compressed);
        assert_eq!(String::from_utf8_lossy(&dec), " abcd");
    }
}
