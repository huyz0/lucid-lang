-------------------- MODULE late --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES row, x
vars == <<row, x>>

TypeOK ==
    /\ Len(row) <= 2 /\ row \in Seq(0..1)
    /\ x \in 0..3

Init ==
    /\ row = <<1, 1>>
    /\ x = 0

A ==
    /\ ((1 <= Len(row) /\ row[1] = 1) => Assert((x + 2) \in 0..3, "x would leave its type"))
    /\ ((2 <= Len(row) /\ row[2] = 1) => Assert(((IF 1 <= Len(row) THEN IF row[1] = 1 THEN x + 2 ELSE x ELSE x) + 2) \in 0..3, "x would leave its type"))
    /\ x' = 0
    /\ UNCHANGED row

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
====================================================

---- late.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
