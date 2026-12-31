use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::{CompressionMethod, ZipArchive};

type R<T> = Result<T, String>;
const MIB: usize = 1_048_576;
const ARCHIVE: usize = 32 * MIB;
const MEMBER: usize = 8 * MIB;
const EXPAND: usize = 64 * MIB;
const BATCH: usize = 128 * MIB;
const HELP: &str = "ArchiveIntake 0.1.0 Preview | Offline ZIP receiving checklist
  archive-intake preview --require report.csv [--require summary.pdf] [--json] -- a.zip b.zip
  archive-intake receive --require report.csv --out NEW_FOLDER --confirm PREVIEW_TOKEN -- a.zip b.zip
  archive-intake --help | --version

Each required basename must occur exactly once in EACH archive. Add one --require per
file to select. Safe extras are inventoried, not written. All archives must pass.
Output uses numbered source folders and a receipt. Inputs are never overwritten.
Codes: 0 ready/received; 2 invalid usage, IO or confirmation; 3 batch refused.";

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}
fn le16(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}
fn le32(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().expect("checked width")) as usize
}
// Before invoking the library: cap the central-directory bytes and count the actual
// records, rather than relying on an attacker-controlled single entry-count field.
fn central_guard(b: &[u8]) -> R<()> {
    if b.len() < 22 {
        return Err("not an ordinary ZIP32 archive".into());
    }
    let e = (b.len().saturating_sub(65557)..=b.len() - 22)
        .rev()
        .find(|&i| &b[i..i + 4] == b"PK\x05\x06" && i + 22 + le16(b, i + 20) == b.len())
        .ok_or("ZIP32 end record missing/trailing data")?;
    let n = le16(b, e + 10);
    let offset = le32(b, e + 16);
    let size = le32(b, e + 12);
    if n == 0
        || n > 512
        || size > 2 * MIB
        || le16(b, e + 4) != 0
        || le16(b, e + 6) != 0
        || le16(b, e + 8) != n
        || offset.checked_add(size) != Some(e)
        || !b.starts_with(b"PK\x03\x04")
    {
        return Err("unsupported ZIP structure or central-directory quota".into());
    }
    let mut i = offset;
    for _ in 0..n {
        if e - i < 46 || &b[i..i + 4] != b"PK\x01\x02" {
            return Err("invalid ZIP directory".into());
        }
        let len = le16(b, i + 28);
        let end = i + 46 + len + le16(b, i + 30) + le16(b, i + 32);
        if len == 0
            || len > 480
            || end > e
            || le16(b, i + 34) != 0
            || le32(b, i + 42) >= offset
            || le16(b, i + 8) & !0x080e != 0
        {
            return Err("unsupported, encrypted or malformed entry".into());
        }
        i = end;
    }
    if i != e {
        return Err("directory length/count mismatch".into());
    }
    Ok(())
}
fn safe_component(s: &str) -> bool {
    if s.is_empty()
        || s.len() > 120
        || s == "."
        || s == ".."
        || s.ends_with(['.', ' '])
        || s.chars().any(|c| {
            c.is_control()
                || r#"\/:*?"<>|"#.contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return false;
    }
    let n = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !(matches!(
        n.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || (n.starts_with("COM") || n.starts_with("LPT"))
        && n.chars().count() == 4
        && n.chars()
            .last()
            .is_some_and(|c| c.is_ascii_digit() || "¹²³".contains(c)))
}
fn ext(n: &str) -> String {
    n.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}
fn supported(s: &str) -> bool {
    matches!(
        ext(s).as_str(),
        "csv"
            | "tsv"
            | "txt"
            | "json"
            | "ndjson"
            | "jsonl"
            | "log"
            | "pdf"
            | "png"
            | "jpg"
            | "jpeg"
    )
}
fn nested_name(s: &str) -> bool {
    matches!(
        ext(s).as_str(),
        "zip"
            | "gz"
            | "tgz"
            | "tar"
            | "bz2"
            | "xz"
            | "zst"
            | "7z"
            | "rar"
            | "cab"
            | "jar"
            | "war"
            | "apk"
            | "iso"
            | "docx"
            | "xlsx"
            | "pptx"
            | "docm"
            | "xlsm"
            | "pptm"
            | "odt"
            | "ods"
            | "epub"
            | "whl"
    )
}
fn nested_magic(b: &[u8]) -> bool {
    [
        b"PK\x03\x04".as_slice(),
        b"PK\x05\x06",
        b"PK\x07\x08",
        b"\x1f\x8b",
        b"7z\xbc\xaf\x27\x1c",
        b"Rar!\x1a\x07",
        b"\xfd7zXZ\x00",
        b"BZh",
        b"\x28\xb5\x2f\xfd",
        b"MSCF",
    ]
    .iter()
    .any(|p| b.starts_with(p))
        || b.get(257..262) == Some(b"ustar")
}
fn expected_format(n: &str, data: &[u8]) -> bool {
    match ext(n).as_str() {
        "pdf" => data.starts_with(b"%PDF-"),
        "png" => data.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpeg" | "jpg" => data.starts_with(b"\xff\xd8\xff"),
        _ => {
            std::str::from_utf8(data).is_ok()
                && !data.iter().any(|b| *b < 32 && !matches!(*b, 9 | 10 | 13))
        }
    }
}
fn validate_fs_path(p: &Path, missing_last: bool) -> R<PathBuf> {
    if p.as_os_str().is_empty() || p.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("empty and '..' paths unsupported; use explicit local paths".into());
    }
    let a = std::path::absolute(p).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if !matches!(a.components().next(),Some(Component::Prefix(v)) if matches!(v.kind(),Prefix::Disk(_)))
        {
            return Err("local drive paths only".into());
        }
    }
    let mut cur = PathBuf::new();
    for c in a.components() {
        cur.push(c);
        if matches!(c, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        if let Component::Normal(v) = c
            && !safe_component(v.to_str().ok_or("non-Unicode path")?)
        {
            return Err("unsafe filesystem name".into());
        }
        if missing_last && cur == a {
            continue;
        }
        let m =
            fs::symlink_metadata(&cur).map_err(|e| format!("cannot inspect local path: {e}"))?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return Err("reparse points unsupported".into());
            }
        }
        if m.file_type().is_symlink() {
            return Err("symlink paths unsupported".into());
        }
    }
    Ok(a)
}
struct Pick {
    name: String,
    bytes: Vec<u8>,
}
struct Archive {
    row: Value,
    picks: Vec<Pick>,
}
fn inspect(b: &[u8], need: &[String], budget: &mut usize) -> R<(Value, Vec<Pick>)> {
    central_guard(b)?;
    let mut zip = ZipArchive::new(Cursor::new(b)).map_err(|_| "invalid ZIP directory")?;
    if zip.has_duplicate_names() {
        return Err("duplicate member path".into());
    }
    zip.validate_header_consistency()
        .map_err(|_| "inconsistent local/central headers or overlapping entries")?;
    let mut records = Vec::new();
    let mut picks = Vec::new();
    let mut count = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut expanded = 0;
    for i in 0..zip.len() {
        let mut m = zip
            .by_index(i)
            .map_err(|_| "unreadable, encrypted or unsupported member")?;
        let name = std::str::from_utf8(m.name_raw())
            .map_err(|_| "only UTF-8 member names supported")?
            .to_owned();
        if m.name().map_err(|_| "ambiguous member name")?.as_ref() != name {
            return Err("member name encoding is ambiguous".into());
        }
        let dir = m.is_dir();
        let norm = name.strip_suffix('/').unwrap_or(&name);
        if !norm.split('/').all(safe_component)
            || name.len() > 480
            || !names.insert(norm.to_ascii_lowercase())
        {
            return Err("unsafe or repeated member path".into());
        }
        let mode = m.unix_mode().unwrap_or(0) & 0o170000;
        if m.is_symlink()
            || m.external_attributes() & 0x400 != 0
            || !matches!(mode, 0 | 0o040000 | 0o100000)
            || m.encrypted()
            || !matches!(
                m.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err("link, special, encrypted or unsupported entry".into());
        }
        let n = usize::try_from(m.size()).map_err(|_| "oversized member")?;
        if n > MEMBER
            || dir && n != 0
            || m.size() > m.compressed_size().saturating_mul(200)
            || expanded + n > EXPAND
            || n > *budget
        {
            return Err("member, expansion ratio or batch quota exceeded".into());
        }
        if dir {
            continue;
        }
        let base = norm.rsplit('/').next().ok_or("missing name")?;
        if nested_name(base) {
            return Err("nested archive/container not supported".into());
        }
        let mut data = Vec::new();
        (&mut m)
            .take((n + 1) as u64)
            .read_to_end(&mut data)
            .map_err(|_| "failed to verify ZIP data/CRC")?;
        *budget -= n;
        expanded += n;
        if data.len() != n {
            return Err("declared size mismatch".into());
        }
        if nested_magic(&data) {
            return Err("nested archive/container signature".into());
        }
        let selected = need.iter().position(|x| x.eq_ignore_ascii_case(base));
        let digest = sha(&data);
        if let Some(idx) = selected {
            if !expected_format(base, &data) {
                return Err("selected file does not meet expected format".into());
            }
            *count.entry(idx).or_insert(0usize) += 1;
            picks.push(Pick {
                name: need[idx].clone(),
                bytes: data,
            });
        }
        records.push(json!({"path":name,"bytes":n,"sha256":digest,"selected":selected.is_some()}));
    }
    let missing: Vec<_> = need
        .iter()
        .enumerate()
        .filter(|(i, _)| !count.contains_key(i))
        .map(|(_, n)| n)
        .collect();
    let ambiguous: Vec<_> = need
        .iter()
        .enumerate()
        .filter(|(i, _)| count.get(i).copied().unwrap_or(0) > 1)
        .map(|(_, n)| n)
        .collect();
    Ok((
        json!({"ready":missing.is_empty() && ambiguous.is_empty(),"missing":missing,"ambiguous":ambiguous,"members":records}),
        picks,
    ))
}
fn collect(paths: &[String], need: &[String]) -> (Vec<Archive>, String, bool) {
    let mut out = Vec::new();
    let mut input_budget = BATCH;
    let mut output_budget = BATCH;
    let mut seen = BTreeSet::new();
    let mut ready = true;
    for (i, s) in paths.iter().enumerate() {
        let mut row = json!({"source_index":i+1,"source_name":Path::new(s).file_name().and_then(|n|n.to_str()).unwrap_or("(invalid)")});
        let mut picks = Vec::new();
        let result = (|| -> R<()> {
            let p = validate_fs_path(Path::new(s), false)?;
            if ext(s) != "zip" {
                return Err("only ZIP inputs accepted".into());
            }
            let f = File::open(p).map_err(|e| e.to_string())?;
            let meta = f.metadata().map_err(|e| e.to_string())?;
            let cap = input_budget.min(ARCHIVE);
            if !meta.is_file() || meta.len() > cap as u64 {
                return Err("not a regular file or source exceeds quota".into());
            }
            let mut data = Vec::new();
            f.take((cap + 1) as u64)
                .read_to_end(&mut data)
                .map_err(|e| e.to_string())?;
            if data.len() > cap {
                return Err("source exceeds quota".into());
            }
            input_budget -= data.len();
            let id = sha(&data);
            row["source_sha256"] = json!(id);
            if !seen.insert(id) {
                return Err("same source content supplied twice".into());
            }
            let (report, selected) = inspect(&data, need, &mut output_budget)?;
            row["checklist"] = report;
            picks = selected;
            Ok(())
        })();
        if let Err(e) = result {
            row["error"] = json!(e)
        }
        if row["checklist"]["ready"] != true {
            ready = false;
            picks.clear()
        }
        out.push(Archive { row, picks })
    }
    let rows: Vec<_> = out.iter().map(|a| &a.row).collect();
    let token = sha(&serde_json::to_vec(
        &json!({"version":env!("CARGO_PKG_VERSION"),"required":need,"sources":rows}),
    )
    .expect("json data"));
    (out, token, ready)
}
fn newfile(path: &Path, data: &[u8]) -> R<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create output: {e}"))?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn receive(dest: &Path, items: &[Archive], report: &Value) -> R<()> {
    let root = validate_fs_path(dest, true)?;
    fs::create_dir(&root).map_err(|e| format!("new destination required; {e}"))?;
    newfile(
        &root.join("INCOMPLETE"),
        b"Do not use partial output; see receipt.json for completed batches.",
    )?;
    let mut receipts = Vec::new();
    for (i, src) in items.iter().enumerate() {
        let dir_name = format!("source-{:03}", i + 1);
        let dir = root.join(&dir_name);
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let mut files = Vec::new();
        for pick in &src.picks {
            let p = dir.join(&pick.name);
            newfile(&p, &pick.bytes)?;
            let rb = fs::read(&p).map_err(|e| e.to_string())?;
            if rb != pick.bytes {
                return Err("output readback mismatch; INCOMPLETE retained".into());
            }
            files.push(json!({"output":format!("{dir_name}/{}",pick.name),"sha256":sha(&rb),"bytes":rb.len()}));
        }
        let receipt = json!({"source":src.row,"outputs":files});
        newfile(
            &dir.join("_archive-intake-receipt.json"),
            &serde_json::to_vec_pretty(&receipt).unwrap(),
        )?;
        receipts.push(receipt);
    }
    newfile(
        &root.join("receipt.json"),
        &serde_json::to_vec_pretty(&json!({"schema":1,"preview":report,"sources":receipts}))
            .unwrap(),
    )?;
    fs::remove_file(root.join("INCOMPLETE")).map_err(|e| e.to_string())
}
fn run(args: Vec<String>) -> R<i32> {
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return Ok(0);
    }
    if args == ["--version"] {
        println!("archive-intake {} Preview", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    let cmd = &args[0];
    if cmd != "preview" && cmd != "receive" {
        return Err("expected preview or receive; try --help".into());
    }
    let mut it = args[1..].iter();
    let mut need = Vec::new();
    let mut paths = Vec::new();
    let mut dest = None;
    let mut confirm = None;
    let mut machine = false;
    while let Some(s) = it.next() {
        match s.as_str() {
            "--" => {
                paths.extend(it.cloned());
                break;
            }
            "--require" => {
                let n = it.next().ok_or("missing required basename")?;
                if !safe_component(n)
                    || !supported(n)
                    || n.eq_ignore_ascii_case("_archive-intake-receipt.json")
                    || need.iter().any(|x: &String| x.eq_ignore_ascii_case(n))
                {
                    return Err("unsupported, reserved or repeated checklist basename".into());
                }
                need.push(n.clone())
            }
            "--out" if dest.is_none() => dest = Some(it.next().ok_or("missing destination")?),
            "--confirm" if confirm.is_none() => {
                confirm = Some(it.next().ok_or("missing confirmation token")?)
            }
            "--json" => machine = true,
            _ => return Err("unexpected argument; put ZIP paths after --".into()),
        }
    }
    if need.is_empty() || need.len() > 32 || paths.is_empty() || paths.len() > 16 {
        return Err("require 1–32 checklist names and 1–16 ZIP paths".into());
    }
    if cmd == "preview" && (dest.is_some() || confirm.is_some())
        || cmd == "receive" && (dest.is_none() || confirm.is_none())
    {
        return Err("preview writes nothing; receive requires --out and --confirm".into());
    }
    let (items, token, ready) = collect(&paths, &need);
    let rows: Vec<_> = items.iter().map(|x| &x.row).collect();
    let report = json!({"schema":1,"ready":ready,"required":need,"sources":rows,"preview_token":if ready{Some(&token)}else{None}});
    if cmd == "preview" || !ready {
        if machine {
            println!("{}", serde_json::to_string_pretty(&report).unwrap())
        } else {
            for a in &items {
                let r = &a.row;
                println!(
                    "[{}] {}: {}",
                    r["source_index"],
                    r["source_name"],
                    if r["checklist"]["ready"] == true {
                        "READY"
                    } else {
                        "BLOCKED"
                    }
                );
                if let Some(e) = r["error"].as_str() {
                    println!("    {}", json!(e));
                    continue;
                }
                for m in r["checklist"]["members"].as_array().into_iter().flatten() {
                    if m["selected"] == true {
                        println!("    select {} ({} bytes)", m["path"], m["bytes"])
                    }
                }
                for k in ["missing", "ambiguous"] {
                    if r["checklist"][k].as_array().is_some_and(|v| !v.is_empty()) {
                        println!("    {k}: {}", r["checklist"][k])
                    }
                }
            }
            if ready {
                println!(
                    "Preview token: {token}\nNothing written. To receive, repeat checklist and inputs with receive --out NEW --confirm TOKEN."
                )
            } else {
                println!("Batch blocked. Nothing written. Use --json for details.")
            }
        }
        return Ok(if ready { 0 } else { 3 });
    }
    if confirm.map(String::as_str) != Some(&token) {
        return Err("confirmation does not match this batch; preview again".into());
    }
    receive(
        Path::new(dest.ok_or("missing destination")?),
        &items,
        &report,
    )?;
    if machine {
        println!(
            "{}",
            json!({"received":true,"token":token,"sources":items.len()})
        )
    } else {
        println!(
            "Received {} source(s); per-source receipts and receipt.json written.",
            items.len()
        )
    }
    Ok(0)
}
fn main() {
    let args: R<Vec<String>> = std::env::args_os()
        .skip(1)
        .map(|v| {
            v.into_string()
                .map_err(|_| "arguments must be Unicode".to_string())
        })
        .collect();
    match args.and_then(run) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("ArchiveIntake: {e}");
            std::process::exit(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filenames() {
        for n in [
            "CON.txt",
            "COM1",
            "COM¹.txt",
            "../a",
            "a/b",
            "a:b",
            "a.",
            "\u{202e}a",
            "_..\\a",
            "nul",
            "..",
        ] {
            assert!(!safe_component(n), "{n}")
        }
        for n in ["報告.csv", "bank 2026.csv", ".normal"] {
            assert!(safe_component(n))
        }
    }
    #[test]
    fn nested_and_formats() {
        assert!(nested_magic(b"PK\x03\x04x"));
        assert!(nested_name("Q1.XLSX"));
        assert!(expected_format("h.txt", "收妥\n".as_bytes()));
        assert!(!expected_format("q.csv", b"bad\0"));
        assert!(!expected_format("p.pdf", b"text"))
    }
    #[test]
    fn invalid_directory() {
        assert!(central_guard(b"").is_err());
        assert!(central_guard(&[0; 24]).is_err())
    }
    #[test]
    fn help() {
        assert_eq!(run(vec!["--help".into()]), Ok(0));
        assert!(run(vec!["preview".into()]).is_err())
    }
}
