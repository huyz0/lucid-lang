-------------------- MODULE clashes --------------------
\* Größe
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
A == 1..2

VARIABLES x, was_x, f, msg, v, last, was_x_2, matched, matched_2
vars == <<x, was_x, f, msg, v, last, was_x_2, matched, matched_2>>

RECURSIVE even(_)
odd(k) == IF k = 0 THEN FALSE ELSE even(k - 1)
even(k) == IF k = 0 THEN TRUE ELSE odd(k - 1)

TypeOK ==
    /\ x \in 0..2
    /\ was_x \in 0..2
    /\ f \in 0..2
    /\ msg \in [type: {"Data"}, type__: 0..2, type_: BOOLEAN] \cup [type: {"Ack"}]
    /\ v \in [A -> 0..3]

Init ==
    /\ x = 0
    /\ was_x = 0
    /\ f = 0
    /\ msg = [type |-> "Ack"]
    /\ v \in {f_1 \in [A -> UNION {{0, self}: self \in A}]: \A self \in A: f_1[self] \in {0, self}}
    /\ last = [events |-> <<>>]
    /\ was_x_2 = x
    /\ matched = {}
    /\ matched_2 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ was_x_2' = x
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "A" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Send" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF 2 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "A" /\ e.id = 1) THEN {3} ELSE {}) \cup (matched \cap {1}) \cup (matched \cap {2})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "A" /\ e.id = 2 THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Send" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF 2 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "A" /\ e.id = 2) THEN {3} ELSE {}) \cup (matched_2 \cap {1}) \cup (matched_2 \cap {2})

Send ==
    /\ Assert((x + 1) % 3 < 3, "gr??er als \"2\"")
    /\ x' = (x + 1) % 3
    /\ was_x' = (x + 1) % 3
    /\ msg' = [type |-> "Data", type__ |-> (x + 1) % 3, type_ |-> even((x + 1) % 3)]
    /\ UNCHANGED <<f, v>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Send"]>>, FALSE)

Go(self) ==
    /\ v[self] < 3
    /\ f' = (v[self] + 1) % 3
    /\ v' = [v EXCEPT ![self] = v[self] + 1]
    /\ UNCHANGED <<x, was_x, msg>>
    /\ Record(<<[kind |-> "step", actor |-> "A", id |-> self, name |-> "Go"]>>, FALSE)

Next ==
    \/ Send
    \/ \E self \in A: Go(self)

Spec == Init /\ [][Next]_vars

\* x moves
x_moves == x # was_x_2 \/ ~(\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Send" /\ e.actor = none) \/ x = 0

\* types
\* Possible if TLC finds this violated.
types == TypeOK => ~(msg = [type |-> "Data", type__ |-> 1, type_ |-> FALSE])

\* never of type 2
never_of_type_2 == ~(msg = [type |-> "Data", type__ |-> 2, type_ |-> TRUE])

\* a rule with a name that is much too long to be the name of a file, which TLC needs for each goal
\* Possible if TLC finds this violated.
a_rule_with_a_name_that_is_much_too_long_to_be_the_name_of_a == TypeOK => ~(odd(x) /\ f = 2)

\* each
\* With a = A[1]: possible if TLC finds this violated.
each == TypeOK => ~(v[1] = 3)

\* each
\* With a = A[2]: possible if TLC finds this violated.
each_2 == TypeOK => ~(v[2] = 3)

\* scenario: one after the other
\* With a = A[1]: possible if TLC finds this violated.
scenario_one_after_the_other == TypeOK => 3 \notin matched

\* scenario: one after the other
\* With a = A[2]: possible if TLC finds this violated.
scenario_one_after_the_other_2 == TypeOK => 3 \notin matched_2
=======================================================

---- clashes.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x_moves
INVARIANT never_of_type_2

---- clashes_types.cfg: types
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT types

---- clashes_a_rule_with_a_name_that_is_much_too_long_to_be_the_name_of_a.cfg: a rule with a name that is much too long to be the name of a file, which TLC needs for each goal
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_rule_with_a_name_that_is_much_too_long_to_be_the_name_of_a

---- clashes_each.cfg: each
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT each

---- clashes_each_2.cfg: each
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT each_2

---- clashes_scenario_one_after_the_other.cfg: scenario: one after the other
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_one_after_the_other

---- clashes_scenario_one_after_the_other_2.cfg: scenario: one after the other
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_one_after_the_other_2
