-------------------- MODULE pattern_no_copy_message --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == 1..2

VARIABLES g, nums, refs, last
vars == <<g, nums, refs, last>>

TypeOK ==
    /\ g \in 0..2
    /\ Len(nums) <= 1 /\ nums \in Seq(0..2)
    /\ Len(refs) <= 1 /\ refs \in Seq(P)

Init ==
    /\ g = 0
    /\ nums = <<>>
    /\ refs = <<>>
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Up(self) ==
    /\ g = 0
    /\ Len(nums) < 1
    /\ g' = 1
    /\ nums' = Append(nums, 1)
    /\ UNCHANGED refs
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "Up"], [kind |-> "send", actor |-> "P", id |-> self, channel |-> "nums", msg |-> 1]>>, FALSE)

On_x ==
    /\ nums # <<>>
    /\ LET msg == Head(nums)
       IN  /\ g' = 0
           /\ nums' = Tail(nums)
           /\ UNCHANGED refs
           /\ Record(<<[kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "nums", msg |-> msg]>>, FALSE)

S_On_x ==
    /\ refs # <<>>
    /\ LET msg == Head(refs)
       IN  /\ TRUE
           /\ refs' = Tail(refs)
           /\ UNCHANGED <<g, nums>>
           /\ Record(<<[kind |-> "receive", actor |-> "S", id |-> 1, channel |-> "refs", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in P: Up(self)
    \/ On_x
    \/ S_On_x

Spec == Init /\ [][Next]_vars

\* x
x == (\E e \in Elems(last.events): e.kind = "receive" /\ e.actor = "S" /\ e.id = 1 /\ (IF g \in P THEN g ELSE Assert(FALSE, "there is no such copy of P")) = (IF g \in P THEN g ELSE Assert(FALSE, "there is no such copy of P")) /\ e.channel \in {"refs"} /\ e.msg = (IF g \in P THEN g ELSE Assert(FALSE, "there is no such copy of P"))) => g = 0
=======================================================================

---- pattern_no_copy_message.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x
