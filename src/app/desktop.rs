#[cfg(windows)]
use crate::process::background_command;
use std::io;
#[cfg(windows)]
use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

pub(super) fn copy_to_clipboard(text: &str) -> io::Result<()> {
    #[cfg(windows)]
    {
        let mut child = background_command(windows_directory()?.join("System32").join("clip.exe"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let written = child.stdin.take().unwrap().write_all(text.as_bytes());
        let status = child.wait()?;
        written?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("clip.exe could not copy the command"))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        Err(io::ErrorKind::Unsupported.into())
    }
}

pub(super) fn open_download(url: &str) -> io::Result<()> {
    #[cfg(windows)]
    {
        Command::new(windows_directory()?.join("explorer.exe"))
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(windows)]
fn windows_directory() -> io::Result<PathBuf> {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Windows directory not found"))
}
