-------------------- MODULE nested_maps --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES g
vars == <<g>>

TypeOK ==
    /\ g \in [0..1 -> [0..1 -> 0..5]]

Init ==
    /\ g = (1 :> ((1 :> 4) @@ (0 :> 3))) @@ (0 :> ((1 :> 2) @@ (0 :> 1)))

A ==
    /\ g' = [g EXCEPT ![0][0] = 5]

B ==
    /\ g' = (1 :> ((1 :> 4) @@ (0 :> 3))) @@ (0 :> ((1 :> 2) @@ (0 :> 1)))

Next ==
    \/ A
    \/ B

Spec == Init /\ [][Next]_vars

\* a
a == g[1][1] = 4
===========================================================

---- nested_maps.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
