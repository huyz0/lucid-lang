-------------------- MODULE chang_roberts --------------------
\* Chang-Roberts
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Node == 1..4

VARIABLES initiated, leader, inbox
vars == <<initiated, leader, inbox>>

succ(n) == (n % 4) + 1

TypeOK ==
    /\ initiated \in [Node -> BOOLEAN]
    /\ leader \in [Node -> (1..4) \cup {none}]
    /\ \A c \in Node: Len(inbox[c]) <= 4 /\ inbox[c] \in Seq([type: {"Elect"}, id: 1..4] \cup [type: {"Leader"}, id: 1..4])

Init ==
    /\ initiated = [self \in Node |-> FALSE]
    /\ leader = [self \in Node |-> none]
    /\ inbox = [self \in Node |-> <<>>]

Initiate(self) ==
    /\ ~initiated[self]
    /\ Len(inbox[succ(self)]) < 4
    /\ initiated' = [initiated EXCEPT ![self] = TRUE]
    /\ inbox' = [inbox EXCEPT ![succ(self)] = Append(inbox[succ(self)], [type |-> "Elect", id |-> self])]
    /\ UNCHANGED leader

On_Elect(self) ==
    /\ inbox[self] # <<>>
    /\ LET msg == Head(inbox[self])
       IN  /\ msg.type = "Elect"
           /\ LET new_inbox == IF msg.id > self THEN [inbox EXCEPT ![self] = Tail(inbox[self]), ![succ(self)] = Append([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)], [type |-> "Elect", id |-> msg.id])] ELSE IF msg.id = self THEN [inbox EXCEPT ![self] = Tail(inbox[self]), ![succ(self)] = Append([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)], [type |-> "Leader", id |-> self])] ELSE [inbox EXCEPT ![self] = Tail(inbox[self])]
                  new_inbox_1 == IF msg.id > self THEN [inbox EXCEPT ![self] = Tail(inbox[self]), ![succ(self)] = Append([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)], [type |-> "Elect", id |-> msg.id])] ELSE IF msg.id = self THEN [inbox EXCEPT ![self] = Tail(inbox[self]), ![succ(self)] = Append([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)], [type |-> "Leader", id |-> self])] ELSE [inbox EXCEPT ![self] = Tail(inbox[self])]
              IN  /\ (msg.id > self => Len([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)]) < 4)
                  /\ (~(msg.id > self) => (msg.id = self => Len([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)]) < 4))
                  /\ leader' = [leader EXCEPT ![self] = IF msg.id > self THEN leader[self] ELSE IF msg.id = self THEN self ELSE leader[self]]
                  /\ inbox' = new_inbox_1
                  /\ UNCHANGED initiated

On_Leader(self) ==
    /\ inbox[self] # <<>>
    /\ LET msg == Head(inbox[self])
       IN  /\ msg.type = "Leader"
           /\ (leader[self] = none => Len([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)]) < 4)
           /\ leader' = [leader EXCEPT ![self] = IF leader[self] = none THEN msg.id ELSE leader[self]]
           /\ inbox' = (IF leader[self] = none THEN [inbox EXCEPT ![self] = Tail(inbox[self]), ![succ(self)] = Append([inbox EXCEPT ![self] = Tail(inbox[self])][succ(self)], [type |-> "Leader", id |-> msg.id])] ELSE [inbox EXCEPT ![self] = Tail(inbox[self])])
           /\ UNCHANGED initiated

Next ==
    \/ \E self \in Node: Initiate(self)
    \/ \E self \in Node: On_Elect(self)
    \/ \E self \in Node: On_Leader(self)

\* The run may stop here, so this is no deadlock.
Ended == \A x \in Node: leader[x] = 4
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in Node: WF_vars(Initiate(self) /\ ~ENABLED (Initiate(self) /\ UNCHANGED vars))
    /\ \A self \in Node: WF_vars(On_Elect(self) /\ ~ENABLED (On_Elect(self) /\ UNCHANGED vars))
    /\ \A self \in Node: WF_vars(On_Leader(self) /\ ~ENABLED (On_Leader(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* one leader
one_leader ==
    /\ ((leader[1] # none /\ leader[1] # none) => leader[1] = leader[1])
    /\ ((leader[1] # none /\ leader[2] # none) => leader[1] = leader[2])
    /\ ((leader[1] # none /\ leader[3] # none) => leader[1] = leader[3])
    /\ ((leader[1] # none /\ leader[4] # none) => leader[1] = leader[4])
    /\ ((leader[2] # none /\ leader[1] # none) => leader[2] = leader[1])
    /\ ((leader[2] # none /\ leader[2] # none) => leader[2] = leader[2])
    /\ ((leader[2] # none /\ leader[3] # none) => leader[2] = leader[3])
    /\ ((leader[2] # none /\ leader[4] # none) => leader[2] = leader[4])
    /\ ((leader[3] # none /\ leader[1] # none) => leader[3] = leader[1])
    /\ ((leader[3] # none /\ leader[2] # none) => leader[3] = leader[2])
    /\ ((leader[3] # none /\ leader[3] # none) => leader[3] = leader[3])
    /\ ((leader[3] # none /\ leader[4] # none) => leader[3] = leader[4])
    /\ ((leader[4] # none /\ leader[1] # none) => leader[4] = leader[1])
    /\ ((leader[4] # none /\ leader[2] # none) => leader[4] = leader[2])
    /\ ((leader[4] # none /\ leader[3] # none) => leader[4] = leader[3])
    /\ ((leader[4] # none /\ leader[4] # none) => leader[4] = leader[4])

\* the largest id wins
the_largest_id_wins == \A n \in Node: leader[n] = none \/ leader[n] = 4

\* everyone learns the leader
everyone_learns_the_leader == <>((\A n \in Node: leader[n] = 4) = TRUE)
=============================================================

---- chang_roberts.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT one_leader
INVARIANT the_largest_id_wins
PROPERTY everyone_learns_the_leader
