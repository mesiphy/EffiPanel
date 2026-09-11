//! Open files / URLs through their Windows association, without a command shell.
//!
//! `tauri dev` / `cargo run` put 逸扉面板 in a Windows Job with
//! `KILL_ON_JOB_CLOSE`. A normal `Command::spawn` child joins that job and is
//! killed when the dev process exits. Re-parenting onto the desktop shell
//! (`explorer.exe`) makes directly launched executables independent.

/// Open a path, URL, URI (`ms-settings:`), or bare app name (`notepad`).
pub fn open_detached(target: &str) -> Result<(), String> {
    if target.chars().any(char::is_control) {
        return Err("打开目标不能包含控制字符".into());
    }
    let target = target.trim();
    if target.is_empty() {
        return Err("目标不能为空".into());
    }
    #[cfg(windows)]
    {
        windows_open(target)
    }
    #[cfg(not(windows))]
    {
        open::that(target).map_err(|e| format!("无法打开: {e}"))
    }
}

/// Spawn `program args...` outside the current process job.
pub fn spawn_detached(program: &str, args: &[&str]) -> Result<(), String> {
    let program = program.trim();
    if program.is_empty() {
        return Err("程序为空".into());
    }
    #[cfg(windows)]
    {
        windows_spawn(program, args)
    }
    #[cfg(not(windows))]
    {
        let mut cmd = std::process::Command::new(program);
        cmd.args(args);
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("无法启动: {e}"))
    }
}

#[cfg(windows)]
fn windows_open(target: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    // Keep explicit executable launches outside the dev process's Windows Job.
    let path = std::path::Path::new(target);
    if path.is_file()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        if windows_spawn(target, &[]).is_ok() {
            return Ok(());
        }
        // Shell association handling can resolve UAC or Job restrictions that
        // prevent a direct CreateProcess launch; never fall back to cmd.exe.
    }

    // lpFile is data, not a cmd.exe command line: %, &, quotes and other URL
    // characters cannot become environment expansion or command separators.
    let target_wide: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let initialized = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        ) >= 0;
        let result = ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target_wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize;
        if initialized {
            CoUninitialize();
        }
        if result > 32 {
            Ok(())
        } else {
            Err(format!("无法打开目标，Windows 错误码: {result}"))
        }
    }
}

