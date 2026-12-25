---- MODULE MCSimple ----
EXTENDS Simple
FairSpec == Spec /\ \A i \in ProcSet : WF_vars(proc(i))
====
