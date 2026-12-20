---- MODULE EWD426 ----
\* Mirror of crates/lucid-core/tests/scenarios/ewd426.lucid (N = 3, K = 4).
EXTENDS Naturals, FiniteSets
VARIABLES c
N == 3
K == 4
Init == c \in [0..N - 1 -> 0..K - 1]
Privileged(i) == IF i = 0 THEN c[0] = c[N - 1] ELSE c[i] /= c[i - 1]
Tokens == Cardinality({i \in 0..N - 1 : Privileged(i)})
Bottom == Privileged(0) /\ c' = [c EXCEPT ![0] = (c[N - 1] + 1) % K]
Other(i) == Privileged(i) /\ c' = [c EXCEPT ![i] = c[i - 1]]
Next == Bottom \/ \E i \in 1..N - 1 : Other(i)
Spec == Init /\ [][Next]_c /\ WF_c(Bottom) /\ WF_c(\E i \in 1..N - 1 : Other(i))
AlwaysToken == Tokens >= 1
Stabilizes == <>[](Tokens = 1)
====
