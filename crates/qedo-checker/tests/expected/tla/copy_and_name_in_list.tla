-------------------- MODULE copy_and_name_in_list --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Q == {"a", "b"}
R == {"a", "b"}

VARIABLES g, h, Q_z, R_z
vars == <<g, h, Q_z, R_z>>

TypeOK ==
    /\ g \in 0..2
    /\ h \in 0..1
    /\ Q_z \in [Q -> 0..1]
    /\ R_z \in [R -> 0..1]

Init ==
    /\ g = 0
    /\ h = 0
    /\ Q_z = [self \in Q |-> 0]
    /\ R_z = [self \in R |-> 0]

Go ==
    /\ g < 2
    /\ Assert((g + 1) \in 0..2, "g would leave its type")
    /\ g' = g + 1
    /\ h' = (IF "b" = "a" THEN 1 ELSE IF "a" = "a" THEN 1 ELSE h)
    /\ UNCHANGED <<Q_z, R_z>>

Next ==
    \/ Go

Spec == Init /\ [][Next]_vars

\* h
h_2 == h = 0
=====================================================================

---- copy_and_name_in_list.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT h_2
