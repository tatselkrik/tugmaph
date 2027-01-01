use super::PageData;
use regex::Regex;
use std::sync::LazyLock;

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[a-z0-9._%+'-]+@[a-z0-9][a-z0-9.-]*\.[a-z]{2,}").unwrap());
// Capture the entire number-shaped run, including possible OCR substitutions.
// Never turn letters into digits or accept a valid suffix of a longer number.
static CONTACT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\+\s*|\()?[\dOoIl](?:[ \t().‐‑–—-]*[\dOoIl]){7,}").unwrap()
});
static PHONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:\+?63(?:\(0\))?|0)9[0-9]{9}|(?:(?:\+63|0)(?:2[0-9]{8}|[3-8][0-9]{8})|\(0(?:2|[3-8][0-9])\)[0-9]{7,8}))$").unwrap()
});
pub fn phone_key(s: &str) -> Option<String> {
    let mut compact = String::new();
    let mut last_sep = false;
    for c in s
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '\u{a0}' | '\u{202f}'))
    {
        if ".‐‑–—-".contains(c) {
            if last_sep || compact.is_empty() {
                return None;
            }
            last_sep = true;
        } else {
            compact.push(c);
            last_sep = false;
        }
    }
    if last_sep || !PHONE.is_match(&compact) {
        return None;
    }
    let local = compact
        .trim_start_matches('+')
        .replace("(0)", "")
        .replace(['(', ')'], "");
    let national = local
        .strip_prefix("63")
        .or_else(|| local.strip_prefix('0'))?;
    (national.len() == 9 || (national.starts_with('9') && national.len() == 10))
        .then(|| format!("0{national}"))
}

pub fn valid_email(value: &str) -> bool {
    let s = value.trim();
    EMAIL.find(s).is_some_and(|m| m.as_str() == s)
        && !s.contains("..")
        && !s.starts_with('.')
        && !s.contains(".@")
        && !s.contains("-.")
        && !s.contains(".-")
}

pub(super) fn email_disagreement(first: &[String], second: &[String]) -> bool {
    let addresses = |lines: &[String]| {
        lines
            .iter()
            .flat_map(|line| EMAIL.find_iter(line))
            .map(|m| m.as_str().to_ascii_lowercase())
            .collect::<std::collections::BTreeSet<_>>()
    };
    addresses(first) != addresses(second)
}

impl Field {
    pub fn invalid(&self) -> bool {
        let value = self.value.trim();
        !value.is_empty()
            && match self.label {
                "Phone" => phone_key(value).is_none(),
                "Email" => !valid_email(value),
                _ => false,
            }
    }
    pub fn filled(&self) -> bool {
        !self.value.trim().is_empty() && !self.invalid()
    }
}
static DATES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:19|20)\d{2}\s*(?:[-–—]|to)\s*(?:(?:[a-z.]{3,10}\s+)?(?:19|20)\d{2}|present|current|now|kasalukuyan)\b").unwrap()
});
static CITY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:city|philippines|metro manila|negros occidental|negros oriental|cebu|bacolod|iloilo|quezon city|manila|davao)\b|,\s*(?:aklan|antique|capiz|guimaras|palawan|bohol|leyte|samar|rizal|cavite|bulacan|laguna|batangas|pampanga|tarlac|pangasinan|benguet|albay|zambales|bukidnon|misamis oriental|misamis occidental|south cotabato|davao del sur|davao del norte|zamboanga del sur|zamboanga del norte|nueva ecija|nueva vizcaya|isabela|cagayan|bataan|sorsogon|la union|ilocos norte|ilocos sur|camarines sur|camarines norte|eastern samar|northern samar|southern leyte|surigao del sur|surigao del norte|batanes|sultan kudarat|cotabato)$|^(?:brgy\.?|barangay|purok|sitio)\s+[^,]+,").unwrap()
});
static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:designer|manager|analyst|developer|assistant|engineer|specialist|writer|teacher|supervisor|coordinator|officer|associate|executive|consultant|graduate|professional|administrator|nurse|technician|director|student|curriculum|resume|résumé|applicant|portfolio|page|university|college|school|company|inc|corporation|studio|contact|email|phone|mobile|linkedin)\b").unwrap()
});

