-------------------- MODULE bakery --------------------
\* Bakery
\* Written by `qedo export --tla`.
\* With N = 2.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Max(S) == CHOOSE m \in S: \A n \in S: m >= n
Proc == 1..2

VARIABLES choosing, number, unchecked, pc, loop, k
vars == <<choosing, number, unchecked, pc, loop, k>>

TypeOK ==
    /\ choosing \in [Proc -> BOOLEAN]
    /\ number \in [Proc -> 0..4]
    /\ unchecked \in [Proc -> SUBSET Proc]

Init ==
    /\ choosing = [self \in Proc |-> FALSE]
    /\ number = [self \in Proc |-> 0]
    /\ unchecked = [self \in Proc |-> {}]
    /\ pc = [self \in Proc |-> "start"]
    /\ loop = [self \in Proc |-> none]
    /\ k = [self \in Proc |-> none]

Proc_start(self) ==
    /\ pc[self] = "start"
    /\ choosing' = [choosing EXCEPT ![self] = TRUE]
    /\ pc' = [pc EXCEPT ![self] = "take_ticket"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED <<number, unchecked>>

Proc_take_ticket(self) ==
    /\ pc[self] = "take_ticket"
    /\ Assert((Max({number[q]: q \in Proc}) + 1) \in 0..4, "number would leave its type")
    /\ number' = [number EXCEPT ![self] = Max({number[q]: q \in Proc}) + 1]
    /\ pc' = [pc EXCEPT ![self] = "done_choosing"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED <<choosing, unchecked>>

Proc_done_choosing(self) ==
    /\ pc[self] = "done_choosing"
    /\ choosing' = [choosing EXCEPT ![self] = FALSE]
    /\ unchecked' = [unchecked EXCEPT ![self] = {q \in Proc: q # self}]
    /\ pc' = [pc EXCEPT ![self] = "wait"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED number

Proc_wait(self) ==
    /\ pc[self] = "wait"
    /\ \E q \in unchecked[self]:
         /\ ~choosing[q]
         /\ (number[q] = 0 \/ <<number[self], self>>[1] < <<number[q], q>>[1] \/ (<<number[self], self>>[1] = <<number[q], q>>[1] /\ <<number[self], self>>[2] < <<number[q], q>>[2])) = TRUE
         /\ unchecked' = [unchecked EXCEPT ![self] = unchecked[self] \ {q}]
         /\ pc' = [pc EXCEPT ![self] = "wait 2"]
         /\ loop' = [loop EXCEPT ![self] = <<>>]
         /\ k' = [k EXCEPT ![self] = 1]
         /\ UNCHANGED <<choosing, number>>

Proc_wait_2(self) ==
    /\ pc[self] = "wait 2"
    /\ IF loop[self] = <<>>
       THEN /\ pc' = [pc EXCEPT ![self] = "critical"]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ k' = [k EXCEPT ![self] = none]
            /\ UNCHANGED <<choosing, number, unchecked>>
       ELSE /\ \E q \in unchecked[self]:
                 /\ ~choosing[q]
                 /\ (number[q] = 0 \/ <<number[self], self>>[1] < <<number[q], q>>[1] \/ (<<number[self], self>>[1] = <<number[q], q>>[1] /\ <<number[self], self>>[2] < <<number[q], q>>[2])) = TRUE
                 /\ unchecked' = [unchecked EXCEPT ![self] = unchecked[self] \ {q}]
                 /\ pc' = [pc EXCEPT ![self] = "wait 2"]
                 /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
                 /\ k' = [k EXCEPT ![self] = Head(loop[self])]
                 /\ UNCHANGED <<choosing, number>>

Proc_critical(self) ==
    /\ pc[self] = "critical"
    /\ number' = [number EXCEPT ![self] = 0]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED <<choosing, unchecked>>

Proc_process(self) ==
    \/ Proc_start(self)
    \/ Proc_take_ticket(self)
    \/ Proc_done_choosing(self)
    \/ Proc_wait(self)
    \/ Proc_wait_2(self)
    \/ Proc_critical(self)

Next ==
    \/ \E self \in Proc: Proc_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Proc: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

Explored == \A x \in Proc: number[x] < 4

\* mutual exclusion
mutual_exclusion ==
    /\ ~(pc[1] = "critical" /\ pc[2] = "critical")
    /\ ~(pc[2] = "critical" /\ pc[1] = "critical")

\* Left out: "deadlock free": TLA+ cannot say that something stays possible.
======================================================

---- bakery.cfg
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
INVARIANT TypeOK
INVARIANT mutual_exclusion

---- left out: deadlock free: TLA+ cannot say that something stays possible
-------------------- MODULE bakery --------------------
\* Bakery
\* Written by `qedo export --tla`.
\* With N = 3.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Max(S) == CHOOSE m \in S: \A n \in S: m >= n
Proc == 1..3

