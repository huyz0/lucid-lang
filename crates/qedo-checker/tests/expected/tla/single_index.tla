-------------------- MODULE single_index --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

One == {1}

VARIABLES k, z, y
vars == <<k, z, y>>

TypeOK ==
    /\ k \in 0..2
    /\ z \in 0..1
    /\ y \in 0..1

Init ==
    /\ k = 1
    /\ z = 0
    /\ y = 0

Pick ==
    /\ \E v \in 1..2:
         /\ k' = v
         /\ UNCHANGED <<z, y>>

Read ==
    /\ LET new_z == (IF (IF k \in One THEN k ELSE Assert(FALSE, "there is no such copy of One")) # none THEN y ELSE Assert(FALSE, "there is no copy here"))
       IN  /\ z' = new_z
           /\ UNCHANGED <<k, y>>

Next ==
    \/ Pick
    \/ Read

Spec == Init /\ [][Next]_vars

\* x
x == y < 1
============================================================

---- single_index.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x
