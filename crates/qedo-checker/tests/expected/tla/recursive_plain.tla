-------------------- MODULE recursive_plain --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

RECURSIVE low
low == x < 3 \/ low

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0

A ==
    /\ x' = (x + 1) % 3

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* always
always == low
===============================================================

---- recursive_plain.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT always
