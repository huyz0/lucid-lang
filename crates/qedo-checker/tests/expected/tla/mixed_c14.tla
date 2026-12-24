-------------------- MODULE mixed_c14 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..3

Init ==
    /\ x = 0

A ==
    /\ ((x + 1) % 4 = 9 => Assert(FALSE, "it?s ? bad"))
    /\ x' = (x + 1) % 4

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* ok
ok == x <= 3
=========================================================

---- mixed_c14.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT ok
