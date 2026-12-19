//! Programs that are listening on a network port. The OS part (finding and closing them) lives in `chhondo-platform`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortEntry {
    pub port: u16,
    /// "TCP" or "UDP".
    pub protocol: String,
    pub pid: u32,
    /// Program name, e.g. "node.exe".
    pub name: String,
    /// Address it listens on, e.g. "127.0.0.1" or "0.0.0.0".
    pub address: String,
}

impl PortEntry {
    /// Reachable from other computers, not just this one.
    pub fn is_exposed(&self) -> bool {
        !(self.address == "127.0.0.1" || self.address == "::1" || self.address == "localhost")
    }

    /// Windows' own processes: closing them would break the system, so we never offer to.
    pub fn is_system(&self) -> bool {
        self.pid <= 4
            || matches!(
                self.name.to_ascii_lowercase().trim_end_matches(".exe"),
                "system" | "svchost" | "lsass" | "services" | "wininit" | "csrss" | "smss" | "winlogon" | "spoolsv"
            )
    }

    /// Case-insensitive match on the port number or the program name.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        q.is_empty() || self.port.to_string().contains(&q) || self.name.to_ascii_lowercase().contains(&q)
    }
}

/// Lowest port first; same port: TCP before UDP. Drops exact duplicates (IPv4 and IPv6 listeners of one program).
pub fn tidy(mut v: Vec<PortEntry>) -> Vec<PortEntry> {
    v.sort_by(|a, b| (a.port, &a.protocol, a.pid, &a.address).cmp(&(b.port, &b.protocol, b.pid, &b.address)));
    v.dedup_by(|a, b| a.port == b.port && a.protocol == b.protocol && a.pid == b.pid);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(port: u16, name: &str, pid: u32, addr: &str) -> PortEntry {
        PortEntry { port, protocol: "TCP".into(), pid, name: name.into(), address: addr.into() }
    }

    #[test]
    fn matches_by_port_or_name() {
        let x = e(3000, "node.exe", 10, "127.0.0.1");
        assert!(x.matches("3000") && x.matches("300") && x.matches("NODE") && x.matches(""));
        assert!(!x.matches("python"));
    }

    #[test]
    fn exposed_means_not_loopback() {
        assert!(!e(1, "a", 9, "127.0.0.1").is_exposed());
        assert!(!e(1, "a", 9, "::1").is_exposed());
        assert!(e(1, "a", 9, "0.0.0.0").is_exposed());
    }

    #[test]
    fn system_processes_are_protected() {
        assert!(e(445, "System", 4, "0.0.0.0").is_system());
        assert!(e(135, "svchost.exe", 900, "0.0.0.0").is_system());
        assert!(!e(3000, "node.exe", 900, "0.0.0.0").is_system());
    }

    #[test]
    fn tidy_sorts_and_drops_duplicates() {
        let v = tidy(vec![e(8080, "a", 5, "0.0.0.0"), e(3000, "b", 6, "::"), e(8080, "a", 5, "::")]);
        assert_eq!(v.iter().map(|p| p.port).collect::<Vec<_>>(), vec![3000, 8080]);
    }
}
