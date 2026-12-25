-------------------- MODULE left_out_condition_names --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2

VARIABLES x, c
vars == <<x, c>>

TypeOK ==
    /\ x \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq([type: {"Hi"}, n: 0..1])

Init ==
    /\ x = 1
    /\ c = <<>>

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    TRUE

Send(self) ==
    /\ Len(c) < 1
    /\ c' = Append(c, [type |-> "Hi", n |-> 1])
    /\ UNCHANGED x
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Send"], [kind |-> "send", actor |-> "A", id |-> self, channel |-> "c", msg |-> [type |-> "Hi", n |-> 1]]>>, FALSE)

On_Hi(self) ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Hi"
           /\ x' = msg.n
           /\ c' = Tail(c)
           /\ Record(<<[kind |-> "receive", actor |-> "A", id |-> self, channel |-> "c", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in A: Send(self)
    \/ \E self \in A: On_Hi(self)

Spec == Init /\ [][Next]_vars

\* Left out: "one after one": this name has no value here.

\* Left out: "a name again": this name has no value here.
========================================================================

---- left_out_condition_names.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- left out: one after one: this name has no value here

---- left out: a name again: this name has no value here
