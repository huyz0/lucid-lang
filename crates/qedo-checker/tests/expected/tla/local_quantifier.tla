-------------------- MODULE local_quantifier --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES s, f, y
vars == <<s, f, y>>

TypeOK ==
    /\ s \in SUBSET (0..2)
    /\ f \in BOOLEAN
    /\ y \in 0..2

Init ==
    /\ s = {0, 1}
    /\ f = FALSE
    /\ y = 0

A ==
    /\ \E a_1 \in s:
         /\ f' = (\A a, b \in s: a = b)
         /\ y' = a_1
         /\ UNCHANGED s

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
================================================================

---- local_quantifier.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
