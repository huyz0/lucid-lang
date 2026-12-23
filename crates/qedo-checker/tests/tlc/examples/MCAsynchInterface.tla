---- MODULE MCAsynchInterface ----
EXTENDS AsynchInterface
vars == <<val, rdy, ack>>
FairSpec == Spec /\ WF_vars(Rcv)
Kept == [][rdy' = rdy => val' = val]_vars
Received == rdy # ack ~> rdy = ack
====
