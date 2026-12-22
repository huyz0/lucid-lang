-------------------- MODULE place_match --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES u, m
vars == <<u, m>>

TypeOK ==
    /\ u \in [type: {"Ping"}] \cup [type: {"D"}, n: 0..1]
    /\ m \in [0..1 -> 0..1]

Init ==
    /\ u = [type |-> "Ping"]
    /\ m = (1 :> 0) @@ (0 :> 0)

actA ==
    /\ u' = (IF u.type = "D" THEN u ELSE IF TRUE THEN [type |-> "D", n |-> 1] ELSE u)
    /\ m' = (IF u.type = "D" THEN [m EXCEPT ![u.n] = 1] ELSE m)

Next ==
    \/ actA

Spec == Init /\ [][Next]_vars
===========================================================

---- place_match.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
