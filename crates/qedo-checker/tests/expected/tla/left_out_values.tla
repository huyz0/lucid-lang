-------------------- MODULE left_out_values --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n, s
vars == <<n, s>>

TypeOK ==
    /\ n \in 0..1
    /\ s \in SUBSET (0..1)

Init ==
    /\ n = 0
    /\ s = {1}

A ==
    /\ n' = 1 - n
    /\ UNCHANGED s

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* empty
empty == Len(<<>>) = 0

\* Left out: "values": it is not clear what kind of collection this is.
===============================================================

---- left_out_values.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT empty

---- left out: values: it is not clear what kind of collection this is
