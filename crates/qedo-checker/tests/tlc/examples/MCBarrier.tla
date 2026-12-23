---- MODULE MCBarrier ----
EXTENDS Barrier
FairSpec == Spec /\ WF_vars(Next)
Opens == []<><<b1>>_vars
====
