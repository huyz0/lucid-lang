-------------------- MODULE mixed_c32 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
P == 1..2

VARIABLES v0, v1, v2, n1, n2, pc, was_v1
vars == <<v0, v1, v2, n1, n2, pc, was_v1>>

TypeOK ==
    /\ v0 \in BOOLEAN
    /\ v1 \in [1..2 -> [P -> [type: {"Aa"}, u: {"red", "green"}, v: {"red", "green"}] \cup [type: {"Bb"}, u: P] \cup [type: {"Cc"}]]]
    /\ v2 \in (-1..1) \X P
    /\ n1 \in [P -> -1..1]
    /\ n2 \in [P -> P \cup {none}]

Init ==
    /\ v0 = TRUE
    /\ v1 = [x \in 1..2 |-> (2 :> [type |-> "Bb", u |-> 1]) @@ (1 :> [type |-> "Cc"])]
    /\ v2 = <<1, 2>>
    /\ n1 = [self \in P |-> 0]
    /\ n2 = [self \in P |-> 2]
    /\ pc = [self \in P |-> "start"]
    /\ was_v1 = v1

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_v1' = v1

H ==
    /\ LET at == [v2 EXCEPT ![2] = IF v1[2][2].type = "Aa" THEN v2[2] ELSE IF v1[2][2].type = "Bb" THEN v1[2][2].u ELSE v2[2], ![1] = IF v1[2][2].type = "Aa" THEN v2[1] ELSE IF v1[2][2].type = "Bb" THEN v2[1] ELSE IF v1[2][2].type = "Cc" THEN 0 ELSE v2[1]][2]
           new_n1 == [v2 EXCEPT ![2] = IF v1[2][2].type = "Aa" THEN v2[2] ELSE IF v1[2][2].type = "Bb" THEN v1[2][2].u ELSE v2[2], ![1] = IF v1[2][2].type = "Aa" THEN v2[1] ELSE IF v1[2][2].type = "Bb" THEN v2[1] ELSE IF v1[2][2].type = "Cc" THEN 0 ELSE v2[1]][1]
       IN  /\ v2' = [v2 EXCEPT ![2] = IF v1[2][2].type = "Aa" THEN v2[2] ELSE IF v1[2][2].type = "Bb" THEN v1[2][2].u ELSE v2[2], ![1] = IF v1[2][2].type = "Aa" THEN v2[1] ELSE IF v1[2][2].type = "Bb" THEN v2[1] ELSE IF v1[2][2].type = "Cc" THEN 0 ELSE v2[1]]
           /\ n1' = [(IF v1[2][2].type = "Aa" THEN [n1 EXCEPT ![v2[2]] = n1[v2[2]]] ELSE n1) EXCEPT ![at] = new_n1]
           /\ UNCHANGED <<v0, v1, n2, pc>>
           /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "H"]>>, FALSE)

