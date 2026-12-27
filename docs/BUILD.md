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

Close TugmaPH before backing up the database. Keep the Windows account and its keys available. Copying the database alone to another account or computer may leave profiles unreadable. Before replacing a database, preserve the current copy separately. Test restoration under the original account. An older build rejects a newer schema. Archiving is reversible. Permanent removal is restricted to archived records and does not remove the source file or external backups.

## File exchange checks

Run `cargo test --release --locked --bin tugmaph fictional_exchange -- --ignored` to generate two synthetic files under `work/compat`. The employee CSV was checked against the WorkforcePH HR 1.0.0-beta.33 import preview using a demo store. One row validated with all four fields intact, including punctuation and accented text. ComplyPH 0.19.0 read the four lines of the example DOCX in order, including escaped characters. Neither test applied an import or evaluated legal compliance. The files are unencrypted. Use only fictional data for compatibility checks.
