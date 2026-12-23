-------------------- MODULE none_id --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES h, k, x
vars == <<h, k, x>>

TypeOK ==
    /\ h \in P \cup {none}
    /\ k \in (0..2) \cup {none}
    /\ x \in [P -> 0..1]

Init ==
    /\ h = 1
    /\ k = 0
    /\ x = [self \in P |-> 0]

Set ==
    /\ h' = none
    /\ k' = (IF h # none THEN h ELSE Assert(FALSE, "there is no copy here"))
    /\ UNCHANGED x

Next ==
    \/ Set

Spec == Init /\ [][Next]_vars
=======================================================

---- none_id.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
