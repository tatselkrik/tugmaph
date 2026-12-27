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
