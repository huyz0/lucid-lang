-------------------- MODULE int_range --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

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
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "A" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "A" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF 2 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "A" /\ e.actor = none) THEN {3} ELSE {}) \cup (IF 3 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "A" /\ e.actor = none) THEN {4} ELSE {}) \cup (matched \cap {1}) \cup (matched \cap {2}) \cup (matched \cap {3})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "A" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "A" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF 2 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "A" /\ e.actor = none) THEN {3} ELSE {}) \cup (matched_2 \cap {1}) \cup (matched_2 \cap {2})

A ==
    /\ IF (x + 1) \in 0..3
       THEN /\ x' = x + 1
            /\ UNCHANGED <<y, both>>
            /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "A"]>>, FALSE)
       ELSE UNCHANGED vars

B ==
    /\ IF (x * 2) \in 0..3
       THEN /\ y' = x * 2
            /\ UNCHANGED <<x, both>>
            /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "B"]>>, FALSE)
       ELSE UNCHANGED vars

C ==
    /\ Assert(1 \in DOMAIN both, "both has no such place")
    /\ IF (both[1] + 2) \in 0..3
       THEN /\ IF Len(<<[both EXCEPT ![1] = both[1] + 2][1] - 1>>) <= 2 /\ <<[both EXCEPT ![1] = both[1] + 2][1] - 1>> \in Seq(0..3)
               THEN /\ both' = <<[both EXCEPT ![1] = both[1] + 2][1] - 1>>
                    /\ UNCHANGED <<x, y>>
                    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "C"]>>, FALSE)
               ELSE UNCHANGED vars
       ELSE UNCHANGED vars

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars

\* x
x_2 == x <= 3

\* y is never 6
\* Possible if TLC finds this violated.
y_is_never_6 == TypeOK => ~(y = 6)

\* y
y_2 == y <= 3

\* sum
sum == [][(IF x' <= 3 THEN 0 ELSE 1) = (IF x <= 3 THEN 0 ELSE 1)]_vars

\* far
far == 4 \notin matched

\* scenario: three
\* Possible if TLC finds this violated.
scenario_three == TypeOK => 3 \notin matched_2
=========================================================

---- int_range.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT x_2
INVARIANT y_2
INVARIANT far
PROPERTY sum

---- int_range_y_is_never_6.cfg: y is never 6
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT y_is_never_6

---- int_range_scenario_three.cfg: scenario: three
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_three
