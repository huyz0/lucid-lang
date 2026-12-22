-------------------- MODULE guard_type --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES r, b, c
vars == <<r, b, c>>

TypeOK ==
    /\ r = none \/ (Len(r) <= 2 /\ r \in Seq(Int))
    /\ b \in BOOLEAN
    /\ c \in BOOLEAN

Init ==
    /\ r = none
    /\ b = FALSE
    /\ c = TRUE

A ==
    /\ (c => Assert((IF b THEN none ELSE <<2>>) = none \/ (Len((IF b THEN none ELSE <<2>>)) <= 2 /\ (IF b THEN none ELSE <<2>>) \in Seq(Int)), "r would leave its type")) = TRUE
    /\ r' = (IF c THEN <<0>> ELSE r)
    /\ b' = (~b)
    /\ UNCHANGED c

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
==========================================================

---- guard_type.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
