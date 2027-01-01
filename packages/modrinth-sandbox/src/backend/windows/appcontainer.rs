use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fs::OpenOptions,
    io::{Error, ErrorKind},
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    sync::Arc,
};

use tracing::info;
use windows::{
    Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND,
            ERROR_INSUFFICIENT_BUFFER, ERROR_PATH_NOT_FOUND, ERROR_PIPE_BUSY,
            ERROR_SUCCESS, GetLastError, HANDLE, LocalFree, WIN32_ERROR,
        },
        NetworkManagement::WindowsFirewall::{
            NetworkIsolationGetAppContainerConfig,
            NetworkIsolationSetAppContainerConfig,
        },
        Security::{
            ACCESS_ALLOWED_ACE, ACCESS_DENIED_ACE, ACE_HEADER, ACL,
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSidToSidW,
                EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW,
                GetSecurityInfo, NO_MULTIPLE_TRUSTEE, REVOKE_ACCESS,
                SE_FILE_OBJECT, SE_KERNEL_OBJECT, SE_OBJECT_TYPE,
                SE_REGISTRY_KEY, SE_WINDOW_OBJECT, SET_ACCESS,
                SetEntriesInAclW, SetNamedSecurityInfoW, SetSecurityInfo,
                TRUSTEE_IS_GROUP, TRUSTEE_IS_SID, TRUSTEE_W,
            },
            CONTAINER_INHERIT_ACE, CreateWellKnownSid,
            DACL_SECURITY_INFORMATION, DeriveCapabilitySidsFromName, EqualSid,
            FAILED_ACCESS_ACE_FLAG, FreeSid, GENERIC_MAPPING, GetAce,
            GetSecurityDescriptorControl, INHERIT_ONLY_ACE, INHERITED_ACE,
            InitializeSecurityDescriptor,
            Isolation::{
                CreateAppContainerProfile,
                DeriveAppContainerSidFromAppContainerName,
                GetAppContainerFolderPath,
            },
            MapGenericMask, NO_INHERITANCE, OBJECT_INHERIT_ACE,
            PSECURITY_DESCRIPTOR, PSID, SE_DACL_AUTO_INHERIT_REQ,
            SE_DACL_AUTO_INHERITED, SE_DACL_PROTECTED, SECURITY_CAPABILITIES,
            SECURITY_DESCRIPTOR_CONTROL, SID_AND_ATTRIBUTES,
            SUCCESSFUL_ACCESS_ACE_FLAG, SetFileSecurityW,
            SetSecurityDescriptorControl, SetSecurityDescriptorDacl,
            WELL_KNOWN_SID_TYPE, WinBuiltinAnyPackageSid,
            WinCapabilityInternetClientServerSid,
            WinCapabilityInternetClientSid,
            WinCapabilityPrivateNetworkClientServerSid,
        },
        Storage::FileSystem::{
            CreateFileW, DELETE, FILE_ACCESS_RIGHTS, FILE_ALL_ACCESS,
            FILE_CREATE_PIPE_INSTANCE, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
            FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            FILE_TRAVERSE, OPEN_EXISTING, READ_CONTROL, WRITE_DAC,
        },
        System::{
            Com::CoTaskMemFree,
            Memory::{GetProcessHeap, HEAP_FLAGS, HeapFree},
            Pipes::WaitNamedPipeW,
            Registry::{KEY_ALL_ACCESS, KEY_EXECUTE, KEY_READ, KEY_WRITE},
            StationsAndDesktops::OpenWindowStationW,
            SystemInformation::GetTickCount64,
            SystemServices::{
                ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE,
                SE_GROUP_ENABLED, SECURITY_DESCRIPTOR_REVISION,
            },
            Threading::PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
        },
        UI::WindowsAndMessaging::WINSTA_WRITEATTRIBUTES,
    },
    core::{HRESULT, PCWSTR, PWSTR},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use async_trait::async_trait;
use derive_more::Debug;
use parking_lot::Mutex;
use uuid::Uuid;

use crate::{
    SandboxArg, SandboxCommand, SandboxExitStatus,
    backend::{
        Backend, ExposedPath, SandboxChild, SandboxChildOp, SandboxEnv,
        SandboxHandle, SandboxHandleOp, pathset::ReadWritePathSet,
        windows::acl::is_named_pipe_path,
    },
    helper::MakeHelper,
    path_access::{PathPermission, PathRule, PathRules},
    util::to_wide,
};

use super::{
    NamedSlotGuard, WindowsChild,
    acl::{AppliedAclLedger, Grant, GrantKind, PermissionType, paths_equal},
    drag_intercept::DragInterceptHandle,
    linking::try_link_from_real_to_sandbox,
};

#[derive(Debug)]
pub struct AppContainer;

#[async_trait]
impl Backend for AppContainer {
    async fn init(make_helper: MakeHelper) -> Result<Box<dyn SandboxEnv>> {
        Ok(Box::new(AppContainerEnv {
            make_helper,
            job_handle: super::create_job_object()
                .context("error creating job object")?,
            null_device: super::open_null_device()
                .context("error opening null device")?,
        }))
    }
}

#[derive(Clone, Debug)]
#[debug("AppContainerEnv")]
pub struct AppContainerEnv {
    make_helper: MakeHelper,
    job_handle: HANDLE,
    null_device: HANDLE,
}

// HANDLE can be sent across threads despite containing *mut c_void
unsafe impl Send for AppContainerEnv {}
unsafe impl Sync for AppContainerEnv {}

