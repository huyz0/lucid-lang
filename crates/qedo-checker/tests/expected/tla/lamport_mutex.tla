-------------------- MODULE lamport_mutex --------------------
\* Lamport mutex
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Max(S) == CHOOSE m \in S: \A n \in S: m >= n
Proc == 1..3

VARIABLES clock, queue, acks, pc, net
vars == <<clock, queue, acks, pc, net>>

before(a, b) == a[1] < b[1] \/ (a[1] = b[1] /\ a[2] < b[2])

TypeOK ==
    /\ clock \in [Proc -> 0..4]
    /\ queue \in [Proc -> [1..3 -> (0..4) \cup {none}]]
    /\ acks \in [Proc -> SUBSET (1..3)]
    /\ \A c \in Proc: Len(net[c]) <= 6 /\ net[c] \in Seq([type: {"Request"}, clock: 0..4, from: 1..3] \cup [type: {"Ack"}, from: 1..3] \cup [type: {"Release"}, from: 1..3])

Init ==
    /\ clock = [self \in Proc |-> 0]
    /\ queue = [self \in Proc |-> [x \in 1..3 |-> none]]
    /\ acks = [self \in Proc |-> {}]
    /\ pc = [self \in Proc |-> "released"]
    /\ net = [self \in Proc |-> <<>>]

Proc_released(self) ==
    /\ pc[self] = "released"
    /\ (1 # self => Assert((clock[self] + 1) \in 0..4, "clock would leave its type"))
    /\ (1 # self => Len(net[1]) < 6)
    /\ (2 # self => Assert((clock[self] + 1) \in 0..4, "clock would leave its type"))
    /\ (2 # self => Len(net[2]) < 6)
    /\ (3 # self => Assert((clock[self] + 1) \in 0..4, "clock would leave its type"))
    /\ (3 # self => Len(net[3]) < 6)
    /\ Assert((clock[self] + 1) \in 0..4, "clock would leave its type")
    /\ clock' = [clock EXCEPT ![self] = clock[self] + 1]
    /\ queue' = [queue EXCEPT ![self][self] = clock[self] + 1]
    /\ acks' = [acks EXCEPT ![self] = {self}]
    /\ pc' = [pc EXCEPT ![self] = "wait"]
    /\ net' = [net EXCEPT ![1] = IF 1 # self THEN Append(net[1], [type |-> "Request", clock |-> clock[self] + 1, from |-> self]) ELSE net[1], ![2] = IF 2 # self THEN Append(net[2], [type |-> "Request", clock |-> clock[self] + 1, from |-> self]) ELSE net[2], ![3] = IF 3 # self THEN Append(net[3], [type |-> "Request", clock |-> clock[self] + 1, from |-> self]) ELSE net[3]]

Proc_wait(self) ==
    /\ pc[self] = "wait"
    /\ Cardinality(acks[self]) = 3
    /\ (\A j \in 1..3: queue[self][j] = none \/ j = self \/ before(<<queue[self][self], self>>, <<queue[self][j], j>>)) = TRUE
    /\ pc' = [pc EXCEPT ![self] = "critical"]
    /\ UNCHANGED <<clock, queue, acks, net>>

Proc_critical(self) ==
    /\ pc[self] = "critical"
    /\ (1 # self => Len(net[1]) < 6)
    /\ (2 # self => Len(net[2]) < 6)
    /\ (3 # self => Len(net[3]) < 6)
    /\ queue' = [queue EXCEPT ![self][self] = none]
    /\ pc' = [pc EXCEPT ![self] = "released"]
    /\ net' = [net EXCEPT ![1] = IF 1 # self THEN Append(net[1], [type |-> "Release", from |-> self]) ELSE net[1], ![2] = IF 2 # self THEN Append(net[2], [type |-> "Release", from |-> self]) ELSE net[2], ![3] = IF 3 # self THEN Append(net[3], [type |-> "Release", from |-> self]) ELSE net[3]]
    /\ UNCHANGED <<clock, acks>>

Proc_process(self) ==
    \/ Proc_released(self)
    \/ Proc_wait(self)
    \/ Proc_critical(self)

On_Request(self) ==
    /\ net[self] # <<>>
    /\ LET msg == Head(net[self])
       IN  /\ msg.type = "Request"
           /\ Assert((Max({clock[self], msg.clock}) + 1) \in 0..4, "clock would leave its type")
           /\ Len([net EXCEPT ![self] = Tail(net[self])][msg.from]) < 6
           /\ clock' = [clock EXCEPT ![self] = Max({clock[self], msg.clock}) + 1]
           /\ queue' = [queue EXCEPT ![self][msg.from] = msg.clock]
           /\ net' = [net EXCEPT ![self] = Tail(net[self]), ![msg.from] = Append([net EXCEPT ![self] = Tail(net[self])][msg.from], [type |-> "Ack", from |-> self])]
           /\ UNCHANGED <<acks, pc>>

On_Ack(self) ==
    /\ net[self] # <<>>
    /\ LET msg == Head(net[self])
       IN  /\ msg.type = "Ack"
           /\ acks' = [acks EXCEPT ![self] = acks[self] \cup {msg.from}]
           /\ net' = [net EXCEPT ![self] = Tail(net[self])]
           /\ UNCHANGED <<clock, queue, pc>>

On_Release(self) ==
    /\ net[self] # <<>>
    /\ LET msg == Head(net[self])
       IN  /\ msg.type = "Release"
           /\ queue' = [queue EXCEPT ![self][msg.from] = none]
           /\ net' = [net EXCEPT ![self] = Tail(net[self])]
           /\ UNCHANGED <<clock, acks, pc>>

Next ==
    \/ \E self \in Proc: Proc_process(self)
    \/ \E self \in Proc: On_Request(self)
    \/ \E self \in Proc: On_Ack(self)
    \/ \E self \in Proc: On_Release(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Proc: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

Explored == \A x \in Proc: clock[x] < 4

\* mutual exclusion
mutual_exclusion ==
    /\ ~(pc[1] = "critical" /\ pc[2] = "critical")
    /\ ~(pc[1] = "critical" /\ pc[3] = "critical")
    /\ ~(pc[2] = "critical" /\ pc[1] = "critical")
    /\ ~(pc[2] = "critical" /\ pc[3] = "critical")
    /\ ~(pc[3] = "critical" /\ pc[1] = "critical")
    /\ ~(pc[3] = "critical" /\ pc[2] = "critical")
=============================================================

---- lamport_mutex.cfg
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
INVARIANT TypeOK
INVARIANT mutual_exclusion
