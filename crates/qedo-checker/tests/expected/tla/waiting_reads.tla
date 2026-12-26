-------------------- MODULE waiting_reads --------------------
\* Waiting for what is read
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* The last of the results: each comes from the one before and an element.
Fold(seq, start, Step(_, _)) ==
    CHOOSE x \in {
        LET f[i \in 0..Len(s)] ==
            IF i = 0 THEN start ELSE CHOOSE y \in {Step(t, s[i]): t \in {f[i - 1]}}: TRUE
        IN  f[Len(s)]: s \in {SubSeq(seq, 1, Len(seq))}}: TRUE
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Voter == {"ana", "ben", "cy"}
Helper == 1..2

VARIABLES x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc
vars == <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

TypeOK ==
    /\ x \in 0..3
    /\ members \in SUBSET {"ana", "ben", "cy"}
    /\ yes \in [{"ana", "ben", "cy"} -> BOOLEAN]
    /\ who \in Voter
    /\ Len(row) <= 9 /\ row \in Seq(0..9)
    /\ paid \in [Voter -> BOOLEAN]
    /\ alive \in [Helper -> BOOLEAN]

Init ==
    /\ x = 1
    /\ members = {"ana", "ben", "cy"}
    /\ yes = ("cy" :> FALSE) @@ ("ben" :> FALSE) @@ ("ana" :> TRUE)
    /\ who = "ben"
    /\ row = <<1, 2, 3, 4, 5, 6>>
    /\ paid = [self \in Voter |-> FALSE]
    /\ Helper_pc = [self \in Helper |-> "start"]
    /\ alive = [self \in Helper |-> FALSE]
    /\ Idle_pc = "start"

Every ==
    /\ (\A v \in members: yes[v])
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

Any_ ==
    /\ (\E v \in members: v = "cy" /\ yes[v]) = TRUE
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

Filtered ==
    /\ (\A v \in members: v # "ana" => (yes[v] \/ x = 2)) = TRUE
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

Many ==
    /\ Sum([i \in 0..5 |-> row[i + 1]]) = 9
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

Folded ==
    /\ Fold(<<1, 2>>, x, LAMBDA t, k: t + k) = 9
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

AMap ==
    /\ (1 :> x) = (1 :> 2)
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

Pointed ==
    /\ paid[who]
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

Keyed ==
    /\ yes[who]
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

NotThere ==
    /\ ((alive[1] /\ Helper_pc[1] = "later") \/ (~alive[2] /\ x = 2)) = TRUE
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive, Idle_pc>>

Helper_start(self) ==
    /\ alive[self]
    /\ Helper_pc[self] = "start"
    /\ x = 3
    /\ Helper_pc' = [Helper_pc EXCEPT ![self] = "later"]
    /\ UNCHANGED <<x, members, yes, who, row, paid, alive, Idle_pc>>

Helper_later(self) ==
    /\ alive[self]
    /\ Helper_pc[self] = "later"
    /\ Helper_pc' = [Helper_pc EXCEPT ![self] = "start"]
    /\ alive' = [alive EXCEPT ![self] = FALSE]
    /\ UNCHANGED <<x, members, yes, who, row, paid, Idle_pc>>

Helper_process(self) ==
    \/ Helper_start(self)
    \/ Helper_later(self)

Idle_start ==
    /\ Idle_pc = "start"
    /\ x = 3
    /\ Idle_pc' = "Done"
    /\ UNCHANGED <<x, members, yes, who, row, paid, Helper_pc, alive>>

Idle_process ==
    \/ Idle_start

Next ==
    \/ Every
    \/ Any_
    \/ Filtered
    \/ Many
    \/ Folded
    \/ AMap
    \/ Pointed
    \/ Keyed
    \/ NotThere
    \/ \E self \in Helper: Helper_process(self)
    \/ Idle_process

\* The run may stop here, so this is no deadlock.
Ended == (\A c \in Helper: ~alive[c]) /\ Idle_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars
=============================================================

---- waiting_reads.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
