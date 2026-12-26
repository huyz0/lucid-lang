-------------------- MODULE waiting_names --------------------
\* Waiting with names
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Q == 1..2

VARIABLES turn, a, b, ready, on_, net
vars == <<turn, a, b, ready, on_, net>>

twice(k) == k + b
nested == twice(a) + a

TypeOK ==
    /\ turn \in 1..2
    /\ a \in 0..3
    /\ b \in 0..3
    /\ ready \in BOOLEAN
    /\ on_ \in [Q -> BOOLEAN]
    /\ Len(net) <= 1 /\ net \in Seq({"full", "empty", "half"})

Init ==
    /\ turn = 1
    /\ a = 1
    /\ b = 2
    /\ ready = FALSE
    /\ on_ = [self \in Q |-> FALSE]
    /\ net = <<>>

Put ==
    /\ Len(net) < 1
    /\ net' = Append(net, "empty")
    /\ UNCHANGED <<turn, a, b, ready, on_>>

Chosen ==
    /\ on_[turn]
    /\ UNCHANGED <<turn, a, b, ready, on_, net>>

Counted ==
    /\ Len(<<a, b>>) + Sum([k \in {b} |-> k]) = 0
    /\ UNCHANGED <<turn, a, b, ready, on_, net>>

IfThen ==
    /\ ~(a = 1 => b = 2)
    /\ UNCHANGED <<turn, a, b, ready, on_, net>>

Nested ==
    /\ nested = 9
    /\ UNCHANGED <<turn, a, b, ready, on_, net>>

SeveralChoices ==
    /\ \E n \in 0..2:
         /\ a > n + 1 /\ b = 0
         /\ UNCHANGED <<turn, a, b, ready, on_, net>>

Table ==
    /\ <<FALSE, FALSE, FALSE>>[b + 1]
    /\ UNCHANGED <<turn, a, b, ready, on_, net>>

On_full ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg = "full"
           /\ ready' = TRUE
           /\ net' = Tail(net)
           /\ UNCHANGED <<turn, a, b, on_>>

On_half ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg = "half"
           /\ ready' = TRUE
           /\ net' = Tail(net)
           /\ UNCHANGED <<turn, a, b, on_>>

Next ==
    \/ Put
    \/ Chosen
    \/ Counted
    \/ IfThen
    \/ Nested
    \/ SeveralChoices
    \/ Table
    \/ On_full
    \/ On_half

Spec == Init /\ [][Next]_vars
=============================================================

---- waiting_names.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
