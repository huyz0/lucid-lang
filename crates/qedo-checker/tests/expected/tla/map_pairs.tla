-------------------- MODULE map_pairs --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES g, s, pairs, m
vars == <<g, s, pairs, m>>

TypeOK ==
    /\ g \in [{"ann", "bob"} \X {"ann", "bob"} -> BOOLEAN]
    /\ s \in SUBSET (0..1)
    /\ pairs \in SUBSET ((0..1) \X (0..1))
    /\ m \in [BOOLEAN -> 0..1]

Init ==
    /\ g = [<<x, x_1>> \in ({"ann", "bob"}) \X ({"ann", "bob"}) |-> FALSE]
    /\ s = {0}
    /\ pairs = {<<1, 1>>}
    /\ m = (FALSE :> 0) @@ (TRUE :> 0)

Same ==
    /\ g' = [<<a, b>> \in ({"ann", "bob"}) \X ({"ann", "bob"}) |-> a = b]
    /\ UNCHANGED <<s, pairs, m>>

Some ==
    /\ (Cardinality(DOMAIN [<<a, b>> \in {<<a, b>> \in ({"ann", "bob"}) \X ({"ann", "bob"}): a = "bob" \/ b = "bob"} |-> b = "ann"]) = 3) = TRUE
    /\ g' = [g EXCEPT ![<<"ann", "bob">>] = TRUE]
    /\ UNCHANGED <<s, pairs, m>>

Tests ==
    /\ LET new_m == [k \in {(x \in s): x \in 0..1} |-> LET x_2 == CHOOSE x \in 0..1: (x \in s) = k /\ \A x_1 \in 0..1: (x_1 \in s) = k => ~(x < x_1) IN x_2]
       IN  /\ m' = new_m
           /\ UNCHANGED <<g, s, pairs>>

Pairs ==
    /\ LET new_m == [k \in {(<<x, 1>> \in pairs): x \in 0..1} |-> LET x_2 == CHOOSE x \in 0..1: (<<x, 1>> \in pairs) = k /\ \A x_1 \in 0..1: (<<x_1, 1>> \in pairs) = k => ~(x < x_1) IN x_2]
       IN  /\ m' = new_m
           /\ UNCHANGED <<g, s, pairs>>

Next ==
    \/ Same
    \/ Some
    \/ Tests
    \/ Pairs

Spec == Init /\ [][Next]_vars

\* g
g_2 == ~g[<<"bob", "ann">>]

\* m
\* Possible if TLC finds this violated.
m_2 == TypeOK => ~(m = (FALSE :> 0) @@ (TRUE :> 1))

\* both
\* Possible if TLC finds this violated.
both == TypeOK => ~(g[<<"ann", "bob">>] /\ g[<<"bob", "bob">>])
=========================================================

---- map_pairs.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT g_2

---- map_pairs_m_2.cfg: m
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT m_2

---- map_pairs_both.cfg: both
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT both
