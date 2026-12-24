-------------------- MODULE start_rules --------------------
\* Start rules
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n
vars == <<n>>

TypeOK ==
    /\ n \in 0..3

Init ==
    /\ n = 1

more ==
    /\ n < 3
    /\ n' = n + 1

Next ==
    \/ more

Spec == Init /\ [][Next]_vars

\* one
one == n = 1

\* empty
empty == n = 0
===========================================================

---- start_rules.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY one
PROPERTY empty
