//! Models of common designs, for `refines "patterns/lock"`.
//!
//! `qedo induct` proves the rules of each for every size. A model that
//! refines one follows the same rules.

/// The name after `patterns/`, and the source.
pub const ALL: [(&str, &str); 8] = [
    ("lock", include_str!("patterns/lock.qed")),
    (
        "read_write_lock",
        include_str!("patterns/read_write_lock.qed"),
    ),
    ("semaphore", include_str!("patterns/semaphore.qed")),
    ("lease", include_str!("patterns/lease.qed")),
    ("once", include_str!("patterns/once.qed")),
    ("retry", include_str!("patterns/retry.qed")),
    ("saga", include_str!("patterns/saga.qed")),
    ("permission", include_str!("patterns/permission.qed")),
];

/// The source of a pattern.
pub fn source(name: &str) -> Option<&'static str> {
    find(&ALL, name)
}

/// The source called `name` in `all`.
pub fn find(all: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    let found = all.iter().find(|(known, _)| *known == name);
    found.map(|(_, source)| *source)
}

/// What a pattern or a part of the library is for: the comment at its start.
pub fn about(source: &str) -> String {
    let lines = source.lines().map_while(|line| line.strip_prefix("# "));
    lines.collect::<Vec<_>>().join(" ")
}
