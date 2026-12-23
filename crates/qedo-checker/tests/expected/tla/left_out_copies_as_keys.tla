-------------------- MODULE left_out_copies_as_keys --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Clerk == 1..2
Desk == {1, 2}

VARIABLES last_2, x, by
vars == <<last_2, x, by>>

TypeOK ==
    /\ last_2 \in Desk
    /\ x \in 0..1
    /\ Len(by) <= 1 /\ by \in Seq(Clerk)

Init ==
    /\ last_2 \in Desk
    /\ x = 0
    /\ by = <<>>

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    TRUE

Call(self) ==
    /\ Len(by) < 1
    /\ by' = Append(by, self)
    /\ UNCHANGED <<last_2, x>>
    /\ Record(<<[kind |-> "step", actor |-> "Clerk", id |-> self, name |-> "Call"], [kind |-> "send", actor |-> "Clerk", id |-> self, channel |-> "by", msg |-> self]>>, FALSE)

On__(self) ==
    /\ by # <<>>
    /\ LET msg == Head(by)
       IN  /\ x' = 1 - x
           /\ by' = Tail(by)
           /\ UNCHANGED last_2
           /\ Record(<<[kind |-> "receive", actor |-> "Clerk", id |-> self, channel |-> "by", msg |-> msg]>>, FALSE)

Take(self) ==
    /\ last_2' = self
    /\ UNCHANGED <<x, by>>
    /\ Record(<<[kind |-> "step", actor |-> "Desk", id |-> self, name |-> "Take"]>>, FALSE)

Next ==
    \/ \E self \in Clerk: Call(self)
    \/ \E self \in Clerk: On__(self)
    \/ \E self \in Desk: Take(self)

Spec == Init /\ [][Next]_vars

\* Left out: "same": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "never": this mixes copies of an actor with other values that are written the same in TLA+.
=======================================================================

---- left_out_copies_as_keys.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- left out: same: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: never: this mixes copies of an actor with other values that are written the same in TLA+
