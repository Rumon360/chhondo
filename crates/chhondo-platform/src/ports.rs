//! Find the programs listening on a port, and close one.
use chhondo_core::{ports::tidy, PortEntry};

pub fn list() -> Result<Vec<PortEntry>, String> {
    let all = listeners::get_all().map_err(|_| "Couldn't read the list of ports".to_string())?;
    Ok(tidy(
        all.into_iter()
            .map(|l| PortEntry {
                port: l.socket.port(),
                protocol: l.protocol.to_string().to_ascii_uppercase(),
                pid: l.process.pid,
                name: l.process.name,
                address: l.socket.ip().to_string(),
            })
            .collect(),
    ))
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
    fn lists_a_port_we_open_and_refuses_to_close_ourselves() {
        let sock = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = sock.local_addr().unwrap().port();
        let found = list().unwrap().into_iter().find(|p| p.port == port).expect("our own port is listed");
        assert_eq!(found.pid, std::process::id());
        assert!(kill(std::process::id()).is_err());
    }

    #[test]
    #[cfg(windows)]
    fn closes_a_running_program() {
        let mut child = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        kill(child.id()).unwrap();
        assert!(child.wait().is_ok());
    }
}