#[async_trait]
impl SandboxEnv for AppContainerEnv {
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
    env: &AppContainerEnv,
    mut command: SandboxCommand,
) -> Result<crate::SandboxChild> {
    let (effective_sandbox_name, slot_guard) =
        acquire_app_container_name(command.sandbox_name.as_os_str())
            .context("acquiring AppContainer name")?;
    command.on_finish.push(Box::new(move || drop(slot_guard)));
    let app_container_sid = create_app_container(
        effective_sandbox_name.as_os_str(),
        command.sandbox_description.as_os_str(),
    )
    .context("creating app container profile")?;
    scopeguard::defer! {
        unsafe { FreeSid(app_container_sid) };
    }

    let app_container_sid_string =
        app_container_sid_to_string(&app_container_sid)
            .context("app container sid to string")?;
    let acl_ledger = AppliedAclLedger::open(&app_container_sid_string)
        .context("opening AppContainer ACL ledger")?;

    let app_container_folder =
        get_app_container_folder(&app_container_sid_string)
            .context("getting folder for app container")?;
    let temp = app_container_folder.join("Temp");
    let sandbox_home = app_container_folder.join("Home");
    for path in [&temp, &sandbox_home] {
        std::fs::create_dir_all(path).with_context(|| {
            format!("creating AppContainer storage directory {path:?}")
        })?;
    }

    // The sandbox always has access to this
    command
        .path_rules
        .push(PathRule::Unblock(app_container_folder.clone()));
    let (path_set, path_rules) = command
        .take_paths()
        .context("getting paths from sandbox command")?;
    let real_home = std::env::home_dir();
    let home = real_home
        .clone()
        .filter(|home| path_set.can_write(home.clone()))
        .unwrap_or_else(|| sandbox_home.clone());

    if command.is_jvm {
        let mut user_home = OsString::from("-Duser.home=");
        user_home.push(&home);
        command.args.insert(0, user_home.into());

        let mut java_temp_argument = OsString::from("-Djava.io.tmpdir=");
        java_temp_argument.push(&temp);
        command.args.insert(0, java_temp_argument.into());
    }

    // Note: Windows itself will also change a few environment variables, notably: LOCALAPPDATA, TEMP and TMP
    // It might be tempting to try changing APPDATA to point to an isolated directory, but this is wrong
    // Windows relies on the APPDATA variable in order to set up the appcontainer correctly.
    // We redirect HOME since some mods might have dependencies which write temp files to home, e.g.
    // Flashback's javacpp dependency writes to $HOME/.javacpp
    command.extra_environment.extend([
        ("HOME".into(), home.clone().into()),
        ("USERPROFILE".into(), home.clone().into()),
        ("HOMEDRIVE".into(), "".into()),
        ("HOMEPATH".into(), home.clone().into()),
    ]);

    let environment = command.take_environment();

    let mut owned_capabilities: Vec<OwnedCapability> = Vec::new();

    if command.allow_network {
        owned_capabilities.push(
            OwnedCapability::new(WinCapabilityInternetClientSid)
                .context("creating WinCapabilityInternetClientSid")?,
        );
        owned_capabilities.push(
            OwnedCapability::new(WinCapabilityInternetClientServerSid)
                .context("creating WinCapabilityInternetClientServerSid")?,
        );
        owned_capabilities.push(
            OwnedCapability::new(WinCapabilityPrivateNetworkClientServerSid)
                .context(
                    "creating WinCapabilityPrivateNetworkClientServerSid",
                )?,
        );
    }

    let mut capabilities = owned_capabilities
        .iter_mut()
        .map(|cap| SID_AND_ATTRIBUTES {
            Sid: cap.as_psid(),
            Attributes: SE_GROUP_ENABLED as u32,
        })
        .collect::<Vec<_>>();

    // Ideally we could just add the appcontainer's sid to winsta0 directly,
    // but for some reason this triggers a bug in chrome.
    // See https://github.com/Moulberry/PandoraLauncher/issues/415

    let mut group_sids = std::ptr::null_mut();
    let mut group_sid_count = 0;
    let mut capability_sids = std::ptr::null_mut();
    let mut capability_sid_count = 0;
    unsafe {
        DeriveCapabilitySidsFromName(
            windows::core::w!(
                "modrinth.grantWinstaWriteAttributesCapability_ikU1gY09aHdb3PsX"
            ),
            &raw mut group_sids,
            &raw mut group_sid_count,
            &raw mut capability_sids,
            &raw mut capability_sid_count,
        )
        .context("creating capability sid for modrinth winsta capability")?
    };

    if capability_sid_count == 0 {
        tracing::error!(
            "DeriveCapabilitySidsFromName returned 0 for capabilitysidcount"
        );
    } else if capability_sids.is_null() {
        tracing::error!(
            "DeriveCapabilitySidsFromName returned null for capability_sids"
        );
    } else {
        let derived_sid = unsafe { capability_sids.read() };
        if let Err(err) = add_writeattributes_to_winsta(&derived_sid) {
            tracing::error!("Unable to set WINSTA_WRITEATTRIBUTES: {err}");
        } else {
            capabilities.push(SID_AND_ATTRIBUTES {
                Sid: derived_sid,
                Attributes: SE_GROUP_ENABLED as u32,
            });
        }
    }

    scopeguard::defer! {
        // https://github.com/microsoft/Windows-universal-samples/blob/082195895276903b6630d5cb4d03c9d365ec210c/Samples/CustomCapability/Service/Server/RpcServer.cpp#L33
        if !group_sids.is_null() {
            for i in 0..group_sid_count {
                let group_sid = unsafe { group_sids.offset(i as isize).read() };
                unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(group_sid.0))) };
            }
            unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(group_sids.cast()))) };
        }
        if !capability_sids.is_null() {
            for i in 0..capability_sid_count {
                let group_sid = unsafe { capability_sids.offset(i as isize).read() };
                unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(group_sid.0))) };
            }
            unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(capability_sids.cast()))) };
        }
    }

    let security_capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: app_container_sid,
        Capabilities: capabilities.as_mut_ptr(),
        CapabilityCount: capabilities.len() as u32,
        ..Default::default()
    };

    let attribute_list = vec![super::ProcThreadAttribute {
        attribute: PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
        value: &raw const security_capabilities as *const _,
        size: size_of::<SECURITY_CAPABILITIES>(),
    }];

    for path in &command.ensure_dirs_exist {
        std::fs::create_dir_all(path)
            .with_context(|| anyhow!("creating directory {path:?}"))?;
    }
    if let Some(working_directory) = &command.working_directory {
        _ = std::fs::create_dir_all(working_directory);
    }

    {
        // This code attempts to links files from $HOME and $LOCALAPPDATA.
        // This is because many applications might try to use these environment variables to find files
        // For example, openvr stores stuff at $LOCALAPPDATA/openvr
        // The problem is that the sandbox moves $HOME and $LOCALAPPDATA, so these files can no longer be found
        // The solution is to create a junction inside the sandboxed folder pointing to the real folder, thus
        // $LOCALAPPDATA/openvr points to the real $LOCALAPPDATA/openvr outside the sandbox.

        let working_directory = command
            .working_directory
            .clone()
            .or_else(|| std::env::current_dir().ok())
            .and_then(|path| path.canonicalize().ok());
        let canonicalized_paths = path_set
            .iter_topmost_read_or_write()
            .filter_map(|path| path.canonicalize().ok())
            .collect::<Vec<_>>();

        if let Some(real_home) = &real_home
            && home == sandbox_home
            && let Ok(real_home) = real_home.canonicalize()
            && let Ok(sandbox_home) = sandbox_home.canonicalize()
        {
            let env_appdata = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .and_then(|path| path.canonicalize().ok());
            let explicit_appdata =
                real_home.join("AppData").canonicalize().ok();

            for path in &canonicalized_paths {
                // AppData is inside home, but we don't want to link it. Any file in AppData is probably discovered through
                // $APPDATA instead of $HOME, so relocating it isn't needed
                if let Some(env_appdata) = &env_appdata
                    && path.starts_with(env_appdata)
                {
                    continue;
                }
                if let Some(explicit_appdata) = &explicit_appdata
                    && path.starts_with(explicit_appdata)
                {
                    continue;
                }
                if let Some(working_directory) = &working_directory
                    && path.starts_with(working_directory)
                {
                    continue;
                }

                if let Err(err) = try_link_from_real_to_sandbox(
                    path,
                    &real_home,
                    &sandbox_home,
                ) {
                    tracing::warn!(
                        "unable to link {path:?} into sandbox home: {err:#}"
                    );
                }
            }
        }

        if let Some(real_local_appdata) =
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            && let Ok(real_local_appdata) = real_local_appdata.canonicalize()
            && let Ok(app_container_folder) =
                app_container_folder.canonicalize()
        {
            for path in &canonicalized_paths {
                if let Some(working_directory) = &working_directory
                    && path.starts_with(working_directory)
                {
                    continue;
                }

                if let Err(err) = try_link_from_real_to_sandbox(
                    path,
                    &real_local_appdata,
                    &app_container_folder,
                ) {
                    tracing::warn!(
                        "unable to link {path:?} into sandbox localappdata: {err:#}"
                    );
                }
            }
        }
    }

    let mut parents_to_add: HashSet<std::path::PathBuf> = HashSet::default();
    if let Some(app_container_parent) = app_container_folder.parent() {
        parents_to_add.insert(app_container_parent.to_path_buf());
    }
    if let Ok(canonical_app_container_folder) =
        app_container_folder.canonicalize()
        && let Some(canonical_app_container_parent) =
            canonical_app_container_folder.parent()
    {
        parents_to_add.insert(canonical_app_container_parent.to_path_buf());
    }
    for path in path_set.iter_topmost_read_or_write() {
        if is_named_pipe_path(path) {
            continue;
        }
        if let Some(parent) = path.parent() {
            parents_to_add.insert(parent.to_path_buf());
        }
    }

    let mut parents: HashSet<std::path::PathBuf> = HashSet::default();
    loop {
        let taken = std::mem::take(&mut parents_to_add);
        if taken.is_empty() {
            break;
        }
        for to_add in taken {
            if path_set.can_read(to_add.clone()) {
                continue;
            }
            let parent = to_add.parent().map(Path::to_path_buf);
            if parents.insert(to_add)
                && let Some(parent) = parent
            {
                parents_to_add.insert(parent);
            }
        }
    }

    // Read-only directories can contain a read-write, but not vice-versa. So we bind read then write
    let mut instance_grants = Vec::new();
    for path in path_set.iter_read_only() {
        instance_grants.extend(
            Grant::from_path(path, PermissionType::Read)
                .with_context(|| anyhow!("creating read grant for {path:?}"))?,
        );
    }
    for path in path_set.iter_read_write() {
        instance_grants.extend(
            Grant::from_path(path, PermissionType::Write).with_context(
                || anyhow!("creating write grant for {path:?}"),
            )?,
        );
    }
    for path in parents {
        instance_grants.extend(
            Grant::from_path(&path, PermissionType::Traverse).with_context(
                || anyhow!("creating traverse grant for {path:?}"),
            )?,
        );
    }

    instance_grants.extend(
        command
            .registry_read_keys
            .iter()
            .filter_map(|key| Grant::from_registry_key(key)),
    );

    let locked_acl_ledger = acl_ledger
        .lock()
        .context("locking AppContainer ACL ledger")?;
    let mut prepared = locked_acl_ledger
        .prepare(instance_grants)
        .context("preparing AppContainer ACL instance")?;

    // Now that we have the mutex, clean up temp folder if there are no other running instances
    if prepared.is_only_alive_instance()
        && let Ok(read_dir) = std::fs::read_dir(&temp)
    {
        for entry in read_dir {
            let Ok(entry) = entry else {
                break;
            };
            let path = entry.path();
            if std::fs::remove_dir_all(&path).is_err() {
                _ = std::fs::remove_file(&path);
            }
        }
    }

    let mut parents_to_elevate = Vec::new();
    let mut read_paths_to_elevate = Vec::new();
    let mut write_paths_to_elevate = Vec::new();
    let mut remove_paths_to_elevate = Vec::new();
    let mut not_revoked = Vec::new();

    for grant in prepared.old_effective() {
        if !prepared
            .desired_effective()
            .iter()
            .any(|desired| paths_equal(&desired.path, &grant.path))
        {
            let path = PathBuf::from(&grant.path);
            // This has to be checked before revoking, since a failure could remove it
            // from the path but not from everything inside of it
            let was_listed =
                is_grant_listed(&app_container_sid, grant).unwrap_or(true);
            if let Err(err) = revoke_grant(&app_container_sid, grant)
                && was_listed
            {
                if grant.kind == GrantKind::File && is_access_denied(&err) {
                    remove_paths_to_elevate.push(path);
                } else {
                    tracing::warn!(
                        "unable to revoke sandbox access from {path:?}: {err:#}"
                    );
                    not_revoked.push(grant.clone());
                }
            }
        }
    }

    // Create SID for ALL_APPLICATION_PACKAGES (not a capability but it uses the same system)
    let mut all_application_packages =
        OwnedCapability::new(WinBuiltinAnyPackageSid)
            .context("creating ALL_APPLICATION_PACKAGES sid")?;

    for grant in prepared.desired_effective() {
        let mut grant = grant.clone();

        let path = PathBuf::from(&grant.path);

        // Check our own permissions before granting access to the appcontainer
        if grant.kind == GrantKind::File && !is_named_pipe_path(&path) {
            if grant.permission == PermissionType::Write
                && !can_access_ourselves(&path, grant.permission)
            {
                tracing::warn!(
                    "unable to grant sandbox write access to {path:?}, since we can't write to it ourselves, falling back to read access"
                );
                grant.permission = PermissionType::Read;
            }
            if !can_access_ourselves(&path, grant.permission) {
                tracing::warn!(
                    "unable to grant sandbox {:?} access to {path:?}, since we don't have access ourselves",
                    grant.permission
                );
                continue;
            }
        }

        if let Ok(aces) = find_aces(
            &all_application_packages.as_psid(),
            &path,
            object_type(grant.kind),
            false,
        ) {
            let mut desired_access =
                access_rights(&path, grant.kind, grant.permission);
            let mut missing_permissions_self = desired_access;
            let mut missing_permissions_children = if should_use_inheritable_ace(
                &path,
                grant.kind,
                grant.permission,
            ) {
                desired_access
            } else {
                0
            };
            let mut blocked = false;
            for ace in &aces {
                if ace.ace_type == ACCESS_ALLOWED_ACE_TYPE {
                    const INHERIT_ALL: u32 =
                        OBJECT_INHERIT_ACE.0 | CONTAINER_INHERIT_ACE.0;
                    let inherit_flags = ace.flags
                        & !(INHERITED_ACE
                            | SUCCESSFUL_ACCESS_ACE_FLAG
                            | FAILED_ACCESS_ACE_FLAG)
                            .0;
                    if inherit_flags == INHERIT_ALL {
                        missing_permissions_self &= !ace.mask;
                        missing_permissions_children &= !ace.mask;
                    } else if inherit_flags == INHERIT_ALL | INHERIT_ONLY_ACE.0
                    {
                        missing_permissions_children &= !ace.mask;
                    } else if inherit_flags & !INHERIT_ALL == NO_INHERITANCE.0 {
                        missing_permissions_self &= !ace.mask;
                    }
                } else if ace.ace_type == ACCESS_DENIED_ACE_TYPE
                    && (ace.mask & desired_access) != 0
                {
                    let read_access_rights =
                        access_rights(&path, grant.kind, PermissionType::Read);
                    if grant.permission == PermissionType::Write
                        && (ace.mask & read_access_rights) == 0
                    {
                        // Write is blocked for ALL_APPLICATION_PACKAGES, but read isn't. Downgrade
                        grant.permission = PermissionType::Read;
                        desired_access = read_access_rights;
                        missing_permissions_self &= desired_access;
                        missing_permissions_children &= desired_access;
                    } else {
                        // If a permission we want has been explicitly denied for ALL_APPLICATION_PACKAGES,
                        // we skip applying the ACL (even if the deny is inherited and our acl would override it)
                        blocked = true;
                        break;
                    }
                }
            }
            if blocked {
                tracing::warn!(
                    "skipping sandbox grant to {path:?} since there is an ALL_APPLICATION_PACKAGES ACE with ACCESS_DENIED on the path"
                );
                continue;
            }
            if missing_permissions_self == 0
                && missing_permissions_children == 0
            {
                // Check if we still need to remove a stronger permission
                if let Ok(aces) = find_aces(
                    &app_container_sid,
                    &path,
                    object_type(grant.kind),
                    true,
                ) && !aces.is_empty()
                {
                    let mut need_to_revoke = false;
                    for ace in aces {
                        if ace.ace_type == ACCESS_ALLOWED_ACE_TYPE
                            && (ace.mask & !desired_access) != 0
                        {
                            need_to_revoke = true;
                            break;
                        }
                    }
                    if need_to_revoke {
                        // recursive_when_no_entry false is fine since we're only doing this to remove the existing ace
                        // we just found. If somehow that ace disappears between now and the revoke then there's no point
                        // in doing it recursively
                        let revoke_result = remove_from_acl(
                            &app_container_sid,
                            &path,
                            object_type(grant.kind),
                            false,
                        );
                        if let Err(err) = revoke_result {
                            if grant.kind == GrantKind::File
                                && is_access_denied(&err)
                            {
                                remove_paths_to_elevate.push(path);
                            } else {
                                tracing::warn!(
                                    "unable to revoke sandbox access from {path:?}: {err:#}"
                                );
                            }
                        }
                    }
                }

                // All the permissions we want are already granted for ALL_APPLICATION_PACKAGES
                // so we don't need to apply our own grant
                continue;
            }
        }

        if let Err(err) = apply_grant(&app_container_sid, &grant) {
            if grant.kind == GrantKind::RegistryKey {
                tracing::warn!(
                    "unable to grant sandbox access to registry key {path:?}: {err:#}"
                );
            } else if is_access_denied(&err) {
                // Otherwise the user would be prompted for every launch
                if is_already_granted(
                    &app_container_sid,
                    grant.kind,
                    &path,
                    grant.permission,
                )
                .unwrap_or(false)
                {
                    continue;
                }
                match grant.permission {
                    PermissionType::Traverse => parents_to_elevate.push(path),
                    PermissionType::Read => read_paths_to_elevate.push(path),
                    PermissionType::Write => write_paths_to_elevate.push(path),
                }
            } else {
                return Err(err).with_context(|| {
                    format!("granting sandbox access to {path:?}")
                });
            }
        }
    }

    let mut need_set_network_isolation_elevated = false;
    if command.allow_network
        && let Err(err) = try_set_network_isolation(&app_container_sid)
    {
        if is_access_denied(&err) {
            info!("lacking permission to allow localhost access, elevating");
            need_set_network_isolation_elevated = true;
        } else {
            return Err(err)
                .context("configuring AppContainer network isolation");
        }
    }

    if !parents_to_elevate.is_empty()
        || !read_paths_to_elevate.is_empty()
        || !write_paths_to_elevate.is_empty()
        || !remove_paths_to_elevate.is_empty()
        || need_set_network_isolation_elevated
    {
        let mut arguments = Vec::<SandboxArg>::new();
        arguments.push(effective_sandbox_name.clone());
        arguments.push(if need_set_network_isolation_elevated {
            "true".into()
        } else {
            "false".into()
        });
        arguments.push(
            std::env::join_paths(parents_to_elevate)
                .context("joining parent paths")?
                .into(),
        );
        arguments.push(
            std::env::join_paths(read_paths_to_elevate)
                .context("joining read paths")?
                .into(),
        );
        arguments.push(
            std::env::join_paths(write_paths_to_elevate)
                .context("joining write paths")?
                .into(),
        );
        arguments.push(
            std::env::join_paths(remove_paths_to_elevate)
                .context("joining remove paths")?
                .into(),
        );

        info!(?arguments, "spawning elevated helper command");
        let mut elevated = super::runas::spawn(env.make_helper, arguments)
            .context("spawning elevated helper command")?;
        let elevated_status = elevated
            .blocking_wait()
            .context("running elevated helper")?;
        info!("elevated helper command finished: {elevated_status}");
        anyhow::ensure!(
            elevated_status.success(),
            "elevated helper failed with {elevated_status}"
        );
    }

    prepared
        .finalize_pruning(&not_revoked)
        .context("finalizing AppContainer ACL pruning")?;

    let (pipes, child) = super::spawn(
        command.executable.clone(),
        std::mem::take(&mut command.args),
        environment,
        command.stdin,
        command.stdout,
        command.stderr,
        command.working_directory,
        env.job_handle,
        env.null_device,
        attribute_list,
    )
    .context("spawning child")?;
    let process_identity = child
        .process_identity()
        .context("reading spawned child process identity")?;
    let acl_instance_id = prepared.id();
    prepared
        .activate(process_identity)
        .context("activating AppContainer ACL instance")?;
    drop(prepared);

    let handle = WindowsSandboxHandle {
        path_set: Arc::new(Mutex::new(path_set)),
        path_rules: Arc::new(path_rules),
        app_container_sid: Arc::new(app_container_sid_string),
        acl_instance_id,
        expose_lock: Arc::new(Mutex::new(())),
    };
    let drag_intercept = start_drag_intercept(
        &child,
        &command.sandbox_name.as_os_str().to_string_lossy(),
        handle.clone(),
    );

    let mut child = crate::SandboxChild {
        stdin: pipes.stdin,
        stdout: pipes.stdout,
        stderr: pipes.stderr,
        on_finish: command.on_finish,
        handle: SandboxHandle::AppContainer(handle),
        imp: SandboxChild::AppContainer(AppContainerChild {
            _drag_intercept: drag_intercept,
            child,
        }),
    };

    for on_start in command.on_start {
        (on_start)(&mut child);
    }

    Ok(child)
}

