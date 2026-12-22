-------------------- MODULE int_range --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(s) == {s[i]: i \in DOMAIN s}

VARIABLES x, y, both, matched, matched_2
vars == <<x, y, both, matched, matched_2>>

TypeOK ==
    /\ x \in Int
    /\ y \in Int
    /\ Len(both) <= 2 /\ both \in Seq(Int)

Init ==
    /\ x = 0
    /\ y = 0
    /\ both = <<0>>
    /\ matched = {}
    /\ matched_2 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.actor = none /\ e.name = "A" THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.actor = none /\ e.name = "A") THEN {2} ELSE {}) \cup (IF 2 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.actor = none /\ e.name = "A") THEN {3} ELSE {}) \cup (IF 3 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.actor = none /\ e.name = "A") THEN {4} ELSE {}) \cup (matched \cap {1}) \cup (matched \cap {2}) \cup (matched \cap {3})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "step" /\ e.actor = none /\ e.name = "A" THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.actor = none /\ e.name = "A") THEN {2} ELSE {}) \cup (IF 2 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.actor = none /\ e.name = "A") THEN {3} ELSE {}) \cup (matched_2 \cap {1}) \cup (matched_2 \cap {2})

A ==
    /\ x' = x + 1
    /\ UNCHANGED <<y, both>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)

B ==
    /\ y' = x * 2
    /\ UNCHANGED <<x, both>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "B"]>>, FALSE)

C ==
    /\ Assert(1 \in DOMAIN both, "both has no such place")
    /\ both' = <<[both EXCEPT ![1] = both[1] + 2][1] - 1>>
    /\ UNCHANGED <<x, y>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "C"]>>, FALSE)

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars

\* `int` is only explored from 0 to 3.
InBounds ==
    /\ x \in 0..3
    /\ y \in 0..3
    /\ Len(both) <= 2 /\ both \in Seq(0..3)
IntBound == InBounds'

\* x
x_2 == InBounds => x <= 3

\* y is never 6
\* Possible if TLC finds this violated.
y_is_never_6 == InBounds => ~(y = 6)

\* y
y_2 == InBounds => y <= 3

\* sum
sum == [][IntBound => (IF x' <= 3 THEN 0 ELSE 1) = (IF x <= 3 THEN 0 ELSE 1)]_vars

\* far
far == InBounds => 4 \notin matched

\* scenario: three
\* Possible if TLC finds this violated.
scenario_three == InBounds => 3 \notin matched_2
=========================================================

---- int_range.cfg
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x_2
INVARIANT y_2
INVARIANT far
PROPERTY sum

---- int_range_y_is_never_6.cfg: y is never 6
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
CHECK_DEADLOCK FALSE
INVARIANT y_is_never_6

---- int_range_scenario_three.cfg: scenario: three
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
CHECK_DEADLOCK FALSE
INVARIANT scenario_three
