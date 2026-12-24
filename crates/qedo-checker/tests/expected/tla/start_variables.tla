-------------------- MODULE start_variables --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES b, x, m, lit
vars == <<b, x, m, lit>>

lit_ == b
same == b /\ m[0]
sees(i) == m[i]

TypeOK ==
    /\ b \in BOOLEAN
    /\ x \in 0..4
    /\ m \in [0..1 -> BOOLEAN]
    /\ lit \in BOOLEAN

Init ==
    /\ b = TRUE
    /\ x = 2
    /\ m = (1 :> FALSE) @@ (0 :> TRUE)
    /\ lit = TRUE

T ==
    /\ b' = (~b)
    /\ UNCHANGED <<x, m, lit>>

U ==
    /\ x' = (x + 1) % 5
    /\ m' = [m EXCEPT ![1] = ~m[1]]
    /\ UNCHANGED <<b, lit>>

turn ==
    /\ lit' = (~lit)
    /\ UNCHANGED <<b, x, m>>

Next ==
    \/ T
    \/ U
    \/ turn

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(T /\ ~ENABLED (T /\ UNCHANGED vars))
    /\ WF_vars(U /\ ~ENABLED (U /\ UNCHANGED vars))
    /\ WF_vars(turn /\ ~ENABLED (turn /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* variable
variable == b = TRUE

\* both
both == (b /\ m[0]) = TRUE

\* either
either == (b \/ m[1]) = TRUE

\* definition
definition == lit_ = TRUE

\* definition of two
definition_of_two == same = TRUE

\* call
call == sees(0) = TRUE

\* not in a call
not_in_a_call == ~sees(1)

\* field
field == lit = TRUE

\* fails
fails == m[1] = TRUE

\* not
not == ~m[1]

\* each
each ==
    /\ (b /\ (m[0] \/ 0 = 1)) = TRUE
    /\ (b /\ (m[1] \/ 1 = 1)) = TRUE

\* product
product == (b /\ x * x = 4) = TRUE

\* later
later == b = TRUE /\ <>(~b)

\* later of two
later_of_two == (b /\ m[0]) = TRUE /\ <>(~b /\ lit)

\* later with a product
later_with_a_product == (\E now \in {vars}: b /\ x * x = 4) /\ <>(~b)

\* later or
later_or == m[1] \/ <>(~b)

\* no variable
no_variable == 1 \in {1, 2}

\* no variable, later
no_variable_later == (1 \in {1, 2} /\ vars = vars) = TRUE /\ <>(~b)
===============================================================

---- start_variables.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY variable
PROPERTY both
PROPERTY either
PROPERTY definition
PROPERTY definition_of_two
PROPERTY call
PROPERTY not_in_a_call
PROPERTY field
PROPERTY fails
PROPERTY not
PROPERTY each
PROPERTY product
PROPERTY later
PROPERTY later_of_two
PROPERTY later_with_a_product
PROPERTY later_or
PROPERTY no_variable
PROPERTY no_variable_later
