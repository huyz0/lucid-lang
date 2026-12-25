---- MODULE MCReachable ----
EXTENDS Reachable
Graph == <<{2, 3}, {3}, {1, 4}, {4}, {1}>>
Short(S) == UNION {[1 .. n -> S] : n \in 0 .. 5}
====
