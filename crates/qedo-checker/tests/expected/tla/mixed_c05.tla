-------------------- MODULE mixed_c05 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES x, last, was_x
vars == <<x, last, was_x>>

d == x
g(k) == d + k

TypeOK ==
    /\ x \in 0..3

Init ==
    /\ x = 0
    /\ last = [events |-> <<>>, ended |-> FALSE]
    /\ was_x = x

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]
    /\ was_x' = x

I ==
    /\ x' = (x + 1) % 4
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "I"]>>, FALSE)

J ==
    /\ x' = 0
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "J"]>>, FALSE)

Next ==
    \/ I
    \/ J

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED Next
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ was_x' = x
    /\ UNCHANGED <<x>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(I /\ ~ENABLED (I /\ UNCHANGED vars))
    /\ WF_vars(J /\ ~ENABLED (J /\ UNCHANGED vars))
    /\ WF_vars(Finish)

Spec == Init /\ [][Next \/ Finish]_vars /\ Fairness

\* a
a == last.ended \/ (was_x + 1 < g(1) \/ (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "J" /\ e.actor = none) \/ x = 0)

\* b
b == last.ended \/ was_x <= 3

\* c
\* Possible if TLC finds this violated.
c == TypeOK => (last.ended \/ ~(was_x = 3))

\* d
d_2 == last.ended \/ was_x = was_x

\* e
e_2 == <>([](was_x + 1 < g(1) /\ vars = vars))
=========================================================

---- mixed_c05.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a
INVARIANT b
INVARIANT d_2
PROPERTY e_2

---- mixed_c05_c.cfg: c
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c
