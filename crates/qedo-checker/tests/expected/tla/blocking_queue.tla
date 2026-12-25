-------------------- MODULE blocking_queue --------------------
\* Blocking queue
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Producer == 1..2
Consumer == 1..2

VARIABLES buffer, waiting, next_item, Producer_pc, got, Consumer_pc, last
vars == <<buffer, waiting, next_item, Producer_pc, got, Consumer_pc, last>>

TypeOK ==
    /\ Len(buffer) <= 2 /\ buffer \in Seq(0..3)
    /\ waiting \in SUBSET (BOOLEAN \X (1..4))
    /\ next_item \in [Producer -> 0..3]
    /\ got \in [Consumer -> (0..3) \cup {none}]

Init ==
    /\ buffer = <<>>
    /\ waiting = {}
    /\ next_item = [self \in Producer |-> 0]
    /\ Producer_pc = [self \in Producer |-> "produced"]
    /\ got = [self \in Consumer |-> none]
    /\ Consumer_pc = [self \in Consumer |-> "consumed"]
    /\ last = [events |-> <<>>, progress |-> FALSE, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, progress |-> progress, ended |-> FALSE]

Producer_produced(self) ==
    /\ Producer_pc[self] = "produced"
    /\ Len(buffer) < 2
    /\ buffer' = Append(buffer, next_item[self])
    /\ next_item' = [next_item EXCEPT ![self] = (next_item[self] + 1) % 4]
    /\ Producer_pc' = [Producer_pc EXCEPT ![self] = "produced"]
    /\ UNCHANGED <<waiting, got, Consumer_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "Producer", id |-> self, name |-> "produced"]>>, FALSE)

Producer_process(self) ==
    \/ Producer_produced(self)

Consumer_consumed(self) ==
    /\ Consumer_pc[self] = "consumed"
    /\ Len(buffer) > 0
    /\ buffer' = Tail(buffer)
    /\ got' = [got EXCEPT ![self] = Head(buffer)]
    /\ Consumer_pc' = [Consumer_pc EXCEPT ![self] = "consumed"]
    /\ UNCHANGED <<waiting, next_item, Producer_pc>>
    /\ Record(<<[kind |-> "step", actor |-> "Consumer", id |-> self, name |-> "consumed"]>>, TRUE)

Consumer_process(self) ==
    \/ Consumer_consumed(self)

Next ==
    \/ \E self \in Producer: Producer_process(self)
    \/ \E self \in Consumer: Consumer_process(self)

\* The run may stop here, so this is no deadlock.
Ended == (\A c \in Producer: Producer_pc[c] = "Done") /\ (\A c \in Consumer: Consumer_pc[c] = "Done")
Terminating == Ended /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, progress |-> TRUE, ended |-> TRUE]
    /\ UNCHANGED <<buffer, waiting, next_item, Producer_pc, got, Consumer_pc>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in Producer: WF_vars(Producer_process(self) /\ ~ENABLED (Producer_process(self) /\ UNCHANGED vars))
    /\ \A self \in Consumer: WF_vars(Consumer_process(self) /\ ~ENABLED (Consumer_process(self) /\ UNCHANGED vars))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Terminating \/ Finish]_vars /\ Fairness

\* never over capacity
never_over_capacity == Len(buffer) <= 2

\* items keep flowing
items_keep_flowing == [](<>((\E c \in Consumer: \E e \in Elems(last.events): e.kind = "step" /\ e.name = "consumed" /\ e.actor = "Consumer" /\ e.id = c) = TRUE))

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == [](<>last.progress)
==============================================================

---- blocking_queue.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT never_over_capacity
PROPERTY items_keep_flowing
PROPERTY progress_no_cycle_without_a_progress_step
