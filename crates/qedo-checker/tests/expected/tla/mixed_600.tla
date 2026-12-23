-------------------- MODULE mixed_600 --------------------
\* Random 600
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Actor1 == {"red", "green"}

VARIABLES v4, v5, pc, last
vars == <<v4, v5, pc, last>>

def6 == v4

TypeOK ==
    /\ v4 \in {"red", "green", "blue"}
    /\ v5 \in [f2: {"red", "green", "blue"}]

Init ==
    /\ v4 = "green"
    /\ v5 = [f2 |-> "red"]
    /\ pc = [self \in Actor1 |-> "start"]
    /\ last = [progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [progress |-> progress, ended |-> FALSE]

Act7 ==
    /\ v4' = def6
    /\ UNCHANGED <<v5, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Act7"]>>, FALSE)

Act8 ==
    /\ v4' = "green"
    /\ UNCHANGED <<v5, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Act8"]>>, TRUE)

Act9 ==
    /\ 1 % 2 <= 0
    /\ v5' = [v5 EXCEPT !.f2 = "blue"]
    /\ UNCHANGED <<v4, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Act9"]>>, FALSE)

Act10 ==
    /\ \E q11 \in {FALSE, TRUE}:
         /\ "blue" \notin {v4}
         /\ v5' = [f2 |-> def6]
         /\ UNCHANGED <<v4, pc>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Act10"]>>, FALSE)

Actor1_start(self) ==
    /\ pc[self] = "start"
    /\ v4' = (IF v5 = [f2 |-> "red"] THEN def6 ELSE v4)
    /\ v5' = [v5 EXCEPT !.f2 = self]
    /\ pc' = [pc EXCEPT ![self] = "s13"]
    /\ Record(<<[kind |-> "step", actor |-> "Actor1", id |-> self, name |-> "start"]>>, FALSE)

Actor1_s13(self) ==
    /\ pc[self] = "s13"
    /\ Assert(v4 = [v5 EXCEPT !.f2 = "red"].f2 /\ def6 = "red", "checked")
    /\ v5' = [v5 EXCEPT !.f2 = "red"]
    /\ pc' = [pc EXCEPT ![self] = "Done"]
    /\ UNCHANGED v4
    /\ Record(<<[kind |-> "step", actor |-> "Actor1", id |-> self, name |-> "s13"]>>, TRUE)

Actor1_process(self) ==
    \/ Actor1_start(self)
    \/ Actor1_s13(self)

Act14(self) ==
    /\ (self # v5.f2 \/ 0 > 1) = TRUE
    /\ v4' = "blue"
    /\ UNCHANGED <<v5, pc>>
    /\ Record(<<[kind |-> "step", actor |-> "Actor1", id |-> self, name |-> "Act14"]>>, FALSE)

Next ==
    \/ Act7
    \/ Act8
    \/ Act9
    \/ Act10
    \/ \E self \in Actor1: Actor1_process(self)
    \/ \E self \in Actor1: Act14(self)

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<v4, v5, pc>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ (SF_vars(Act7) \/ []<>(ENABLED (Act7 /\ UNCHANGED vars)))
    /\ WF_vars(Act8 /\ ~ENABLED (Act8 /\ UNCHANGED vars))
    /\ (SF_vars(Act9) \/ []<>(ENABLED (Act9 /\ UNCHANGED vars)))
    /\ WF_vars(Act10 /\ ~ENABLED (Act10 /\ UNCHANGED vars))
    /\ \A self \in Actor1: WF_vars(Actor1_process(self))
    /\ \A self \in Actor1: (SF_vars(Act14(self)) \/ []<>(ENABLED (Act14(self) /\ UNCHANGED vars)))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* live
live == <>(1 + 1 > 2 /\ vars = vars)

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
=========================================================

---- mixed_600.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY live
PROPERTY progress_no_cycle_without_a_progress_step
