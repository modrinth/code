use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{OsStr, OsString},
    fs::OpenOptions,
    io::{PipeReader, PipeWriter},
    os::{
        fd::AsRawFd,
        unix::{ffi::OsStringExt, fs::FileTypeExt, process::ExitStatusExt},
    },
    path::{Path, PathBuf},
    process::{Command as StdCommand, Stdio},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, anyhow, ensure};
use async_trait::async_trait;

use crate::{
    ExposedPath, SandboxCommand, SandboxExitStatus, SandboxStdio,
    backend::{
        Backend, SandboxChildOp, SandboxEnv, SandboxHandleOp,
        pathset::ReadWritePathSet,
    },
    path_access::{PathPermission, PathRules, resolve_existing},
    util::SandboxArg,
};

mod dbus_proxy;

use super::SandboxHandle;

const PPRIV_PATH: &str = "/usr/bin/ppriv";
const ENV_PATH: &str = "/usr/bin/env";
const DBUS_SESSION_BUS_ADDRESS: &str = "DBUS_SESSION_BUS_ADDRESS";
const PROCESS_CONTRACT_TEMPLATE_PATH: &str =
    "/system/contract/process/template";
const CT_PR_NOORPHAN: libc::c_uint = 0x2;
// Solaris runtime-linker library search paths are described here:
// https://docs.oracle.com/en/operating-systems/solaris/oracle-solaris/11.4/linkers-libraries/oracle-solaris-11.4-linkers-and-libraries-guide.pdf
const SYSTEM_READ_PATHS: &[&str] = &[
    "/bin",
    "/sbin",
    "/usr",
    "/lib",
    "/lib32",
    "/lib64",
    "/etc/passwd",
    "/etc/group",
    "/etc/nsswitch.conf",
    "/etc/resolv.conf",
    "/etc/services",
    "/etc/protocols",
    "/etc/netconfig",
    "/etc/hosts",
    "/etc/localtime",
    "/etc/mnttab",
    "/etc/ssl",
    "/etc/pki",
    "/etc/pkcs11",
    "/etc/fonts",
    "/etc/glvnd",
    "/etc/vulkan",
    "/etc/alsa",
    "/etc/egl",
    "/etc/static/egl",
    "/usr/lib/streamoffload",
    "/dev/random",
    "/dev/urandom",
    "/dev/zero",
];
// Solaris name-service lookups use these doors; grant them only when network
// access is enabled, so the host resolver cannot proxy DNS for a blocked process.
// https://docs.oracle.com/cd/E37838_01/html/E61011/a12swit-89620.html
// https://docs.oracle.com/cd/E88353_01/html/E37852/resolv.conf-5.html
const NETWORK_SYSTEM_READ_PATHS: &[&str] =
    &["/var/run/name_service_door", "/var/run/name_service_stat"];
const SYSTEM_EXEC_PATHS: &[&str] = &["/bin", "/sbin", "/usr/bin", "/usr/sbin"];
// Solaris exposes the SPARC DAX accelerator through this device alias when present.
// Oracle documents `libdax.so.1` as the user-space API for DAX operations:
// https://docs.oracle.com/cd/E88353_01/html/E37842/libdax-3lib.html
// DAX hardware operations additionally require the `dax_access` privilege:
// https://docs.oracle.com/cd/E53394_01/html/E54807/secg-whatsnew.html
// DAX emulation and diagnostics use these environment variables:
// https://docs.oracle.com/cd/E88353_01/html/E80524/dax-thread-init-3dax.html
#[cfg(target_arch = "sparc64")]
const DAX_DEVICE_PATHS: &[&str] = &["/dev/dax"];
const DEVICE_READ_WRITE_PATHS: &[&str] = &[
    "/dev/null",
    "/dev/audio",
    "/dev/audioctl",
    "/dev/dsp",
    "/dev/mixer",
    "/dev/dri",
    "/dev/nvidia0",
    "/dev/nvidiactl",
    "/dev/nvidia-modeset",
    "/dev/nvidia-uvm",
    "/dev/fbs/nvidiactl",
    "/dev/fbs/nvidia-modeset",
];

// Oracle's application-containment guide uses extended `ppriv` rules to deny
// file access by default and grant it by path:
// https://docs.oracle.com/cd/E37838_01/html/E61023/rbactask-lockdown-2.html
// The `-r` option is documented by Solaris `ppriv(1)`:
// https://docs.oracle.com/cd/E88353_01/html/E37839/ppriv-1.html
// Solaris process contracts can kill child processes when their owner exits:
// https://docs.oracle.com/cd/E88353_01/html/E37839/process-4.html
// https://docs.oracle.com/cd/E88353_01/html/E37839/ct-pr-tmpl-set-param-3contract.html
#[link(name = "contract")]
unsafe extern "C" {
    fn ct_pr_tmpl_set_param(
        fd: libc::c_int,
        params: libc::c_uint,
    ) -> libc::c_int;
    fn ct_tmpl_activate(fd: libc::c_int) -> libc::c_int;
    fn ct_tmpl_clear(fd: libc::c_int) -> libc::c_int;
}

#[derive(Debug)]
pub struct Solaris;

#[async_trait]
impl Backend for Solaris {
    async fn init(
        _make_helper: crate::helper::MakeHelper,
    ) -> Result<Box<dyn SandboxEnv>> {
        let ppriv = PathBuf::from(PPRIV_PATH);
        ensure!(ppriv.is_file(), "`{PPRIV_PATH}` is unavailable");
        check_extended_policies(&ppriv)?;
        Ok(Box::new(SolarisEnv { ppriv }))
    }
}

#[derive(Debug, Clone)]
pub struct SolarisEnv {
    ppriv: PathBuf,
}

#[async_trait]
impl SandboxEnv for SolarisEnv {
    async fn spawn(
        &self,
        command: SandboxCommand,
    ) -> Result<crate::SandboxChild> {
        spawn(self, command)
    }
}

