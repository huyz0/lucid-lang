-------------------- MODULE liveness --------------------
\* Liveness
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES light, cars
vars == <<light, cars>>

TypeOK ==
    /\ light \in {"red", "yellow", "green"}
    /\ cars \in 0..2

Init ==
    /\ light = "red"
    /\ cars = 0

Next_2 ==
    /\ light' = (IF light = "red" THEN "green" ELSE IF light = "green" THEN "yellow" ELSE IF light = "yellow" THEN "red" ELSE light)
    /\ UNCHANGED cars

Arrive ==
    /\ cars < 2
    /\ cars' = cars + 1
    /\ UNCHANGED light

Leave ==
    /\ cars > 0 /\ light = "green"
    /\ cars' = cars - 1
    /\ UNCHANGED light

Next ==
    \/ Next_2
    \/ Arrive
    \/ Leave

\* A run may stop where none of these is possible.
FairStep ==
    \/ Next_2
    \/ Leave

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Next_2 /\ ~ENABLED (Next_2 /\ UNCHANGED vars))
    /\ WF_vars(Leave)

Spec == Init /\ [][Next]_vars /\ Fairness

\* keeps cycling
keeps_cycling == [](<>(light = "green"))

\* cars leave
cars_leave == cars > 0 ~> cars = 0

\* settles
settles == <>([](cars = 0))

\* never stuck at red
never_stuck_at_red == ~(<>([](light = "red")))

\* always yellow
always_yellow == <>(light = "yellow" /\ (light # "yellow" ~> light = "yellow"))

\* cars clear and lights cycle
cars_clear_and_lights_cycle == [](<>(cars = 0)) /\ [](<>(light = "green"))

\* lights cycle and cars pile up
lights_cycle_and_cars_pile_up == [](<>(light = "green")) /\ <>([](cars = 2))

\* green comes and cars never pile up
green_comes_and_cars_never_pile_up == <>(light = "green" /\ ~(<>(cars = 2)))

\* trivially
trivially == [](<>(TRUE /\ vars = vars))

\* Left out: "green then yellow": TLA+ has no `next`.

\* Left out: "red until green": TLA+ has no `until`.

\* Left out: "next is green": TLA+ has no `next`.
========================================================

---- liveness.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY keeps_cycling
PROPERTY cars_leave
PROPERTY settles
PROPERTY never_stuck_at_red
PROPERTY always_yellow
PROPERTY cars_clear_and_lights_cycle
PROPERTY lights_cycle_and_cars_pile_up
PROPERTY green_comes_and_cars_never_pile_up
PROPERTY trivially

---- left out: green then yellow: TLA+ has no `next`

---- left out: red until green: TLA+ has no `until`

---- left out: next is green: TLA+ has no `next`
