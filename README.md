<p align="center">
  <img src="docs/design/tugmaph-banner.svg" alt="TugmaPH — Applicant tracking for small Philippine teams" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.2.0-103b34?style=flat-square" alt="Version 0.2.0">
  <img src="https://img.shields.io/badge/desktop-Windows%20x64-2474ab?style=flat-square" alt="Windows x64">
  <img src="https://img.shields.io/badge/status-Preview-08735b?style=flat-square" alt="Preview">
</p>

<p align="center">
  <strong>Your qualifications matter. Your résumé design is yours.</strong><br>
  A desktop applicant tracking system for Philippine startups and small businesses.
</p>

<p align="center">
  <a href="#application-tour">Application tour</a> ·
  <a href="#résumé-review">Résumé review</a> ·
  <a href="#roadmap">Roadmap</a>
</p>

![TugmaPH hiring overview with four open roles, a five-stage pipeline and recent applicants](docs/screenshots/overview.png)

<p align="center"><sub>Hiring overview · Fictional team in Bacolod City · Sample records</sub></p>

## Getting started

Download the Windows x64 ZIP from [Releases](https://github.com/tatselkrik/tugmaph/releases), extract both files to the same folder and open `tugmaph.exe`. The companion reader opens automatically. The executables are unsigned. Compare the ZIP’s SHA-256 checksum with the one on the release page before running it.

**This is a preview.** Try a fictional résumé first. Check every suggestion against the original before making a hiring decision. Keep your own copies of important files.

## Application tour

**TugmaPH reads résumés on your Windows computer.** Compare each suggestion with the source, correct the details and choose which profiles to keep. No cloud connection is required.

The screenshots use fictional applicants. Your directory starts empty. The built-in résumé sample stays separate from saved profiles.

| Screen | What you can do |
| --- | --- |
| **Overview** | Check active applicant totals, open roles and applications by stage |
| **Job openings** | Create and edit jobs, record requirements, close and reopen roles |
| **Applicants** | Search saved profiles, open their résumés, archive records and restore them |
| **Pipeline** | Assign applicants to openings, update stages and review movement history |
| **Interviews** | Schedule interviews in Philippine time, enter evaluations and track offers |
| **Résumé parser** | Your file or a fictional two-column résumé beside editable profile suggestions |
| **Reports** | Compare current stages, interviews and offers across jobs and application periods |
| **Settings** | Check local profile storage, Philippine time and the disabled cloud assistance switch |

## Résumé review

1. Open **Résumé parser** and choose **Try a sample** or **Choose a file**. You can also use **Import résumé** on the overview.
2. Select **Source** beside a suggestion to highlight the text behind it. Use **Original** to return to the page image for PDFs and pictures. Word and text documents show extracted text.
3. Check names, contact numbers, dates and employer details. If a phone number is uncertain, leave it blank or correct it from the original. Scans require confirmation before saving.
4. Select **Save applicant** to keep the reviewed details and a résumé copy. A matching email or phone prompts a duplicate warning. **Clear** closes the review without removing saved records.

![Source text for the sample work history highlighted beside editable suggestions](docs/screenshots/resume.png)

<p align="center"><sub>Work experience in the fictional sample · Highlighted lines show the source of the suggestion</sub></p>

**Supported files** include PDF, DOCX, UTF-8 TXT, PNG and JPEG. Choose a file up to 16 MB. PDFs can have up to eight pages and must be unlocked.

Scans and pictures use Windows optical character recognition (OCR) with an installed recognition language. For PDFs with missing or scrambled text, try **Retry with OCR**. Photos, unusual layouts and unrecognized headings can cause errors or omissions. A blank field means the information needs checking. TugmaPH does not score applicants or reject them based on their résumé.

## Applicant directory

![Saved fictional applicants with search, active and archived profiles, and résumé formats](docs/screenshots/applicants.png)

Search by name, contact detail, location or skill. Choose **Open** to compare the saved profile with the résumé, then **Save changes** to update it. **Archive** hides a profile from the active list. From **Archived**, restore a record or permanently delete its local copy. The original file stays unchanged.

Profiles and résumé copies are protected under your Windows account. Anyone using that account can open them. Record links, dates and stage history remain visible in the local database. Keep access to the account and protect your backups. There is no cloud recovery.

## Hiring pipeline

Create an opening in **Job openings** and enter one job requirement per line. Choose **Pipeline** on the job card, then **Add applicant** to link a saved profile. A person can apply to several roles, once per role.

![Applications grouped by stage with a job filter and separate outcomes](docs/screenshots/pipeline.png)

Select a card to open the résumé or update its stage. **Other outcomes** shows declined and withdrawn applications. Closing a job pauses new applications and stage changes. Archiving a person hides their applications until you restore the profile. Permanent deletion removes the profile, résumé copy and linked hiring history.

### Qualification review

![Qualification review with matching skill evidence and a requirement to check manually](docs/screenshots/screening.png)

Choose **Review qualifications** inside an application. Each requirement shows up to three matching lines from work experience, education, skills, languages or training. Compare them with the résumé, mark **Evidence verified** or **Follow up**, then save the review.

Exact phrases can miss equivalent experience or appear in a different context. Names, contact fields, location and file format are excluded from the search. TugmaPH leaves the stage unchanged and never ranks applicants.

## Interviews and offers

![Interview schedule with fictional appointments in Philippine time](docs/screenshots/interviews.png)

Use **Schedule interview** to select an application and set a date, Philippine time and meeting details. Open the appointment to reschedule, cancel or record an evaluation. A completed interview needs an evaluation.

Under **Offers**, record the terms for an application and update the decision as it changes. These are private records on your computer. TugmaPH sends no invitations, offers or other messages. Update the hiring stage separately.

## Hiring reports

![Hiring reports with current stages and totals by opening](docs/screenshots/reports.png)

View applications from the last 30 or 90 days or choose **All time**. The period uses the application date in Philippine time. Reports show current outcomes for those applications and exclude archived profiles. **Export CSV** saves counts by job ID without names, contact details or notes.

## Working with WorkforcePH and ComplyPH

- From a **Hired** card in Pipeline, choose **WorkforcePH HR**. Review the name and role, enter an employee code and department, then save a CSV. Preview the row in WorkforcePH HR before creating an employee.
- In **Interviews → Offers**, choose **Save DOCX for ComplyPH**. Open the Word file in ComplyPH to review the offer wording. Private decision notes stay out of the file.

These exports are **unencrypted**. Choose a private folder and a new filename. Each application opens its own copy. Changes do not sync.

## Roadmap

- **Broader layout support** for complex documents and lower-quality scans.
- **Optional cloud assistance** for difficult documents, with offline reading available independently.
- **Direct connections to WorkforcePH HR and ComplyPH** alongside local file exchange.

## Windows build

With the Rust MSVC toolchain and Windows C++ Build Tools installed, run `cargo build --release --locked`. Keep `tugmaph.exe` and `tugmaph-reader.exe` together in the same folder. See [Windows build instructions](docs/BUILD.md).
