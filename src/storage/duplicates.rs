use super::*;

#[derive(Debug, PartialEq)]
pub struct DuplicateReview {
    key: Option<Key>,
    draft: Profile,
    pub matches: Vec<Match>,
    pub changed: bool,
}

#[derive(Debug, PartialEq)]
pub struct Match {
    pub key: Key,
    pub name: String,
    pub archived: bool,
    pub reasons: Vec<&'static str>,
}

// Keep compound surnames, accents, middle names and suffixes. Only reorder
// when there is an explicit family-name comma, never sort the name tokens.
fn words(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn name_key(name: &str) -> String {
    if let Some((family, rest)) = name.split_once(',') {
        let suffix = |s: &str| matches!(words(s).as_str(), "jr" | "sr" | "ii" | "iii" | "iv" | "v");
        if !suffix(rest) {
            let (given, end) = rest
                .rsplit_once(',')
                .filter(|(_, s)| suffix(s))
                .unwrap_or((rest, ""));
            return words(&format!("{given} {family} {end}"));
        }
    }
    words(name)
}

fn reasons(a: &Profile, b: &Profile) -> Vec<&'static str> {
    let a = &a.values;
    let b = &b.values;
    let mut found = vec![];
    if !a[1].is_empty() && a[1].eq_ignore_ascii_case(&b[1]) {
        found.push("Email");
    }
    if let Some(phone) = phone_key(&a[2])
        && Some(phone) == phone_key(&b[2])
    {
        found.push("Phone");
    }
    let name = name_key(&a[0]);
    if name.split_whitespace().count() >= 2 && name == name_key(&b[0]) {
        for (index, reason) in [(4, "Name + work history"), (5, "Name + education")] {
            let section = words(&a[index]);
            if section.split_whitespace().count() >= 4
                && section.chars().filter(|c| c.is_alphanumeric()).count() >= 18
                && section == words(&b[index])
            {
                found.push(reason);
            }
        }
    }
    if found.is_empty() && a == b && a[4..].iter().any(|s| !s.trim().is_empty()) {
        found.push("Identical profile fields");
    }
    found
}

// Compare inside the write transaction. A confirmation covers exactly one
// draft and the ordered set of records (including revisions) shown to HR.
pub(super) fn check(
    tx: &rusqlite::Transaction<'_>,
    key: Option<Key>,
    draft: &Profile,
    pending: &mut Option<DuplicateReview>,
) -> Result<()> {
    let prior = pending.take();
    let mut stmt = tx.prepare("SELECT id, revision, archived, profile FROM applicants WHERE id<>? ORDER BY archived, id").map_err(|_| DB)?;
    let mut rows = stmt.query([key.map_or(-1, |k| k.id)]).map_err(|_| DB)?;
    let mut matches = Vec::new();
    while let Some(row) = rows.next().map_err(|_| DB)? {
        let blob: Vec<u8> = row.get(3).map_err(|_| DB)?;
        let other: Profile = serde_json::from_slice(&protect(&blob, false)?).map_err(|_| DB)?;
        let reasons = reasons(draft, &other);
        if !reasons.is_empty() {
            matches.push(Match {
                key: Key {
                    id: row.get(0).map_err(|_| DB)?,
                    revision: row.get(1).map_err(|_| DB)?,
                },
                archived: row.get(2).map_err(|_| DB)?,
                name: other.values[0].clone(),
                reasons,
            });
        }
    }
    if matches.is_empty()
        || prior
            .as_ref()
            .is_some_and(|old| old.key == key && &old.draft == draft && old.matches == matches)
    {
        return Ok(());
    }
    *pending = Some(DuplicateReview {
        key,
        draft: draft.clone(),
        changed: prior.is_some(),
        matches,
    });
    Err(DUPLICATE)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changed_contacts_require_corroboration_and_preserve_name_differences() {
        let mut a = Profile {
            values: Default::default(),
            ext: "txt".into(),
        };
        a.values[0] = "Ana María De la Cruz Jr.".into();
        a.values[3] = "Bacolod City".into();
        assert!(reasons(&a, &a).is_empty());
        let mut b = a.clone();
        b.ext = "pdf".into();
        b.values[0] = "DE LA CRUZ, Ana María, Jr".into();
        b.values[1] = "new@example.org".into();
        a.values[4] = "Office assistant".into();
        b.values[4] = a.values[4].clone();
        assert!(reasons(&a, &b).is_empty());
        a.values[4] = "Office assistant • Sample Company\n2021–2024".into();
        b.values[4] = "office assistant   sample company 2021 - 2024".into();
        assert_eq!(reasons(&a, &b), ["Name + work history"]);
        a.values[5] = "BS Accountancy, Example College 2020".into();
        b.values[5] = a.values[5].clone();
        assert_eq!(reasons(&a, &b), ["Name + work history", "Name + education"]);
        b.values[4].clear();
        assert_eq!(reasons(&a, &b), ["Name + education"]);
        for other in [
            "Ana María De la Cruz Sr.",
            "Ana De la Cruz Jr",
            "Ana María Cruz Jr",
            "Ana Maria De la Cruz Jr",
            "María Ana De la Cruz Jr",
        ] {
            b.values[0] = other.into();
            assert!(reasons(&a, &b).is_empty());
        }
    }
}
