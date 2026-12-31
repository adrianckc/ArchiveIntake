use crate::{
    MIB, R,
    check::Format,
    ext, le16, le32, nested_magic, nested_name, origin,
    profile::{Assignment, Profile, Rule},
    safe_component, validate_fs_path,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use zip::{CompressionMethod, ZipArchive};
pub const HUGE: usize = 1024 * MIB;
#[derive(Clone, Copy)]
pub struct Limits {
    archive: usize,
    member: usize,
    expand: usize,
    batch: usize,
    entries: usize,
}
pub const LEGACY: Limits = Limits {
    archive: 32 * MIB,
    member: 8 * MIB,
    expand: 64 * MIB,
    batch: 128 * MIB,
    entries: 512,
};
pub const PROFILE: Limits = Limits {
    archive: 256 * MIB,
    member: 64 * MIB,
    expand: 256 * MIB,
    batch: HUGE,
    entries: 1024,
};
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn regular(p: &Path) -> R<File> {
    // Refuse special inputs before any blocking open. User-private stable parent required.
    if !fs::symlink_metadata(p)
        .map_err(|e| e.to_string())?
        .is_file()
    {
        return Err("not a regular file".into());
    }
    let mut open = OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        open.share_mode(1).custom_flags(0x00200000);
    }
    let f = open.open(p).map_err(|e| e.to_string())?;
    let m = f.metadata().map_err(|e| e.to_string())?;
    if !m.is_file() {
        return Err("not a regular file".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err("reparse point refused".into());
        }
    }
    Ok(f)
}
fn file_digest(f: &mut File, cap: usize) -> R<(usize, String)> {
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > cap as u64 {
        return Err("source exceeds byte quota".into());
    }
    let mut h = Sha256::new();
    let mut total = 0;
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        total += n;
        if total > cap {
            return Err("source exceeds byte quota".into());
        }
        h.update(&buf[..n]);
    }
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    Ok((total, hex(&h.finalize())))
}
pub fn fingerprint(p: &Path, cap: usize) -> R<(usize, String)> {
    let path = validate_fs_path(p, false)?;
    file_digest(&mut regular(&path)?, cap)
}
fn guard<F: Read + Seek>(f: &mut F, lim: Limits, budget: &mut usize) -> R<()> {
    let len = usize::try_from(f.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?)
        .map_err(|_| "oversized ZIP")?;
    if len < 22 || len > lim.archive {
        return Err("not an ordinary ZIP32 archive or source exceeds quota".into());
    }
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut first = [0; 4];
    f.read_exact(&mut first).map_err(|e| e.to_string())?;
    let t = len.min(65557);
    let mut tail = vec![0; t];
    f.seek(SeekFrom::Start((len - t) as u64))
        .map_err(|e| e.to_string())?;
    f.read_exact(&mut tail).map_err(|e| e.to_string())?;
    let e = (0..=t - 22)
        .rev()
        .find(|&i| &tail[i..i + 4] == b"PK\x05\x06" && i + 22 + le16(&tail, i + 20) == t)
        .ok_or("ZIP32 end record missing/trailing data")?;
    let n = le16(&tail, e + 10);
    let off = le32(&tail, e + 16);
    let size = le32(&tail, e + 12);
    if n == 0
        || n > lim.entries
        || n > *budget
        || size > 2 * MIB
        || le16(&tail, e + 4) != 0
        || le16(&tail, e + 6) != 0
        || le16(&tail, e + 8) != n
        || off.checked_add(size) != Some(len - t + e)
        || &first != b"PK\x03\x04"
    {
        return Err("unsupported ZIP structure or central-directory quota".into());
    }
    *budget -= n;
    let mut central = vec![0; size];
    f.seek(SeekFrom::Start(off as u64))
        .map_err(|e| e.to_string())?;
    f.read_exact(&mut central).map_err(|e| e.to_string())?;
    let mut i = 0;
    for _ in 0..n {
        if size - i < 46 || &central[i..i + 4] != b"PK\x01\x02" {
            return Err("invalid ZIP directory".into());
        }
        let nl = le16(&central, i + 28);
        let end = i + 46 + nl + le16(&central, i + 30) + le16(&central, i + 32);
        if nl == 0
            || nl > 480
            || end > size
            || le16(&central, i + 34) != 0
            || le32(&central, i + 42) >= off
            || le16(&central, i + 8) & !0x080e != 0
        {
            return Err("unsupported, encrypted or malformed entry".into());
        }
        i = end;
    }
    if i != size {
        return Err("directory length/count mismatch".into());
    }
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    Ok(())
}
#[derive(Clone)]
pub struct Pick {
    pub index: usize,
    pub member: String,
    pub name: String,
    pub key: String,
    pub bytes: usize,
    pub digest: String,
}
pub struct Archive {
    pub row: Value,
    pub picks: Vec<Pick>,
    pub file: Option<File>,
    pub path: Option<PathBuf>,
    pub zone: Option<u8>,
}
fn inspect<F: Read + Seek>(
    f: &mut F,
    rules: &[Rule],
    lim: Limits,
    budget: &mut usize,
    entries: &mut usize,
) -> R<(Value, Vec<Pick>)> {
    guard(f, lim, entries)?;
    let mut zip = ZipArchive::new(f).map_err(|_| "invalid ZIP directory")?;
    if zip.has_duplicate_names() {
        return Err("duplicate member path".into());
    }
    zip.validate_header_consistency()
        .map_err(|_| "inconsistent local/central headers or overlapping entries")?;
    let mut records = Vec::new();
    let mut picks = vec![];
    let mut counts = BTreeMap::new();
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
        let mode = m.unix_mode().unwrap_or(0) & 0o170000;
        if !norm.split('/').all(safe_component)
            || name.len() > 480
            || !names.insert(norm.to_lowercase())
        {
            return Err("unsafe or repeated member path".into());
        }
        if m.is_symlink()
            || m.external_attributes() & 0x400 != 0
            || !matches!(mode, 0 | 0o040000 | 0o100000)
            || mode == 0o040000 && !dir
            || mode == 0o100000 && dir
            || m.encrypted()
            || !matches!(
                m.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err("link, special, encrypted or unsupported entry".into());
        }
        let n = usize::try_from(m.size()).map_err(|_| "oversized member")?;
        if n > lim.member
            || dir && n != 0
            || m.size() > m.compressed_size().saturating_mul(200)
            || expanded + n > lim.expand
            || n > *budget
        {
            return Err("member, expansion ratio or batch quota exceeded".into());
        }
        let base = norm.rsplit('/').next().ok_or("missing name")?;
        if !dir && nested_name(base) {
            return Err("nested archive/container not supported".into());
        }
        let selected = if dir {
            None
        } else {
            rules.iter().position(|r| r.name.eq_ignore_ascii_case(base))
        };
        let mut format = selected.map(|k| Format::new(&rules[k]));
        let mut prefix = Vec::new();
        let mut total = 0;
        let mut h = Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            let got = m
                .read(&mut buf)
                .map_err(|_| "failed to verify ZIP data/CRC")?;
            if got == 0 {
                break;
            }
            total += got;
            if total > n {
                return Err("declared size mismatch".into());
            }
            let rem = 262 - prefix.len();
            prefix.extend_from_slice(&buf[..got.min(rem)]);
            h.update(&buf[..got]);
            if let Some(v) = &mut format {
                v.push(&buf[..got])?
            }
        }
        if total != n {
            return Err("declared size mismatch".into());
        }
        *budget -= n;
        expanded += n;
        if dir {
            continue;
        }
        if nested_magic(&prefix) {
            return Err("nested archive/container signature".into());
        }
        let digest = hex(&h.finalize());
        let mut row = json!({"path":name,"bytes":n,"sha256":digest,"selected":selected.is_some()});
        if let Some(k) = selected {
            let r = &rules[k];
            if let Some(v) = format.expect("selected format").finish()? {
                row["validation"] = v
            }
            row["logical_report"] = json!(r.key);
            *counts.entry(k).or_insert(0usize) += 1;
            picks.push(Pick {
                index: i,
                member: name,
                name: r.name.clone(),
                key: r.key.clone(),
                bytes: n,
                digest,
            });
        }
        records.push(row)
    }
    let missing: Vec<_> = rules
        .iter()
        .enumerate()
        .filter(|(i, r)| r.required && !counts.contains_key(i))
        .map(|(_, r)| &r.name)
        .collect();
    let absent: Vec<_> = rules
        .iter()
        .enumerate()
        .filter(|(i, r)| !r.required && !counts.contains_key(i))
        .map(|(_, r)| &r.name)
        .collect();
    let ambiguous: Vec<_> = rules
        .iter()
        .enumerate()
        .filter(|(i, _)| counts.get(i).copied().unwrap_or(0) > 1)
        .map(|(_, r)| &r.name)
        .collect();
    Ok((
        json!({"ready":missing.is_empty()&&ambiguous.is_empty(),"missing":missing,"ambiguous":ambiguous,"optional_absent":absent,"members":records}),
        picks,
    ))
}
pub fn collect(
    inputs: &[Assignment],
    profile: Option<&Profile>,
    legacy: &[Rule],
) -> (Vec<Archive>, bool) {
    let limit = if profile.is_some() { PROFILE } else { LEGACY };
    let mut out = Vec::new();
    let mut input_budget = limit.batch;
    let mut output_budget = limit.batch;
    let mut entry_budget = 8192;
    let mut seen = BTreeSet::new();
    let mut ready = true;
    for (i, assignment) in inputs.iter().enumerate() {
        let mut row = json!({"source_index":i+1,"source_name":Path::new(&assignment.path).file_name().and_then(|n|n.to_str()).unwrap_or("(invalid)")});
        let mut picks = vec![];
        let mut file = None;
        let mut path = None;
        let mut zone = None;
        let r = (|| -> R<()> {
            let rules = if let Some(prof) = profile {
                let role = assignment.role.ok_or("role assignment unresolved")?;
                row["role"] = json!(prof.roles[role].id);
                &prof.roles[role].files[..]
            } else {
                legacy
            };
            let p = validate_fs_path(Path::new(&assignment.path), false)?;
            if ext(&assignment.path) != "zip" {
                return Err("only ZIP inputs accepted".into());
            }
            let mut f = regular(&p)?;
            let (n, d) = file_digest(&mut f, input_budget.min(limit.archive))?;
            input_budget -= n;
            row["source_sha256"] = json!(d);
            row["source_bytes"] = json!(n);
            if !seen.insert(d.clone()) {
                return Err("same source content supplied twice".into());
            }
            let z = origin::read(&p)?;
            row["windows_zone_id"] = json!(z);
            let (report, selected) =
                inspect(&mut f, rules, limit, &mut output_budget, &mut entry_budget)?;
            if file_digest(&mut f, n)? != (n, d) || origin::read(&p)? != z {
                return Err("source changed during preview".into());
            }
            row["checklist"] = report;
            picks = selected;
            file = Some(f);
            path = Some(p);
            zone = z;
            Ok(())
        })();
        if let Err(e) = r {
            row["error"] = json!(e)
        }
        if row["checklist"]["ready"] != true {
            ready = false;
            picks.clear();
            file = None
        }
        out.push(Archive {
            row,
            picks,
            file,
            path,
            zone,
        })
    }
    (out, ready)
}
fn write_new(path: &Path, data: &[u8]) -> R<()> {
    validate_fs_path(path, true)?;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create output: {e}"))?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn write_pick(path: &Path, m: &mut impl Read, pick: &Pick, zone: Option<u8>) -> R<()> {
    validate_fs_path(path, true)?;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    // Never persist selected bytes to a marked delivery's output until mark is established.
    origin::preserve(path, zone)?;
    let mut total = 0;
    let mut h = Sha256::new();
    let mut b = [0u8; 65536];
    loop {
        let n = m.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        total += n;
        if total > pick.bytes {
            return Err("source member changed after preview".into());
        }
        h.update(&b[..n]);
        f.write_all(&b[..n]).map_err(|e| e.to_string())?
    }
    if total != pick.bytes || hex(&h.finalize()) != pick.digest {
        return Err("source member digest mismatch".into());
    }
    f.sync_all().map_err(|e| e.to_string())?;
    drop(f);
    if fingerprint(path, pick.bytes)? != (pick.bytes, pick.digest.clone())
        || origin::read(path)? != zone
    {
        return Err("output readback or origin mark mismatch".into());
    }
    Ok(())
}
#[cfg(windows)]
fn lock_path_dirs(p: &Path) -> R<Vec<File>> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::path::Component;
    let mut locks = Vec::new();
    let mut cur = PathBuf::new();
    for c in p.components() {
        cur.push(c);
        if matches!(c, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        // Metadata-only handle, no delete sharing: hold stable parent directories.
        let f = OpenOptions::new()
            .access_mode(0)
            .share_mode(3)
            .custom_flags(0x02200000)
            .open(&cur)
            .map_err(|e| format!("cannot hold destination directory: {e}"))?;
        let m = f.metadata().map_err(|e| e.to_string())?;
        if !m.is_dir() || m.file_attributes() & 0x400 != 0 {
            return Err("destination directory reparse or type changed".into());
        }
        locks.push(f)
    }
    Ok(locks)
}
#[cfg(not(windows))]
fn lock_path_dirs(_: &Path) -> R<Vec<File>> {
    Ok(vec![])
}
#[cfg(windows)]
fn commit_dir(from: &Path, to: &Path) -> R<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    let wide = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    // Same-volume no-replace: flag 8 is write-through only, never COPY_ALLOWED/REPLACE_EXISTING.
    let (a, b) = (wide(from), wide(to));
    let ok = unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 8) };
    if ok == 0 {
        return Err(format!(
            "no-replace publish failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
#[cfg(target_os = "linux")]
fn commit_dir(from: &Path, to: &Path) -> R<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    unsafe extern "C" {
        fn renameat2(
            olddirfd: i32,
            oldpath: *const std::ffi::c_char,
            newdirfd: i32,
            newpath: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    let a = CString::new(from.as_os_str().as_bytes()).map_err(|_| "invalid path")?;
    let b = CString::new(to.as_os_str().as_bytes()).map_err(|_| "invalid path")?;
    let rc = unsafe { renameat2(-100, a.as_ptr(), -100, b.as_ptr(), 1) };
    if rc != 0 {
        return Err(format!(
            "no-replace publish failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
#[cfg(not(any(windows, target_os = "linux")))]
fn commit_dir(_: &Path, _: &Path) -> R<()> {
    Err("no-replace commit supported only on Windows/Linux".into())
}
pub fn receive(dest: &Path, items: &mut [Archive], report: &Value) -> R<()> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let target = validate_fs_path(dest, true)?;
    if target
        .file_name()
        .and_then(|n| n.to_str())
        .is_none_or(crate::stage::reserved)
    {
        return Err("reserved destination".into());
    }
    if fs::symlink_metadata(&target).is_ok() {
        return Err("new destination required".into());
    }
    let base = target.parent().ok_or("destination requires parent")?;
    if base.parent().is_none() {
        return Err("receiving parent must be a trusted private non-root local directory".into());
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        unsafe extern "C" {
            fn geteuid() -> u32;
        }
        let m = fs::symlink_metadata(base).map_err(|e| e.to_string())?;
        if !m.is_dir() || m.uid() != unsafe { geteuid() } || m.mode() & 0o022 != 0 {
            return Err(
                "receiving parent must be owned by this Linux user and not group/world writable"
                    .into(),
            );
        }
    }
    let _parent_locks = lock_path_dirs(base)?;
    let stage = base.join(format!(
        "{}{}-{}",
        crate::stage::PREFIX,
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    validate_fs_path(&stage, true)?;
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut b = fs::DirBuilder::new();
        b.mode(0o700);
        b
    };
    #[cfg(not(unix))]
    let builder = fs::DirBuilder::new();
    builder.create(&stage).map_err(|e| e.to_string())?;
    let tx = json!({"schema":1,"stage_id":stage.file_name().and_then(|n|n.to_str()).ok_or("invalid stage name")?,"destination_basename":target.file_name().and_then(|n|n.to_str()).ok_or("invalid destination")?,"private_parent_acknowledged":true});
    crate::stage::validate_transaction(&tx)?;
    let r = (|| -> R<()> {
        let stage_locks = lock_path_dirs(&stage)?;
        write_new(
            &stage.join("INCOMPLETE"),
            b"Uncommitted batch. Do not use these files.",
        )?;
        write_new(
            &stage.join(crate::stage::TX),
            &serde_json::to_vec_pretty(&tx).unwrap(),
        )?;
        let mut receipts = vec![];
        for (i, src) in items.iter_mut().enumerate() {
            let f = src.file.as_mut().ok_or("source handle missing")?;
            let p = src.path.as_ref().ok_or("source path missing")?;
            if origin::read(p)? != src.zone {
                return Err("Windows origin changed after preview".into());
            }
            let dname = format!("source-{:03}", i + 1);
            let dir = stage.join(&dname);
            validate_fs_path(&dir, true)?;
            fs::create_dir(&dir).map_err(|e| e.to_string())?;
            f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            let mut outputs = vec![];
            {
                let mut z = ZipArchive::new(&mut *f).map_err(|_| "source no longer readable")?;
                for pick in &src.picks {
                    let mut m = z
                        .by_index(pick.index)
                        .map_err(|_| "source member missing")?;
                    if m.name_raw() != pick.member.as_bytes() {
                        return Err("source member changed".into());
                    }
                    write_pick(&dir.join(&pick.name), &mut m, pick, src.zone)?;
                    let mut row = json!({"output":format!("{dname}/{}",pick.name),"sha256":pick.digest,"bytes":pick.bytes});
                    if src.row.get("role").is_some() {
                        row["logical_report"] = json!(pick.key)
                    }
                    outputs.push(row)
                }
            }
            let (n, d) = file_digest(
                f,
                src.row["source_bytes"].as_u64().ok_or("source size")? as usize,
            )?;
            if src.row["source_bytes"] != n
                || src.row["source_sha256"] != d
                || origin::read(p)? != src.zone
            {
                return Err("source altered while receiving".into());
            }
            let rec = json!({"source":src.row,"outputs":outputs});
            write_new(
                &dir.join("_archive-intake-receipt.json"),
                &serde_json::to_vec_pretty(&rec).unwrap(),
            )?;
            receipts.push(rec);
        }
        write_new(&stage.join("receipt.json"),&serde_json::to_vec_pretty(&json!({"schema":3,"tool_version":env!("CARGO_PKG_VERSION"),"transaction":tx,"preview":report,"sources":receipts})).unwrap())?;
        validate_fs_path(&stage, false)?;
        validate_fs_path(&target, true)?;
        fs::remove_file(stage.join("INCOMPLETE")).map_err(|e| e.to_string())?;
        for src in items.iter() {
            if origin::read(src.path.as_ref().ok_or("source path missing")?)? != src.zone {
                return Err("source origin changed before final commit".into());
            }
        }
        drop(stage_locks);
        commit_dir(&stage, &target)
    })();
    if let Err(e) = r {
        return Err(format!(
            "{e}; batch uncommitted, review staging folder {}",
            stage.display()
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        assert_eq!(LEGACY.member, 8 * MIB);
        assert_eq!(PROFILE.batch, HUGE)
    }
    #[test]
    fn bounded_digest() {
        assert!(crate::sha(b"").len() == 64);
    }
}
#[cfg(test)]
mod mutation_tests {
    use super::*;
    #[test]
    fn bounded_mutated_zip_corpus() {
        use std::io::Cursor;
        let seed = include_bytes!("../examples/fixtures/north.zip");
        let rules = crate::profile::legacy(&["report.csv".into()]);
        let mut state = 0x7265636569707431u64;
        let mut rand = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut accepted = 0usize;
        let mut rejected = 0usize;
        for k in 0..100_000 {
            let mut v = seed.to_vec();
            match k % 5 {
                0 => {
                    for _ in 0..1 + rand() % 4 {
                        let i = rand() as usize % v.len();
                        v[i] ^= (rand() as u8) | 1;
                    }
                }
                1 => v.truncate(rand() as usize % v.len()),
                2 => {
                    for _ in 0..rand() % 32 {
                        v.push(rand() as u8)
                    }
                }
                3 => {
                    let i = rand() as usize % v.len();
                    let len = (rand() as usize % (v.len() - i)).min(32);
                    for b in &mut v[i..i + len] {
                        *b = rand() as u8
                    }
                }
                _ => {
                    if rand() % 2 == 0 {
                        v.clear();
                        for _ in 0..rand() % 256 {
                            v.push(rand() as u8)
                        }
                    }
                }
            }
            let mut budget = 2 * MIB;
            let mut entries = 512;
            match inspect(
                &mut Cursor::new(v),
                &rules,
                LEGACY,
                &mut budget,
                &mut entries,
            ) {
                Ok((row, picks)) => {
                    accepted += 1;
                    assert!(row["members"].as_array().unwrap().len() <= 512);
                    assert!(
                        picks
                            .iter()
                            .all(|p| safe_component(&p.name) && p.bytes <= 2 * MIB)
                    );
                }
                Err(_) => rejected += 1,
            }
        }
        assert_eq!(accepted + rejected, 100_000);
        assert!(accepted > 0);
        assert!(rejected > 0);
        println!(
            "bounded mutated ZIP inputs: {accepted} parse results, {rejected} refused; no panic"
        );
    }
}
