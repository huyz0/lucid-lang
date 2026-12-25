-------------------- MODULE mixed_c12 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == 1..2

VARIABLES v0, v1, n1, n2, net, was_v0
vars == <<v0, v1, n1, n2, net, was_v0>>

TypeOK ==
    /\ v0 \in [type: {"Aa"}, u: 0..2, v: [0..1 -> BOOLEAN \cup {none}]] \cup [type: {"Bb"}, u: BOOLEAN] \cup [type: {"Cc"}]
    /\ Len(v1) <= 2 /\ (\A i \in DOMAIN v1: (Len(v1[i].p) <= 2 /\ v1[i].p \in Seq(0..2)) /\ v1[i].q \in (BOOLEAN \X (0..1)) \X BOOLEAN /\ v1[i].x \in SUBSET (BOOLEAN \X BOOLEAN))
    /\ n1 \in [P -> {"red", "green"}]
    /\ n2 \in [P -> (SUBSET (P \X {"red", "green"})) \X BOOLEAN]
    /\ BagCardinality(net) <= 1 /\ \A m \in DOMAIN net: m \in [type: {"Aa"}, u: 0..2, v: [0..1 -> BOOLEAN \cup {none}]] \cup [type: {"Bb"}, u: BOOLEAN] \cup [type: {"Cc"}]

Init ==
    /\ v0 = [type |-> "Aa", u |-> 1, v |-> (IF ((1 :> none) @@ (0 :> none)) \in [0..1 -> BOOLEAN \cup {none}] THEN (1 :> none) @@ (0 :> none) ELSE Assert(FALSE, "v would leave its type"))]
    /\ v1 = <<[p |-> <<>>, q |-> <<<<TRUE, 1>>, FALSE>>, x |-> {<<FALSE, TRUE>>}]>>
    /\ n1 = [self \in P |-> "red"]
    /\ n2 = [self \in P |-> <<{<<2, "green">>, <<2, "red">>}, TRUE>>]
    /\ net = EmptyBag
    /\ was_v0 = v0

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_v0' = v0

H ==
    /\ (Len(v1) < 2 => Assert(Len(Append(v1, [p |-> <<2, 1>>, q |-> <<<<FALSE, 1>>, FALSE>>, x |-> {<<TRUE, TRUE>>, <<FALSE, TRUE>>}])) <= 2 /\ (\A i \in DOMAIN Append(v1, [p |-> <<2, 1>>, q |-> <<<<FALSE, 1>>, FALSE>>, x |-> {<<TRUE, TRUE>>, <<FALSE, TRUE>>}]): (Len(Append(v1, [p |-> <<2, 1>>, q |-> <<<<FALSE, 1>>, FALSE>>, x |-> {<<TRUE, TRUE>>, <<FALSE, TRUE>>}])[i].p) <= 2 /\ Append(v1, [p |-> <<2, 1>>, q |-> <<<<FALSE, 1>>, FALSE>>, x |-> {<<TRUE, TRUE>>, <<FALSE, TRUE>>}])[i].p \in Seq(0..2)) /\ Append(v1, [p |-> <<2, 1>>, q |-> <<<<FALSE, 1>>, FALSE>>, x |-> {<<TRUE, TRUE>>, <<FALSE, TRUE>>}])[i].q \in (BOOLEAN \X (0..1)) \X BOOLEAN /\ Append(v1, [p |-> <<2, 1>>, q |-> <<<<FALSE, 1>>, FALSE>>, x |-> {<<TRUE, TRUE>>, <<FALSE, TRUE>>}])[i].x \in SUBSET (BOOLEAN \X BOOLEAN)), "v1 would leave its type"))
    /\ BagCardinality(net) < 1
    /\ v1' = (IF Len(v1) < 2 THEN Append(v1, [p |-> <<2, 1>>, q |-> <<<<FALSE, 1>>, FALSE>>, x |-> {<<TRUE, TRUE>>, <<FALSE, TRUE>>}]) ELSE v1)
    /\ net' = net (+) SetToBag({[type |-> "Cc"]})
    /\ UNCHANGED <<v0, n1, n2>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "H"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "net", msg |-> [type |-> "Cc"]]>>, FALSE)

