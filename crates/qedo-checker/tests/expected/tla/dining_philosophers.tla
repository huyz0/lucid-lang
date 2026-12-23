-------------------- MODULE dining_philosophers --------------------
\* Dining philosophers (ordered forks)
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Phil == 1..5

VARIABLES holder, meals, pc
vars == <<holder, meals, pc>>

right(p) == (p % 5) + 1
left(p) == p
first_fork(p) == IF p = 5 THEN right(p) ELSE left(p)
second_fork(p) == IF p = 5 THEN left(p) ELSE right(p)

TypeOK ==
    /\ holder \in [1..5 -> Phil \cup {none}]
    /\ meals \in [Phil -> 0..3]

Init ==
    /\ holder = [x \in 1..5 |-> none]
    /\ meals = [self \in Phil |-> 0]
    /\ pc = [self \in Phil |-> "think"]

Phil_think(self) ==
    /\ pc[self] = "think"
    /\ holder[first_fork(self)] = none
    /\ holder' = [holder EXCEPT ![first_fork(self)] = self]
    /\ pc' = [pc EXCEPT ![self] = "take_second"]
    /\ UNCHANGED meals

Phil_take_second(self) ==
    /\ pc[self] = "take_second"
    /\ holder[second_fork(self)] = none
    /\ holder' = [holder EXCEPT ![second_fork(self)] = self]
    /\ pc' = [pc EXCEPT ![self] = "eat"]
    /\ UNCHANGED meals

Phil_eat(self) ==
    /\ pc[self] = "eat"
    /\ holder' = [holder EXCEPT ![first_fork(self)] = none, ![second_fork(self)] = none]
    /\ meals' = [meals EXCEPT ![self] = (meals[self] + 1) % 4]
    /\ pc' = [pc EXCEPT ![self] = "think"]

Phil_process(self) ==
    \/ Phil_think(self)
    \/ Phil_take_second(self)
    \/ Phil_eat(self)

Next ==
    \/ \E self \in Phil: Phil_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Phil: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Fairness ==
    /\ \A self \in Phil: SF_vars(Phil_process(self))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* a fork has one holder
a_fork_has_one_holder ==
    /\ ~(pc[1] = "eat" /\ pc[2] = "eat" /\ (left(1) = right(2) \/ right(1) = left(2)))
    /\ ~(pc[1] = "eat" /\ pc[3] = "eat" /\ (left(1) = right(3) \/ right(1) = left(3)))
    /\ ~(pc[1] = "eat" /\ pc[4] = "eat" /\ (left(1) = right(4) \/ right(1) = left(4)))
    /\ ~(pc[1] = "eat" /\ pc[5] = "eat" /\ (left(1) = right(5) \/ right(1) = left(5)))
    /\ ~(pc[2] = "eat" /\ pc[1] = "eat" /\ (left(2) = right(1) \/ right(2) = left(1)))
    /\ ~(pc[2] = "eat" /\ pc[3] = "eat" /\ (left(2) = right(3) \/ right(2) = left(3)))
    /\ ~(pc[2] = "eat" /\ pc[4] = "eat" /\ (left(2) = right(4) \/ right(2) = left(4)))
    /\ ~(pc[2] = "eat" /\ pc[5] = "eat" /\ (left(2) = right(5) \/ right(2) = left(5)))
    /\ ~(pc[3] = "eat" /\ pc[1] = "eat" /\ (left(3) = right(1) \/ right(3) = left(1)))
    /\ ~(pc[3] = "eat" /\ pc[2] = "eat" /\ (left(3) = right(2) \/ right(3) = left(2)))
    /\ ~(pc[3] = "eat" /\ pc[4] = "eat" /\ (left(3) = right(4) \/ right(3) = left(4)))
    /\ ~(pc[3] = "eat" /\ pc[5] = "eat" /\ (left(3) = right(5) \/ right(3) = left(5)))
    /\ ~(pc[4] = "eat" /\ pc[1] = "eat" /\ (left(4) = right(1) \/ right(4) = left(1)))
    /\ ~(pc[4] = "eat" /\ pc[2] = "eat" /\ (left(4) = right(2) \/ right(4) = left(2)))
    /\ ~(pc[4] = "eat" /\ pc[3] = "eat" /\ (left(4) = right(3) \/ right(4) = left(3)))
    /\ ~(pc[4] = "eat" /\ pc[5] = "eat" /\ (left(4) = right(5) \/ right(4) = left(5)))
    /\ ~(pc[5] = "eat" /\ pc[1] = "eat" /\ (left(5) = right(1) \/ right(5) = left(1)))
    /\ ~(pc[5] = "eat" /\ pc[2] = "eat" /\ (left(5) = right(2) \/ right(5) = left(2)))
    /\ ~(pc[5] = "eat" /\ pc[3] = "eat" /\ (left(5) = right(3) \/ right(5) = left(3)))
    /\ ~(pc[5] = "eat" /\ pc[4] = "eat" /\ (left(5) = right(4) \/ right(5) = left(4)))

\* every hungry philosopher eats
every_hungry_philosopher_eats ==
    /\ (pc[1] = "take_second" ~> pc[1] = "eat")
    /\ (pc[2] = "take_second" ~> pc[2] = "eat")
    /\ (pc[3] = "take_second" ~> pc[3] = "eat")
    /\ (pc[4] = "take_second" ~> pc[4] = "eat")
    /\ (pc[5] = "take_second" ~> pc[5] = "eat")

ProgressStep ==
    \/ \E self \in Phil: Phil_eat(self)

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == []<><<ProgressStep>>_vars \/ <>[](~ENABLED Next)

\* Left out: "no deadlock possible": TLA+ cannot say that something stays possible.
===================================================================

---- dining_philosophers.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a_fork_has_one_holder
PROPERTY every_hungry_philosopher_eats
PROPERTY progress_no_cycle_without_a_progress_step

---- left out: no deadlock possible: TLA+ cannot say that something stays possible
