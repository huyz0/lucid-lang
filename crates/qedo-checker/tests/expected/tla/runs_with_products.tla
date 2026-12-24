-------------------- MODULE runs_with_products --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, y, now
vars == <<x, y, now>>

both == x * y
twice(n) == 2 * n

TypeOK ==
    /\ x \in 0..3
    /\ y \in 0..3
    /\ now \in 0..1

Init ==
    /\ x = 0
    /\ y = 1
    /\ now = 0

A ==
    /\ x' = 3 - x
    /\ UNCHANGED <<y, now>>

Next ==
    \/ A

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(A /\ ~ENABLED (A /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* def
def == <>(\E now_1 \in {vars}: both = 3)

\* param
param == [](<>(\E now_1 \in {vars}: (twice(x) = 6 /\ now = 0) /\ vars = vars))

\* plain
plain == (\E now_1 \in {vars}: x * y = 0) ~> (\E now_1 \in {vars}: x = 3 /\ 2 * y = 2)

\* broken
broken == <>([](\E now_1 \in {vars}: x * y = 3))

\* start
start == (\E now_1 \in {vars}: x * y = 0) /\ <>(\E now_1 \in {vars}: x * x = 9)
==================================================================

---- runs_with_products.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY def
PROPERTY param
PROPERTY plain
PROPERTY broken
PROPERTY start
