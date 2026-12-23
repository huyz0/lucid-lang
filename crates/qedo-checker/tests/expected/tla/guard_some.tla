-------------------- MODULE guard_some --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES row, x
vars == <<row, x>>

TypeOK ==
    /\ Len(row) <= 3 /\ row \in Seq(0..2)
    /\ x \in 0..1

Init ==
    /\ row = <<2>>
    /\ x = 0

A ==
    /\ (\E i \in 0..2: row[i + 1] = 2) = TRUE
    /\ x' = 1 - x
    /\ UNCHANGED row

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
==========================================================

---- guard_some.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
