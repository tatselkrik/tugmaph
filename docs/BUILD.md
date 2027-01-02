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

## Directory performance and recovery checks

Run the synthetic load test with `cargo test --release --locked --bin tugmaph large_directory_cache -- --ignored --nocapture`. It creates 10,000 distinct protected profiles in memory with a shared fictional document and evidence. It times the initial load, 20 unchanged refreshes, a filtered search and 1,000 cached queries. These measurements exclude real résumé sizes, live drawing and save-time duplicate detection. A directory refresh checks SQLite data_version for external commits, total_changes for local writes and the Philippine date for archive age. The results cache holds the latest filters and row indices and is invalidated when the directory reloads.

The normal tests include queue capacity, a process exiting inside an uncommitted archive transaction, external updates and simulated failed or competing backup writes. The restart exercise uses an isolated Windows test process and a new fictional SQLite file. It checks rollback, integrity and retained profile values after reopening. It does not simulate a physical power loss.

## Local storage

The regular build opens `%LOCALAPPDATA%\TugmaPH\applicants.sqlite3`. The preview feature and UI tests use a separate in-memory database. Never distribute a preview build as the normal application. Rebuild with the regular command after capturing screenshots.

Version 0.8.0 migrates schema 4 to 5 by adding a constrained pool flag to applicants. Existing profiles start outside the pool. An archive clears membership. Toggling membership checks the current revision and previous state without changing the profile revision, sort date, application stage or qualification checks. Search filters and comparison selections are session-only. The protected snapshot format now writes version 2. Version 1 snapshots are still accepted with an empty pool. Close older copies before upgrading. Keep a verified pre-upgrade backup for use with older versions in a fresh workspace.

SQLite initializes its versioned schema in a transaction. Windows DPAPI protects the reviewed profile, original document and extracted page text separately for the current user. Job descriptions, qualification reviews, interview details and offer terms use the same protection. Record IDs, relationships, revisions, timestamps, pool membership, archive and job status, stage history and the type of appointment or offer record remain visible. Search runs in memory. Other processes acting as the same Windows user can access this data. Use a dedicated Windows account. Do not commit databases or use real records for tests.

Settings can save a .tugmabak copy of all committed records, including archives. A single read transaction snapshots the five tables. The versioned envelope uses Windows user protection over fixed-order values. Verification applies the data to a fresh in-memory schema and checks protected payloads and relationships. The app never executes SQL from a backup. The writer creates an exclusive encrypted staging file beside the destination, syncs it, checks every byte and renames it without replacement. A terminated process may leave an encrypted .partial file. Only a checked .tugmabak file should be used for recovery. Restore checks for an unused database again under an immediate transaction and rolls back on failure. It restores the verified snapshot even if the file changes later. Store backups in a private local folder and manage their retention separately. The limit is 128 MiB, including protection overhead.

For larger databases or manual recovery, close every copy of TugmaPH before copying the database. Keep the Windows account and its keys available. Copying the database alone to another account or computer may leave profiles unreadable. Before replacing a database, preserve the current copy separately. Test restoration under the original account. An older build rejects a newer schema. Archiving is reversible. Permanent removal is restricted to archived records and does not remove the source file or external backups.

## Offline operation

The desktop app makes no update requests and does not read earlier update preferences. It has no service account, upload queue or launcher for external HR software. The bundled reader processes bytes over local pipes. Offers and hiring decisions stay in the workspace. The only output files users can save are protected workspace backups and reports containing job IDs, reporting periods and counts.

Use a fixed local drive for the installation, workspace and selected files. The app checks the drive and rejects reparse points and files marked for recall before opening them. Windows file pickers and third-party sync services operate independently. Keep files in a private, unsynced directory.

## Headless batch checks

The queue runs in memory and opens only the selected item. Folder selection examines the first level only and rejects more than 5,000 entries or 200 eligible files. It excludes temporary Word files, reparse points, cloud placeholders and unsupported types. File size and modification time are checked again at review. Every profile save compares the draft with other active and archived records inside the write transaction. Email comparisons ignore ASCII case and Philippine phone numbers use the local dialing key. A full name with at least two tokens can also match when the complete work or education section agrees after lowercasing and splitting on punctuation and whitespace (at least four tokens and 18 letters or digits). An explicit family-name comma allows reordering. Accents and suffixes remain significant. Identical fields with nonempty background information also prompt review across file formats. Confirming a match only covers the displayed records and revisions for that draft and target. The review is transient. No records merge automatically.

The résumé filter is a snapshot of fields with inferred values, OCR, ambiguous readings, invalid contacts or a missing required name. Edits stay visible until the reviewer returns to all fields. The labels describe extraction evidence, without estimating probabilities or changing qualification checks.

The normal `headless_batch_review_duplicate_and_skip` test uses simulated egui inputs and fictional text. For a real worker roundtrip, build both executables, run `cargo test --release --locked --bin tugmaph --no-run --message-format=json`, and copy the reported test executable beside the freshly built reader in a separate test directory. Run the copied test executable with the filter `headless_batch` and the process environment variable `TUGMAPH_BATCH_INTEGRATION=1`. This exercises the actual companion reader without any desktop windows.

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

## Practice isolation

A separate in-memory database holds practice records. The normal session is parked intact and restored on exit. Practice refuses to start while a draft or résumé task is open. It disables export and recovery actions. Run `cargo test --release --locked --bin tugmaph practice::` for isolated transition, reset and draft checks. See [pilot checklist](PILOT.md) for additional exercises.
