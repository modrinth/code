use std::{
    collections::BTreeMap,
    ffi::{OsString, c_void},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, HandleOrInvalid, OwnedHandle},
    },
    path::PathBuf,
};

use anyhow::{Context, Result, anyhow};
use async_trait::async_trait;
use windows::{
    Win32::{
        Foundation::{
            DUPLICATE_SAME_ACCESS, DuplicateHandle, E_ACCESSDENIED,
            ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS,
            GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
            HANDLE_FLAG_INHERIT, SetHandleInformation, SetLastError, TRUE,
        },
        Security::SECURITY_ATTRIBUTES,
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_DELETE,
            FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::{
            Console::{
                GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE,
                STD_OUTPUT_HANDLE,
            },
            JobObjects::{
                CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JobObjectExtendedLimitInformation, SetInformationJobObject,
            },
            Threading::{
                CREATE_UNICODE_ENVIRONMENT, CreateEventW, CreateProcessW,
                DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
                GetCurrentProcess, InitializeProcThreadAttributeList,
                LPPROC_THREAD_ATTRIBUTE_LIST,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                PROC_THREAD_ATTRIBUTE_JOB_LIST, PROCESS_CREATION_FLAGS,
                PROCESS_INFORMATION, STARTF_FORCEONFEEDBACK,
                STARTF_USESTDHANDLES, STARTUPINFOEXW, STARTUPINFOW,
                UpdateProcThreadAttribute,
            },
        },
    },
    core::{Free, HRESULT, PCWSTR},
};

use crate::{
    SandboxArg, SandboxExitStatus, SandboxStdio,
    backend::{Pipes, SandboxChildOp},
    util::{resolve_path, to_wide},
};

mod acl;
pub(crate) mod appcontainer;
mod drag_intercept;
mod linking;
pub(crate) mod runas;

pub(crate) use appcontainer::AppContainerChild;
pub use appcontainer::WindowsSandboxHandle;

pub(crate) struct ProcThreadAttribute {
    pub(crate) attribute: usize,
    pub(crate) value: *const std::ffi::c_void,
    pub(crate) size: usize,
}

