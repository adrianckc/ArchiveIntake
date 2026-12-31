# What problem is worth building?

Research cutoff: **31 Dec 2026, Hong Kong**. For small, recurring document deliveries, the useful question is not “how can I unzip faster?” It is “did each sender supply exactly the files I requested, and which delivery supplied this copy?”

| Alternative | What its first-party documentation establishes | Product implication |
|---|---|---|
| [PeaZip](https://peazip.github.io/how-to-extract-rar-zip-archives.html) | Multi-archive extraction, target-folder choices and conflict policies; many formats. | A general batch extractor alone is not a differentiator. |
| [7-Zip](https://www.7-zip.org/) | ZIP packing/unpacking, graphical file manager, command line and Windows shell integration. | Keep 7-Zip for ad-hoc browsing and broad format support. |
| [Power Automate Desktop](https://learn.microsoft.com/en-us/power-automate/desktop-flows/actions-reference/compression) | Extract ZIP with include/exclude masks; documented same-name overwrite behaviour at the destination. | A custom flow can implement a receive checklist. ArchiveIntake instead ships a predetermined, inspect-first workflow with no-overwrite outputs. |
| [Practitioner example: merging CSV using PAD](https://cloudkumpel.de/2023/03/11/power-automate-desktop-merge-csv-files.html) | A worked example of getting source files ready for a combined CSV workflow. | Adjacent workflow evidence, **not** a survey or proof of willingness to pay. |

**Chosen wedge (inference):** expected-basename cardinality per source, all-or-nothing policy before starting receipt, and output provenance. Two vendors can both send report.csv; that is fine. A single vendor sending two report.csv files is an unresolved choice and must stop the batch. Preview-only failures do not leave extraction debris. Human confirmation matters because the wrong revision can still be well-formed and pass.

**Evidence still missing:** no usability cohort, measured market size, uniqueness, prevalence, manual time saving or willingness to pay. Repeated reports are a hypothesis. Pilot with consenting users on synthetic or self-owned deliveries, measure mis-selections, median time and false refusals against their current flow, then decide whether templates or additional formats merit the complexity. No need to replace an archiver or Power Automate for people who already have a suitable flow.

