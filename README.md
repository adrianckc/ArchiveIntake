# ArchiveIntake

**Do all four deliveries contain today's report, exactly once?** Check a batch of ZIPs against the same receiving checklist, see missing or ambiguous files before extracting, then receive only the selected files with evidence of where each came from. Windows desktop + Rust CLI. Offline, no accounts, no server.

**v0.1.0 Preview** • [繁體中文（香港）](README.zh-HK.md) • [Safety and limits](docs/SAFETY.md) • [Validation](docs/VALIDATION.md) • [Why not just use an archiver?](docs/RESEARCH.md)

![Real Windows preview of the included synthetic north ZIP: report.csv found under export](docs/windows-preview.png)

## Try the sample on Windows

1. Extract the portable package into your own local folder. Keep `ArchiveIntake-Desktop.exe` and `archive-intake.exe` together; launch the desktop app. No administrator rights required. This Preview is unsigned. Do not bypass device policy.
2. Leave the required name as **report.csv**, add `examples/fixtures/north.zip` and `south.zip`, then choose **Preview batch**. Both should show *Ready* even though one report is in a subfolder.
3. Add `missing.zip` or `duplicate.zip` and preview again. The first is missing its report; the second contains two possible reports. Nothing is written and you cannot receive a partial batch.
4. Clear the list, add only north and south, and preview again. Choose **Receive in a new folder**, give the new folder a name, then confirm. Two source folders preserve provenance even though both outputs are called `report.csv`. Open `receipt.json` for the batch record. The app never opens received files.

Supply **one exact basename per line**; it must appear once in every ZIP. Matching is case-insensitive for ASCII and exact for other Unicode characters. Selected types: UTF-8 CSV, TSV, TXT, JSON, JSONL, NDJSON, LOG, PDF, JPEG and PNG (see format limits). No glob syntax, password, write-back, recursive extraction or automatic attachment handling. Generic extraction? Use your regular archiver instead.

## CLI

```powershell
.\archive-intake.exe preview --require report.csv -- examples/fixtures/north.zip examples/fixtures/south.zip
# After reviewing the paths, copy the printed token; use a NEW local folder:
.\archive-intake.exe receive --require report.csv --out Received --confirm <PREVIEW_TOKEN> -- examples/fixtures/north.zip examples/fixtures/south.zip
```

Replace `<PREVIEW_TOKEN>` with the actual token, without angle brackets. Add another `--require` to select a second filename. Add `--json` before `--` to get machine-readable output. Preview performs no writes in your file tree. The token binds version, source order/names/content, selected names and results. On receive, inputs are read again, then the verified in-memory bytes are written once and independently read back. Errors after destination creation leave an `INCOMPLETE` marker for manual review. **Only a completed batch with receipt.json and no INCOMPLETE marker should be used.**

Exit codes: **0** ready or received, **2** invalid usage / IO / token mismatch, **3** batch not accepted. SHA-256 helps identify bytes, **not** a trustworthy sender. Receipts contain the source filenames, member paths and hashes, and are not anonymous.

### Build from source

```text
cargo build --release --locked
cargo test --locked
python tests/acceptance.py target/release/archive-intake.exe
```

On Linux, drop `.exe`. The desktop app requires Windows x64 with .NET Framework 4.x and a side-by-side Rust CLI. Build the front end with `./scripts/build-gui.ps1` on Windows. The Python stdlib tests generate synthetic inputs and use temporary directories. CI checks the CLI on Windows and Linux and the GUI handler smoke on Windows. Check the individual run status, not just the existence of the workflow.

Original project code: **MIT OR Apache-2.0**; see [MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE) and [third-party notices](THIRD_PARTY_NOTICES.txt). Format/header checks do not scan for malicious content or guarantee that a document is safe to open.

