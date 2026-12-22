-------------------- MODULE same_names_doubts --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES a, s
vars == <<a, s>>

TypeOK ==
    /\ a \in 0..3
    /\ s \in SUBSET (0..3)

Init ==
    /\ a = 0
    /\ s = {0, 1, 2}

Change ==
    /\ \E op \in {"up", "twice", "swap", "drop"}:
         /\ LET new_s == IF op = "up" THEN {y + 1: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} ELSE IF op = "twice" THEN {y * 2: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 2}} ELSE IF op = "swap" THEN {3 - y: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} ELSE IF op = "drop" THEN {y - 1: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} ELSE s
                new_s_1 == IF op = "up" THEN {y + 1: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} ELSE IF op = "twice" THEN {y * 2: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 2}} ELSE IF op = "swap" THEN {3 - y: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} ELSE IF op = "drop" THEN {y - 1: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} ELSE s
                y_1 == ((Cardinality(new_s_1) * 2) + a) % 4
            IN  /\ (op = "up" => Assert({y + 1: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} \in SUBSET (0..3), "s would leave its type"))
                /\ ((~(op = "up") /\ op = "twice") => Assert({y * 2: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 2}} \in SUBSET (0..3), "s would leave its type"))
                /\ ((~(op = "up") /\ ~(op = "twice") /\ ~(op = "swap") /\ op = "drop") => Assert({y - 1: y \in {y \in s: y > 0 /\ y # a /\ y # a + 1 /\ y < 3}} \in SUBSET (0..3), "s would leave its type"))
                /\ \E w \in {y_1, 0}:
                     /\ a' = w
                     /\ s' = new_s_1

Next ==
    \/ Change

Spec == Init /\ [][Next]_vars

\* a
a_2 == a < 3
=================================================================

---- same_names_doubts.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a_2
