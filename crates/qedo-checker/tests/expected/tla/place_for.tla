-------------------- MODULE place_for --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES l, m, x
vars == <<l, m, x>>

TypeOK ==
    /\ Len(l) <= 1 /\ l \in Seq(0..1)
    /\ m \in [0..1 -> 0..1]
    /\ x \in [P -> 0..1]

Init ==
    /\ l = <<>>
    /\ m = (1 :> 0) @@ (0 :> 0)
    /\ x = [self \in P |-> 0]

A ==
    /\ m' = (IF 1 <= Len(l) THEN [m EXCEPT ![l[1]] = 1] ELSE m)
    /\ UNCHANGED <<l, x>>

B ==
    /\ l' = <<1>>
    /\ UNCHANGED <<m, x>>

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars
=========================================================

---- place_for.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
