-------------------- MODULE mixed_24 --------------------
\* Random 24
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Actor1 == {1}

VARIABLES v4, v5, w6, pc, crashed
vars == <<v4, v5, w6, pc, crashed>>

def7 == v5 % 2

TypeOK ==
    /\ v4 \in [{"red", "green", "blue"} -> -1..0]
    /\ v5 \in Int
    /\ w6 \in [Actor1 -> {"red", "green", "blue"}]
    /\ crashed \in [Actor1 -> BOOLEAN]

Init ==
    /\ v4 = ("blue" :> 0) @@ ("green" :> 0) @@ ("red" :> 0)
    /\ v5 = 0
    /\ w6 = [self \in Actor1 |-> "red"]
    /\ pc = [self \in Actor1 |-> "start"]
    /\ crashed = [self \in Actor1 |-> FALSE]

Act8 ==
    /\ Cardinality(DOMAIN v4) <= v4["blue"]
    /\ Assert([v4 EXCEPT ![w6[1]] = v4["green"]] = ("blue" :> 0) @@ ("green" :> 0) @@ ("red" :> 0) /\ v5 >= def7, "checked")
    /\ LET all == {x10 \in {"red", "green", "blue"}: def7 >= v5}
           new_v4 == [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"], !["green"] = IF "green" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"]]["green"], !["blue"] = IF "blue" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"], !["green"] = IF "green" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"]]["green"]]["blue"]]
           new_v4_1 == [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"], !["green"] = IF "green" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"]]["green"], !["blue"] = IF "blue" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"], !["green"] = IF "green" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"], !["red"] = IF "red" \in all THEN Min({Max({def7, -1}), 0}) ELSE [v4 EXCEPT ![w6[1]] = v4["green"]]["red"]]["green"]]["blue"]]
       IN  /\ v4' = new_v4_1
           /\ UNCHANGED <<v5, w6, pc, crashed>>

Act11 ==
    /\ (2 # v4["blue"] => v4["red"] > -1)
    /\ IF (v5 + 1) \in -4..4
       THEN /\ Assert(v4["red"] + ((v5 + 1) % 2) >= (v5 + 1) % 2, "checked")
            /\ v5' = v5 + 1
            /\ UNCHANGED <<v4, w6, pc, crashed>>
       ELSE UNCHANGED vars

Act12 ==
    /\ (v4["red"] = -1 \/ 3 < v5) = TRUE
    /\ LET test == \E x13 \in {"red", "green", "blue"}: def7 = -1
           l14 == Min({Max({v4["green"], -1}), 0})
           test_1 == v4 # ("blue" :> 0) @@ ("green" :> 0) @@ ("red" :> -1)
           all == {x16 \in {TRUE, FALSE}: def7 # -1}
           l17 == v5 < 1
           l17_1 == v5 < 1
       IN  /\ v4' = (IF test THEN v4 ELSE IF test_1 THEN v4 ELSE [k18 \in {"red", "green", "blue"} |-> Min({Max({-1, -1}), 0})])
           /\ UNCHANGED <<v5, w6, pc, crashed>>

Actor1_start(self) ==
    /\ ~crashed[self]
    /\ pc[self] = "start"
    /\ \E p21 \in (-1)..0:
         /\ pc' = [pc EXCEPT ![self] = "s22"]
         /\ UNCHANGED <<v4, v5, w6, crashed>>

Actor1_s22(self) ==
    /\ ~crashed[self]
    /\ pc[self] = "s22"
    /\ v4' = [k23 \in {"red", "green", "blue"} |-> Min({Max({self, -1}), 0})]
    /\ pc' = [pc EXCEPT ![self] = "s24"]
    /\ UNCHANGED <<v5, w6, crashed>>

Actor1_s24(self) ==
    /\ ~crashed[self]
    /\ pc[self] = "s24"
    /\ ~(v4 # ("blue" :> -1) @@ ("green" :> 0) @@ ("red" :> -1))
    /\ v5' = def7 - self
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ UNCHANGED <<v4, w6, crashed>>

Actor1_process(self) ==
    \/ Actor1_start(self)
    \/ Actor1_s22(self)
    \/ Actor1_s24(self)

Act25(self) ==
    /\ ~crashed[self]
    /\ v4 = ("blue" :> 0) @@ ("green" :> 0) @@ ("red" :> -1)
    /\ w6' = [w6 EXCEPT ![self] = "green"]
    /\ UNCHANGED <<v4, v5, pc, crashed>>

Crash(self) ==
    /\ ~crashed[self]
    /\ crashed' = [crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<v4, v5, w6, pc>>

Next ==
    \/ Act8
    \/ Act11
    \/ Act12
    \/ \E self \in Actor1: Actor1_process(self)
    \/ \E self \in Actor1: Act25(self)
    \/ \E self \in Actor1: Crash(self)

\* A run may stop where none of these is possible.
FairStep ==
    \/ Act8
    \/ Act12
    \/ (\E self \in Actor1: Actor1_process(self))
    \/ (\E self \in Actor1: Act25(self))

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Actor1: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Act8 /\ ~ENABLED (Act8 /\ UNCHANGED vars))
    /\ WF_vars(Act12 /\ ~ENABLED (Act12 /\ UNCHANGED vars))
    /\ \A self \in Actor1: WF_vars(Actor1_process(self))
    /\ \A self \in Actor1: WF_vars(Act25(self) /\ ~ENABLED (Act25(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* live
live == ~(<>(pc[1] = "Done" /\ v5 # 2)) \/ [](pc[1] = "Done" \/ pc[1] = "s24")

ProgressStep ==
    \/ \E self \in Actor1: Actor1_s22(self)

\* progress: no cycle without a progress step
progress_no_cycle_without_a_progress_step == []<><<ProgressStep>>_vars \/ (<>[][FALSE]_vars /\ <>[](~ENABLED FairStep))
========================================================

---- mixed_24.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY live
PROPERTY progress_no_cycle_without_a_progress_step