G(self) ==
    /\ LET test == \A w5 \in [n2 EXCEPT ![self][2] = n2[self][2]][self][1]: w5 = <<1, w5[2]>>
           new_n2 == [n2 EXCEPT ![self][2] = n2[self][2], ![self][1] = IF 1 <= Len(v1) THEN [n2 EXCEPT ![self][2] = n2[self][2]][self][1] ELSE n2[self][1]][self][1]
           new_n2_1 == [n2 EXCEPT ![self][2] = n2[self][2], ![self][1] = IF test THEN IF 2 <= Len(v1) THEN new_n2 ELSE IF 1 <= Len(v1) THEN [n2 EXCEPT ![self][2] = n2[self][2]][self][1] ELSE n2[self][1] ELSE n2[self][1]][self][1]
       IN  /\ n1' = [n1 EXCEPT ![self] = n1[self]]
           /\ n2' = [n2 EXCEPT ![self][2] = n2[self][2], ![self][1] = new_n2_1]
           /\ UNCHANGED <<v0, v1, net>>
           /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "G"]>>, FALSE)

On_Aa(self) ==
    /\ \E msg \in BagToSet(net):
         /\ msg.type = "Aa"
         /\ LET h8 == [n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}][self][2]
                test == Cardinality([n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}][self][1]) = 1
                h12 == [n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}][self]
            IN  /\ (~(v0.type = "Aa") => (~(v0.type = "Bb") => (~(v0.type = "Cc") => (TRUE => Assert(1 \in DOMAIN v1, "v1 has no such place")))))
                /\ Assert(2 \in DOMAIN (IF v0.type = "Aa" THEN v1 ELSE IF v0.type = "Bb" THEN v1 ELSE IF v0.type = "Cc" THEN v1 ELSE IF TRUE THEN [v1 EXCEPT ![1].q[2] = IF [n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}][self][2] THEN FALSE ELSE TRUE] ELSE v1), "v1 has no such place")
                /\ v1' = [(IF v0.type = "Aa" THEN v1 ELSE IF v0.type = "Bb" THEN v1 ELSE IF v0.type = "Cc" THEN v1 ELSE IF TRUE THEN [v1 EXCEPT ![1].q[2] = IF [n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}][self][2] THEN FALSE ELSE TRUE] ELSE v1) EXCEPT ![2].q[2] = [n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}][self][2]]
                /\ n1' = [n1 EXCEPT ![self] = n1[self]]
                /\ n2' = [n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}, ![self] = [n2 EXCEPT ![self][1] = {<<self, n1[self]>>, <<1, n1[self]>>}][self]]
                /\ net' = net (-) SetToBag({msg})
                /\ UNCHANGED v0
                /\ Record(<<[kind |-> "receive", actor |-> "P", id |-> self, channel |-> "net", msg |-> msg]>>, FALSE)

Next ==
    \/ H
    \/ \E self \in P: G(self)
    \/ \E self \in P: On_Aa(self)

Spec == Init /\ [][Next]_vars

\* r0
r0 == v0 = [type |-> "Bb", u |-> TRUE] \/ v1 = v1 \/ v0 = v0 \/ v0 # v0

\* r1
\* Possible if TLC finds this violated.
r1 == TypeOK => ~(v1[1] \in Elems(v1))

\* r2
r2 == [p |-> <<>>, q |-> <<<<TRUE, v1[1].q[1][2]>>, FALSE>>, x |-> {<<FALSE, FALSE>>}] \in Elems(v1) \/ Cardinality({<<w15, w16>> \in ({"red", "green"}) \X ({"red", "green"}): w15 # w16 /\ w16 = w15}) > 1

\* st
st == v0 = was_v0 \/ (\A w17 \in Elems(v1): w17.x = {<<FALSE, w17.q[2]>>, <<w17.q[2], w17.q[2]>>})
=========================================================

---- mixed_c12.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT r0
INVARIANT r2
INVARIANT st

---- mixed_c12_r1.cfg: r1
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT r1