pub(crate) fn spawn(
    program: PathBuf,
    arguments: Vec<SandboxArg>,
    environment: BTreeMap<SandboxArg, SandboxArg>,
    stdin: SandboxStdio,
    stdout: SandboxStdio,
    stderr: SandboxStdio,
    working_directory: Option<PathBuf>,
    job_handle: HANDLE,
    null_device: HANDLE,
    mut attributes: Vec<ProcThreadAttribute>,
) -> Result<(Pipes, WindowsChild)> {
    let program = resolve_path(&program).context("resolving program path")?;
    let working_directory = working_directory
        .map(|path| resolve_path(&path))
        .transpose()
        .context("resolving working directory path")?;
    let application_name = to_wide(&program);
    let mut command_arguments = Vec::with_capacity(arguments.len() + 1);
    command_arguments.push(program.into());
    command_arguments.extend(arguments);
    let mut command_line = to_wide(join_windows_shell_arg(&command_arguments));
    let current_directory = working_directory.map(to_wide);

    // Create env
    let mut env = Vec::new();
    if environment.is_empty() {
        env.push(0);
    }
    for (k, v) in environment {
        if k.as_os_str().as_encoded_bytes().contains(&b'\0')
            || v.as_os_str().as_encoded_bytes().contains(&b'\0')
        {
            return Err(anyhow!("environment variable contained null byte"));
        }
        if k.as_os_str().as_encoded_bytes().contains(&b'=') {
            return Err(anyhow!(
                "environment variable key contained equals sign"
            ));
        }
        env.extend(k.as_os_str().encode_wide());
        env.push('=' as u16);
        env.extend(v.as_os_str().encode_wide());
        env.push(0);
    }
    env.push(0);

    // Stdio
    let mut stdin_write = None;
    let mut stdout_read = None;
    let mut stderr_read = None;

    let mut handles_to_close = Vec::new();

    let mut stdin_read = None;
    let mut stdout_write = None;
    let mut stderr_write = None;

    match stdin {
        SandboxStdio::Null => {
            stdin_read = Some(null_device);
        }
        SandboxStdio::Inherit => {
            let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) }?;
            if !handle.is_invalid() {
                let handle = duplicate_handle_as_inheritable(handle)?;
                handles_to_close.push(to_owned_handle(handle)?);
                stdin_read = Some(handle);
            }
        }
        SandboxStdio::Pipe => {
            let (read, write) = std::io::pipe()?;
            let owned: OwnedHandle = read.into();

            stdin_write = Some(write);
            unsafe {
                SetHandleInformation(
                    HANDLE(owned.as_raw_handle()),
                    HANDLE_FLAG_INHERIT.0,
                    HANDLE_FLAG_INHERIT,
                )?
            };
            stdin_read = Some(HANDLE(owned.as_raw_handle()));
            handles_to_close.push(owned);
        }
    }
    match stdout {
        SandboxStdio::Pipe => {
            let (read, write) = std::io::pipe()?;
            let owned: OwnedHandle = write.into();

            stdout_read = Some(read);
            unsafe {
                SetHandleInformation(
                    HANDLE(owned.as_raw_handle()),
                    HANDLE_FLAG_INHERIT.0,
                    HANDLE_FLAG_INHERIT,
                )?
            };
            stdout_write = Some(HANDLE(owned.as_raw_handle()));
            handles_to_close.push(owned);
        }
        SandboxStdio::Null => {
            stdout_write = Some(null_device);
        }
        SandboxStdio::Inherit => {
            let handle = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }?;
            if !handle.is_invalid() {
                let handle = duplicate_handle_as_inheritable(handle)?;
                handles_to_close.push(to_owned_handle(handle)?);
                stdout_write = Some(handle);
            }
        }
    }
    match stderr {
        SandboxStdio::Pipe => {
            let (read, write) = std::io::pipe()?;
            let owned: OwnedHandle = write.into();

            stderr_read = Some(read);
            unsafe {
                SetHandleInformation(
                    HANDLE(owned.as_raw_handle()),
                    HANDLE_FLAG_INHERIT.0,
                    HANDLE_FLAG_INHERIT,
                )?
            };
            stderr_write = Some(HANDLE(owned.as_raw_handle()));
            handles_to_close.push(owned);
        }
        SandboxStdio::Null => {
            stderr_write = Some(null_device);
        }
        SandboxStdio::Inherit => {
            let handle = unsafe { GetStdHandle(STD_ERROR_HANDLE) }?;
            if !handle.is_invalid() {
                let handle = duplicate_handle_as_inheritable(handle)?;
                handles_to_close.push(to_owned_handle(handle)?);
                stderr_write = Some(handle);
            }
        }
    }

    let mut process_creation_flags = PROCESS_CREATION_FLAGS::default();
    process_creation_flags |= CREATE_UNICODE_ENVIRONMENT;

    let mut si: STARTUPINFOW = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };

    let mut handle_list = Vec::new();
    if let Some(stdin_read) = stdin_read {
        si.dwFlags |= STARTF_USESTDHANDLES;
        si.hStdInput = stdin_read;
        handle_list.push(stdin_read);
    }
    if let Some(stdout_write) = stdout_write {
        si.dwFlags |= STARTF_USESTDHANDLES;
        si.hStdOutput = stdout_write;
        handle_list.push(stdout_write);
    }
    if let Some(stderr_write) = stderr_write {
        si.dwFlags |= STARTF_USESTDHANDLES;
        si.hStdError = stderr_write;
        handle_list.push(stderr_write);
    }

    si.dwFlags |= STARTF_FORCEONFEEDBACK;

    if !handle_list.is_empty() {
        attributes.push(ProcThreadAttribute {
            attribute: PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            value: handle_list.as_ptr() as *const _,
            size: size_of::<HANDLE>() * handle_list.len(),
        });
    }
    let job_list = &[job_handle];
    attributes.push(ProcThreadAttribute {
        attribute: PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
        value: job_list.as_ptr() as *const _,
        size: size_of::<HANDLE>() * job_list.len(),
    });

    let attribute_count = attributes.len() as u32;
    let mut lpsize = 0;
    let result = unsafe {
        InitializeProcThreadAttributeList(
            None,
            attribute_count,
            None,
            &raw mut lpsize,
        )
    };

    if result
        != Err(windows::core::Error::from_hresult(HRESULT::from_win32(
            ERROR_INSUFFICIENT_BUFFER.0,
        )))
    {
        result.context(
            "initializing proc thread attribute list (calculating size)",
        )?;
    }

    let mut proc_thread_attribute_list_alloc = vec![0; lpsize];
    let lpproc_thread_attribute_list = LPPROC_THREAD_ATTRIBUTE_LIST(
        proc_thread_attribute_list_alloc.as_mut_ptr() as *mut _,
    );

    unsafe {
        InitializeProcThreadAttributeList(
            Some(lpproc_thread_attribute_list),
            attribute_count,
            None,
            &raw mut lpsize,
        )
        .context("initializing proc thread attribute list")?
    };
    scopeguard::defer! {
        unsafe { DeleteProcThreadAttributeList(lpproc_thread_attribute_list) };
    }

    for attribute in attributes {
        unsafe {
            UpdateProcThreadAttribute(
                lpproc_thread_attribute_list,
                0,
                attribute.attribute,
                Some(attribute.value),
                attribute.size,
                None,
                None,
            )
            .context("updating proc thread attribute list")?
        };
    }

    process_creation_flags |= EXTENDED_STARTUPINFO_PRESENT;
    si.cb = size_of::<STARTUPINFOEXW>() as u32;
    let si_ex = STARTUPINFOEXW {
        StartupInfo: si,
        lpAttributeList: lpproc_thread_attribute_list,
    };

    let mut pi: PROCESS_INFORMATION = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            windows::core::PCWSTR(application_name.as_ptr()),
            Some(windows::core::PWSTR(command_line.as_mut_ptr())),
            None,
            None,
            !handle_list.is_empty(),
            process_creation_flags,
            Some(env.as_ptr() as *mut c_void),
            current_directory
                .as_ref()
                .map(|dir| windows::core::PCWSTR(dir.as_ptr()))
                .unwrap_or_default(),
            &raw const si_ex.StartupInfo,
            &raw mut pi,
        )
        .context("creating process")?
    }

    unsafe {
        pi.hThread.free();
    };

    if pi.hProcess.is_invalid() {
        return Err(anyhow!("CreateProcessW returned invalid process handle"));
    }

    drop(handles_to_close);

    Ok((
        Pipes {
            stdin: stdin_write,
            stdout: stdout_read,
            stderr: stderr_read,
        },
        WindowsChild {
            process_handle: pi.hProcess,
            exit_status: None,
        },
    ))
}