fn check_extended_policies(ppriv: &Path) -> Result<()> {
    let output = StdCommand::new(ppriv)
        .args([
            "-s",
            "I-file_read,file_write,proc_exec,proc_info,proc_session",
            "-r",
            "{file_read}:/usr/*",
            "-r",
            "{file_read}:/lib/*",
            "-r",
            "{proc_exec}:/usr/*",
            "-e",
            "/usr/bin/true",
        ])
        .output()
        .context("checking for Solaris extended privilege policies")?;

    ensure!(
        output.status.success(),
        "`ppriv` does not support the extended path policies required for sandboxing: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

fn start_new_session(command: &mut StdCommand) {
    use std::os::unix::process::CommandExt;

    // SAFETY: the pre-exec hook only calls async-signal-safe functions.
    unsafe {
        command.pre_exec(|| {
            let core_limit = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_CORE, &core_limit) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::setsid() == -1 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
}

fn spawn(
    env: &SolarisEnv,
    mut command: SandboxCommand,
) -> Result<crate::SandboxChild> {
    let executable = resolve_existing(&command.executable)
        .context("resolving sandbox executable")?;
    let temp_dir = tempfile::Builder::new()
        .prefix("modrinth-sandbox-")
        .tempdir()
        .context("creating sandbox temporary directory")?;
    let temp_path = temp_dir
        .path()
        .canonicalize()
        .context("resolving sandbox temporary directory")?;

    command.read_write_paths.push(temp_path.clone());
    command
        .extra_environment
        .insert("TMPDIR".into(), temp_path.clone().into());
    if command.is_jvm {
        let mut java_temp_argument = OsString::from("-Djava.io.tmpdir=");
        java_temp_argument.push(&temp_path);
        command.args.insert(0, java_temp_argument.into());
    }

    for directory in &command.ensure_dirs_exist {
        std::fs::create_dir_all(directory)
            .with_context(|| format!("creating directory {directory:?}"))?;
    }

    let mut environment = command.take_environment();
    set_xauthority_environment(&mut environment);
    let dbus_proxy = start_dbus_proxy(&temp_path, &mut environment);
    let (path_set, path_rules) = command.take_paths()?;
    let arguments = ppriv_arguments(
        command.allow_network,
        &executable,
        command.args,
        &path_set,
        &path_rules,
        &environment,
    )?;

    let mut builder = tokio::process::Command::new(&env.ppriv);
    start_new_session(builder.as_std_mut());
    builder.args(arguments.iter().map(SandboxArg::as_os_str));
    builder.env_clear();
    if let Some(directory) = command.working_directory {
        builder.current_dir(directory);
    }

    let (stdin, stdin_writer) = input_stdio(command.stdin)?;
    let (stdout, stdout_reader) = output_stdio(command.stdout)?;
    let (stderr, stderr_reader) = output_stdio(command.stderr)?;
    builder.stdin(stdin).stdout(stdout).stderr(stderr);
    let mut spawn_child = || {
        builder
            .spawn()
            .context("spawning Solaris sandboxed process")
    };
    let child = if command.die_with_parent {
        spawn_with_parent_death_contract(spawn_child)?
    } else {
        spawn_child()?
    };
    let process_id = child
        .id()
        .ok_or_else(|| anyhow!("Solaris sandbox child has no process ID"))?;
    let process_active = Arc::new(Mutex::new(true));
    drop(builder);

    let mut child = crate::SandboxChild {
        stdin: stdin_writer,
        stdout: stdout_reader,
        stderr: stderr_reader,
        on_finish: command.on_finish,
        handle: SandboxHandle::Solaris(SolarisSandboxHandle {
            ppriv: env.ppriv.clone(),
            process_id,
            process_active: process_active.clone(),
            path_set: Arc::new(Mutex::new(path_set)),
            path_rules: Arc::new(path_rules),
        }),
        imp: super::SandboxChild::Solaris(SolarisChild {
            child,
            _dbus_proxy: dbus_proxy,
            _temp_dir: temp_dir,
            process_id,
            process_active,
        }),
    };

    for on_start in command.on_start {
        (on_start)(&mut child);
    }

    Ok(child)
}

fn spawn_with_parent_death_contract(
    spawn: impl FnOnce() -> Result<tokio::process::Child>,
) -> Result<tokio::process::Child> {
    let mut template = ParentDeathContractTemplate::activate()?;
    let child = spawn();
    let clear_result = template.clear();

    match (child, clear_result) {
        (Ok(child), Ok(())) => Ok(child),
        (Err(error), _) => Err(error),
        (Ok(mut child), Err(error)) => {
            child.start_kill().context(
                "terminating child after clearing its process contract failed",
            )?;
            Err(error)
        }
    }
}

struct ParentDeathContractTemplate {
    file: std::fs::File,
    active: bool,
}

impl ParentDeathContractTemplate {
    fn activate() -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(PROCESS_CONTRACT_TEMPLATE_PATH)
            .context("opening Solaris process contract template")?;
        let fd = file.as_raw_fd();
        contract_api_result(
            unsafe { ct_pr_tmpl_set_param(fd, CT_PR_NOORPHAN) },
            "setting CT_PR_NOORPHAN on process contract template",
        )?;
        contract_api_result(
            unsafe { ct_tmpl_activate(fd) },
            "activating Solaris process contract template",
        )?;
        Ok(Self { file, active: true })
    }

    fn clear(&mut self) -> Result<()> {
        if !self.active {
            return Ok(());
        }
        contract_api_result(
            unsafe { ct_tmpl_clear(self.file.as_raw_fd()) },
            "clearing Solaris process contract template",
        )?;
        self.active = false;
        Ok(())
    }
}

impl Drop for ParentDeathContractTemplate {
    fn drop(&mut self) {
        if self.active {
            let _ = unsafe { ct_tmpl_clear(self.file.as_raw_fd()) };
        }
    }
}

fn contract_api_result(result: libc::c_int, operation: &str) -> Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(anyhow!(
            "{operation} failed: {}",
            std::io::Error::from_raw_os_error(result)
        ))
    }
}

fn ppriv_arguments(
    allow_network: bool,
    executable: &Path,
    command_args: Vec<SandboxArg>,
    path_set: &ReadWritePathSet,
    path_rules: &PathRules,
    environment: &BTreeMap<SandboxArg, SandboxArg>,
) -> Result<Vec<SandboxArg>> {
    let mut policy = PprivPolicy::new(allow_network);

    for path in SYSTEM_READ_PATHS {
        policy.allow_system_path("file_read", Path::new(path))?;
    }
    if allow_network {
        for path in NETWORK_SYSTEM_READ_PATHS {
            policy.allow_system_path("file_read", Path::new(path))?;
        }
    }
    for path in SYSTEM_EXEC_PATHS {
        policy.allow_system_path("proc_exec", Path::new(path))?;
    }
    policy.allow_path("proc_exec", executable)?;
    #[cfg(target_arch = "sparc64")]
    if DAX_DEVICE_PATHS.iter().any(|path| Path::new(path).exists()) {
        policy.allow_inheritable("dax_access");
    }
    for path in DEVICE_READ_WRITE_PATHS {
        if Path::new(path).exists() {
            policy.allow_path("file_read", Path::new(path))?;
            policy.allow_path("file_write", Path::new(path))?;
        }
    }
    for path in nvidia_framebuffer_device_paths() {
        policy.allow_path("file_read", &path)?;
        policy.allow_path("file_write", &path)?;
    }
    #[cfg(target_arch = "sparc64")]
    for path in DAX_DEVICE_PATHS {
        if Path::new(path).exists() {
            policy.allow_path("file_read", Path::new(path))?;
            policy.allow_path("file_write", Path::new(path))?;
        }
    }

    for path in path_set.iter_read_only() {
        policy.allow_path("file_read", path)?;
    }
    for path in path_set.iter_read_write() {
        policy.allow_path("file_read", path)?;
        policy.allow_path("file_write", path)?;
    }

    add_path_environment_policies(&mut policy, environment)?;
    add_desktop_policies(&mut policy, environment, path_rules)?;

    let mut arguments = policy.arguments;
    arguments.push("-e".into());
    arguments.push(ENV_PATH.into());
    arguments.push("-i".into());
    for (name, value) in environment {
        let mut assignment = name.as_os_str().to_os_string();
        assignment.push("=");
        assignment.push(value.as_os_str());
        arguments.push(assignment.into());
    }
    arguments.push(executable.to_path_buf().into());
    arguments.extend(command_args);
    Ok(arguments)
}

fn nvidia_framebuffer_device_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for directory in [Path::new("/dev"), Path::new("/dev/fbs")] {
        let Ok(entries) = std::fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(index) = name.strip_prefix("nvidia") else {
                continue;
            };
            if index.is_empty()
                || !index.bytes().all(|byte| byte.is_ascii_digit())
            {
                continue;
            }
            let path = entry.path();
            if std::fs::metadata(&path)
                .is_ok_and(|metadata| metadata.file_type().is_char_device())
            {
                paths.push(path);
            }
        }
    }
    paths
}

fn add_path_environment_policies(
    policy: &mut PprivPolicy,
    environment: &BTreeMap<SandboxArg, SandboxArg>,
) -> Result<()> {
    let Some(path) = environment_value(environment, "PATH") else {
        return Ok(());
    };
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .and_then(|path| resolve_existing(&path));

    for path in std::env::split_paths(path).filter(|path| path.is_absolute()) {
        let resolved = resolve_existing(&path).unwrap_or_else(|| path.clone());
        if home.as_ref().is_some_and(|home| resolved.starts_with(home)) {
            continue;
        }
        policy.allow_path("file_read", &path)?;
        policy.allow_path("proc_exec", &path)?;
    }
    Ok(())
}

fn add_desktop_policies(
    policy: &mut PprivPolicy,
    environment: &BTreeMap<SandboxArg, SandboxArg>,
    path_rules: &PathRules,
) -> Result<()> {
    if let Some(display) = environment_value(environment, "DISPLAY")
        && let Some(index) = parse_x11_display_index(display)
    {
        let socket = PathBuf::from(format!("/tmp/.X11-unix/X{index}"));
        allow_socket(policy, &socket)?;
    }

    if let Some(authority) = environment_value(environment, "XAUTHORITY") {
        allow_xauthority(policy, path_rules, Path::new(authority))?;
    }

    if let Some(display) = environment_value(environment, "WAYLAND_DISPLAY") {
        let socket = PathBuf::from(display);
        let socket = if socket.is_absolute() {
            socket
        } else if let Some(runtime_dir) =
            environment_value(environment, "XDG_RUNTIME_DIR")
        {
            PathBuf::from(runtime_dir).join(socket)
        } else {
            socket
        };
        allow_socket(policy, &socket)?;
    }

    if let Some(server) = environment_value(environment, "PULSE_SERVER")
        && let Some(socket) = unix_socket_path(server)
    {
        allow_socket(policy, &socket)?;
    }

    add_pipewire_policies(policy, environment)?;

    if let Some(runtime_dir) = environment_value(environment, "XDG_RUNTIME_DIR")
    {
        let pulse_socket = PathBuf::from(runtime_dir).join("pulse/native");
        allow_socket(policy, &pulse_socket)?;
    }

    if let Some(audio_device) = environment_value(environment, "AUDIODEV") {
        let device = Path::new(audio_device);
        if device.starts_with("/dev")
            && std::fs::metadata(device)
                .is_ok_and(|metadata| metadata.file_type().is_char_device())
        {
            policy.allow_path("file_read", device)?;
            policy.allow_path("file_write", device)?;
        }
    }

    Ok(())
}

fn allow_socket(policy: &mut PprivPolicy, path: &Path) -> Result<()> {
    if std::fs::metadata(path)
        .is_ok_and(|metadata| metadata.file_type().is_socket())
    {
        policy.allow_path("file_read", path)?;
        policy.allow_path("file_write", path)?;
    }
    Ok(())
}

fn allow_xauthority(
    policy: &mut PprivPolicy,
    path_rules: &PathRules,
    path: &Path,
) -> Result<()> {
    if path.is_file() && !path_rules.is_blocked(path) {
        policy.allow_path("file_read", path)?;
    }
    Ok(())
}

fn set_xauthority_environment(
    environment: &mut BTreeMap<SandboxArg, SandboxArg>,
) {
    if environment_value(environment, "XAUTHORITY").is_some() {
        return;
    }
    if let Some(authority) = std::env::var_os("XAUTHORITY") {
        environment.insert("XAUTHORITY".into(), authority.into());
    } else if let Some(home) = std::env::var_os("HOME") {
        let authority = PathBuf::from(home).join(".Xauthority");
        if authority.is_file() {
            environment.insert("XAUTHORITY".into(), authority.into());
        }
    }
}

fn environment_value<'a>(
    environment: &'a BTreeMap<SandboxArg, SandboxArg>,
    name: &str,
) -> Option<&'a OsStr> {
    environment.iter().find_map(|(key, value)| {
        (key.as_os_str() == OsStr::new(name)).then(|| value.as_os_str())
    })
}

fn find_command(command: &OsStr) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for mut directory in std::env::split_paths(&path) {
        if !directory.is_absolute() {
            continue;
        }
        directory.push(command);
        if directory.is_file() {
            return Some(directory);
        }
    }
    None
}

