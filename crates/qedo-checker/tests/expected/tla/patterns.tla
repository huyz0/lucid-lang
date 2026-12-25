-------------------- MODULE patterns --------------------
\* Patterns
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
ATM == 1..2

VARIABLES x, paid, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8, matched_9, matched_10, matched_11, matched_12, matched_13
vars == <<x, paid, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8, matched_9, matched_10, matched_11, matched_12, matched_13>>

TypeOK ==
    /\ x \in 0..3
    /\ paid \in [ATM -> 0..2]

Init ==
    /\ x = 0
    /\ paid = [self \in ATM |-> 0]
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}
    /\ matched_4 = {}
    /\ matched_5 = (IF x = 3 THEN {1} ELSE {})
    /\ matched_6 = {}
    /\ matched_7 = {}
    /\ matched_8 = (IF x = 0 THEN {1} ELSE {})
    /\ matched_9 = {}
    /\ matched_10 = {}
    /\ matched_11 = {}
    /\ matched_12 = {}
    /\ matched_13 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {2} ELSE {}) \cup (matched \cap {1})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 2 THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 2) THEN {2} ELSE {}) \cup (matched_2 \cap {1})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_3 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {2} ELSE {})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_4 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 2) THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none THEN {} ELSE matched_4 \cap {1})
    /\ matched_5' = (IF x' = 3 THEN {1} ELSE {}) \cup (IF 1 \in matched_5 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {2} ELSE {}) \cup (matched_5 \cap {1})
    /\ matched_6' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_6 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 2) THEN {2} ELSE {}) \cup (IF 2 \in matched_6 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {3} ELSE {}) \cup (matched_6 \cap {1}) \cup (matched_6 \cap {2})
    /\ matched_7' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 2 THEN {1} ELSE {}) \cup (IF 1 \in matched_7 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {2} ELSE {}) \cup (IF 2 \in matched_7 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 2) THEN {3} ELSE {}) \cup (matched_7 \cap {1}) \cup (matched_7 \cap {2})
    /\ matched_8' = (IF x' = 0 THEN {1} ELSE {}) \cup (IF 1 \in matched_8 /\ x' = 2 THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none THEN {} ELSE matched_8 \cap {1})
    /\ matched_9' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_9 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 2) THEN {2} ELSE {}) \cup (matched_9 \cap {1})
    /\ matched_10' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_10 /\ x' = 3 THEN {2} ELSE {}) \cup (IF 2 \in matched_10 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none) THEN {3} ELSE {}) \cup (matched_10 \cap {1})
    /\ matched_11' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_11 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {2} ELSE {}) \cup (IF 2 \in matched_11 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {3} ELSE {}) \cup (matched_11 \cap {1}) \cup (matched_11 \cap {2})
    /\ matched_12' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_12 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Pay" /\ e.actor = "ATM" /\ e.id = 1) THEN {2} ELSE {}) \cup (matched_12 \cap {1})
    /\ matched_13' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_13 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF 2 \in matched_13 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none) THEN {3} ELSE {}) \cup (IF 3 \in matched_13 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Reset" /\ e.actor = none) THEN {4} ELSE {}) \cup (matched_13 \cap {1}) \cup (matched_13 \cap {2}) \cup (matched_13 \cap {3})

Reset ==
    /\ x = 3
    /\ x' = 0
    /\ UNCHANGED paid
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Reset"]>>, FALSE)

Pay(self) ==
    /\ paid[self] < 2 /\ x < 3
    /\ x' = x + 1
    /\ paid' = [paid EXCEPT ![self] = paid[self] + 1]
    /\ Record(<<[kind |-> "step", actor |-> "ATM", id |-> self, name |-> "Pay"]>>, FALSE)

Next ==
    \/ Reset
    \/ \E self \in ATM: Pay(self)

Spec == Init /\ [][Next]_vars

\* no double pay
no_double_pay ==
    /\ 2 \notin matched
    /\ 2 \notin matched_2

\* no immediate repeat
no_immediate_repeat == 2 \notin matched_3

\* no pay without reset
no_pay_without_reset == 2 \notin matched_4

\* no full then pay
no_full_then_pay == 2 \notin matched_5

\* pairs
pairs ==
    /\ 3 \notin matched_6
    /\ 3 \notin matched_7

\* zero stays until reset
zero_stays_until_reset == 2 \notin matched_8

\* scenario: both pay
\* Possible if TLC finds this violated.
scenario_both_pay == TypeOK => 2 \notin matched_9

\* scenario: reset after three
\* Possible if TLC finds this violated.
scenario_reset_after_three == TypeOK => 3 \notin matched_10

\* scenario: three from one
scenario_three_from_one == 3 \notin matched_11

\* scenario: pay after reset
scenario_pay_after_reset == 2 \notin matched_12

\* scenario: never happens
\* Possible if TLC finds this violated.
scenario_never_happens == TypeOK => 4 \notin matched_13
========================================================

---- patterns.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT no_double_pay
INVARIANT no_immediate_repeat
INVARIANT no_pay_without_reset
INVARIANT no_full_then_pay
INVARIANT pairs
INVARIANT zero_stays_until_reset
INVARIANT scenario_three_from_one
INVARIANT scenario_pay_after_reset

---- patterns_scenario_both_pay.cfg: scenario: both pay
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_both_pay

---- patterns_scenario_reset_after_three.cfg: scenario: reset after three
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_reset_after_three

---- patterns_scenario_never_happens.cfg: scenario: never happens
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_never_happens
