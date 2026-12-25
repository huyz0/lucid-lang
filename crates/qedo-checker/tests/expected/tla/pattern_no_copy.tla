-------------------- MODULE pattern_no_copy --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 1.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == {1}

VARIABLES g, h, last
vars == <<g, h, last>>

TypeOK ==
    /\ g \in 0..1
    /\ h \in 0..1

Init ==
    /\ g = 0
    /\ h = 0
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Up(self) ==
    /\ g = 1 /\ self = 2
    /\ g' = 0
    /\ UNCHANGED h
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Up"]>>, FALSE)

Down(self) ==
    /\ g = 0
    /\ g' = 1
    /\ UNCHANGED h
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Down"]>>, FALSE)

Next ==
    \/ \E self \in P: Up(self)
    \/ \E self \in P: Down(self)

Spec == Init /\ [][Next]_vars

\* x
x == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Up" /\ e.actor # none /\ (IF 2 \in P THEN 2 ELSE Assert(FALSE, "there is no such copy of P")) \in P /\ e.actor = "P" /\ e.id = (IF 2 \in P THEN 2 ELSE Assert(FALSE, "there is no such copy of P"))) => g = 0
===============================================================

---- pattern_no_copy.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
-------------------- MODULE pattern_no_copy --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 2.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == 1..2

VARIABLES g, h, last
vars == <<g, h, last>>

TypeOK ==
    /\ g \in 0..1
    /\ h \in 0..1

Init ==
    /\ g = 0
    /\ h = 0
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Up(self) ==
    /\ g = 1 /\ self = 2
    /\ g' = 0
    /\ UNCHANGED h
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Up"]>>, FALSE)

Down(self) ==
    /\ g = 0
    /\ g' = 1
    /\ UNCHANGED h
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Down"]>>, FALSE)

Next ==
    \/ \E self \in P: Up(self)
    \/ \E self \in P: Down(self)

Spec == Init /\ [][Next]_vars

\* x
x == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Up" /\ e.actor = "P" /\ e.id = 2) => g = 0
===============================================================

---- pattern_no_copy.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
