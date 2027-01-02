<p align="center">
  <img src="docs/design/tugmaph-banner.svg" alt="TugmaPH — Applicant tracking for small Philippine teams" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.9.0-103b34?style=flat-square" alt="Version 0.9.0">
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

TugmaPH works entirely offline. It does not check for updates or send records to other apps.

**Before upgrading to 0.9.0**, save and check a protected backup and close all copies of TugmaPH. The workspace format is unchanged from 0.8.0. If you are upgrading from 0.7.0 or earlier, keep your pre-upgrade backup. Those older versions cannot open the upgraded workspace.

**This is a preview.** Try a fictional résumé first. Check every suggestion against the original before making a hiring decision. Keep your own copies of important files.

## Application tour

**TugmaPH reads résumés on your Windows computer.** Compare each suggestion with the source, correct the details and choose which profiles to keep. You decide when an applicant moves to the next stage.

Your saved directory starts empty. The screenshots use fictional applicants.

### Privacy and keyboard controls

Press **F9** or select **Hide** to cover the workspace without closing a draft. Choose **Show workspace** to return. Anyone at the computer can reveal it. Press **Win + L** to lock Windows when you step away.

![The hidden workspace with a Show workspace button and a reminder to lock Windows](docs/screenshots/hidden.png)

- Select **Zoom** to cycle through 110%, 125% and 100%. Use **Ctrl + Plus** or **Ctrl + Minus** for smaller adjustments and **Ctrl + 0** to reset. On small windows, scroll to reach more of the page.
- In the applicant list, press **Ctrl + F** to focus search. Use **Tab** and **Shift + Tab** to move between controls.

### Explore without changing your records

Choose **Settings → Practice workspace → Start practice** to try four job openings and ten fictional applicants. Open an applicant, review a qualification in Pipeline, then compare the job totals in Reports.

![Temporary practice overview with ten fictional applicants, four openings and an End practice button](docs/screenshots/practice.png)

Use fictional files only. Practice disables report exports and backups. **End practice** discards the session and returns to your saved workspace. Closing TugmaPH also clears practice records.

| Screen | What you can do |
| --- | --- |
| **Overview** | Check active applicant totals, open roles and applications by stage |
| **Job openings** | Create and edit jobs, record requirements, close and reopen roles |
| **Applicants** | Filter and compare saved profiles, manage your talent pool and reopen résumés |
| **Pipeline** | Assign applicants to openings, update stages and review movement history |
| **Interviews** | Schedule interviews in Philippine time, enter evaluations and track offers |
| **Résumé parser** | Your file or a fictional two-column résumé beside editable profile suggestions |
| **Reports** | Compare current stages, interviews and offers across jobs and application periods |
| **Settings** | Start practice, check the installed version and manage protected backups |

## Résumé review

1. Open **Résumé parser** and choose **Try a sample** or **Choose a file**. You can also use **Import résumé** on the overview.
2. Select **Source** beside a suggestion to highlight the text behind it. Use **Original** to return to the page image for PDFs and pictures. Word and text documents show extracted text.
3. Select **Check** and the number beside it to focus on fields that need attention. **All fields** returns to the full profile. Compare names, contact details, dates and employers with the résumé. Scans require confirmation before saving.
4. Select **Save applicant** to keep the reviewed details and a résumé copy. **Clear** closes the review without removing saved records.

![Source text for the sample work history highlighted beside editable suggestions](docs/screenshots/resume.png)

<p align="center"><sub>Work experience in the fictional sample · Highlighted lines show the source of the suggestion</sub></p>

**Reading the labels** · **Inferred** marks a name or location suggested from an unlabeled line. **Check scan** means the text came from an image. **Unclear** flags a questionable reading or conflicting values. Correct uncertain contacts from the original or leave them blank. **Text** can still contain errors. These labels describe the reading of the résumé and have no effect on hiring decisions.

### Possible duplicates

Before saving, TugmaPH compares the profile with active and archived applicants. A shared email or Philippine phone number can trigger a warning, even for different people. A matching name with the same detailed work or education section can also flag a repeat applicant whose contact details changed. A name alone is insufficient.

![A possible duplicate showing which details match a saved fictional applicant](docs/screenshots/duplicate.png)

Choose **Keep reviewing** to return without saving. Use **Save separately** to create a new applicant or **Save changes** to update only the profile you opened. TugmaPH never merges records automatically. Check **Applicants** when in doubt. A changed spelling or work history can hide a match.

### File and review options

