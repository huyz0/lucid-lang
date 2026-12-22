-------------------- MODULE goal_case --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES x
vars == <<x>>

TypeOK ==
    /\ x \in 0..2

Init ==
    /\ x = 0

A ==
    /\ x' = (x + 1) % 3

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* Full
\* Possible if TLC finds this violated.
Full == TypeOK => ~(x = 2)

\* full
\* Possible if TLC finds this violated.
full_2 == TypeOK => ~(x = 1)

\* FULL
FULL_3 == x <= 2

\* a name of exactly sixty letters and digits is not cut shorts
\* Possible if TLC finds this violated.
a_name_of_exactly_sixty_letters_and_digits_is_not_cut_shorts == TypeOK => ~(x = 0)

\* a name of exactly sixty letters and digits is cut far shorter
\* Possible if TLC finds this violated.
a_name_of_exactly_sixty_letters_and_digits_is_cut_far_shorter == TypeOK => ~(x = 0)
=========================================================

---- goal_case.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT FULL_3

---- goal_case_Full.cfg: Full
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT Full

---- goal_case_full_2.cfg: full
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT full_2

---- goal_case_a_name_of_exactly_sixty_letters_and_digits_is_not_cut_shorts.cfg: a name of exactly sixty letters and digits is not cut shorts
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_name_of_exactly_sixty_letters_and_digits_is_not_cut_shorts

---- goal_case_a_name_of_exactly_sixty_letters_and_digits_is_cut_far_shorter.cfg: a name of exactly sixty letters and digits is cut far shorter
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_name_of_exactly_sixty_letters_and_digits_is_cut_far_shorter
