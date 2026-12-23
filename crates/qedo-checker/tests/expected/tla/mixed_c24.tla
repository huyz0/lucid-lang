-------------------- MODULE mixed_c24 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

P == 1..2

VARIABLES v0, v1, n1, n2, was_v0
vars == <<v0, v1, n1, n2, was_v0>>

TypeOK ==
    /\ v0 \in BOOLEAN
    /\ v1 \in BOOLEAN
    /\ n1 \in [P -> {"red", "green"}]
    /\ \A c \in P: n2[c].p \in [1..2 -> {"red", "green"}] /\ (Len(n2[c].q) <= 2 /\ n2[c].q \in Seq({"red", "green"} \X P))

Init ==
    /\ v0 = FALSE
    /\ v1 = FALSE
    /\ n1 = [self \in P |-> "green"]
    /\ n2 = [self \in P |-> [p |-> (IF ((2 :> "red") @@ (1 :> "red")) \in [1..2 -> {"red", "green"}] THEN (2 :> "red") @@ (1 :> "red") ELSE Assert(FALSE, "p would leave its type")), q |-> <<>>]]
    /\ was_v0 = v0

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_v0' = v0

H ==
    /\ LET test == \A w2 \in {1, 1}: v1
       IN  /\ v0' = v1
           /\ v1' = v1
           /\ UNCHANGED <<n1, n2>>
           /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "H"]>>, FALSE)

G(self) ==
    /\ LET new_n2 == [n2 EXCEPT ![self].p[1] = IF 1 \in DOMAIN n2[self].p THEN n1[self] ELSE n2[self].p[1], ![self].p[2] = IF 2 \in DOMAIN n2[self].p THEN n1[self] ELSE n2[self].p[2]][self].p
       IN  /\ n2' = [n2 EXCEPT ![self].p[1] = IF 1 \in DOMAIN n2[self].p THEN n1[self] ELSE n2[self].p[1], ![self].p[2] = IF 2 \in DOMAIN n2[self].p THEN n1[self] ELSE n2[self].p[2], ![self].p = new_n2]
           /\ UNCHANGED <<v0, v1, n1>>
           /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "G"]>>, FALSE)

Next ==
    \/ H
    \/ \E self \in P: G(self)

Spec == Init /\ [][Next]_vars

\* r0
\* Possible if TLC finds this violated.
r0 == TypeOK => ~v0

\* r1
r1 == ~(\E w3 \in {}: v0)

\* r2
r2 == v0

\* st
st == v0 = was_v0 \/ v1
=========================================================

---- mixed_c24.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT r1
INVARIANT r2
INVARIANT st

---- mixed_c24_r0.cfg: r0
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT r0
