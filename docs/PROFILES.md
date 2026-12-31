# Delivery profiles (schema 1)

A profile is local JSON authored or approved by the operator, not data supplied by an untrusted archive. Unknown fields, duplicate object keys, invalid types and duplicate role or report names fail closed. Open a known profile, then explicitly select the report date in YYYY-MM-DD (not the system or ZIP modification time).

```json
{
  "schema": 1,
  "name": "Daily delivery",
  "roles": [
    {
      "id": "north",
      "archive": "north-{date}.zip",
      "files": [
        {"name": "report-{date}.csv", "header": ["date", "total"], "min_rows": 1, "max_rows": 500000, "date_column": "date"},
        {"name": "notes.txt", "required": false}
      ]
    }
  ]
}
```

Every declared role must have exactly one ZIP. Roles have stable ASCII IDs and optionally an exact archive basename template. The only placeholder is `{date}`, substituted literally. No wildcard, regular expression, path traversal or commands. Auto assignment must uniquely match a role's archive name. For explicit mapping (`--map north PATH`), the configured archive filename remains binding. If omitted, manual assignment is mandatory. Source roles are operator labels, not authenticated identities. Identical archive bytes across any two assignments are conservatively refused (even if a legitimate duplicate).

Each role requires one or more mandatory file basenames; optional files may be absent but must still be unique if present. Other safe members are inventoried, not exported. File paths can be nested inside a ZIP, but output names use the profile basename and generated source-NNN folders. Filename match is ASCII case-insensitive; non-ASCII matching is exact, and broader lowercased path collisions are refused.

CSV/TSV checks are opt-in by `header`: UTF-8 (optional BOM), exact decoded headers, exact row column counts, quoted fields and embedded newlines supported, optional exact min/max data row count. Rows are counted excluding header. `date_column` separately requires every data row to contain the exact selected ISO date in that named column, with one or more rows. No formulas evaluated or content changed. Formula-like cell counts are indicative, not comprehensive sanitisation. Selected results without checks are only format/byte checks.

With `--previous`, comparing selected member hashes uses role and logical template basename (legacy uses filename as a hint); profile-match indicator helps identify different policies. `same_bytes` is not evidence of fraud or stale contents; it only indicates equality. The operator must choose the trusted historical record. Comparison accepts a standalone prior receipt without reading old outputs and does not authenticate the baseline.

The preview digest includes current schema/tool version, policy digest, date, roster, selected members, source bytes and Windows ZoneId, plus prior receipt digest/comparison when provided. Editing meaningful profile/date/source/selection fields invalidates confirmation. It is not a credential or proof of human review. JSON tokens/receipts may contain identifying filenames, member paths and hashes. Private summary first verifies current receipt bytes and returns only counts, sizes and fixed labels.

## v1.0 receiving migration

The CLI requires `--trusted-private-parent` on receive; the desktop GUI collects the explicit private-local-parent confirmation. New receipts use schema 3 (with a matching transaction record), and previous schema-1/2 receipts remain readable. Prior preview tokens are tool-version bound and require a fresh preview.
