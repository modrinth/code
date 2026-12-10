use std::{
    collections::BTreeMap,
    os::fd::{AsRawFd, OwnedFd},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow};

use crate::{
    SandboxStdio,
    backend::{dbus_proxy::dbus_proxy_rules, unix},
    util::SandboxArg,
};

#[derive(Debug)]
pub struct DbusProxy {
    socket_path: PathBuf,
    _keep_alive_read_fd: OwnedFd,
}

impl DbusProxy {
    pub fn start(
        program: PathBuf,
        mut arguments: Vec<SandboxArg>,
        socket_path: PathBuf,
        working_directory: PathBuf,
        mut pass_fds: Vec<OwnedFd>,
        dev_null: libc::c_int,
    ) -> Result<Self> {
        const DBUS_ADDRESS_ENV: &str = "DBUS_SESSION_BUS_ADDRESS";

        let (keep_alive_read_fd, keep_alive_write_fd) = super::open_pipe()?;

        let session_bus_address = std::env::var_os(DBUS_ADDRESS_ENV)
            .ok_or_else(|| anyhow!("reading `{DBUS_ADDRESS_ENV}`"))?;

        arguments.push(session_bus_address.into());
        arguments.push(socket_path.clone().into());
        arguments
            .push(format!("--fd={}", keep_alive_write_fd.as_raw_fd()).into());
        arguments.push("--filter".into());
        arguments.extend(dbus_proxy_rules().into_iter().map(SandboxArg::from));

        pass_fds.push(keep_alive_write_fd);

        let mut environment = BTreeMap::default();
        for (arg, value) in std::env::vars_os() {
            environment.insert(arg.into(), value.into());
        }

        unix::spawn(
            program.into(),
            arguments,
            environment,
            SandboxStdio::Null,
            SandboxStdio::Null,
            SandboxStdio::Null,
            Some(working_directory),
            pass_fds,
            dev_null,
            true,
            false,
        )
        .context("spawning dbus proxy child")?;

        // Wait for proxy to start by reading from fd
        let mut buf = 0 as libc::c_char;
        unsafe {
            let start = std::time::Instant::now();
            if libc::read(
                keep_alive_read_fd.as_raw_fd(),
                &raw mut buf as *mut libc::c_char as *mut _,
                1,
            ) != 1
            {
                return Err(anyhow!("syncing with xdg-dbus-proxy"));
            }
            tracing::info!(
                "xdg-dbus-proxy took {:.1?} to start",
                start.elapsed()
            );
        }

        Ok(Self {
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
        _ = std::fs::remove_file(&self.socket_path);
    }
}
