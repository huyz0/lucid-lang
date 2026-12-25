-------------------- MODULE channels_in_rules --------------------
\* Rules about messages
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
\* The members of a bag, each with a number for every time it is there.
Copies(bag) ==
    UNION {UNION {{<<m, i>>: i \in 1..b[m]}: m \in DOMAIN b}: b \in {bag}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Node == 1..2

VARIABLES last_2, net, box, was_net
vars == <<last_2, net, box, was_net>>

waiting(c) == Cardinality({i \in Copies(box[c]): LET m == i[1] IN m # [type |-> "Stop"]})

TypeOK ==
    /\ last_2 \in 0..2
    /\ Len(net) <= 2 /\ net \in Seq([type: {"Data"}, n: 0..2] \cup [type: {"Stop"}])
    /\ \A c \in Node: BagCardinality(box[c]) <= 2 /\ \A m \in DOMAIN box[c]: m \in [type: {"Data"}, n: 0..2] \cup [type: {"Stop"}]

Init ==
    /\ last_2 = 0
    /\ net = <<>>
    /\ box = [self \in Node |-> EmptyBag]
    /\ was_net = net

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ was_net' = net

Say ==
    /\ \E n \in {1, 2}:
         /\ \E to \in Node:
              /\ Len(net) < 2
              /\ BagCardinality(box[to]) < 2
              /\ net' = Append(net, [type |-> "Data", n |-> n])
              /\ box' = [box EXCEPT ![to] = box[to] (+) SetToBag({[type |-> "Data", n |-> 3 - n]})]
              /\ UNCHANGED last_2
              /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Say"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "net", msg |-> [type |-> "Data", n |-> n]], [kind |-> "send", actor |-> none, id |-> none, channel |-> "box", msg |-> [type |-> "Data", n |-> 3 - n]]>>, FALSE)

On_Data(self) ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg.type = "Data"
           /\ last_2' = msg.n
           /\ net' = Tail(net)
           /\ UNCHANGED box
           /\ Record(<<[kind |-> "receive", actor |-> "Node", id |-> self, channel |-> "net", msg |-> msg]>>, FALSE)

Node_On_Data(self) ==
    /\ \E msg \in BagToSet(box[self]):
         /\ msg.type = "Data"
         /\ last_2' = msg.n
         /\ box' = [box EXCEPT ![self] = box[self] (-) SetToBag({msg})]
         /\ UNCHANGED net
         /\ Record(<<[kind |-> "receive", actor |-> "Node", id |-> self, channel |-> "box", msg |-> msg]>>, FALSE)

Next ==
    \/ Say
    \/ \E self \in Node: On_Data(self)
    \/ \E self \in Node: Node_On_Data(self)

Spec == Init /\ [][Next]_vars

\* room
room == Len(net) <= 2

\* all count
all_count ==
    /\ waiting(1) = BagCardinality(box[1])
    /\ waiting(2) = BagCardinality(box[2])

\* no zero
no_zero == \A m \in Elems(net): m.n > 0

\* the first one leaves
the_first_one_leaves == Len(net) >= Len(was_net) \/ net = Tail(was_net)

\* no zero in a box
no_zero_in_a_box == \A c \in Node: [type |-> "Data", n |-> 0] \notin BagToSet(box[c])

\* never two
never_two == ~([type |-> "Data", n |-> 2] \in Elems(net))

\* never both
never_both ==
    /\ Sum([i \in Copies(box[1]) |-> LET m == i[1] IN m.n]) < 3
    /\ Sum([i \in Copies(box[2]) |-> LET m == i[1] IN m.n]) < 3

\* never a one first
never_a_one_first == net = <<>> \/ net[1] # [type |-> "Data", n |-> 1]
=================================================================

---- channels_in_rules.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT room
INVARIANT all_count
INVARIANT no_zero
INVARIANT the_first_one_leaves
INVARIANT no_zero_in_a_box
INVARIANT never_two
INVARIANT never_both
INVARIANT never_a_one_first
