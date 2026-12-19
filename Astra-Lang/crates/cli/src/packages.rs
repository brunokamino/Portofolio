//! Offline, content-addressed single-module installs. No install hooks.
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};
type Lock = BTreeMap<String, (String, String)>;
const LOCK: &str = "astra.lock";
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn lock(base: &Path) -> Result<Lock, String> {
    match fs::read_to_string(base.join(LOCK)) {
        Ok(text) => serde_json::from_str(&text).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Lock::new()),
        Err(e) => Err(err(e)),
    }
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn target(base: &Path, hash: &str) -> Result<PathBuf, String> {
    if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid locked digest".into());
    }
    Ok(base.join(".astra-packages").join(format!("{hash}.astra")))
}
fn source(path: &str) -> Result<(String, String), String> {
    let p = Path::new(path);
    if !p
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        || !path.ends_with(".astra")
    {
        return Err("expected project-relative module.astra".into());
    }
    let name = p
        .file_stem()
        .and_then(|x| x.to_str())
        .ok_or("invalid module name")?;
    if !name
        .bytes()
        .enumerate()
        .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || i > 0 && c.is_ascii_digit())
        || astra_bytecode::NativeModule::from_name(name).is_some()
    {
        return Err("invalid or reserved module name".into());
    }
    let file = p.canonicalize().map_err(err)?;
    if !file.starts_with(Path::new(".").canonicalize().map_err(err)?) {
        return Err("module outside project".into());
    }
    let text = fs::read_to_string(file).map_err(err)?;
    astra_syntax::parse(&text).map_err(err)?;
    Ok((name.into(), text))
}
fn store(text: &str, hash: &str) -> Result<(), String> {
    if digest(text.as_bytes()) != hash {
        return Err("source does not match astra.lock".into());
    }
    let file = target(Path::new("."), hash)?;
    fs::create_dir_all(file.parent().unwrap()).map_err(err)?;
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
    {
        Ok(mut f) => f.write_all(text.as_bytes()).map_err(err),
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && fs::read_to_string(&file).map_err(err)? == text =>
        {
            Ok(())
        }
        Err(e) => Err(err(e)),
    }
}
pub fn install(path: &str) -> Result<(), String> {
    let (name, text) = source(path)?;
    let mut entries = lock(Path::new("."))?;
    let hash = digest(text.as_bytes());
    store(&text, &hash)?;
    entries.insert(name, (path.replace('\\', "/"), hash));
    fs::write(LOCK, serde_json::to_string_pretty(&entries).map_err(err)?).map_err(err)
}
pub fn restore() -> Result<(), String> {
    let entries = lock(Path::new("."))?;
    if entries.is_empty() {
        return Err("no locked modules".into());
    }
    for (name, (path, hash)) in entries {
        let (key, text) = source(&path)?;
        if name != key {
            return Err("locked name mismatch".into());
        }
        store(&text, &hash)?;
    }
    Ok(())
}
pub fn load(base: &Path, name: &str) -> Result<String, String> {
    let entries = lock(base)?;
    let (_, hash) = entries
        .get(name)
        .ok_or_else(|| format!("module '{name}' not found"))?;
    let text = fs::read_to_string(target(base, hash)?).map_err(err)?;
    if digest(text.as_bytes()) != *hash {
        return Err("installed module differs from astra.lock".into());
    }
    Ok(text)
}

pub fn update() -> Result<(), String> {
    let mut entries = lock(Path::new("."))?;
    if entries.is_empty() {
        return Err("no locked modules".into());
    }
    for (name, (path, hash)) in &mut entries {
        let (key, text) = source(path)?;
        if key != *name {
            return Err("locked name mismatch".into());
        }
        *hash = digest(text.as_bytes());
        store(&text, hash)?;
    }
    fs::write(LOCK, serde_json::to_string_pretty(&entries).map_err(err)?).map_err(err)
}
