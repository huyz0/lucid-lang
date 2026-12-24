-------------------- MODULE mixed_c03 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES m, s
vars == <<m, s>>

TypeOK ==
    /\ (m.type = "Data" /\ (Len(m.v) <= 2 /\ m.v \in Seq(0..1))) \/ (m.type = "Log" /\ m.v \in [0..1 -> BOOLEAN]) \/ m.type = "N"
    /\ (\A x \in s: (x.type = "Data" /\ (Len(x.v) <= 2 /\ x.v \in Seq(0..1))) \/ (x.type = "Log" /\ x.v \in [0..1 -> BOOLEAN]) \/ x.type = "N")

Init ==
    /\ m = [type |-> "N"]
    /\ s = {}

A ==
    /\ m' = [type |-> "Data", v |-> <<1, 0>>]
    /\ s' = s \cup {[type |-> "Data", v |-> <<1, 0>>]}

B ==
    /\ m' = [type |-> "Log", v |-> (1 :> FALSE) @@ (0 :> TRUE)]
    /\ s' = s \cup {[type |-> "Log", v |-> (1 :> FALSE) @@ (0 :> TRUE)]}

C ==
    /\ m' = (IF m.type = "Data" /\ m.v = <<1, 0>> THEN [type |-> "N"] ELSE IF m.type = "Log" THEN IF m.v[0] THEN [type |-> "N"] ELSE [type |-> "Data", v |-> <<>>] ELSE m)
    /\ UNCHANGED s

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars

\* a
\* Possible if TLC finds this violated.
a == TypeOK => ~(Cardinality(s) = 2)

\* b
b == ~(m = [type |-> "Data", v |-> <<>>])
=========================================================

---- mixed_c03.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT b

---- mixed_c03_a.cfg: a
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a
