-------------------- MODULE copy_in_new_value --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == {"a", "b"}

VARIABLES hits, queue, leader, group, pair, m, step
vars == <<hits, queue, leader, group, pair, m, step>>

mk(k) == [by |-> k, n |-> 1]

TypeOK ==
    /\ hits \in 0..3
    /\ Len(queue) <= 2 /\ queue \in Seq({"a", "b"})
    /\ leader \in {"a", "b"} \cup {none}
    /\ group \in SUBSET {"a", "b"}
    /\ pair \in {"a", "b"} \X (0..1)
    /\ m \in [type: {"Hi"}, from: {"a", "b"}] \cup [type: {"No"}]
    /\ step \in [P -> 0..5]

Init ==
    /\ hits = 0
    /\ queue = <<>>
    /\ leader = none
    /\ group = {}
    /\ pair = <<"b", 0>>
    /\ m = [type |-> "No"]
    /\ step = [self \in P |-> 0]

Message(self) ==
    /\ step[self] = 0
    /\ LET r == [type |-> "Hi", from |-> self]
       IN  /\ hits' = (IF r.type = "Hi" /\ r.from = "a" THEN hits + 1 ELSE hits)
           /\ m' = r
           /\ step' = [step EXCEPT ![self] = 1]
           /\ UNCHANGED <<queue, leader, group, pair>>

P_Record(self) ==
    /\ step[self] = 1
    /\ LET test == mk(self).by = "b"
       IN  /\ hits' = (IF test THEN hits + 1 ELSE hits)
           /\ step' = [step EXCEPT ![self] = 2]
           /\ UNCHANGED <<queue, leader, group, pair, m>>

Queue(self) ==
    /\ step[self] = 2 /\ Len(queue) < 2
    /\ queue' = Append(queue, self)
    /\ leader' = (IF leader = none THEN self ELSE leader)
    /\ step' = [step EXCEPT ![self] = 3]
    /\ UNCHANGED <<hits, group, pair, m>>

Set(self) ==
    /\ step[self] = 3
    /\ group' = group \cup {self}
    /\ pair' = (IF m = [type |-> "Hi", from |-> self] THEN <<self, 1>> ELSE pair)
    /\ step' = [step EXCEPT ![self] = 4]
    /\ UNCHANGED <<hits, queue, leader, m>>

Leave(self) ==
    /\ step[self] = 4 /\ Head(queue) = self
    /\ queue' = Tail(queue) \o (IF Len(queue) = 1 THEN <<self>> ELSE <<>>)
    /\ group' = group \cup {self}
    /\ step' = [step EXCEPT ![self] = 5]
    /\ UNCHANGED <<hits, leader, pair, m>>

Next ==
    \/ \E self \in P: Message(self)
    \/ \E self \in P: P_Record(self)
    \/ \E self \in P: Queue(self)
    \/ \E self \in P: Set(self)
    \/ \E self \in P: Leave(self)

Spec == Init /\ [][Next]_vars

\* one
one == hits < 2

\* none
none_2 == hits = 0

\* order
order == Len(queue) = 2 => leader = Head(queue)

\* both
\* Possible if TLC finds this violated.
both == TypeOK => ~("a" \in group /\ "b" \in group)

\* pair
pair_2 == pair = <<"b", 0>>
=================================================================

---- copy_in_new_value.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT one
INVARIANT none_2
INVARIANT order
INVARIANT pair_2

---- copy_in_new_value_both.cfg: both
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both
