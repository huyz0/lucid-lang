-------------------- MODULE rule_and --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y
vars == <<x, y>>

TypeOK ==
    /\ x \in 0..2
    /\ y \in 0..2

Init ==
    /\ x = 0
    /\ y = 0

A ==
    /\ x' = (x + 1) % 3
    /\ UNCHANGED y

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* rule
rule == (x = 2 /\ y = 0) = TRUE
========================================================

---- rule_and.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY rule