pub(super) fn is_dates(s: &str) -> bool {
    DATES.is_match(s)
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Name,
    Email,
    Phone,
    Location,
    Work,
    Education,
    Skills,
    Languages,
    Training,
    Stop,
    Contacts,
    References,
}
use Kind::*;
const FIELDS: [(Kind, &str); 9] = [
    (Name, "Full name"),
    (Email, "Email"),
    (Phone, "Phone"),
    (Location, "Location"),
    (Work, "Work experience"),
    (Education, "Education"),
    (Skills, "Skills and tools"),
    (Languages, "Languages"),
    (Training, "Training and certifications"),
];
pub struct Field {
    pub label: &'static str,
    pub value: String,
    pub original: String,
    pub sources: Vec<(usize, usize)>,
    pub multiple: bool,
    pub ambiguous: bool,
    pub inferred: bool,
}
fn heading(s: &str) -> Option<Kind> {
    let key = s
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    // Some PDFs position each capital letter separately with irregular spacing.
    Some(match key.replace(' ', "").as_str() {
        "name" | "fullname" | "pangalan" | "buongpangalan" => Name,
        "email" | "e-mail" | "emailaddress" => Email,
        "phone" | "mobile" | "phonenumber" | "contactnumber" | "cellphone" | "mobilenumber"
        | "numerongtelepono" | "telepono" => Phone,
        "location"
        | "address"
        | "homeaddress"
        | "currentaddress"
        | "permanentaddress"
        | "kasalukuyangtirahan"
        | "lokasyon"
        | "tirahan" => Location,
        "personalinformation"
        | "personaldetails"
        | "contact"
        | "contactdetails"
        | "contactinformation"
        | "contacts" => Contacts,
        "earlierexperience"
        | "workexperience"
        | "experience"
        | "professionalexperience"
        | "employmenthistory"
        | "workhistory"
        | "employment"
        | "relevantexperience"
        | "careerhistory"
        | "workexperiences"
        | "professionalbackground"
        | "professionalworkexperience"
        | "internships"
        | "karanasan"
        | "karanasansapaggawa"
        | "mgakaranasansatrabaho"
        | "kasaysayanngtrabaho"
        | "workbackground"
        | "on-the-jobtraining"
        | "karanasansatrabaho" => Work,
        "education"
        | "educationandtraining"
        | "educationalbackground"
        | "educationalattainment"
        | "educationalhistory"
        | "academiccredentials"
        | "pag-aaral"
        | "pinag-aralan"
        | "academicbackground"
        | "academicqualifications"
        | "edukasyon"
        | "nataposnapag-aaral"
        | "mgapinag-aralan" => Education,
        "skills" | "technicalskills" | "coreskills" | "skillsandabilities" | "competencies"
        | "areasofexpertise" | "skills&tools" | "skillsandtools" | "tools" | "keyskills"
        | "hardskills" | "softskills" | "corecompetencies" | "expertise" | "kasanayan"
        | "mgakasanayan" => Skills,
        "languages" | "language" | "languagesspoken" | "mgawika" | "wika" => Languages,
        "training"
        | "pagsasanay"
        | "mgapagsasanay"
        | "mgasertipiko"
        | "seminarsandtraining"
        | "seminarsandtrainings"
        | "professionaldevelopment"
        | "certificates"
        | "certifications"
        | "licenses"
        | "trainingandseminars"
        | "trainings"
        | "seminars"
        | "licenses&certifications"
        | "mgalisensyaatsertipikasyon"
        | "mgalisensiyaatsertipikasyon"
        | "licensesandcertifications"
        | "licensure"
        | "civilserviceeligibility"
        | "tesdacertifications"
        | "sertipikasyon"
        | "mgasertipikasyon"
        | "trainingandcertifications" => Training,
        "references"
        | "reference"
        | "characterreferences"
        | "professionalreferences"
        | "mgasanggunian"
        | "sanggunian"
        | "referees" => References,
        "about"
        | "aboutme"
        | "summary"
        | "objective"
        | "careerobjective"
        | "profile"
        | "professionalsummary"
        | "careersummary"
        | "personalprofile"
        | "careerprofile"
        | "qualifications"
        | "awards"
        | "selectedprojects"
        | "projects"
        | "achievements"
        | "interests"
        | "hobbies"
        | "personaldata"
        | "volunteerwork"
        | "organizations"
        | "portfolio"
        | "links"
        | "resume"
        | "résumé"
        | "curriculumvitae" => Stop,
        _ => return None,
    })
}
// Form labels and right-aligned dates do not start independent columns.
pub(super) fn panel_title(s: &str) -> bool {
    matches!(
        heading(s),
        Some(Contacts | Work | Education | Skills | Languages | Training | References)
    )
}

fn skill_label(s: &str) -> &str {
    // Keep graphical ratings on the source line. Never infer proficiency.
    let bar = |c: char| "★☆●○◉◯⬤■□▪▫▰▱█░▓▒▮▯".contains(c);
    let label = s.trim_matches(|c: char| c.is_whitespace() || bar(c));
    if label.is_empty() || s.chars().filter(|&c| bar(c)).count() >= 2 {
        label
    } else {
        s
    }
}

fn split_heading(s: &str) -> Option<(Kind, &str)> {
    if let Some((title, content)) = s.split_once(':') {
        return heading(title).map(|k| (k, content.trim()));
    }
    heading(s).map(|k| (k, ""))
}
fn plausible_name(s: &str) -> bool {
    (2..=7).contains(&s.split_whitespace().count())
        && s.len() <= 80
        && !CITY.is_match(s)
        && !ROLE.is_match(s)
        && s.chars()
            .all(|v| v.is_alphabetic() || " .,‘’'-".contains(v))
        && s.split_whitespace()
            .filter(|s| s.starts_with(char::is_uppercase))
            .count()
            >= 2
}
fn add(fields: &mut [Field], kind: Kind, text: &str, source: (usize, usize)) {
    if text.is_empty() {
        return;
    }
    let Some(index) = FIELDS.iter().position(|v| v.0 == kind) else {
        return;
    };
    let field = &mut fields[index];
    if !field.multiple && !field.value.is_empty() {
        if !field.value.eq_ignore_ascii_case(text) {
            field.ambiguous = true;
            field.sources.push(source);
        }
        return;
    }
    if !field.value.is_empty() {
        field.value.push('\n')
    }
    field.value.push_str(text);
    field.sources.push(source);
}

