-------------------- MODULE channel_options --------------------
\* Channel options
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Node == 1..2

VARIABLES sent, got, dups, shouts, hits, net, lossy_net, dup, full, inbox
vars == <<sent, got, dups, shouts, hits, net, lossy_net, dup, full, inbox>>

TypeOK ==
    /\ sent \in 0..2
    /\ Len(got) <= 2 /\ got \in Seq(0..1)
    /\ dups \in 0..3
    /\ shouts \in 0..1
    /\ hits \in [Node -> 0..1]
    /\ BagCardinality(net) <= 2 /\ \A m \in DOMAIN net: m \in [type: {"Data"}, n: 0..1] \cup [type: {"Junk"}]
    /\ Len(lossy_net) <= 1 /\ lossy_net \in Seq([type: {"Data"}, n: 0..1] \cup [type: {"Junk"}])
    /\ Len(dup) <= 2 /\ dup \in Seq([type: {"Data"}, n: 0..1] \cup [type: {"Junk"}])
    /\ Len(full) <= 1 /\ full \in Seq([type: {"Data"}, n: 0..1] \cup [type: {"Junk"}])
    /\ \A c \in Node: Len(inbox[c]) <= 1 /\ inbox[c] \in Seq([type: {"Data"}, n: 0..1] \cup [type: {"Junk"}])

Init ==
    /\ sent = 0
    /\ got = <<>>
    /\ dups = 0
    /\ shouts = 0
    /\ hits = [self \in Node |-> 0]
    /\ net = EmptyBag
    /\ lossy_net = <<>>
    /\ dup = <<>>
    /\ full = <<>>
    /\ inbox = [self \in Node |-> <<>>]

Send ==
    /\ \E n \in {0, 1}:
         /\ sent < 2
         /\ BagCardinality(net) < 2
         /\ sent' = sent + 1
         /\ net' = net (+) SetToBag({[type |-> "Data", n |-> n]})
         /\ UNCHANGED <<got, dups, shouts, hits, lossy_net, dup, full, inbox>>

Lossy ==
    /\ sent = 2
    /\ Len(lossy_net) < 1
    /\ lossy_net' = Append(lossy_net, [type |-> "Data", n |-> 0])
    /\ UNCHANGED <<sent, got, dups, shouts, hits, net, dup, full, inbox>>

Dup ==
    /\ dups = 0
    /\ Len(dup) < 2
    /\ dups' = 1
    /\ dup' = Append(dup, [type |-> "Junk"])
    /\ UNCHANGED <<sent, got, shouts, hits, net, lossy_net, full, inbox>>

Flood ==
    /\ full' = (IF Len(full) < 1 THEN Append(full, [type |-> "Junk"]) ELSE full)
    /\ UNCHANGED <<sent, got, dups, shouts, hits, net, lossy_net, dup, inbox>>

Shout ==
    /\ shouts = 0
    /\ (\A q \in Node: Len(inbox[q]) < 1)
    /\ shouts' = 1
    /\ inbox' = [q \in Node |-> Append(inbox[q], [type |-> "Junk"])]
    /\ UNCHANGED <<sent, got, dups, hits, net, lossy_net, dup, full>>

Hello ==
    /\ Len(inbox[1]) < 1
    /\ inbox' = [inbox EXCEPT ![1] = Append(inbox[1], [type |-> "Data", n |-> 1])]
    /\ UNCHANGED <<sent, got, dups, shouts, hits, net, lossy_net, dup, full>>

On_Data(self) ==
    /\ inbox[self] # <<>>
    /\ LET msg == Head(inbox[self])
       IN  /\ msg.type = "Data"
           /\ hits' = [hits EXCEPT ![self] = msg.n]
           /\ inbox' = [inbox EXCEPT ![self] = Tail(inbox[self])]
           /\ UNCHANGED <<sent, got, dups, shouts, net, lossy_net, dup, full>>

Ignore(self) ==
    /\ inbox[self] # <<>>
    /\ LET msg == Head(inbox[self])
       IN  /\ msg.type = "Junk"
           /\ inbox' = [inbox EXCEPT ![self] = Tail(inbox[self])]
           /\ UNCHANGED <<sent, got, dups, shouts, hits, net, lossy_net, dup, full>>

Sink_On_Data ==
    /\ \E msg \in BagToSet(net):
         /\ msg.type = "Data"
         /\ Len(got) < 2
         /\ got' = Append(got, msg.n)
         /\ net' = net (-) SetToBag({msg})
         /\ UNCHANGED <<sent, dups, shouts, hits, lossy_net, dup, full, inbox>>

Sink_On_Data_2 ==
    /\ lossy_net # <<>>
    /\ LET msg == Head(lossy_net)
       IN  /\ msg.type = "Data"
           /\ sent' = sent
           /\ lossy_net' = Tail(lossy_net)
           /\ UNCHANGED <<got, dups, shouts, hits, net, dup, full, inbox>>

On_Junk ==
    /\ dup # <<>>
    /\ LET msg == Head(dup)
       IN  /\ msg.type = "Junk"
           /\ dups < 3
           /\ dups' = dups + 1
           /\ dup' = Tail(dup)
           /\ UNCHANGED <<sent, got, shouts, hits, net, lossy_net, full, inbox>>

Lose ==
    /\ \E i \in DOMAIN lossy_net:
         /\ \A j \in 1..(i - 1): lossy_net[j] # lossy_net[i]
         /\ lossy_net' = SubSeq(lossy_net, 1, i - 1) \o SubSeq(lossy_net, i + 1, Len(lossy_net))
         /\ UNCHANGED <<sent, got, dups, shouts, hits, net, dup, full, inbox>>

Duplicate ==
    /\ Len(dup) < 2
    /\ \E i \in DOMAIN dup:
         /\ \A j \in 1..(i - 1): dup[j] # dup[i]
         /\ dup' = SubSeq(dup, 1, i) \o SubSeq(dup, i, Len(dup))
         /\ UNCHANGED <<sent, got, dups, shouts, hits, net, lossy_net, full, inbox>>

Next ==
    \/ Send
    \/ Lossy
    \/ Dup
    \/ Flood
    \/ Shout
    \/ Hello
    \/ \E self \in Node: On_Data(self)
    \/ \E self \in Node: Ignore(self)
    \/ Sink_On_Data
    \/ Sink_On_Data_2
    \/ On_Junk
    \/ Lose
    \/ Duplicate

Spec == Init /\ [][Next]_vars

\* out of order is possible
\* Possible if TLC finds this violated.
out_of_order_is_possible == TypeOK => ~(got = <<1, 0>>)

\* in order is possible
\* Possible if TLC finds this violated.
in_order_is_possible == TypeOK => ~(got = <<0, 1>>)

\* duplicates happen
\* Possible if TLC finds this violated.
duplicates_happen == TypeOK => ~(dups = 3)

\* junk is ignored, data handled
\* Possible if TLC finds this violated.
junk_is_ignored_data_handled == TypeOK => ~(shouts = 1 /\ hits[1] = 1)

\* only Node[1] hears hello
only_Node_1_hears_hello == hits[2] = 0
===============================================================

---- channel_options.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT only_Node_1_hears_hello

---- channel_options_out_of_order_is_possible.cfg: out of order is possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT out_of_order_is_possible

---- channel_options_in_order_is_possible.cfg: in order is possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT in_order_is_possible

---- channel_options_duplicates_happen.cfg: duplicates happen
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT duplicates_happen

---- channel_options_junk_is_ignored_data_handled.cfg: junk is ignored, data handled
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT junk_is_ignored_data_handled
