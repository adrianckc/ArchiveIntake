use crate::{R, ext, safe_component, sha, supported};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
#[derive(Clone)]
pub struct Rule {
    pub name: String,
    pub key: String,
    pub required: bool,
    pub header: Option<Vec<String>>,
    pub min_rows: Option<u64>,
    pub max_rows: Option<u64>,
    pub date_check: Option<(usize, String)>,
}
#[derive(Clone)]
pub struct Role {
    pub id: String,
    pub archive: Option<String>,
    pub files: Vec<Rule>,
}
pub struct Profile {
    pub name: String,
    pub date: String,
    pub roles: Vec<Role>,
    pub digest: String,
}
fn object<'a>(v: &'a Value, allowed: &[&str]) -> R<&'a serde_json::Map<String, Value>> {
    let m = v.as_object().ok_or("profile object required")?;
    if m.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err("unknown profile key".into());
    }
    Ok(m)
}
fn txt<'a>(v: &'a Value, k: &str) -> R<&'a str> {
    v[k].as_str()
        .ok_or_else(|| format!("profile requires string {k}"))
}
fn num(v: &Value, k: &str) -> R<Option<u64>> {
    if v.get(k).is_none() {
        Ok(None)
    } else {
        v[k].as_u64()
            .filter(|x| *x <= 10_000_000)
            .map(Some)
            .ok_or_else(|| format!("invalid {k}"))
    }
}
pub fn date_ok(s: &str) -> bool {
    if s.len() != 10
        || s.as_bytes()[4] != b'-'
        || s.as_bytes()[7] != b'-'
        || !s
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 4 | 7) || b.is_ascii_digit())
    {
        return false;
    }
    let y = s[..4].parse::<u32>().unwrap_or(0);
    let m = s[5..7].parse::<usize>().unwrap_or(0);
    let d = s[8..].parse::<u32>().unwrap_or(0);
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    (1900..=9999).contains(&y)
        && (1..=12).contains(&m)
        && d >= 1
        && d <= [
            31,
            28 + u32::from(leap),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ][m - 1]
}
fn expand(p: &str, date: &str) -> R<String> {
    let v = p.replace("{date}", date);
    if v.contains(['{', '}']) || !safe_component(&v) {
        return Err("filename templates must resolve to an exact safe basename".into());
    }
    Ok(v)
}
pub fn legacy(names: &[String]) -> Vec<Rule> {
    names
        .iter()
        .map(|n| Rule {
            name: n.clone(),
            key: n.clone(),
            required: true,
            header: None,
            min_rows: None,
            max_rows: None,
            date_check: None,
        })
        .collect()
}
pub fn load(path: &Path, date: &str) -> R<Profile> {
    if !date_ok(date) {
        return Err("provide valid --date YYYY-MM-DD; no automatic timestamp trust".into());
    }
    let bytes = crate::read_small(path, 256 * 1024)?;
    let v: Value = crate::jsoncheck::parse(&bytes)?;
    object(&v, &["schema", "name", "roles"])?;
    if v["schema"] != 1 {
        return Err("unsupported profile schema".into());
    }
    let name = txt(&v, "name")?;
    if name.is_empty() || name.len() > 120 || name.chars().any(char::is_control) {
        return Err("invalid profile name".into());
    }
    let roles = v["roles"]
        .as_array()
        .filter(|r| !r.is_empty() && r.len() <= 64)
        .ok_or("expected 1–64 roles")?;
    let mut ids = BTreeSet::new();
    let mut out = Vec::new();
    for role in roles {
        object(role, &["id", "archive", "files"])?;
        let id = txt(role, "id")?;
        if id.is_empty()
            || id.len() > 40
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            || !ids.insert(id.to_ascii_lowercase())
        {
            return Err("invalid or repeated role ID".into());
        }
        let archive = match role.get("archive") {
            Some(v) => {
                let x = expand(v.as_str().ok_or("archive must be filename template")?, date)?;
                if ext(&x) != "zip" {
                    return Err("archive must resolve to ZIP filename".into());
                }
                Some(x)
            }
            None => None,
        };
        let files = role["files"]
            .as_array()
            .filter(|r| !r.is_empty() && r.len() <= 32)
            .ok_or("each role needs 1–32 files")?;
        let mut names = BTreeSet::new();
        let mut rules = Vec::new();
        for f in files {
            object(
                f,
                &[
                    "name",
                    "required",
                    "header",
                    "min_rows",
                    "max_rows",
                    "date_column",
                ],
            )?;
            let raw = txt(f, "name")?;
            let n = expand(raw, date)?;
            if !supported(&n)
                || n.eq_ignore_ascii_case("_archive-intake-receipt.json")
                || !names.insert(n.to_lowercase())
            {
                return Err("unsupported or duplicate file requirement".into());
            }
            let required = match f.get("required") {
                None => true,
                Some(x) => x.as_bool().ok_or("required must be boolean")?,
            };
            let header = f
                .get("header")
                .map(|x| -> R<Vec<String>> {
                    let a = x
                        .as_array()
                        .filter(|a| !a.is_empty() && a.len() <= 128)
                        .ok_or("invalid header list")?;
                    a.iter()
                        .map(|s| {
                            s.as_str()
                                .filter(|s| {
                                    s.len() <= 256
                                        && !s.is_empty()
                                        && !s.chars().any(char::is_control)
                                })
                                .map(str::to_owned)
                                .ok_or_else(|| "invalid header column".to_string())
                        })
                        .collect()
                })
                .transpose()?;
            if let Some(h) = &header
                && h.iter().collect::<BTreeSet<_>>().len() != h.len()
            {
                return Err("duplicate header column".into());
            }
            let date_check = f
                .get("date_column")
                .map(|column| -> R<(usize, String)> {
                    let c = column.as_str().ok_or("date_column must name a header")?;
                    let idx = header
                        .as_ref()
                        .and_then(|h| h.iter().position(|v| v == c))
                        .ok_or("date_column must name a declared header")?;
                    Ok((idx, date.to_owned()))
                })
                .transpose()?;
            let min_rows = num(f, "min_rows")?;
            let max_rows = num(f, "max_rows")?;
            if header.is_none() && (min_rows.is_some() || max_rows.is_some())
                || min_rows.zip(max_rows).is_some_and(|(a, b)| a > b)
                || header.is_some() && !matches!(ext(&n).as_str(), "csv" | "tsv")
            {
                return Err("row limits require CSV/TSV header and valid min/max".into());
            }
            rules.push(Rule {
                name: n,
                key: raw.to_owned(),
                required,
                header,
                min_rows,
                max_rows,
                date_check,
            })
        }
        if !rules.iter().any(|r| r.required) {
            return Err("each role needs at least one required file".into());
        }
        out.push(Role {
            id: id.into(),
            archive,
            files: rules,
        })
    }
    // Canonical semantic profile bytes plus explicit date, independent of whitespace.
    let digest = sha(&serde_json::to_vec(&v).map_err(|e| e.to_string())?);
    Ok(Profile {
        name: name.into(),
        date: date.into(),
        roles: out,
        digest,
    })
}
pub struct Assignment {
    pub path: String,
    pub role: Option<usize>,
}
pub fn assign(
    p: &Profile,
    explicit: &[(String, String)],
    auto: &[String],
) -> (Vec<Assignment>, Vec<Value>, bool) {
    let mut assignments = Vec::new();
    let mut counts = BTreeMap::new();
    let mut issues = Vec::new();
    for (rname, path) in explicit {
        match p
            .roles
            .iter()
            .position(|r| r.id.eq_ignore_ascii_case(rname))
        {
            Some(idx) => {
                assignments.push(Assignment {
                    path: path.clone(),
                    role: Some(idx),
                });
                *counts.entry(idx).or_insert(0usize) += 1;
                let r = &p.roles[idx];
                if r.archive.as_ref().is_some_and(|n| {
                    !Path::new(path)
                        .file_name()
                        .and_then(|a| a.to_str())
                        .is_some_and(|x| x.eq_ignore_ascii_case(n))
                }) {
                    issues.push(json!({"role":r.id,"code":"archive_name_date_mismatch"}));
                }
            }
            None => {
                issues.push(json!({"role":rname,"code":"unknown_role"}));
                assignments.push(Assignment {
                    path: path.clone(),
                    role: None,
                })
            }
        }
    }
    for path in auto {
        let n = Path::new(path)
            .file_name()
            .and_then(|x| x.to_str())
            .unwrap_or("");
        let matches: Vec<_> = p
            .roles
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.archive
                    .as_ref()
                    .is_some_and(|x| x.eq_ignore_ascii_case(n))
            })
            .map(|(i, _)| i)
            .collect();
        if let [i] = matches[..] {
            *counts.entry(i).or_insert(0usize) += 1;
            assignments.push(Assignment {
                path: path.clone(),
                role: Some(i),
            });
        } else {
            issues.push(json!({"source_name":n,"code":if matches.is_empty(){"unexpected_source"}else{"ambiguous_role"}}));
            assignments.push(Assignment {
                path: path.clone(),
                role: None,
            })
        }
    }
    for (i, r) in p.roles.iter().enumerate() {
        match counts.get(&i).copied().unwrap_or(0) {
            0 => {
                issues.push(json!({"role":r.id,"code":"missing_role","expected_archive":r.archive}))
            }
            1 => (),
            _ => issues.push(json!({"role":r.id,"code":"duplicate_role"})),
        }
    }
    let ok = issues.is_empty();
    (assignments, issues, ok)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn date_validation() {
        for s in ["2024-02-29", "2026-12-31"] {
            assert!(date_ok(s))
        }
        for s in [
            "2026-02-29",
            "2026-13-01",
            "2026-04-31",
            "2026-00-00",
            "abcd-ef-gh",
            "2026-1-1",
        ] {
            assert!(!date_ok(s))
        }
    }
}