#[cfg(windows)]
fn windows_spawn(program: &str, args: &[&str]) -> Result<(), String> {
    if program.contains('\0') || args.iter().any(|arg| arg.contains('\0')) {
        return Err("启动参数不能包含空字符".into());
    }
    let mut cmdline = quote_windows_arg(program);
    for arg in args {
        cmdline.push(' ');
        cmdline.push_str(&quote_windows_arg(arg));
    }
    if create_under_shell(Some(program), &cmdline).is_ok() {
        return Ok(());
    }
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::{
        CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW,
    };
    std::process::Command::new(program)
        .args(args)
        .creation_flags(CREATE_BREAKAWAY_FROM_JOB | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法启动: {e}"))
}

// Win32 argv quoting for CreateProcessW, not cmd.exe syntax.
fn quote_windows_arg(s: &str) -> String {
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for c in s.chars() {
        if c == '\\' {
            backslashes += 1;
            continue;
        }
        if c == '"' {
            out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
        } else {
            out.extend(std::iter::repeat_n('\\', backslashes));
        }
        out.push(c);
        backslashes = 0;
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

#[cfg(windows)]
fn create_under_shell(application: Option<&str>, command_line: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::io::FromRawHandle;
    use std::os::windows::io::OwnedHandle;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, InitializeProcThreadAttributeList,
        OpenProcess, UpdateProcThreadAttribute, CREATE_BREAKAWAY_FROM_JOB,
        CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, EXTENDED_STARTUPINFO_PRESENT,
        PROCESS_CREATE_PROCESS, PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS,
        STARTUPINFOEXW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetShellWindow();
        if hwnd.is_null() {
            return Err("未找到桌面进程".into());
        }
        let mut explorer_pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut explorer_pid);
        if explorer_pid == 0 {
            return Err("未找到桌面进程".into());
        }
        let parent = OpenProcess(PROCESS_CREATE_PROCESS, 0, explorer_pid);
        let invalid = -1isize as HANDLE;
        if parent.is_null() || parent == invalid {
            return Err(format!("无法打开桌面进程: {}", GetLastError()));
        }
        let parent = OwnedHandle::from_raw_handle(parent as _);

        let mut attr_size: usize = 0;
        let _ = InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut attr_size);
        if attr_size == 0 {
            return Err("初始化进程属性失败".into());
        }
        let mut attr_buf = vec![0u8; attr_size];
        let attr_list = attr_buf.as_mut_ptr().cast();
        if InitializeProcThreadAttributeList(attr_list, 1, 0, &mut attr_size) == 0 {
            return Err(format!("初始化进程属性失败: {}", GetLastError()));
        }

        let mut parent_handle: HANDLE = parent.as_raw_handle() as HANDLE;
        let updated = UpdateProcThreadAttribute(
            attr_list,
            0,
            PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
            &mut parent_handle as *mut HANDLE as *mut _,
            std::mem::size_of::<HANDLE>(),
            ptr::null_mut(),
            ptr::null_mut(),
        );
        if updated == 0 {
            DeleteProcThreadAttributeList(attr_list);
            return Err(format!("设置父进程失败: {}", GetLastError()));
        }

        let mut si: STARTUPINFOEXW = std::mem::zeroed();
        si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
        si.lpAttributeList = attr_list;

        let app_wide = application.map(|p| {
            std::ffi::OsStr::new(p)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect::<Vec<u16>>()
        });
        let mut cmd_wide: Vec<u16> = std::ffi::OsStr::new(command_line)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let flags = EXTENDED_STARTUPINFO_PRESENT
            | CREATE_NEW_PROCESS_GROUP
            | CREATE_NO_WINDOW
            | CREATE_BREAKAWAY_FROM_JOB;
        let ok = CreateProcessW(
            app_wide.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
            cmd_wide.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            flags,
            ptr::null(),
            ptr::null(),
            &si.StartupInfo,
            &mut pi,
        );
        DeleteProcThreadAttributeList(attr_list);
        if ok == 0 {
            return Err(format!("无法启动: {}", GetLastError()));
        }
        if !pi.hThread.is_null() && pi.hThread != invalid {
            let _ = CloseHandle(pi.hThread);
        }
        if !pi.hProcess.is_null() && pi.hProcess != invalid {
            let _ = CloseHandle(pi.hProcess);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{open_detached, quote_windows_arg};

    #[test]
    fn invalid_open_targets_fail_before_system_calls() {
        for target in ["", " ", "https://example.com/\nother", "file\0.exe"] {
            assert!(open_detached(target).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn argument_quoting_roundtrips_through_windows_parser() {
        use windows_sys::Win32::Foundation::LocalFree;
        use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

        let values = [
            "",
            r"C:\Program Files\a.exe",
            r"C:\with spaces\",
            r#"say "hi""#,
            "https://example.com/?a=1&b=%USERPROFILE%",
            "中文路径",
        ];
        for value in values {
            let command: Vec<u16> = format!("test.exe {}", quote_windows_arg(value))
                .encode_utf16()
                .chain(Some(0))
                .collect();
            unsafe {
                let mut argc = 0;
                let argv = CommandLineToArgvW(command.as_ptr(), &mut argc);
                assert!(!argv.is_null());
                let parsed = if argc == 2 {
                    let arg = *argv.add(1);
                    let mut len = 0;
                    while *arg.add(len) != 0 {
                        len += 1;
                    }
                    Some(String::from_utf16(std::slice::from_raw_parts(arg, len)).unwrap())
                } else {
                    None
                };
                LocalFree(argv.cast());
                assert_eq!(parsed.as_deref(), Some(value));
            }
        }
    }
}
