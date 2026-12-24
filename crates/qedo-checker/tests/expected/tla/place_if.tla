-------------------- MODULE place_if --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES l, m
vars == <<l, m>>

TypeOK ==
    /\ Len(l) <= 1 /\ l \in Seq(0..1)
    /\ m \in [0..1 -> 0..1]

Init ==
    /\ l = <<>>
    /\ m = (1 :> 0) @@ (0 :> 0)

A ==
    /\ m' = (IF Len(l) > 0 THEN [m EXCEPT ![l[1]] = 1] ELSE m)
    /\ UNCHANGED l

B ==
    /\ l' = <<1>>
    /\ UNCHANGED m

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars
========================================================

---- place_if.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
