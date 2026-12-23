-------------------- MODULE mixed_c31 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

P == 1..2

VARIABLES v0, v1, v2, n1, n2, pc, net, was_v0
vars == <<v0, v1, v2, n1, n2, pc, net, was_v0>>

TypeOK ==
    /\ v0 \in (0..2) \X (0..1)
    /\ v1 \in [{"red", "green"} -> [type: {"Aa"}, u: {"red", "green"}, v: (P \X {"red", "green"}) \X (-1..1)] \cup [type: {"Bb"}, u: -1..1] \cup [type: {"Cc"}]]
    /\ v2 \in SUBSET (-1..1)
    /\ n1 \in [P -> -1..1]
    /\ n2 \in [P -> P \cup {none}]
    /\ BagCardinality(net) <= 1 /\ \A m \in DOMAIN net: m \in [type: {"Aa"}, u: {"red", "green"}, v: (P \X {"red", "green"}) \X (-1..1)] \cup [type: {"Bb"}, u: -1..1] \cup [type: {"Cc"}]

Init ==
    /\ v0 = <<2, 0>>
    /\ v1 = [x \in {"red", "green"} |-> [type |-> "Cc"]]
    /\ v2 = {}
    /\ n1 = [self \in P |-> -1]
    /\ n2 = [self \in P |-> 2]
    /\ pc = [self \in P |-> "start"]
    /\ net = EmptyBag
    /\ was_v0 = v0

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_v0' = v0

H ==
    /\ v1 # v1
    /\ LET test == v1["green"].type = "Bb" /\ v1["green"].u = 1
           h14 == v1["green"].v[2]
           test_1 == Cardinality({<<w15, w16>> \in ({TRUE, FALSE}) \X ({TRUE, FALSE}): w15 # w16 /\ w16}) < 1
       IN  /\ BagCardinality(net) < 1
           /\ v0' = [v0 EXCEPT ![1] = v0[1]]
           /\ v1' = (IF v1["green"].type = "Aa" THEN IF v1["green"].type = "Aa" THEN v1 ELSE IF test THEN v1 ELSE IF v1["green"].type = "Cc" THEN v1 ELSE IF TRUE THEN IF v0 # <<v0[1], 0>> THEN v1 ELSE v1 ELSE v1 ELSE [v1 EXCEPT !["green"] = v1["green"]])
           /\ n1' = (IF v1["green"].type = "Aa" THEN IF v1["green"].type = "Aa" THEN [n1 EXCEPT ![v1["green"].v[1][1]] = v1["green"].v[2]] ELSE IF test THEN n1 ELSE IF v1["green"].type = "Cc" THEN [n1 EXCEPT ![v1["green"].v[1][1]] = v1["green"].v[2]] ELSE n1 ELSE n1)
           /\ net' = net (+) SetToBag({[type |-> "Bb", u |-> 0]})
           /\ UNCHANGED <<v2, n2, pc>>
           /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "H"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "net", msg |-> [type |-> "Bb", u |-> 0]]>>, FALSE)

P_start(self) ==
    /\ pc[self] = "start"
    /\ \E msg \in BagToSet(net):
         /\ v0' = [v0 EXCEPT ![2] = v0[2]]
         /\ v1' = [v1 EXCEPT !["green"] = [type |-> "Aa", u |-> "red", v |-> <<<<self, "green">>, n1[self]>>]]
         /\ pc' = [pc EXCEPT ![self] = "two"]
         /\ net' = net (-) SetToBag({msg})
         /\ UNCHANGED <<v2, n1, n2>>
         /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "start"], [kind |-> "receive", actor |-> "P", id |-> self, channel |-> "net", msg |-> msg]>>, FALSE)