#[derive(Debug)]
pub(crate) struct WindowsChild {
    process_handle: HANDLE,
    exit_status: Option<SandboxExitStatus>,
}

// HANDLE can be sent across threads despite containing *mut c_void
unsafe impl Send for WindowsChild {}
unsafe impl Sync for WindowsChild {}

impl Drop for WindowsChild {
    fn drop(&mut self) {
        use windows::core::Free;
        unsafe {
            std::mem::take(&mut self.process_handle).free();
        }
    }
}

#[async_trait]
impl SandboxChildOp for WindowsChild {
    fn id(&self) -> Option<u32> {
        if self.exit_status.is_some() {
            return None;
        }
        Some(unsafe {
            windows::Win32::System::Threading::GetProcessId(self.process_handle)
        })
    }

    fn try_wait(&mut self) -> Result<Option<SandboxExitStatus>> {
        if let Some(exit_status) = self.exit_status {
            return Ok(Some(exit_status));
        }

        unsafe {
            let wait = windows::Win32::System::Threading::WaitForSingleObject(
                self.process_handle,
                0,
            );
            if wait == windows::Win32::Foundation::WAIT_FAILED {
                return Err(anyhow!("wait failed"));
            } else if wait == windows::Win32::Foundation::WAIT_TIMEOUT {
                return Ok(None);
            }

            let mut code = 0;
            windows::Win32::System::Threading::GetExitCodeProcess(
                self.process_handle,
                &raw mut code,
            )?;
            self.exit_status = Some(SandboxExitStatus {
                imp: WindowsSandboxExitStatus(code),
            });
            Ok(self.exit_status)
        }
    }

