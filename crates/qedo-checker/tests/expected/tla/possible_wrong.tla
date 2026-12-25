-------------------- MODULE possible_wrong --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES n, bad
vars == <<n, bad>>

TypeOK ==
    /\ n \in 0..3
    /\ bad \in 0..3

Init ==
    /\ n = 0
    /\ bad = 0

A ==
    /\ n' = Min({n + 1, 3})
    /\ bad' = n + 1

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* over
\* Possible if TLC finds this violated.
over == TypeOK => ~(bad = 4)
==============================================================

---- possible_wrong.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- possible_wrong_over.cfg: over
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT over
