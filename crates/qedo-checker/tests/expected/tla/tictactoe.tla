-------------------- MODULE tictactoe --------------------
\* Tic-tac-toe
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}

VARIABLES board, turn
vars == <<board, turn>>

lines == <<<<<<1, 1>>, <<1, 2>>, <<1, 3>>>>, <<<<2, 1>>, <<2, 2>>, <<2, 3>>>>, <<<<3, 1>>, <<3, 2>>, <<3, 3>>>>, <<<<1, 1>>, <<2, 1>>, <<3, 1>>>>, <<<<1, 2>>, <<2, 2>>, <<3, 2>>>>, <<<<1, 3>>, <<2, 3>>, <<3, 3>>>>, <<<<1, 1>>, <<2, 2>>, <<3, 3>>>>, <<<<1, 3>>, <<2, 2>>, <<3, 1>>>>>>
wins(m) == \E l \in Elems(lines): \A c \in Elems(l): board[c[1]][c[2]] = m
full == \A r \in 1..3: \A k \in 1..3: board[r][k] # none

TypeOK ==
    /\ board \in [1..3 -> [1..3 -> {"x", "o"} \cup {none}]]
    /\ turn \in {"x", "o"}

Init ==
    /\ board = [x \in 1..3 |-> [x_1 \in 1..3 |-> none]]
    /\ turn = "x"

Play ==
    /\ \E r \in 1..3:
         /\ \E k \in 1..3:
              /\ ~wins("x") /\ ~wins("o")
              /\ board[r][k] = none
              /\ board' = [board EXCEPT ![r][k] = turn]
              /\ turn' = (IF turn = "x" THEN "o" ELSE "x")

Next ==
    \/ Play

\* The run may stop here, so this is no deadlock.
Ended == wins("x") \/ wins("o") \/ full
Terminating == Ended = TRUE /\ UNCHANGED vars

Spec == Init /\ [][Next \/ Terminating]_vars

\* both cannot win
both_cannot_win == ~(wins("x") /\ wins("o"))

\* x can win
\* Possible if TLC finds this violated.
x_can_win == TypeOK => ~wins("x")

\* a draw is possible
\* Possible if TLC finds this violated.
a_draw_is_possible == TypeOK => ~(full /\ ~wins("x") /\ ~wins("o"))
=========================================================

---- tictactoe.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT both_cannot_win

---- tictactoe_x_can_win.cfg: x can win
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT x_can_win

---- tictactoe_a_draw_is_possible.cfg: a draw is possible
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_draw_is_possible
