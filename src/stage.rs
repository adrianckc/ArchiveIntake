//! Read-only interrupted-stage discovery. Never resumes, deletes or promotes stages.
use crate::{R, jsoncheck, read_small, safe_component, validate_fs_path};
use serde_json::{Value, json};
use std::{fs, path::Path};
pub const PREFIX: &str = ".archive-intake-stage-";
pub const TX: &str = "transaction.json";
pub fn reserved(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with(PREFIX)
}
pub fn valid_id(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .and_then(|s| s.split_once('-'))
        .is_some_and(|(a, b)| {
            !a.is_empty()
                && a.len() <= 10
                && !b.is_empty()
                && b.len() <= 30
                && a.bytes().all(|b| b.is_ascii_digit())
                && b.bytes().all(|b| b.is_ascii_digit())
        })
}
pub fn validate_transaction(data: &Value) -> R<()> {
    let v = data.as_object().ok_or("invalid transaction record")?;
    if v.len() != 4
        || v.get("schema") != Some(&json!(1))
        || v.get("private_parent_acknowledged") != Some(&Value::Bool(true))
        || !data["stage_id"].as_str().is_some_and(valid_id)
        || !data["destination_basename"]
            .as_str()
            .is_some_and(|s| safe_component(s) && !reserved(s))
    {
        return Err("invalid transaction metadata".into());
    }
    Ok(())
}
fn known_regular(p: &Path) -> bool {
    validate_fs_path(p, false)
        .ok()
        .and_then(|p| fs::symlink_metadata(p).ok())
        .is_some_and(|m| m.is_file())
}
pub fn inspect_parent(parent: &Path) -> R<Value> {
    let root = validate_fs_path(parent, false)?;
    if !root.is_dir() || root.parent().is_none() {
        return Err("select an existing non-root local receiving parent".into());
    }
    let mut rows = vec![];
    let mut truncated = false;
    for (i, e) in fs::read_dir(&root).map_err(|e| e.to_string())?.enumerate() {
        if i >= 10000 || rows.len() >= 256 {
            truncated = true;
            break;
        }
        let e = e.map_err(|e| e.to_string())?;
        let n = e.file_name().to_string_lossy().into_owned();
        if !reserved(&n) {
            continue;
        }
        if !valid_id(&n) {
            rows.push(json!({"stage_name":n,"state":"reserved_lookalike_not_inspected"}));
            continue;
        }
        let p = e.path();
        if validate_fs_path(&p, false).is_err()
            || !fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir())
        {
            rows.push(json!({"stage_name":n,"state":"unsafe_stage_path_not_inspected"}));
            continue;
        }
        let transaction = read_small(&p.join(TX), 4096)
            .ok()
            .and_then(|b| jsoncheck::parse(&b).ok())
            .filter(|v| validate_transaction(v).is_ok() && v["stage_id"] == n);
        let state = if transaction.is_none() {
            "unconfirmed_stage"
        } else if known_regular(&p.join("receipt.json")) {
            "receipt_present_not_committed"
        } else {
            "incomplete_stage"
        };
        rows.push(json!({"stage_name":n,"state":state,"destination_basename":transaction.as_ref().map(|v|&v["destination_basename"]),
      "incomplete_marker_present":known_regular(&p.join("INCOMPLETE"))}));
    }
    rows.sort_by(|a, b| a["stage_name"].as_str().cmp(&b["stage_name"].as_str()));
    Ok(
        json!({"schema":1,"read_only":true,"finalized":false,"truncated":truncated,"stages":rows,
      "guidance":"Do not use a stage as a final batch. Verify an existing intended destination first. Re-preview original ZIPs and retry into an unused private destination. No stage is promoted or deleted."}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stage_ids() {
        assert!(valid_id(".archive-intake-stage-123-1234567890"));
        assert!(reserved(".Archive-Intake-Stage-other"));
        for s in [
            ".archive-intake-stage-1-2-3",
            ".archive-intake-stage-../a",
            ".archive-intake-stage-1-",
            "random",
        ] {
            assert!(!valid_id(s))
        }
    }
}
