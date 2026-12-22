-------------------- MODULE timers --------------------
\* Timers
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES fired, wait, pc
vars == <<fired, wait, pc>>

TypeOK ==
    /\ fired \in 0..2
    /\ wait \in (0..3) \cup {none}

Init ==
    /\ fired = 0
    /\ wait = none
    /\ pc = "start"

Node_start ==
    /\ pc = "start"
    /\ wait' = 2
    /\ pc' = "ready"
    /\ UNCHANGED fired

Node_ready ==
    /\ pc = "ready"
    /\ wait = 0
    /\ Assert((fired + 1) \in 0..2, "fired would leave its type")
    /\ fired' = fired + 1
    /\ pc' = "again"
    /\ UNCHANGED wait

Node_again ==
    /\ pc = "again"
    /\ wait' = 1
    /\ pc' = "done"
    /\ UNCHANGED fired

Node_done ==
    /\ pc = "done"
    /\ wait = 0
    /\ Assert((fired + 1) \in 0..2, "fired would leave its type")
    /\ fired' = fired + 1
    /\ pc' = "Done"
    /\ UNCHANGED wait

Node_process ==
    \/ Node_start
    \/ Node_ready
    \/ Node_again
    \/ Node_done

Tick ==
    /\ (wait # none /\ wait > 0)
    /\ wait' = (IF (wait # none /\ wait > 0) THEN wait - 1 ELSE wait)
    /\ UNCHANGED <<fired, pc>>

Next ==
    \/ Node_process
    \/ Tick

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Fairness ==
    /\ WF_vars(Node_process)
    /\ WF_vars(Tick)

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* fires twice
fires_twice == <>(fired = 2)

\* not before time
not_before_time == ~(fired = 1 /\ pc = "ready")
======================================================

---- timers.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT not_before_time
PROPERTY fires_twice
