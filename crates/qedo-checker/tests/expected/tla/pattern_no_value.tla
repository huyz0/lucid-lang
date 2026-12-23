-------------------- MODULE pattern_no_value --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

P == 1..2

VARIABLES g, q, nums, v
vars == <<g, q, nums, v>>

TypeOK ==
    /\ g \in 0..1
    /\ Len(q) <= 2 /\ q \in Seq(1..2)
    /\ Len(nums) <= 1 /\ nums \in Seq(0..2)
    /\ v \in 0..1

Init ==
    /\ g = 0
    /\ q = <<>>
    /\ nums = <<>>
    /\ v = 0

Up(self) ==
    /\ g = 1 /\ self = 1
    /\ g' = 0
    /\ q' = (IF Len(q) < 1 THEN Append(q, 1) ELSE q)
    /\ UNCHANGED <<nums, v>>

Go ==
    /\ g = 0
    /\ Len(nums) < 1
    /\ LET event == [kind |-> "send", actor |-> "S", id |-> 1, channel |-> "nums", msg |-> 1]
           test == event.kind = "send" /\ event.actor # none /\ Head(q) \in P /\ event.actor = "P" /\ event.id = Head(q)
       IN  /\ g' = 1
           /\ nums' = Append(nums, 1)
           /\ v' = (IF test THEN 1 ELSE v)
           /\ UNCHANGED q

On_x ==
    /\ nums # <<>>
    /\ LET msg == Head(nums)
       IN  /\ TRUE
           /\ nums' = Tail(nums)
           /\ UNCHANGED <<g, q, v>>

Next ==
    \/ \E self \in P: Up(self)
    \/ Go
    \/ On_x

Spec == Init /\ [][Next]_vars

\* m: v
m_v == v = 0
================================================================

---- pattern_no_value.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT m_v
