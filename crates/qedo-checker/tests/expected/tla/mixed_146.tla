-------------------- MODULE mixed_146 --------------------
\* Random 146
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Actor1 == {1}

VARIABLES v5, v6, w7, crashed, seen, matched, matched_2
vars == <<v5, v6, w7, crashed, seen, matched, matched_2>>

TypeOK ==
    /\ v5 \in Int
    /\ v6 \in {"red", "green"}
    /\ w7 \in [Actor1 -> SUBSET {"red", "green"}]
    /\ crashed \in [Actor1 -> BOOLEAN]
    /\ seen \in 0..2

Init ==
    /\ v5 = 2
    /\ v6 = "red"
    /\ w7 \in [Actor1 -> SUBSET {"red", "green"}]
    /\ crashed = [self \in Actor1 |-> FALSE]
    /\ seen = 0
    /\ matched = {}
    /\ matched_2 = {}

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ matched' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Act8" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Act8" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Act8" /\ e.actor = none THEN {} ELSE matched \cap {1})
    /\ matched_2' = (IF \E e \in Elems(events): e.kind = "step" /\ e.name = "Act8" /\ e.actor = none THEN {1} ELSE {}) \cup (IF 1 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Act10" /\ e.actor = none) THEN {2} ELSE {}) \cup (IF 2 \in matched_2 /\ (\E e \in Elems(events): e.kind = "step" /\ e.name = "Act14" /\ e.actor = "Actor1" /\ e.id = 1) THEN {3} ELSE {}) \cup (matched_2 \cap {1}) \cup (matched_2 \cap {2})

Act8 ==
    /\ (3 >= v5 => v6 # v6)
    /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Act8"]
           test == event.kind = "step" /\ event.name = "Act10" /\ event.actor = none
           new_seen == Min({seen + 1, 2})
       IN  /\ v6' = "red"
           /\ seen' = (IF test THEN new_seen ELSE seen)
           /\ UNCHANGED <<v5, w7, crashed>>
           /\ Record(<<event>>, FALSE)

Act10 ==
    /\ IF (IF 1 = v5 /\ v6 # "green" THEN v5 ELSE v5) \in -4..4
       THEN /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Act10"]
                   test == event.kind = "step" /\ event.name = "Act10" /\ event.actor = none
               IN  /\ v5' = (IF 1 = v5 /\ v6 # "green" THEN v5 ELSE v5) % 3
                   /\ seen' = (IF test THEN Min({seen + 1, 2}) ELSE seen)
                   /\ UNCHANGED <<v6, w7, crashed>>
                   /\ Record(<<event>>, FALSE)
       ELSE UNCHANGED vars

Act12 ==
    /\ \E q13 \in 0..2:
         /\ v5 # -1
         /\ IF (v5 + 1) \in -4..4
            THEN /\ LET event == [kind |-> "step", actor |-> none, id |-> none, name |-> "Act12"]
                        test == event.kind = "step" /\ event.name = "Act10" /\ event.actor = none
                    IN  /\ v5' = v5 + 1
                        /\ v6' = "red"
                        /\ seen' = (IF test THEN Min({seen + 1, 2}) ELSE seen)
                        /\ UNCHANGED <<w7, crashed>>
                        /\ Record(<<event>>, FALSE)
            ELSE UNCHANGED vars

Act14(self) ==
    /\ ~crashed[self]
    /\ ~(2 = self)
    /\ LET event == [kind |-> "step", actor |-> "Actor1", id |-> self, name |-> "Act14"]
           test == event.kind = "step" /\ event.name = "Act10" /\ event.actor = none
       IN  /\ w7' = [w7 EXCEPT ![self] = {x15 \in {"red", "green"}: 0 <= v5}]
           /\ seen' = (IF test THEN Min({seen + 1, 2}) ELSE seen)
           /\ UNCHANGED <<v5, v6, crashed>>
           /\ Record(<<event>>, FALSE)

Crash(self) ==
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<v5, v6, w7, seen>>
    /\ Record(<<>>, FALSE)

Restart(self) ==
    /\ crashed[self]
    /\ \E w7_1 \in SUBSET {"red", "green"}:
         /\ w7' = [w7 EXCEPT ![self] = w7_1]
         /\ crashed' = [crashed EXCEPT ![self] = FALSE]
         /\ UNCHANGED <<v5, v6, seen>>
         /\ Record(<<>>, FALSE)

Next ==
    \/ Act8
    \/ Act10
    \/ Act12
    \/ \E self \in Actor1: Act14(self)
    \/ \E self \in Actor1: Crash(self)
    \/ \E self \in Actor1: Restart(self)

Spec == Init /\ [][Next]_vars

\* watch: in order
watch_in_order == \E x18 \in {TRUE}: v5 < seen

\* rule 1
\* Possible if TLC finds this violated.
rule_1 == TypeOK => ~((1 > v5 \/ v5 <= 0) /\ ~(v5 = 0))

\* rule 2
rule_2 == 2 \notin matched

\* rule 3
\* Possible if TLC finds this violated.
rule_3 == TypeOK => ~((v5 # 3 \/ v5 <= 3) /\ 1 \in {})

\* rule 4
rule_4 == [][Sum([x17 \in 0..1 |-> -1]) = Sum([x17 \in 0..1 |-> -1])]_vars

\* scenario: a run
\* Possible if TLC finds this violated.
scenario_a_run == TypeOK => 3 \notin matched_2
=========================================================

---- mixed_146.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT watch_in_order
INVARIANT rule_2
PROPERTY rule_4

---- mixed_146_rule_1.cfg: rule 1
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT rule_1

---- mixed_146_rule_3.cfg: rule 3
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT rule_3

---- mixed_146_scenario_a_run.cfg: scenario: a run
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT scenario_a_run
