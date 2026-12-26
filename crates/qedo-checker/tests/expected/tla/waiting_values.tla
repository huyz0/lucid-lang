-------------------- MODULE waiting_values --------------------
\* Waiting for values
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES turn, flag, row, log, left, low
vars == <<turn, flag, row, log, left, low>>

total(k) == left + k
full == row.n > 4 /\ left > 0

TypeOK ==
    /\ turn \in 0..2
    /\ flag \in [0..2 -> BOOLEAN]
    /\ (Len(row.cells) <= 40 /\ row.cells \in Seq(0..99)) /\ row.n \in 0..9
    /\ Len(log) <= 40 /\ log \in Seq(0..99)
    /\ left \in 0..5
    /\ low \in SUBSET (1..3)

Init ==
    /\ turn = 1
    /\ flag = (2 :> TRUE) @@ (1 :> FALSE) @@ (0 :> TRUE)
    /\ row = [cells |-> <<>>, n |-> 0]
    /\ log = <<>>
    /\ left = 0
    /\ low = {1}

Start ==
    /\ row.n = 0
    /\ row' = [row EXCEPT !.cells = <<10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30>>, !.n = 3]
    /\ UNCHANGED <<turn, flag, log, left, low>>

Changed ==
    /\ \E n \in {k \in 1..3: k > 5 + 2}:
         /\ turn' = 2
         /\ left' = 0
         /\ UNCHANGED <<flag, row, log, low>>

Emptied ==
    /\ \E n \in {}:
         /\ left' = n
         /\ low' = {}
         /\ UNCHANGED <<turn, flag, row, log>>

Chosen ==
    /\ flag[turn]
    /\ UNCHANGED <<turn, flag, row, log, left, low>>

Long ==
    /\ row.cells = <<>>
    /\ UNCHANGED <<turn, flag, row, log, left, low>>

LongFromTheStart ==
    /\ row = [cells |-> <<10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22>>, n |-> 9] /\ log # <<>>
    /\ UNCHANGED <<turn, flag, row, log, left, low>>

Many ==
    /\ turn = 0 /\ row.n = 0 /\ left = 1 /\ total(3) = 9
    /\ UNCHANGED <<turn, flag, row, log, left, low>>

Defined ==
    /\ full
    /\ UNCHANGED <<turn, flag, row, log, left, low>>

Branch ==
    /\ (IF turn = 1 THEN left = 4 ELSE row.n = 9)
    /\ UNCHANGED <<turn, flag, row, log, left, low>>

Local ==
    /\ LET k == row.n + 1
       IN  /\ k = 9
           /\ UNCHANGED <<turn, flag, row, log, left, low>>

Next ==
    \/ Start
    \/ Changed
    \/ Emptied
    \/ Chosen
    \/ Long
    \/ LongFromTheStart
    \/ Many
    \/ Defined
    \/ Branch
    \/ Local

Spec == Init /\ [][Next]_vars
==============================================================

---- waiting_values.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
