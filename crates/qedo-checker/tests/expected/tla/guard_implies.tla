-------------------- MODULE guard_implies --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES row, ready
vars == <<row, ready>>

TypeOK ==
    /\ Len(row) <= 2 /\ row \in Seq(0..2)
    /\ ready \in BOOLEAN

Init ==
    /\ row = <<>>
    /\ ready = TRUE

A ==
    /\ (ready => (row = <<>> \/ row[1] = 1)) = TRUE
    /\ row' = <<1>>
    /\ UNCHANGED ready

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
=============================================================

---- guard_implies.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
