# ArchiveIntake

**Did every expected supplier deliver today's report, exactly once?** An offline Windows receiving desk and Rust CLI: check incoming ZIP packages against a saved delivery profile, resolve missing or duplicate reports, and explicitly receive only selected files into a new folder with verifiable local receipts.

**v1.0.0 Stable (ordinary ZIP receiving scope)** · [繁體中文（香港）](README.zh-HK.md) · [Profile guide](docs/PROFILES.md) · [Safety and boundaries](docs/SAFETY.md) · [Validation](docs/VALIDATION.md) · [Research](docs/RESEARCH.md)

![Actual offscreen Windows form showing a complete example batch in zh-HK](docs/windows-profile.zh-HK.png)

[30-second synthetic workflow demo (repository)](https://github.com/adrianckc/ArchiveIntake/blob/main/docs/demo.mp4) · [Small window](docs/windows-preview.png) · [Missing supplier](docs/windows-blocked.png) · [Received and verified](docs/windows-received.png)

The Windows portable ZIP deliberately excludes the video to remain lightweight.

## Start in two minutes

1. Extract the Windows x64 portable ZIP into a trusted local folder. Keep `ArchiveIntake-Desktop.exe` and `archive-intake.exe` together. This release is unsigned; don't bypass device policy.
2. Open the desktop app. Select **Open profile** and choose `examples/delivery-profile.json`. Choose report date **2026-12-31**.
3. Add both bundled ZIPs from `examples/profile-fixtures`. Preview: each expected branch is ready; an optional notes file is absent. Try clearing the list and adding only north: the missing south role blocks the batch, even though north is valid.
4. Preview both again, choose **Receive into new folder**, and confirm a new local destination. Inspect the result with **Verify receipt**. **Private summary** displays a count-only summary after verification, without filenames, paths or hashes.
5. Choose **New/edit profile** to save a reusable JSON profile to a *new* file. Use **Simple checklist** for the original supplied-ZIP-only workflow. Press Ctrl+O to add files, F5 to preview, Esc to stop an active process; use the language and Dark mode buttons for EN/zh-HK and light/dark. The receiving confirmation explicitly requires a trusted private local parent.

The tool does not replace 7-Zip or PeaZip: it's a receiving/checklist workflow for **ordinary ZIP32**, not a general archive manager, virus scanner, content sanitiser or sender identity validator.

## CLI examples

```powershell
.\archive-intake.exe preview --profile examples/delivery-profile.json --date 2026-12-31 --json -- examples/profile-fixtures/north-2026-12-31.zip examples/profile-fixtures/south-2026-12-31.zip
# Copy preview_token after reviewing; repeat exactly with receive and a NEW folder
.\archive-intake.exe receive --profile examples/delivery-profile.json --date 2026-12-31 --out Received --confirm TOKEN --trusted-private-parent -- examples/profile-fixtures/north-2026-12-31.zip examples/profile-fixtures/south-2026-12-31.zip
.\archive-intake.exe verify --receipt Received/receipt.json
.\archive-intake.exe summary --receipt Received/receipt.json
```

Replace TOKEN with the actual preview token. For v1.0, the additional required flag confirms that the destination parent is a trusted private local folder (not writable by untrusted processes/accounts); the tool cannot certify the parent's ACL. Older preview tokens must be regenerated. Existing `--require report.csv -- a.zip b.zip` works in simple mode. Use `--map ROLE PATH` for manually assigned roles, `--previous receipt.json` for comparison against a caller-selected prior record (same bytes vs changed, new or absent; not proof of freshness). A date can be checked in filename templates and explicitly configured CSV/TSV columns, never inferred from ZIP timestamps.

**Exit status:** 0 ready/complete; 2 invalid options, verification failure, IO or changed preview; 3 refused batch. No destination is published on normal refusal. Receipt interruption may leave a **.archive-intake-stage-…** sibling folder: this is not a final batch, even if a receipt exists inside. If stopped after final commit, verify the new destination before retrying. Use **Interrupted batches** or `archive-intake stages --parent PRIVATE_FOLDER` to list known reserved staging folders and their diagnostic transaction records without modifying anything. Verify the intended destination if it exists, then re-preview original inputs and retry into a new unused private folder. The tool never auto-promotes, resumes or deletes a stage.

## Build and validation

```
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --release --locked
cargo build --release --locked
python tests/acceptance.py target/release/archive-intake.exe
python tests/profiles.py target/release/archive-intake.exe
python tests/transactions.py target/release/archive-intake.exe
```

On Linux omit `.exe`; on Windows use `./scripts/build-gui.ps1`, `python tests/ui_smoke.py target/release/ArchiveIntake-Desktop.exe`, `python tests/ui_profiles.py target/release/ArchiveIntake-Desktop.exe`, and `python tests/windows_origin.py target/release/archive-intake.exe`. Windows GUI needs .NET Framework 4.x. CI includes an independent public-registry advisory check; no runtime network connections. See [validation](docs/VALIDATION.md) and the actual workflow result for platform evidence. Stable means the bounded offline workflow described here; not unrestricted untrusted-parent extraction, signature trust, or enterprise usability certification.

Original project code: MIT OR Apache-2.0 ([MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE)); [third-party notices](THIRD_PARTY_NOTICES.txt).

