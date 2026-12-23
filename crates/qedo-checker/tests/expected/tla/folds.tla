-------------------- MODULE folds --------------------
\* Folds
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n, l, who
vars == <<n, l, who>>

TypeOK ==
    /\ n \in 0..4
    /\ Len(l) <= 3 /\ l \in Seq(0..4)
    /\ who \in SUBSET {"ana", "ben", "eve"}

Init ==
    /\ n \in 0..4
    /\ l = <<2, 0, 1>>
    /\ who = {}

Add ==
    /\ \E p \in {"ana", "ben", "eve"}:
         /\ who' = who \cup {p}
         /\ UNCHANGED <<n, l>>

Next ==
    \/ Add

Spec == Init /\ [][Next]_vars

\* Left out: "factorial": `fold` is not supported yet.

\* Left out: "nothing to do": `fold` is not supported yet.

\* Left out: "in order": `fold` is not supported yet.

\* Left out: "a filter": `fold` is not supported yet.

\* Left out: "the result in the filter": `fold` is not supported yet.

\* Left out: "two names": `fold` is not supported yet.

\* Left out: "a map": `fold` is not supported yet.

\* Left out: "nested": `fold` is not supported yet.

\* Left out: "the first that fits": `choose` is not supported yet.

\* Left out: "with a filter": `choose` is not supported yet.

\* Left out: "a choice of names": `choose` is not supported yet.

\* Left out: "no choice": `choose` is not supported yet.

\* Left out: "not a condition": `choose` is not supported yet.
=====================================================

---- folds.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- left out: factorial: `fold` is not supported yet

---- left out: nothing to do: `fold` is not supported yet

---- left out: in order: `fold` is not supported yet

---- left out: a filter: `fold` is not supported yet

---- left out: the result in the filter: `fold` is not supported yet

---- left out: two names: `fold` is not supported yet

---- left out: a map: `fold` is not supported yet

---- left out: nested: `fold` is not supported yet

---- left out: the first that fits: `choose` is not supported yet

---- left out: with a filter: `choose` is not supported yet

---- left out: a choice of names: `choose` is not supported yet

---- left out: no choice: `choose` is not supported yet

---- left out: not a condition: `choose` is not supported yet
