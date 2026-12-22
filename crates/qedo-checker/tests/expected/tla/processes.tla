-------------------- MODULE processes --------------------
\* Processes
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Worker == 1..2

VARIABLES turn, log, rounds, pc
vars == <<turn, log, rounds, pc>>

TypeOK ==
    /\ turn \in 1..2
    /\ Len(log) <= 4 /\ log \in Seq(0..2)
    /\ rounds \in [Worker -> 0..2]

Init ==
    /\ turn = 1
    /\ log = <<>>
    /\ rounds = [self \in Worker |-> 0]
    /\ pc = [self \in Worker |-> "start"]

Worker_start(self) ==
    /\ pc[self] = "start"
    /\ turn = self
    /\ pc' = [pc EXCEPT ![self] = "work"]
    /\ UNCHANGED <<turn, log, rounds>>

Worker_work(self) ==
    /\ pc[self] = "work"
    /\ IF rounds[self] = 2
       THEN /\ pc' = [pc EXCEPT ![self] = "Done"]
            /\ UNCHANGED <<turn, log, rounds>>
       ELSE /\ Assert(Len(Append(log, self)) <= 4 /\ Append(log, self) \in Seq(0..2), "log would leave its type")
            /\ Assert((rounds[self] + 1) \in 0..2, "rounds would leave its type")
            /\ log' = Append(log, self)
            /\ rounds' = [rounds EXCEPT ![self] = rounds[self] + 1]
            /\ pc' = [pc EXCEPT ![self] = "pass"]
            /\ UNCHANGED turn

Worker_pass(self) ==
    /\ pc[self] = "pass"
    /\ IF rounds[self] = 1
       THEN /\ turn' = 3 - turn
            /\ pc' = [pc EXCEPT ![self] = "again"]
            /\ UNCHANGED <<log, rounds>>
       ELSE /\ turn' = 3 - turn
            /\ pc' = [pc EXCEPT ![self] = "Done"]
            /\ UNCHANGED <<log, rounds>>

Worker_again(self) ==
    /\ pc[self] = "again"
    /\ turn = self
    /\ Assert((rounds[self] + 1) \in 0..2, "rounds would leave its type")
    /\ rounds' = [rounds EXCEPT ![self] = rounds[self] + 1]
    /\ pc' = [pc EXCEPT ![self] = "finish"]
    /\ UNCHANGED <<turn, log>>

Worker_finish(self) ==
    /\ pc[self] = "finish"
    /\ turn' = 3 - turn
    /\ pc' = [pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED <<log, rounds>>

Worker_process(self) ==
    \/ Worker_start(self)
    \/ Worker_work(self)
    \/ Worker_pass(self)
    \/ Worker_again(self)
    \/ Worker_finish(self)

Next ==
    \/ \E self \in Worker: Worker_process(self)

\* The run may stop here, so this is no deadlock.
Ended == (\A x \in Worker: pc[x] = "Done") \/ (\A c \in Worker: pc[c] = "Done")
Terminating == Ended /\ UNCHANGED vars

Fairness ==
    /\ \A self \in Worker: WF_vars(Worker_process(self))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* two entries each at most
two_entries_each_at_most == Len(log) <= 4

\* workers finish
workers_finish == <>(\A w \in Worker: pc[w] = "Done")

\* alternate
alternate == pc[1] = "work" => turn = 1

\* the log fills
\* Possible if TLC finds this violated.
the_log_fills == ~(log = <<1, 2>>)

\* steps in a match can be named
\* Possible if TLC finds this violated.
steps_in_a_match_can_be_named == ~(pc[1] = "finish")

\* progress: no cycle without a progress step
ProgressStep ==
    \/ \E self \in Worker: Worker_pass(self)
progress_no_cycle_without_a_progress_step == []<><<ProgressStep>>_vars \/ <>[](~ENABLED Next)
=========================================================

---- processes.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT two_entries_each_at_most
INVARIANT alternate
PROPERTY workers_finish
PROPERTY progress_no_cycle_without_a_progress_step

---- processes_the_log_fills.cfg: the log fills
SPECIFICATION Spec
CONSTANT none = none
INVARIANT the_log_fills

---- processes_steps_in_a_match_can_be_named.cfg: steps in a match can be named
SPECIFICATION Spec
CONSTANT none = none
INVARIANT steps_in_a_match_can_be_named
