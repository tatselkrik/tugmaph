//! A read-only view over the editable work and education fields.
//! Never infer tenure, fill gaps, or assign loose dates to a guessed employer.
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+)?(?:19|20)\d{2}(?:\s*(?:[-–—]|to)\s*(?:(?:[a-z.]{3,10}\s+)?(?:19|20)\d{2}|present|current|now|kasalukuyan))?$").unwrap()
});

#[derive(Debug, PartialEq)]
pub struct Entry<'a> {
    pub heading: &'a str,
    pub details: Vec<&'a str>,
    pub period: Option<&'a str>,
    pub lines: Range<usize>,
}

pub fn entries(text: &str) -> Vec<Entry<'_>> {
    let lines: Vec<_> = text.lines().map(str::trim).collect();
    let mut entries = vec![];
    let mut start = 0;
    while start < lines.len() {
        if lines[start].is_empty() {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < lines.len() && !lines[end].is_empty() {
            end += 1;
        }
        let dates: Vec<_> = (start..end)
            .filter(|&i| PERIOD.is_match(lines[i]))
            .collect();
        let mut push = |span: Range<usize>, date: Option<usize>| {
            let mut body = span.clone().filter(|&i| Some(i) != date).map(|i| lines[i]);
            entries.push(Entry {
                heading: body.next().unwrap_or_default(),
                details: body.collect(),
                period: date.map(|d| lines[d]),
                lines: span,
            });
        };
        // Split repeated records only when each date delimits a nonempty
        // block on the same side. Keep mixed or interior dates in context.
        let separated = dates.windows(2).all(|d| d[1] > d[0] + 1);
        let leading = dates.first() == Some(&start);
        let trailing = dates.last() == Some(&(end - 1));
        if separated && leading != trailing {
            if leading {
                for (n, &date) in dates.iter().enumerate() {
                    push(date..dates.get(n + 1).copied().unwrap_or(end), Some(date));
                }
            } else {
                let mut from = start;
                for date in dates {
                    push(from..date + 1, Some(date));
                    from = date + 1;
                }
            }
        } else {
            push(start..end, None);
        }
        start = end;
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_periods_and_line_provenance() {
        let a =
            entries("Assistant\nLocal Studio\nJan 2022 – Present\nClerk\nSample Co.\n2019 - 2021");
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].period, Some("Jan 2022 – Present"));
        assert_eq!(a[1].heading, "Clerk");
        assert_eq!(a[1].details, ["Sample Co."]);
        assert_eq!(a[1].lines, 3..6);
        let b = entries("2020\nBS Economics\nSample University\n2016\nSecondary School");
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].heading, "BS Economics");
        assert_eq!(b[1].period, Some("2016"));
    }
    #[test]
    fn ambiguous_dates_stay_visible_and_manual_breaks_are_respected() {
        let e = entries("Engineer\n2020 - 2023\nProject A\n\n2018\n2019\nCourse B");
        assert_eq!(e.len(), 2);
        assert!(e.iter().all(|v| v.period.is_none()));
        assert_eq!(e[0].details, ["2020 - 2023", "Project A"]);
        assert_eq!(e[1].lines, 4..7);
        assert!(entries("\n  \n").is_empty());
    }
}
