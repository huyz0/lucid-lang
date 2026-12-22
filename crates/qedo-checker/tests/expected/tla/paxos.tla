-------------------- MODULE paxos --------------------
\* Paxos
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES prepares, promises, proposals, votes, max_bal, max_vbal, max_val
vars == <<prepares, promises, proposals, votes, max_bal, max_vbal, max_val>>

quorums == {{"a1", "a2"}, {"a1", "a2", "a3"}, {"a1", "a3"}, {"a2", "a3"}}
voted_for(a, b, v) == [acc |-> a, bal |-> (IF b \in 0..2 THEN b ELSE Assert(FALSE, "bal would leave its type")), val |-> v] \in votes
chosen(v) == \E b \in 0..2: \E q \in quorums: \A a \in q: voted_for(a, b, v)
voted_for_2(a, b, v) == [acc |-> a, bal |-> (IF b \in 0..2 THEN b ELSE Assert(FALSE, "bal would leave its type")), val |-> v] \in votes
chosen_2(v) == \E b \in 0..2: \E q \in quorums: \A a \in q: voted_for_2(a, b, v)
voted_for_3(a, b, v) == [acc |-> a, bal |-> (IF b \in 0..2 THEN b ELSE Assert(FALSE, "bal would leave its type")), val |-> v] \in votes
chosen_3(v) == \E b \in 0..2: \E q \in quorums: \A a \in q: voted_for_3(a, b, v)

TypeOK ==
    /\ prepares \in SUBSET (0..2)
    /\ promises \in SUBSET [acc: {"a1", "a2", "a3"}, bal: 0..2, mbal: (0..2) \cup {none}, mval: {"v1", "v2"} \cup {none}]
    /\ proposals \in SUBSET ((0..2) \X {"v1", "v2"})
    /\ votes \in SUBSET [acc: {"a1", "a2", "a3"}, bal: 0..2, val: {"v1", "v2"}]
    /\ max_bal \in [{"a1", "a2", "a3"} -> (0..2) \cup {none}]
    /\ max_vbal \in [{"a1", "a2", "a3"} -> (0..2) \cup {none}]
    /\ max_val \in [{"a1", "a2", "a3"} -> {"v1", "v2"} \cup {none}]

Init ==
    /\ prepares = {}
    /\ promises = {}
    /\ proposals = {}
    /\ votes = {}
    /\ max_bal = [x \in {"a1", "a2", "a3"} |-> none]
    /\ max_vbal = [x \in {"a1", "a2", "a3"} |-> none]
    /\ max_val = [x \in {"a1", "a2", "a3"} |-> none]

Phase1a ==
    /\ \E b \in 0..2:
         /\ prepares' = prepares \cup {b}
         /\ UNCHANGED <<promises, proposals, votes, max_bal, max_vbal, max_val>>

Phase1b ==
    /\ \E a \in {"a1", "a2", "a3"}:
         /\ \E b \in prepares:
              /\ (max_bal[a] = none \/ b > max_bal[a]) = TRUE
              /\ promises' = promises \cup {[acc |-> a, bal |-> b, mbal |-> max_vbal[a], mval |-> max_val[a]]}
              /\ max_bal' = [max_bal EXCEPT ![a] = b]
              /\ UNCHANGED <<prepares, proposals, votes, max_vbal, max_val>>

Phase2a ==
    /\ \E b \in 0..2:
         /\ \E v \in {"v1", "v2"}:
              /\ (~(\E p \in proposals: p[1] = b)) = TRUE
              /\ \E q \in quorums:
                   /\ LET replies == {p \in promises: p.bal = b /\ p.acc \in q}
                      IN  /\ Cardinality(replies) = Cardinality(q)
                          /\ LET voted == {p \in replies: p.mbal # none}
                             IN  /\ (voted = {} \/ (\E p \in voted: p.mval = v /\ (\A r \in voted: r.mbal <= p.mbal))) = TRUE
                                 /\ proposals' = proposals \cup {<<b, v>>}
                                 /\ UNCHANGED <<prepares, promises, votes, max_bal, max_vbal, max_val>>

Phase2b ==
    /\ \E a \in {"a1", "a2", "a3"}:
         /\ \E p \in proposals:
              /\ LET pair == p
                 IN  /\ (max_bal[a] = none \/ pair[1] >= max_bal[a]) = TRUE
                     /\ votes' = votes \cup {[acc |-> a, bal |-> pair[1], val |-> pair[2]]}
                     /\ max_bal' = [max_bal EXCEPT ![a] = pair[1]]
                     /\ max_vbal' = [max_vbal EXCEPT ![a] = pair[1]]
                     /\ max_val' = [max_val EXCEPT ![a] = pair[2]]
                     /\ UNCHANGED <<prepares, promises, proposals>>

Next ==
    \/ Phase1a
    \/ Phase1b
    \/ Phase2a
    \/ Phase2b

Spec == Init /\ [][Next]_vars

\* only one value is chosen
only_one_value_is_chosen ==
    /\ ~(chosen("v1") /\ chosen_2("v2"))
    /\ ~(chosen_2("v2") /\ chosen("v1"))

\* a value can be chosen
\* Possible if TLC finds this violated.
a_value_can_be_chosen == TypeOK => ~(\E v \in {"v1", "v2"}: chosen_3(v))
=====================================================

---- paxos.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT only_one_value_is_chosen

---- paxos_a_value_can_be_chosen.cfg: a value can be chosen
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_value_can_be_chosen