fn start_drag_intercept(
    child: &WindowsChild,
    name: &str,
    sandbox: WindowsSandboxHandle,
) -> Option<DragInterceptHandle> {
    match DragInterceptHandle::start(child.id()?, name, sandbox) {
        Ok(handle) => Some(handle),
        Err(err) => {
            tracing::error!("unable to start drag intercept: {err:#}");
            None
        }
    }
}

#[derive(Debug)]
pub(crate) struct AppContainerChild {
    /// Must be dropped before `child`, as its process ID can be reused after that.
    _drag_intercept: Option<DragInterceptHandle>,
    child: WindowsChild,
}

#[async_trait]
impl SandboxChildOp for AppContainerChild {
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

#[derive(Clone)]
pub struct WindowsSandboxHandle {
    path_set: Arc<Mutex<ReadWritePathSet>>,
    path_rules: Arc<PathRules>,
    app_container_sid: Arc<OsString>,
    acl_instance_id: Uuid,
    expose_lock: Arc<Mutex<()>>,
}

impl std::fmt::Debug for WindowsSandboxHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsSandboxHandle")
            .finish_non_exhaustive()
    }
}

impl SandboxHandleOp for WindowsSandboxHandle {
    fn expose_path(
        &self,
        path: &Path,
        permission: PathPermission,
    ) -> Result<ExposedPath> {
        let is_accessible = |path: &Path, permission| match permission {
            PathPermission::ReadOnly => self.is_path_readable(path),
            PathPermission::ReadWrite => self.is_path_writable(path),
        };

        if is_accessible(path, permission) {
            return Ok(ExposedPath::Direct);
        }

        let permission = permission.min(
            self.path_rules
                .calculate_expose_permission(path)
                .context("calculating expose permission")?,
        );

        if permission == PathPermission::ReadWrite {
            // Try create an empty file if one doesn't exist yet
            // Save dialogs return paths which may not exist, creating
            // an empty file allows us to grant permission to that file
            // rather than the whole parent directory
            match OpenOptions::new().write(true).create_new(true).open(path) {
                Ok(_) => {}
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
                Err(err) => {
                    return Err(err).with_context(|| {
                        format!("creating empty file {path:?}")
                    });
                }
            }
        }

        let original_path = path;
        let path = path
            .canonicalize()
            .with_context(|| format!("canonicalizing path {path:?}"))?;

        let simplified = strip_verbatim_prefix(&path);
        let exposed = if paths_equal(
            &simplified.to_string_lossy(),
            &strip_verbatim_prefix(original_path).to_string_lossy(),
        ) {
            ExposedPath::Direct
        } else {
            ExposedPath::Proxied(simplified)
        };

        // Grants on directories are inherited by everything inside them, so
        // granting a whole drive would be extremely slow and far too broad
        ensure!(
            path.parent().is_some(),
            "refusing to expose a drive root: {path:?}"
        );

        let _expose_guard = self.expose_lock.lock();

        if is_accessible(&path, permission) {
            return Ok(exposed);
        }

        let mut grants =
            vec![Grant::from_path(&path, permission.into())?.ok_or_else(
                || anyhow!("unable to canonicalize path: {path:?}"),
            )?];
        let mut parent = path.parent();
        while let Some(parent_path) = parent {
            grants.extend(Grant::from_path(
                parent_path,
                PermissionType::Traverse,
            )?);
            parent = parent_path.parent();
        }

        let acl_ledger = AppliedAclLedger::open(&self.app_container_sid)
            .context("opening AppContainer ACL ledger")?;
        let sid = to_wide(&*self.app_container_sid);
        let mut app_container_sid = PSID::default();
        unsafe {
            ConvertStringSidToSidW(
                PCWSTR(sid.as_ptr()),
                &raw mut app_container_sid,
            )
            .context("converting app container string sid to sid")?
        };
        ensure!(
            !app_container_sid.is_invalid(),
            "ConvertStringSidToSidW returned invalid SID"
        );
        scopeguard::defer! {
            unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(app_container_sid.0))) };
        }

        acl_ledger
            .add_grants(
                self.acl_instance_id,
                grants,
                |grant| {
                    apply_grant(&app_container_sid, grant).with_context(|| {
                        format!("applying grant for {:?}", grant.path)
                    })
                },
                |grant| {
                    revoke_grant(&app_container_sid, grant).with_context(|| {
                        format!("revoking grant on {:?}", grant.path)
                    })
                },
            )
            .context("adding dynamic AppContainer ACL grants")?;

        let mut path_set = self.path_set.lock();
        match permission {
            PathPermission::ReadOnly => path_set.insert_readable(path),
            PathPermission::ReadWrite => path_set.insert_writable(path),
        };
        Ok(exposed)
    }

    fn is_path_readable(&self, path: &Path) -> bool {
        self.path_set.lock().can_read(path.to_path_buf())
    }

    fn is_path_writable(&self, path: &Path) -> bool {
        self.path_set.lock().can_write(path.to_path_buf())
    }

    fn is_path_blocked(&self, path: &Path) -> bool {
        self.path_rules.is_blocked(path)
    }
}

