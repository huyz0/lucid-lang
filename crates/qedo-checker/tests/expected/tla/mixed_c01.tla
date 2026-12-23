-------------------- MODULE mixed_c01 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == 1..2

VARIABLES v0, v1, v2, n1, n2
vars == <<v0, v1, v2, n1, n2>>

TypeOK ==
    /\ v0 \in SUBSET {"red", "green"}
    /\ v1 \in BOOLEAN
    /\ v2 \in [{"red", "green"} -> 0..1]
    /\ n1 \in [P -> 0..2]
    /\ \A c \in P: Len(n2[c]) = 2 /\ ((Len(n2[c][1].p) <= 2 /\ n2[c][1].p \in Seq((0..2) \X BOOLEAN)) /\ n2[c][1].q \in SUBSET (BOOLEAN \X {"red", "green"})) /\ n2[c][2] \in -1..1

Init ==
    /\ v0 = {"red", "red"}
    /\ v1 = FALSE
    /\ v2 = ("green" :> 1) @@ ("red" :> 0)
    /\ n1 = [self \in P |-> 1]
    /\ n2 = [self \in P |-> <<[p |-> <<<<0, FALSE>>, <<1, FALSE>>>>, q |-> {<<TRUE, "red">>, <<FALSE, "green">>}], 1>>]

H ==
    /\ "green" \in v0
    /\ LET test == Cardinality({<<w1, w2>> \in ({"red", "green"}) \X ({"red", "green"}): w1 # w2 /\ w1 = w2}) > 1
           new_v2 == [v2 EXCEPT !["red"] = IF v2 # v2 THEN v2["red"] ELSE v2["green"], !["green"] = IF test THEN v2["green"] ELSE [v2 EXCEPT !["red"] = IF v2 # v2 THEN v2["red"] ELSE v2["green"]]["red"]]["red"]
       IN  /\ v2' = [v2 EXCEPT !["red"] = IF v2 # v2 THEN v2["red"] ELSE v2["green"], !["green"] = new_v2]
           /\ UNCHANGED <<v0, v1, n1, n2>>

G(self) ==
    /\ LET test == Len([n2 EXCEPT ![self][1] = [p |-> [n2 EXCEPT ![self][1] = n2[self][1]][self][1].p, q |-> {}]][self][1].p) < 2
           new_n2 == Append([n2 EXCEPT ![self][1] = [p |-> [n2 EXCEPT ![self][1] = n2[self][1]][self][1].p, q |-> {}]][self][1].p, <<2, TRUE>>)
       IN  /\ v1' = v1
           /\ n2' = [n2 EXCEPT ![self][1] = [p |-> [n2 EXCEPT ![self][1] = n2[self][1]][self][1].p, q |-> {}], ![self][1].p = IF test THEN new_n2 ELSE [p |-> [n2 EXCEPT ![self][1] = n2[self][1]][self][1].p, q |-> {}].p]
           /\ UNCHANGED <<v0, v2, n1>>

Next ==
    \/ H
    \/ \E self \in P: G(self)

Fairness ==
    /\ (SF_vars(H) \/ []<>(ENABLED (H /\ UNCHANGED vars)))
    /\ \A self \in P: (SF_vars(G(self)) \/ []<>(ENABLED (G(self) /\ UNCHANGED vars)))

Spec == Init /\ [][Next]_vars /\ Fairness

\* l0
l0 == ~([](<>(Cardinality({<<w5, w6>> \in (0..2) \X (0..2): w5 # w6 /\ v2 # v2}) > 1 /\ vars = vars))) \/ <>(v2["green"] = v2["red"])

\* l1
l1 == ~([](<>(v1 /\ "green" \in v0))) \/ <>(v2["red"] = 1)

\* l2
l2 == ~([](<>(v2 # v2))) \/ <>v1
=========================================================

---- mixed_c01.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY l0
PROPERTY l1
PROPERTY l2