VARIABLES choosing, number, unchecked, pc, loop, k
vars == <<choosing, number, unchecked, pc, loop, k>>

TypeOK ==
    /\ choosing \in [Proc -> BOOLEAN]
    /\ number \in [Proc -> 0..4]
    /\ unchecked \in [Proc -> SUBSET Proc]

Init ==
    /\ choosing = [self \in Proc |-> FALSE]
    /\ number = [self \in Proc |-> 0]
    /\ unchecked = [self \in Proc |-> {}]
    /\ pc = [self \in Proc |-> "start"]
    /\ loop = [self \in Proc |-> none]
    /\ k = [self \in Proc |-> none]

Proc_start(self) ==
    /\ pc[self] = "start"
    /\ choosing' = [choosing EXCEPT ![self] = TRUE]
    /\ pc' = [pc EXCEPT ![self] = "take_ticket"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED <<number, unchecked>>

Proc_take_ticket(self) ==
    /\ pc[self] = "take_ticket"
    /\ Assert((Max({number[q]: q \in Proc}) + 1) \in 0..4, "number would leave its type")
    /\ number' = [number EXCEPT ![self] = Max({number[q]: q \in Proc}) + 1]
    /\ pc' = [pc EXCEPT ![self] = "done_choosing"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED <<choosing, unchecked>>

Proc_done_choosing(self) ==
    /\ pc[self] = "done_choosing"
    /\ choosing' = [choosing EXCEPT ![self] = FALSE]
    /\ unchecked' = [unchecked EXCEPT ![self] = {q \in Proc: q # self}]
    /\ pc' = [pc EXCEPT ![self] = "wait"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED number

Proc_wait(self) ==
    /\ pc[self] = "wait"
    /\ \E q \in unchecked[self]:
         /\ ~choosing[q]
         /\ (number[q] = 0 \/ <<number[self], self>>[1] < <<number[q], q>>[1] \/ (<<number[self], self>>[1] = <<number[q], q>>[1] /\ <<number[self], self>>[2] < <<number[q], q>>[2])) = TRUE
         /\ unchecked' = [unchecked EXCEPT ![self] = unchecked[self] \ {q}]
         /\ pc' = [pc EXCEPT ![self] = "wait 2"]
         /\ loop' = [loop EXCEPT ![self] = <<2>>]
         /\ k' = [k EXCEPT ![self] = 1]
         /\ UNCHANGED <<choosing, number>>

Proc_wait_2(self) ==
    /\ pc[self] = "wait 2"
    /\ IF loop[self] = <<>>
       THEN /\ pc' = [pc EXCEPT ![self] = "critical"]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ k' = [k EXCEPT ![self] = none]
            /\ UNCHANGED <<choosing, number, unchecked>>
       ELSE /\ \E q \in unchecked[self]:
                 /\ ~choosing[q]
                 /\ (number[q] = 0 \/ <<number[self], self>>[1] < <<number[q], q>>[1] \/ (<<number[self], self>>[1] = <<number[q], q>>[1] /\ <<number[self], self>>[2] < <<number[q], q>>[2])) = TRUE
                 /\ unchecked' = [unchecked EXCEPT ![self] = unchecked[self] \ {q}]
                 /\ pc' = [pc EXCEPT ![self] = "wait 2"]
                 /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
                 /\ k' = [k EXCEPT ![self] = Head(loop[self])]
                 /\ UNCHANGED <<choosing, number>>

Proc_critical(self) ==
    /\ pc[self] = "critical"
    /\ number' = [number EXCEPT ![self] = 0]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ loop' = [loop EXCEPT ![self] = none]
    /\ k' = [k EXCEPT ![self] = none]
    /\ UNCHANGED <<choosing, unchecked>>

Proc_process(self) ==
    \/ Proc_start(self)
    \/ Proc_take_ticket(self)
    \/ Proc_done_choosing(self)
    \/ Proc_wait(self)
    \/ Proc_wait_2(self)
    \/ Proc_critical(self)

Next ==
    \/ \E self \in Proc: Proc_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in Proc: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

Explored == \A x \in Proc: number[x] < 4

\* mutual exclusion
mutual_exclusion ==
    /\ ~(pc[1] = "critical" /\ pc[2] = "critical")
    /\ ~(pc[1] = "critical" /\ pc[3] = "critical")
    /\ ~(pc[2] = "critical" /\ pc[1] = "critical")
    /\ ~(pc[2] = "critical" /\ pc[3] = "critical")
    /\ ~(pc[3] = "critical" /\ pc[1] = "critical")
    /\ ~(pc[3] = "critical" /\ pc[2] = "critical")

\* Left out: "deadlock free": TLA+ cannot say that something stays possible.
======================================================

---- bakery.cfg
SPECIFICATION Spec
CONSTANT none = none
CONSTRAINT Explored
INVARIANT TypeOK
INVARIANT mutual_exclusion

---- left out: deadlock free: TLA+ cannot say that something stays possible
