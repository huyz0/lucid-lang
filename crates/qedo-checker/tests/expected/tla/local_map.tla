-------------------- MODULE local_map --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES y, m, s
vars == <<y, m, s>>

TypeOK ==
    /\ y \in 0..9
    /\ m \in [0..1 -> 0..3]
    /\ s \in SUBSET (0..3)

Init ==
    /\ y = 0
    /\ m = (1 :> 0) @@ (0 :> 0)
    /\ s = {1, 2}

A ==
    /\ LET new_m == [k \in {x % 2: x \in {x \in 0..3: x \in s}} |-> LET x_2 == CHOOSE x \in {x \in 0..3: x \in s}: x % 2 = k /\ \A x_1 \in {x_1 \in 0..3: x_1 \in s}: x_1 % 2 = k => ~(x < x_1) IN x_2]
       IN  /\ m' = new_m
           /\ UNCHANGED <<y, s>>

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
=========================================================

---- local_map.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
