-------------------- MODULE left_out_endless --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n
vars == <<n>>

TypeOK ==
    /\ n \in 0..2

Init ==
    /\ n = 0

A ==
    /\ n' = (n + 1) % 3

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* n
n_2 == n < 3

\* Left out: "same": it is not clear what kind of value this gives back, as it uses itself.

\* Left out: "both": it is not clear what kind of value this gives back, as it uses itself.

\* Left out: "inner": it is not clear what kind of value this gives back, as it uses itself.

\* Left out: "deep": it is not clear what kind of value this gives back, as it uses itself.

\* Left out: "tree": it is not clear what kind of value this gives back, as it uses itself.

\* Left out: "nest": it is not clear what kind of value this gives back, as it uses itself.

\* Left out: "wrap": this mixes different kinds of values, which TLA+ tools cannot compare.

\* Left out: "items": this mixes different kinds of values, which TLA+ tools cannot compare.
================================================================

---- left_out_endless.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT n_2

---- left out: same: it is not clear what kind of value this gives back, as it uses itself

---- left out: both: it is not clear what kind of value this gives back, as it uses itself

---- left out: inner: it is not clear what kind of value this gives back, as it uses itself

---- left out: deep: it is not clear what kind of value this gives back, as it uses itself

---- left out: tree: it is not clear what kind of value this gives back, as it uses itself

---- left out: nest: it is not clear what kind of value this gives back, as it uses itself

---- left out: wrap: this mixes different kinds of values, which TLA+ tools cannot compare

---- left out: items: this mixes different kinds of values, which TLA+ tools cannot compare
