-------------------- MODULE copy_missing --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES n, x
vars == <<n, x>>

TypeOK ==
    /\ n \in 0..2
    /\ x \in [P -> 0..1]

Init ==
    /\ n = 1
    /\ x = [self \in P |-> 0]

A ==
    /\ n' = (n + 1) % 3
    /\ UNCHANGED x

B ==
    /\ x' = [x EXCEPT ![(IF n \in P THEN n ELSE Assert(FALSE, "there is no such copy of P"))] = 1]
    /\ UNCHANGED n

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars
============================================================

---- copy_missing.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
