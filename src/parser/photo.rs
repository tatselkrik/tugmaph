//! Prepare a temporary grayscale copy for OCR. The reviewer always sees the
//! original page. Avoid resampling already straight, high-contrast documents.
pub(super) fn prepare(rgba: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    if w.min(h) < 120 {
        return None;
    }
    let gray: Vec<u8> = rgba
        .chunks_exact(4)
        .map(|p| ((77 * u32::from(p[0]) + 150 * u32::from(p[1]) + 29 * u32::from(p[2])) >> 8) as u8)
        .collect();
    let mut hist = [0usize; 256];
    for &v in &gray {
        hist[v as usize] += 1;
    }
    let percentile = |n| {
        let mut total = 0;
        hist.iter()
            .position(|&v| {
                total += v;
                total > n
            })
            .unwrap_or(255)
    };
    let dark = percentile(gray.len() / 1000);
    let light = percentile(gray.len() * 99 / 100);
    let range = light - dark;
    if range < 8 || light < 100 {
        return None;
    }
    let faint = range < 120;
    let angle = tilt(&gray, w, h);
    if !faint && angle == 0. {
        return None;
    }
    let ink = if faint { contrast(&gray, w, h) } else { gray };
    if angle == 0. {
        return Some(ink);
    }
    let (sin, cos) = angle.sin_cos();
    let (cx, cy) = (w as f32 / 2., h as f32 / 2.);
    let mut out = vec![255; w * h];
    for (i, v) in out.iter_mut().enumerate() {
        let (x, y) = ((i % w) as f32 - cx, (i / w) as f32 - cy);
        let a = (cx + x * cos - y * sin).round();
        let b = (cy + x * sin + y * cos).round();
        if a >= 0. && a < w as f32 && b >= 0. && b < h as f32 {
            *v = ink[b as usize * w + a as usize];
        }
    }
    Some(out)
}

// Count rising ink edges falling on each candidate baseline. Require a clear
// peak over the unrotated score and limit both samples and angles.
fn tilt(gray: &[u8], w: usize, h: usize) -> f32 {
    let mut edges = Vec::new();
    for y in (2..h).step_by(2) {
        for x in (0..w).step_by(3) {
            let i = y * w + x;
            if gray[i - w * 2].saturating_sub(gray[i]) >= 9 {
                edges.push((x as f32, y as f32));
                if edges.len() > 60000 {
                    return 0.;
                }
            }
        }
    }
    if edges.len() < 100 {
        return 0.;
    }
    let mut bins = vec![0u32; h + w];
    let mut score = |step: i32| {
        bins.fill(0);
        let slope = (step as f32 * 0.25).to_radians().tan();
        let mut value = 0u64;
        for &(x, y) in &edges {
            let bin = &mut bins[((y + w as f32 * 0.5 - x * slope) / 3.) as usize];
            value += u64::from(*bin);
            *bin += 1;
        }
        value
    };
    let straight = score(0);
    let (peak, step) = (-20..=20).map(|step| (score(step), step)).max().unwrap();
    if step.abs() >= 3 && peak * 10 > straight * 14 {
        (step as f32 * 0.25).to_radians()
    } else {
        0.
    }
}

// Estimate the local paper tone with a summed-area table, so a shadow at
// one edge does not set the threshold for every character on the page.
fn contrast(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    let stride = w + 1;
    let mut sum = vec![0u32; stride * (h + 1)];
    for (y, row) in gray.chunks_exact(w).enumerate() {
        let mut total = 0;
        for (x, &v) in row.iter().enumerate() {
            total += u32::from(v);
            sum[(y + 1) * stride + x + 1] = sum[y * stride + x + 1] + total;
        }
    }
    let radius = w.max(h) / 50;
    gray.iter()
        .enumerate()
        .map(|(i, &v)| {
            let (x, y) = (i % w, i / w);
            let (l, r) = (x.saturating_sub(radius), (x + radius + 1).min(w));
            let (t, b) = (y.saturating_sub(radius), (y + radius + 1).min(h));
            let area = sum[b * stride + r]
                - sum[t * stride + r]
                - (sum[b * stride + l] - sum[t * stride + l]);
            let paper = area / ((b - t) * (r - l)) as u32;
            let delta = paper.saturating_sub(u32::from(v) + 3);
            255u8.saturating_sub((delta * 14).min(255) as u8)
        })
        .collect()
}
