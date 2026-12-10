use std::{
    ffi::OsStr,
    io::Read,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use anyhow::{Context, Result, anyhow};

use crate::backend::dbus_proxy::dbus_proxy_rules;

#[derive(Debug)]
pub struct DbusProxy {
    child: Child,
    socket_path: PathBuf,
    _keep_alive_read_fd: std::io::PipeReader,
}

impl DbusProxy {
    pub fn start(
        program: &Path,
        session_bus_address: &OsStr,
        socket_path: PathBuf,
    ) -> Result<Self> {
        let (mut keep_alive_read_fd, keep_alive_write_fd) = std::io::pipe()
            .context("creating xdg-dbus-proxy readiness pipe")?;
        let keep_alive_write_raw_fd = keep_alive_write_fd.as_raw_fd();

        let mut command = Command::new(program);
        command
            .arg(session_bus_address)
            .arg(&socket_path)
            .arg(format!("--fd={keep_alive_write_raw_fd}"))
            .arg("--filter")
            .args(dbus_proxy_rules().iter().map(|rule| rule.as_str()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        use std::os::unix::process::CommandExt;
        unsafe {
            command.pre_exec(move || {
                let flags = libc::fcntl(keep_alive_write_raw_fd, libc::F_GETFD);
                if flags == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::fcntl(
                    keep_alive_write_raw_fd,
                    libc::F_SETFD,
                    flags & !libc::FD_CLOEXEC,
                ) == -1
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }

        let mut child =
            command.spawn().context("spawning Solaris xdg-dbus-proxy")?;
        drop(keep_alive_write_fd);

        let mut ready = [0];
        if let Err(error) = keep_alive_read_fd.read_exact(&mut ready) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!(error).context("waiting for xdg-dbus-proxy"));
        }

        Ok(Self {
            child,
            socket_path,
            _keep_alive_read_fd: keep_alive_read_fd,
        })
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }
}

impl Drop for DbusProxy {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}
