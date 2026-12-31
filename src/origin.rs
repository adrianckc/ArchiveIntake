use crate::R;
use std::path::Path;

#[cfg(windows)]
fn stream(path: &Path) -> std::path::PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(":Zone.Identifier");
    s.into()
}
#[cfg(windows)]
fn parse(data: &[u8]) -> R<u8> {
    let s = std::str::from_utf8(data).map_err(|_| "invalid Windows origin mark encoding")?;
    let mut zone = None;
    let mut section = "";
    for line in s.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line;
            continue;
        }
        if section.eq_ignore_ascii_case("[ZoneTransfer]")
            && let Some((k, v)) = line.split_once('=')
            && k.trim().eq_ignore_ascii_case("ZoneId")
        {
            let z = v
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|x| *x <= 4)
                .ok_or("invalid ZoneId")?;
            if zone.replace(z).is_some() {
                return Err("duplicate Windows ZoneId".into());
            }
        }
    }
    zone.ok_or_else(|| "unrecognised Windows origin mark".into())
}
#[cfg(windows)]
pub fn read(path: &Path) -> R<Option<u8>> {
    use std::io::Read;
    let f = match std::fs::File::open(stream(path)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read Windows origin mark: {e}")),
    };
    let mut b = Vec::new();
    f.take(16385)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() > 16384 {
        return Err("Windows origin mark is too large".into());
    }
    parse(&b).map(Some)
}
#[cfg(not(windows))]
pub fn read(_: &Path) -> R<Option<u8>> {
    Ok(None)
}
#[cfg(windows)]
pub fn preserve(path: &Path, z: Option<u8>) -> R<()> {
    use std::io::Write;
    if let Some(z) = z {
        let v = format!("[ZoneTransfer]\r\nZoneId={z}\r\n");
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(stream(path))
            .map_err(|e| format!("cannot preserve Windows origin mark: {e}"))?;
        f.write_all(v.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| format!("cannot persist Windows origin mark: {e}"))?;
        drop(f);
        if read(path)? != Some(z) {
            return Err("Windows origin mark failed read-back".into());
        }
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn preserve(_: &Path, z: Option<u8>) -> R<()> {
    if z.is_some() {
        return Err("Windows origin mark cannot be preserved on this platform".into());
    }
    Ok(())
}
