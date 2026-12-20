//! Single-file packages. The registry location comes from the caller, never the lock.
use super::{cached, digest, err, lock, save, store, UpdateGuard};
use std::io::Read;
use std::path::Path;

const DEFAULT: &str =
    "https://raw.githubusercontent.com/brunokamino/Portofolio/main/Astra-Lang/registry";
const LIMIT: u64 = 1024 * 1024;

fn root() -> Result<String, String> {
    match std::env::var("ASTRA_REGISTRY") {
        Ok(s) if !s.trim().is_empty() => Ok(s),
        Err(std::env::VarError::NotPresent) => Ok(DEFAULT.into()),
        _ => Err("invalid ASTRA_REGISTRY".into()),
    }
}

fn valid(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .enumerate()
            .all(|(i, c)| c.is_ascii_lowercase() || c == b'_' || (i > 0 && c.is_ascii_digit()))
        || matches!(name, "astraui" | "astra")
        || astra_bytecode::NativeModule::from_name(name).is_some()
    {
        return Err("invalid or reserved package name".into());
    }
    astra_syntax::parse(&format!("import {name}\n")).map_err(err)?;
    Ok(())
}

fn version(text: &str) -> Result<[u32; 3], String> {
    let mut parts = text.split('.');
    let mut result = [0u32; 3];
    for n in &mut result {
        let part = parts.next().ok_or("expected X.Y.Z")?;
        *n = part.parse().map_err(|_| "expected X.Y.Z")?;
        if part != n.to_string() {
            return Err("noncanonical version".into());
        }
    }
    if parts.next().is_some() {
        return Err("expected X.Y.Z".into());
    }
    Ok(result)
}

pub(super) fn validate(name: &str, release: &str) -> Result<(), String> {
    valid(name)?;
    version(release).map(|_| ())
}

fn unshadowed(name: &str) -> Result<(), String> {
    if Path::new(&format!("{name}.astra")).exists() || Path::new(name).is_dir() {
        return Err(format!("local module shadows locked package: {name}"));
    }
    Ok(())
}

fn compatible(candidate: [u32; 3], current: [u32; 3]) -> bool {
    candidate >= current
        && candidate[0] == current[0]
        && (current[0] != 0 || candidate[1] == current[1])
        && (current[0] != 0 || current[1] != 0 || candidate[2] == current[2])
}

fn read(reader: impl Read) -> Result<String, String> {
    let mut text = String::new();
    reader
        .take(LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(err)?;
    if text.len() as u64 > LIMIT {
        return Err("registry file exceeds 1 MiB".into());
    }
    Ok(text)
}

fn fetch(base: &str, name: &str, file: &str) -> Result<String, String> {
    if !base.contains("://") {
        let path = Path::new(base).join(name).join(file);
        return read(std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    }
    let url = format!("{}/{name}/{file}", base.trim_end_matches('/'));
    let uri = url
        .parse::<ureq::http::Uri>()
        .map_err(|_| "invalid registry URL")?;
    if uri.host().is_none()
        || uri.authority().is_some_and(|s| s.as_str().contains('@'))
        || uri.query().is_some()
        || !(uri.scheme_str() == Some("https")
            || uri.scheme_str() == Some("http") && uri.host() == Some("127.0.0.1"))
    {
        return Err("expected HTTPS registry or local test server".into());
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .max_redirects(0)
        .proxy(None)
        .build()
        .new_agent();
    let mut response = agent
        .get(url.as_str())
        .call()
        .map_err(|e| format!("registry request failed for {name}/{file}: {e}"))?;
    if response.status().as_u16() != 200 {
        return Err("registry file unavailable".into());
    }
    read(response.body_mut().as_reader())
}

fn check_source(text: &str) -> Result<(), String> {
    if text.len() as u64 > LIMIT {
        return Err("registry file exceeds 1 MiB".into());
    }
    astra_syntax::parse(text).map_err(err).map(|_| ())
}

fn available(hash: &str) -> Result<bool, String> {
    if let Some(text) = cached(Path::new("."), hash)? {
        check_source(&text)?;
        return Ok(true);
    }
    Ok(false)
}

fn download(base: &str, name: &str, release: &str, hash: &str) -> Result<(), String> {
    // Validate/reuse the selected digest before requesting source bytes. This
    // keeps rollbacks inexpensive without trusting an unchecked cache entry.
    if available(hash)? {
        return Ok(());
    }
    let text = fetch(base, name, &format!("{release}.astra"))?;
    if digest(text.as_bytes()) != hash {
        return Err("registry checksum mismatch".into());
    }
    check_source(&text)?;
    store(&text, hash)
}

pub(super) fn restore(name: &str, release: &str, hash: &str) -> Result<(), String> {
    validate(name, release)?;
    unshadowed(name)?;
    if available(hash)? {
        return Ok(());
    }
    download(&root()?, name, release, hash)
}

pub(crate) fn install(spec: &str, update: bool) -> Result<(), String> {
    let _guard = UpdateGuard::acquire()?;
    install_locked(spec, update)
}

pub(super) fn install_locked(spec: &str, update: bool) -> Result<(), String> {
    let (name, pin) = match spec.split_once("==") {
        Some((name, pin)) => (name, Some(version(pin)?)),
        None => (spec, None),
    };
    valid(name)?;
    unshadowed(name)?;
    let mut entries = lock(Path::new("."))?;
    let old = entries.get(name);
    let mut minimum = None;
    if let Some((path, hash)) = old {
        let release = path
            .strip_prefix("registry:")
            .ok_or("local module already installed")?;
        let current = version(release)?;
        if !update && (pin.is_none() || pin == Some(current)) {
            return restore(name, release, hash);
        }
        if pin.is_none() {
            minimum = Some(current);
        }
    } else if update {
        return Err("package not installed".into());
    }
    let base = root()?;
    let data: serde_json::Value =
        serde_json::from_str(&fetch(&base, name, "index.json")?).map_err(err)?;
    let mut selected = None;
    for (release, record) in data.as_object().ok_or("invalid package index")? {
        let number = version(release)?;
        if record["api"].as_u64() == Some(1)
            && pin.map_or(true, |exact| number == exact)
            && minimum.map_or(true, |min| compatible(number, min))
            && selected
                .as_ref()
                .map_or(true, |(best, _, _)| number > *best)
        {
            selected = Some((number, release, record));
        }
    }
    let (_, release, record) = selected.ok_or("no compatible release")?;
    let hash = record["sha256"].as_str().ok_or("missing checksum")?;
    let path = format!("registry:{release}");
    if let Some((previous, locked)) = old {
        if previous == &path {
            if locked != hash {
                return Err("published version changed unexpectedly".into());
            }
            return restore(name, release, hash);
        }
    }
    download(&base, name, release, hash)?;
    entries.insert(name.into(), (path, hash.into()));
    save(&entries)?;
    println!("{name}=={release}");
    Ok(())
}