P_two(self) ==
    /\ pc[self] = "two"
    /\ n2[self] = n2[self]
    /\ \E c7 \in v2:
         /\ LET new_v0 == [v0 EXCEPT ![2] = 0, ![1] = IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1]
                new_v0_1 == [v0 EXCEPT ![2] = 0, ![1] = IF "red" \in DOMAIN v1 THEN IF 1 \in v2 THEN new_v0 ELSE IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1] ELSE v0[1]][1]
                new_v0_2 == [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN new_v0_1 ELSE IF "red" \in DOMAIN v1 THEN IF 1 \in v2 THEN new_v0 ELSE IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1] ELSE v0[1]][1]
                new_v0_3 == [v0 EXCEPT ![2] = 0, ![1] = IF 0 \in v2 THEN new_v0_2 ELSE IF -1 \in v2 THEN new_v0_1 ELSE IF "red" \in DOMAIN v1 THEN IF 1 \in v2 THEN new_v0 ELSE IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1] ELSE v0[1]][1]
                new_v0_4 == [v0 EXCEPT ![2] = 0, ![1] = IF 1 \in v2 THEN new_v0_3 ELSE IF 0 \in v2 THEN new_v0_2 ELSE IF -1 \in v2 THEN new_v0_1 ELSE IF "red" \in DOMAIN v1 THEN IF 1 \in v2 THEN new_v0 ELSE IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1] ELSE v0[1]]
                new_v0_5 == [v0 EXCEPT ![2] = 0, ![1] = IF 1 \in v2 THEN new_v0_3 ELSE IF 0 \in v2 THEN new_v0_2 ELSE IF -1 \in v2 THEN new_v0_1 ELSE IF "red" \in DOMAIN v1 THEN IF 1 \in v2 THEN new_v0 ELSE IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1] ELSE v0[1]]
                new_v0_6 == (IF "green" \in DOMAIN v1 THEN new_v0_5 ELSE [v0 EXCEPT ![2] = 0, ![1] = IF "red" \in DOMAIN v1 THEN IF 1 \in v2 THEN new_v0 ELSE IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1] ELSE v0[1]])[1]
            IN  /\ v0' = [(IF "green" \in DOMAIN v1 THEN new_v0_5 ELSE [v0 EXCEPT ![2] = 0, ![1] = IF "red" \in DOMAIN v1 THEN IF 1 \in v2 THEN new_v0 ELSE IF 0 \in v2 THEN [v0 EXCEPT ![2] = 0, ![1] = IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1]][1] ELSE IF -1 \in v2 THEN [v0 EXCEPT ![2] = 0][1] ELSE v0[1] ELSE v0[1]]) EXCEPT ![1] = new_v0_6]
                /\ n2' = [n2 EXCEPT ![self] = n2[self]]
                /\ pc' = [pc EXCEPT ![self] = "start"]
                /\ UNCHANGED <<v1, v2, n1, net>>
                /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "two"]>>, FALSE)

P_process(self) ==
    \/ P_start(self)
    \/ P_two(self)

G(self) ==
    /\ LET test == v1["red"].type = "Aa" /\ v1["red"].u = "green"
           test_1 == v1["red"].type = "Bb" /\ v1["red"].u = 0
           new_v0 == [v0 EXCEPT ![2] = IF test THEN v0[2] ELSE IF test_1 THEN v0[2] ELSE IF v1["red"].type = "Cc" THEN v0[2] ELSE IF TRUE THEN 1 ELSE v0[2]][1]
           new_n1 == IF test THEN n1[self] ELSE IF test_1 THEN n1[self] ELSE IF v1["red"].type = "Cc" THEN 0 ELSE n1[self]
       IN  /\ v0' = [v0 EXCEPT ![2] = IF test THEN v0[2] ELSE IF test_1 THEN v0[2] ELSE IF v1["red"].type = "Cc" THEN v0[2] ELSE IF TRUE THEN 1 ELSE v0[2], ![1] = new_v0]
           /\ v1' = [v1 EXCEPT !["green"] = v1["green"]]
           /\ n1' = [n1 EXCEPT ![self] = new_n1]
           /\ n2' = [n2 EXCEPT ![self] = IF test THEN v1["red"].v[1][1] ELSE n2[self]]
           /\ UNCHANGED <<v2, pc, net>>
           /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "G"]>>, FALSE)

Next ==
    \/ H
    \/ \E self \in P: P_process(self)
    \/ \E self \in P: G(self)

Spec == Init /\ [][Next]_vars

\* r0
\* Possible if TLC finds this violated.
r0 == TypeOK => ~(v2 = v2)

\* r1
r1 == ~(\A w19 \in DOMAIN v1: v0[1] = v0[1])

\* r2
r2 == -1 \in v2

\* st
st == v0 = was_v0 \/ v1 # v1
=========================================================

---- mixed_c31.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT r1
INVARIANT r2
INVARIANT st

---- mixed_c31_r0.cfg: r0
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT r0