    async fn wait(&mut self) -> Result<SandboxExitStatus> {
        if let Some(exit_status) = self.exit_status {
            return Ok(exit_status);
        }

        let process_handle =
            to_owned_handle(duplicate_handle(self.process_handle, false)?)?;
        let code = tokio::task::spawn_blocking(move || unsafe {
            let process_handle = HANDLE(process_handle.as_raw_handle());
            let wait = windows::Win32::System::Threading::WaitForSingleObject(
                process_handle,
                windows::Win32::System::Threading::INFINITE,
            );
            if wait == windows::Win32::Foundation::WAIT_FAILED {
                return Err(anyhow!("wait failed"));
            }

            let mut code = 0;
            windows::Win32::System::Threading::GetExitCodeProcess(
                process_handle,
                &raw mut code,
            )?;
            Ok(code)
        })
        .await
        .context("joining process wait task")??;

        let exit_status = SandboxExitStatus {
            imp: WindowsSandboxExitStatus(code),
        };
        self.exit_status = Some(exit_status);
        Ok(exit_status)
    }

    async fn kill(&mut self) -> Result<()> {
        unsafe {
            windows::Win32::System::Threading::TerminateProcess(
                self.process_handle,
                1,
            )?;
        }
        Ok(())
    }
}

impl WindowsChild {
    fn process_identity(&self) -> Result<acl::ProcessIdentity> {
        let pid = unsafe {
            windows::Win32::System::Threading::GetProcessId(self.process_handle)
        };
        if pid == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        acl::ProcessIdentity::from_handle(pid, self.process_handle)
    }

    pub(crate) fn blocking_wait(&mut self) -> Result<SandboxExitStatus> {
        if let Some(exit_status) = self.exit_status {
            return Ok(exit_status);
        }

        unsafe {
            let wait = windows::Win32::System::Threading::WaitForSingleObject(
                self.process_handle,
                windows::Win32::System::Threading::INFINITE,
            );
            if wait == windows::Win32::Foundation::WAIT_FAILED {
                return Err(anyhow!("wait failed"));
            }

            let mut code = 0;
            windows::Win32::System::Threading::GetExitCodeProcess(
                self.process_handle,
                &raw mut code,
            )?;
            self.exit_status = Some(SandboxExitStatus {
                imp: WindowsSandboxExitStatus(code),
            });
            Ok(SandboxExitStatus {
                imp: WindowsSandboxExitStatus(code),
            })
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct WindowsSandboxExitStatus(pub(crate) u32);

#[cfg(windows)]
impl std::fmt::Display for WindowsSandboxExitStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 & 0x80000000 != 0 {
            f.write_fmt(format_args!("exitcode=0x{:#x}", self.0))
        } else {
            f.write_fmt(format_args!("exitcode={}", self.0))
        }
    }
}

impl WindowsSandboxExitStatus {
    pub fn success(&self) -> bool {
        self.0 == 0
    }

