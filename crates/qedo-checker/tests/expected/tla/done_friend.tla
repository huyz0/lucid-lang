-------------------- MODULE done_friend --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

A == 1..2

VARIABLES friend, pc
vars == <<friend, pc>>

TypeOK ==
    /\ friend \in [A -> A \cup {none}]

Init ==
    /\ friend = [self \in A |-> none]
    /\ pc = [self \in A |-> "start"]

A_start(self) ==
    /\ pc[self] = "start"
    /\ friend[self] = none
    /\ friend' = [friend EXCEPT ![self] = self]
    /\ pc' = [pc EXCEPT ![self] = "line 8"]

A_line_8(self) ==
    /\ pc[self] = "line 8"
    /\ friend' = [friend EXCEPT ![self] = 1]
    /\ pc' = [pc EXCEPT ![self] = "Done"]

A_process(self) ==
    \/ A_start(self)
    \/ A_line_8(self)

Next ==
    \/ \E self \in A: A_process(self)

Spec == Init /\ [][Next]_vars

\* reached
\* Possible if TLC finds this violated.
reached == TypeOK => ~(friend[2] # none /\ pc[friend[2]] = "Done")

\* late
late == friend[1] = none \/ ~(pc[friend[1]] = "Done")

\* none
none_2 == ~(pc[friend[1]] = "Done")
===========================================================

---- done_friend.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT late
INVARIANT none_2

---- done_friend_reached.cfg: reached
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT reached
