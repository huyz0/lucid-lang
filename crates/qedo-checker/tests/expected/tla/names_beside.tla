-------------------- MODULE names_beside --------------------
\* Names beside
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
A == 1..2

VARIABLES j, new_msg, msg
vars == <<j, new_msg, msg>>

TypeOK ==
    /\ j \in 0..1
    /\ new_msg \in 0..1
    /\ msg \in 0..9

Init ==
    /\ j = 0
    /\ new_msg = 0
    /\ msg = 0

Up(self) ==
    /\ msg < 5
    /\ LET j_2 == msg % 3
           new_msg_1 == (IF msg # 1 THEN IF msg = self THEN msg ELSE Min({Cardinality({j_1 \in 0..1: msg >= 2}), 2}) ELSE msg) + 1
       IN  /\ j' = (IF msg # 1 THEN IF msg = self THEN 0 ELSE j ELSE j)
           /\ msg' = new_msg_1
           /\ UNCHANGED new_msg

Down(self) ==
    /\ msg < 5
    /\ LET j_1 == msg % 3
           j_2 == msg % 2
       IN  /\ \E new_msg_1 \in {(IF msg = 1 THEN (msg + j_1) - j_1 ELSE IF msg = 3 THEN (msg + j_2) - j_2 ELSE Min({Cardinality({j_3 \in 0..1: msg >= 2}), 2}) + (IF \A j_3 \in 0..1: j_3 < 2 THEN 0 ELSE 1)) + 1}:
                /\ (msg = 1 => Assert(((msg + j_1) - j_1) \in 0..9, "msg would leave its type"))
                /\ ((~(msg = 1) /\ msg = 3) => Assert(((msg + j_2) - j_2) \in 0..9, "msg would leave its type"))
                /\ msg' = new_msg_1
                /\ UNCHANGED <<j, new_msg>>

Long(self) ==
    /\ msg < 5
    /\ LET new_msg_2 == IF msg = 1 THEN Min({Sum([new_msg_1 \in {0, 1} |-> Min({new_msg_1, 1})]), 5}) ELSE IF msg = 2 THEN Min({Cardinality({i \in 0..1: msg >= i}), 5}) + (IF msg < 9 THEN 0 ELSE 1) ELSE IF msg = 3 THEN Min({Cardinality({i \in 0..1: j >= i}), 5}) + (IF msg < 8 THEN 0 ELSE 1) ELSE Min({Cardinality({i \in 0..1: msg + 1 >= i}), 5}) + (IF msg < 7 THEN 0 ELSE 1)
           new_msg_3 == IF msg = 1 THEN Min({Sum([new_msg_1 \in {0, 1} |-> Min({new_msg_1, 1})]), 5}) ELSE IF msg = 2 THEN Min({Cardinality({i \in 0..1: msg >= i}), 5}) + (IF msg < 9 THEN 0 ELSE 1) ELSE IF msg = 3 THEN Min({Cardinality({i \in 0..1: j >= i}), 5}) + (IF msg < 8 THEN 0 ELSE 1) ELSE Min({Cardinality({i \in 0..1: msg + 1 >= i}), 5}) + (IF msg < 7 THEN 0 ELSE 1)
       IN  /\ (msg = 1 => Assert(Min({Sum([new_msg_1 \in {0, 1} |-> Min({new_msg_1, 1})]), 5}) \in 0..9, "msg would leave its type"))
           /\ msg' = Min({new_msg_3 + 1, 5})
           /\ UNCHANGED <<j, new_msg>>

Next ==
    \/ \E self \in A: Up(self)
    \/ \E self \in A: Down(self)
    \/ \E self \in A: Long(self)

Spec == Init /\ [][Next]_vars
============================================================

---- names_beside.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
