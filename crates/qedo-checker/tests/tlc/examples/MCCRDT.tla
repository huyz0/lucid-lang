---- MODULE MCCRDT ----
EXTENDS CRDT
Limit == \A n \in Node : counter[n][n] <= 2
WeakSpec == Spec /\ \A n, o \in Node : WF_vars(Gossip(n, o))
====