// Suggestions are always tied to original page and line numbers. Experience
// stays in source order, without guessing which employer owns an ambiguous date.
pub fn suggest(pages: &[PageData]) -> Vec<Field> {
    let mut fields: Vec<_> = FIELDS
        .iter()
        .map(|&(kind, label)| Field {
            label,
            value: String::new(),
            original: String::new(),
            sources: Vec::new(),
            multiple: matches!(kind, Work | Education | Skills | Languages | Training),
            ambiguous: false,
            inferred: false,
        })
        .collect();
    let mut section = None;
    let mut name = None;
    let mut location = None;
    for (p, page) in pages.iter().enumerate() {
        for (i, line) in page.lines.iter().enumerate() {
            let s = line.trim_matches(|c: char| c.is_whitespace() || "•▪●◆".contains(c));
            let source = (p, i);
            let mut value = s;
            if let Some((kind, v)) = split_heading(s) {
                // A referee's own contact labels do not start a new applicant.
                if section == Some(References)
                    && matches!(kind, Name | Email | Phone | Location | Contacts)
                {
                    continue;
                }
                section = Some(kind);
                value = v;
                if value.is_empty() {
                    continue;
                }
            }
            if section == Some(References) {
                continue;
            }
            let mut contact = false;
            for email in EMAIL.find_iter(value) {
                contact = true;
                add(&mut fields, Email, email.as_str(), source);
                let prefix = &value[..email.start()];
                let suffix = &value[email.end()..];
                // Do not silently take a fragment of a malformed address.
                if !valid_email(email.as_str())
                    || prefix.ends_with(['@', '%', '!', '/', '#', '='])
                    || suffix.starts_with(['@', '-', '_'])
                    || (page.ocr
                        && (page.uncertain_email
                            || email.as_str().split_once('@').is_some_and(|(local, _)| {
                                local.len() == 1 && !prefix.trim().is_empty()
                            })))
                {
                    fields[1].ambiguous = true;
                }
            }
            if !contact && value.contains('@') && !value.contains("://") {
                fields[1].ambiguous = true;
                fields[1].sources.push(source);
                contact = true;
            }
            for phone in CONTACT.find_iter(value) {
                let raw = phone.as_str();
                let before = value[..phone.start()].chars().next_back();
                let after = value[phone.end()..].chars().next();
                if before.is_some_and(|c| c.is_alphanumeric() || "+-".contains(c))
                    || after.is_some_and(char::is_alphanumeric)
                {
                    continue;
                }
                if let Some(key) = phone_key(raw) {
                    contact = true;
                    if phone_key(&fields[2].value).as_ref() != Some(&key) {
                        add(&mut fields, Phone, raw, source);
                    }
                } else if raw.starts_with(['0', 'O', 'o', '+', '('])
                    || raw.starts_with("63")
                    || section == Some(Phone)
                {
                    fields[2].ambiguous = true;
                    fields[2].sources.push(source);
                    contact = true;
                }
            }
            if p == 0
                && (i < 16 || section == Some(Contacts))
                && matches!(section, None | Some(Contacts | Email | Phone | Stop))
            {
                for part in value.split(['|', '•', '·', ';']).map(str::trim) {
                    if part.len() < 85
                        && CITY.is_match(part)
                        && !part.contains('@')
                        && !CONTACT.is_match(part)
                        && !is_dates(part)
                        && !ROLE.is_match(part)
                    {
                        location.get_or_insert((part, source));
                    }
                    if (i < 3 || section.is_none() || section == Some(Contacts))
                        && plausible_name(part)
                    {
                        name.get_or_insert((part, source));
                    }
                }
            }
            if contact {
                continue;
            }
            match section {
                Some(kind @ (Name | Location)) => {
                    add(&mut fields, kind, value, source);
                    section = Some(Contacts);
                }
                Some(Skills) => add(&mut fields, Skills, skill_label(value), source),
                Some(kind @ (Training | Education | Languages | Work)) => {
                    add(&mut fields, kind, value, source)
                }
                _ => {}
            }
        }
    }
    for (index, kind, candidate) in [(0, Name, name), (3, Location, location)] {
        if let Some((s, source)) = candidate
            && fields[index].value.is_empty()
        {
            fields[index].inferred = true;
            add(&mut fields, kind, s, source)
        }
    }
    for field in &mut fields[1..=2] {
        if field.ambiguous {
            field.value.clear();
        }
    }
    for f in &mut fields {
        f.original.clone_from(&f.value)
    }
    fields
}
