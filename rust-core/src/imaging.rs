#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CropBox {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ColumnRegion {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

fn pixel_is_dark(rgba: &[u8], idx: usize, white_threshold: u8) -> bool {
    let a = rgba[idx + 3];
    if a < 16 {
        return false;
    }
    let r = rgba[idx] as u32;
    let g = rgba[idx + 1] as u32;
    let b = rgba[idx + 2] as u32;
    let lum = (299 * r + 587 * g + 114 * b) / 1000;
    lum < white_threshold as u32
}

/// Scans horizontal & vertical projections on RGBA buffer to trim empty margins
/// (1% noise tolerance, 2% safety padding) and returns normalized [0..1] CropBox.
pub fn compute_auto_crop(rgba: &[u8], width: u32, height: u32, white_threshold: u8) -> CropBox {
    let full = CropBox {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };
    if width == 0 || height == 0 || rgba.len() < (width as usize * height as usize * 4) {
        return full;
    }

    let w = width as usize;
    let h = height as usize;
    let mut row_dark = vec![0u32; h];
    let mut col_dark = vec![0u32; w];

    for y in 0..h {
        let row_offset = y * w * 4;
        for x in 0..w {
            let idx = row_offset + x * 4;
            if pixel_is_dark(rgba, idx, white_threshold) {
                row_dark[y] += 1;
                col_dark[x] += 1;
            }
        }
    }

    // Require at least ~0.4% of pixels (min 2) to ignore isolated scanner dust.
    let min_row_hits = ((w as f32) * 0.004).max(2.0) as u32;
    let min_col_hits = ((h as f32) * 0.004).max(2.0) as u32;

    let top_px = row_dark.iter().position(|&c| c >= min_row_hits);
    let bottom_px = row_dark.iter().rposition(|&c| c >= min_row_hits);
    let left_px = col_dark.iter().position(|&c| c >= min_col_hits);
    let right_px = col_dark.iter().rposition(|&c| c >= min_col_hits);

    let (Some(top), Some(bottom), Some(left), Some(right)) =
        (top_px, bottom_px, left_px, right_px)
    else {
        return full;
    };

    if right <= left || bottom <= top {
        return full;
    }

    let pad = 0.02f32;
    let l = ((left as f32 / w as f32) - pad).clamp(0.0, 0.9);
    let t = ((top as f32 / h as f32) - pad).clamp(0.0, 0.9);
    let r = (((right + 1) as f32 / w as f32) + pad).clamp(l + 0.05, 1.0);
    let b = (((bottom + 1) as f32 / h as f32) + pad).clamp(t + 0.05, 1.0);

    CropBox {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

/// Detects multi-column gutters inside the active content area so tablet/article
/// mode can step column-by-column cleanly.
pub fn detect_columns(rgba: &[u8], width: u32, height: u32) -> Vec<ColumnRegion> {
    let crop = compute_auto_crop(rgba, width, height, 235);
    if width < 40 || height < 40 || rgba.len() < (width as usize * height as usize * 4) {
        return vec![ColumnRegion {
            left: crop.left,
            top: crop.top,
            right: crop.right,
            bottom: crop.bottom,
        }];
    }

    let w = width as usize;
    let h = height as usize;
    let x0 = ((crop.left * w as f32) as usize).min(w - 1);
    let x1 = ((crop.right * w as f32) as usize).clamp(x0 + 1, w);
    let y0 = ((crop.top * h as f32) as usize).min(h - 1);
    let y1 = ((crop.bottom * h as f32) as usize).clamp(y0 + 1, h);

    let active_w = x1 - x0;
    let active_h = y1 - y0;
    if active_w < 20 || active_h < 20 {
        return vec![ColumnRegion {
            left: crop.left,
            top: crop.top,
            right: crop.right,
            bottom: crop.bottom,
        }];
    }

    let mut col_density = vec![0u32; active_w];
    for y in y0..y1 {
        let row_offset = y * w * 4;
        for (i, x) in (x0..x1).enumerate() {
            if pixel_is_dark(rgba, row_offset + x * 4, 230) {
                col_density[i] += 1;
            }
        }
    }

    // A vertical gutter has very low ink density across the height and spans >= 1.8% of content width.
    let gutter_ink_limit = ((active_h as f32) * 0.012) as u32;
    let min_gutter_w = ((active_w as f32) * 0.018).max(3.0) as usize;
    let min_col_w = ((active_w as f32) * 0.18) as usize;

    let mut gutters: Vec<(usize, usize)> = Vec::new();
    let mut run_start: Option<usize> = None;
    for (i, &cnt) in col_density.iter().enumerate() {
        if cnt <= gutter_ink_limit {
            if run_start.is_none() {
                run_start = Some(i);
            }
        } else if let Some(s) = run_start.take() {
            if i - s >= min_gutter_w && s > min_col_w && (active_w - i) > min_col_w {
                gutters.push((s, i));
            }
        }
    }

    if gutters.is_empty() {
        return vec![ColumnRegion {
            left: crop.left,
            top: crop.top,
            right: crop.right,
            bottom: crop.bottom,
        }];
    }

    let mut splits = Vec::new();
    for (gs, ge) in gutters {
        let mid = x0 + (gs + ge) / 2;
        if splits.last().map_or(true, |&prev| mid > prev + min_col_w) {
            splits.push(mid);
        }
    }

    let mut regions = Vec::new();
    let mut cur_x = x0;
    for split in splits {
        regions.push(ColumnRegion {
            left: (cur_x as f32 / w as f32).clamp(0.0, 1.0),
            top: crop.top,
            right: (split as f32 / w as f32).clamp(0.0, 1.0),
            bottom: crop.bottom,
        });
        cur_x = split;
    }
    regions.push(ColumnRegion {
        left: (cur_x as f32 / w as f32).clamp(0.0, 1.0),
        top: crop.top,
        right: crop.right,
        bottom: crop.bottom,
    });

    regions
}

/// Luminance-preserving warm dark inversion for comfortable night reading of scans.
pub fn invert_rgba_night_mode(rgba: &[u8]) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for px in out.chunks_exact_mut(4) {
        // Warm dark gray background (#141518) and soft cream ink (#E6E1D6)
        let r = 255u8.saturating_sub(px[0]);
        let g = 255u8.saturating_sub(px[1]);
        let b = 255u8.saturating_sub(px[2]);
        px[0] = ((r as u16 * 212) / 255 + 20).min(240) as u8;
        px[1] = ((g as u16 * 207) / 255 + 21).min(235) as u8;
        px[2] = ((b as u16 * 196) / 255 + 24).min(225) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank_rgba(w: usize, h: usize, val: u8) -> Vec<u8> {
        let mut buf = vec![val; w * h * 4];
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
        buf
    }

    fn paint_rect(buf: &mut [u8], w: usize, x0: usize, y0: usize, x1: usize, y1: usize, val: u8) {
        for y in y0..y1 {
            for x in x0..x1 {
                let idx = (y * w + x) * 4;
                buf[idx] = val;
                buf[idx + 1] = val;
                buf[idx + 2] = val;
                buf[idx + 3] = 255;
            }
        }
    }

    #[test]
    fn auto_crop_trims_white_margins() {
        let w = 200;
        let h = 200;
        let mut buf = blank_rgba(w, h, 255);
        paint_rect(&mut buf, w, 40, 30, 160, 170, 20);
        let crop = compute_auto_crop(&buf, w as u32, h as u32, 235);
        assert!(crop.left > 0.15 && crop.left < 0.22, "left={}", crop.left);
        assert!(crop.right > 0.78 && crop.right < 0.85, "right={}", crop.right);
        assert!(crop.top > 0.10 && crop.top < 0.17, "top={}", crop.top);
        assert!(crop.bottom > 0.83 && crop.bottom < 0.90, "bottom={}", crop.bottom);
    }

    #[test]
    fn detect_two_columns_finds_gutter() {
        let w = 240;
        let h = 200;
        let mut buf = blank_rgba(w, h, 255);
        // Left column: x=20..105, Right column: x=135..220
        paint_rect(&mut buf, w, 20, 20, 105, 180, 15);
        paint_rect(&mut buf, w, 135, 20, 220, 180, 15);
        let cols = detect_columns(&buf, w as u32, h as u32);
        assert_eq!(cols.len(), 2, "cols={cols:?}");
        assert!(cols[0].right > 0.43 && cols[0].right < 0.57);
        assert!((cols[1].left - cols[0].right).abs() < 0.01);
    }

    #[test]
    fn night_mode_inverts_white_to_dark_warm_gray() {
        let white = vec![255, 255, 255, 255, 0, 0, 0, 255];
        let inv = invert_rgba_night_mode(&white);
        assert!(inv[0] < 35 && inv[1] < 35 && inv[2] < 35);
        assert!(inv[4] > 200 && inv[5] > 200 && inv[6] > 190);
    }
}
