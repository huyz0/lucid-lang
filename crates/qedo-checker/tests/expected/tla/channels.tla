-------------------- MODULE channels --------------------
\* Channels
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Client == 1..2

VARIABLES got, pc, served, requests, replies
vars == <<got, pc, served, requests, replies>>

TypeOK ==
    /\ got \in [Client -> (0..2) \cup {none}]
    /\ served \in 0..2
    /\ Len(requests) <= 2 /\ requests \in Seq([type: {"Ping"}, n: 0..2] \cup [type: {"Pong"}, n: 0..2] \cup [type: {"Noise"}])
    /\ \A c \in Client: Len(replies[c]) <= 1 /\ replies[c] \in Seq([type: {"Ping"}, n: 0..2] \cup [type: {"Pong"}, n: 0..2] \cup [type: {"Noise"}])

Init ==
    /\ got = [self \in Client |-> none]
    /\ pc = [self \in Client |-> "start"]
    /\ served = 0
    /\ requests = <<>>
    /\ replies = [self \in Client |-> <<>>]

Client_start(self) ==
    /\ pc[self] = "start"
    /\ Len(requests) < 2
    /\ pc' = [pc EXCEPT ![self] = "wait"]
    /\ requests' = Append(requests, [type |-> "Ping", n |-> self])
    /\ UNCHANGED <<got, served, replies>>

Client_wait(self) ==
    /\ pc[self] = "wait"
    /\ replies[self] # <<>>
    /\ LET msg == Head(replies[self])
       IN  /\ msg.type = "Pong"
           /\ got' = [got EXCEPT ![self] = msg.n]
           /\ pc' = [pc EXCEPT ![self] = "Done"]
           /\ replies' = [replies EXCEPT ![self] = Tail(replies[self])]
           /\ UNCHANGED <<served, requests>>

Client_process(self) ==
    \/ Client_start(self)
    \/ Client_wait(self)

On_Ping ==
    /\ requests # <<>>
    /\ LET msg == Head(requests)
       IN  /\ msg.type = "Ping"
           /\ LET to == (IF msg.n \in Client THEN msg.n ELSE Assert(FALSE, "there is no such copy of Client"))
              IN  /\ Len(replies[to]) < 1
                  /\ served' = served + 1
                  /\ requests' = Tail(requests)
                  /\ replies' = [replies EXCEPT ![to] = Append(replies[to], [type |-> "Pong", n |-> msg.n])]
                  /\ UNCHANGED <<got, pc>>

Next ==
    \/ \E self \in Client: Client_process(self)
    \/ On_Ping

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Client: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Fairness ==
    /\ \A self \in Client: WF_vars(Client_process(self))
    /\ WF_vars(On_Ping)

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* every client gets its own reply
every_client_gets_its_own_reply == \A c \in Client: got[c] = none \/ got[c] = c

\* all served
all_served == <>(served = 2)

\* replies arrive
replies_arrive ==
    /\ <>(got[1] # none)
    /\ <>(got[2] # none)
========================================================

---- channels.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT every_client_gets_its_own_reply
PROPERTY all_served
PROPERTY replies_arrive
