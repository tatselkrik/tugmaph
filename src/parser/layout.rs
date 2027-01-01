use super::{LIMIT, ReadResult};
use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};

#[derive(Default)]
pub(super) struct Layout {
    pub width: f64,
    pieces: Vec<Piece>,
}
struct Piece {
    x: f64,
    end: f64,
    y: f64,
    h: f64,
    text: String,
}

// A design can have a centered banner followed by two or three independent
// panels. Require adjacent section titles and a clear channel down each
// boundary. Keep the banner above all columns even when it fits inside one.
fn panels(runs: &mut [Piece], width: f64) -> bool {
    let Some(start) = runs
        .iter()
        .take(8)
        .position(|r| super::fields::panel_title(&r.text))
    else {
        return false;
    };
    let body = &mut runs[start..];
    let first = &body[0];
    let mut titles: Vec<_> = body
        .iter()
        .take(4)
        .take_while(|r| {
            r.y - first.y <= first.h.max(r.h) * 1.3 && super::fields::panel_title(&r.text)
        })
        .collect();
    if !(2..=3).contains(&titles.len()) {
        return false;
    }
    titles.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut cuts = Vec::new();
    for pair in titles.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        if b.x - a.x < width * 0.16 || b.x - a.end < a.h {
            return false;
        }
        cuts.push(b.x - b.h * 0.65);
    }
    let column = |r: &Piece| cuts.partition_point(|x| *x <= r.x);
    let mut counts = [0; 3];
    for r in body.iter() {
        let n = column(r);
        if cuts.get(n).is_some_and(|&cut| r.end > cut) {
            return false;
        }
        counts[n] += 1;
    }
    if counts[..titles.len()].iter().any(|&n| n < 2) {
        return false;
    }
    body.sort_by_key(column);
    true
}

impl Layout {
    pub fn new(width: f64) -> Self {
        Self {
            width,
            ..Default::default()
        }
    }
    pub fn add(&mut self, x: f64, y: f64, w: f64, h: f64, s: &str) -> ReadResult<()> {
        if self.pieces.len() >= 50000 || s.len() > 4096 {
            return Err(LIMIT);
        }
        if !s.trim().is_empty() && [x, y, w, h].iter().all(|v| v.is_finite()) {
            self.pieces.push(Piece {
                x,
                end: x + w.abs(),
                y,
                h: h.abs().max(1.),
                text: s.into(),
            });
        }
        Ok(())
    }

    // Merge nearby baselines first. Wide gaps stay separate until we know
    // whether they form a repeated gutter or a right-aligned date column.
    pub fn lines(mut self) -> Vec<String> {
        self.pieces.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut runs = Vec::<Piece>::new();
        let mut rest = self.pieces.as_mut_slice();
        while let Some(first) = rest.first() {
            let n = rest.partition_point(|p| p.y - first.y <= first.h * 0.4);
            let (row, next) = rest.split_at_mut(n);
            rest = next;
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut start = true;
            for part in row {
                if !start && let Some(prev) = runs.last_mut() {
                    let gap = part.x - prev.end;
                    let em = part.h.min(prev.h);
                    if gap < em * 1.55 {
                        if gap > em * 0.14 {
                            prev.text.push(' ')
                        }
                        prev.text.push_str(&part.text);
                        prev.end = prev.end.max(part.end);
                        continue;
                    }
                }
                runs.push(Piece {
                    text: std::mem::take(&mut part.text),
                    ..*part
                });
                start = false;
            }
        }
        if panels(&mut runs, self.width) {
            return runs.into_iter().map(|r| r.text).collect();
        }
        // Search for an empty vertical channel with several lines on each
        // side. Ignore full-width titles above the start of the columns.
        let mut best = None;
        let mut score = 0;
        for percent in 19..=76 {
            let cut = self.width * f64::from(percent) / 100.;
            let mut left = 0;
            let mut right = 0;
            let mut dates = 0;
            let mut crossed = 0;
            let mut begin = 0;
            for (i, run) in runs.iter().enumerate() {
                if run.end < cut {
                    left += 1
                } else if run.x >= cut {
                    right += 1;
                    if super::fields::is_dates(&run.text) {
                        dates += 1;
                    }
                } else if i < 4 && (left == 0 || right == 0) {
                    begin = i + 1;
                    left = 0;
                    right = 0;
                    dates = 0;
                } else {
                    crossed += 1
                }
            }
            let strength = left.min(right) - 3 * crossed;
            if left >= 2 && right >= 2 && dates * 2 < right && strength > score {
                score = strength;
                best = Some((cut, begin));
            }
        }
        if let Some((cut, begin)) = best {
            runs[begin..].sort_by_key(|r| r.x >= cut);
        }
        runs.into_iter().map(|r| r.text).collect()
    }
}

impl OutputDev for Layout {
    fn begin_page(
        &mut self,
        _: u32,
        b: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.width = b.urx - b.llx;
        Ok(())
    }
    fn output_character(
        &mut self,
        t: &Transform,
        width: f64,
        _: f64,
        size: f64,
        s: &str,
    ) -> Result<(), OutputError> {
        let h = size * t.m21.hypot(t.m22);
        self.add(t.m31, -t.m32, width * size * t.m11.hypot(t.m12), h, s)
            .map_err(|_| OutputError::FormatError(std::fmt::Error))
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}
