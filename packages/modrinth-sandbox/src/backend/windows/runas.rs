use anyhow::{Context, Result, anyhow};
use windows::Win32::UI::Shell::SHELLEXECUTEINFOW;

use crate::{SandboxArg, helper::MakeHelper, util::to_wide};

pub fn spawn(
    make_helper: MakeHelper,
    extra_arguments: Vec<SandboxArg>,
) -> Result<super::WindowsChild> {
    let helper = (make_helper)();
    let application_name = to_wide(helper.get_program());
    let arguments = helper
        .get_args()
        .map(|argument| argument.to_os_string().into())
        .chain(extra_arguments)
        .collect::<Vec<_>>();
    let command_line =
        to_wide(super::join_windows_shell_arg(arguments.as_slice()));

    let mut sei: SHELLEXECUTEINFOW = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as _,
        fMask: windows::Win32::UI::Shell::SEE_MASK_NOASYNC
            | windows::Win32::UI::Shell::SEE_MASK_NOCLOSEPROCESS,
        lpVerb: windows::core::w!("runas"),
        lpFile: windows::core::PCWSTR(application_name.as_ptr()),
        lpParameters: windows::core::PCWSTR::from_raw(command_line.as_ptr()),
        nShow: windows::Win32::UI::WindowsAndMessaging::SW_HIDE.0,
        ..Default::default()
    };

    unsafe {
        windows::Win32::UI::Shell::ShellExecuteExW(&raw mut sei)
            .context("spawning elevated helper")?;
    }

    if sei.hProcess.is_invalid() {
        return Err(anyhow!(
            "ShellExecuteExW returned invalid process handle. Operation completed via DDE?"
        ));
    }

    Ok(super::WindowsChild {
        process_handle: sei.hProcess,
        exit_status: None,
    })
}
