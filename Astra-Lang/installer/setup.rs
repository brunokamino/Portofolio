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

fn verify(dir: &Path) -> io::Result<()> {
    for &(name, bytes) in FILES {
        let path = dir.join(name);
        if fs::read(&path)? != bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Arquivo divergente: {name}"),
            ));
        }
    }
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
    let mut dir = default_dir()?;
    let mut check = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--dest" {
            dir = PathBuf::from(
                args.next()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "falta destino"))?,
            );
        } else if arg == "--verify" {
            check = true;
        } else if arg == "--help" {
            println!("{NAME} [--dest PASTA] [--verify]");
            return Ok(());
        } else {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Use --help"));
        }
    }
    if check {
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
