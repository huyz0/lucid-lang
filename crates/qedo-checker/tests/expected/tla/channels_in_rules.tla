-------------------- MODULE channels_in_rules --------------------
\* Rules about messages
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Node == 1..2

VARIABLES last_2, net, box
vars == <<last_2, net, box>>

TypeOK ==
    /\ last_2 \in 0..2
    /\ Len(net) <= 2 /\ net \in Seq([type: {"Data"}, n: 0..2] \cup [type: {"Stop"}])
    /\ \A c \in Node: BagCardinality(box[c]) <= 2 /\ \A m \in DOMAIN box[c]: m \in [type: {"Data"}, n: 0..2] \cup [type: {"Stop"}]

Init ==
    /\ last_2 = 0
    /\ net = <<>>
    /\ box = [self \in Node |-> EmptyBag]

Say ==
    /\ \E n \in {1, 2}:
         /\ \E to \in Node:
              /\ Len(net) < 2
              /\ BagCardinality(box[to]) < 2
              /\ net' = Append(net, [type |-> "Data", n |-> n])
              /\ box' = [box EXCEPT ![to] = box[to] (+) SetToBag({[type |-> "Data", n |-> 3 - n]})]
              /\ UNCHANGED last_2

On_Data(self) ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg.type = "Data"
           /\ last_2' = msg.n
           /\ net' = Tail(net)
           /\ UNCHANGED box

Node_On_Data(self) ==
    /\ \E msg \in BagToSet(box[self]):
         /\ msg.type = "Data"
         /\ last_2' = msg.n
         /\ box' = [box EXCEPT ![self] = box[self] (-) SetToBag({msg})]
         /\ UNCHANGED net

Next ==
    \/ Say
    \/ \E self \in Node: On_Data(self)
    \/ \E self \in Node: Node_On_Data(self)

Spec == Init /\ [][Next]_vars

\* Left out: "room": a rule that looks into a channel is not supported yet.

\* Left out: "all count": a rule that looks into a channel is not supported yet.

\* Left out: "no zero": a rule that looks into a channel is not supported yet.

\* Left out: "the first one leaves": a rule that looks into a channel is not supported yet.

\* Left out: "no zero in a box": a rule that looks into a channel is not supported yet.

\* Left out: "never two": a rule that looks into a channel is not supported yet.

\* Left out: "never both": a rule that looks into a channel is not supported yet.

\* Left out: "never a one first": a rule that looks into a channel is not supported yet.
=================================================================

---- channels_in_rules.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- left out: room: a rule that looks into a channel is not supported yet

---- left out: all count: a rule that looks into a channel is not supported yet

---- left out: no zero: a rule that looks into a channel is not supported yet

---- left out: the first one leaves: a rule that looks into a channel is not supported yet

---- left out: no zero in a box: a rule that looks into a channel is not supported yet

---- left out: never two: a rule that looks into a channel is not supported yet

---- left out: never both: a rule that looks into a channel is not supported yet

---- left out: never a one first: a rule that looks into a channel is not supported yet
