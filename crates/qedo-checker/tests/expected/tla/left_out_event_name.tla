-------------------- MODULE left_out_event_name --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES x, c, last
vars == <<x, c, last>>

TypeOK ==
    /\ x \in 0..1
    /\ Len(c) <= 1 /\ c \in Seq([type: {"Hi"}, n: 0..1])

Init ==
    /\ x = 0
    /\ c = <<>>
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Send ==
    /\ \E i \in 0..1:
         /\ Len(c) < 1
         /\ c' = Append(c, [type |-> "Hi", n |-> i])
         /\ UNCHANGED x
         /\ Record(<<[kind |-> "step", actor |-> "A", id |-> 1, name |-> "Send"], [kind |-> "send", actor |-> "A", id |-> 1, channel |-> "c", msg |-> [type |-> "Hi", n |-> i]]>>, FALSE)

On_Hi ==
    /\ c # <<>>
    /\ LET msg == Head(c)
       IN  /\ msg.type = "Hi"
           /\ x' = msg.n
           /\ c' = Tail(c)
           /\ Record(<<[kind |-> "receive", actor |-> "A", id |-> 1, channel |-> "c", msg |-> msg]>>, FALSE)

Next ==
    \/ Send
    \/ On_Hi

Spec == Init /\ [][Next]_vars

\* inside
inside == (\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "A" /\ e.id = 1 /\ e.msg.type = "Hi" /\ e.msg.n = 1) => x = 1

\* Left out: "after": this name has no value here.

\* Left out: "goal": this name has no value here.

\* Left out: "definition": this name has no value here.
===================================================================

---- left_out_event_name.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT inside

---- left out: after: this name has no value here

---- left out: goal: this name has no value here

---- left out: definition: this name has no value here
