mod check;
mod intake;
mod jsoncheck;
mod origin;
mod profile;
mod receipt;
mod stage;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};
type R<T> = Result<T, String>;
const MIB: usize = 1048576;
const HELP: &str = "ArchiveIntake 1.0.0 Stable | Offline delivery receiving desk
  archive-intake preview --require report.csv [--json] -- a.zip b.zip
  archive-intake preview --profile delivery.json --date 2026-12-31 [--previous receipt.json]
        [--map north PATH] [--map south PATH] [--json] -- [named.zip ...]
  archive-intake receive (same options) --out NEW_FOLDER --confirm TOKEN --trusted-private-parent -- [named.zip ...]
  archive-intake verify --receipt receipt.json
  archive-intake summary --receipt receipt.json
  archive-intake stages --parent PRIVATE_LOCAL_FOLDER
Codes: 0 ready/received, 2 invalid usage, IO or confirmation, 3 refused.
Exact basename rules, no implicit wildcard or actual sender authentication. Source
role/date/profile and bytes bind preview. Original archives never overwritten.
New destination published only after readback and completed receipts.";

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
#[cfg(test)]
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
#[cfg(test)]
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
        let drive = match a.components().next() {
            Some(Component::Prefix(v)) => match v.kind() {
                Prefix::Disk(d) => d,
                _ => return Err("local drive paths only".into()),
            },
            _ => return Err("local drive paths only".into()),
        };
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDriveTypeW(root: *const u16) -> u32;
        }
        let root = [drive as u16, b':' as u16, b'\\' as u16, 0];
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if !matches!(kind, 2 | 3) {
            return Err(
                "fixed/removable local drive required; mapped network drive unsupported".into(),
            );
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
fn read_small(p: &Path, cap: usize) -> R<Vec<u8>> {
    let p = validate_fs_path(p, false)?;
    let f = intake::regular(&p)?;
    if f.metadata().map_err(|e| e.to_string())?.len() > cap as u64 {
        return Err("metadata file exceeds limit".into());
    }
    let mut b = Vec::new();
    f.take((cap + 1) as u64)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() > cap {
        return Err("metadata file exceeds limit".into());
    }
    Ok(b)
}
fn run(args: Vec<String>) -> R<i32> {
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return Ok(0);
    }
    if args == ["--version"] {
        println!("archive-intake {} Stable", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    let cmd = &args[0];
    if cmd == "stages" {
        if args.len() != 3 || args[1] != "--parent" {
            return Err("stages requires --parent PATH".into());
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&stage::inspect_parent(Path::new(&args[2]))?).unwrap()
        );
        return Ok(0);
    }
    if matches!(cmd.as_str(), "verify" | "summary") {
        if args.len() != 3 || args[1] != "--receipt" {
            return Err("verify/summary requires --receipt PATH".into());
        }
        let p = Path::new(&args[2]);
        let v = if cmd == "verify" {
            receipt::verify(p)?
        } else {
            receipt::verify(p)?;
            receipt::share(p)?
        };
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return Ok(0);
    }
    if cmd != "preview" && cmd != "receive" {
        return Err("expected preview, receive, verify, summary or stages".into());
    }
    let mut it = args[1..].iter();
    let mut need = vec![];
    let mut paths = vec![];
    let mut maps = vec![];
    let mut dest = None;
    let mut confirm = None;
    let mut private_parent = false;
    let mut machine = false;
    let mut pp = None;
    let mut date = None;
    let mut previous = None;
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
                    || need
                        .iter()
                        .any(|x: &String| x.to_lowercase() == n.to_lowercase())
                {
                    return Err("unsupported, reserved or repeated checklist basename".into());
                }
                need.push(n.clone())
            }
            "--out" if dest.is_none() => dest = Some(it.next().ok_or("missing destination")?),
            "--confirm" if confirm.is_none() => {
                confirm = Some(it.next().ok_or("missing confirmation token")?)
            }
            "--profile" if pp.is_none() => pp = Some(it.next().ok_or("missing profile")?),
            "--date" if date.is_none() => date = Some(it.next().ok_or("missing date")?),
            "--previous" if previous.is_none() => {
                previous = Some(it.next().ok_or("missing receipt")?)
            }
            "--map" => {
                let id = it.next().ok_or("missing role ID")?;
                let p = it.next().ok_or("missing role ZIP path")?;
                maps.push((id.clone(), p.clone()));
            }
            "--trusted-private-parent" if !private_parent => private_parent = true,
            "--json" => machine = true,
            _ => return Err("unexpected argument; put automatic ZIP paths after --".into()),
        }
    }
    if cmd == "preview" && (dest.is_some() || confirm.is_some() || private_parent)
        || cmd == "receive" && (dest.is_none() || confirm.is_none() || !private_parent)
    {
        return Err("preview writes nothing; receive requires --out, --confirm and explicit --trusted-private-parent".into());
    }
    let profile = if let Some(p) = pp {
        if !need.is_empty() {
            return Err("cannot mix --profile and --require".into());
        }
        if paths.len() + maps.len() > 64 {
            return Err("profile input quota: maximum 64 ZIPs".into());
        }
        Some(profile::load(
            Path::new(p),
            date.ok_or("profile requires explicit date")?,
        )?)
    } else {
        if need.is_empty()
            || need.len() > 32
            || paths.is_empty()
            || paths.len() > 16
            || !maps.is_empty()
            || date.is_some()
        {
            return Err(
                "require 1–32 checklist names and 1–16 ZIP paths; profiles use --profile/--date"
                    .into(),
            );
        }
        None
    };
    let rules = profile::legacy(&need);
    let (assign, issues, roster_ok) = if let Some(p) = &profile {
        profile::assign(p, &maps, &paths)
    } else {
        (
            paths
                .iter()
                .map(|p| profile::Assignment {
                    path: p.clone(),
                    role: None,
                })
                .collect(),
            vec![],
            true,
        )
    };
    let (mut items, integrity) = intake::collect(&assign, profile.as_ref(), &rules);
    let mut ready = integrity && roster_ok;
    let rows: Vec<_> = items.iter().map(|a| &a.row).collect();
    let mut report = json!({"schema":2,"ready":ready,"required":need,"sources":rows,"roster_issues":issues,"tool_version":env!("CARGO_PKG_VERSION")});
    if let Some(p) = &profile {
        report["profile"] = json!({"name":p.name,"sha256":p.digest,"date":p.date,"expected_roles":p.roles.iter().map(|r|&r.id).collect::<Vec<_>>()})
    }
    if let Some(p) = previous {
        let (prev, d) = receipt::load(Path::new(p))?;
        if ready {
            let current = json!({"preview":report});
            report["comparison"] = receipt::compare(&prev, &current)?;
            report["previous_receipt_sha256"] = json!(d);
        }
    }
    // Forecast token binds all meaningful choices and metadata, not a signature.
    ready = ready && report["ready"] == true;
    let token = sha(&serde_json::to_vec(&report).unwrap());
    report["preview_token"] = if ready { json!(token) } else { Value::Null };
    if cmd == "preview" || !ready {
        if machine {
            println!("{}", serde_json::to_string_pretty(&report).unwrap())
        } else {
            for issue in report["roster_issues"].as_array().into_iter().flatten() {
                println!("ROSTER {}", issue)
            }
            for a in &items {
                let r = &a.row;
                println!(
                    "[{}] {} {}: {}",
                    r["source_index"],
                    r["source_name"],
                    r["role"].as_str().unwrap_or(""),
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
                for k in ["missing", "ambiguous", "optional_absent"] {
                    if r["checklist"][k].as_array().is_some_and(|v| !v.is_empty()) {
                        println!("    {k}: {}", r["checklist"][k])
                    }
                }
            }
            if ready {
                println!(
                    "Preview token: {token}\nNothing written. Repeat checklist, inputs and receipt options with receive --out NEW --confirm TOKEN --trusted-private-parent."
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
    intake::receive(
        Path::new(dest.ok_or("missing destination")?),
        &mut items,
        &report,
    )?;
    if machine {
        println!(
            "{}",
            json!({"received":true,"token":token,"sources":items.len()})
        )
    } else {
        println!(
            "Received {} source(s); verified new destination and receipt.",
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
        Ok(c) => std::process::exit(c),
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
