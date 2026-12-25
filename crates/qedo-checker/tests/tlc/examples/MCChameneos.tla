---- MODULE MCChameneos ----
EXTENDS Chameneos
FairSpec == Spec /\ \A c \in ChameneosID : WF_vars(chameneoses[c][1] /= Faded /\ Meet(c))
AllFade == <>(\A c \in ChameneosID : chameneoses[c][1] = Faded)
====
