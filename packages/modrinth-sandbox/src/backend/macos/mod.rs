use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ffi::{CString, OsStr, OsString},
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use derive_more::Debug;
use rustix::fs::OFlags;

use crate::{
    ExposedPath, SandboxArg, SandboxCommand, SandboxExitStatus,
    backend::{
        Backend, SandboxChild, SandboxChildOp, SandboxEnv, SandboxHandleOp,
        pathset::ReadWritePathSet,
        unix::{self, UnixChild},
    },
    path_access::{PathPermission, PathRules},
    util::{RawStringVec, resolve_path},
};

use super::SandboxHandle;

#[derive(Debug)]
pub struct Macos;

#[async_trait]
impl Backend for Macos {
    async fn init(
        _make_helper: crate::helper::MakeHelper,
    ) -> Result<Box<dyn SandboxEnv>> {
        let dev_null =
            super::unix::open_dev_null().context("opening /dev/null")?;
        Ok(Box::new(MacosEnv { dev_null }))
    }
}

#[derive(Debug, Clone)]
#[debug("MacosEnv")]
pub struct MacosEnv {
    dev_null: libc::c_int,
}

#[async_trait]
impl SandboxEnv for MacosEnv {
    async fn spawn(
        &self,
        command: SandboxCommand,
    ) -> Result<crate::SandboxChild> {
        let env = self.clone();
        crate::backend::run_on_spawn_thread(move || spawn(&env, command))
            .await?
    }
}

fn spawn(
    env: &MacosEnv,
    mut command: SandboxCommand,
) -> Result<crate::SandboxChild> {
    let resolved_executable = resolve_path(&command.executable)?;

    let mut environment = command.take_environment();
    let (user_dir, cache_dir, temp_dir) =
        setup_user_dirs(command.sandbox_name.as_os_str(), &mut environment)?;

    let real_temp_dir = std::env::temp_dir()
        .canonicalize()
        .context("canonicalizing real temp dir")?;
    let canonical_sandboxed_temp_dir = temp_dir
        .canonicalize()
        .context("canonicalizing sandboxed temp dir")?;

    command
        .read_write_paths
        .extend([user_dir, cache_dir, temp_dir.clone()]);

    let home =
        std::env::var_os("HOME").context("`HOME` not set in environment")?;
    let mut sandbox_profile = SandboxProfile::new(home);

    if command.allow_network {
        sandbox_profile.push(NETWORK);
    }

    for path in &command.ensure_dirs_exist {
        std::fs::create_dir_all(path)
            .with_context(|| format!("creating directory {path:?}"))?;
    }

    let (path_set, path_rules) = command.take_paths()?;
    for path in path_set.iter_read_only() {
        let Ok(path) = path.canonicalize() else {
            continue;
        };
        if let Ok(relative_to_temp) = path.strip_prefix(&real_temp_dir)
            && !path.starts_with(&canonical_sandboxed_temp_dir)
        {
            try_symlink_under(&temp_dir, relative_to_temp, &path);
        }
        if path.is_dir() {
            sandbox_profile.push("(allow-read-only-directory ");
        } else {
            sandbox_profile.push("(allow-read-only-file ");
        }
        sandbox_profile.push_path(&path);
        sandbox_profile.push(")\n");
    }
    for path in path_set.iter_read_write() {
        let Ok(path) = path.canonicalize() else {
            continue;
        };
        if let Ok(relative_to_temp) = path.strip_prefix(&real_temp_dir)
            && !path.starts_with(&canonical_sandboxed_temp_dir)
        {
            try_symlink_under(&temp_dir, relative_to_temp, &path);
        }
        if path.is_dir() {
            sandbox_profile.push("(allow-read-write-directory ");
        } else {
            sandbox_profile.push("(allow-read-write-file ");
        }
        sandbox_profile.push_path(&path);
        sandbox_profile.push(")\n");
    }

    prevent_symlinking_targets(&mut sandbox_profile, &path_set);
    sandbox_profile.push(PROTECT);

    let (sandbox_profile, sandbox_params) = sandbox_profile.finish()?;

    let (pipes, child) = unix::spawn(
        resolved_executable.into(),
        command.args,
        environment,
        command.stdin,
        command.stdout,
        command.stderr,
        command.working_directory,
        Vec::new(),
        env.dev_null,
        false,
        sandbox_profile,
        sandbox_params,
    )
    .context("spawning child")?;

    let mut child = crate::SandboxChild {
        stdin: pipes.stdin,
        stdout: pipes.stdout,
        stderr: pipes.stderr,
        on_finish: command.on_finish,
        handle: SandboxHandle::Macos(MacosSandboxHandle {
            path_set: Arc::new(path_set),
            path_rules: Arc::new(path_rules),
        }),
        imp: SandboxChild::Macos(MacosChild { child }),
    };

    for on_start in command.on_start {
        (on_start)(&mut child);
    }

    Ok(child)
}

