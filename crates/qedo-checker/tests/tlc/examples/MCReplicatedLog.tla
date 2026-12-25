---- MODULE MCReplicatedLog ----
EXTENDS ReplicatedLog
Limit == Len(log) <= 4
WeakSpec == Spec /\ \A n \in Node : WF_vars(ExecuteTx(n))
====
