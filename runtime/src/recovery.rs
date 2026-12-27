//! An ordinary, visible-to-Task-Manager child waits for the UI process to exit.
//! Never arm taskbar replacement until the child owns a real process handle.
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::core::{w, Result, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct Instance {
    _token: Owned,
}
impl Instance {
    pub fn acquire() -> Result<Option<Self>> {
        unsafe {
            // Keep the 0.5 name so an old and a new process cannot both own the taskbar.
            let lock = CreateMutexW(None, false, w!("Local\\Luma.Desktop.0.5"))?;
            let in_use = GetLastError() == ERROR_ALREADY_EXISTS;
            let instance = Self { _token: Owned(lock) };
            Ok((!in_use).then_some(instance))
        }
    }

    pub fn protected(&self) -> bool {
        let pid = std::process::id();
        let name = event_name(pid);
        let Ok(started) = (unsafe { CreateEventW(None, true, false, &name) }) else { return false };
        let duplicate = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let signal = Owned(started);
        if duplicate {
            return false;
        }
        let Ok(path) = std::env::current_exe() else { return false };
        let Ok(mut child) = Command::new(path).arg("--recovery").arg(pid.to_string()).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | CREATE_NO_WINDOW.0).spawn() else { return false };
        unsafe { WaitForSingleObject(signal.0, 4000) == WAIT_OBJECT_0 && matches!(child.try_wait(), Ok(None)) }
    }
}

fn event_name(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\Luma.Recovery.{pid}"))
}

pub fn wait_exit(pid: u32) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        WaitForSingleObject(Owned(handle).0, 6000) == WAIT_OBJECT_0
    }
}

pub fn monitor(pid: u32) -> Result<()> {
    if pid == 0 || pid == std::process::id() {
        return Err(E_INVALIDARG.into());
    }
    // No access to other processes' memory or input. Verify the executable before waiting.
    let parent = unsafe { Owned(OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?) };
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from(E_FAIL))?;
    if !util::process_path(pid).is_some_and(|s| std::path::Path::new(&s).canonicalize().ok().zip(exe.canonicalize().ok()).is_some_and(|(a, b)| a == b)) {
        return Err(E_INVALIDARG.into());
    }
    unsafe {
        let ready = Owned(OpenEventW(EVENT_MODIFY_STATE, false, &event_name(pid))?);
        SetEvent(ready.0)?;
        drop(ready);
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        if WaitForSingleObject(parent.0, INFINITE) != WAIT_OBJECT_0 {
            return Err(E_FAIL.into());
        }
    }
    // A replacement session owns its own recovery. Do not disturb it.
    for _ in 0..600 {
        if !taskbar::hidden() {
            break;
        }
        {
            let Some(_lease) = Instance::acquire()? else { break };
            taskbar::restore();
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    if let Some(_lease) = Instance::acquire()? {
        taskbar::settle();
    }
    Ok(())
}