/// Create symlink under [`folder`], ensuring the created file doesn't escape [`folder`]
///
/// [`folder`] must be canonical
fn try_symlink_under(folder: &Path, path: &Path, target: &Path) {
    let joined = folder.join(path);
    let Some(parent) = joined.parent() else {
        return;
    };
    let Some(linkname) = joined.file_name() else {
        return;
    };

    let flags = OFlags::CLOEXEC | OFlags::RDONLY | OFlags::DIRECTORY;
    let Ok(parent_fd) =
        rustix::fs::open(parent, flags, rustix::fs::Mode::empty())
    else {
        return;
    };
    let Ok(opened_path) = rustix::fs::getpath(&parent_fd) else {
        return;
    };
    let opened_path =
        PathBuf::from(OsString::from_vec(opened_path.into_bytes()));
    if !opened_path.starts_with(folder) {
        return;
    }
    _ = rustix::fs::symlinkat(target, parent_fd, linkname);
}

/// The DIRHELPER_USER_DIR_SUFFIX environment variable changes what the
/// confstr(_CS_DARWIN_USER_*_DIR)s resolve to. This allows us to give
/// the sandboxed application isolated temp/cache directories and then
/// grant read-write access to them.
/// This environment variable is undocumented, but used by Chromium/Firefox
/// https://chromiumdash.appspot.com/commit/c2706c3317723e987f85322a25ed475bdfe3a719
fn setup_user_dirs(
    name: &OsStr,
    environment: &mut BTreeMap<SandboxArg, SandboxArg>,
) -> anyhow::Result<(PathBuf, PathBuf, PathBuf)> {
    if name.is_empty()
        || name == OsStr::new(".")
        || name == OsStr::new("..")
        || name.as_bytes().contains(&b'/')
    {
        bail!(
            "sandbox name was invalid and couldn't be used for temp/cache directory"
        );
    }

    let mut user_dir = confstr(libc::_CS_DARWIN_USER_DIR)
        .map(OsString::from_vec)
        .map(PathBuf::from)
        .context("macOS user directory is unavailable")?
        .canonicalize()
        .context("resolving macOS user directory")?;
    let mut cache_dir = confstr(libc::_CS_DARWIN_USER_CACHE_DIR)
        .map(OsString::from_vec)
        .map(PathBuf::from)
        .context("macOS user cache directory is unavailable")?
        .canonicalize()
        .context("resolving macOS user cache directory")?;
    let mut temp_dir = confstr(libc::_CS_DARWIN_USER_TEMP_DIR)
        .map(OsString::from_vec)
        .map(PathBuf::from)
        .context("macOS user temp directory is unavailable")?
        .canonicalize()
        .context("resolving macOS user temp directory")?;

    if let Some(current_suffix) = std::env::var_os("DIRHELPER_USER_DIR_SUFFIX")
        && !current_suffix.is_empty()
    {
        if user_dir.file_name() == Some(&current_suffix) {
            user_dir.pop();
        }
        if cache_dir.file_name() == Some(&current_suffix) {
            cache_dir.pop();
        }
        if temp_dir.file_name() == Some(&current_suffix) {
            temp_dir.pop();
        }
    }

    user_dir.push(name);
    cache_dir.push(name);
    temp_dir.push(name);

    std::fs::create_dir_all(&user_dir).context("creating isolated user dir")?;
    std::fs::create_dir_all(&cache_dir)
        .context("creating isolated cache dir")?;
    std::fs::create_dir_all(&temp_dir).context("creating isolated temp dir")?;

    environment.insert(
        "DIRHELPER_USER_DIR_SUFFIX".into(),
        name.to_os_string().into(),
    );
    environment.insert("TMPDIR".into(), temp_dir.clone().into());

    Ok((user_dir, cache_dir, temp_dir))
}