    pub fn code(&self) -> Option<i32> {
        Some(self.0 as i32)
    }
}

pub fn join_windows_shell_arg(args: &[SandboxArg]) -> OsString {
    let mut string = Vec::new();

    let mut first = true;
    for arg in args {
        let arg = arg.as_os_str();
        let mut backslashes = 0;

        if first {
            first = false;
        } else {
            string.push(b' ');
        }

        if arg.is_empty() {
            string.extend(b"\"\"");
            continue;
        }

        let arg_raw = arg.as_encoded_bytes();
        let quoted = arg_raw.contains(&b' ') || arg_raw.contains(&b'\t');
        if quoted {
            string.push(b'"');
        }

        for byte in arg_raw {
            if *byte == b'\\' {
                backslashes += 1;
            } else if *byte == b'"' {
                string.extend(std::iter::repeat_n(b'\\', backslashes * 2));
                string.push(b'\\');
                string.push(b'"');
                backslashes = 0;
            } else {
                string.extend(std::iter::repeat_n(b'\\', backslashes));
                backslashes = 0;
                string.push(*byte);
            }
        }

        if quoted {
            string.extend(std::iter::repeat_n(b'\\', backslashes * 2));
        } else {
            string.extend(std::iter::repeat_n(b'\\', backslashes));
        };

        if quoted {
            string.push(b'"');
        }
    }

    unsafe { OsString::from_encoded_bytes_unchecked(string) }
}

pub fn create_job_object() -> Result<HANDLE> {
    let job_handle =
        unsafe { CreateJobObjectW(None, windows::core::PCWSTR::default())? };
    if job_handle.is_invalid() {
        return Err(anyhow!("CreateJobObjectW returned invalid handle"));
    }
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    unsafe {
        SetInformationJobObject(
            job_handle,
            JobObjectExtendedLimitInformation,
            &raw const info as _,
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )?
    }
    Ok(job_handle)
}

pub fn open_null_device() -> Result<HANDLE> {
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: TRUE,
    };
    let handle = unsafe {
        CreateFileW(
            windows::core::w!(r"\\.\NUL"),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            Some(&raw const sa),
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES::default(),
            None,
        )?
    };
    if handle.is_invalid() {
        return Err(anyhow!("CreateFileW returned invalid handle"));
    }
    Ok(handle)
}

pub fn duplicate_handle_as_inheritable(handle: HANDLE) -> Result<HANDLE> {
    duplicate_handle(handle, true)
}

fn duplicate_handle(handle: HANDLE, inheritable: bool) -> Result<HANDLE> {
    let mut duplicated = HANDLE::default();
    unsafe {
        let cur_proc = GetCurrentProcess();
        DuplicateHandle(
            cur_proc,
            handle,
            cur_proc,
            &raw mut duplicated,
            0,
            inheritable,
            DUPLICATE_SAME_ACCESS,
        )?;
    }
    if duplicated.is_invalid() {
        return Err(anyhow!("DuplicateHandle returned invalid handle"));
    }
    Ok(duplicated)
}

pub fn to_owned_handle(handle: HANDLE) -> Result<OwnedHandle> {
    let handle = unsafe { HandleOrInvalid::from_raw_handle(handle.0) };
    if let Ok(handle) = OwnedHandle::try_from(handle) {
        Ok(handle)
    } else {
        Err(anyhow!("cannot convert invalid handle to owned handle"))
    }
}

#[derive(Debug)]
pub(crate) struct NamedSlotGuard {
    _handle: OwnedHandle,
}

impl NamedSlotGuard {
    pub(crate) fn try_acquire(name: &[u16]) -> Result<Option<Self>> {
        unsafe { SetLastError(ERROR_SUCCESS) };
        let handle = match unsafe {
            CreateEventW(None, true, false, PCWSTR(name.as_ptr()))
        } {
            Ok(handle) => {
                to_owned_handle(handle).context("creating owned handle")?
            }
            Err(error) if error.code() == E_ACCESSDENIED => return Ok(None),
            Err(error) => {
                return Err(error)
                    .context("calling CreateEventW to create slot guard");
            }
        };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            Ok(None)
        } else {
            Ok(Some(Self { _handle: handle }))
        }
    }
}
