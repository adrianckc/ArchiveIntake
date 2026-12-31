//! Receipts are local records, never sender signatures. Treat external JSON as untrusted.
use crate::{R, intake, origin, read_small, safe_component, sha, validate_fs_path};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
pub const MAX_RECEIPT: usize = 32 * 1024 * 1024;
fn array<'a>(v: &'a Value, k: &str, cap: usize) -> R<&'a [Value]> {
    v.get(k)
        .and_then(Value::as_array)
        .filter(|a| a.len() <= cap)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("invalid receipt array: {k}"))
}
fn digest(s: &Value) -> R<&str> {
    s.as_str()
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("invalid SHA-256 in receipt".into())
}
pub fn load(p: &Path) -> R<(Value, String)> {
    let b = read_small(p, MAX_RECEIPT)?;
    let v: Value = crate::jsoncheck::parse(&b)?;
    if v["schema"] != 1 && v["schema"] != 2 && v["schema"] != 3 {
        return Err("unsupported receipt schema".into());
    }
    if v["preview"]["ready"] != true {
        return Err("receipt batch was not ready".into());
    }
    Ok((v, sha(&b)))
}
pub fn compare(previous: &Value, current: &Value) -> R<Value> {
    // Compare logical profile role/report IDs; legacy receipts have no explicit role,
    // so use their source filename as a hint only. Never silently treat positional IDs as a supplier.
    fn index(r: &Value, is_receipt: bool) -> R<BTreeMap<(String, String), String>> {
        let mut out = BTreeMap::new();
        let rows = if is_receipt {
            array(r, "sources", 64)?
        } else {
            array(&r["preview"], "sources", 64)?
        };
        for row in rows {
            let src = if is_receipt { &row["source"] } else { row };
            let supplier = src["role"]
                .as_str()
                .or_else(|| src["source_name"].as_str())
                .ok_or("receipt lacks source identity")?;
            if supplier.len() > 160 || supplier.chars().any(char::is_control) {
                return Err("invalid receipt source identity".into());
            }
            for m in array(&src["checklist"], "members", 1024)? {
                if m["selected"] == true {
                    let raw = m["logical_report"]
                        .as_str()
                        .or_else(|| m["path"].as_str().and_then(|s| s.rsplit('/').next()))
                        .filter(|s| {
                            !s.is_empty() && s.len() <= 120 && !s.chars().any(char::is_control)
                        })
                        .ok_or("invalid selected report identity")?;
                    let id = (supplier.to_ascii_lowercase(), raw.to_ascii_lowercase());
                    if out
                        .insert(id, digest(&m["sha256"])?.to_ascii_lowercase())
                        .is_some()
                    {
                        return Err("ambiguous receipt comparison identity".into());
                    }
                }
            }
        }
        Ok(out)
    }
    let a = index(previous, true)?;
    let b = index(current, false)?;
    let keys: BTreeSet<_> = a.keys().chain(b.keys()).collect();
    let rows:Vec<_>=keys.into_iter().map(|k|json!({"role_or_source_name":k.0,"logical_report":k.1,"state":match(a.get(k),b.get(k)){(Some(x),Some(y)) if x==y=>"same_bytes",(Some(_),Some(_))=>"changed_bytes",(Some(_),None)=>"not_in_current",(None,Some(_))=>"new",_=>unreachable!()}})).collect();
    Ok(
        json!({"rows":rows,"profile_digest_matches":previous["preview"]["profile"]["sha256"].is_string()&&previous["preview"]["profile"]["sha256"]==current["preview"]["profile"]["sha256"],"scope":"source role + logical report (legacy: source filename hint); caller-selected baseline, not proof of freshness"}),
    )
}
pub fn verify(p: &Path) -> R<Value> {
    let p = validate_fs_path(p, false)?;
    if p.file_name().and_then(|n| n.to_str()) != Some("receipt.json") {
        return Err("select batch receipt.json".into());
    }
    let root = p.parent().ok_or("receipt requires folder")?;
    if root
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(crate::stage::reserved)
        || fs::symlink_metadata(root.join("INCOMPLETE")).is_ok()
    {
        return Err("uncommitted or incomplete receipt".into());
    }
    let (rec, receipt_sha) = load(&p)?;
    let sources = array(&rec, "sources", 64)?;
    let previews = array(&rec["preview"], "sources", 64)?;
    if sources.is_empty() || sources.len() != previews.len() {
        return Err("source count mismatch".into());
    }
    let mut root_names = BTreeSet::from(["receipt.json".to_string()]);
    if rec["schema"] == 3 {
        let t = crate::jsoncheck::parse(&read_small(&root.join(crate::stage::TX), 4096)?)?;
        crate::stage::validate_transaction(&t)?;
        if rec["transaction"] != t {
            return Err("transaction record mismatch".into());
        }
        root_names.insert(crate::stage::TX.into());
    }
    let mut budget = intake::HUGE;
    let mut output_count = 0;
    for (i, s) in sources.iter().enumerate() {
        let dname = format!("source-{:03}", i + 1);
        root_names.insert(dname.clone());
        let dir = validate_fs_path(&root.join(&dname), false)?;
        if s["source"] != previews[i]
            || s["source"]["checklist"]["ready"] != true
            || s["source"]["source_index"] != i + 1
        {
            return Err("source receipt preview mismatch".into());
        }
        let local = read_small(&dir.join("_archive-intake-receipt.json"), MAX_RECEIPT)?;
        if crate::jsoncheck::parse(&local)? != *s {
            return Err("per-source receipt mismatch".into());
        }
        let mut names = BTreeSet::from(["_archive-intake-receipt.json".to_string()]);
        let mut expected = BTreeMap::new();
        for member in array(&s["source"]["checklist"], "members", 1024)? {
            if member["selected"] == true {
                let base = member["path"]
                    .as_str()
                    .and_then(|x| x.rsplit('/').next())
                    .filter(|s| safe_component(s))
                    .ok_or("invalid selected member")?;
                if expected
                    .insert(
                        base.to_ascii_lowercase(),
                        (
                            digest(&member["sha256"])?,
                            member["bytes"].as_u64().ok_or("invalid member size")?,
                        ),
                    )
                    .is_some()
                {
                    return Err("ambiguous member receipt".into());
                }
            }
        }
        for o in array(s, "outputs", 32)? {
            let path = o["output"].as_str().ok_or("invalid output path")?;
            let prefix = format!("{dname}/");
            let name = path
                .strip_prefix(&prefix)
                .filter(|n| {
                    safe_component(n) && !n.eq_ignore_ascii_case("_archive-intake-receipt.json")
                })
                .ok_or("receipt output path outside generated folder")?;
            let n = o["bytes"]
                .as_u64()
                .filter(|x| *x <= 64 * 1048576)
                .ok_or("invalid receipt size")? as usize;
            let dh = digest(&o["sha256"])?;
            let exp = expected
                .remove(&name.to_ascii_lowercase())
                .ok_or("receipt contains unexpected or repeated output")?;
            if exp != (dh, n as u64) || n > budget || !names.insert(name.into()) {
                return Err("receipt output does not match selected member".into());
            }
            budget -= n;
            let dest = dir.join(name);
            if intake::fingerprint(&dest, n)? != (n, dh.to_ascii_lowercase()) {
                return Err("received file size or digest mismatch".into());
            }
            if rec["schema"] == 2 || rec["schema"] == 3 {
                let v = s["source"]
                    .get("windows_zone_id")
                    .ok_or("origin mark record missing")?;
                let z = if v.is_null() {
                    None
                } else {
                    Some(
                        v.as_u64()
                            .filter(|z| *z <= 4)
                            .ok_or("invalid origin mark record")? as u8,
                    )
                };
                if cfg!(windows) && origin::read(&dest)? != z {
                    return Err("received origin mark mismatch".into());
                }
            }
            output_count += 1;
        }
        if !expected.is_empty() {
            return Err("missing selected output".into());
        }
        let actual = listing(&dir)?;
        if actual != names {
            return Err("unexpected or missing file in source folder".into());
        }
    }
    if listing(root)? != root_names {
        return Err("unexpected or missing file in batch folder".into());
    }
    Ok(
        json!({"verified":true,"schema":rec["schema"],"source_count":sources.len(),"output_count":output_count,"receipt_sha256":receipt_sha,"windows_origin_checked":cfg!(windows)&&(rec["schema"]==2||rec["schema"]==3),"scope":"local receipt and bytes internally agree; no sender authenticity or independent trusted signature"}),
    )
}
fn listing(p: &Path) -> R<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for e in fs::read_dir(p).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let n = e
            .file_name()
            .into_string()
            .map_err(|_| "non-UTF8 extra path")?;
        if !safe_component(&n) {
            return Err("unsafe name in receipt directory".into());
        }
        validate_fs_path(&e.path(), false)?;
        names.insert(n);
    }
    Ok(names)
}
pub fn share(p: &Path) -> R<Value> {
    // Do not echo any user-controlled strings, paths, dates, names or hashes.
    let (r, _) = load(p)?;
    let a = array(&r, "sources", 64)?;
    let mut files = 0;
    let mut bytes = 0u64;
    for s in a {
        for o in array(s, "outputs", 32)? {
            let n = o["bytes"]
                .as_u64()
                .filter(|x| *x <= 64 * 1048576)
                .ok_or("invalid receipt output size")?;
            bytes = bytes.checked_add(n).ok_or("receipt overflow")?;
            files += 1;
        }
    }
    Ok(
        json!({"schema":1,"kind":"privacy-reduced receipt summary (locally verified, not sender attestation)","source_count":a.len(),"received_file_count":files,"total_bytes":bytes}),
    )
}