/// Some applications, including Java, don't support the verbatim prefix that
/// canonical paths have.
pub(super) fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let Some(path_str) = path.to_str() else {
        return path.to_owned();
    };
    if let Some(rest) = path_str.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = path_str.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_owned()
    }
}

struct OwnedCapability {
    sid_alloc: Vec<u8>,
}

impl OwnedCapability {
    pub fn new(known: WELL_KNOWN_SID_TYPE) -> Result<Self> {
        let mut size = 0;
        let result =
            unsafe { CreateWellKnownSid(known, None, None, &raw mut size) };
        if result
            != Err(windows::core::Error::from_hresult(HRESULT::from_win32(
                ERROR_INSUFFICIENT_BUFFER.0,
            )))
        {
            result?;
        }
        let mut sid_alloc = vec![0; size as usize];
        unsafe {
            CreateWellKnownSid(
                known,
                None,
                Some(PSID(sid_alloc.as_mut_ptr() as *mut _)),
                &raw mut size,
            )?
        };
        Ok(Self { sid_alloc })
    }

    pub fn as_psid(&mut self) -> PSID {
        PSID(self.sid_alloc.as_mut_ptr() as *mut _)
    }
}

fn app_container_sid_to_string(app_container_sid: &PSID) -> Result<OsString> {
    let mut string_sid = PWSTR::default();
    unsafe { ConvertSidToStringSidW(*app_container_sid, &raw mut string_sid)? };
    if string_sid.is_null() {
        return Err(anyhow!("ConvertSidToStringSidW returned a null SID"));
    }
    scopeguard::defer! {
        unsafe {
            LocalFree(Some(windows::Win32::Foundation::HLOCAL(
                string_sid.0.cast(),
            )))
        };
    }

    Ok(OsString::from_wide(unsafe { string_sid.as_wide() }))
}

