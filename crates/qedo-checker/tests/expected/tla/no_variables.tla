-------------------- MODULE no_variables --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES unused
vars == <<unused>>

TypeOK ==
    TRUE

Init ==
    /\ unused = 0

Next ==
    FALSE

Spec == Init /\ [][Next]_vars

\* a
a == 1 = 1
============================================================

---- no_variables.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a
