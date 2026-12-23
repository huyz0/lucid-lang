-------------------- MODULE left_out_copies_as_keys --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Clerk == 1..2
Desk == {1, 2}

VARIABLES last_2, turns, to, by
vars == <<last_2, turns, to, by>>

TypeOK ==
    /\ last_2 \in 0..2
    /\ turns \in [Desk -> 0..1]
    /\ Len(to) <= 1 /\ to \in Seq(Desk)
    /\ Len(by) <= 1 /\ by \in Seq(Clerk)

Init ==
    /\ last_2 = 0
    /\ turns = [self \in Desk |-> 0]
    /\ to = <<>>
    /\ by = <<>>

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    TRUE

Call(self) ==
    /\ Len(by) < 1
    /\ by' = Append(by, self)
    /\ UNCHANGED <<last_2, turns, to>>
    /\ Record(<<[kind |-> "step", actor |-> "Clerk", id |-> self, name |-> "Call"], [kind |-> "send", actor |-> "Clerk", id |-> self, channel |-> "by", msg |-> self]>>, FALSE)

On__(self) ==
    /\ to # <<>>
    /\ LET msg == Head(to)
       IN  /\ last_2' = 1
           /\ to' = Tail(to)
           /\ UNCHANGED <<turns, by>>
           /\ Record(<<[kind |-> "receive", actor |-> "Clerk", id |-> self, channel |-> "to", msg |-> msg]>>, FALSE)

Ask(self) ==
    /\ turns[self] = 0
    /\ Len(to) < 1
    /\ turns' = [turns EXCEPT ![self] = 1]
    /\ to' = Append(to, self)
    /\ UNCHANGED <<last_2, by>>
    /\ Record(<<[kind |-> "step", actor |-> "Desk", id |-> self, name |-> "Ask"], [kind |-> "send", actor |-> "Desk", id |-> self, channel |-> "to", msg |-> self]>>, FALSE)

Desk_On__(self) ==
    /\ by # <<>>
    /\ LET msg == Head(by)
       IN  /\ last_2' = 2
           /\ by' = Tail(by)
           /\ UNCHANGED <<turns, to>>
           /\ Record(<<[kind |-> "receive", actor |-> "Desk", id |-> self, channel |-> "by", msg |-> msg]>>, FALSE)

Next ==
    \/ \E self \in Clerk: Call(self)
    \/ \E self \in Clerk: On__(self)
    \/ \E self \in Desk: Ask(self)
    \/ \E self \in Desk: Desk_On__(self)

Spec == Init /\ [][Next]_vars

\* Left out: "desk": this mixes copies of an actor with other values that are written the same in TLA+.

\* Left out: "keys": this mixes copies of an actor with other values that are written the same in TLA+.
=======================================================================

---- left_out_copies_as_keys.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- left out: desk: this mixes copies of an actor with other values that are written the same in TLA+

---- left out: keys: this mixes copies of an actor with other values that are written the same in TLA+