P_start(self) ==
    /\ pc[self] = "start"
    /\ LET test == \E w3 \in DOMAIN v1[1]: n1[self] # -1
           new_n1 == Min({-1, IF v2[2] # self THEN n1[self] ELSE v2[1]})
       IN  /\ \E test_1 \in {IF 2 \in DOMAIN v1 THEN \E w3 \in DOMAIN v1[2]: (IF 1 \in DOMAIN v1 THEN IF test THEN new_n1 ELSE n1[self] ELSE n1[self]) # -1 ELSE none}:
                /\ LET new_n1_1 == IF v2[2] # self THEN IF 1 \in DOMAIN v1 THEN IF test THEN new_n1 ELSE n1[self] ELSE n1[self] ELSE v2[1]
                   IN  /\ \E new_n1_2 \in {IF 2 \in DOMAIN v1 /\ test_1 THEN Min({-1, new_n1_1}) ELSE none}:
                            /\ LET new_n1_3 == Min({1, v2[1]})
                               IN  /\ n1' = [n1 EXCEPT ![self] = new_n1_3]
                                   /\ n2' = [n2 EXCEPT ![v2[2]] = n2[self]]
                                   /\ pc' = [pc EXCEPT ![self] = "two"]
                                   /\ UNCHANGED <<v0, v1, v2>>
                                   /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "start"]>>, FALSE)

P_two(self) ==
    /\ pc[self] = "two"
    /\ LET test_2 == n1[v2[2]] # n1[self] => v2[2] = v2[2]
           h5 == n2[[v2 EXCEPT ![1] = n1[v2[2]]][2]]
           test_3 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[1][self].type = "Aa" /\ (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[1][self].v = "red"
           test_4 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][2].type = "Aa" /\ (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][2].v = "green"
           h9 == [v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]
           test_5 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][2].type = "Bb"
           test_6 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][2].type = "Cc"
           h12 == n2[[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]]
           test_7 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[1][self].type = "Bb"
           test_8 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][self].type = "Aa" /\ (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][self].v = "red"
           at == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[1][self].u
           new_n1_4 == Min({n1[[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]], 0})
           test_9 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][self].type = "Bb"
           h16 == n1[(IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][self].u]
           test_10 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2][self].type = "Cc"
           h17 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[1][self].u
           test_11 == (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[1][self].type = "Cc"
           new_v1 == [(IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]]) EXCEPT ![2] = IF test_11 THEN (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2] ELSE IF TRUE THEN (2 :> [type |-> "Aa", u |-> "red", v |-> "red"]) @@ (1 :> [type |-> "Cc"]) ELSE (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2]]
           new_v1_1 == [(IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]]) EXCEPT ![2] = IF test_11 THEN (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2] ELSE IF TRUE THEN (2 :> [type |-> "Aa", u |-> "red", v |-> "red"]) @@ (1 :> [type |-> "Cc"]) ELSE (IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]])[2]]
           new_v1_2 == IF test_3 THEN IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]] ELSE IF test_7 THEN IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]] ELSE new_v1_1
           new_n1_5 == IF test_3 THEN IF test_4 THEN n1 ELSE IF test_5 THEN n1 ELSE IF test_6 THEN n1 ELSE IF TRUE THEN [n1 EXCEPT ![[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]] = n1[[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]]] ELSE n1 ELSE IF test_7 THEN IF test_8 THEN [n1 EXCEPT ![at] = new_n1_4] ELSE n1 ELSE n1
           new_v1_3 == IF test_3 THEN IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]] ELSE IF test_7 THEN IF n1[self] = v2[1] THEN [v1 EXCEPT ![1] = v1[1]] ELSE [v1 EXCEPT ![2] = IF 2 \in DOMAIN v1[1] THEN [v1 EXCEPT ![2] = v1[2]][2] ELSE v1[2]] ELSE new_v1_1
           new_n1_6 == IF test_3 THEN IF test_4 THEN n1 ELSE IF test_5 THEN n1 ELSE IF test_6 THEN n1 ELSE IF TRUE THEN [n1 EXCEPT ![[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]] = n1[[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]]] ELSE n1 ELSE IF test_7 THEN IF test_8 THEN [n1 EXCEPT ![at] = new_n1_4] ELSE n1 ELSE n1
           new_n1_7 == new_n1_6[[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]]
       IN  /\ v1' = new_v1_3
           /\ v2' = [v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]]
           /\ n1' = [new_n1_6 EXCEPT ![self] = new_n1_7]
           /\ n2' = (IF test_3 THEN n2 ELSE IF test_7 THEN n2 ELSE IF test_11 THEN [n2 EXCEPT ![[v2 EXCEPT ![1] = IF n1[self] = v2[1] THEN IF test_2 THEN n1[v2[2]] ELSE v2[1] ELSE v2[1]][2]] = n2[self]] ELSE n2)
           /\ pc' = [pc EXCEPT ![self] = "start"]
           /\ UNCHANGED v0
           /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "two"]>>, FALSE)

P_process(self) ==
    \/ P_start(self)
    \/ P_two(self)

G(self) ==
    /\ v2' = [v2 EXCEPT ![2] = [v2 EXCEPT ![2] = v2[2]][2]]
    /\ n1' = [n1 EXCEPT ![v2[2]] = 1]
    /\ n2' = [n2 EXCEPT ![[v2 EXCEPT ![2] = [v2 EXCEPT ![2] = v2[2]][2]][2]] = self]
    /\ UNCHANGED <<v0, v1, pc>>
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "G"]>>, FALSE)

Next ==
    \/ H
    \/ \E self \in P: P_process(self)
    \/ \E self \in P: G(self)

Spec == Init /\ [][Next]_vars

\* r0
r0 == Cardinality({<<w24, w25>> \in ((-1)..1) \X ((-1)..1): w24 # w25 /\ v2[1] = n1[v2[2]]}) = 1

\* r1
r1 == n2[v2[2]] # none

\* r2
\* Possible if TLC finds this violated.
r2 == TypeOK => ~(n1[v2[2]] # v2[1])

\* st
st == v1 = was_v1 \/ v2 # v2
=========================================================

---- mixed_c32.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT r0
INVARIANT r1
INVARIANT st

---- mixed_c32_r2.cfg: r2
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT r2
