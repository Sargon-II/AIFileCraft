use crate::error::ReaderError;
use crate::formats::{DocFormat, ParsedDocument, TocItem};
use crate::search::{search_plain_text, SearchMatch};
use lopdf::Document;

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let mut page_count = 1u32;
    let mut plain_text = String::new();
    let mut warnings = Vec::new();

    // Guard against lopdf panics or quirks on unusual PDFs; Android's native PdfRenderer
    // will still render the PDF cleanly even if lopdf cannot extract text.
    let load_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Document::load_mem(data)));
    match load_res {
        Ok(Ok(doc)) => {
            let pages = doc.get_pages();
            page_count = pages.len().max(1) as u32;
            // Limit upfront text extraction to avoid OOM/slowness on huge scanned PDFs
            for (idx, p_num) in pages.keys().enumerate() {
                if idx >= 150 {
                    break;
                }
                if let Ok(txt) = doc.extract_text(&[*p_num]) {
                    plain_text.push_str(&txt);
                    plain_text.push('\n');
                }
            }
        }
        Ok(Err(e)) => {
            warnings.push(format!("Предпросмотр текста PDF недоступен ({e}), используется нативный рендер."));
        }
        Err(_) => {
            warnings.push("Парсер текста PDF пропустил нестандартный поток; используется нативный рендер.".into());
        }
    }

    let toc = (1..=page_count)
        .map(|p| TocItem {
            title: format!("Страница {p}"),
            anchor: p.to_string(),
            level: 1,
        })
        .collect();

    Ok(ParsedDocument {
        format: DocFormat::Pdf,
        title: filename.to_string(),
        author: None,
        html_body: String::new(),
        plain_text,
        toc,
        page_count,
        editable_source: None,
        warnings,
    })
}

pub fn search_pdf_bytes(data: &[u8], query: &str, max_results: u32) -> Vec<SearchMatch> {
    if query.trim().is_empty() || max_results == 0 {
        return Vec::new();
    }
    let Ok(Ok(doc)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Document::load_mem(data))) else {
        return Vec::new();
    };
    let pages = doc.get_pages();
    let mut all_hits = Vec::new();

    for (idx, p_num) in pages.keys().enumerate() {
        if let Ok(page_text) = doc.extract_text(&[*p_num]) {
            let remaining = max_results.saturating_sub(all_hits.len() as u32);
            if remaining == 0 {
                break;
            }
            let mut hits = search_plain_text(&page_text, query, idx as u32, remaining);
            for h in &mut hits {
                h.index = all_hits.len() as u32;
                all_hits.push(h.clone());
                if all_hits.len() >= max_results as usize {
                    break;
                }
            }
        }
    }
    all_hits
}
