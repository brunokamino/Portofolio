use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::Command;

const MAGIC: &[u8; 8] = b"ASTRAPKG";

pub fn new(path: &str) -> io::Result<()> {
    let dir = Path::new(path);
    fs::create_dir(dir)?;
    fs::create_dir(dir.join("vendor"))?;
    fs::write(dir.join("main.astra"), "print(\"Astra\")\n")?;
    fs::write(
        dir.join("test_main.astra"),
        "from astra.test import equal\nequal(1 + 1, 2)\n",
    )
}

pub fn test() -> Result<(), String> {
    let mut tests = Vec::new();
    for entry in fs::read_dir(".").map_err(err)? {
        let path = entry.map_err(err)?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("test_") && name.ends_with(".astra") && path.is_file() {
            tests.push(path);
        }
    }
    if tests.is_empty() {
        return Err("no test_*.astra files".into());
    }
    tests.sort();
    let mut failed = 0;
    for path in &tests {
        let status = Command::new(std::env::current_exe().map_err(err)?)
            .arg("run")
            .arg(path)
            .arg("--types")
            .status()
            .map_err(err)?;
        if !status.success() {
            failed += 1;
            eprintln!("failed: {}", path.display());
        }
    }
    println!("{} tests, {failed} failed", tests.len());
    if failed > 0 {
        return Err("test failures".into());
    }
    Ok(())
}

fn err(e: io::Error) -> String {
    e.to_string()
}

pub fn bundle(source: &Path, bytes: &[u8]) -> io::Result<()> {
    let suffix = if cfg!(windows) { "exe" } else { "app" };
    let path = source.with_extension(suffix);
    let mut host = File::open(std::env::current_exe()?)?;
    let mut out = File::options().write(true).create_new(true).open(&path)?;
    let result = (|| {
        io::copy(&mut host, &mut out)?;
        out.write_all(bytes)?;
        out.write_all(&(bytes.len() as u64).to_le_bytes())?;
        out.write_all(MAGIC)?;
        out.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    })();
    drop(out);
    if result.is_err() {
        let _ = fs::remove_file(&path);
    } else {
        println!("{}", path.display());
    }
    result
}

pub fn embedded() -> io::Result<Option<Vec<u8>>> {
    let mut file = File::open(std::env::current_exe()?)?;
    file.seek(SeekFrom::End(-16))?;
    let mut footer = [0; 16];
    file.read_exact(&mut footer)?;
    if &footer[8..] != MAGIC {
        return Ok(None);
    }
    let size = u64::from_le_bytes(footer[..8].try_into().unwrap());
    if size > astra_bytecode::MAX_IMAGE as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid embedded image",
        ));
    }
    file.seek(SeekFrom::End(-16 - size as i64))?;
    let mut bytes = vec![0; size as usize];
    file.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}

pub fn library(name: &str) -> Option<&'static str> {
    Some(match name {
        "astra.editor" => include_str!("../stdlib/editor.astra"),
        "astra.query" => include_str!("../stdlib/query.astra"),
        "astra.test" => include_str!("../stdlib/test.astra"),
        "astra.dataframe" => include_str!("../stdlib/dataframe.astra"),
        "astra.python" => include_str!("../stdlib/python.astra"),
        "astra.excel" => include_str!("../stdlib/excel.astra"),
        "astra.sqlserver" => include_str!("../stdlib/sqlserver.astra"),
        "astra.pdf" => include_str!("../stdlib/pdf.astra"),
        "astra.ui" => include_str!("../stdlib/ui.astra"),
        "astra.web" => include_str!("../stdlib/web.astra"),
        "astra.scheduler" => include_str!("../stdlib/scheduler.astra"),
        "astra.process" => include_str!("../stdlib/process.astra"),
        "astra.mail" => include_str!("../stdlib/mail.astra"),
        "astra.bigint" => include_str!("../stdlib/bigint.astra"),
        "astra.parallel" => include_str!("../stdlib/parallel.astra"),
        "astra.ai" => include_str!("../stdlib/ai.astra"),
        "astra.config" => include_str!("../stdlib/config.astra"),
        _ => return None,
    })
}
