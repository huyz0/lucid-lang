-------------------- MODULE n_queens --------------------
\* N queens
\* Written by `qedo export --tla`.
\* With N = 4.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Abs(n) == IF n < 0 THEN -n ELSE n

VARIABLES queen
vars == <<queen>>

attacks(r, s) == queen[r] = queen[s] \/ Abs(queen[r] - queen[s]) = Abs(r - s)

TypeOK ==
    /\ queen \in [1..4 -> 1..4]

Init ==
    /\ queen \in [1..4 -> 1..4]
    /\ (\A x \in 1..4: \A x_1 \in 1..4: x = x_1 \/ ~attacks(x, x_1)) = TRUE

Next ==
    FALSE

Spec == Init /\ [][Next]_vars

\* a solution exists
\* Possible if TLC finds this violated.
a_solution_exists == TypeOK => ~TRUE
========================================================

---- n_queens.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- n_queens_a_solution_exists.cfg: a solution exists
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_solution_exists
-------------------- MODULE n_queens --------------------
\* N queens
\* Written by `qedo export --tla`.
\* With N = 5.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Abs(n) == IF n < 0 THEN -n ELSE n

VARIABLES queen
vars == <<queen>>

attacks(r, s) == queen[r] = queen[s] \/ Abs(queen[r] - queen[s]) = Abs(r - s)

TypeOK ==
    /\ queen \in [1..5 -> 1..5]

Init ==
    /\ queen \in [1..5 -> 1..5]
    /\ (\A x \in 1..5: \A x_1 \in 1..5: x = x_1 \/ ~attacks(x, x_1)) = TRUE

Next ==
    FALSE

Spec == Init /\ [][Next]_vars

\* a solution exists
\* Possible if TLC finds this violated.
a_solution_exists == TypeOK => ~TRUE
========================================================

---- n_queens.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- n_queens_a_solution_exists.cfg: a solution exists
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_solution_exists
-------------------- MODULE n_queens --------------------
\* N queens
\* Written by `qedo export --tla`.
\* With N = 6.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Abs(n) == IF n < 0 THEN -n ELSE n

VARIABLES queen
vars == <<queen>>

attacks(r, s) == queen[r] = queen[s] \/ Abs(queen[r] - queen[s]) = Abs(r - s)

TypeOK ==
    /\ queen \in [1..6 -> 1..6]

Init ==
    /\ queen \in [1..6 -> 1..6]
    /\ (\A x \in 1..6: \A x_1 \in 1..6: x = x_1 \/ ~attacks(x, x_1)) = TRUE

Next ==
    FALSE

Spec == Init /\ [][Next]_vars

\* a solution exists
\* Possible if TLC finds this violated.
a_solution_exists == TypeOK => ~TRUE
========================================================

---- n_queens.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- n_queens_a_solution_exists.cfg: a solution exists
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_solution_exists
