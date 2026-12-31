# Reproducible synthetic receiving workflow

**Tested 31 December 2026 HKT:** Windows 11 AMD64, Python 3.14.0, PowerShell 7.7.0 with Microsoft.PowerShell.Archive 1.2.7. Tested the official [v1.0.0 Stable](https://github.com/adrianckc/ArchiveIntake/releases/tag/v1.0.0) downloadable portable, SHA-256 `baee61dd4132f7c63b4a4c78dd5631b12736f0c1f35ba69a248d0eadffc13615`. Exact CLI SHA-256 is included in the [raw machine-readable results](benchmarks/receiving-workflow-v100.windows.json). This does not replace the broader [release validation](VALIDATION.md).

## What was measured

Generate eight ordinary Deflate ZIPs for eight fictional branches, each with a 1,000-row CSV dated 2026-12-31 and one unselected text note. Selected reports total 248,160 bytes and compressed input totals 39,384 bytes. The oracle derives the expected CSV bytes from the fixture generator independently of both tools. Compare the exact selected output SHA-256 and original source ZIP digests, not merely process exit status. The script generates its data locally in a private temporary folder, never accepts production archives, and uses fresh outputs. No real branch records are used.

1. ArchiveIntake preview with saved expected-roster profile, explicit date and required report rules; receive using the actual preview token and trusted-parent acknowledgement; verify receipt and independently compare selected outputs.
2. **Custom baseline, not native Expand-Archive alone:** Python ZIP/CSV validation for the known benign fixtures, including exact expected roster/order, report basename cardinality/header/rows/date and expected bytes; one fresh PowerShell process invokes the built-in Expand-Archive once per ZIP to separate scratch folders; Python copies only selected reports to fresh per-source output and saves a basic source/output SHA-256 list. Re-read outputs, receipt and source digests. Scratch extraction is included in the elapsed time.

One unrecorded warmup per workflow, five measured runs each, alternating order. Timings are wall clock including process startup, PowerShell/module initialization, reading/writing, verification and scratch cleanup. Fixture generation is excluded; no disk-cache flush or cold-start control. No user interaction time was measured. The two implementations are not equivalent security models, and the custom baseline is not intended for untrusted archives.

| Stage (median milliseconds across five samples) | ArchiveIntake | Custom Python + Expand-Archive |
|---|---:|---:|
| Preview / custom inspection | 24.400 | 4.625 |
| Receive / extract + select + basic receipt | 100.038 | 604.708 |
| Receipt verification + independent oracle | 66.736 | 9.697 |
| **End-to-end** | **191.855** | **618.915** |
| Observed total range | 187.484–202.267 | 602.645–645.624 |
| Exact independent selected-file hash and source checks | 5/5 | 5/5 |

Medians are computed independently per column; they do not necessarily sum to the median total. The table is a narrow, warm end-to-end workflow observation, **not** a general unzip-speed benchmark, identical safety comparison, labor-saving estimate or superiority claim. Interpreter/module startup and different implementation steps affect the observed result. No 7-Zip executable was found through PATH or its standard Program Files location; we did not install or run 7-Zip. PeaZip and Power Automate were documentation-only comparisons. See [what each tool is designed to do](COMPARISON.md).

## Additional targeted acceptance (released ArchiveIntake only)

All nine checks on the independent synthetic fixtures passed:

- Missing whole branch: correct missing-role refusal, no preview token and no new output.
- Duplicate branch: correct duplicate-role refusal, no token or output.
- Stale date in a matching CSV filename: explicit date mismatch refusal.
- Two files with the same required basename: ambiguity refusal.
- Valid source changed after preview: receive refuses the old token and does not publish a target.
- Existing destination and sentinel: refusal; sentinel bytes unchanged.
- Verified summary: only fixed schema/kind/count/byte fields, no source names, paths or hashes.
- Output edited after receipt: explicit verification fails.
- Original eight source ZIP SHA-256 values unchanged.

These focused cases complement, not replace, the release's parser, origin-mark, interruption and hosted CI tests. Neither this result nor a receipt proves sender identity, content safety, all race protection, or an external user's adoption.

## Re-run

On Windows, use an existing Python and PowerShell installation and the known official portable CLI (no admin privileges, external services or installations needed). Unzip the published product to a private folder first:

```powershell
python docs/benchmarks/receiving_workflow.py "C:\YourPrivateFolder\archive-intake.exe" --json workflow-result-new.json
```

The benchmark verifies the CLI version, records its SHA-256 and actual run date, limits itself to known generated data, and refuses to overwrite the selected JSON result. Results are not a security benchmark. [Runnable script](benchmarks/receiving_workflow.py) · [Raw observations](benchmarks/receiving-workflow-v100.windows.json).
