-------------------- MODULE names_like_channels --------------------
\* Names like channels
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Node == 1..2

VARIABLES done, net, got, net_2, box, seen_net
vars == <<done, net, got, net_2, box, seen_net>>

box_2 == (1 :> 3) @@ (2 :> 3)

TypeOK ==
    /\ done \in BOOLEAN
    /\ \A c \in Node: Len(net[c]) <= 2 /\ net[c] \in Seq(0..3)
    /\ got \in [Node -> 0..3]
    /\ Len(net_2) <= 1 /\ net_2 \in Seq(0..1)
    /\ \A c \in Node: Len(box[c]) <= 1 /\ box[c] \in Seq(0..1)
    /\ Len(seen_net) <= 2 /\ seen_net \in Seq(0..3)

Init ==
    /\ done = FALSE
    /\ net = [self \in Node |-> <<3>>]
    /\ got = [self \in Node |-> 0]
    /\ net_2 = <<>>
    /\ box = [self \in Node |-> <<>>]
    /\ seen_net = <<2, 2>>

Take(self) ==
    /\ Len(net[self]) = 1 /\ 3 \in Elems(net[self]) /\ net[self][1] = 3
    /\ LET event == [kind |-> "step", actor |-> "Node", id |-> self, name |-> "Take"]
           test == event.kind = "step" /\ event.name = "Take" /\ event.actor = "Node"
       IN  /\ (test => Assert(Len(seen_net) = 2 /\ seen_net[2] = 2, "not its own list"))
           /\ done' = TRUE
           /\ got' = [got EXCEPT ![self] = box_2[1]]
           /\ UNCHANGED <<net, net_2, box, seen_net>>

Next ==
    \/ \E self \in Node: Take(self)

Spec == Init /\ [][Next]_vars

\* taken
taken == \A p \in Node: got[p] \in {0, 3}

\* Left out: "channel": a rule that looks into a channel is not supported yet.
===================================================================

---- names_like_channels.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT taken

---- left out: channel: a rule that looks into a channel is not supported yet
