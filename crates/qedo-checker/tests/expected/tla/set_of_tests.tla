-------------------- MODULE set_of_tests --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x, s, pairs, out
vars == <<x, s, pairs, out>>

TypeOK ==
    /\ x \in 0..1
    /\ s \in SUBSET (0..1)
    /\ pairs \in SUBSET ((0..1) \X (0..1))
    /\ out \in SUBSET BOOLEAN

Init ==
    /\ x = 0
    /\ s = {0}
    /\ pairs = {<<0, 1>>}
    /\ out = {}

One ==
    /\ out' = {(x \in s)}
    /\ UNCHANGED <<x, s, pairs>>

Two ==
    /\ out' = {(<<x, 1>> \in pairs), x = 1}
    /\ UNCHANGED <<x, s, pairs>>

Each ==
    /\ out' = {(x \in s): y \in {y \in 0..1: y > 0}}
    /\ UNCHANGED <<x, s, pairs>>

Pairs ==
    /\ out' = {(<<x, y>> \in pairs): y \in 0..1}
    /\ UNCHANGED <<x, s, pairs>>

With ==
    /\ out' = out \cup {(x \in s)}
    /\ UNCHANGED <<x, s, pairs>>

Move ==
    /\ x' = 1 - x
    /\ s' = {1 - x}
    /\ UNCHANGED <<pairs, out>>

Next ==
    \/ One
    \/ Two
    \/ Each
    \/ Pairs
    \/ With
    \/ Move

Spec == Init /\ [][Next]_vars

\* some
some == Cardinality(out) <= 2
============================================================

---- set_of_tests.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT some
