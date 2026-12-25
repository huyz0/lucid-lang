-------------------- MODULE left_out_missing_copy --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 1.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
C == {1}
D == {"a", "b"}
E == {10}

VARIABLES x, matched
vars == <<x, matched>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0
    /\ matched = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "D" /\ e.id = "a" THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "D" /\ e.id = "b") THEN {2} ELSE {}) \cup (matched \cap {1})

C_Go(self) ==
    /\ x' = (x + self) % 3
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> self, name |-> "Go"]>>, FALSE)

D_Go(self) ==
    /\ x' = 0
    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> self, name |-> "Go"]>>, FALSE)

E_Go(self) ==
    /\ x' = 0
    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> self, name |-> "Go"]>>, FALSE)

Next ==
    \/ \E self \in C: C_Go(self)
    \/ \E self \in D: D_Go(self)
    \/ \E self \in E: E_Go(self)

Spec == Init /\ [][Next]_vars

\* bound
bound == x < 2

\* reach
\* Possible if TLC finds this violated.
reach == TypeOK => ~(x = 2)

\* names: of a set
names_of_a_set == 2 \notin matched

\* Left out: "scenario: both": there is no such copy of C.

\* Left out: "scenario: keys": there is no such copy of E.
=====================================================================

---- left_out_missing_copy.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT bound
INVARIANT names_of_a_set

---- left_out_missing_copy_reach.cfg: reach
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT reach

---- left out: scenario: both: there is no such copy of C

---- left out: scenario: keys: there is no such copy of E
-------------------- MODULE left_out_missing_copy --------------------
\* 
\* Written by `qedo export --tla`.
\* With N = 2.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
C == 1..2
D == {"a", "b"}
E == {10, 20}

VARIABLES x, matched, matched_2, matched_3
vars == <<x, matched, matched_2, matched_3>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0
    /\ matched = {}
    /\ matched_2 = {}
    /\ matched_3 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "D" /\ e.id = "a" THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "D" /\ e.id = "b") THEN {2} ELSE {}) \cup (matched \cap {1})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "C" /\ e.id = 1 THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "C" /\ e.id = 2) THEN {2} ELSE {}) \cup (matched_2 \cap {1})
    /\ matched_3' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "E" /\ e.id = 10 THEN {1} ELSE {}) \cup (IF 1 \in matched_3 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Go" /\ e.actor = "E" /\ e.id = 20) THEN {2} ELSE {}) \cup (matched_3 \cap {1})

C_Go(self) ==
    /\ x' = (x + self) % 3
    /\ Record(<<[kind |-> "step", actor |-> "C", id |-> self, name |-> "Go"]>>, FALSE)

D_Go(self) ==
    /\ x' = 0
    /\ Record(<<[kind |-> "step", actor |-> "D", id |-> self, name |-> "Go"]>>, FALSE)

E_Go(self) ==
    /\ x' = 0
    /\ Record(<<[kind |-> "step", actor |-> "E", id |-> self, name |-> "Go"]>>, FALSE)

Next ==
    \/ \E self \in C: C_Go(self)
    \/ \E self \in D: D_Go(self)
    \/ \E self \in E: E_Go(self)

Spec == Init /\ [][Next]_vars

\* bound
bound == x < 2

\* reach
\* Possible if TLC finds this violated.
reach == TypeOK => ~(x = 2)

\* names: of a set
names_of_a_set == 2 \notin matched

\* scenario: both
\* Possible if TLC finds this violated.
scenario_both == TypeOK => 2 \notin matched_2

\* scenario: keys
\* Possible if TLC finds this violated.
scenario_keys == TypeOK => 2 \notin matched_3
=====================================================================

---- left_out_missing_copy.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT bound
INVARIANT names_of_a_set

---- left_out_missing_copy_reach.cfg: reach
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT reach

---- left_out_missing_copy_scenario_both.cfg: scenario: both
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_both

---- left_out_missing_copy_scenario_keys.cfg: scenario: keys
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_keys
