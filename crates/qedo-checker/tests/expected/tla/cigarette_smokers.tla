-------------------- MODULE cigarette_smokers --------------------
\* Cigarette smokers
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Smoker == {"tobacco", "paper", "matches"}

VARIABLES table, smoking
vars == <<table, smoking>>

TypeOK ==
    /\ table \in SUBSET {"tobacco", "paper", "matches"}
    /\ smoking \in [Smoker -> BOOLEAN]

Init ==
    /\ table = {}
    /\ smoking = [self \in Smoker |-> FALSE]

Deal ==
    /\ (table = {} /\ ~(\E s \in Smoker: smoking[s])) = TRUE
    /\ \E missing \in {"tobacco", "paper", "matches"}:
         /\ table' = {i \in {"tobacco", "paper", "matches"}: i # missing}
         /\ UNCHANGED smoking

Take(self) ==
    /\ ~smoking[self]
    /\ table = {i \in {"tobacco", "paper", "matches"}: i # self}
    /\ table' = {}
    /\ smoking' = [smoking EXCEPT ![self] = TRUE]

Smoker_Finish(self) ==
    /\ smoking[self]
    /\ smoking' = [smoking EXCEPT ![self] = FALSE]
    /\ UNCHANGED table

Next ==
    \/ Deal
    \/ \E self \in Smoker: Take(self)
    \/ \E self \in Smoker: Smoker_Finish(self)

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Deal /\ ~ENABLED (Deal /\ UNCHANGED vars))
    /\ \A self \in Smoker: WF_vars(Take(self) /\ ~ENABLED (Take(self) /\ UNCHANGED vars))
    /\ \A self \in Smoker: WF_vars(Smoker_Finish(self) /\ ~ENABLED (Smoker_Finish(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* at most one smoker
at_most_one_smoker == Cardinality({s \in Smoker: smoking[s]}) <= 1

\* the table is always cleared
the_table_is_always_cleared == [](<>(table = {}))
=================================================================

---- cigarette_smokers.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT at_most_one_smoker
PROPERTY the_table_is_always_cleared
