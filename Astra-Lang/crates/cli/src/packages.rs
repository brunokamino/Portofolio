//! Content-addressed single-module installs. No install hooks.
pub(crate) mod registry;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
type Lock = BTreeMap<String, (String, String)>;
const LOCK: &str = "astra.lock";
const BUSY: &str = "astra.lock.busy";

// Serialize mutations before reading the manifest, including the network phase.
// Readers keep using the last atomically published manifest and cache entries.
struct UpdateGuard;
impl UpdateGuard {
    fn acquire() -> Result<Self, String> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(BUSY)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    format!(
                        "another package operation is active ({BUSY}); retry after it finishes. \
                         If it was interrupted, confirm no package command is running before removing {BUSY}"
                    )
                } else {
                    err(e)
                }
            })?;
        let guard = Self;
        let result = writeln!(file, "{}", std::process::id());
        drop(file);
        result.map_err(err)?;
        Ok(guard)
    }
}
impl Drop for UpdateGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(BUSY);
    }
}

struct TemporaryFile(PathBuf);
impl TemporaryFile {
    fn create(directory: &Path, label: &str) -> Result<(Self, fs::File), String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for _ in 0..32 {
            let path = directory.join(format!(
                ".astra-{label}-{}-{}.tmp",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(file) => return Ok((Self(path), file)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(err(e)),
            }
        }
        Err("cannot create package temporary file".into())
    }
}
impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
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

fn cached(base: &Path, hash: &str) -> Result<Option<String>, String> {
    let file = target(base, hash)?;
    for (path, directory) in [(file.parent().unwrap(), true), (file.as_path(), false)] {
        match fs::symlink_metadata(path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err("package cache must not be a symlink".into());
            }
            Ok(meta) if directory && !meta.is_dir() || !directory && !meta.is_file() => {
                return Err("invalid package cache file or directory".into());
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(err(e)),
        }
    }
    let text = fs::read_to_string(file).map_err(err)?;
    if digest(text.as_bytes()) != hash {
        return Err("installed module differs from astra.lock".into());
    }
    Ok(Some(text))
}

fn required_cache(base: &Path, name: &str, hash: &str) -> Result<String, String> {
    cached(base, hash)?
        .ok_or_else(|| format!("package cache missing for '{name}'; run astra install"))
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
        || name == "astraui"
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
    let base = Path::new(".");
    if cached(base, hash)?.is_some() {
        return Ok(());
    }
    let file = target(base, hash)?;
    fs::create_dir_all(file.parent().unwrap()).map_err(err)?;
    if file.parent().unwrap().is_symlink() || file.is_symlink() {
        return Err("package cache must not be a symlink".into());
    }
    let (temporary, mut output) = TemporaryFile::create(file.parent().unwrap(), "cache")?;
    let written = output
        .write_all(text.as_bytes())
        .and_then(|_| output.sync_all());
    drop(output);
    written.map_err(err)?;
    // Every package writer holds UpdateGuard. Recheck before publishing, then
    // rename on the same filesystem so readers never see a partial module.
    if cached(base, hash)?.is_some() {
        return Ok(());
    }
    fs::rename(&temporary.0, &file).map_err(err)
}

fn install_local(path: &str, add_only: bool) -> Result<(), String> {
    let (name, text) = source(path)?;
    let mut entries = lock(Path::new("."))?;
    if add_only && entries.contains_key(&name) {
        return Err(format!("{name} already installed; use astra update {name}"));
    }
    let hash = digest(text.as_bytes());
    store(&text, &hash)?;
    entries.insert(name, (path.replace('\\', "/"), hash));
    save(&entries)
}
pub fn install(path: &str) -> Result<(), String> {
    let _guard = UpdateGuard::acquire()?;
    install_local(path, false)
}
pub fn restore() -> Result<(), String> {
    let _guard = UpdateGuard::acquire()?;
    let entries = lock(Path::new("."))?;
    if entries.is_empty() {
        return Err("no locked modules".into());
    }
    for (name, (path, hash)) in entries {
        if let Some(release) = path.strip_prefix("registry:") {
            registry::restore(&name, release, &hash)?;
            continue;
        }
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
    let (path, hash) = entries
        .get(name)
        .ok_or_else(|| format!("module '{name}' not found"))?;
    if let Some(release) = path.strip_prefix("registry:") {
        registry::validate(name, release)?;
    }
    required_cache(base, name, hash)
}

fn save(entries: &Lock) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(entries).map_err(err)?;
    let (temporary, mut f) = TemporaryFile::create(Path::new("."), "lock")?;
    let result = f.write_all(&data).and_then(|_| f.sync_all());
    drop(f);
    result
        .and_then(|_| fs::rename(&temporary.0, LOCK))
        .map_err(err)
}

pub fn add(path: &str) -> Result<(), String> {
    let _guard = UpdateGuard::acquire()?;
    install_local(path, true)
}

pub fn change(name: &str, remove: bool) -> Result<(), String> {
    let _guard = UpdateGuard::acquire()?;
    let mut entries = lock(Path::new("."))?;
    let (path, _) = entries.remove(name).ok_or("package not installed")?;
    if remove {
        return save(&entries);
    }
    if path.starts_with("registry:") {
        return registry::install_locked(name, true);
    }
    if source(&path)?.0 != name {
        return Err("locked name mismatch".into());
    }
    install_local(&path, false)
}

pub fn inspect(list: bool) -> Result<(), String> {
    let base = Path::new(".");
    for (name, (path, hash)) in lock(base)? {
        if list {
            println!("{name} {hash} {path}");
        } else {
            if Path::new(&format!("{name}.astra")).exists() || Path::new(&name).is_dir() {
                return Err(format!("local module shadows locked package: {name}"));
            }
            if let Some(release) = path.strip_prefix("registry:") {
                registry::validate(&name, release)?;
                required_cache(base, &name, &hash)?;
                continue;
            }
            let (key, text) = source(&path)?;
            if key != name || digest(text.as_bytes()) != hash {
                return Err(format!("changed source: {name}; review before updating"));
            }
            required_cache(base, &name, &hash)?;
        }
    }
    Ok(())
}
