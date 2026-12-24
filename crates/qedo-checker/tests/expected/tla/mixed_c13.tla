-------------------- MODULE mixed_c13 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

P == 1..2

VARIABLES v0, v1, v2, n1, n2, was_v2
vars == <<v0, v1, v2, n1, n2, was_v2>>

TypeOK ==
    /\ Len(v0) <= 2 /\ v0 \in Seq(-1..1)
    /\ (v1.type = "Aa" /\ v1.u \in 0..1 /\ (Len(v1.v) <= 2 /\ v1.v \in Seq(P))) \/ (v1.type = "Bb" /\ v1.u \in P) \/ v1.type = "Cc"
    /\ v2 \in [{"red", "green"} -> ({"red", "green"} \X {"red", "green"}) \cup {none}]
    /\ n1 \in [P -> 0..1]
    /\ n2 \in [P -> P]

Init ==
    /\ v0 = <<1, -1>>
    /\ v1 = [type |-> "Aa", u |-> 0, v |-> <<>>]
    /\ v2 = [x \in {"red", "green"} |-> <<"green", "red">>]
    /\ n1 = [self \in P |-> 0]
    /\ n2 = [self \in P |-> 2]
    /\ was_v2 = v2

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_v2' = v2

H ==
    /\ LET h3 == [v2 EXCEPT !["red"] = <<"red", "red">>]
           h4 == [v2 EXCEPT !["red"] = <<"red", "red">>]
       IN  /\ v2' = [v2 EXCEPT !["red"] = <<"red", "red">>, !["green"] = h3["red"]]
           /\ UNCHANGED <<v0, v1, n1, n2>>
           /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "H"]>>, FALSE)

G(self) ==
    /\ n1[self] # 1
    /\ LET h2 == n2[n2[self]]
       IN  /\ n2' = [n2 EXCEPT ![self] = 1]
           /\ UNCHANGED <<v0, v1, v2, n1>>
           /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "G"]>>, FALSE)

Next ==
    \/ H
    \/ \E self \in P: G(self)

Spec == Init /\ [][Next]_vars

\* r0
\* Possible if TLC finds this violated.
r0 == TypeOK => ~(v2 = v2)

\* r1
r1 == v1 = v1

\* r2
r2 == v0 = <<1>> \/ v2 = v2

\* st
st == v2 = was_v2 \/ (\E w5 \in DOMAIN [k6 \in {"red", "green"} |-> v2[k6]]: w5 # "green")
=========================================================

---- mixed_c13.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT r1
INVARIANT r2
INVARIANT st

---- mixed_c13_r0.cfg: r0
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT r0
