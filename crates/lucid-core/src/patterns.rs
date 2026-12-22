//! Models of common designs, for `refines "patterns/lock"`.
//!
//! `lucid induct` proves the rules of each for every size. A model that
//! refines one follows the same rules.

/// The name after `patterns/`, and the source.
pub const ALL: [(&str, &str); 8] = [
    ("lock", include_str!("patterns/lock.lucid")),
    (
        "read_write_lock",
        include_str!("patterns/read_write_lock.lucid"),
    ),
    ("semaphore", include_str!("patterns/semaphore.lucid")),
    ("lease", include_str!("patterns/lease.lucid")),
    ("once", include_str!("patterns/once.lucid")),
    ("retry", include_str!("patterns/retry.lucid")),
    ("saga", include_str!("patterns/saga.lucid")),
    ("permission", include_str!("patterns/permission.lucid")),
];

/// The source of a pattern.
pub fn source(name: &str) -> Option<&'static str> {
    let found = ALL.iter().find(|(known, _)| *known == name);
    found.map(|(_, source)| *source)
}

/// What a pattern is for: the comment at its start.
pub fn about(source: &str) -> String {
    let lines = source.lines().map_while(|line| line.strip_prefix("# "));
    lines.collect::<Vec<_>>().join(" ")
}
