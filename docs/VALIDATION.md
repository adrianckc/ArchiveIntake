# Validation • v1.0.0 Stable, scoped ordinary ZIP workflow

Baseline: public v0.4.0 Preview commit `06c7fa1e120f3da0007a42d40998e59154f1b512`. Work isolated in a new release candidate. No real customer deliveries, external content, global Windows changes, or signing. Test date 31 Dec 2026 HKT on Windows 11 x64, Rust 1.101.0 MSVC and Python 3.14.

## Re-verified tagged baseline

The public v0.4.0 Windows ZIP (SHA-256 `0ef509cda915eb0b257e5d9d864010ad2b08877e165df2e65dee18ccffec253d`) was verified and unpacked into an isolated clean scratch directory. All 26 original CLI, 28 profile, 3 origin, both actual WinForms-handler workflows passed against that downloaded executable.

Important: the earlier local synthetic junction test was skipped due filesystem permission. The tagged release's [hosted CI run 52914235073](https://github.com/adrianckc/ArchiveIntake/actions/runs/52914235073) completed successfully; actual job logs for Windows (163818736790) and Ubuntu (163818736610) explicitly reported **test_link_destination_refused … ok**, **test_target_created_during_receipt … ok**, and **test_kill_leaves_no_final_success … ok**. This closes the *specific test case*, not every possible filesystem race.

## v1.0 candidate acceptance

| Test | Local result |
|---|---|
| Rust formatting, Clippy warnings-as-errors | Pass |
| Rust unit tests and bounded mutation corpus | 10 unit tests, including 100,000 mutations of synthetic ZIP through production reader, no panic for this corpus |
| Original CLI, with new explicit trusted-parent opt-in | 26/26 |
| Profiles / dates / CSV / receipts | 28/28 |
| Windows source origin | 4/4 real ADS tests. Zones 0–4 retained, malformed/changed source marks rejected, output mark removed in synthetic test detected by verification. No security policy toggled. |
| Transaction and recovery | 6 passed locally, 2 skipped (synthetic junction permission; Linux group-writable parent case). Real child interruption left no final destination, stage locator read-only, re-preview and retry into absent intended destination succeeded, original stage retained; competing newly created final target preserved. Explicit acknowledgement gate, case-insensitive reserved stage name block, transaction metadata mismatch check. Require the actual new CI result before public release. |
| Receipt schema backwards compatibility | Actual v0.1 release and public v0.4 release executables generated their original receipt schemas 1 and 2; both verified in v1.0 |
| EN/simple and zh-HK/profile WinForms flows | Both real handlers called current Rust engine and independently verified bytes/receipts. Dark mode render and localized status labels checked. |
| Actual native picker/keyboard test | Optional process-owned automation harness compiled; foreground attempt was denied by this execution environment before a verified native picker action. **Not established**. Do not infer from handler tests. |
| Actual Windows render layout | Real offscreen forms visually checked at 760×680, 960×810 (zh-HK dark) and 1280×900, plus blocked supplier and completed receipt states. Manifest declares PerMonitorV2 and buttons wrap; actual alternate 150%/200% monitor DPI, physical keyboard, native picker/drag-and-drop and full accessibility certification remain unverified. No desktop settings changed. |
| Video | [30-second silent walkthrough](https://github.com/adrianckc/ArchiveIntake/blob/main/docs/demo.mp4), 1280×720, assembled from the actual synthetic offscreen forms (not a live user session); FFprobe confirmed one video stream and 30.000 s. |

Screenshots: [small](windows-preview.png), [zh-HK dark](windows-profile.zh-HK.png), [wide](windows-profile-wide.png), [blocked](windows-blocked.png), [received](windows-received.png). Completed receipt screenshot came from a real received fixture; independent CLI verifier returned schema 3 and two verified outputs. No private filenames or absolute build paths.

## Performance evidence and limits

The v0.4.0 streaming parser and member-size quotas remain unchanged. The prior [1 GiB streaming record](VALIDATION-v040.md) verified all 16 output SHA-256s. Preview 4.043s; receive 10.732s; verify 0.648s; peak CLI working set under 5 MiB on that one workload. In v1.0, the additional transaction metadata, local-drive checks, stage-locator and explicit private-parent acknowledgement are covered by targeted tests, not a new 1 GiB stress run or a claimed new speedup. GUI process, OS cache and fixture generation were not included in those measurements. Neither a comparative performance win nor user time saving is asserted.

## Stable scope

Stable means the tested small/medium ordinary ZIP receiving workflow under an **operator-approved private local parent**, not filesystem containment against another hostile process with write access to the same parent, arbitrary encrypted/archive formats, digital-signature proof, malware safety or enterprise readiness. On a known remote drive, symlink/reparse or root destination, refuse. Linux requires a current-user-owned destination parent with no group/world write bit and stage owner mode 0700; Windows uses inherited ACL with explicit operator acknowledgement and known reparse refusal. Never remove an origin mark in product code. No automatic stage overwrite, deletion or promotion. No guaranteed power-loss durability.

Unsigned Windows portable (no Authenticode approval/certificate). No actual other-volume/no-ADS target, full hostile filesystem race, disk-full/power loss, alternate physical monitor DPI or independent recurring-user pilot established. These are explicit limits rather than a claim that missing tests passed. CI targets Windows/Linux and a dependency OSV check; actual hosted job logs determine new-release platform status, and source/portable attestation is a push-only CI gate.

## Reproduce

```
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
python tests/acceptance.py target/release/archive-intake.exe
python tests/profiles.py target/release/archive-intake.exe
python tests/transactions.py target/release/archive-intake.exe
python tests/windows_origin.py target/release/archive-intake.exe
./scripts/build-gui.ps1
python tests/ui_smoke.py target/release/ArchiveIntake-Desktop.exe
python tests/ui_profiles.py target/release/ArchiveIntake-Desktop.exe
```
On Linux omit `.exe` and Windows-specific tests. Interactive test is optional and restricted to a normal, available desktop and an operator's own synthetic file: `./scripts/build-native-ui-test.ps1`, then run `.local/NativeUiCheck.exe APP.exe SYNTHETIC.zip NEW-DIRECTORY stable` (input contains report.csv with content shown in test source). It sends keyboard only if its own process has foreground. Native dialog test must not be used during someone's active computer session.

For package acceptance, build using `scripts/build-portable.ps1`; source/portable member manifests, SHA-256, CRC, no private build paths, fresh actual package executable tests and exact committed source-byte parity are required. CI separately produces Cargo CycloneDX SBOM and attestations. [Historical validation, comparison and selected advisory review](VALIDATION-v040.md) remain available.
