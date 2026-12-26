-------------------- MODULE unreached --------------------
\* Why a goal, a step or a scenario is never reached
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Kid == 1..2

VARIABLES jar, lid, tired, pc, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8, matched_9, matched_10, matched_11, matched_12, matched_13, matched_14, matched_15
vars == <<jar, lid, tired, pc, last, matched, matched_2, matched_3, matched_4, matched_5, matched_6, matched_7, matched_8, matched_9, matched_10, matched_11, matched_12, matched_13, matched_14, matched_15>>

TypeOK ==
    /\ jar \in 0..2
    /\ lid \in BOOLEAN
    /\ tired \in BOOLEAN

Init ==
    /\ jar = 2
    /\ lid = FALSE
    /\ tired = FALSE
    /\ pc = "start"
    /\ last = [events |-> <<>>]
    /\ matched = {}
    /\ matched_2 = (IF lid THEN {1} ELSE {})
    /\ matched_3 = {}
    /\ matched_4 = {}
    /\ matched_5 = {}
    /\ matched_6 = {}
    /\ matched_7 = {}
    /\ matched_8 = {}
    /\ matched_9 = {}
    /\ matched_10 = {}
    /\ matched_11 = {}
    /\ matched_12 = {}
    /\ matched_13 = {}
    /\ matched_14 = {}
    /\ matched_15 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) THEN {2} ELSE {}) \cup (matched \cap {1})
    /\ matched_2' = (IF lid' THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) THEN {2} ELSE {}) \cup (matched_2 \cap {1})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_3 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid") THEN {2} ELSE {}) \cup (IF 2 \in matched_3 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid") THEN {3} ELSE {}) \cup (IF 3 \in matched_3 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none) THEN {4} ELSE {}) \cup (matched_3 \cap {1}) \cup (matched_3 \cap {2}) \cup (matched_3 \cap {3})
    /\ matched_4' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_4 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid") THEN {2} ELSE {}) \cup (IF 2 \in matched_4 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) THEN {3} ELSE {})
    /\ matched_5' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_5 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none) THEN {2} ELSE {})
    /\ matched_6' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_6 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid" THEN {} ELSE matched_6 \cap {1})
    /\ matched_7' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_7 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF 2 \in matched_7 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) THEN {3} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid" THEN {} ELSE matched_7 \cap {1}) \cup (matched_7 \cap {2})
    /\ matched_8' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_8 /\ (jar' = 1 /\ lid') THEN {2} ELSE {}) \cup (matched_8 \cap {1})
    /\ matched_9' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid" THEN {1} ELSE {}) \cup (IF 1 \in matched_9 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid") THEN {2} ELSE {}) \cup (IF 2 \in matched_9 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) THEN {3} ELSE {}) \cup (IF 3 \in matched_9 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid") THEN {4} ELSE {}) \cup (IF 4 \in matched_9 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid") THEN {5} ELSE {}) \cup (IF 5 \in matched_9 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) THEN {6} ELSE {}) \cup (IF 6 \in matched_9 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none) THEN {7} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none THEN {} ELSE matched_9 \cap {2}) \cup (matched_9 \cap {3}) \cup (matched_9 \cap {4}) \cup (matched_9 \cap {5}) \cup (matched_9 \cap {6})
    /\ matched_10' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none THEN {1} ELSE {})
    /\ matched_11' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_11 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid" /\ e.id = 1) THEN {2} ELSE {}) \cup (IF 2 \in matched_11 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none) THEN {3} ELSE {}) \cup (matched_11 \cap {1}) \cup (matched_11 \cap {2})
    /\ matched_12' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_12 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid" /\ e.id = 2) THEN {2} ELSE {}) \cup (IF 2 \in matched_12 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Close" /\ e.actor = none) THEN {3} ELSE {}) \cup (matched_12 \cap {1}) \cup (matched_12 \cap {2})
    /\ matched_13' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_13 /\ jar' = 0 THEN {2} ELSE {})
    /\ matched_14' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_14 /\ jar' = 0 THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Eat" /\ e.actor = "Kid" THEN {} ELSE matched_14 \cap {1})
    /\ matched_15' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_15 /\ jar' = 2 THEN {2} ELSE {})

Bake ==
    /\ jar = 0 /\ ~lid
    /\ jar' = 2
    /\ UNCHANGED <<lid, tired, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Bake"]>>, FALSE)

Close ==
    /\ (jar > 2 \/ lid) = TRUE
    /\ lid' = TRUE
    /\ UNCHANGED <<jar, tired, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Close"]>>, FALSE)

Eat(self) ==
    /\ jar > 0
    /\ jar' = jar - 1
    /\ UNCHANGED <<lid, tired, pc>>
    /\ Record(<<[kind |-> "step", actor |-> "Kid", id |-> self, name |-> "Eat"]>>, FALSE)

Cook_start ==
    /\ pc = "start"
    /\ jar = 1
    /\ pc' = "rest"
    /\ UNCHANGED <<jar, lid, tired>>
    /\ Record(<<[kind |-> "step", actor |-> "Cook", id |-> 1, name |-> "start"]>>, FALSE)

Cook_rest ==
    /\ pc = "rest"
    /\ tired /\ jar = 0
    /\ pc' = "sleep"
    /\ UNCHANGED <<jar, lid, tired>>
    /\ Record(<<[kind |-> "step", actor |-> "Cook", id |-> 1, name |-> "rest"]>>, FALSE)

