-------------------- MODULE possible_later --------------------
\* Possible later
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Worker == 1..2

VARIABLES n, busy, jobs, last
vars == <<n, busy, jobs, last>>

Can_Worker_Begin(self) ==
    /\ ~busy[self] /\ n < 2
    /\ (n + 1) \in 0..2
Can_Worker_Rest(self) ==
    /\ busy[self]
    /\ Len(jobs) < 1
Receives_Worker_On(self, Fits(_)) ==
    /\ jobs # <<>>
    /\ LET msg_1 == Head(jobs)
       IN  /\ (n - 1) \in 0..2
           /\ Fits([kind |-> "receive", actor |-> "Worker", id |-> self, channel |-> "jobs", msg |-> msg_1])

TypeOK ==
    /\ n \in 0..2
    /\ busy \in [Worker -> BOOLEAN]
    /\ Len(jobs) <= 1 /\ jobs \in Seq(0..1)

Init ==
    /\ n = 0
    /\ busy = [self \in Worker |-> FALSE]
    /\ jobs = <<>>
    /\ last = [events |-> <<>>, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]

Begin(self) ==
    /\ ~busy[self] /\ n < 2
    /\ n' = n + 1
    /\ busy' = [busy EXCEPT ![self] = TRUE]
    /\ UNCHANGED jobs
    /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "Begin"]>>, FALSE)

Rest(self) ==
    /\ busy[self]
    /\ Len(jobs) < 1
    /\ busy' = [busy EXCEPT ![self] = FALSE]
    /\ jobs' = Append(jobs, self - 1)
    /\ UNCHANGED n
    /\ Record(<<[kind |-> "step", actor |-> "Worker", id |-> self, name |-> "Rest"], [kind |-> "send", actor |-> "Worker", id |-> self, channel |-> "jobs", msg |-> self - 1]>>, FALSE)

On_k(self) ==
    /\ jobs # <<>>
    /\ LET msg == Head(jobs)
       IN  /\ n' = n - 1
           /\ jobs' = Tail(jobs)
           /\ UNCHANGED busy
           /\ Record(<<[kind |-> "receive", actor |-> "Worker", id |-> self, channel |-> "jobs", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in Worker: Begin(self)
    \/ \E self \in Worker: Rest(self)
    \/ \E self \in Worker: On_k(self)

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<n, busy, jobs>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in Worker: WF_vars(Begin(self))
    /\ \A self \in Worker: WF_vars(Rest(self) /\ ~ENABLED (Rest(self) /\ UNCHANGED vars))
    /\ \A self \in Worker: WF_vars(On_k(self))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* begins again
begins_again == [](<>((\E c \in Worker: Can_Worker_Begin(c)) = TRUE /\ vars = vars))

\* rests
rests == (Can_Worker_Rest(1) = TRUE /\ vars = vars) ~> ((~Can_Worker_Rest(1)) = TRUE /\ vars = vars)

\* hears
hears == (Receives_Worker_On(2, LAMBDA e: e.kind = "receive" /\ e.actor = "Worker" /\ e.id = 2 /\ e.msg = 1) = TRUE /\ vars = vars) ~> (\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "Worker" /\ e.msg = 1)

\* stays tired
stays_tired == <>([](Can_Worker_Rest(2) = TRUE /\ vars = vars))
==============================================================

---- possible_later.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY begins_again
PROPERTY rests
PROPERTY hears
PROPERTY stays_tired
