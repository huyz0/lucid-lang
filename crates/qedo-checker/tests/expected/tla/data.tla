-------------------- MODULE data --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES stop_, net
vars == <<stop_, net>>

TypeOK ==
    /\ stop_ \in BOOLEAN
    /\ BagCardinality(net) <= 2 /\ \A m \in DOMAIN net: m \in [type: {"Write"}, data_: 0..2] \cup [type: {"Flag"}, data_: BOOLEAN] \cup [type: {"Both"}, none_: 0..1, TLC_: 0..1] \cup [type: {"Other"}, none_: BOOLEAN, TLC_: BOOLEAN]

Init ==
    /\ stop_ = FALSE
    /\ net = EmptyBag

W ==
    /\ BagCardinality(net) < 2
    /\ net' = net (+) SetToBag({[type |-> "Write", data_ |-> 1]})
    /\ UNCHANGED stop_

F ==
    /\ BagCardinality(net) < 2
    /\ net' = net (+) SetToBag({[type |-> "Flag", data_ |-> TRUE]})
    /\ UNCHANGED stop_

G ==
    /\ BagCardinality(net) < 2
    /\ net' = net (+) SetToBag({[type |-> "Both", none_ |-> 1, TLC_ |-> 0]})
    /\ UNCHANGED stop_

H ==
    /\ BagCardinality(net) < 2
    /\ net' = net (+) SetToBag({[type |-> "Other", none_ |-> TRUE, TLC_ |-> FALSE]})
    /\ UNCHANGED stop_

On_Write ==
    /\ \E msg \in BagToSet(net):
         /\ msg.type = "Write"
         /\ stop_' = TRUE
         /\ net' = net (-) SetToBag({msg})

On_Flag ==
    /\ \E msg \in BagToSet(net):
         /\ msg.type = "Flag"
         /\ stop_' = FALSE
         /\ net' = net (-) SetToBag({msg})

Next ==
    \/ W
    \/ F
    \/ G
    \/ H
    \/ On_Write
    \/ On_Flag

Spec == Init /\ [][Next]_vars

\* some
\* Possible if TLC finds this violated.
some == TypeOK => ~stop_
====================================================

---- data.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK

---- data_some.cfg: some
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT some