fn prevent_symlinking_targets(
    sandbox_profile: &mut SandboxProfile,
    path_set: &ReadWritePathSet,
) {
    let mut symlink_protected = HashSet::new();

    let mut protect_with_ancestors = |path: &Path| {
        for ancestor in path.ancestors() {
            if !symlink_protected.insert(ancestor.to_path_buf()) {
                break;
            }
        }
    };

    for path in path_set.iter_read_only().chain(path_set.iter_read_write()) {
        let result =
            crate::util::resolve_and_process_link(path, &mut |link, _| {
                (protect_with_ancestors)(link);
            });

        if let Ok(path) = result {
            (protect_with_ancestors)(&path);
        }
    }

    for path in symlink_protected {
        sandbox_profile.push("(prevent-symlinking ");
        sandbox_profile.push_path(&path);
        sandbox_profile.push(")\n");
    }
}

#[derive(Debug)]
pub struct MacosChild {
    child: UnixChild,
}

#[async_trait]
impl SandboxChildOp for MacosChild {
    fn id(&self) -> Option<u32> {
        self.child.id()
    }

    fn try_wait(&mut self) -> Result<Option<SandboxExitStatus>> {
        self.child.try_wait()
    }

    async fn wait(&mut self) -> Result<SandboxExitStatus> {
        self.child.wait().await
    }

    async fn kill(&mut self) -> Result<()> {
        self.child.kill().await
    }
}

#[derive(Clone, Debug)]
pub struct MacosSandboxHandle {
    path_set: Arc<ReadWritePathSet>,
    path_rules: Arc<PathRules>,
}

impl SandboxHandleOp for MacosSandboxHandle {
    fn expose_path(
        &self,
        _path: &Path,
        _permission: PathPermission,
    ) -> anyhow::Result<ExposedPath> {
        Err(anyhow::anyhow!("unsupported"))
    }

    fn is_path_readable(&self, path: &Path) -> bool {
        self.path_set.can_read(path.to_path_buf())
    }

    fn is_path_writable(&self, path: &Path) -> bool {
        self.path_set.can_write(path.to_path_buf())
    }

    fn is_path_blocked(&self, path: &Path) -> bool {
        self.path_rules.is_blocked(path)
    }
}

fn confstr(name: libc::c_int) -> Option<Vec<u8>> {
    let size = unsafe { libc::confstr(name, std::ptr::null_mut(), 0) };
    if size == 0 {
        return None;
    }

    let mut buf = vec![0_u8; size];
    let new_size =
        unsafe { libc::confstr(name, buf.as_mut_ptr().cast(), size) };
    assert_eq!(size, new_size);
    buf.truncate(size - 1);
    Some(buf)
}

struct SandboxProfile {
    profile: OsString,
    params: Vec<(OsString, OsString)>,
    path_params: HashMap<PathBuf, usize>,
}

impl SandboxProfile {
    fn new(home: OsString) -> Self {
        Self {
            profile: OsString::from(BASE_PROFILE),
            params: vec![("HOME".into(), home)],
            path_params: HashMap::default(),
        }
    }

    fn push(&mut self, text: &str) {
        self.profile.push(text);
    }

    fn push_path(&mut self, path: &Path) {
        let index =
            self.path_params
                .entry(path.to_path_buf())
                .or_insert_with(|| {
                    let next = self.params.len();
                    let name = format!("PATH_{next}");
                    self.params
                        .push((name.into(), path.as_os_str().to_os_string()));
                    next
                });

        self.profile.push("(param \"PATH_");
        self.profile.push(format!("{index}"));
        self.profile.push("\")");
    }

    fn finish(self) -> Result<(CString, RawStringVec)> {
        let profile = CString::new(self.profile.into_encoded_bytes())
            .context("converting sandbox profile to C-string")?;

        let mut params = RawStringVec::with_capacity(self.params.len() * 2);
        for (name, value) in self.params {
            params.push_os(name)?;
            params
                .push_os(value)
                .context("sandbox path contained a null byte")?;
        }

        Ok((profile, params))
    }
}

// todo: we might want to use extensions in order to support expose_path on macos if we ever want
// to implement a 'bookmark' system to allow mods to persist access to folders they have been
// granted access to. We'd probably need to spawn a helper subprocess to handle the consume

// View debug logs with `log stream --style compact --predicate 'eventMessage CONTAINS "Sandbox: "`

static BASE_PROFILE: &str = r#"
(version 1)
(deny default)
(import "system.sb")

; Debugging
; (debug deny)

; Defines
(define (home path)
  (string-append (param "HOME") path))
(define (apply-read-and-issue-extension path-filter)
  (allow file-read* file-clone file-map-executable process-exec path-filter)
  (allow file-issue-extension
    (require-all path-filter
      (extension-class
        "com.apple.aned.read-only"
        "com.apple.app-sandbox.read"
        "com.apple.cfprefsd.read"))))
