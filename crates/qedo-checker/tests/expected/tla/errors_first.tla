-------------------- MODULE errors_first --------------------
\* First of empty
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES l, x
vars == <<l, x>>

TypeOK ==
    /\ Len(l) <= 2 /\ l \in Seq(0..3)
    /\ x \in 0..3

Init ==
    /\ l = <<1>>
    /\ x = 0

Pop ==
    /\ Len(l) > 0
    /\ l' = Tail(l)
    /\ UNCHANGED x

Peek ==
    /\ x' = Head(l)
    /\ UNCHANGED l

Next ==
    \/ Pop
    \/ Peek

Spec == Init /\ [][Next]_vars
============================================================

---- errors_first.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
