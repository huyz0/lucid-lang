-------------------- MODULE settings_plain --------------------
\* Plain settings
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0

Up ==
    /\ x < 2
    /\ x' = x + 1

Next ==
    \/ Up

Spec == Init /\ [][Next]_vars
==============================================================

---- settings_plain.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