(define (apply-write-and-issue-extension path-filter)
  (allow file-write* file-link network-outbound path-filter)
  (allow file-issue-extension
    (require-all
      path-filter
      (extension-class
        "com.apple.app-sandbox.read-write"
        "com.apple.cfprefsd.read-write"))))
(define (prevent-symlinking path)
  (deny file-write-create (require-all (literal path) (vnode-type SYMLINK)))
  (deny file-write-unlink (literal path))) ; Needed because RENAME_SWAP bypasses file-write-create
(define (allow-read-only-file path)
  (apply-read-and-issue-extension (literal path)))
(define (allow-read-write-file path)
  (apply-read-and-issue-extension (literal path))
  (apply-write-and-issue-extension (literal path)))
(define (allow-read-only-directory path)
  (apply-read-and-issue-extension (subpath path)))
(define (allow-read-write-directory path)
  (apply-read-and-issue-extension (subpath path))
  (apply-write-and-issue-extension (regex (string-append "^" (regex-quote path) "/")))
  (allow file-write-create file-write-data (require-all (vnode-type DIRECTORY) (literal path))))

; Basic rules
(deny nvram*)
(deny process-info*)
(deny file-link)
(allow hid-control process-fork)
(allow
  signal
  process-info-pidinfo
  process-info-pidfdinfo
  process-info-pidfileportinfo
  process-info-setcontrol
  process-info-dirtycontrol
  process-info-rusage
  process-info-ledger
  (target same-sandbox))
(allow sysctl-write (sysctl-name "kern.tcsm_enable"))
(deny sysctl-read (sysctl-name-prefix "kern.procargs"))

(system-graphics)

; Allow any symlink to be resolved
(allow file-read-metadata)

; Allow reading some system files
(allow file-read*
  (literal "/private/etc/hosts")
  (literal "/private/etc/passwd")
  (literal "/private/etc/resolv.conf")
  (literal "/private/etc/ssl/cert.pem")
  (literal "/private/etc/ssl/openssl.cnf")
  (literal "/private/var/run/resolv.conf")
  (subpath (home "/Library/Audio"))
  (subpath "/Library/Audio/Plug-Ins")
  (literal (home "/.CFUserTextEncoding")))
(allow file-read* process-exec
  (subpath "/bin")
  (subpath "/sbin")
  (subpath "/usr/bin")
  (subpath "/usr/sbin"))
(allow file-read* file-write*
  (subpath "/dev/fd"))

(allow user-preference-read
  (preference-domain
    "com.apple.MobileAsset"
    "com.apple.HIToolbox"
    "kcfpreferencesanyapplication"
    "net.java.openjdk.java"
    ; Text-to-speech
    "com.apple.accessibility"
    "com.apple.universalaccess"
    "com.apple.speech.recognition.applespeechrecognition.prefs"
    "com.apple.speakselection"
    "com.apple.voiceservices"
    "com.apple.assistant.backedup"
    "com.apple.speech.voice.prefs"))

(allow mach-lookup
  ; Locals
  (local-name "com.apple.CFPasteboardClient")
  (local-name "com.apple.coredrag")
  ; Core
  (global-name "com.apple.CoreServices.coreservicesd")
  (global-name "com.apple.coreservices.appleevents")
  (global-name "com.apple.coreservices.launchservicesd")
  (global-name "com.apple.coreservices.quarantine-resolver")
  (global-name "com.apple.DiskArbitration.diskarbitrationd")
  (global-name "com.apple.pasteboard.1")
  (global-name "com.apple.pbs.fetch_services")
  (global-name "com.apple.spindump")
  (global-name "com.apple.mobileassetd")
  (global-name "com.apple.mobileassetd.v2")
  (global-name "com.apple.distributed_notifications@1v3")
  (global-name "com.apple.distributed_notifications@Uv3")
  (global-name "com.apple.SystemConfiguration.configd")
  (global-name "com.apple.uiintelligencesupport.agent")
  (global-name "com.apple.pluginkit.pkd")
  ; TCCD (Popup for microphone, webcam, etc.)
  (global-name "com.apple.tccd")
  (global-name "com.apple.tccd.system")
  ; Input
  (global-name "com.apple.tsm.uiserver")
  (global-name "com.apple.inputanalyticsd")
  (global-name "com.apple.inputmethodkit.getxpcendpoint")
  (global-name "com.apple.inputmethodkit.launchagent")
  (global-name "com.apple.inputmethodkit.launcher")
  (global-name "com.apple.inputmethodkit.setxpcendpoint")
  (global-name "com.apple.iohideventsystem")
  (global-name "com.apple.touchbarserver.mig")
  ; Windowing
  (global-name "com.apple.windowmanager.server")
  (global-name "com.apple.windowserver.active")
  (global-name "com.apple.window_proxies")
  (global-name "com.apple.dock.server")
  (global-name "com.apple.dock.fullscreen")
  (global-name "com.apple.MenuBarAgent.systemservices")
  ; Fonts
  (global-name "com.apple.fonts")
  (global-name "com.apple.FontObjectsServer")
  ; Audio
  (global-name "com.apple.accessibility.voices")
  (global-name "com.apple.audio.AudioComponentPrefs")
  (global-name "com.apple.audio.AudioComponentRegistrar")
  (global-name "com.apple.audio.AudioSession")
  (global-name "com.apple.audio.audiohald")
  (global-name "com.apple.audio.coreaudiod")
  (global-name "com.apple.audioanalyticsd"))