fn get_app_container_folder(app_container_sid: &OsStr) -> Result<PathBuf> {
    let string_sid = to_wide(app_container_sid);
    let folder =
        unsafe { GetAppContainerFolderPath(PCWSTR(string_sid.as_ptr()))? };
    if folder.is_null() {
        return Err(anyhow!("GetAppContainerFolderPath returned a null path"));
    }
    scopeguard::defer! {
        unsafe { CoTaskMemFree(Some(folder.0.cast())) };
    }

    Ok(PathBuf::from(OsString::from_wide(unsafe {
        folder.as_wide()
    })))
}

fn acquire_app_container_name(
    sandbox_name: &OsStr,
) -> Result<(SandboxArg, NamedSlotGuard)> {
    for slot in 0..16 {
        let mut name = sandbox_name.to_owned();
        if slot > 0 {
            name.push(format!("-{slot}"));
        }
        let mut slot_name =
            OsString::from(r"Global\MinecraftSandboxContainer-");
        slot_name.push(&name);
        if let Some(guard) = NamedSlotGuard::try_acquire(&to_wide(&slot_name))
            .with_context(|| {
            format!("acquiring AppContainer slot {slot}")
        })? {
            return Ok((name.into(), guard));
        }
    }
    bail!("all AppContainers for {sandbox_name:?} are in use")
}

fn create_app_container(
    name: &OsStr,
    description: &OsStr,
) -> windows::core::Result<PSID> {
    let encoded_name = to_wide(name);
    let encoded_description = to_wide(description);

    let mut result = unsafe {
        CreateAppContainerProfile(
            PCWSTR(encoded_name.as_ptr()),
            PCWSTR(encoded_name.as_ptr()),
            PCWSTR(encoded_description.as_ptr()),
            None,
        )
    };

    if result
        == Err(windows::core::Error::from_hresult(HRESULT::from_win32(
            ERROR_ALREADY_EXISTS.0,
        )))
    {
        result = unsafe {
            DeriveAppContainerSidFromAppContainerName(PCWSTR(
                encoded_name.as_ptr(),
            ))
        };
    }

    result
}

fn try_set_network_isolation(app_container: &PSID) -> anyhow::Result<()> {
    let mut current_count: u32 = 0;
    let mut current_containers: *mut SID_AND_ATTRIBUTES = std::ptr::null_mut();

    let result = unsafe {
        NetworkIsolationGetAppContainerConfig(
            &raw mut current_count,
            &raw mut current_containers,
        )
    };
    scopeguard::defer! {
        // https://learn.microsoft.com/en-us/windows/win32/api/netfw/nf-netfw-networkisolationgetappcontainerconfig
        let process_heap = unsafe { GetProcessHeap() };
        if let Ok(process_heap) = process_heap {
            for index in 0..current_count {
                let sid = unsafe { current_containers.offset(index as isize).read() }.Sid;
                let _ = unsafe { HeapFree(process_heap, HEAP_FLAGS(0), Some(sid.0)) };
            }
            if !current_containers.is_null() {
                let _ = unsafe { HeapFree(process_heap, HEAP_FLAGS(0), Some(current_containers as *mut _)) };
            }
        }
    }
    win32_to_result(WIN32_ERROR(result)).context("get app container config")?;

    let mut new_containers = Vec::with_capacity(current_count as usize + 1);
    for index in 0..current_count {
        let sid_and_attributes =
            unsafe { current_containers.offset(index as isize).read() };
        if unsafe { EqualSid(sid_and_attributes.Sid, *app_container) }.is_ok() {
            // Already allowed
            return Ok(());
        }

        new_containers.push(sid_and_attributes);
    }
    new_containers.push(SID_AND_ATTRIBUTES {
        Sid: *app_container,
        Attributes: 0,
    });

    let result = unsafe {
        NetworkIsolationSetAppContainerConfig(new_containers.as_slice())
    };
    win32_to_result(WIN32_ERROR(result)).context("set app container config")
}

pub(super) fn is_access_denied(err: &anyhow::Error) -> bool {
    err.downcast_ref::<windows::core::Error>()
        .map(|err| err.code() == ERROR_ACCESS_DENIED.to_hresult())
        .or_else(|| {
            err.downcast_ref::<std::io::Error>()
                .map(|err| err.kind() == ErrorKind::PermissionDenied)
        })
        .unwrap_or(false)
}

fn is_file_not_found_error(err: &anyhow::Error) -> bool {
    err.downcast_ref::<windows::core::Error>()
        .map(|err| {
            err.code() == ERROR_FILE_NOT_FOUND.to_hresult()
                || err.code() == ERROR_PATH_NOT_FOUND.to_hresult()
        })
        .or_else(|| {
            err.downcast_ref::<std::io::Error>()
                .map(|err| err.kind() == ErrorKind::NotFound)
        })
        .unwrap_or(false)
}

fn add_writeattributes_to_winsta(
    app_container: &PSID,
) -> windows::core::Result<()> {
    let winsta = unsafe {
        OpenWindowStationW(
            windows::core::w!("winsta0"),
            false,
            (READ_CONTROL | WRITE_DAC).0,
        )
    }?;
    let mut old_acl = std::ptr::null_mut();
    let err = unsafe {
        GetSecurityInfo(
            HANDLE(winsta.0),
            SE_WINDOW_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&raw mut old_acl),
            None,
            None,
        )
    };
    win32_to_result(err)?;

    let ea = EXPLICIT_ACCESS_W {
        grfAccessMode: GRANT_ACCESS,
        grfAccessPermissions: WINSTA_WRITEATTRIBUTES as u32, // Allows use of ClipCursor / SetCursorPos / etc.
        grfInheritance: NO_INHERITANCE,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_GROUP,
            ptstrName: windows::core::PWSTR(app_container.0 as *mut u16),
        },
    };

    let mut new_acl = std::ptr::null_mut();
    let err = unsafe {
        SetEntriesInAclW(Some(&[ea]), Some(old_acl), &raw mut new_acl)
    };
    win32_to_result(err)?;

    if new_acl.is_null() {
        return Err(Error::other("new acl was null").into());
    }
    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(new_acl as *mut _))) };
    }

    match acl_eq(old_acl, new_acl) {
        Ok(true) => return Ok(()),
        Ok(false) => {}
        Err(err) => {
            tracing::error!(
                "Error comparing ACL for winsta0, updating acl anyways: {err}"
            );
        }
    }

    let err = unsafe {
        SetSecurityInfo(
            HANDLE(winsta.0),
            SE_WINDOW_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(new_acl),
            None,
        )
    };
    win32_to_result(err)
}

