# Building TugmaPH on Windows

Install Rust 1.95 or later with the x64 MSVC toolchain, Visual Studio C++ Build Tools and a Windows SDK. The desktop interface uses eframe and egui with the Glow renderer.

Build both Windows executables from the repository root and launch the desktop app.

```powershell
cargo build --release --locked
.\target\release\tugmaph.exe
```

Cargo downloads dependencies on the first build. Once cached, build and test offline with

```powershell
cargo build --release --locked --offline
cargo test --release --locked --offline
```

Keep `tugmaph.exe` and `tugmaph-reader.exe` together. Rebuild both after changing the reader protocol. The reader runs as a child process. Windows provides PDF rendering and OCR. Install a compatible OCR language before testing offline with scans or photos.

See [Parser feasibility](PARSER.md) for the documented test set and additional checks.

## Local storage

The regular build opens `%LOCALAPPDATA%\TugmaPH\applicants.sqlite3`. The preview feature and UI tests use a separate in-memory database. Never distribute a preview build as the normal application. Rebuild with the regular command after capturing screenshots.

SQLite initializes its versioned schema in a transaction. Windows DPAPI protects the reviewed profile, original document and extracted page text separately for the current user. Job descriptions, qualification reviews, interview details and offer terms use the same protection. Record IDs, relationships, revisions, timestamps, archive and job status, stage history and the type of appointment or offer record remain visible. Search runs in memory. Other processes acting as the same Windows user can access this data. Use a dedicated Windows account. Do not commit databases or use real records for tests.

Settings can save a .tugmabak copy of all committed records, including archives. A single read transaction snapshots the five tables. The versioned envelope uses Windows user protection over fixed-order values. Verification applies the data to a fresh in-memory schema and checks protected payloads and relationships. The app never executes SQL from a backup. Restore checks for an unused database again under an immediate transaction and rolls back on failure. It restores the verified snapshot even if the file changes later. Store backups in a private local folder and manage their retention separately. The limit is 128 MiB, including protection overhead.

For larger databases or manual recovery, close every copy of TugmaPH before copying the database. Keep the Windows account and its keys available. Copying the database alone to another account or computer may leave profiles unreadable. Before replacing a database, preserve the current copy separately. Test restoration under the original account. An older build rejects a newer schema. Archiving is reversible. Permanent removal is restricted to archived records and does not remove the source file or external backups.

## File exchange checks

Run `cargo test --release --locked --bin tugmaph fictional_exchange -- --ignored` to generate two synthetic files under `work/compat`. The employee CSV was checked against the WorkforcePH HR 1.0.0-beta.33 import preview using a demo store. One row validated with all four fields intact, including punctuation and accented text. ComplyPH 0.19.0 read the four lines of the example DOCX in order, including escaped characters. Neither test applied an import or evaluated legal compliance. The files are unencrypted. Use only fictional data for compatibility checks.

### Optional ComplyPH shortcut after 0.2.0

The user chooses the installed executable for each request. The file picker and local path checks do not authenticate a publisher. Select only a trusted ComplyPH installation. TugmaPH compares the saved DOCX with the exported bytes, probes the selected executable with `--supports-offer-review` and requires exit code 0 within five seconds. It then passes `--review-offer` and the absolute DOCX path as separate arguments. A process launch confirms neither a completed review nor compliance. Use a neutral filename because local process arguments can reveal the path. Manual opening remains available.

Run `cargo test --release --locked --bin tugmaph one_time_review_uses_only_the_confirmed_document -- --ignored` for a fictional Windows receiver test. It verifies the capability probe, unsupported exit code 2, changed file refusal and a single absolute path containing spaces, Unicode and an ampersand.

For a headless receiver check, run the installed ComplyPH executable with `--supports-offer-review`. On a compatible build, run `--desktop-quality-check --output NEW-JSON --data-dir UNUSED-FIXTURE-DIRECTORY`. Use only a new, isolated directory. Check `tugmaph_offer_passed` and `one_time_review_passed` in the JSON. Compare the receiver fixture with the synthetic TugmaPH export. These checks exercise document handling separately from native file selection.

## Headless batch checks

The queue runs in memory and opens only the selected item. Folder selection examines the first level only and rejects more than 5,000 entries or 200 eligible files. It excludes temporary Word files, reparse points, cloud placeholders and unsupported types. File size and modification time are checked again at review. The existing saved-profile duplicate check applies to every save.

The normal `headless_batch_review_duplicate_and_skip` test uses simulated egui inputs and fictional text. For a real worker roundtrip, build both executables, run `cargo test --release --locked --bin tugmaph --no-run --message-format=json`, and copy the reported test executable beside the freshly built reader in a separate test directory. Run the copied test executable with the filter `headless_batch` and the process environment variable `TUGMAPH_BATCH_INTEGRATION=1`. This exercises the actual companion reader without any desktop windows.

The employee export previews the normalized code before saving. WorkforcePH HR uppercases codes, validates four field lengths (30, 120, 80 and 100 characters) and checks for duplicates in the chosen company. Only its own Employee import screen creates employees. TugmaPH has no access to its directory or sign-in details.

## Offscreen interface captures

Build the regular reader, then compile the test executable with `cargo test --release --locked --features preview --bin tugmaph --no-run --message-format=json`. Copy the reported test executable into a separate directory beside a copy of the regular reader. Run the copied test binary from the project root with `release_frames --ignored`. The renderer uses the application’s egui drawing code and fictional records in memory. Review the PNGs under `work/frames` at desktop and compact widths. Only the desktop frames belong in the product tour.

## Windows setup

Build the standard release pair first. In PowerShell run

```powershell
$env:TUGMAPH_BIN = (Resolve-Path target/release).Path
$env:TUGMAPH_VERSION = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).packages[0].version
rustc --edition 2024 -D warnings -C opt-level=s -C strip=symbols src/setup.rs -o target/setup.exe
```

Setup creates a new per-version folder under the current user’s local Programs directory. The optional `--extract-to` argument accepts an absolute parent directory and extracts the same two files without interaction. Compare them with the original executables. A second extraction to the same location must fail. Setup does not change the database or register an automatic updater. To remove an installed version, close it and remove just its program folder.

## Optional release notifications

TugmaPH uses a local preference to enable a single public GitHub release check on startup. It defaults to off. The check sends no workspace content or local version number. As with any Internet connection, the service sees network metadata. Redirects, cookies and authentication prompts are disabled. Checks have a shared 12-second timeout and a 1,000,000-byte response limit. Only numeric version labels are displayed. Downloads open through a fixed link to the repository’s release page and installation remains manual.

The test suite uses fictional version feeds offline. To test only the public metadata request, set `TUGMAPH_TEST_RELEASE_CHECK=1` for the process running `cargo test --release --locked --bin tugmaph public_release_endpoint_when_requested`. This optional check uses the public endpoint without credentials.

## Practice isolation

A separate in-memory database holds practice records. The normal session is parked intact and restored on exit. Practice refuses to start during unsaved tasks or an active release check. It disables export and recovery actions. Run `cargo test --release --locked --bin tugmaph practice::` for isolated transition, reset and draft checks. See [pilot checklist](PILOT.md) for additional exercises.
