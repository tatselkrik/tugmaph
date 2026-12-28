<p align="center">
  <img src="docs/design/tugmaph-banner.svg" alt="TugmaPH — Applicant tracking for small Philippine teams" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.4.0-103b34?style=flat-square" alt="Version 0.4.0">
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

Choose a Windows x64 download from [Releases](https://github.com/tatselkrik/tugmaph/releases). The Windows executables are unsigned. Compare your download’s SHA-256 checksum with the release checksum before opening it.

- **Setup** installs TugmaPH and its reader in a versioned folder under your Windows account. Open the folder when prompted and run `tugmaph.exe`.
- **Portable ZIP** lets you choose the folder. Extract both files together and run `tugmaph.exe`.

For updates, choose **Settings → Check now** or **View on GitHub**. Back up your records and close the previous version before opening the new one. Both versions use the same local records. Downloads and installation are manual.

**This is a preview.** Try a fictional résumé first. Check every suggestion against the original before making a hiring decision. Keep your own copies of important files.

## Application tour

**TugmaPH reads résumés on your Windows computer.** Compare each suggestion with the source, correct the details and choose which profiles to keep. No cloud connection is required.

Your saved directory starts empty. The screenshots use fictional applicants.

### Explore without changing your records

Choose **Settings → Practice workspace → Start practice** to try four job openings and ten fictional applicants. Open an applicant, review a qualification in Pipeline, then compare the job totals in Reports.

![Temporary practice overview with ten fictional applicants, four openings and an End practice button](docs/screenshots/practice.png)

Use fictional files only. Practice disables exports, backups and update checks. **End practice** discards the session and returns to your saved workspace. Closing TugmaPH also clears practice records.

| Screen | What you can do |
| --- | --- |
| **Overview** | Check active applicant totals, open roles and applications by stage |
| **Job openings** | Create and edit jobs, record requirements, close and reopen roles |
| **Applicants** | Search saved profiles, open their résumés, archive records and restore them |
| **Pipeline** | Assign applicants to openings, update stages and review movement history |
| **Interviews** | Schedule interviews in Philippine time, enter evaluations and track offers |
| **Résumé parser** | Your file or a fictional two-column résumé beside editable profile suggestions |
| **Reports** | Compare current stages, interviews and offers across jobs and application periods |
| **Settings** | Start practice, verify protected backups and choose when to check for updates |

## Résumé review

1. Open **Résumé parser** and choose **Try a sample** or **Choose a file**. You can also use **Import résumé** on the overview.
2. Select **Source** beside a suggestion to highlight the text behind it. Use **Original** to return to the page image for PDFs and pictures. Word and text documents show extracted text.
3. Check names, contact numbers, dates and employer details. If a phone number is uncertain, leave it blank or correct it from the original. Scans require confirmation before saving.
4. Select **Save applicant** to keep the reviewed details and a résumé copy. A matching email or phone prompts a duplicate warning. **Clear** closes the review without removing saved records.

![Source text for the sample work history highlighted beside editable suggestions](docs/screenshots/resume.png)

<p align="center"><sub>Work experience in the fictional sample · Highlighted lines show the source of the suggestion</sub></p>

**Review several résumés** with **Choose files** or **Choose folder**. Add up to 200 local files, then review, save or skip each applicant. The queue skips subfolders and clears when you close TugmaPH. Saved profiles remain available.

**History** groups work and education details for review. Check the dates and the source lines before relying on a suggested grouping. TugmaPH recognizes common English and Filipino section headings. When two readings of a scanned email disagree, check the address on the original.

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

Add one requirement per line. Use `Any: Bookkeeping | Accounting` to group two to eight alternatives under one decision. Choose a page or line link to inspect the source. **Profile only** means the section could not be linked reliably. If a profile or job changes, review the evidence again.

Exact phrases can miss equivalent experience or appear in a different context. Names, contact fields, location and file format are excluded from the search. TugmaPH leaves the stage unchanged and never ranks applicants.

## Interviews and offers

![Interview schedule with fictional appointments in Philippine time](docs/screenshots/interviews.png)

Use **Schedule interview** to select an application and set a date, Philippine time and meeting details. Open the appointment to reschedule, cancel or record an evaluation. A completed interview needs an evaluation.

Under **Offers**, record the terms for an application and update the decision as it changes. These are private records on your computer. TugmaPH sends no invitations, offers or other messages. Update the hiring stage separately.

## Hiring reports

![Hiring reports with current stages and totals by opening](docs/screenshots/reports.png)

View applications from the last 30 or 90 days or choose **All time**. The period uses the application date in Philippine time. Reports show current outcomes for those applications and exclude archived profiles. **Export CSV** saves counts by job ID without names, contact details or notes.

## Working with WorkforcePH and ComplyPH

- From a **Hired** card in Pipeline, choose **WorkforcePH HR**. Review the name and role, enter an employee code and department, choose **Review CSV** to check the uppercase code, then select **Save HR CSV**. In WorkforcePH HR, open **Employee import** and preview the row before creating an employee.
- In **Interviews → Offers**, choose **Save DOCX for ComplyPH**. Then choose **Open in ComplyPH** and select a trusted, compatible ComplyPH installation for a one-time review. You can also open the document manually. Private decision notes stay out of the file.

These exports are **unencrypted**. Choose a private folder and a new filename. Each application opens its own copy. Changes do not sync.

## Backup and recovery

![Settings with offline processing, protected backups and optional release checks](docs/screenshots/settings.png)

Choose **Save backup** to keep a protected copy of saved résumés, archived profiles, jobs and hiring history in a private folder on this PC. The file limit is 128 MiB. **Check backup** verifies a copy and shows its record counts without changing your workspace.

Restoring requires the original Windows account and computer, plus a new, unused workspace. TugmaPH never merges a backup into existing records. Deleting an applicant leaves previously saved backups and exports intact. Manage those copies separately.

### Update notifications

**Check on startup** is off by default. When enabled, TugmaPH contacts GitHub for public version information, including previews. A newer version appears in the top bar. No résumés or workspace records go into the request. You choose when to download and install. Résumé reading works offline even when GitHub is unavailable.

## Roadmap
- Broader support for complex layouts and low-quality scans.
- Optional cloud assistance for difficult documents while keeping offline reading available.
- A direct connection to WorkforcePH HR alongside local file exchange.

## Windows build

With the Rust MSVC toolchain and Windows C++ Build Tools installed, run `cargo build --release --locked`. Keep `tugmaph.exe` and `tugmaph-reader.exe` together in the same folder. See [Windows build instructions](docs/BUILD.md).
