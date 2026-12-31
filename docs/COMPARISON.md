# ArchiveIntake vs archive utilities

Research cutoff: 31 December 2026 (Hong Kong). ArchiveIntake v1.0.0 focuses on a receiving decision, not compression. A valid ZIP can still be yesterday's report, the wrong revision, or one of several expected deliveries. The expected supplier roster is defined by the operator, not inferred from the ZIPs that happened to arrive.

## Which tool fits?

| Workflow | ArchiveIntake v1.0.0 | 7-Zip | PeaZip | PowerShell Expand-Archive | Power Automate Desktop |
|---|---|---|---|---|---|
| Ordinary ZIP extraction | Selected supported files after checklist passes; bounded ZIP32 only | Yes; many additional archive formats | Yes; multiple formats, batch and selected extraction | Yes; ZIP | Yes; ZIP and include/exclude masks |
| Create archives or decrypt passwords | Not supported | Supported formats including encrypted 7z/ZIP | Supported formats including passwords | Separate Compress-Archive for ZIP; not part of this comparison | ZIP and unzip actions support passwords |
| Batch workflow | Saved expected supplier profile, explicit date and cardinality | CLI can be scripted | Multiple archives, integrity testing, saved scripts and schedule | Automate the cmdlet in a script | Design a flow with additional actions and logic |
| Detect an entire expected supplier missing; duplicate report; configured CSV/TSV header, rows and date | Built in before receiving | Not established in cited standard archive workflow; add logic | Not established in cited standard archive workflow; add logic | Add roster and content checks | Add roster and content checks to flow |
| Existing output | Requires a new destination under a trusted private local parent; staged no-replace publication | Archive manager; exact destination/security policy not assessed here | User-configurable skip, rename, overwrite or new folder | Existing files not overwritten by default; -Force permits overwrite | Unzip action documents same-name overwrite |
| Source-linked local receipt, previous receipt comparison and verified count-only summary | Built in; local integrity only, not signed authenticity | Not established in cited standard workflow | Not established in cited standard workflow; archive integrity tests/task logs available | Custom logic needed beyond cmdlet | Additional actions/logic needed |
| Format, encryption and general extraction breadth | Deliberately limited | Prefer for broad file archiving and ad-hoc extraction | Prefer for batch/mixed-format archive management | Prefer for a straightforward scripted unzip | Prefer for cross-application business automation |

"Not established" means these particular documented standard workflows do not establish the complete receiving feature. It does not mean a platform cannot achieve it through another feature, extension or custom automation. This table is not a security ranking. No hostile archives were provided to the other tools, and no comparative malware, origin-mark or filesystem race claims are made.

### First-party sources and method

- [7-Zip project](https://www.7-zip.org/) describes its archive formats, encryption, Windows integration and command line; [archive recovery documentation](https://www.7-zip.org/recover.html) describes archive integrity testing. Latest upstream page listed 26.07 on the cutoff date; this is **documentation review only**, not a benchmark.
- [PeaZip batch extraction](https://peazip.github.io/how-to-extract-rar-zip-archives.html), [selective extraction](https://peazip.github.io/how-to-extract-selected-files-from-archive.html), and [release notes](https://peazip.github.io/changelog.html) establish mixed-input extraction, conflict choices, script/schedule options, selective files and batch integrity testing. Documentation only; no PeaZip runtime measurement.
- [Microsoft Expand-Archive documentation](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.archive/expand-archive?view=powershell-7.4) explains ZIP extraction, destination and overwrite opt-in. Local comparison used the installed PowerShell 7.7.0 and Microsoft.PowerShell.Archive 1.2.7, not an installation or the version of the documentation page.
- [Power Automate Desktop compression action reference](https://learn.microsoft.com/en-us/power-automate/desktop-flows/actions-reference/compression) describes extract filters, passwords, same-name overwrite and an out-of-target extraction exception from v2.67 onward. Documentation only; a complete flow was not developed or tested.
- [ArchiveIntake stable release](https://github.com/adrianckc/ArchiveIntake/releases/tag/v1.0.0), [safety boundaries](SAFETY.md), [profiles](PROFILES.md), and [validation](VALIDATION.md) describe its tested scope. The official downloaded source ZIP was checked against all 62 tagged source blobs and the portable ZIP SHA-256 verified; the receiving replay in [Workflow benchmark](WORKFLOW-BENCHMARK.md) used the released executable, not a development build.

## Example repeated work

An operations analyst expects daily reports from named branches. Manual archive inspection can tell which names are *inside* a file, but cannot establish which branch never sent a file without an external roster. This is plausible in finance operations, franchise reporting, supplier reconciliation and recurring CSV handoffs. A concrete adjacent pattern is [Oracle SuiteProjects Pro's scheduled report delivery](https://docs.oracle.com/en/cloud/saas/netsuite-suiteprojects-pro/online-help/article_0329111133.html), which documents recurrent CSV/PDF report emails. It does not establish how frequently recipients receive ZIPs, buy software, or use this tool.

ArchiveIntake combines the local roster, selected-member rules, preview, explicit receiving decision and verified local receipt in one narrow tool. Manifest-based integrity itself is not novel: [BagIt (informational RFC 8493)](https://datatracker.ietf.org/doc/rfc8493/) describes packaging and checksum manifests for digital transfers. ArchiveIntake is not a BagIt implementation and does not authenticate senders.

## When not to use it

Use an existing archiver for occasional extraction, many archive formats or encrypted archives; use an existing script/flow if it already enforces all your receiving requirements. ArchiveIntake is unsigned, is not a malware scanner/sanitiser, does not prove sender identity, and requires a private trusted local destination. No market uniqueness, user adoption, time savings or willingness-to-pay claim is supported yet.
