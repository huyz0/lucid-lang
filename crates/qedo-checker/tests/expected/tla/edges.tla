-------------------- MODULE edges --------------------
\* Edges
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Node == 1..2

VARIABLES x, who, v, matched
vars == <<x, who, v, matched>>

TypeOK ==
    /\ x \in 0..2
    /\ who \in 1..2
    /\ v \in [Node -> 0..1]

Init ==
    /\ x = 0
    /\ who = 2
    /\ v = [self \in Node |-> 0]
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bump" /\ e.actor = "Node" /\ e.id = who' THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bump" /\ e.actor = "Node" /\ e.id = who') THEN {2} ELSE {}) \cup (matched \cap {1})

Check ==
    /\ x = 2
    /\ Assert(x = 0, "assertion on line 28 failed")
    /\ UNCHANGED <<x, who, v>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Check"]>>, FALSE)

Bump(self) ==
    /\ self = 1
    /\ x' = (IF x = 2 THEN 0 ELSE IF TRUE THEN x + 1 ELSE x)
    /\ UNCHANGED <<who, v>>
    /\ Record(<<[kind |-> "step", actor |-> "Node", id |-> self, name |-> "Bump"]>>, FALSE)

Mark(self) ==
    /\ v[self] = 0
    /\ v' = [v EXCEPT ![2] = 1]
    /\ UNCHANGED <<x, who>>
    /\ Record(<<[kind |-> "step", actor |-> "Node", id |-> self, name |-> "Mark"]>>, FALSE)

Next ==
    \/ Check
    \/ \E self \in Node: Bump(self)
    \/ \E self \in Node: Mark(self)

Spec == Init /\ [][Next]_vars

\* x stays small
x_stays_small == x < 2

\* only copy 1 bumps
only_copy_1_bumps == 2 \notin matched

\* copy 2 marked
\* Possible if TLC finds this violated.
copy_2_marked == TypeOK => ~(v[2] = 1)
=====================================================

---- edges.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x_stays_small
INVARIANT only_copy_1_bumps

---- edges_copy_2_marked.cfg: copy 2 marked
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT copy_2_marked
