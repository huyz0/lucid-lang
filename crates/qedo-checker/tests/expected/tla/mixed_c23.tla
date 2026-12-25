-------------------- MODULE mixed_c23 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
P == 1..2

VARIABLES v0, v1, v2, n1, n2, pc, net, last
vars == <<v0, v1, v2, n1, n2, pc, net, last>>

TypeOK ==
    /\ v0 \in 0..2
    /\ v1 \in 0..1
    /\ v2 \in (0..2) \cup {none}
    /\ n1 \in [P -> BOOLEAN]
    /\ n2 \in [P -> P \cup {none}]
    /\ Len(net) <= 1 /\ (\A i \in DOMAIN net: (net[i].type = "Aa" /\ net[i].u \in -1..1 /\ (Len(net[i].v) = 2 /\ (Len(net[i].v[1]) <= 2 /\ net[i].v[1] \in Seq(0..2)) /\ net[i].v[2] \in 0..2)) \/ (net[i].type = "Bb" /\ net[i].u \in 0..2) \/ net[i].type = "Cc")

Init ==
    /\ v0 = 1
    /\ v1 = 0
    /\ v2 = 1
    /\ n1 = [self \in P |-> FALSE]
    /\ n2 = [self \in P |-> 2]
    /\ pc = [self \in P |-> "start"]
    /\ net = <<>>
    /\ last = [events |-> <<>>, ended |-> FALSE]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events, ended |-> FALSE]

H ==
    /\ Len(net) < 1
    /\ v1' = (IF v0 = v0 THEN v1 ELSE v1)
    /\ v2' = v2
    /\ net' = Append(net, [type |-> "Aa", u |-> 1, v |-> <<<<v0, v0>>, v0>>])
    /\ UNCHANGED <<v0, n1, n2, pc>>
    /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "H"], [kind |-> "send", actor |-> none, id |-> none, channel |-> "net", msg |-> [type |-> "Aa", u |-> 1, v |-> <<<<v0, v0>>, v0>>]]>>, FALSE)

P_start(self) ==
    /\ pc[self] = "start"
    /\ net # <<>>
    /\ LET msg == Head(net)
           new_n1 == IF msg.type = "Bb" THEN [n1 EXCEPT ![self] = IF msg.type = "Aa" THEN v1 = 0 ELSE IF msg.type = "Bb" /\ msg.u = 2 THEN n1[self] ELSE IF msg.type = "Cc" THEN n2[self] # none ELSE n1[self]] ELSE IF msg.type = "Cc" THEN [n1 EXCEPT ![self] = n1[self]] ELSE IF TRUE THEN [n1 EXCEPT ![self] = n1[self], ![n2[self]] = n1[self]] ELSE [n1 EXCEPT ![self] = n1[self]]
           new_n1_1 == IF msg.type = "Bb" THEN [n1 EXCEPT ![self] = IF msg.type = "Aa" THEN v1 = 0 ELSE IF msg.type = "Bb" /\ msg.u = 2 THEN n1[self] ELSE IF msg.type = "Cc" THEN n2[self] # none ELSE n1[self]] ELSE IF msg.type = "Cc" THEN [n1 EXCEPT ![self] = n1[self]] ELSE IF TRUE THEN [n1 EXCEPT ![self] = n1[self], ![n2[self]] = n1[self]] ELSE [n1 EXCEPT ![self] = n1[self]]
       IN  /\ (~(msg.type = "Aa") => (~(msg.type = "Bb") => (~(msg.type = "Cc") => (TRUE => Assert(n2[self] # none, "there is no copy here")))))
           /\ v1' = v1
           /\ n1' = (IF msg.type = "Aa" THEN [n1 EXCEPT ![self] = n1[self]] ELSE new_n1_1)
           /\ n2' = [n2 EXCEPT ![self] = n2[self]]
           /\ pc' = [pc EXCEPT ![self] = "two"]
           /\ net' = Tail(net)
           /\ UNCHANGED <<v0, v2>>
           /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "start"], [kind |-> "receive", actor |-> "P", id |-> self, channel |-> "net", msg |-> msg]>>, FALSE)

P_two(self) ==
    /\ pc[self] = "two"
    /\ n2' = [n2 EXCEPT ![self] = 2]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ UNCHANGED <<v0, v1, v2, n1, net>>
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "two"]>>, FALSE)

P_process(self) ==
    \/ P_start(self)
    \/ P_two(self)

G(self) ==
    /\ v0' = v0
    /\ n2' = [n2 EXCEPT ![self] = n2[self]]
    /\ UNCHANGED <<v1, v2, n1, pc, net>>
    /\ Record(<<[kind |-> "step", actor |-> "P", id |-> self, name |-> "G"]>>, FALSE)

Lose ==
    /\ \E i \in DOMAIN net:
         /\ (i > 1 => net[i - 1] # net[i])
         /\ net' = SubSeq(net, 1, i - 1) \o SubSeq(net, i + 1, Len(net))
         /\ UNCHANGED <<v0, v1, v2, n1, n2, pc>>
         /\ Record(<<>>, FALSE)

Next ==
    \/ H
    \/ \E self \in P: P_process(self)
    \/ \E self \in P: G(self)
    \/ Lose

\* A run may stop where none of these is possible.
FairStep ==
    \/ H
    \/ (\E self \in P: P_process(self))
    \/ (\E self \in P: G(self))

\* A run that has stopped where more was possible is no deadlock.
Stopped == last.ended /\ ENABLED Next /\ UNCHANGED vars

\* When a run ends, there is no last step any more.
Finish ==
    /\ ~last.ended
    /\ ~ENABLED FairStep
    /\ last' = [events |-> <<>>, ended |-> TRUE]
    /\ UNCHANGED <<v0, v1, v2, n1, n2, pc, net>>

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(H /\ ~ENABLED (H /\ UNCHANGED vars))
    /\ \A self \in P: SF_vars(P_process(self))
    /\ \A self \in P: WF_vars(G(self) /\ ~ENABLED (G(self) /\ UNCHANGED vars))
    /\ (WF_vars(Finish) \/ []<><<Next>>_vars)

Spec == Init /\ [][(~last.ended /\ Next) \/ Stopped \/ Finish]_vars /\ Fairness

\* l0
l0 ==
    /\ (n1[1] = FALSE ~> (v2 # none => v2 # none))
    /\ (n1[2] = FALSE ~> (v2 # none => v2 # none))

\* l1
l1 ==
    /\ (n1[1] = FALSE ~> v1 # 1)
    /\ (n1[2] = FALSE ~> v1 # 1)

\* l2
l2 == [](<>((\E e \in Elems(last.events): e.kind = "step" /\ e.name = "H" /\ e.actor = none) => v1 = v1))
=========================================================

---- mixed_c23.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY l0
PROPERTY l1
PROPERTY l2
