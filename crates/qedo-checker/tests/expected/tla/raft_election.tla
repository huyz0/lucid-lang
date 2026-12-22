-------------------- MODULE raft_election --------------------
\* Raft leader election
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Server == 1..2

VARIABLES term, role, voted_for, votes, election, crashed, inbox
vars == <<term, role, voted_for, votes, election, crashed, inbox>>

TypeOK ==
    /\ term \in [Server -> 0..3]
    /\ role \in [Server -> {"follower", "candidate", "leader"}]
    /\ voted_for \in [Server -> (1..2) \cup {none}]
    /\ votes \in [Server -> SUBSET (1..2)]
    /\ election \in [Server -> (0..2) \cup {none}]
    /\ crashed \in [Server -> BOOLEAN]
    /\ \A c \in Server: BagCardinality(inbox[c]) <= 2 /\ \A m \in DOMAIN inbox[c]: m \in [type: {"RequestVote"}, term: 1..3, from: 1..2] \cup [type: {"Vote"}, term: 1..3, from: 1..2, granted: BOOLEAN]

Init ==
    /\ term = [self \in Server |-> 0]
    /\ role = [self \in Server |-> "follower"]
    /\ voted_for = [self \in Server |-> none]
    /\ votes = [self \in Server |-> {}]
    /\ election = [self \in Server |-> none]
    /\ crashed = [self \in Server |-> FALSE]
    /\ inbox = [self \in Server |-> EmptyBag]

Timeout(self) ==
    /\ ~crashed[self]
    /\ role[self] # "leader" /\ term[self] < 3
    /\ Assert((term[self] + 1) \in 0..3, "term would leave its type")
    /\ (1 # self => Assert([type |-> "RequestVote", term |-> term[self] + 1, from |-> self] \in [type: {"RequestVote"}, term: 1..3, from: 1..2] \cup [type: {"Vote"}, term: 1..3, from: 1..2, granted: BOOLEAN], "a message would leave its type"))
    /\ (1 # self => BagCardinality(inbox[1]) < 2)
    /\ (2 # self => Assert([type |-> "RequestVote", term |-> term[self] + 1, from |-> self] \in [type: {"RequestVote"}, term: 1..3, from: 1..2] \cup [type: {"Vote"}, term: 1..3, from: 1..2, granted: BOOLEAN], "a message would leave its type"))
    /\ (2 # self => BagCardinality(inbox[2]) < 2)
    /\ term' = [term EXCEPT ![self] = term[self] + 1]
    /\ role' = [role EXCEPT ![self] = "candidate"]
    /\ voted_for' = [voted_for EXCEPT ![self] = self]
    /\ votes' = [votes EXCEPT ![self] = {self}]
    /\ inbox' = [inbox EXCEPT ![1] = IF 1 # self THEN inbox[1] (+) SetToBag({[type |-> "RequestVote", term |-> term[self] + 1, from |-> self]}) ELSE inbox[1], ![2] = IF 2 # self THEN inbox[2] (+) SetToBag({[type |-> "RequestVote", term |-> term[self] + 1, from |-> self]}) ELSE inbox[2]]
    /\ UNCHANGED <<election, crashed>>

On_RequestVote(self) ==
    /\ ~crashed[self]
    /\ \E msg \in BagToSet(inbox[self]):
         /\ msg.type = "RequestVote"
         /\ LET grant == msg.term = (IF msg.term > term[self] THEN msg.term ELSE term[self]) /\ ((IF msg.term > term[self] THEN none ELSE voted_for[self]) = none \/ (IF msg.term > term[self] THEN none ELSE voted_for[self]) = msg.from)
                new_inbox == [inbox EXCEPT ![self] = inbox[self] (-) SetToBag({msg})][msg.from] (+) SetToBag({[type |-> "Vote", term |-> msg.term, from |-> self, granted |-> grant]})
            IN  /\ BagCardinality([inbox EXCEPT ![self] = inbox[self] (-) SetToBag({msg})][msg.from]) < 2
                /\ term' = [term EXCEPT ![self] = IF msg.term > term[self] THEN msg.term ELSE term[self]]
                /\ role' = [role EXCEPT ![self] = IF msg.term > term[self] THEN "follower" ELSE role[self]]
                /\ voted_for' = [voted_for EXCEPT ![self] = IF grant THEN msg.from ELSE IF msg.term > term[self] THEN none ELSE voted_for[self]]
                /\ inbox' = [inbox EXCEPT ![self] = inbox[self] (-) SetToBag({msg}), ![msg.from] = new_inbox]
                /\ UNCHANGED <<votes, election, crashed>>

On_Vote(self) ==
    /\ ~crashed[self]
    /\ \E msg \in BagToSet(inbox[self]):
         /\ msg.type = "Vote"
         /\ LET test == msg.term = term[self] /\ role[self] = "candidate" /\ msg.granted
                test_1 == 2 * Cardinality(votes[self] \cup {msg.from}) > 2
            IN  /\ role' = [role EXCEPT ![self] = IF test THEN IF test_1 THEN "leader" ELSE role[self] ELSE role[self]]
                /\ votes' = [votes EXCEPT ![self] = IF test THEN votes[self] \cup {msg.from} ELSE votes[self]]
                /\ inbox' = [inbox EXCEPT ![self] = inbox[self] (-) SetToBag({msg})]
                /\ UNCHANGED <<term, voted_for, election, crashed>>

Crash(self) ==
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<term, role, voted_for, votes, election, inbox>>

Restart(self) ==
    /\ crashed[self]
    /\ role' = [role EXCEPT ![self] = "follower"]
    /\ votes' = [votes EXCEPT ![self] = {}]
    /\ election' = [election EXCEPT ![self] = none]
    /\ crashed' = [crashed EXCEPT ![self] = FALSE]
    /\ UNCHANGED <<term, voted_for, inbox>>

Duplicate(self) ==
    /\ BagCardinality(inbox[self]) < 2
    /\ \E msg \in BagToSet(inbox[self]):
         /\ inbox' = [inbox EXCEPT ![self] = inbox[self] (+) SetToBag({msg})]
         /\ UNCHANGED <<term, role, voted_for, votes, election, crashed>>

Tick ==
    /\ (\E c \in Server: (election[c] # none /\ election[c] > 0))
    /\ election' = [c \in Server |-> IF (election[c] # none /\ election[c] > 0) THEN election[c] - 1 ELSE election[c]]
    /\ UNCHANGED <<term, role, voted_for, votes, crashed, inbox>>

Next ==
    \/ \E self \in Server: Timeout(self)
    \/ \E self \in Server: On_RequestVote(self)
    \/ \E self \in Server: On_Vote(self)
    \/ \E self \in Server: Crash(self)
    \/ \E self \in Server: Restart(self)
    \/ \E self \in Server: Duplicate(self)
    \/ Tick

Spec == Init /\ [][Next]_vars

\* one leader per term
one_leader_per_term ==
    /\ ~(role[1] = "leader" /\ role[2] = "leader" /\ term[1] = term[2])
    /\ ~(role[2] = "leader" /\ role[1] = "leader" /\ term[2] = term[1])

\* a leader can be elected
\* Possible if TLC finds this violated.
a_leader_can_be_elected == TypeOK => ~(\E s \in Server: role[s] = "leader")

\* Left out: "can always elect again": TLA+ cannot say that something stays possible.
=============================================================

---- raft_election.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT one_leader_per_term

---- raft_election_a_leader_can_be_elected.cfg: a leader can be elected
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_leader_can_be_elected

---- left out: can always elect again: TLA+ cannot say that something stays possible
