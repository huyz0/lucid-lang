//! Definitions that many models need, for `use "library/quorums" as Q`.

/// The name after `library/`, and the source.
pub const ALL: [(&str, &str); 3] = [
    ("clocks", include_str!("library/clocks.qed")),
    ("graphs", include_str!("library/graphs.qed")),
    ("quorums", include_str!("library/quorums.qed")),
];
