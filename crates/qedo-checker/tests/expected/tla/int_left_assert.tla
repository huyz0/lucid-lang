-------------------- MODULE int_left_assert --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in Int

Init ==
    /\ x = 0

A ==
    /\ IF (x + 1) \in 0..3
       THEN /\ Assert(x + 1 <= 3, "small")
            /\ x' = x + 1
       ELSE UNCHANGED vars

Next ==
    \/ A

Spec == Init /\ [][Next]_vars
===============================================================

---- int_left_assert.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
