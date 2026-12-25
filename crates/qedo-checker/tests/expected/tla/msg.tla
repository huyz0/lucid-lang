-------------------- MODULE msg --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES p, q, last
vars == <<p, q, last>>

TypeOK ==
    /\ Len(p) <= 1 /\ p \in Seq(0..1)
    /\ Len(q) <= 1 /\ q \in Seq([type: {"Data"}, n: 0..1] \cup [type: {"Ack"}])

Init ==
    /\ p = <<>>
    /\ q = <<>>
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Go ==
    /\ Len(p) < 1
    /\ Len(q) < 1
    /\ p' = Append(p, 1)
    /\ q' = Append(q, [type |-> "Data", n |-> 0])
    /\ Record(<<[kind |-> "step", actor |-> "S", id |-> 1, name |-> "Go"], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "p", msg |-> 1], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "q", msg |-> [type |-> "Data", n |-> 0]]>>, FALSE)

Next ==
    \/ Go

Spec == Init /\ [][Next]_vars

\* x
x == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "S" /\ e.id = 1) => (\E e \in Elems(last.events): e.kind = "send" /\ e.actor = "S" /\ e.id = 1 /\ e.channel \in {"q"} /\ e.msg.type = "Data" /\ e.msg.n = 0)
===================================================

---- msg.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
