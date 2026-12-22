-------------------- MODULE recursive_turns --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n, seen
vars == <<n, seen>>

RECURSIVE turn(_)
turn(k) == IF k = 0 THEN <<"a", "b", "c">> ELSE <<turn(k - 1)[2], turn(k - 1)[3], turn(k - 1)[1]>>

TypeOK ==
    /\ n \in 0..3
    /\ seen \in SUBSET {"a", "b", "c"}

Init ==
    /\ n = 0
    /\ seen = {}

Go ==
    /\ n < 3
    /\ LET new_seen == (IF "b" \in {turn(n + 1)[1]} THEN (IF "a" \in {turn(n + 1)[1]} THEN seen \cup {"a"} ELSE seen) \cup {"b"} ELSE IF "a" \in {turn(n + 1)[1]} THEN seen \cup {"a"} ELSE seen) \cup {"c"}
       IN  /\ n' = n + 1
           /\ seen' = (IF "c" \in {turn(n + 1)[1]} THEN new_seen ELSE IF "b" \in {turn(n + 1)[1]} THEN (IF "a" \in {turn(n + 1)[1]} THEN seen \cup {"a"} ELSE seen) \cup {"b"} ELSE IF "a" \in {turn(n + 1)[1]} THEN seen \cup {"a"} ELSE seen)

Next ==
    \/ Go

\* The run may stop here, so this is no deadlock.
Ended == n = 3
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* all get a turn
\* Possible if TLC finds this violated.
all_get_a_turn == TypeOK => ~("c" \in seen)
===============================================================

---- recursive_turns.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- recursive_turns_all_get_a_turn.cfg: all get a turn
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT all_get_a_turn
