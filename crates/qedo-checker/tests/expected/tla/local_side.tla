-------------------- MODULE local_side --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES s, y
vars == <<s, y>>

TypeOK ==
    /\ s \in SUBSET (0..2)
    /\ y \in 0..2

Init ==
    /\ s = {1}
    /\ y = 0

A ==
    /\ LET test == y = 0 \/ (\E j \in s: j > 1)
           j_1 == IF Cardinality(s) > 0 THEN Min(s) ELSE 1
       IN  /\ s' = (IF test THEN s ELSE {k \in 0..2: k > y})
           /\ y' = (IF test THEN j_1 ELSE 0)

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* y
\* Possible if TLC finds this violated.
y_2 == TypeOK => ~(y = 1)
==========================================================

---- local_side.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- local_side_y_2.cfg: y
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT y_2
