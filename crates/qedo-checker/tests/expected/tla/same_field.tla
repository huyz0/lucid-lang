-------------------- MODULE same_field --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES owner, box, m, total, net
vars == <<owner, box, m, total, net>>

TypeOK ==
    /\ owner \in {"ann", "bob"}
    /\ box \in [key: 0..1]
    /\ m \in [type: {"Take"}, owner: 0..1, key: 0..1] \cup [type: {"Give"}, owner: {"ann", "bob"}, key: {"ann", "bob"}] \cup [type: {"Read"}, size: 0..2, key: 0..1] \cup [type: {"Write"}, size: 0..2, key: {"ann", "bob"}]
    /\ total \in 0..2
    /\ BagCardinality(net) <= 1 /\ \A m_1 \in DOMAIN net: m_1 \in [type: {"Take"}, owner: 0..1, key: 0..1] \cup [type: {"Give"}, owner: {"ann", "bob"}, key: {"ann", "bob"}] \cup [type: {"Read"}, size: 0..2, key: 0..1] \cup [type: {"Write"}, size: 0..2, key: {"ann", "bob"}]

Init ==
    /\ owner = "ann"
    /\ box = [key |-> 0]
    /\ m = [type |-> "Take", owner |-> 0, key |-> 0]
    /\ total = 0
    /\ net = EmptyBag

Hand ==
    /\ total = 0
    /\ owner' = "bob"
    /\ m' = [type |-> "Give", owner |-> "bob", key |-> "ann"]
    /\ UNCHANGED <<box, total, net>>

Send ==
    /\ \E x \in {[type |-> "Read", size |-> 1, key |-> 0], [type |-> "Write", size |-> 2, key |-> "bob"]}:
         /\ BagCardinality(net) < 1
         /\ net' = net (+) SetToBag({x})
         /\ UNCHANGED <<owner, box, m, total>>

On_x ==
    /\ \E msg \in BagToSet(net):
         /\ m' = msg
         /\ total' = msg.size
         /\ net' = net (-) SetToBag({msg})
         /\ UNCHANGED <<owner, box>>

Next ==
    \/ Hand
    \/ Send
    \/ On_x

Spec == Init /\ [][Next]_vars

\* owner
owner_2 == m # [type |-> "Take", owner |-> 1, key |-> 0]

\* size
size_2 == total <= 2 /\ m # [type |-> "Read", size |-> 0, key |-> 1]
==========================================================

---- same_field.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT owner_2
INVARIANT size_2
