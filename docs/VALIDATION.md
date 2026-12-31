# Validation record • v0.1.0 Preview

**Run locally on Windows 11 x64 (31 Dec 2026 HKT):** Rust 1.101.0 (MSVC); release binary; Python 3.14 stdlib fixtures. No user archives. Rustfmt and Clippy with warnings as errors passed. **4 Rust unit tests and 26 independent black-box CLI tests passed.**

| Case | What was checked |
|---|---|
| Receipt workflow | Two sources, different internal paths and one identical basename; selected bytes, output/input hashes via Python hashlib, per-source receipt and whole-batch receipt. No output during preview, no extra files extracted, sources unchanged. |
| Checklist correctness | Missing name, ambiguous basename in different dirs, duplicate directory entry, repeated input, per-source matrix, Unicode requirement, exact requirements and output path handling. |
| Confirmation and reversibility | Changed source/selection invalidates token, mixed failed batch refuses receipt, existing destination left untouched; missing/incorrect CLI arguments rejected. |
| Defensive limits | Malformed/non-ZIP, trailing input, unsupported selection/format, duplicate/reserved paths and separators, encrypted metadata, links/reparse attributes, nested format detection, CRC mismatch, ratio, single-entry and entry-count quotas. Validity of every possible bad ZIP is not claimed. |
| Windows desktop integration | Actual WinForms handlers called the release CLI, parsed its real output, enabled receipt only after successful preview, invalidated when required names changed, then wrote and independently verified synthetic source and output. Screenshot in README is an offscreen render of the actual form on Windows with the bundled sample. Native picker/click automation, signing, accessibility certification, and high-DPI validation **not performed**. |

## Reproduce

```text
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
python tests/acceptance.py target/release/archive-intake.exe
```

Windows: run `./scripts/build-gui.ps1`, then `python tests/ui_smoke.py target/release/ArchiveIntake-Desktop.exe`. Linux: drop `.exe` for CLI tests. GitHub workflow is included; see the actual workflow run for remote Windows and Linux status. No local native Linux result was established during the initial Windows build.

## Comparison on one deliberately small receiving task

Input: four bundled ZIPs (957 compressed bytes in total). Both approaches must return exactly **ready, ready, missing, ambiguous**. Running Windows' **bsdtar 3.8.9** four times plus independent basename counting gave the same answers as one ArchiveIntake preview call in each of 15 alternating warm repetitions. Median wall times on this machine were **74.740 ms** and **19.272 ms** respectively. This is **not** a faster-unzip claim: different process counts, more checks in ArchiveIntake, warm cache and tiny synthetic inputs. Neither manual operator time nor high-volume throughput was measured. No independent archive speed benchmark or market-uniqueness claim.

[Raw results](windows-comparison.json). Re-run with `python tests/workflow_comparison.py target/release/archive-intake.exe` on Windows with bsdtar available.

