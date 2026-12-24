-------------------- MODULE ignore_all --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0

G ==
    /\ x' = (x + 1) % 3

Next ==
    \/ G

Spec == Init /\ [][Next]_vars

View == <<vars = vars>>
==========================================================

---- ignore_all.cfg
SPECIFICATION Spec
CONSTANT none = none
VIEW View
INVARIANT TypeOK
