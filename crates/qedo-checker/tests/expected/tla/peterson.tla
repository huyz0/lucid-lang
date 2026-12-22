-------------------- MODULE peterson --------------------
\* Peterson
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

P == 1..2

VARIABLES flag, turn, in_critical, pc
vars == <<flag, turn, in_critical, pc>>

other(p) == 3 - p

TypeOK ==
    /\ flag \in [1..2 -> BOOLEAN]
    /\ turn \in 1..2
    /\ in_critical \in 0..2

Init ==
    /\ flag = [x \in 1..2 |-> FALSE]
    /\ turn = 1
    /\ in_critical = 0
    /\ pc = [self \in P |-> "start"]

P_start(self) ==
    /\ pc[self] = "start"
    /\ flag' = [flag EXCEPT ![self] = TRUE]
    /\ pc' = [pc EXCEPT ![self] = "set_turn"]
    /\ UNCHANGED <<turn, in_critical>>

P_set_turn(self) ==
    /\ pc[self] = "set_turn"
    /\ turn' = other(self)
    /\ pc' = [pc EXCEPT ![self] = "wait"]
    /\ UNCHANGED <<flag, in_critical>>

P_wait(self) ==
    /\ pc[self] = "wait"
    /\ (~flag[other(self)] \/ turn = self) = TRUE
    /\ Assert((in_critical + 1) \in 0..2, "in_critical would leave its type")
    /\ in_critical' = in_critical + 1
    /\ pc' = [pc EXCEPT ![self] = "critical"]
    /\ UNCHANGED <<flag, turn>>

P_critical(self) ==
    /\ pc[self] = "critical"
    /\ Assert(in_critical = 1, "two processes in the critical section")
    /\ Assert((in_critical - 1) \in 0..2, "in_critical would leave its type")
    /\ in_critical' = in_critical - 1
    /\ pc' = [pc EXCEPT ![self] = "leave"]
    /\ UNCHANGED <<flag, turn>>

P_leave(self) ==
    /\ pc[self] = "leave"
    /\ flag' = [flag EXCEPT ![self] = FALSE]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ UNCHANGED <<turn, in_critical>>

P_process(self) ==
    \/ P_start(self)
    \/ P_set_turn(self)
    \/ P_wait(self)
    \/ P_critical(self)
    \/ P_leave(self)

Next ==
    \/ \E self \in P: P_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in P: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Fairness ==
    /\ \A self \in P: WF_vars(P_process(self))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* mutual exclusion
mutual_exclusion == in_critical <= 1

\* no starvation
no_starvation ==
    /\ (pc[1] = "wait" ~> pc[1] = "critical")
    /\ (pc[2] = "wait" ~> pc[2] = "critical")
========================================================

---- peterson.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT mutual_exclusion
PROPERTY no_starvation
