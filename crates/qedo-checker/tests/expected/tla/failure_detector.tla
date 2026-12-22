-------------------- MODULE failure_detector --------------------
\* Failure detector
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Node == 1..2

VARIABLES answered, crashed, alive, suspected, round, pc, to_node, to_detector
vars == <<answered, crashed, alive, suspected, round, pc, to_node, to_detector>>

TypeOK ==
    /\ answered \in [Node -> 0..1]
    /\ crashed \in [Node -> BOOLEAN]
    /\ alive \in SUBSET (1..2)
    /\ suspected \in SUBSET (1..2)
    /\ round \in (0..3) \cup {none}
    /\ \A c \in Node: Len(to_node[c]) <= 1 /\ to_node[c] \in Seq([type: {"Ping"}, from: 1..2] \cup [type: {"Pong"}, from: 1..2])
    /\ BagCardinality(to_detector) <= 2 /\ \A m \in DOMAIN to_detector: m \in [type: {"Ping"}, from: 1..2] \cup [type: {"Pong"}, from: 1..2]

Init ==
    /\ answered = [self \in Node |-> 0]
    /\ crashed = [self \in Node |-> FALSE]
    /\ alive = {}
    /\ suspected = {}
    /\ round = none
    /\ pc = "next_round"
    /\ to_node = [self \in Node |-> <<>>]
    /\ to_detector = EmptyBag

On_Ping(self) ==
    /\ ~crashed[self]
    /\ to_node[self] # <<>>
    /\ LET msg == Head(to_node[self])
       IN  /\ msg.type = "Ping"
           /\ BagCardinality(to_detector) < 2
           /\ answered' = [answered EXCEPT ![self] = 1]
           /\ to_node' = [to_node EXCEPT ![self] = Tail(to_node[self])]
           /\ to_detector' = to_detector (+) SetToBag({[type |-> "Pong", from |-> self]})
           /\ UNCHANGED <<crashed, alive, suspected, round, pc>>

Crash(self) ==
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<answered, alive, suspected, round, pc, to_node, to_detector>>

Restart(self) ==
    /\ crashed[self]
    /\ answered' = [answered EXCEPT ![self] = 0]
    /\ crashed' = [crashed EXCEPT ![self] = FALSE]
    /\ UNCHANGED <<alive, suspected, round, pc, to_node, to_detector>>

Detector_next_round ==
    /\ pc = "next_round"
    /\ (\A q \in Node: Len(to_node[q]) < 1)
    /\ alive' = {}
    /\ round' = 3
    /\ pc' = "collect"
    /\ to_node' = [q \in Node |-> Append(to_node[q], [type |-> "Ping", from |-> 1])]
    /\ UNCHANGED <<answered, crashed, suspected, to_detector>>

Detector_collect ==
    /\ pc = "collect"
    /\ round = 0
    /\ suspected' = {n \in 1..2: n \notin alive}
    /\ pc' = "report"
    /\ UNCHANGED <<answered, crashed, alive, round, to_node, to_detector>>

Detector_report ==
    /\ pc = "report"
    /\ round' = none
    /\ pc' = "next_round"
    /\ UNCHANGED <<answered, crashed, alive, suspected, to_node, to_detector>>

Detector_process ==
    \/ Detector_next_round
    \/ Detector_collect
    \/ Detector_report

On_Pong ==
    /\ \E msg \in BagToSet(to_detector):
         /\ msg.type = "Pong"
         /\ alive' = (IF pc = "collect" THEN alive \cup {msg.from} ELSE alive)
         /\ to_detector' = to_detector (-) SetToBag({msg})
         /\ UNCHANGED <<answered, crashed, suspected, round, pc, to_node>>

Lose(self) ==
    /\ \E i \in DOMAIN to_node[self]:
         /\ \A j \in 1..(i - 1): to_node[self][j] # to_node[self][i]
         /\ to_node' = [to_node EXCEPT ![self] = SubSeq(to_node[self], 1, i - 1) \o SubSeq(to_node[self], i + 1, Len(to_node[self]))]
         /\ UNCHANGED <<answered, crashed, alive, suspected, round, pc, to_detector>>

Tick ==
    /\ (round # none /\ round > 0)
    /\ round' = (IF (round # none /\ round > 0) THEN round - 1 ELSE round)
    /\ UNCHANGED <<answered, crashed, alive, suspected, pc, to_node, to_detector>>

Next ==
    \/ \E self \in Node: On_Ping(self)
    \/ \E self \in Node: Crash(self)
    \/ \E self \in Node: Restart(self)
    \/ Detector_process
    \/ On_Pong
    \/ \E self \in Node: Lose(self)
    \/ Tick

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* suspects are exactly the silent nodes
suspects_are_exactly_the_silent_nodes == pc = "report" => suspected = {n \in 1..2: n \notin alive}

\* a crash is noticed
\* Possible if TLC finds this violated.
a_crash_is_noticed == TypeOK => ~(suspected # {})
================================================================

---- failure_detector.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT suspects_are_exactly_the_silent_nodes

---- failure_detector_a_crash_is_noticed.cfg: a crash is noticed
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_crash_is_noticed
