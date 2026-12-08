#![forbid(unsafe_code)]
//! SigmaOS-application-apis-2 — live D-Bus name-ownership audit.
//!
//! Parses `busctl list` output (system + user buses): well-known
//! names vs unique :1.N connections, owning PID/process/unit,
//! and duplicates/conflicts.

/// One bus name ownership row.
#[derive(Debug, Clone, PartialEq)]
pub struct NameOwner {
    pub name: String,
    pub pid: u32,
    pub process: String,
    pub user: String,
    pub connection: String,
    pub unit: String,
    pub session: String,
    pub well_known: bool, // not :1.N style
}

/// Parse `busctl list` table. Columns are whitespace-separated;
/// NAME may contain dots/colons (no spaces), PROCESS may contain
/// spaces (truncate at known column boundaries is fragile — we
/// parse from the RIGHT for UNIT/SESSION/DESCRIPTION).
pub fn parse_busctl(text: &str) -> Vec<NameOwner> {
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        if idx == 0 && line.starts_with("NAME") {
            continue;
        } // header
        let t = line.trim_end();
        if t.trim().is_empty() {
            continue;
        }
        // columns: NAME PID PROCESS USER CONNECTION UNIT SESSION DESCRIPTION
        // NAME, PID, CONNECTION, UNIT are single tokens; PROCESS/USER may have spaces.
        let mut it = t.split_whitespace();
        let Some(name) = it.next() else { continue };
        let Some(pid_s) = it.next() else { continue };
        let pid: u32 = match pid_s.parse() {
            Ok(p) => p,
            Err(_) => continue,
        };
        // remaining tokens: PROCESS... USER... CONNECTION UNIT SESSION DESCRIPTION
        let rest: Vec<&str> = it.collect();
        if rest.len() < 4 {
            continue;
        }
        // connection is like :1.14 — find it
        let conn_pos = rest.iter().position(|t| {
            t.starts_with(':')
                && t[1..]
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
        });
        let Some(ci) = conn_pos else { continue };
        // last token before :conn is USER; everything before is PROCESS
        let user = rest[ci - 1].to_string();
        let process = rest[..ci - 1].join(" ");
        let conn = rest[ci].to_string();
        // after connection: UNIT SESSION DESCRIPTION
        let tail = &rest[ci + 1..];
        if tail.len() < 2 {
            continue;
        }
        let unit = tail[0].to_string();
        let session = tail.get(1).map(|s| s.to_string()).unwrap_or_default();
        let well_known = !name.starts_with(':');
        out.push(NameOwner {
            name: name.to_string(),
            pid,
            process,
            user,
            connection: conn,
            unit,
            session,
            well_known,
        });
    }
    out
}

/// Well-known names only.
pub fn well_known(owners: &[NameOwner]) -> Vec<&NameOwner> {
    owners.iter().filter(|o| o.well_known).collect()
}

/// Unique connections only.
pub fn unique(owners: &[NameOwner]) -> Vec<&NameOwner> {
    owners.iter().filter(|o| !o.well_known).collect()
}

/// Find name conflicts: same well-known name owned twice (shouldn't happen).
pub fn conflicts(owners: &[NameOwner]) -> Vec<(&String, usize)> {
    let mut counts = std::collections::BTreeMap::new();
    for o in owners.iter().filter(|o| o.well_known) {
        *counts.entry(&o.name).or_insert(0usize) += 1;
    }
    counts.into_iter().filter(|(_, n)| *n > 1).collect()
}

/// Per-unit name counts (which services own most names).
pub fn by_unit(owners: &[NameOwner]) -> Vec<(String, usize)> {
    let mut m = std::collections::BTreeMap::new();
    for o in owners {
        *m.entry(o.unit.clone()).or_insert(0usize) += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.1));
    v
}

/// Live system bus inventory.
pub fn live_system() -> Vec<NameOwner> {
    let Ok(o) = std::process::Command::new("busctl").arg("list").output() else {
        return vec![];
    };
    if !o.status.success() {
        return vec![];
    }
    parse_busctl(&String::from_utf8_lossy(&o.stdout))
}

/// Live user bus inventory.
pub fn live_user() -> Vec<NameOwner> {
    let Ok(o) = std::process::Command::new("busctl")
        .args(["--user", "list"])
        .output()
    else {
        return vec![];
    };
    if !o.status.success() {
        return vec![];
    }
    parse_busctl(&String::from_utf8_lossy(&o.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rows() {
        let t = "NAME                          PID PROCESS         USER CONNECTION UNIT SESSION DESCRIPTION\n:1.0  883 systemd-timesyn systemd-timesync :1.0 systemd-timesyncd.service - -\norg.foo.Bar  100 proc user :1.5 app.service - -\n";
        let v = parse_busctl(t);
        assert_eq!(v.len(), 2);
        assert!(!v[0].well_known);
        assert_eq!(v[0].process, "systemd-timesyn");
        assert_eq!(v[0].user, "systemd-timesync");
        assert!(v[1].well_known);
        assert_eq!(v[1].name, "org.foo.Bar");
    }

    #[test]
    fn conflicts_none() {
        let v = vec![NameOwner {
            name: "a".into(),
            pid: 1,
            process: "p".into(),
            user: "u".into(),
            connection: ":1.1".into(),
            unit: "-".into(),
            session: "-".into(),
            well_known: true,
        }];
        assert!(conflicts(&v).is_empty());
    }

    #[test]
    fn by_unit_counts() {
        let v = vec![
            NameOwner {
                name: "a".into(),
                pid: 1,
                process: "p".into(),
                user: "u".into(),
                connection: ":1.1".into(),
                unit: "svc1".into(),
                session: "-".into(),
                well_known: true,
            },
            NameOwner {
                name: "b".into(),
                pid: 1,
                process: "p".into(),
                user: "u".into(),
                connection: ":1.2".into(),
                unit: "svc1".into(),
                session: "-".into(),
                well_known: false,
            },
        ];
        let u = by_unit(&v);
        assert_eq!(u[0].0, "svc1");
        assert_eq!(u[0].1, 2);
    }
}
