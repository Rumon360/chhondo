//! Network ports: which common development ports are free, and which program holds the busy ones.
//! The OS part (reading listeners, closing a program) lives in `chhondo-platform`.

/// Ports developers use most, with what usually runs there. Shown even when nothing is listening.
pub const COMMON: &[(u16, &str)] = &[
    (1313, "Hugo"),
    (3000, "React / Node"),
    (3001, "Next.js"),
    (3306, "MySQL"),
    (4200, "Angular"),
    (4321, "Astro"),
    (5000, "Flask"),
    (5173, "Vite"),
    (5432, "PostgreSQL"),
    (6379, "Redis"),
    (8000, "Django / Python"),
    (8080, "Go / HTTP"),
    (8501, "Streamlit"),
    (8888, "Jupyter"),
    (9200, "Elasticsearch"),
    (27017, "MongoDB"),
];

/// One program listening on one port, as the OS reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listener {
    pub port: u16,
    pub pid: u32,
    /// Program name, e.g. "node.exe".
    pub name: String,
    /// Address it listens on, e.g. "127.0.0.1" or "0.0.0.0".
    pub address: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortState {
    Free,
    InUse,
    /// Held by Windows itself: shown, but never closable.
    System,
}

impl PortState {
    pub fn label(self) -> &'static str {
        match self {
            PortState::Free => "Free",
            PortState::InUse => "In use",
            PortState::System => "System",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortRow {
    pub port: u16,
    /// What usually runs here (for common ports), or the kind of program that holds it.
    pub label: String,
    pub state: PortState,
    /// Program name and PID, when something holds the port.
    pub process: Option<(String, u32)>,
    /// One of the common ports.
    pub common: bool,
}

impl PortRow {
    /// Case-insensitive match on the port, its label or the program's name.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        q.is_empty()
            || self.port.to_string().contains(&q)
            || self.label.to_ascii_lowercase().contains(&q)
            || self.process.as_ref().is_some_and(|(n, pid)| n.to_ascii_lowercase().contains(&q) || pid.to_string() == q)
    }
}

/// Windows' own processes: closing them would break the system, so we never offer to.
pub fn is_system(name: &str, pid: u32) -> bool {
    pid <= 4
        || matches!(
            name.to_ascii_lowercase().trim_end_matches(".exe"),
            "system" | "registry" | "svchost" | "lsass" | "services" | "wininit" | "csrss" | "smss" | "winlogon" | "spoolsv" | "dns" | "wslrelay"
        )
}

/// The kind of program, from its file name: "node.exe" → "Node.js".
pub fn runtime(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    let n = n.trim_end_matches(".exe");
    Some(match n {
        "node" | "bun" | "deno" | "npm" => "Node.js",
        "python" | "pythonw" | "python3" | "uvicorn" | "gunicorn" => "Python",
        "go" | "air" => "Go",
        "java" | "javaw" => "Java",
        "dotnet" => ".NET",
        "php" | "php-cgi" => "PHP",
        "ruby" | "puma" => "Ruby",
        "postgres" => "PostgreSQL",
        "mysqld" | "mariadbd" => "MySQL",
        "mongod" => "MongoDB",
        "redis-server" => "Redis",
        "nginx" | "httpd" | "caddy" => "Web server",
        _ if n.contains("docker") => "Docker",
        _ => return None,
    })
}

/// Every busy port first (what you came to look for), then the free common ports; lowest port first within each.
pub fn build(listeners: &[Listener]) -> Vec<PortRow> {
    let holder = |port: u16| listeners.iter().filter(|l| l.port == port).min_by_key(|l| l.pid);
    let state_of = |l: &Listener| if is_system(&l.name, l.pid) { PortState::System } else { PortState::InUse };

    let mut rows: Vec<PortRow> = COMMON
        .iter()
        .map(|(port, label)| match holder(*port) {
            Some(l) => PortRow { port: *port, label: label.to_string(), state: state_of(l), process: Some((l.name.clone(), l.pid)), common: true },
            None => PortRow { port: *port, label: label.to_string(), state: PortState::Free, process: None, common: true },
        })
        .collect();

    let mut others: Vec<PortRow> = vec![];
    let mut ports: Vec<u16> = listeners.iter().map(|l| l.port).filter(|p| !COMMON.iter().any(|(c, _)| c == p)).collect();
    ports.sort_unstable();
    ports.dedup();
    for port in ports {
        if let Some(l) = holder(port) {
            others.push(PortRow {
                port,
                label: runtime(&l.name).unwrap_or("").to_string(),
                state: state_of(l),
                process: Some((l.name.clone(), l.pid)),
                common: false,
            });
        }
    }
    rows.extend(others);
    rows.sort_by_key(|r| (r.state == PortState::Free, r.port));
    rows
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub free: usize,
    pub in_use: usize,
    pub system: usize,
}

pub fn counts(rows: &[PortRow]) -> Counts {
    let mut c = Counts::default();
    for r in rows {
        match r.state {
            PortState::Free => c.free += 1,
            PortState::InUse => c.in_use += 1,
            PortState::System => c.system += 1,
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(port: u16, name: &str, pid: u32) -> Listener {
        Listener { port, pid, name: name.into(), address: "127.0.0.1".into() }
    }

    #[test]
    fn common_ports_show_even_when_free() {
        let rows = build(&[]);
        assert_eq!(rows.len(), COMMON.len());
        assert!(rows.iter().all(|r| r.state == PortState::Free && r.common));
    }

    #[test]
    fn a_busy_common_port_names_its_program() {
        let rows = build(&[l(3000, "node.exe", 4242)]);
        let r = rows.iter().find(|r| r.port == 3000).unwrap();
        assert_eq!((r.state, r.process.clone()), (PortState::InUse, Some(("node.exe".into(), 4242))));
        assert_eq!(r.label, "React / Node");
    }

    #[test]
    fn busy_ports_come_first_including_uncommon_ones_with_a_kind() {
        let rows = build(&[l(9999, "python.exe", 7), l(4001, "mystery.exe", 8), l(3000, "node.exe", 9)]);
        assert_eq!(rows.iter().take(3).map(|r| r.port).collect::<Vec<_>>(), vec![3000, 4001, 9999]);
        assert!(rows[3..].iter().all(|r| r.state == PortState::Free && r.common));
        let kind = |port| rows.iter().find(|r| r.port == port).unwrap().label.clone();
        assert_eq!((kind(4001).as_str(), kind(9999).as_str()), ("", "Python"));
    }

    #[test]
    fn ipv4_and_ipv6_listeners_of_one_program_count_once() {
        let rows = build(&[l(9999, "node.exe", 7), l(9999, "node.exe", 7)]);
        assert_eq!(rows.iter().filter(|r| r.port == 9999).count(), 1);
    }

    #[test]
    fn windows_programs_are_system_and_counted_apart() {
        let rows = build(&[l(135, "svchost.exe", 900), l(3000, "node.exe", 1000)]);
        let c = counts(&rows);
        assert_eq!((c.system, c.in_use, c.free), (1, 1, COMMON.len() - 1));
    }

    #[test]
    fn search_matches_port_label_program_or_pid() {
        let r = build(&[l(3000, "node.exe", 4242)]).into_iter().find(|r| r.port == 3000).unwrap();
        assert!(r.matches("300") && r.matches("react") && r.matches("NODE") && r.matches("4242") && r.matches(""));
        assert!(!r.matches("python"));
    }
}
