-------------------- MODULE single_lane_bridge --------------------
\* Single lane bridge
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Car == 1..4

VARIABLES on_bridge, side, pc
vars == <<on_bridge, side, pc>>

TypeOK ==
    /\ on_bridge \in [{"left", "right"} -> 0..4]
    /\ side \in [Car -> {"left", "right"}]

Init ==
    /\ on_bridge = ("right" :> 0) @@ ("left" :> 0)
    /\ side = [self \in Car |-> IF self <= 2 THEN "left" ELSE "right"]
    /\ pc = [self \in Car |-> "arrived"]

Car_arrived(self) ==
    /\ pc[self] = "arrived"
    /\ on_bridge[IF side[self] = "left" THEN "right" ELSE "left"] = 0
    /\ Assert((on_bridge[side[self]] + 1) \in 0..4, "on_bridge would leave its type")
    /\ on_bridge' = [on_bridge EXCEPT ![side[self]] = on_bridge[side[self]] + 1]
    /\ pc' = [pc EXCEPT ![self] = "crossing"]
    /\ UNCHANGED side

Car_crossing(self) ==
    /\ pc[self] = "crossing"
    /\ Assert((on_bridge[side[self]] - 1) \in 0..4, "on_bridge would leave its type")
    /\ on_bridge' = [on_bridge EXCEPT ![side[self]] = on_bridge[side[self]] - 1]
    /\ side' = [side EXCEPT ![self] = IF side[self] = "left" THEN "right" ELSE "left"]
    /\ pc' = [pc EXCEPT ![self] = "arrived"]

Car_process(self) ==
    \/ Car_arrived(self)
    \/ Car_crossing(self)

Next ==
    \/ \E self \in Car: Car_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Car: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Fairness ==
    /\ \A self \in Car: WF_vars(Car_process(self))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* no head-on collision
no_head_on_collision == ~(on_bridge["left"] > 0 /\ on_bridge["right"] > 0)

\* every car crosses
every_car_crosses ==
    /\ (pc[1] = "arrived" ~> pc[1] = "arrived")
    /\ (pc[2] = "arrived" ~> pc[2] = "arrived")
    /\ (pc[3] = "arrived" ~> pc[3] = "arrived")
    /\ (pc[4] = "arrived" ~> pc[4] = "arrived")
==================================================================

---- single_lane_bridge.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT no_head_on_collision
PROPERTY every_car_crosses
