-------------------- MODULE pattern_no_copy_other --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == {1}

VARIABLES g, c, last
vars == <<g, c, last>>

TypeOK ==
    /\ g \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq({"Hi", "Ho"})

Init ==
    /\ g = 0
    /\ c = <<>>
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

On__(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ TRUE
           /\ c' = Tail(c)
           /\ UNCHANGED g
           /\ Record(<<[kind |-> "receive", actor |-> "P", id |-> self, channel |-> "c", msg |-> msg]>>, FALSE)

Up ==
    /\ g = 0
    /\ Len(c) < 1
    /\ g' = 1
    /\ c' = Append(c, "Hi")
    /\ Record(<<[kind |-> "step", actor |-> "S", id |-> 1, name |-> "Up"], [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "c", msg |-> "Hi"]>>, FALSE)

Next ==
    \/ \E self \in P: On__(self)
    \/ Up

Spec == Init /\ [][Next]_vars

\* x
x == (\E e \in Elems(last.events): e.kind = "send" /\ e.actor # none /\ (IF 2 \in P THEN 2 ELSE Assert(FALSE, "there is no such copy of P")) \in P /\ e.actor = "P" /\ e.id = (IF 2 \in P THEN 2 ELSE Assert(FALSE, "there is no such copy of P")) /\ e.msg = "Hi") => g = 0
=====================================================================

---- pattern_no_copy_other.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