fn start_dbus_proxy(
    runtime_dir: &Path,
    environment: &mut BTreeMap<SandboxArg, SandboxArg>,
) -> Option<dbus_proxy::DbusProxy> {
    let session_bus_address =
        environment_value(environment, DBUS_SESSION_BUS_ADDRESS)
            .map(OsStr::to_os_string)
            .or_else(|| std::env::var_os(DBUS_SESSION_BUS_ADDRESS));
    let Some(session_bus_address) = session_bus_address else {
        remove_session_bus_address(environment);
        return None;
    };

    let xdg_dbus_proxy = find_command(OsStr::new("xdg-dbus-proxy"));
    start_dbus_proxy_with_program(
        runtime_dir,
        environment,
        &session_bus_address,
        xdg_dbus_proxy.as_deref(),
    )
}

fn start_dbus_proxy_with_program(
    runtime_dir: &Path,
    environment: &mut BTreeMap<SandboxArg, SandboxArg>,
    session_bus_address: &OsStr,
    xdg_dbus_proxy: Option<&Path>,
) -> Option<dbus_proxy::DbusProxy> {
    let Some(xdg_dbus_proxy) = xdg_dbus_proxy else {
        tracing::warn!(
            "xdg-dbus-proxy is unavailable; disabling session D-Bus in the Solaris sandbox"
        );
        remove_session_bus_address(environment);
        return None;
    };

    let socket_path = runtime_dir.join("dbus-session");
    match dbus_proxy::DbusProxy::start(
        &xdg_dbus_proxy,
        &session_bus_address,
        socket_path,
    ) {
        Ok(proxy) => {
            let mut address = OsString::from("unix:path=");
            address.push(proxy.socket_path());
            environment.insert(DBUS_SESSION_BUS_ADDRESS.into(), address.into());
            Some(proxy)
        }
        Err(error) => {
            tracing::warn!(
                "Unable to start Solaris session D-Bus proxy; disabling session D-Bus: {error}"
            );
            remove_session_bus_address(environment);
            None
        }
    }
}

fn remove_session_bus_address(
    environment: &mut BTreeMap<SandboxArg, SandboxArg>,
) {
    environment.retain(|name, _| {
        name.as_os_str() != OsStr::new(DBUS_SESSION_BUS_ADDRESS)
    });
}

fn parse_x11_display_index(display: &OsStr) -> Option<u32> {
    let display = display.as_encoded_bytes();
    let rest = display
        .strip_prefix(b":")
        .or_else(|| display.strip_prefix(b"unix:"))
        .or_else(|| display.strip_prefix(b"unix/:"))?;
    let mut index = 0_u32;
    for byte in rest {
        if *byte == b'.' {
            return Some(index);
        }
        if !byte.is_ascii_digit() {
            return None;
        }
        index = index.checked_mul(10)?;
        index = index.checked_add((byte - b'0') as u32)?;
    }
    Some(index)
}

fn unix_socket_path(server: &OsStr) -> Option<PathBuf> {
    let path = server.as_encoded_bytes().strip_prefix(b"unix:")?;
    if !path.starts_with(b"/") || path.contains(&b'?') {
        return None;
    }
    Some(PathBuf::from(OsString::from_vec(path.to_vec())))
}

fn add_pipewire_policies(
    policy: &mut PprivPolicy,
    environment: &BTreeMap<SandboxArg, SandboxArg>,
) -> Result<()> {
    let runtime_dir = environment_value(environment, "XDG_RUNTIME_DIR");
    if let Some(runtime_dir) = runtime_dir {
        allow_socket(policy, &PathBuf::from(runtime_dir).join("pipewire-0"))?;
    }

    if let Some(remote) = environment_value(environment, "PIPEWIRE_REMOTE") {
        let socket = pipewire_socket_path(remote, runtime_dir);
        if let Some(socket) = socket {
            allow_socket(policy, &socket)?;
        }
    }

    Ok(())
}

fn pipewire_socket_path(
    remote: &OsStr,
    runtime_dir: Option<&OsStr>,
) -> Option<PathBuf> {
    if let Some(socket) = unix_socket_path(remote) {
        return Some(socket);
    }

    let path = Path::new(remote);
    if path.is_absolute() {
        Some(path.to_path_buf())
    } else {
        runtime_dir.map(|runtime_dir| PathBuf::from(runtime_dir).join(path))
    }
}

struct PprivPolicy {
    arguments: Vec<SandboxArg>,
    rules: BTreeSet<OsString>,
}

impl PprivPolicy {
    fn new(allow_network: bool) -> Self {
        let mut denied = vec![
            "file_link_any",
            "file_read",
            "file_write",
            "proc_exec",
            "proc_info",
            "proc_session",
        ];
        if !allow_network {
            denied.push("net_access");
        }
        Self {
            arguments: vec![
                "-s".into(),
                format!("I-{}", denied.join(",")).into(),
            ],
            rules: BTreeSet::new(),
        }
    }

    fn allow_system_path(
        &mut self,
        privilege: &str,
        path: &Path,
    ) -> Result<()> {
        let absolute = std::path::absolute(path)
            .with_context(|| format!("resolving system path {path:?}"))?;
        self.add_literal_path(privilege, &absolute)?;
        if let Some(resolved) = resolve_existing(&absolute)
            && resolved != absolute
            && policy_path_is_supported(&resolved)
        {
            self.add_literal_path(privilege, &resolved)?;
        }
        Ok(())
    }

    fn allow_path(&mut self, privilege: &str, path: &Path) -> Result<()> {
        let absolute = std::path::absolute(path)
            .with_context(|| format!("resolving sandbox path {path:?}"))?;
        let resolved = resolve_existing(&absolute).unwrap_or(absolute);
        if policy_path_is_supported(&resolved) {
            self.add_literal_path(privilege, &resolved)
        } else {
            let original = std::path::absolute(path)
                .with_context(|| format!("resolving sandbox path {path:?}"))?;
            self.add_literal_path(privilege, &original)
        }
    }

    fn allow_inheritable(&mut self, privilege: &str) {
        self.arguments.push("-s".into());
        self.arguments.push(format!("I+{privilege}").into());
    }

    fn add_literal_path(&mut self, privilege: &str, path: &Path) -> Result<()> {
        ensure!(path.is_absolute(), "sandbox policy path must be absolute");
        ensure!(
            !path.as_os_str().as_encoded_bytes().iter().any(|byte| {
                matches!(
                    byte,
                    b'*' | b'?'
                        | b'['
                        | b']'
                        | b'\\'
                        | b','
                        | b':'
                        | b'{'
                        | b'}'
                        | 0
                )
            }),
            "sandbox policy path contains unsupported wildcard or delimiter characters: {path:?}"
        );

        self.push_rule(privilege, path, false);
        if std::fs::metadata(path).is_ok_and(|metadata| metadata.is_dir())
            || !path.exists()
        {
            self.push_rule(privilege, path, true);
        }
        Ok(())
    }

    fn push_rule(&mut self, privilege: &str, path: &Path, recursive: bool) {
        let mut rule = OsString::from("{");
        rule.push(privilege);
        rule.push("}:");
        rule.push(path.as_os_str());
        if recursive {
            rule.push("/*");
        }
        if self.rules.insert(rule.clone()) {
            self.arguments.push("-r".into());
            self.arguments.push(rule.into());
        }
    }
}

fn runtime_path_policy_arguments(
    path: &Path,
    permission: PathPermission,
) -> Result<Vec<SandboxArg>> {
    let mut policy = PprivPolicy {
        arguments: Vec::new(),
        rules: BTreeSet::new(),
    };
    policy.allow_path("file_read", path)?;
    if permission == PathPermission::ReadWrite {
        policy.allow_path("file_write", path)?;
    }
    Ok(policy.arguments)
}

fn install_runtime_path_policy(
    ppriv: &Path,
    process_id: u32,
    path: &Path,
    permission: PathPermission,
) -> Result<()> {
    let arguments = runtime_path_policy_arguments(path, permission)?;
    let output = StdCommand::new(ppriv)
        .args(arguments.iter().map(SandboxArg::as_os_str))
        .arg(process_id.to_string())
        .output()
        .context("installing Solaris runtime path policy")?;
    ensure!(
        output.status.success(),
        "ppriv failed to grant sandbox access to {path:?}: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

fn terminate_process_group(process_id: u32) -> Result<()> {
    let process_group_id = libc::pid_t::try_from(process_id)
        .context("converting Solaris sandbox process ID")?;
    ensure!(
        process_group_id > 1,
        "refusing to signal an invalid Solaris sandbox process group"
    );
    let process_group_id = -process_group_id;
    if unsafe { libc::kill(process_group_id, libc::SIGKILL) } == -1 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error)
                .context("terminating Solaris sandbox process group");
        }
    }
    Ok(())
}

fn policy_path_is_supported(path: &Path) -> bool {
    path.is_absolute()
        && !path.as_os_str().as_encoded_bytes().iter().any(|byte| {
            matches!(
                byte,
                b'*' | b'?'
                    | b'['
                    | b']'
                    | b'\\'
                    | b','
                    | b':'
                    | b'{'
                    | b'}'
                    | 0
            )
        })
}

fn input_stdio(mode: SandboxStdio) -> Result<(Stdio, Option<PipeWriter>)> {
    match mode {
        SandboxStdio::Null => Ok((Stdio::null(), None)),
        SandboxStdio::Inherit => Ok((Stdio::inherit(), None)),
        SandboxStdio::Pipe => {
            let (reader, writer) =
                std::io::pipe().context("creating sandbox stdin pipe")?;
            Ok((reader.into(), Some(writer)))
        }
    }
}

fn output_stdio(mode: SandboxStdio) -> Result<(Stdio, Option<PipeReader>)> {
    match mode {
        SandboxStdio::Null => Ok((Stdio::null(), None)),
        SandboxStdio::Inherit => Ok((Stdio::inherit(), None)),
        SandboxStdio::Pipe => {
            let (reader, writer) =
                std::io::pipe().context("creating sandbox output pipe")?;
            Ok((writer.into(), Some(reader)))
        }
    }
}

