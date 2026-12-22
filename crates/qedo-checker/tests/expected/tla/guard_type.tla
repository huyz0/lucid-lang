-------------------- MODULE guard_type --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES r, b, c, d
vars == <<r, b, c, d>>

TypeOK ==
    /\ r = none \/ (Len(r) <= 2 /\ r \in Seq(1..2))
    /\ b \in BOOLEAN
    /\ c \in BOOLEAN
    /\ d \in 0..1

Init ==
    /\ r = none
    /\ b = FALSE
    /\ c = TRUE
    /\ d = 0

A ==
    /\ (c => Assert((IF b THEN none ELSE <<(2 + d) - d>>) = none \/ (Len((IF b THEN none ELSE <<(2 + d) - d>>)) <= 2 /\ (IF b THEN none ELSE <<(2 + d) - d>>) \in Seq(1..2)), "r would leave its type")) = TRUE
    /\ r' = (IF c THEN <<1>> ELSE r)
    /\ b' = (~b)
    /\ UNCHANGED <<c, d>>

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
==========================================================

---- guard_type.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
