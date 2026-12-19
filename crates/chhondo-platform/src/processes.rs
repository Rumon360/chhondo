//! List the running programs, and close one.
use chhondo_core::{processes::tidy, ProcessEntry};
use std::collections::HashMap;
use sysinfo::{ProcessesToUpdate, System};

pub fn list() -> Result<Vec<ProcessEntry>, String> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    // Which programs listen on which ports. Not being able to read this is fine: the list just has no ports.
    let mut ports: HashMap<u32, Vec<u16>> = HashMap::new();
    for l in listeners::get_all().unwrap_or_default() {
        let v = ports.entry(l.process.pid).or_default();
        let port = l.socket.port();
        if !v.contains(&port) {
            v.push(port);
        }
    }
    let own = std::process::id();
    let v: Vec<ProcessEntry> = sys
        .processes()
        .iter()
        .filter(|(pid, _)| pid.as_u32() != own)
        .map(|(pid, p)| {
            let pid = pid.as_u32();
            let mut ports = ports.remove(&pid).unwrap_or_default();
            ports.sort_unstable();
            ProcessEntry { pid, name: p.name().to_string_lossy().into_owned(), memory: p.memory(), ports }
        })
        .collect();
    if v.is_empty() {
        return Err("Couldn't read the list of programs".into());
    }
    Ok(tidy(v))
}

/// Force-close a process. Refuses system processes and Chhondo itself.
pub fn kill(pid: u32) -> Result<(), String> {
    if pid <= 4 || pid == std::process::id() {
        return Err("That program can't be closed from here".into());
    }
    kill_impl(pid)
}

#[cfg(windows)]
fn kill_impl(pid: u32) -> Result<(), String> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE},
    };
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|_| "Windows doesn't allow closing this program. Try running Chhondo as administrator.".to_string())?;
        let r = TerminateProcess(h, 1);
        let _ = CloseHandle(h);
        r.map_err(|_| "Couldn't close that program".to_string())
    }
}

#[cfg(not(windows))]
fn kill_impl(pid: u32) -> Result<(), String> {
    let ok = std::process::Command::new("kill").args(["-9", &pid.to_string()]).status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err("Couldn't close that program. It may need administrator rights.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_running_programs_but_not_ourselves_and_refuses_to_close_us() {
        let all = list().unwrap();
        assert!(all.len() > 5);
        assert!(all.iter().all(|p| p.pid != std::process::id()));
        assert!(kill(std::process::id()).is_err());
    }

    #[test]
    #[cfg(windows)]
    fn closes_a_running_program() {
        let mut child = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let id = child.id();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(list().unwrap().iter().any(|p| p.pid == id), "the new program shows up");
        kill(id).unwrap();
        assert!(child.wait().is_ok());
    }
}
