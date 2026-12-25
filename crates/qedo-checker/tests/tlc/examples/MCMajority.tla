---- MODULE MCMajority ----
EXTENDS Majority
Short(S) == UNION {[1 .. n -> S] : n \in 0 .. 5}
Ends == <>(i > Len(seq))
====