fn access_rights(
    path: &Path,
    kind: GrantKind,
    permission: PermissionType,
) -> u32 {
    if is_named_pipe_path(path) {
        if permission == PermissionType::Write {
            // Interestingly, most discord RPC implementations open the pipe with "rw" permission
            // corresponding to FILE_GENERIC_READ | FILE_GENERIC_WRITE. In theory, removing
            // FILE_CREATE_PIPE_INSTANCE should cause the CreateFileW call to fail.
            // Instead, it seems to work just fine. I wonder if this is a special case in the kernel...
            return (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0
                & !FILE_CREATE_PIPE_INSTANCE.0;
        } else {
            return FILE_GENERIC_READ.0;
        }
    }

    const TRAVERSE_FOR_FILE: u32 = FILE_GENERIC_READ.0 | FILE_TRAVERSE.0;
    const READ_FOR_FILE: u32 = TRAVERSE_FOR_FILE | FILE_GENERIC_EXECUTE.0;
    const WRITE_FOR_FILE: u32 = READ_FOR_FILE | FILE_GENERIC_WRITE.0 | DELETE.0;

    const TRAVERSE_FOR_KEY: u32 = KEY_READ.0;
    const READ_FOR_KEY: u32 = TRAVERSE_FOR_KEY | KEY_EXECUTE.0;
    const WRITE_FOR_KEY: u32 = READ_FOR_KEY | KEY_WRITE.0;

    match kind {
        GrantKind::File => match permission {
            PermissionType::Traverse => TRAVERSE_FOR_FILE,
            PermissionType::Read => READ_FOR_FILE,
            PermissionType::Write => WRITE_FOR_FILE,
        },
        GrantKind::RegistryKey => match permission {
            PermissionType::Traverse => TRAVERSE_FOR_KEY,
            PermissionType::Read => READ_FOR_KEY,
            PermissionType::Write => WRITE_FOR_KEY,
        },
    }
}

fn open_path(
    encoded_path: &[u16],
    rights: FILE_ACCESS_RIGHTS,
) -> windows::core::Result<OwnedHandle> {
    let deadline = unsafe { GetTickCount64() } + 1000;

    loop {
        let result = unsafe {
            CreateFileW(
                PCWSTR(encoded_path.as_ptr()),
                rights.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            )
        };

        if let Err(err) = &result
            && err.code() == ERROR_PIPE_BUSY.to_hresult()
        {
            let now = unsafe { GetTickCount64() };
            if now < deadline {
                let available = unsafe {
                    WaitNamedPipeW(
                        PCWSTR(encoded_path.as_ptr()),
                        (deadline - now) as u32,
                    )
                };
                if available.as_bool() {
                    continue;
                }
            }
        }

        return match result {
            Ok(handle) => Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) }),
            Err(err) => Err(err),
        };
    }
}

/// Prevents elevation from giving the sandbox access to something that the user
/// can't normally access.
fn can_access_ourselves(path: &Path, permission: PermissionType) -> bool {
    let result = OpenOptions::new()
        .access_mode(access_rights(path, GrantKind::File, permission))
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path);
    // Other errors, such as the file being in use, aren't related to permissions
    !result.is_err_and(|err| err.kind() == ErrorKind::PermissionDenied)
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct GrantedAce {
    ace_type: u32,
    flags: u32,
    mask: u32,
}

impl GrantedAce {
    fn is_inherit(&self) -> bool {
        (self.flags & OBJECT_INHERIT_ACE.0) != 0
            || (self.flags & CONTAINER_INHERIT_ACE.0) != 0
    }
}

/// Finds the entries for an AppContainer in an ACL from path
fn find_aces(
    app_container: &PSID,
    path: &Path,
    object_type: SE_OBJECT_TYPE,
    explicit_only: bool,
) -> Result<Vec<GrantedAce>> {
    let mut acl = std::ptr::null_mut();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();

    let encoded_path = to_wide(path);

    let err = if object_type == SE_FILE_OBJECT && is_named_pipe_path(path) {
        let handle = open_path(&encoded_path, READ_CONTROL)
            .context("opening path for pipe")?;

        unsafe {
            GetSecurityInfo(
                HANDLE(handle.as_raw_handle()),
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(&raw mut acl),
                None,
                Some(&raw mut descriptor),
            )
        }
    } else {
        unsafe {
            GetNamedSecurityInfoW(
                PCWSTR(encoded_path.as_ptr()),
                object_type,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(&raw mut acl),
                None,
                &raw mut descriptor,
            )
        }
    };
    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(descriptor.0))) };
    }
    win32_to_result(err)?;

    find_aces_for_acl(app_container, object_type, acl, explicit_only)
}

/// Finds the entries for an AppContainer in an ACL
fn find_aces_for_acl(
    app_container: &PSID,
    object_type: SE_OBJECT_TYPE,
    acl: *mut ACL,
    explicit_only: bool,
) -> Result<Vec<GrantedAce>> {
    let Some(acl_ref) = (unsafe { acl.as_ref() }) else {
        return Ok(Vec::new());
    };

    let generic_mapping = match object_type {
        SE_FILE_OBJECT => Some(GENERIC_MAPPING {
            GenericRead: FILE_GENERIC_READ.0,
            GenericWrite: FILE_GENERIC_WRITE.0,
            GenericExecute: FILE_GENERIC_EXECUTE.0,
            GenericAll: FILE_ALL_ACCESS.0,
        }),
        SE_REGISTRY_KEY => Some(GENERIC_MAPPING {
            GenericRead: KEY_READ.0,
            GenericWrite: KEY_WRITE.0,
            GenericExecute: KEY_EXECUTE.0,
            GenericAll: KEY_ALL_ACCESS.0,
        }),
        _ => None,
    };

    let mut aces = Vec::new();
    for index in 0..acl_ref.AceCount {
        let mut ace = std::ptr::null_mut();
        unsafe { GetAce(acl, u32::from(index), &raw mut ace)? };
        let header = unsafe { ace.cast::<ACE_HEADER>().read() };
        let ace_type = u32::from(header.AceType);
        let flags = u32::from(header.AceFlags);

        if explicit_only && flags & INHERITED_ACE.0 != 0 {
            continue;
        }

        let (sid, mut mask) = match ace_type {
            ACCESS_ALLOWED_ACE_TYPE => {
                let ace = ace.cast::<ACCESS_ALLOWED_ACE>();
                unsafe { (&raw mut (*ace).SidStart, (*ace).Mask) }
            }
            ACCESS_DENIED_ACE_TYPE => {
                let ace = ace.cast::<ACCESS_DENIED_ACE>();
                unsafe { (&raw mut (*ace).SidStart, (*ace).Mask) }
            }
            _ => continue,
        };
        if unsafe { EqualSid(PSID(sid.cast()), *app_container) }.is_ok() {
            if let Some(generic_mapping) = generic_mapping {
                unsafe {
                    MapGenericMask(&raw mut mask, &raw const generic_mapping);
                }
            }
            aces.push(GrantedAce {
                ace_type,
                flags,
                mask,
            });
        }
    }
    Ok(aces)
}

/// Determine if an ACL change requires propagation by checking if an added or removed
/// ace has the inherit flag set
fn should_propagate_acl_change(
    app_container: &PSID,
    object_type: SE_OBJECT_TYPE,
    old_acl: *mut ACL,
    new_acl: *mut ACL,
    recursive_when_no_entry: bool,
) -> Result<bool> {
    let old_aces =
        find_aces_for_acl(app_container, object_type, old_acl, true)?
            .into_iter()
            .collect::<HashSet<_>>();
    let new_aces =
        find_aces_for_acl(app_container, object_type, new_acl, true)?
            .into_iter()
            .collect::<HashSet<_>>();

    for changed in old_aces.symmetric_difference(&new_aces) {
        if changed.is_inherit() {
            return Ok(true);
        }
    }

    if old_aces.is_empty() {
        Ok(recursive_when_no_entry)
    } else {
        Ok(false)
    }
}

fn should_use_inheritable_ace(
    path: &Path,
    kind: GrantKind,
    permission: PermissionType,
) -> bool {
    permission.inherit()
        && kind == GrantKind::File
        && !is_named_pipe_path(path)
        && path.is_dir()
}

/// Checks for an entry that exactly matches what [`set_acl`] would add.
fn is_already_granted(
    app_container: &PSID,
    kind: GrantKind,
    path: &Path,
    permission: PermissionType,
) -> Result<bool> {
    let aces = find_aces(app_container, path, object_type(kind), true)?;

    // Windows removes the inheritance flags from files
    let expected_flags = if should_use_inheritable_ace(path, kind, permission) {
        (OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE).0
    } else {
        0
    };
    let expected_mask = access_rights(path, kind, permission);

    Ok(!aces.is_empty()
        && aces.iter().all(|ace| {
            ace.ace_type == ACCESS_ALLOWED_ACE_TYPE
                && ace.flags == expected_flags
                && ace.mask == expected_mask
        }))
}