Cook_sleep ==
    /\ pc = "sleep"
    /\ jar = 2
    /\ tired' = TRUE
    /\ pc' = "Done"
    /\ UNCHANGED <<jar, lid>>
    /\ Record(<<[kind |-> "step", actor |-> "Cook", id |-> 1, name |-> "sleep"]>>, FALSE)

Cook_process ==
    \/ Cook_start
    \/ Cook_rest
    \/ Cook_sleep

Next ==
    \/ Bake
    \/ Close
    \/ \E self \in Kid: Eat(self)
    \/ Cook_process

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* one part
\* Possible if TLC finds this violated.
one_part == TypeOK => ~(jar = 0 /\ lid)

\* two parts
\* Possible if TLC finds this violated.
two_parts == TypeOK => ~(jar = 1 /\ lid /\ jar > 2)

\* never together
\* Possible if TLC finds this violated.
never_together == TypeOK => ~(jar = 1 /\ jar = 2)

\* no parts
\* Possible if TLC finds this violated.
no_parts == TypeOK => ~(jar > 2)

\* through a step
\* Possible if TLC finds this violated.
through_a_step == TypeOK => ~((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Bake" /\ e.actor = none) /\ jar = 1)

\* for each
\* With n = 1: possible if TLC finds this violated.
for_each == TypeOK => ~(jar = 1 /\ ~lid)

\* for each
\* With n = 2: possible if TLC finds this violated.
for_each_2 == TypeOK => ~(jar = 2 /\ ~lid)

\* for each
\* With n = 3: possible if TLC finds this violated.
for_each_3 == TypeOK => ~(jar = 3 /\ ~lid)

\* for each
\* With n = 4: possible if TLC finds this violated.
for_each_4 == TypeOK => ~(jar = 4 /\ ~lid)

\* scenario: first
\* Possible if TLC finds this violated.
scenario_first == TypeOK => 2 \notin matched

\* scenario: first state
\* Possible if TLC finds this violated.
scenario_first_state == TypeOK => 2 \notin matched_2

\* scenario: follows
\* Possible if TLC finds this violated.
scenario_follows == TypeOK => 4 \notin matched_3

\* scenario: very next
\* Possible if TLC finds this violated.
scenario_very_next == TypeOK => 3 \notin matched_4

\* scenario: not at all next
\* Possible if TLC finds this violated.
scenario_not_at_all_next == TypeOK => 2 \notin matched_5

\* scenario: without
\* Possible if TLC finds this violated.
scenario_without == TypeOK => 2 \notin matched_6

\* scenario: not at all without
\* Possible if TLC finds this violated.
scenario_not_at_all_without == TypeOK => 3 \notin matched_7

\* scenario: a condition
\* Possible if TLC finds this violated.
scenario_a_condition == TypeOK => 2 \notin matched_8

\* scenario: long
\* Possible if TLC finds this violated.
scenario_long == TypeOK => 7 \notin matched_9

\* scenario: impossible
scenario_impossible == 1 \notin matched_10

\* scenario: a copy
\* With k = Kid[1]: possible if TLC finds this violated.
scenario_a_copy == TypeOK => 3 \notin matched_11

\* scenario: a copy
\* With k = Kid[2]: possible if TLC finds this violated.
scenario_a_copy_2 == TypeOK => 3 \notin matched_12

\* scenario: a condition next
\* Possible if TLC finds this violated.
scenario_a_condition_next == TypeOK => 2 \notin matched_13

\* scenario: a condition without
\* Possible if TLC finds this violated.
scenario_a_condition_without == TypeOK => 2 \notin matched_14

\* scenario: true only at the event
\* Possible if TLC finds this violated.
scenario_true_only_at_the_event == TypeOK => 2 \notin matched_15
=========================================================

---- unreached.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT scenario_impossible

---- unreached_one_part.cfg: one part
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT one_part

---- unreached_two_parts.cfg: two parts
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT two_parts

---- unreached_never_together.cfg: never together
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT never_together

---- unreached_no_parts.cfg: no parts
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT no_parts

---- unreached_through_a_step.cfg: through a step
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT through_a_step

---- unreached_for_each.cfg: for each
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT for_each

---- unreached_for_each_2.cfg: for each
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT for_each_2

---- unreached_for_each_3.cfg: for each
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT for_each_3

---- unreached_for_each_4.cfg: for each
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT for_each_4

---- unreached_scenario_first.cfg: scenario: first
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_first

---- unreached_scenario_first_state.cfg: scenario: first state
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_first_state

---- unreached_scenario_follows.cfg: scenario: follows
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_follows

---- unreached_scenario_very_next.cfg: scenario: very next
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_very_next

---- unreached_scenario_not_at_all_next.cfg: scenario: not at all next
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_not_at_all_next

---- unreached_scenario_without.cfg: scenario: without
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_without

---- unreached_scenario_not_at_all_without.cfg: scenario: not at all without
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_not_at_all_without

---- unreached_scenario_a_condition.cfg: scenario: a condition
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_condition

---- unreached_scenario_long.cfg: scenario: long
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_long

---- unreached_scenario_a_copy.cfg: scenario: a copy
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_copy

---- unreached_scenario_a_copy_2.cfg: scenario: a copy
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_copy_2

---- unreached_scenario_a_condition_next.cfg: scenario: a condition next
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_condition_next

---- unreached_scenario_a_condition_without.cfg: scenario: a condition without
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_condition_without

---- unreached_scenario_true_only_at_the_event.cfg: scenario: true only at the event
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_true_only_at_the_event
