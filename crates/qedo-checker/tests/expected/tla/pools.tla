-------------------- MODULE pools --------------------
\* Pools
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Worker == 1..2

VARIABLES jobs, finished, job, pc, alive
vars == <<jobs, finished, job, pc, alive>>

TypeOK ==
    /\ jobs \in 0..3
    /\ finished \in 0..3
    /\ job \in [Worker -> 0..3]
    /\ alive \in [Worker -> BOOLEAN]

Init ==
    /\ jobs = 0
    /\ finished = 0
    /\ job = [self \in Worker |-> 0]
    /\ pc = [self \in Worker |-> "start"]
    /\ alive = [self \in Worker |-> FALSE]

Start ==
    /\ jobs < 3
    /\ Assert((jobs + 1) \in 0..3, "jobs would leave its type")
    /\ (\E c \in Worker: ~alive[c]) = TRUE
    /\ LET new == Min({c \in Worker: ~alive[c]})
       IN  /\ jobs' = jobs + 1
           /\ job' = [job EXCEPT ![new] = jobs + 1]
           /\ alive' = [alive EXCEPT ![new] = TRUE]
           /\ UNCHANGED <<finished, pc>>

Worker_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ job[self] > 0
    /\ pc' = [pc EXCEPT ![self] = "work"]
    /\ UNCHANGED <<jobs, finished, job, alive>>

Worker_work(self) ==
    /\ alive[self]
    /\ pc[self] = "work"
    /\ Assert((finished + 1) \in 0..3, "finished would leave its type")
    /\ finished' = finished + 1
    /\ job' = [job EXCEPT ![self] = 0]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED jobs

Worker_process(self) ==
    \/ Worker_start(self)
    \/ Worker_work(self)

Next ==
    \/ Start
    \/ \E self \in Worker: Worker_process(self)

\* The run may stop here, so this is no deadlock.
Ended == finished = 3 \/ (\A c \in Worker: ~alive[c])
Terminating == Ended = TRUE /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* never more than two at once
never_more_than_two_at_once == Cardinality({w \in Worker: job[w] > 0 /\ ~(~alive[w])}) <= 2

\* all finish
\* Possible if TLC finds this violated.
all_finish == TypeOK => ~(finished = 3)
=====================================================

---- pools.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT never_more_than_two_at_once

---- pools_all_finish.cfg: all finish
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT all_finish
