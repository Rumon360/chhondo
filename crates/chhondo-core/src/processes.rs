//! Programs running on the computer. The OS part (finding and closing them) lives in `chhondo-platform`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessEntry {
    pub pid: u32,
    /// Program name, e.g. "node.exe".
    pub name: String,
    /// Memory in use, in bytes.
    pub memory: u64,
    /// Network ports this program is listening on, lowest first.
    pub ports: Vec<u16>,
}

impl ProcessEntry {
    /// Windows' own processes: closing them would break the system, so we never offer to.
    pub fn is_system(&self) -> bool {
        self.pid <= 4
            || matches!(
                self.name.to_ascii_lowercase().trim_end_matches(".exe"),
                "system" | "registry" | "memory compression" | "secure system" | "svchost" | "lsass" | "services" | "wininit" | "csrss" | "smss" | "winlogon" | "dwm" | "fontdrvhost"
            )
    }

    /// Case-insensitive match on the program name, its PID, or one of its ports.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        q.is_empty() || self.name.to_ascii_lowercase().contains(&q) || self.pid.to_string() == q || self.ports.iter().any(|p| p.to_string().contains(&q))
    }

    /// "340 MB", "1.2 GB".
    pub fn memory_label(&self) -> String {
        let mb = self.memory as f64 / (1024.0 * 1024.0);
        if mb >= 1024.0 {
            format!("{:.1} GB", mb / 1024.0)
        } else {
            format!("{} MB", mb.round() as u64)
        }
    }
}

/// A-Z by name (stable while you watch it), then by PID.
pub fn tidy(mut v: Vec<ProcessEntry>) -> Vec<ProcessEntry> {
    v.sort_by_key(|p| (p.name.to_ascii_lowercase(), p.pid));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, pid: u32, ports: &[u16]) -> ProcessEntry {
        ProcessEntry { pid, name: name.into(), memory: 300 * 1024 * 1024, ports: ports.to_vec() }
    }

    #[test]
    fn matches_by_name_pid_or_port() {
        let x = e("node.exe", 4242, &[3000]);
        assert!(x.matches("NODE") && x.matches("4242") && x.matches("300") && x.matches(""));
        assert!(!x.matches("python") && !x.matches("42"));
    }

    #[test]
    fn system_processes_are_protected() {
        assert!(e("System", 4, &[]).is_system());
        assert!(e("svchost.exe", 900, &[]).is_system());
        assert!(!e("node.exe", 900, &[]).is_system());
    }

    #[test]
    fn memory_reads_in_mb_then_gb() {
        assert_eq!(e("a", 9, &[]).memory_label(), "300 MB");
        let big = ProcessEntry { memory: 1536 * 1024 * 1024, ..e("a", 9, &[]) };
        assert_eq!(big.memory_label(), "1.5 GB");
    }

    #[test]
    fn tidy_sorts_by_name_ignoring_case() {
        let v = tidy(vec![e("zed.exe", 1, &[]), e("Alpha.exe", 3, &[]), e("alpha.exe", 2, &[])]);
        assert_eq!(v.iter().map(|p| p.pid).collect::<Vec<_>>(), vec![2, 3, 1]);
    }
}