#[derive(Debug)]
pub struct SolarisChild {
    child: tokio::process::Child,
    _dbus_proxy: Option<dbus_proxy::DbusProxy>,
    _temp_dir: tempfile::TempDir,
    process_id: u32,
    process_active: Arc<Mutex<bool>>,
}

#[async_trait]
impl SandboxChildOp for SolarisChild {
    fn id(&self) -> Option<u32> {
        self.child.id()
    }

    fn try_wait(&mut self) -> Result<Option<SandboxExitStatus>> {
        let mut process_active =
            self.process_active.lock().map_err(|error| {
                anyhow!("Solaris sandbox process state is poisoned: {error}")
            })?;
        let status = self
            .child
            .try_wait()
            .map(|status| status.map(sandbox_exit_status))
            .context("checking Solaris sandboxed child status")?;
        if status.is_some() {
            if *process_active {
                terminate_process_group(self.process_id)?;
            }
            *process_active = false;
            self._dbus_proxy.take();
        }
        Ok(status)
    }

    async fn wait(&mut self) -> Result<SandboxExitStatus> {
        loop {
            if let Some(status) = self.try_wait()? {
                return Ok(status);
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }

    async fn kill(&mut self) -> Result<()> {
        *self.process_active.lock().map_err(|error| {
            anyhow!("Solaris sandbox process state is poisoned: {error}")
        })? = false;
        let status = self
            .child
            .try_wait()
            .context("checking Solaris sandboxed child before kill")?;
        terminate_process_group(self.process_id)?;
        if status.is_none() {
            self.child
                .wait()
                .await
                .context("waiting for killed Solaris sandboxed child")?;
        }
        self._dbus_proxy.take();
        Ok(())
    }
}

impl Drop for SolarisChild {
    fn drop(&mut self) {
        if let Ok(mut process_active) = self.process_active.lock() {
            *process_active = false;
        }
    }
}

fn sandbox_exit_status(status: std::process::ExitStatus) -> SandboxExitStatus {
    SandboxExitStatus {
        imp: super::unix::UnixSandboxExitStatus(status.into_raw()),
    }
}

#[derive(Clone, Debug)]
pub struct SolarisSandboxHandle {
    ppriv: PathBuf,
    process_id: u32,
    process_active: Arc<Mutex<bool>>,
    path_set: Arc<Mutex<ReadWritePathSet>>,
    path_rules: Arc<PathRules>,
}

impl SandboxHandleOp for SolarisSandboxHandle {
    fn expose_path(
        &self,
        path: &Path,
        permission: PathPermission,
    ) -> Result<ExposedPath> {
        let process_active = self.process_active.lock().map_err(|error| {
            anyhow!("Solaris sandbox process state is poisoned: {error}")
        })?;
        ensure!(
            *process_active,
            "cannot expose paths after the Solaris sandbox process has exited"
        );
        let mut path_set = self.path_set.lock().map_err(|error| {
            anyhow!("Solaris sandbox path set is poisoned: {error}")
        })?;
        let checked_path =
            resolve_existing(path).unwrap_or_else(|| path.to_path_buf());
        let accessible = match permission {
            PathPermission::ReadOnly => path_set.can_read(checked_path.clone()),
            PathPermission::ReadWrite => path_set.can_write(checked_path),
        };
        if accessible {
            Ok(ExposedPath::Direct)
        } else {
            let permission = permission
                .min(self.path_rules.calculate_expose_permission(path)?);
            let path = resolve_existing(path)
                .ok_or_else(|| anyhow!("unable to resolve path {path:?}"))?;
            install_runtime_path_policy(
                &self.ppriv,
                self.process_id,
                &path,
                permission,
            )?;
            match permission {
                PathPermission::ReadOnly => {
                    path_set.insert_readable(path);
                }
                PathPermission::ReadWrite => {
                    path_set.insert_writable(path);
                }
            }
            Ok(ExposedPath::Direct)
        }
    }

    fn is_path_readable(&self, path: &Path) -> bool {
        let path = resolve_existing(path).unwrap_or_else(|| path.to_path_buf());
        self.path_set
            .lock()
            .is_ok_and(|path_set| path_set.can_read(path))
    }

    fn is_path_writable(&self, path: &Path) -> bool {
        let path = resolve_existing(path).unwrap_or_else(|| path.to_path_buf());
        self.path_set
            .lock()
            .is_ok_and(|path_set| path_set.can_write(path))
    }

    fn is_path_blocked(&self, path: &Path) -> bool {
        self.path_rules.is_blocked(path)
    }
}

#[cfg(all(test, target_os = "solaris"))]
mod tests {
    use super::*;

    #[test]
    fn removes_unproxied_session_bus_address() {
        let mut environment = BTreeMap::new();
        environment.insert(
            DBUS_SESSION_BUS_ADDRESS.into(),
            "unix:path=/tmp/session-bus".into(),
        );

        remove_session_bus_address(&mut environment);

        assert!(
            environment_value(&environment, DBUS_SESSION_BUS_ADDRESS).is_none()
        );
    }

    #[test]
    fn unavailable_dbus_proxy_removes_raw_session_bus_address() {
        let runtime_dir = tempfile::tempdir().unwrap();
        let session_bus_address = OsStr::new("unix:path=/tmp/session-bus");
        let mut environment = BTreeMap::new();
        environment.insert(
            DBUS_SESSION_BUS_ADDRESS.into(),
            session_bus_address.to_os_string().into(),
        );

        let proxy = start_dbus_proxy_with_program(
            runtime_dir.path(),
            &mut environment,
            session_bus_address,
            None,
        );

        assert!(proxy.is_none());
        assert!(
            environment_value(&environment, DBUS_SESSION_BUS_ADDRESS).is_none()
        );
    }

    #[test]
    fn failed_dbus_proxy_start_removes_raw_session_bus_address() {
        let runtime_dir = tempfile::tempdir().unwrap();
        let unavailable_program = runtime_dir.path().join("missing-proxy");
        let session_bus_address = OsStr::new("unix:path=/tmp/session-bus");
        let mut environment = BTreeMap::new();
        environment.insert(
            DBUS_SESSION_BUS_ADDRESS.into(),
            session_bus_address.to_os_string().into(),
        );

        let proxy = start_dbus_proxy_with_program(
            runtime_dir.path(),
            &mut environment,
            session_bus_address,
            Some(&unavailable_program),
        );

        assert!(proxy.is_none());
        assert!(
            environment_value(&environment, DBUS_SESSION_BUS_ADDRESS).is_none()
        );
    }

    #[test]
    fn desktop_socket_policy_only_grants_configured_unix_sockets() {
        use std::os::unix::net::UnixListener;

        let runtime_dir = tempfile::tempdir().unwrap();
        let configured_socket = runtime_dir.path().join("configured.sock");
        let unrelated_socket = runtime_dir.path().join("unrelated.sock");
        let _configured_listener =
            UnixListener::bind(&configured_socket).unwrap();
        let _unrelated_listener =
            UnixListener::bind(&unrelated_socket).unwrap();
        let configured_socket = resolve_existing(&configured_socket).unwrap();
        let unrelated_socket = resolve_existing(&unrelated_socket).unwrap();
        let mut environment = BTreeMap::new();
        environment.insert(
            "PULSE_SERVER".into(),
            format!("unix:{}", configured_socket.display()).into(),
        );
        let mut policy = PprivPolicy::new(false);

        add_desktop_policies(
            &mut policy,
            &environment,
            &PathRules::new(std::iter::empty::<crate::PathRule>()),
        )
        .unwrap();

        for privilege in ["file_read", "file_write"] {
            assert!(policy.rules.contains(&OsString::from(format!(
                "{{{privilege}}}:{}",
                configured_socket.display()
            ))));
            assert!(!policy.rules.iter().any(|rule| {
                rule.to_string_lossy()
                    .contains(&unrelated_socket.display().to_string())
            }));
        }
    }

    fn test_policy() -> PprivPolicy {
        test_policy_with_network(true)
    }

    fn test_policy_with_network(allow_network: bool) -> PprivPolicy {
        let mut policy = PprivPolicy::new(allow_network);
        for path in SYSTEM_READ_PATHS {
            policy
                .allow_system_path("file_read", Path::new(path))
                .unwrap();
        }
        if allow_network {
            for path in NETWORK_SYSTEM_READ_PATHS {
                policy
                    .allow_system_path("file_read", Path::new(path))
                    .unwrap();
            }
        }
        for path in SYSTEM_EXEC_PATHS {
            policy
                .allow_system_path("proc_exec", Path::new(path))
                .unwrap();
        }
        policy
    }

    #[test]
    fn system_execution_grants_match_the_macos_base_directories() {
        assert_eq!(
            SYSTEM_EXEC_PATHS,
            &["/bin", "/sbin", "/usr/bin", "/usr/sbin"]
        );
    }

    #[test]
    fn executable_outside_system_directories_needs_an_explicit_grant() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("unlisted-program");
        std::fs::write(&executable, "#!/usr/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(
            &executable,
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", &executable).unwrap();
        let output = run_ppriv_output(policy, &executable, []);

        assert!(!output.status.success(), "{output:?}");
    }

    const NETWORK_PROBE_TEST: &str =
        "backend::solaris::tests::sandbox_child_network_probe";

    fn run_network_probe(
        allow_network: bool,
        probe: &str,
        address: Option<std::net::SocketAddr>,
        socket_path: Option<&Path>,
    ) -> std::process::Output {
        let mut environment =
            vec![format!("MODRINTH_SANDBOX_NETWORK_PROBE={probe}").into()];
        if let Some(address) = address {
            environment.push(
                format!("MODRINTH_SANDBOX_NETWORK_ADDRESS={address}").into(),
            );
        }
        if let Some(socket_path) = socket_path {
            environment.push(
                format!(
                    "MODRINTH_SANDBOX_NETWORK_SOCKET={}",
                    socket_path.display()
                )
                .into(),
            );
        }
        run_ppriv_test_function(
            test_policy_with_network(allow_network),
            NETWORK_PROBE_TEST,
            environment,
        )
    }

    #[test]
    fn detected_nvidia_framebuffer_devices_get_read_write_path_rules() {
        let arguments = ppriv_arguments(
            false,
            Path::new("/usr/bin/true"),
            Vec::new(),
            &ReadWritePathSet::default(),
            &PathRules::new(std::iter::empty::<crate::PathRule>()),
            &BTreeMap::new(),
        )
        .unwrap();
        let has_rule = |capability: &str, path: &Path| {
            let rule =
                OsString::from(format!("{{{capability}}}:{}", path.display()));
            arguments
                .iter()
                .any(|argument| argument.as_os_str() == rule.as_os_str())
        };
        let policy_path = |path: &Path| {
            let resolved =
                resolve_existing(path).unwrap_or_else(|| path.to_path_buf());
            if policy_path_is_supported(&resolved) {
                resolved
            } else {
                path.to_path_buf()
            }
        };

        for path in nvidia_framebuffer_device_paths() {
            let resolved = policy_path(&path);
            assert!(
                has_rule("file_read", &resolved),
                "missing read grant: {resolved:?}"
            );
            assert!(
                has_rule("file_write", &resolved),
                "missing write grant: {resolved:?}"
            );
            assert!(!has_rule("proc_exec", &resolved));
        }
        for path in ["/dev/fbs/nvidiactl", "/dev/fbs/nvidia-modeset"] {
            let path = Path::new(path);
            if path.exists() {
                let resolved = policy_path(path);
                assert!(has_rule("file_read", &resolved));
                assert!(has_rule("file_write", &resolved));
                assert!(!has_rule("proc_exec", &resolved));
            }
        }
    }

    #[test]
    fn resolver_paths_are_only_granted_with_network_access() {
        let arguments = |allow_network| {
            ppriv_arguments(
                allow_network,
                Path::new("/usr/bin/true"),
                Vec::new(),
                &ReadWritePathSet::default(),
                &PathRules::new(std::iter::empty::<crate::PathRule>()),
                &BTreeMap::new(),
            )
            .unwrap()
        };

        let network_arguments = arguments(true);
        let restricted_arguments = arguments(false);
        for path in NETWORK_SYSTEM_READ_PATHS {
            let rule = OsString::from(format!("{{file_read}}:{path}"));
            assert!(
                network_arguments.iter().any(|argument| {
                    argument.as_os_str() == rule.as_os_str()
                })
            );
            assert!(
                !restricted_arguments.iter().any(|argument| {
                    argument.as_os_str() == rule.as_os_str()
                })
            );
        }
    }

    #[test]
    fn custom_data_paths_do_not_grant_process_execution() {
        let executable = PathBuf::from(
            "/var/tmp/modrinth-sandbox-policy-limit-test/bin/java",
        );
        let read_only = PathBuf::from(
            "/var/tmp/modrinth-sandbox-policy-limit-test/libraries",
        );
        let read_write = PathBuf::from(
            "/var/tmp/modrinth-sandbox-policy-limit-test/instance",
        );
        let path_set = ReadWritePathSet::from_vecs(
            vec![executable.clone(), read_only.clone()],
            vec![read_write.clone()],
        );
        let arguments = ppriv_arguments(
            false,
            &executable,
            Vec::new(),
            &path_set,
            &PathRules::new(std::iter::empty::<crate::PathRule>()),
            &BTreeMap::new(),
        )
        .unwrap();
        let has_process_execution_rule = |path: &Path| {
            let rule =
                OsString::from(format!("{{proc_exec}}:{}", path.display()));
            arguments
                .iter()
                .any(|argument| argument.as_os_str() == rule.as_os_str())
        };

        assert!(has_process_execution_rule(&executable));
        assert!(!has_process_execution_rule(&read_only));
        assert!(!has_process_execution_rule(&read_write));
    }

    #[test]
    fn sensitive_system_directories_are_not_granted_recursively() {
        for path in ["/etc", "/dev", "/proc"] {
            assert!(!SYSTEM_READ_PATHS.contains(&path));
        }
    }

    #[test]
    fn mount_table_is_readable_for_filesystem_reporting() {
        let rule = OsString::from("{file_read}:/etc/mnttab");
        assert!(
            test_policy()
                .arguments
                .iter()
                .any(|argument| { argument.as_os_str() == rule.as_os_str() })
        );
        assert!(
            run_ppriv(
                test_policy(),
                Path::new("/usr/bin/cat"),
                [Path::new("/etc/mnttab").into()],
            )
            .success()
        );
    }

    #[test]
    fn existing_file_grants_do_not_include_recursive_rules() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("selected-file.txt");
        std::fs::write(&path, "file").unwrap();
        let arguments =
            runtime_path_policy_arguments(&path, PathPermission::ReadOnly)
                .unwrap()
                .into_iter()
                .map(|argument| {
                    argument.as_os_str().to_string_lossy().into_owned()
                })
                .collect::<Vec<_>>();

        assert!(arguments.iter().any(|argument| {
            argument == &format!("{{file_read}}:{}", path.display())
        }));
        assert!(!arguments.iter().any(|argument| {
            argument == &format!("{{file_read}}:{}/*", path.display())
        }));
    }

    #[test]
    fn runtime_path_policy_grants_only_the_requested_file_access() {
        let path = Path::new("/var/tmp/sandbox-runtime-grant");
        let read_only =
            runtime_path_policy_arguments(path, PathPermission::ReadOnly)
                .unwrap()
                .into_iter()
                .map(|argument| {
                    argument.as_os_str().to_string_lossy().into_owned()
                })
                .collect::<Vec<_>>();
        let read_write =
            runtime_path_policy_arguments(path, PathPermission::ReadWrite)
                .unwrap()
                .into_iter()
                .map(|argument| {
                    argument.as_os_str().to_string_lossy().into_owned()
                })
                .collect::<Vec<_>>();

        assert!(read_only.iter().all(|argument| {
            !argument.contains("file_write") && !argument.contains("proc_exec")
        }));
        assert!(read_write.iter().any(|argument| {
            argument == "{file_write}:/var/tmp/sandbox-runtime-grant"
        }));
        assert!(
            read_write
                .iter()
                .all(|argument| { !argument.contains("proc_exec") })
        );
    }

    #[test]
    fn runtime_exposure_obeys_soft_read_and_write_blocks() {
        let directory = tempfile::tempdir().unwrap();
        let blocked = directory.path().join("blocked");
        let read_only = directory.path().join("read-only");
        std::fs::create_dir(&blocked).unwrap();
        std::fs::create_dir(&read_only).unwrap();
        let rules = PathRules::new([
            crate::PathRule::SoftBlock(blocked.clone()),
            crate::PathRule::SoftBlockWrite(read_only.clone()),
        ]);

        assert!(rules.calculate_expose_permission(&blocked).is_err());
        assert!(rules.calculate_expose_permission(directory.path()).is_err());
        assert_eq!(
            rules.calculate_expose_permission(&read_only).unwrap(),
            PathPermission::ReadOnly
        );
    }

    #[test]
    fn recursive_path_grants_cover_nested_reads_but_not_writes() {
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("one/two");
        std::fs::create_dir_all(&nested).unwrap();
        let readable = nested.join("readable.txt");
        std::fs::write(&readable, "readable").unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", directory.path()).unwrap();
        assert!(
            run_ppriv(policy, Path::new("/usr/bin/cat"), [readable.into()])
                .success()
        );

        let created = nested.join("created.txt");
        let mut policy = test_policy();
        policy.allow_path("file_read", directory.path()).unwrap();
        assert!(
            !run_ppriv(
                policy,
                Path::new("/usr/bin/touch"),
                [created.clone().into()]
            )
            .success()
        );
        assert!(!created.exists());
    }

    #[test]
    fn symlink_inside_a_grant_cannot_read_an_ungranted_target() {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir().unwrap();
        let granted = directory.path().join("granted");
        let private = directory.path().join("private");
        std::fs::create_dir(&granted).unwrap();
        std::fs::create_dir(&private).unwrap();
        let secret = private.join("secret.txt");
        std::fs::write(&secret, "private").unwrap();
        let alias = granted.join("alias.txt");
        symlink(&secret, &alias).unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", &granted).unwrap();
        assert!(
            !run_ppriv(policy, Path::new("/usr/bin/cat"), [alias.into()])
                .success()
        );
    }

    #[test]
    fn hard_link_inside_a_grant_uses_the_granted_path() {
        let directory = tempfile::tempdir().unwrap();
        let granted = directory.path().join("granted");
        let private = directory.path().join("private");
        std::fs::create_dir(&granted).unwrap();
        std::fs::create_dir(&private).unwrap();
        let secret = private.join("secret.txt");
        std::fs::write(&secret, "private").unwrap();
        let alias = granted.join("alias.txt");
        std::fs::hard_link(&secret, &alias).unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", &granted).unwrap();
        assert!(
            run_ppriv(policy, Path::new("/usr/bin/cat"), [alias.into()])
                .success()
        );
    }

    #[test]
    fn hard_link_inside_a_write_grant_can_modify_the_external_inode() {
        let directory = tempfile::tempdir().unwrap();
        let granted = directory.path().join("granted");
        let private = directory.path().join("private");
        std::fs::create_dir(&granted).unwrap();
        std::fs::create_dir(&private).unwrap();
        let secret = private.join("secret.txt");
        std::fs::write(&secret, "original").unwrap();
        let alias = granted.join("alias.txt");
        std::fs::hard_link(&secret, &alias).unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_write", &granted).unwrap();
        assert!(
            run_ppriv(
                policy,
                Path::new("/usr/bin/sh"),
                [
                    "-c".into(),
                    "printf modified > \"$1\"".into(),
                    "sandbox-test".into(),
                    alias.into(),
                ],
            )
            .success()
        );
        assert_eq!(std::fs::read_to_string(secret).unwrap(), "modified");
    }

    #[test]
    fn moving_a_file_out_of_a_recursive_grant_removes_access() {
        let directory = tempfile::tempdir().unwrap();
        let granted = directory.path().join("granted");
        let outside = directory.path().join("outside");
        std::fs::create_dir(&granted).unwrap();
        std::fs::create_dir(&outside).unwrap();
        let old_path = granted.join("file.txt");
        let new_path = outside.join("file.txt");
        std::fs::write(&old_path, "readable before rename").unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", &granted).unwrap();
        std::fs::rename(&old_path, &new_path).unwrap();
        assert!(
            !run_ppriv(policy, Path::new("/usr/bin/cat"), [new_path.into()])
                .success()
        );
    }

    #[test]
    fn network_policy_controls_ip_but_not_unix_domain_socket_connects() {
        use std::{
            io::Read,
            net::{TcpListener, TcpStream, ToSocketAddrs},
            os::unix::net::UnixListener,
            thread,
            time::{Duration, Instant},
        };

        let tcp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        tcp_listener.set_nonblocking(true).unwrap();
        let tcp_address = tcp_listener.local_addr().unwrap();
        let denied =
            run_network_probe(false, "tcp-denied", Some(tcp_address), None);
        assert!(denied.status.success(), "{denied:?}");
        assert!(matches!(
            tcp_listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        ));

        let allowed =
            run_network_probe(true, "tcp-allowed", Some(tcp_address), None);
        assert!(allowed.status.success(), "{allowed:?}");
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut tcp_stream = loop {
            match tcp_listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("TCP probe did not connect: {error}"),
            }
        };
        let mut byte = [0];
        tcp_stream.read_exact(&mut byte).unwrap();
        assert_eq!(byte, [b'x']);

        let socket_directory = tempfile::tempdir().unwrap();
        let socket_path = socket_directory.path().join("local.sock");
        let unix_listener = UnixListener::bind(&socket_path).unwrap();
        unix_listener.set_nonblocking(true).unwrap();
        for allow_network in [false, true] {
            let ungranted = run_network_probe(
                allow_network,
                "unix-ungranted-allowed",
                None,
                Some(&socket_path),
            );
            assert!(ungranted.status.success(), "{ungranted:?}");
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut stream = loop {
                match unix_listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error)
                        if error.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => {
                        panic!(
                            "ungranted Unix socket probe did not connect: {error}"
                        )
                    }
                }
            };
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            assert_eq!(byte, [b'x']);
        }
        for allow_network in [false, true] {
            let mut policy = test_policy_with_network(allow_network);
            policy.allow_path("file_read", &socket_path).unwrap();
            policy.allow_path("file_write", &socket_path).unwrap();
            let output = run_ppriv_test_function(
                policy,
                NETWORK_PROBE_TEST,
                [
                    "MODRINTH_SANDBOX_NETWORK_PROBE=unix-allowed".into(),
                    format!(
                        "MODRINTH_SANDBOX_NETWORK_SOCKET={}",
                        socket_path.display()
                    )
                    .into(),
                ],
            );
            assert!(output.status.success(), "{output:?}");
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut stream = loop {
                match unix_listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error)
                        if error.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => {
                        panic!("Unix socket probe did not connect: {error}")
                    }
                }
            };
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            assert_eq!(byte, [b'x']);
        }

        if ("example.com", 80).to_socket_addrs().is_ok() {
            let allowed = run_ppriv_test_function(
                test_policy_with_network(true),
                NETWORK_PROBE_TEST,
                ["MODRINTH_SANDBOX_NETWORK_PROBE=dns-allowed".into()],
            );
            assert!(allowed.status.success(), "{allowed:?}");
            let denied = run_ppriv_test_function(
                test_policy_with_network(false),
                NETWORK_PROBE_TEST,
                ["MODRINTH_SANDBOX_NETWORK_PROBE=dns-denied".into()],
            );
            assert!(denied.status.success(), "{denied:?}");
        } else {
            eprintln!(
                "skipping DNS enforcement check: host cannot resolve example.com"
            );
        }

        let external_address =
            ("example.com", 80).to_socket_addrs().ok().and_then(
                |mut addresses| addresses.find(|address| address.is_ipv4()),
            );
        if let Some(address) = external_address {
            if TcpStream::connect_timeout(&address, Duration::from_secs(2))
                .is_ok()
            {
                let allowed = run_network_probe(
                    true,
                    "tcp-external-allowed",
                    Some(address),
                    None,
                );
                assert!(allowed.status.success(), "{allowed:?}");
                let denied = run_network_probe(
                    false,
                    "tcp-external-denied",
                    Some(address),
                    None,
                );
                assert!(denied.status.success(), "{denied:?}");
            } else {
                eprintln!(
                    "skipping external TCP check: host cannot connect to example.com:80"
                );
            }
        } else {
            eprintln!(
                "skipping external TCP check: host cannot resolve example.com"
            );
        }
    }

    #[test]
    fn network_policy_controls_udp_ipv6_and_loopback_listeners() {
        use std::{
            io::Read,
            net::{SocketAddr, TcpListener, UdpSocket},
            thread,
            time::{Duration, Instant},
        };

        let mut tcp_listeners = vec![TcpListener::bind("127.0.0.1:0").unwrap()];
        if let Ok(listener) = TcpListener::bind("[::1]:0") {
            tcp_listeners.push(listener);
        } else {
            eprintln!("skipping IPv6 TCP probe: loopback is unavailable");
        }
        for listener in &tcp_listeners {
            listener.set_nonblocking(true).unwrap();
            let address = listener.local_addr().unwrap();
            let denied =
                run_network_probe(false, "tcp-denied", Some(address), None);
            assert!(denied.status.success(), "{denied:?}");
            assert!(matches!(
                listener.accept().unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            ));

            let allowed =
                run_network_probe(true, "tcp-allowed", Some(address), None);
            assert!(allowed.status.success(), "{allowed:?}");
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error)
                        if error.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("TCP probe did not connect: {error}"),
                }
            };
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            assert_eq!(byte, [b'x']);
        }

        let mut udp_sockets = vec![UdpSocket::bind("127.0.0.1:0").unwrap()];
        if let Ok(socket) = UdpSocket::bind("[::1]:0") {
            udp_sockets.push(socket);
        } else {
            eprintln!("skipping IPv6 UDP probe: loopback is unavailable");
        }
        for socket in &udp_sockets {
            socket.set_nonblocking(true).unwrap();
            let address = socket.local_addr().unwrap();
            let denied =
                run_network_probe(false, "udp-denied", Some(address), None);
            assert!(denied.status.success(), "{denied:?}");
            let mut byte = [0];
            assert!(matches!(
                socket.recv_from(&mut byte).unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            ));

            let allowed =
                run_network_probe(true, "udp-allowed", Some(address), None);
            assert!(allowed.status.success(), "{allowed:?}");
            let deadline = Instant::now() + Duration::from_secs(2);
            let (length, _) = loop {
                match socket.recv_from(&mut byte) {
                    Ok(result) => break result,
                    Err(error)
                        if error.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("UDP probe did not send: {error}"),
                }
            };
            assert_eq!(length, 1);
            assert_eq!(byte, [b'x']);
        }

        let listener_addresses = [
            "127.0.0.1:0".parse::<SocketAddr>().unwrap(),
            "[::1]:0".parse::<SocketAddr>().unwrap(),
        ];
        for address in listener_addresses {
            if address.is_ipv6() && TcpListener::bind("[::1]:0").is_err() {
                eprintln!(
                    "skipping IPv6 listener probe: loopback is unavailable"
                );
                continue;
            }
            let denied = run_network_probe(
                false,
                "tcp-listener-denied",
                Some(address),
                None,
            );
            assert!(denied.status.success(), "{denied:?}");
            let allowed = run_network_probe(
                true,
                "tcp-listener-allowed",
                Some(address),
                None,
            );
            assert!(allowed.status.success(), "{allowed:?}");
        }
    }

    #[test]
    fn sandbox_child_network_probe() {
        use std::{
            io::{Read, Write},
            net::{
                SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket,
            },
            os::unix::net::UnixStream,
            time::Duration,
        };

        let Ok(probe) = std::env::var("MODRINTH_SANDBOX_NETWORK_PROBE") else {
            return;
        };
        match probe.as_str() {
            "tcp-allowed"
            | "tcp-denied"
            | "tcp-external-allowed"
            | "tcp-external-denied" => {
                let address: SocketAddr =
                    std::env::var("MODRINTH_SANDBOX_NETWORK_ADDRESS")
                        .unwrap()
                        .parse()
                        .unwrap();
                let connection = TcpStream::connect_timeout(
                    &address,
                    Duration::from_secs(2),
                );
                match probe.as_str() {
                    "tcp-allowed" => {
                        connection.unwrap().write_all(b"x").unwrap();
                    }
                    "tcp-denied" | "tcp-external-denied" => {
                        assert!(connection.is_err());
                    }
                    "tcp-external-allowed" => {
                        assert!(connection.is_ok());
                    }
                    _ => unreachable!(),
                }
            }
            "udp-allowed" | "udp-denied" => {
                let address: SocketAddr =
                    std::env::var("MODRINTH_SANDBOX_NETWORK_ADDRESS")
                        .unwrap()
                        .parse()
                        .unwrap();
                let source = if address.is_ipv6() {
                    "[::1]:0"
                } else {
                    "127.0.0.1:0"
                };
                let socket = UdpSocket::bind(source);
                if probe == "udp-denied" {
                    if let Ok(socket) = socket {
                        assert!(socket.send_to(b"x", address).is_err());
                    }
                } else {
                    assert_eq!(
                        socket.unwrap().send_to(b"x", address).unwrap(),
                        1
                    );
                }
            }
            "tcp-listener-allowed" | "tcp-listener-denied" => {
                let address: SocketAddr =
                    std::env::var("MODRINTH_SANDBOX_NETWORK_ADDRESS")
                        .unwrap()
                        .parse()
                        .unwrap();
                let listener = TcpListener::bind(address);
                if probe == "tcp-listener-denied" {
                    assert!(listener.is_err());
                    return;
                }
                let listener = listener.unwrap();
                let mut client = TcpStream::connect_timeout(
                    &listener.local_addr().unwrap(),
                    Duration::from_secs(2),
                )
                .unwrap();
                let (mut accepted, _) = listener.accept().unwrap();
                client.write_all(b"x").unwrap();
                let mut byte = [0];
                accepted.read_exact(&mut byte).unwrap();
                assert_eq!(byte, [b'x']);
            }
            "unix-allowed" => {
                let socket =
                    std::env::var("MODRINTH_SANDBOX_NETWORK_SOCKET").unwrap();
                UnixStream::connect(socket)
                    .unwrap()
                    .write_all(b"x")
                    .unwrap();
            }
            "unix-ungranted-allowed" => {
                let socket =
                    std::env::var("MODRINTH_SANDBOX_NETWORK_SOCKET").unwrap();
                UnixStream::connect(socket)
                    .unwrap()
                    .write_all(b"x")
                    .unwrap();
            }
            "dns-allowed" => {
                assert!(
                    ("example.com", 80)
                        .to_socket_addrs()
                        .unwrap()
                        .next()
                        .is_some()
                );
            }
            "dns-denied" => {
                assert!(("example.com", 80).to_socket_addrs().is_err());
            }
            _ => panic!("unknown sandbox network probe: {probe}"),
        }
    }

    #[test]
    fn sandbox_launch_starts_in_a_new_session() {
        let parent_session = unsafe { libc::getsid(0) };
        let mut command = StdCommand::new("/usr/bin/sleep");
        command.arg("30");
        start_new_session(&mut command);
        let mut child = command.spawn().unwrap();
        let process_id = child.id() as libc::pid_t;
        let child_session = unsafe { libc::getsid(process_id) };
        child.kill().unwrap();
        child.wait().unwrap();

        assert_eq!(child_session, process_id);
        assert_ne!(child_session, parent_session);
    }

    #[test]
    fn process_group_termination_rejects_invalid_process_ids() {
        assert!(terminate_process_group(0).is_err());
        assert!(terminate_process_group(1).is_err());
        assert!(terminate_process_group(u32::MAX).is_err());
    }

    #[test]
    fn sandbox_launch_disables_core_dumps() {
        let mut command = StdCommand::new("/usr/bin/sh");
        command.args(["-c", "ulimit -c"]);
        start_new_session(&mut command);
        let output = command.output().unwrap();

        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "0");
    }

    fn run_ppriv(
        policy: PprivPolicy,
        executable: &Path,
        command_args: impl IntoIterator<Item = SandboxArg>,
    ) -> std::process::ExitStatus {
        run_ppriv_output(policy, executable, command_args).status
    }

    fn run_ppriv_output(
        mut policy: PprivPolicy,
        executable: &Path,
        command_args: impl IntoIterator<Item = SandboxArg>,
    ) -> std::process::Output {
        let mut arguments = std::mem::take(&mut policy.arguments);
        arguments.push("-e".into());
        arguments.push(ENV_PATH.into());
        arguments.push("-i".into());
        arguments.push(executable.to_path_buf().into());
        arguments.extend(command_args);
        StdCommand::new(PPRIV_PATH)
            .args(arguments.iter().map(SandboxArg::as_os_str))
            .output()
            .unwrap()
    }

    fn run_ppriv_test_function(
        mut policy: PprivPolicy,
        test_function: &str,
        environment: impl IntoIterator<Item = SandboxArg>,
    ) -> std::process::Output {
        let executable = std::env::current_exe().unwrap();
        policy.allow_path("file_read", &executable).unwrap();
        policy.allow_path("proc_exec", &executable).unwrap();
        let mut arguments = std::mem::take(&mut policy.arguments);
        arguments.push("-e".into());
        arguments.push(ENV_PATH.into());
        arguments.push("-i".into());
        arguments.extend(environment);
        arguments.push(executable.into());
        arguments.push("--exact".into());
        arguments.push(test_function.to_owned().into());
        arguments.push("--nocapture".into());
        StdCommand::new(PPRIV_PATH)
            .args(arguments.iter().map(SandboxArg::as_os_str))
            .output()
            .unwrap()
    }

    #[test]
    fn denies_reading_paths_without_an_explicit_grant() {
        let temp_dir = tempfile::tempdir().unwrap();
        let secret = temp_dir.path().join("secret.txt");
        std::fs::write(&secret, "sandbox-private").unwrap();

        let status = run_ppriv(
            test_policy(),
            Path::new("/usr/bin/cat"),
            [secret.into()],
        );

        assert!(!status.success());
    }

    #[test]
    fn allows_reading_an_explicitly_granted_file() {
        let temp_dir = tempfile::tempdir().unwrap();
        let allowed = temp_dir.path().join("allowed.txt");
        std::fs::write(&allowed, "sandbox-readable").unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", &allowed).unwrap();
        let status =
            run_ppriv(policy, Path::new("/usr/bin/cat"), [allowed.into()]);

        assert!(status.success());
    }

    #[test]
    fn denies_writes_outside_explicitly_granted_directories() {
        let temp_dir = tempfile::tempdir().unwrap();
        let allowed = temp_dir.path().join("allowed");
        let denied = temp_dir.path().join("denied");
        std::fs::create_dir_all(&allowed).unwrap();
        std::fs::create_dir_all(&denied).unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", temp_dir.path()).unwrap();
        policy.allow_path("file_read", &allowed).unwrap();
        policy.allow_path("file_write", &allowed).unwrap();
        let denied_file = denied.join("created.txt");
        let denied_status = run_ppriv(
            policy,
            Path::new("/usr/bin/touch"),
            [denied_file.clone().into()],
        );

        assert!(!denied_status.success());
        assert!(!denied_file.exists());
    }

    #[test]
    fn permits_writes_inside_explicitly_granted_directories() {
        let temp_dir = tempfile::tempdir().unwrap();
        let allowed = temp_dir.path().join("allowed");
        std::fs::create_dir_all(&allowed).unwrap();

        let mut policy = test_policy();
        policy.allow_path("file_read", temp_dir.path()).unwrap();
        policy.allow_path("file_read", &allowed).unwrap();
        policy.allow_path("file_write", &allowed).unwrap();
        let allowed_file = allowed.join("created.txt");
        let status = run_ppriv(
            policy,
            Path::new("/usr/bin/touch"),
            [allowed_file.clone().into()],
        );

        assert!(status.success());
        assert!(allowed_file.is_file());
    }

    #[test]
    fn checks_extended_policy_support_during_environment_setup() {
        check_extended_policies(Path::new(PPRIV_PATH)).unwrap();
    }

    #[test]
    fn streamoffload_directory_is_explicitly_read_only() {
        let policy = test_policy();
        assert!(
            policy.rules.contains(&OsString::from(
                "{file_read}:/usr/lib/streamoffload"
            ))
        );
        assert!(
            !policy.rules.contains(&OsString::from(
                "{file_write}:/usr/lib/streamoffload"
            ))
        );
    }

    #[tokio::test]
    async fn launches_a_process_through_the_solaris_backend() {
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/true".into(),
            die_with_parent: true,
            ..SandboxCommand::default()
        };

        let mut child = spawn(&env, command).unwrap();
        assert!(child.wait().await.unwrap().success());
    }

    #[tokio::test]
    async fn removed_privileges_are_absent_from_exec_sets() {
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let directory = tempfile::tempdir().unwrap();
        let pid_file = directory.path().join("sandbox-pid");
        let command = sandbox_command_with_pid_file(&pid_file);
        let mut child = spawn(&env, command).unwrap();
        let pid = wait_for_pid_file(&pid_file).to_string();
        let output = StdCommand::new(PPRIV_PATH)
            .args(["-v", &pid])
            .output()
            .unwrap();
        child.kill().await.unwrap();

        assert!(output.status.success());
        let output = String::from_utf8_lossy(&output.stdout);
        for set in ["E", "P", "I"] {
            let privileges = output
                .lines()
                .find_map(|line| line.trim().strip_prefix(&format!("{set}:")))
                .unwrap_or_else(|| {
                    panic!("missing {set} privilege set: {output}")
                });
            for denied in [
                "file_link_any",
                "file_read",
                "file_write",
                "proc_exec",
                "proc_info",
                "proc_session",
                "net_access",
            ] {
                assert!(
                    !privileges.split(',').any(|value| value.trim() == denied),
                    "{denied} remains in {set} privilege set: {output}"
                );
            }
        }
    }

    #[tokio::test]
    async fn sandbox_process_inherits_zero_core_dump_limit() {
        let directory = tempfile::tempdir().unwrap();
        let output_path = directory.path().join("core-limit");
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "ulimit -c > \"$1\"".into(),
                "sandbox-test".into(),
                output_path.clone().into(),
            ],
            read_write_paths: vec![directory.path().to_path_buf()],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };

        let mut child = spawn(&env, command).unwrap();
        assert!(child.wait().await.unwrap().success());
        assert_eq!(std::fs::read_to_string(output_path).unwrap().trim(), "0");
    }

    #[tokio::test]
    async fn hard_blocked_descendant_prevents_parent_path_grant() {
        let directory = tempfile::tempdir().unwrap();
        let blocked = directory.path().join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/true".into(),
            read_only_paths: vec![directory.path().to_path_buf()],
            path_rules: vec![crate::PathRule::HardBlock(blocked)],
            ..SandboxCommand::default()
        };

        assert!(spawn(&env, command).is_err());
    }

    #[tokio::test]
    async fn blocked_write_descendant_downgrades_parent_grant_to_read_only() {
        let directory = tempfile::tempdir().unwrap();
        let blocked = directory.path().join("blocked");
        let permitted = directory.path().join("permitted.txt");
        std::fs::create_dir(&blocked).unwrap();
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/touch".into(),
            args: vec![permitted.clone().into()],
            read_write_paths: vec![directory.path().to_path_buf()],
            path_rules: vec![crate::PathRule::HardBlockWrite(blocked)],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, command).unwrap();
        assert!(
            !child
                .get_sandbox_handle()
                .is_path_writable(directory.path())
        );

        assert!(!child.wait().await.unwrap().success());
        assert!(!permitted.exists());
    }

    #[tokio::test]
    async fn explicit_kill_terminates_sandboxed_grandchildren() {
        let directory = tempfile::tempdir().unwrap();
        let pid_file = directory.path().join("grandchild-pid");
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "/usr/bin/sleep 30 & echo $! > \"$1\"; wait".into(),
                "sandbox-test".into(),
                pid_file.clone().into(),
            ],
            read_write_paths: vec![directory.path().to_path_buf()],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, command).unwrap();
        let grandchild = wait_for_pid_file(&pid_file);

        child.kill().await.unwrap();
        let _ = child.wait().await;
        let stopped = wait_for_process_exit(grandchild);
        if !stopped {
            unsafe {
                libc::kill(grandchild, libc::SIGKILL);
            }
        }
        assert!(stopped, "grandchild {grandchild} survived explicit kill");
    }

    #[tokio::test]
    async fn normal_child_exit_terminates_sandboxed_grandchildren() {
        let directory = tempfile::tempdir().unwrap();
        let pid_file = directory.path().join("grandchild-pid");
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "/usr/bin/sleep 30 & echo $! > \"$1\"; exit 0".into(),
                "sandbox-test".into(),
                pid_file.clone().into(),
            ],
            read_write_paths: vec![directory.path().to_path_buf()],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, command).unwrap();
        assert!(child.wait().await.unwrap().success());
        let grandchild = wait_for_pid_file(&pid_file);
        let stopped = wait_for_process_exit(grandchild);
        if !stopped {
            unsafe {
                libc::kill(grandchild, libc::SIGKILL);
            }
        }
        assert!(
            stopped,
            "grandchild {grandchild} survived normal child exit"
        );
    }

    #[tokio::test]
    async fn exposes_a_new_file_to_a_running_process() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("runtime-readable.txt");
        std::fs::write(&path, "read after grant").unwrap();
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "sleep 1; exec /usr/bin/cat \"$1\"".into(),
                "sandbox-test".into(),
                path.clone().into(),
            ],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, command).unwrap();
        let handle = child.get_sandbox_handle();
        let wait_task = tokio::spawn(async move { child.wait().await });
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let exposed = handle.expose_path(&path, PathPermission::ReadOnly);
        if let Err(error) = &exposed {
            panic!("failed to expose runtime file: {error:#}");
        }
        assert!(handle.is_path_readable(&path));
        assert!(!handle.is_path_writable(&path));
        let status = wait_task.await.unwrap().unwrap();

        assert!(status.success());
        assert!(handle.expose_path(&path, PathPermission::ReadOnly).is_err());
    }

    #[tokio::test]
    async fn exposes_multiple_selected_paths_to_a_running_process() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("selected-file.txt");
        std::fs::write(&file, "file").unwrap();
        let selected_directory = directory.path().join("selected-directory");
        std::fs::create_dir(&selected_directory).unwrap();
        std::fs::write(selected_directory.join("selected-file.txt"), "folder")
            .unwrap();
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "sleep 2; exec /usr/bin/cat \"$1\" \"$2/selected-file.txt\" >/dev/null".into(),
                "sandbox-test".into(),
                file.clone().into(),
                selected_directory.clone().into(),
            ],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, command).unwrap();
        let handle = child.get_sandbox_handle();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        handle.expose_path(&file, PathPermission::ReadOnly).unwrap();
        handle
            .expose_path(&selected_directory, PathPermission::ReadOnly)
            .unwrap();

        assert!(child.wait().await.unwrap().success());
    }

    #[tokio::test]
    async fn runtime_read_only_grant_denies_writes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("read-only.txt");
        std::fs::write(&path, "unchanged").unwrap();
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "sleep 1; exec /usr/bin/touch \"$1\"".into(),
                "sandbox-test".into(),
                path.clone().into(),
            ],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, command).unwrap();
        let handle = child.get_sandbox_handle();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        handle.expose_path(&path, PathPermission::ReadOnly).unwrap();

        assert!(!child.wait().await.unwrap().success());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "unchanged");
    }

    #[tokio::test]
    async fn runtime_read_write_grant_allows_writes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("created-after-grant.txt");
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "sleep 1; exec /usr/bin/touch \"$1\"".into(),
                "sandbox-test".into(),
                path.clone().into(),
            ],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, command).unwrap();
        let handle = child.get_sandbox_handle();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        handle
            .expose_path(directory.path(), PathPermission::ReadWrite)
            .unwrap();

        assert!(child.wait().await.unwrap().success());
        assert!(path.is_file());
    }

    #[test]
    fn parent_exit_terminates_children_in_the_process_contract() {
        use std::{
            thread,
            time::{Duration, Instant},
        };

        const PID_FILE_ENV: &str = "MODRINTH_SANDBOX_CONTRACT_PID_FILE";

        let temp_dir = tempfile::tempdir().unwrap();
        let pid_file = temp_dir.path().join("child-pid");
        let helper = StdCommand::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "backend::solaris::tests::contract_owner_exit_helper",
            ])
            .env(PID_FILE_ENV, &pid_file)
            .status()
            .unwrap();

        assert!(helper.success());
        let pid = wait_for_pid_file(&pid_file);
        let deadline = Instant::now() + Duration::from_secs(5);
        while process_is_running(pid) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }

        if process_is_running(pid) {
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
            panic!("sandboxed grandchild survived its contract owner");
        }
    }

    #[tokio::test]
    async fn contract_owner_exit_helper() {
        const PID_FILE_ENV: &str = "MODRINTH_SANDBOX_CONTRACT_PID_FILE";
        let Some(pid_file) = std::env::var_os(PID_FILE_ENV) else {
            return;
        };
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };
        let command = SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "/usr/bin/sleep 30 & echo $! > \"$1\"; wait".into(),
                "sandbox-test".into(),
                pid_file.clone().into(),
            ],
            read_write_paths: vec![
                Path::new(&pid_file).parent().unwrap().to_path_buf(),
            ],
            die_with_parent: true,
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };

        let child = spawn(&env, command).unwrap();
        let _ = wait_for_pid_file(Path::new(&pid_file));
        drop(child);
    }

    fn wait_for_pid_file(path: &Path) -> libc::pid_t {
        use std::{
            thread,
            time::{Duration, Instant},
        };

        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(pid) = std::fs::read_to_string(path)
                && let Ok(pid) = pid.trim().parse()
            {
                return pid;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out waiting for PID file {path:?}");
    }

    fn sandbox_command_with_pid_file(pid_file: &Path) -> SandboxCommand {
        SandboxCommand {
            executable: "/usr/bin/sh".into(),
            args: vec![
                "-c".into(),
                "printf '%s\\n' \"$$\" > \"$1\"; exec /usr/bin/sleep 30".into(),
                "sandbox-test".into(),
                pid_file.to_path_buf().into(),
            ],
            read_write_paths: vec![pid_file.parent().unwrap().to_path_buf()],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        }
    }

    fn wait_for_process_exit(pid: libc::pid_t) -> bool {
        use std::{
            thread,
            time::{Duration, Instant},
        };

        let deadline = Instant::now() + Duration::from_secs(5);
        while process_is_running(pid) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        !process_is_running(pid)
    }

    fn process_is_running(pid: libc::pid_t) -> bool {
        if unsafe { libc::kill(pid, 0) } == 0 {
            return true;
        }
        std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
    }

    #[tokio::test]
    async fn backend_denies_unlisted_reads_and_allows_explicit_reads() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("sandbox-access.txt");
        std::fs::write(&path, "sandbox-readable").unwrap();
        let env = SolarisEnv {
            ppriv: PPRIV_PATH.into(),
        };

        let denied = SandboxCommand {
            executable: "/usr/bin/cat".into(),
            args: vec![path.clone().into()],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, denied).unwrap();
        assert!(!child.wait().await.unwrap().success());

        let allowed = SandboxCommand {
            executable: "/usr/bin/cat".into(),
            args: vec![path.clone().into()],
            read_only_paths: vec![path],
            stdout: SandboxStdio::Null,
            stderr: SandboxStdio::Null,
            ..SandboxCommand::default()
        };
        let mut child = spawn(&env, allowed).unwrap();
        assert!(child.wait().await.unwrap().success());
    }
}
