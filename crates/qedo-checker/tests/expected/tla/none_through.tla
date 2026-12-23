-------------------- MODULE none_through --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES x, next
vars == <<x, next>>

TypeOK ==
    /\ x \in [P -> 0..2]
    /\ next \in [P -> P \cup {none}]

Init ==
    /\ x = [self \in P |-> 0]
    /\ next = [self \in P |-> none]

Set ==
    /\ Assert(next[1] # none, "there is no copy here")
    /\ x' = [x EXCEPT ![next[1]] = 1]
    /\ UNCHANGED next

Take ==
    /\ next' = [next EXCEPT ![1] = 2]
    /\ UNCHANGED x

Next ==
    \/ Set
    \/ Take

Spec == Init /\ [][Next]_vars
============================================================

---- none_through.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
