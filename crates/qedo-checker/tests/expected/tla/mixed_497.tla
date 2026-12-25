-------------------- MODULE mixed_497 --------------------
\* Random 497
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Actor1 == {1}

VARIABLES v6, v7, seen
vars == <<v6, v7, seen>>

def8 == v6

TypeOK ==
    /\ v6 \in Int
    /\ v7 \in [0..1 -> 0..2]
    /\ seen \in 0..2

Init ==
    /\ v6 = -1
    /\ v7 = (1 :> 2) @@ (0 :> 1)
    /\ seen = 0

Act9 ==
    /\ IF (v6 + v6) \in -4..4
       THEN /\ IF ((v6 + v6) + (v6 + v6)) \in -4..4
               THEN /\ LET test == (v6 + v6) + (v6 + v6) # (v6 + v6) + (v6 + v6) => (v6 + v6) + (v6 + v6) > 0
                       IN  /\ v6' = (v6 + v6) + (v6 + v6)
                           /\ seen' = (IF test THEN Min({Max({IF 1 # seen THEN (v6 + v6) + (v6 + v6) ELSE (v6 + v6) + (v6 + v6), 0}), 2}) ELSE seen)
                           /\ UNCHANGED v7
               ELSE UNCHANGED vars
       ELSE UNCHANGED vars

Act10 ==
    /\ \E q11 \in {-1, 0}:
         /\ Assert(q11 \in 0..2, "v7 would leave its type")
         /\ IF (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0]) \in -4..4
            THEN /\ LET test == (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0]) # (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0]) => (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0]) > 0
                        new_seen == Min({Max({IF 1 # seen THEN IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0] ELSE IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0], 0}), 2})
                    IN  /\ v6' = (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0])
                        /\ v7' = [v7 EXCEPT ![v7[1] % 2] = q11]
                        /\ seen' = (IF test THEN new_seen ELSE seen)
            ELSE UNCHANGED vars

Act12 ==
    /\ def8 # -1
    /\ LET l13 == Min({Max({v6, 1}), 2})
       IN  /\ Assert(v7[1] \in DOMAIN v7, "v7 has no such place")
           /\ v7' = [v7 EXCEPT ![v7[1]] = Min({Max({l13, 0}), 2})]
           /\ seen' = (IF v6 # def8 => v6 > 0 THEN Min({Max({IF 1 # seen THEN v6 ELSE v6, 0}), 2}) ELSE seen)
           /\ UNCHANGED v6

Act14(self) ==
    /\ LET new_v6 == IF 1 <= [v7 EXCEPT ![IF v7[1] > self THEN 0 ELSE 1] = Min({Max({v6, 0}), 2})][1] \/ 2 >= v6 THEN v6 ELSE self
       IN  /\ Assert(Min({Max({v6, 0}), 2}) \in 0..2, "v7 would leave its type")
           /\ IF new_v6 \in -4..4
              THEN /\ v6' = new_v6
                   /\ v7' = [v7 EXCEPT ![IF v7[1] > self THEN 0 ELSE 1] = Min({Max({v6, 0}), 2})]
                   /\ seen' = (IF new_v6 # new_v6 => new_v6 > 0 THEN Min({Max({IF 1 # seen THEN new_v6 ELSE new_v6, 0}), 2}) ELSE seen)
              ELSE UNCHANGED vars

Next ==
    \/ Act9
    \/ Act10
    \/ Act12
    \/ \E self \in Actor1: Act14(self)

\* The run may stop here, so this is no deadlock.
Ended == def8 = -1 => def8 # v6
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* watch: in order
watch_in_order == 2 <= seen \/ 1 = def8

\* rule 1
rule_1 == [][Sum([x15 \in {"red", "green", "blue"} |-> v6']) = Sum([x15 \in {"red", "green", "blue"} |-> def8])]_vars

\* rule 2
\* Possible if TLC finds this violated.
rule_2 == TypeOK => ~(v6 = def8)

\* rule 3
rule_3 == def8 # 2

\* rule 4
rule_4 == \E x16 \in {x17 \in {"red", "green", "blue"}: v7[0] < def8}: v6 > 3 /\ def8 < v7[0]
=========================================================

---- mixed_497.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT watch_in_order
INVARIANT rule_3
INVARIANT rule_4
PROPERTY rule_1

---- mixed_497_rule_2.cfg: rule 2
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT rule_2
