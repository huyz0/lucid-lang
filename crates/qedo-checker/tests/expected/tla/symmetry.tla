-------------------- MODULE symmetry --------------------
\* Symmetry
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Client == 1..3

VARIABLES holder, inside, served, arrivals, visits, granted_to, pc, requests, grants
vars == <<holder, inside, served, arrivals, visits, granted_to, pc, requests, grants>>

TypeOK ==
    /\ holder \in Client \cup {none}
    /\ inside \in SUBSET Client
    /\ served \in 0..3
    /\ Len(arrivals) <= 2 /\ arrivals \in Seq(Client)
    /\ visits \in [Client -> 0..2]
    /\ granted_to \in [Client -> Client \cup {none}]
    /\ BagCardinality(requests) <= 3 /\ \A m \in DOMAIN requests: m \in [type: {"Want"}, from: Client] \cup [type: {"Grant"}, to: Client]
    /\ \A c \in Client: Len(grants[c]) <= 1 /\ grants[c] \in Seq([type: {"Want"}, from: Client] \cup [type: {"Grant"}, to: Client])

Init ==
    /\ holder = none
    /\ inside = {}
    /\ served = 0
    /\ arrivals = <<>>
    /\ visits = [self \in Client |-> 0]
    /\ granted_to = [self \in Client |-> none]
    /\ pc = [self \in Client |-> "leave"]
    /\ requests = EmptyBag
    /\ grants = [self \in Client |-> <<>>]

Client_leave(self) ==
    /\ pc[self] = "leave"
    /\ BagCardinality(requests) < 3
    /\ pc' = [pc EXCEPT ![self] = "asked"]
    /\ requests' = requests (+) SetToBag({[type |-> "Want", from |-> self]})
    /\ UNCHANGED <<holder, inside, served, arrivals, visits, granted_to, grants>>

Client_asked(self) ==
    /\ pc[self] = "asked"
    /\ grants[self] # <<>>
    /\ LET msg == Head(grants[self])
       IN  /\ msg.type = "Grant"
           /\ Assert(Len((IF Len(arrivals) < 2 THEN Append(arrivals, self) ELSE <<self>>)) <= 2 /\ (IF Len(arrivals) < 2 THEN Append(arrivals, self) ELSE <<self>>) \in Seq(Client), "arrivals would leave its type")
           /\ inside' = inside \cup {msg.to}
           /\ arrivals' = (IF Len(arrivals) < 2 THEN Append(arrivals, self) ELSE <<self>>)
           /\ granted_to' = [granted_to EXCEPT ![self] = msg.to]
           /\ pc' = [pc EXCEPT ![self] = "enter"]
           /\ grants' = [grants EXCEPT ![self] = Tail(grants[self])]
           /\ UNCHANGED <<holder, served, visits, requests>>

Client_enter(self) ==
    /\ pc[self] = "enter"
    /\ holder' = none
    /\ inside' = inside \ {self}
    /\ visits' = [visits EXCEPT ![self] = (visits[self] + 1) % 2]
    /\ pc' = [pc EXCEPT ![self] = "leave"]
    /\ UNCHANGED <<served, arrivals, granted_to, requests, grants>>

Client_process(self) ==
    \/ Client_leave(self)
    \/ Client_asked(self)
    \/ Client_enter(self)

On_Want ==
    /\ \E msg \in BagToSet(requests):
         /\ msg.type = "Want"
         /\ holder = none
         /\ Len(grants[msg.from]) < 1
         /\ holder' = msg.from
         /\ served' = (served + 1) % 3
         /\ requests' = requests (-) SetToBag({msg})
         /\ grants' = [grants EXCEPT ![msg.from] = Append(grants[msg.from], [type |-> "Grant", to |-> msg.from])]
         /\ UNCHANGED <<inside, arrivals, visits, granted_to, pc>>

Next ==
    \/ \E self \in Client: Client_process(self)
    \/ On_Want

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Client: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* one inside
one_inside == Cardinality(inside) <= 1

\* the holder is inside or leaving
the_holder_is_inside_or_leaving == \A c \in Client: c \in inside => holder = c

\* two visits
\* Possible if TLC finds this violated.
two_visits == ~(\E c \in Client: visits[c] = 1)

\* Left out: "anyone can get in": TLA+ cannot say that something stays possible.
========================================================

---- symmetry.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT one_inside
INVARIANT the_holder_is_inside_or_leaving

---- symmetry_two_visits.cfg: two visits
SPECIFICATION Spec
CONSTANT none = none
INVARIANT two_visits

---- left out: anyone can get in: TLA+ cannot say that something stays possible
