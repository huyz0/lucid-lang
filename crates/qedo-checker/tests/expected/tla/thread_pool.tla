-------------------- MODULE thread_pool --------------------
\* Thread pool
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Worker == 1..2

VARIABLES pending, finished, job, pc, alive, matched
vars == <<pending, finished, job, pc, alive, matched>>

TypeOK ==
    /\ Len(pending) <= 4 /\ pending \in Seq(1..4)
    /\ finished \in SUBSET (1..4)
    /\ job \in [Worker -> 1..4]
    /\ alive \in [Worker -> BOOLEAN]

Init ==
    /\ pending = <<1, 2, 3, 4>>
    /\ finished = {}
    /\ job = [self \in Worker |-> 1]
    /\ pc = [self \in Worker |-> "start"]
    /\ alive = [self \in Worker |-> FALSE]
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Dispatch" /\ e.actor = "Dispatcher" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Dispatch" /\ e.actor = "Dispatcher" /\ e.id = 1) THEN {2} ELSE {})

Worker_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ job[self] \notin finished
    /\ pc' = [pc EXCEPT ![self] = "work"]
    /\ UNCHANGED <<pending, finished, job, alive>>
    /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "start"]>>, FALSE)

Worker_work(self) ==
    /\ alive[self]
    /\ pc[self] = "work"
    /\ finished' = finished \cup {job[self]}
    /\ job' = [job EXCEPT ![self] = 1]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED pending
    /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "work"]>>, FALSE)

Worker_process(self) ==
    \/ Worker_start(self)
    \/ Worker_work(self)

Dispatch ==
    /\ pending # <<>>
    /\ (\E c \in Worker: ~alive[c]) = TRUE
    /\ LET new == Min({c \in Worker: ~alive[c]})
       IN  /\ pending' = Tail(pending)
           /\ job' = [job EXCEPT ![new] = Head(pending)]
           /\ alive' = [alive EXCEPT ![new] = TRUE]
           /\ UNCHANGED <<finished, pc>>
           /\ Record(<<[kind |-> "step", actor |-> "Dispatcher", id |-> 1, name |-> "Dispatch"]>>, FALSE)

Next ==
    \/ \E self \in Worker: Worker_process(self)
    \/ Dispatch

\* The run may stop here, so this is no deadlock.
Ended == finished = 1..4 \/ (\A c \in Worker: ~alive[c])
Terminating == Ended = TRUE /\ UNCHANGED vars

Fairness ==
    /\ \A self \in Worker: WF_vars(Worker_process(self))
    /\ WF_vars(Dispatch)

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* every job finishes
every_job_finishes == <>(Cardinality(finished) = 4 /\ vars = vars)

\* no job twice
no_job_twice == Cardinality(finished) <= 4

\* scenario: two workers at once
\* Possible if TLC finds this violated.
scenario_two_workers_at_once == TypeOK => 2 \notin matched
===========================================================

---- thread_pool.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT no_job_twice
PROPERTY every_job_finishes

---- thread_pool_scenario_two_workers_at_once.cfg: scenario: two workers at once
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_two_workers_at_once