; USB Devices
(allow iokit-open-user-client
  (iokit-user-client-class
    "IOHIDParamUserClient"
    "IOHIDLibUserClient"
    "IOUSBDeviceUserClientV2"
    "IOUSBInterfaceUserClientV3"))

; Camera
(allow device-camera)
(allow mach-lookup
  (global-name
    "com.apple.applecamerad"
    "com.apple.appleh13camerad"
    "com.apple.cmio.registerassistantservice"
    "com.apple.cmio.registerassistantservice.system-extensions"))

; Controllers
(allow mach-lookup
  (global-name
    "com.apple.GameController.gamecontrolleragentd"
    "com.apple.GameController.gamecontrollerd.app"
    "com.apple.GameController.gamecontrollerd.haptics"
    "com.apple.GameController.gamecontrollerd"))
(allow user-preference-read
  (preference-domain "com.apple.GameController"))
(allow iokit-open-user-client
  iokit-set-properties
    (iokit-user-client-class "AppleGCSyntheticDeviceUserClient"))

; Audio Input/Output
(allow device-microphone)
(allow iokit-open-user-client
  (require-all
    (iokit-connection "AppleHDAEngineInput")
      (iokit-user-client-class
        "IOAudioControlUserClient"
        "IOAudioEngineUserClient")))
(allow mach-lookup
  (xpc-service-name "com.apple.audio.AudioConverterService")
  (global-name "com.apple.cmio.registerassistantservice.system-extensions")
  (global-name "com.apple.relatived.public")
  (global-name "com.apple.relatived.status")
  (global-name "com.apple.relatived.tempest"))
"#;

static PROTECT: &str = r#"
(deny network-outbound (literal "/private/var/run/cupsd"))
(deny network-outbound (remote ip "localhost:631"))
(deny file-write-xattr (xattr "com.apple.quarantine") (with no-log))
(deny file-read-xattr file-write-xattr (xattr-prefix "com.apple.security.private."))
"#;

static NETWORK: &str = r#"
(system-network)
(allow network-outbound (literal "/private/var/run/mDNSResponder"))
(allow network-outbound (remote ip))
(allow network-inbound (local ip))
(allow mach-lookup
  (global-name
    "com.apple.NetworkDiagnostic.agent"
    "com.apple.WebKit.PluginAgent"
    "com.apple.airportd"
    "com.apple.cfnetwork.AuthBrokerAgent"
    "com.apple.cfnetwork.cfnetworkagent"
    "com.apple.corewlan-xpc"
    "com.apple.nesessionmanager.content-filter"
    "com.apple.networkserviceproxy.fetch-token"
    "com.apple.nsurlsessiond"
    "com.apple.SecurityServer" ; HTTPS certificates
    "com.apple.SystemConfiguration.DNSConfiguration"
    "com.apple.SystemConfiguration.NetworkInformation"))
"#;

// static ALLOWED_ENV_VARS: Lazy<FxHashSet<&'static OsStr>> = Lazy::new(|| {
//     [
//         "TMPDIR", "PATH", "HOME", "LANG", "LC_ALL", "TERM", "USER", "USERNAME",
//     ]
//     .iter()
//     .map(OsStr::new)
//     .collect()
// });

// pub fn should_pass_env_var(var: &OsStr) -> bool {
//     return ALLOWED_ENV_VARS.contains(var);
// }
