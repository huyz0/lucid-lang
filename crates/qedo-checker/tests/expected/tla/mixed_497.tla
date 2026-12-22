-------------------- MODULE mixed_497 --------------------
\* Random 497
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(S) == CHOOSE m \in S: \A n \in S: m <= n
Max(S) == CHOOSE m \in S: \A n \in S: m >= n
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE LET x == CHOOSE x \in S: TRUE IN f[x] + SumOver(f, S \ {x})
Sum(f) == SumOver(f, DOMAIN f)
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
    /\ LET test == (v6 + v6) + (v6 + v6) # (v6 + v6) + (v6 + v6) => (v6 + v6) + (v6 + v6) > 0
       IN  /\ v6' = (v6 + v6) + (v6 + v6)
           /\ seen' = (IF test THEN Min({Max({IF 1 # seen THEN (v6 + v6) + (v6 + v6) ELSE (v6 + v6) + (v6 + v6), 0}), 2}) ELSE seen)
           /\ UNCHANGED v7

Act10 ==
    /\ \E q11 \in {-1, 0}:
         /\ LET test == (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0]) # (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0]) => (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0]) > 0
                new_seen == Min({Max({IF 1 # seen THEN IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0] ELSE IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0], 0}), 2})
            IN  /\ v6' = (IF -1 = def8 THEN def8 ELSE [v7 EXCEPT ![v7[1] % 2] = q11][0])
                /\ v7' = [v7 EXCEPT ![v7[1] % 2] = q11]
                /\ seen' = (IF test THEN new_seen ELSE seen)

Act12 ==
    /\ def8 # -1
    /\ LET l13 == Min({Max({v6, 1}), 2})
       IN  /\ Assert(v7[1] \in DOMAIN v7, "v7 has no such place")
           /\ v7' = [v7 EXCEPT ![v7[1]] = Min({Max({l13, 0}), 2})]
           /\ seen' = (IF v6 # def8 => v6 > 0 THEN Min({Max({IF 1 # seen THEN v6 ELSE v6, 0}), 2}) ELSE seen)
           /\ UNCHANGED v6

Act14(self) ==
    /\ LET new_v6 == IF 1 <= [v7 EXCEPT ![IF v7[1] > self THEN 0 ELSE 1] = Min({Max({v6, 0}), 2})][1] \/ 2 >= v6 THEN v6 ELSE self
       IN  /\ v6' = new_v6
           /\ v7' = [v7 EXCEPT ![IF v7[1] > self THEN 0 ELSE 1] = Min({Max({v6, 0}), 2})]
           /\ seen' = (IF new_v6 # new_v6 => new_v6 > 0 THEN Min({Max({IF 1 # seen THEN new_v6 ELSE new_v6, 0}), 2}) ELSE seen)

Next ==
    \/ Act9
    \/ Act10
    \/ Act12
    \/ \E self \in Actor1: Act14(self)

\* The run may stop here, so this is no deadlock.
Ended == def8 = -1 => def8 # v6
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* `int` is only explored from -4 to 4.
InBounds ==
    /\ v6 \in -4..4
IntBound == InBounds'

\* watch: in order
watch_in_order == InBounds => (2 <= seen \/ 1 = def8)

\* rule 1
rule_1 == [][IntBound => Sum([x15 \in {"red", "green", "blue"} |-> v6']) = Sum([x15 \in {"red", "green", "blue"} |-> def8])]_vars

\* rule 2
\* Possible if TLC finds this violated.
rule_2 == InBounds => ~(v6 = def8)

\* rule 3
rule_3 == InBounds => def8 # 2

\* rule 4
rule_4 == InBounds => (\E x16 \in {x17 \in {"red", "green", "blue"}: v7[0] < def8}: v6 > 3 /\ def8 < v7[0])
=========================================================

---- mixed_497.cfg
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
INVARIANT TypeOK
INVARIANT watch_in_order
INVARIANT rule_3
INVARIANT rule_4
PROPERTY rule_1

---- mixed_497_rule_2.cfg: rule 2
SPECIFICATION Spec
CONSTANT none = none
ACTION_CONSTRAINT IntBound
INVARIANT rule_2
