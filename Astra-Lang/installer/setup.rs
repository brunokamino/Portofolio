//! Per-user installer. Only compile-time payloads from build.py are accepted.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};
include!(env!("ASTRA_FILES"));

fn default_dir() -> io::Result<PathBuf> {
    let (key, sub) = if cfg!(windows) {
        ("LOCALAPPDATA", "Programs")
    } else {
        ("HOME", ".local/opt")
    };
    let base = env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, key))?;
    Ok(base.join(sub).join(NAME))
}

#[cfg(windows)]
fn dialog(text: &str, ask: bool) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            title: *const u16,
            flags: u32,
        ) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let body = wide(text);
    let title = wide(NAME);
    // Both NUL-terminated buffers outlive the synchronous dialog.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            if ask { 0x21 } else { 0x40 },
        ) == 1
    }
}
#[cfg(not(windows))]
fn dialog(text: &str, _ask: bool) -> bool {
    println!("{text}");
    true
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn verify(dir: &Path) -> io::Result<()> {
    use io::Read;
    let mut buffer = [0u8; 64 * 1024];
    for &(name, bytes) in FILES {
        let path = dir.join(name);
        let metadata = path.symlink_metadata()?;
        let mismatch = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Arquivo divergente: {name}"),
            )
        };
        if !metadata.is_file() || metadata.len() != bytes.len() as u64 {
            return Err(mismatch());
        }
        let mut file = fs::File::open(path)?;
        for chunk in bytes.chunks(buffer.len()) {
            file.read_exact(&mut buffer[..chunk.len()])?;
            if &buffer[..chunk.len()] != chunk {
                return Err(mismatch());
            }
        }
        if file.read(&mut buffer[..1])? != 0 {
            return Err(mismatch());
        }
    }
    Ok(())
}

fn version(s: &str) -> io::Result<(u32, u32, u32)> {
    let mut parts = s.split('.');
    let mut next = || {
        parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| invalid("Versão inválida"))
    };
    let value = (next()?, next()?, next()?);
    if parts.next().is_some() {
        return Err(invalid("Versão inválida"));
    }
    Ok(value)
}

fn directory(path: &Path) -> io::Result<()> {
    let meta = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(invalid("Destino redirecionado"));
        }
    }
    if !meta.is_dir() {
        return Err(invalid("Pasta real necessária"));
    }
    Ok(())
}

// Inspect metadata only. Never execute code from an existing installation.
fn existing(dir: &Path, current: bool) -> io::Result<()> {
    directory(dir)?;
    let exe = if cfg!(windows) { "astra.exe" } else { "astra" };
    for file in [exe, "BUILD.txt", "astra_runtime.py", "LEIA-ME.md"] {
        let meta = dir.join(file).symlink_metadata()?;
        if !meta.is_file() || (file == "BUILD.txt" && meta.len() > 4096) {
            return Err(invalid("Instalação Astra inválida"));
        }
    }
    let build = fs::read_to_string(dir.join("BUILD.txt"))?;
    let mut lines = build.lines();
    let v = lines
        .next()
        .and_then(|v| v.strip_prefix("Astra "))
        .and_then(|v| v.strip_suffix(" development"))
        .ok_or_else(|| invalid("BUILD.txt inválido"))?;
    if lines.next().and_then(|v| v.strip_prefix("Target ")) != Some(TARGET)
        || dir.join("docs/GUIA_PT_BR.md").try_exists()? != LANGUAGE
    {
        return Err(invalid("Plataforma ou edição incompatível"));
    }
    let prev = version(v)?;
    let new = version(VERSION)?;
    if (current && prev != new) || (!current && (prev >= new || prev < (0, 8, 0))) {
        return Err(invalid("Versão incompatível com esta operação"));
    }
    Ok(())
}