fn set_acl(
    app_container: &PSID,
    path: &Path,
    perms: PermissionType,
) -> anyhow::Result<()> {
    let object_type = if is_named_pipe_path(path) {
        SE_KERNEL_OBJECT
    } else {
        SE_FILE_OBJECT
    };

    let encoded_path = to_wide(path);

    let handle = open_path(&encoded_path, READ_CONTROL | WRITE_DAC)
        .context("opening path")?;

    let mut old_acl = std::ptr::null_mut();
    let mut old_descriptor = PSECURITY_DESCRIPTOR::default();
    let err = unsafe {
        GetSecurityInfo(
            HANDLE(handle.as_raw_handle()),
            object_type,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&raw mut old_acl),
            None,
            Some(&raw mut old_descriptor),
        )
    };
    win32_to_result(err).context("getting security info")?;

    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(old_descriptor.0))) };
    }

    let ea = EXPLICIT_ACCESS_W {
        grfAccessMode: SET_ACCESS,
        grfAccessPermissions: access_rights(path, GrantKind::File, perms),
        grfInheritance: if object_type == SE_FILE_OBJECT
            && perms.inherit()
            && path.is_dir()
        {
            OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
        } else {
            NO_INHERITANCE
        },
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_GROUP,
            ptstrName: PWSTR(app_container.0 as *mut u16),
        },
    };

    let mut new_acl = std::ptr::null_mut();
    let err = unsafe {
        SetEntriesInAclW(Some(&[ea]), Some(old_acl), &raw mut new_acl)
    };
    win32_to_result(err).context("setting entries in acl")?;

    if new_acl.is_null() {
        return Err(Error::other("new acl was null").into());
    }
    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(new_acl as *mut _))) };
    }

    if ea.grfInheritance == NO_INHERITANCE {
        // Only compare ACLs if inheritance is disabled.
        // Sometimes children don't properly inherit the ACLs,
        // so we need to be sure to apply them even if the parent is correct
        match acl_eq(old_acl, new_acl) {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(err) => {
                tracing::error!(
                    "Error comparing ACL for {path:?}, updating acl anyways: {err}"
                );
            }
        }
    }

    if object_type == SE_FILE_OBJECT
        && ea.grfInheritance == NO_INHERITANCE
        && !should_propagate_acl_change(
            app_container,
            SE_FILE_OBJECT,
            old_acl,
            new_acl,
            false,
        )
        .unwrap_or(true)
    {
        apply_new_acl_to_path_non_recursive(
            &encoded_path,
            old_descriptor,
            new_acl,
        )
        .context("applying new acl to path (non-recursive)")
    } else {
        apply_new_acl_to_handle(
            HANDLE(handle.as_raw_handle()),
            object_type,
            new_acl,
        )
        .context("applying new acl to handle")
    }
}

fn apply_new_acl_to_path_non_recursive(
    encoded_path: &[u16],
    old_descriptor: PSECURITY_DESCRIPTOR,
    new_acl: *mut ACL,
) -> anyhow::Result<()> {
    // We use SetFileSecurityW (obsolete) instead of SetNamedSecurityInfoW (recommended)
    // because SetFileSecurityW doesn't automatically propagate changes to children.
    // Ideally SetNamedSecurityInfoW would realize that the changes don't affect the
    // children, but it's not smart enough.
    // This is necessary because propagating to all children of C:\ (for example) is extremely slow

    let mut security_buf = vec![0; 64]; // 64 is SECURITY_DESCRIPTOR_MIN_LENGTH

    unsafe {
        InitializeSecurityDescriptor(
            PSECURITY_DESCRIPTOR(security_buf.as_mut_ptr() as *mut _),
            SECURITY_DESCRIPTOR_REVISION,
        )
        .context("initializing security descriptor")?;
    }

    unsafe {
        SetSecurityDescriptorDacl(
            PSECURITY_DESCRIPTOR(security_buf.as_mut_ptr() as *mut _),
            true,
            Some(new_acl),
            false,
        )
        .context("setting security descriptor dacl")?;
    }

    // SetFileSecurityW clears these flags unless they're requested. Without
    // SE_DACL_AUTO_INHERITED, anything created in the directory won't inherit
    // from its new parent after being moved. Without SE_DACL_PROTECTED, the
    // directory can inherit from its parent even if the user disabled that
    let mut old_control = 0;
    let mut revision = 0;
    unsafe {
        GetSecurityDescriptorControl(
            old_descriptor,
            &raw mut old_control,
            &raw mut revision,
        )
        .context("getting security descriptor control")?;
    }
    let preserved = SE_DACL_AUTO_INHERITED | SE_DACL_PROTECTED;
    let mut flags = SECURITY_DESCRIPTOR_CONTROL(old_control) & preserved;
    if flags.contains(SE_DACL_AUTO_INHERITED) {
        flags |= SE_DACL_AUTO_INHERIT_REQ;
    }
    unsafe {
        SetSecurityDescriptorControl(
            PSECURITY_DESCRIPTOR(security_buf.as_mut_ptr() as *mut _),
            preserved | SE_DACL_AUTO_INHERIT_REQ,
            flags,
        )
        .context("setting security descriptor control")?;
    }

    unsafe {
        let success = SetFileSecurityW(
            PCWSTR(encoded_path.as_ptr()),
            DACL_SECURITY_INFORMATION,
            PSECURITY_DESCRIPTOR(security_buf.as_mut_ptr() as *mut _),
        );
        if success.as_bool() {
            Ok(())
        } else {
            win32_to_result(GetLastError()).context("setting file security")
        }
    }
}

fn apply_new_acl_to_handle(
    handle: HANDLE,
    object_type: SE_OBJECT_TYPE,
    new_acl: *mut ACL,
) -> windows::core::Result<()> {
    let code = unsafe {
        SetSecurityInfo(
            handle,
            object_type,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(new_acl),
            None,
        )
    };
    win32_to_result(code)
}

fn win32_to_result(code: WIN32_ERROR) -> windows::core::Result<()> {
    if code != ERROR_SUCCESS {
        Err(windows::core::Error::from_hresult(HRESULT::from_win32(
            code.0,
        )))
    } else {
        Ok(())
    }
}

fn set_registry_acl(app_container: &PSID, path: &Path) -> anyhow::Result<()> {
    let encoded_path = to_wide(path);

    let mut old_acl = std::ptr::null_mut();
    let mut old_descriptor = PSECURITY_DESCRIPTOR::default();
    let err = unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(encoded_path.as_ptr()),
            SE_REGISTRY_KEY,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&raw mut old_acl),
            None,
            &raw mut old_descriptor,
        )
    };
    win32_to_result(err).context("getting security info")?;

    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(old_descriptor.0))) };
    }

    let access = EXPLICIT_ACCESS_W {
        grfAccessPermissions: KEY_READ.0,
        grfAccessMode: SET_ACCESS,
        grfInheritance: NO_INHERITANCE,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_GROUP,
            ptstrName: PWSTR(app_container.0.cast()),
        },
    };
    let mut new_acl = std::ptr::null_mut();
    let err = unsafe {
        SetEntriesInAclW(Some(&[access]), Some(old_acl), &raw mut new_acl)
    };
    win32_to_result(err).context("updating entries in acl")?;

    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(new_acl.cast()))) };
    }

    if acl_eq(old_acl, new_acl)? {
        return Ok(());
    }
    let err = unsafe {
        SetNamedSecurityInfoW(
            PCWSTR(encoded_path.as_ptr()),
            SE_REGISTRY_KEY,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(new_acl),
            None,
        )
    };
    win32_to_result(err).context("setting security info")
}

fn apply_grant(app_container: &PSID, grant: &Grant) -> anyhow::Result<()> {
    let path = Path::new(&grant.path);
    let result = match grant.kind {
        GrantKind::File => set_acl(app_container, path, grant.permission),
        GrantKind::RegistryKey => set_registry_acl(app_container, path),
    };
    if let Err(err) = &result
        && is_file_not_found_error(err)
    {
        return Ok(());
    }
    result
}

fn revoke_grant(app_container: &PSID, grant: &Grant) -> anyhow::Result<()> {
    let path = Path::new(&grant.path);
    remove_from_acl(
        app_container,
        path,
        object_type(grant.kind),
        should_use_inheritable_ace(path, grant.kind, grant.permission),
    )
}

/// Whether there's anything for [`revoke_grant`] to remove from the path itself.
fn is_grant_listed(app_container: &PSID, grant: &Grant) -> Result<bool> {
    let aces = find_aces(
        app_container,
        Path::new(&grant.path),
        object_type(grant.kind),
        true,
    )?;
    Ok(!aces.is_empty())
}

fn object_type(kind: GrantKind) -> SE_OBJECT_TYPE {
    match kind {
        GrantKind::File => SE_FILE_OBJECT,
        GrantKind::RegistryKey => SE_REGISTRY_KEY,
    }
}

