-------------------- MODULE fail_assert --------------------
\* Fail and assert
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..5

Init ==
    /\ x = 0

Up ==
    /\ Assert(x + 1 # 3, "x must skip 3")
    /\ x' = x + 1

Boom ==
    /\ x = 5
    /\ Assert(FALSE, "reached the end")

Next ==
    \/ Up
    \/ Boom

Spec == Init /\ [][Next]_vars
===========================================================

---- fail_assert.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