fn update(dir: &Path, rollback: bool) -> io::Result<()> {
    let leaf = dir.file_name().ok_or_else(|| invalid("Destino inválido"))?;
    if dir
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(invalid("Use um caminho sem .."));
    }
    let mut suffix = leaf.to_os_string();
    suffix.push(format!(".{NAME}.backup"));
    let history = dir.with_file_name(suffix);
    let old = history.join("previous");
    let new = history.join("updated");
    existing(dir, rollback)?;
    let (save, next) = if rollback {
        directory(&history)?;
        existing(&old, false)?;
        if new.try_exists()? {
            return Err(invalid("Já existe uma cópia da atualização"));
        }
        (new, old)
    } else {
        // Reserve a fresh sibling on the same filesystem before touching the live release.
        fs::create_dir(&history).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("Não foi possível reservar {}: {e}", history.display()),
            )
        })?;
        eprintln!("Pasta de recuperação: {}", history.display());
        install(&new)?;
        (old, new)
    };
    fs::rename(dir, &save)?;
    if let Err(e) = fs::rename(&next, dir) {
        if let Err(restore) = fs::rename(&save, dir) {
            return Err(io::Error::new(
                restore.kind(),
                format!(
                    "Falha ao ativar ({e}) e restaurar ({restore}). Cópia em {}",
                    save.display()
                ),
            ));
        }
        return Err(e);
    }
    println!(
        "Versão ativada em {}. Pasta preservada em {}.",
        dir.display(),
        save.display()
    );
    Ok(())
}
fn install(dir: &Path) -> io::Result<()> {
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent)?;
    }
    // Atomic reservation. Never merge into a project or a previous installation.
    fs::create_dir(dir).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            io::Error::new(
                e.kind(),
                "A pasta já existe. Use --verify ou escolha uma pasta nova com --dest.",
            )
        } else {
            e
        }
    })?;
    for &(name, bytes) in FILES {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        use io::Write;
        file.write_all(bytes)?;
        #[cfg(unix)]
        if name == "astra" || name == "Astra.command" {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
    }
    verify(dir)
}
fn run(interactive: bool) -> io::Result<()> {
    let mut dest = None;
    let mut action = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--dest" && dest.is_none() {
            let path = args.next().ok_or_else(|| invalid("Falta destino"))?;
            if path.is_empty() || path.to_string_lossy().starts_with("--") {
                return Err(invalid("Destino inválido"));
            }
            dest = Some(PathBuf::from(path));
        } else if (arg == "--verify" || arg == "--upgrade" || arg == "--rollback")
            && action.is_none()
        {
            action = Some(arg);
        } else if arg == "--help" {
            println!(
                "{NAME} [--dest PASTA] [--verify]\n{NAME} --dest PASTA (--upgrade | --rollback)"
            );
            return Ok(());
        } else {
            return Err(invalid("Opção inválida ou repetida. Use --help"));
        }
    }
    let mode = action.as_ref().and_then(|v| v.to_str());
    if matches!(mode, Some("--upgrade" | "--rollback")) {
        return update(
            &dest.ok_or_else(|| invalid("Informe --dest"))?,
            mode == Some("--rollback"),
        );
    }
    let dir = match dest {
        Some(path) => path,
        None => default_dir()?,
    };
    if mode == Some("--verify") {
        verify(&dir)?;
        println!("OK: {}", dir.display());
        return Ok(());
    }
    if interactive
        && !dialog(
            &format!(
                "Instalar {NAME}?\n\n{}\n\nInstalação local, sem alterar o PATH.",
                dir.display()
            ),
            true,
        )
    {
        return Ok(());
    }
    install(&dir)?;
    let msg=format!("Instalação verificada em {}.\nAbra Astra.cmd no Windows ou execute ./astra repl no terminal da pasta.",dir.display());
    if interactive {
        dialog(&msg, false);
        #[cfg(windows)]
        if let Some(win) = env::var_os("SystemRoot") {
            let _ = std::process::Command::new(PathBuf::from(win).join("explorer.exe"))
                .arg(&dir)
                .spawn();
        }
    } else {
        println!("{msg}")
    }
    Ok(())
}
fn main() -> ExitCode {
    let interactive = cfg!(windows) && env::args_os().len() == 1;
    match run(interactive) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if interactive {
                dialog(&e.to_string(), false);
            } else {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
    }
}