**Review several résumés** with **Choose files** or **Choose folder**. Add up to 200 local files, then review, save or skip each applicant. The queue skips subfolders and clears when you close TugmaPH. Saved profiles remain available.

**History** groups work and education details for review. Check the dates and the source lines before relying on a suggested grouping. TugmaPH recognizes common English and Filipino section headings. When two readings of a scanned email disagree, check the address on the original.

**Choose local files** on a fixed drive. Network shares, linked folders and online-only files are unsupported. Keep résumés, backups and reports outside folders that other software syncs.

**Supported files** include PDF, DOCX, UTF-8 TXT, PNG and JPEG. Choose a file up to 16 MB. PDFs can have up to eight pages and must be unlocked.

**Colorful and multi-column résumés** can have separate sections for contact details, skills and work history. TugmaPH looks for two or three columns with clear headings in PDFs and Word tables. It recognizes additional Filipino labels such as *Buong Pangalan* and *Mga Lisensya at Sertipikasyon*. It keeps the skill name without assigning a score from stars or bars.

**Scans and photos** use Windows optical character recognition (OCR) with an installed recognition language. TugmaPH can straighten slight tilts and improve faint text on a temporary copy. The original stays unchanged. For PDFs with missing or scrambled text, try **Retry with OCR**.

Always check the reading order and contact details. Overlapping text, merged cells, heavy shadows and unfamiliar headings can cause errors or omissions. TugmaPH does not rank applicants or reject them based on their résumé.

## Applicant directory

![Saved fictional applicants with search, active and archived profiles, and résumé formats](docs/screenshots/applicants.png)

Search by name, contact detail or profile text. Choose **Open** to check the saved profile against the résumé, then **Save changes** to update it.

### Advanced search and talent pool

Select **Filters** to narrow results by skills, work experience, location, education, languages or training. For example, type *Scheduling* under skills and *Bacolod* under location. Each word must appear in its chosen field, in any order. Hiding the filters keeps them active. **Reset** clears both search and filters.

![Talent pool filtered by scheduling skills and a Bacolod location](docs/screenshots/filters.png)

Choose **+ Pool** to keep an active applicant in mind for future openings. **Talent pool** shows just those profiles. Choose **In pool** to remove someone from the pool while keeping their profile active. Neither action creates an application or changes a hiring stage.

### Compare applicants

Tick two or three active applicants and choose **Compare**. Selections stay in place as you change filters. Read the columns in the order you selected them. **Open résumé** lets you check a profile against the source. Use **Back to list** to return and **Clear** to start a new comparison.

![Three fictional applicants with skills, experience, education and training aligned side by side](docs/screenshots/compare.png)

**Not recorded** means the saved field is blank. Ask the applicant if a detail matters. TugmaPH does not score or rank applicants. Long sections are shortened in the comparison. Open the résumé for full details.

### Archive and restore

**Archive** removes a profile from the active list and talent pool. Open **Archived** and choose **90+ days**, **180+ days** or **365+ days** to review records by time in the archive. The count uses Philippine calendar dates. Select **Refresh** to check for changes.

![Archived fictional applicants with date filters and separate Restore and Delete controls](docs/screenshots/archive.png)

Time filters never delete records. **Restore** returns the applicant to **Active**. You can add them to the talent pool again. **Delete** asks for confirmation before permanently removing the local profile, résumé copy and hiring history. The original file and previous backups remain unchanged.

Profiles and résumé copies are protected under your Windows account. Anyone using that account can open them. Record links, dates, pool membership and stage history remain visible in the local database. Keep access to the account and protect your backups. There is no cloud recovery.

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

## Backup and recovery

![Settings with offline résumé processing, Windows OCR and protected backups](docs/screenshots/settings.png)

Choose **Save backup** to keep a protected copy of saved résumés, talent pool membership, archived profiles, jobs and hiring history in a private folder on this PC. TugmaPH checks the written copy before giving it the chosen filename. Existing backups stay untouched. The file limit is 128 MiB. **Check backup** verifies a copy and shows its record counts without changing your workspace.

Backups from earlier versions restore with an empty talent pool. Restoring requires the original Windows account and computer, plus a new, unused workspace. TugmaPH never merges a backup into existing records. Deleting an applicant leaves previously saved backups and reports intact. Manage those copies separately.

## Roadmap

- Improve reading order for overlapping sections and recognition of difficult scans.

## Windows build

With the Rust MSVC toolchain and Windows C++ Build Tools installed, run `cargo build --release --locked`. Keep `tugmaph.exe` and `tugmaph-reader.exe` together in the same folder. See [Windows build instructions](docs/BUILD.md).
