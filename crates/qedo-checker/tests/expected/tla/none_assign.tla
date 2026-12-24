-------------------- MODULE none_assign --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES h, x
vars == <<h, x>>

TypeOK ==
    /\ h \in P \cup {none}
    /\ x \in [P -> 0..2]

Init ==
    /\ h = none
    /\ x = [self \in P |-> 0]

Set ==
    /\ Assert(h # none, "there is no copy here")
    /\ x' = [x EXCEPT ![h] = 1]
    /\ UNCHANGED h

Take ==
    /\ h = none
    /\ \E p \in P:
         /\ h' = p
         /\ UNCHANGED x

Next ==
    \/ Set
    \/ Take

Spec == Init /\ [][Next]_vars
===========================================================

---- none_assign.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