fn remove_from_acl(
    app_container: &PSID,
    path: &Path,
    object_type: SE_OBJECT_TYPE,
    recursive_when_no_entry: bool,
) -> anyhow::Result<()> {
    let result = if object_type == SE_REGISTRY_KEY {
        remove_from_acl_registry_inner(app_container, path)
    } else {
        remove_from_acl_file_inner(app_container, path, recursive_when_no_entry)
    };
    if let Err(err) = &result
        && is_file_not_found_error(err)
    {
        return Ok(());
    }
    result
}

fn remove_from_acl_file_inner(
    app_container: &PSID,
    path: &Path,
    recursive_when_no_entry: bool,
) -> anyhow::Result<()> {
    let object_type = if is_named_pipe_path(path) {
        SE_KERNEL_OBJECT
    } else {
        SE_FILE_OBJECT
    };

    let encoded_path = to_wide(path);

    let handle = open_path(&encoded_path, READ_CONTROL | WRITE_DAC)
        .context("opening path")?;

    let mut old_acl = std::ptr::null_mut();
    let mut old_descriptor = PSECURITY_DESCRIPTOR::default();
    let err = unsafe {
        GetSecurityInfo(
            HANDLE(handle.as_raw_handle()),
            object_type,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&raw mut old_acl),
            None,
            Some(&raw mut old_descriptor),
        )
    };
    win32_to_result(err).context("getting security info")?;

    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(old_descriptor.0))) };
    }

    let ea = EXPLICIT_ACCESS_W {
        grfAccessMode: REVOKE_ACCESS,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_GROUP,
            ptstrName: PWSTR(app_container.0 as *mut u16),
        },
        ..Default::default()
    };

    let mut new_acl = std::ptr::null_mut();
    let err = unsafe {
        SetEntriesInAclW(Some(&[ea]), Some(old_acl), &raw mut new_acl)
    };
    win32_to_result(err).context("setting entries in acl")?;

    if new_acl.is_null() {
        return Err(Error::other("new acl was null").into());
    }
    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(new_acl.cast()))) };
    }

    if object_type == SE_FILE_OBJECT
        && !should_propagate_acl_change(
            app_container,
            object_type,
            old_acl,
            new_acl,
            recursive_when_no_entry,
        )
        .unwrap_or(true)
    {
        apply_new_acl_to_path_non_recursive(
            &encoded_path,
            old_descriptor,
            new_acl,
        )
        .context("applying new acl to path (non-recursive)")
    } else {
        apply_new_acl_to_handle(
            HANDLE(handle.as_raw_handle()),
            object_type,
            new_acl,
        )
        .context("applying new acl to handle")
    }
}

fn remove_from_acl_registry_inner(
    app_container: &PSID,
    path: &Path,
) -> anyhow::Result<()> {
    let encoded_path = to_wide(path);

    let mut old_acl = std::ptr::null_mut();
    let mut old_descriptor = PSECURITY_DESCRIPTOR::default();
    let err = unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(encoded_path.as_ptr()),
            SE_REGISTRY_KEY,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&raw mut old_acl),
            None,
            &raw mut old_descriptor,
        )
    };
    win32_to_result(err).context("getting security info")?;

    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(old_descriptor.0))) };
    }

    let ea = EXPLICIT_ACCESS_W {
        grfAccessMode: REVOKE_ACCESS,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_GROUP,
            ptstrName: PWSTR(app_container.0 as *mut u16),
        },
        ..Default::default()
    };

    let mut new_acl = std::ptr::null_mut();
    let err = unsafe {
        SetEntriesInAclW(Some(&[ea]), Some(old_acl), &raw mut new_acl)
    };
    win32_to_result(err).context("setting entries in acl")?;

    if new_acl.is_null() {
        return Err(Error::other("new acl was null").into());
    }
    scopeguard::defer! {
        unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(new_acl.cast()))) };
    }

    let code = unsafe {
        SetNamedSecurityInfoW(
            PCWSTR(encoded_path.as_ptr()),
            SE_REGISTRY_KEY,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(new_acl),
            None,
        )
    };
    win32_to_result(code).context("setting security info")
}

fn acl_eq(
    first: *const ACL,
    second: *const ACL,
) -> windows::core::Result<bool> {
    if first.is_null() && second.is_null() {
        return Ok(true);
    }
    let first = unsafe { first.as_ref() };
    let Some(first) = first else {
        return Ok(false);
    };
    let second = unsafe { second.as_ref() };
    let Some(second) = second else {
        return Ok(false);
    };
    if first.AceCount != second.AceCount {
        return Ok(false);
    }

    for i in 0..first.AceCount {
        let mut first_ace_ptr = std::ptr::null_mut();
        let mut second_ace_ptr = std::ptr::null_mut();
        unsafe { GetAce(first, i as u32, &raw mut first_ace_ptr)? };
        unsafe { GetAce(second, i as u32, &raw mut second_ace_ptr)? };

        if first_ace_ptr.is_null() && second_ace_ptr.is_null() {
            continue;
        }
        let first_ace_header =
            unsafe { first_ace_ptr.cast::<ACE_HEADER>().as_ref() };
        let Some(first_ace_header) = first_ace_header else {
            return Ok(false);
        };
        let second_ace_header =
            unsafe { second_ace_ptr.cast::<ACE_HEADER>().as_ref() };
        let Some(second_ace_header) = second_ace_header else {
            return Ok(false);
        };

        if first_ace_header != second_ace_header {
            return Ok(false);
        }

        let first_data = unsafe {
            std::slice::from_raw_parts(
                first_ace_ptr.cast::<u8>(),
                first_ace_header.AceSize as usize,
            )
        };
        let second_data = unsafe {
            std::slice::from_raw_parts(
                second_ace_ptr.cast::<u8>(),
                second_ace_header.AceSize as usize,
            )
        };

        if first_data != second_data {
            return Ok(false);
        }
    }

    Ok(true)
}

pub fn run_helper(
    args: impl IntoIterator<Item = OsString>,
) -> anyhow::Result<bool> {
    let mut args = args.into_iter();
    let (
        Some(app_container_name),
        Some(need_set_network_isolation_elevated),
        Some(traverse_paths),
        Some(read_paths),
        Some(write_paths),
        Some(remove_paths),
        None,
    ) = (
        args.next(),
        args.next(),
        args.next(),
        args.next(),
        args.next(),
        args.next(),
        args.next(),
    )
    else {
        bail!("invalid arguments");
    };

    let encoded_name = to_wide(app_container_name);

    let psid = unsafe {
        DeriveAppContainerSidFromAppContainerName(PCWSTR(
            encoded_name.as_ptr(),
        ))?
    };
    scopeguard::defer! {
        unsafe { FreeSid(psid) };
    }
    ensure!(
        !psid.is_invalid(),
        "DeriveAppContainerSidFromAppContainerName returned invalid sid"
    );

    let need_set_network_isolation_elevated =
        need_set_network_isolation_elevated == OsStr::new("true");
    if need_set_network_isolation_elevated {
        try_set_network_isolation(&psid)?;
    }

    for path in std::env::split_paths(remove_paths.as_os_str()) {
        if !path.as_os_str().is_empty()
            && let Err(err) =
                remove_from_acl(&psid, &path, SE_FILE_OBJECT, true)
        {
            tracing::warn!(
                "unable to revoke sandbox access from {path:?}: {err:#}"
            );
        }
    }
    apply_acl_paths(
        &psid,
        std::env::split_paths(traverse_paths.as_os_str()),
        PermissionType::Traverse,
    )?;
    apply_acl_paths(
        &psid,
        std::env::split_paths(read_paths.as_os_str()),
        PermissionType::Read,
    )?;
    apply_acl_paths(
        &psid,
        std::env::split_paths(write_paths.as_os_str()),
        PermissionType::Write,
    )?;

    Ok(true)
}

fn apply_acl_paths(
    app_container: &PSID,
    paths: impl IntoIterator<Item = std::path::PathBuf>,
    permission: PermissionType,
) -> Result<()> {
    for path in paths {
        if path.as_os_str().is_empty() {
            continue;
        }
        let result = set_acl(app_container, &path, permission);

        // allow traverse failures since they're more likely to touch root folders & aren't critical
        if permission != PermissionType::Traverse {
            result?;
        }
    }
    Ok(())
}
