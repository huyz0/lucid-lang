---- MODULE TicTacToe ----
\* Mirror of crates/lucid-core/tests/scenarios/tictactoe.lucid.
EXTENDS Naturals
VARIABLES board, turn
Lines == {<<<<r, 1>>, <<r, 2>>, <<r, 3>>>> : r \in 1..3} \cup {<<<<1, k>>, <<2, k>>, <<3, k>>>> : k \in 1..3}
         \cup {<<<<1, 1>>, <<2, 2>>, <<3, 3>>>>, <<<<1, 3>>, <<2, 2>>, <<3, 1>>>>}
Wins(m) == \E l \in Lines : \A i \in 1..3 : board[l[i][1]][l[i][2]] = m
Init == board = [r \in 1..3 |-> [k \in 1..3 |-> "none"]] /\ turn = "x"
Play(r, k) == ~Wins("x") /\ ~Wins("o") /\ board[r][k] = "none"
              /\ board' = [board EXCEPT ![r][k] = turn]
              /\ turn' = IF turn = "x" THEN "o" ELSE "x"
Next == \E r, k \in 1..3 : Play(r, k)
NotBoth == ~(Wins("x") /\ Wins("o"))
====
