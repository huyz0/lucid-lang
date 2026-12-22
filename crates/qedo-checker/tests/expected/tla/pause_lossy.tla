-------------------- MODULE pause_lossy --------------------
\* A paused radio
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES got, pc, radio
vars == <<got, pc, radio>>

TypeOK ==
    /\ got \in BOOLEAN
    /\ Len(radio) <= 1 /\ radio \in Seq({"Ping", "Pong"})

Init ==
    /\ got = FALSE
    /\ pc = "start"
    /\ radio = <<>>

Call ==
    /\ Len(radio) < 1
    /\ radio' = Append(radio, "Ping")
    /\ UNCHANGED <<got, pc>>

Radio_start ==
    /\ pc = "start"
    /\ radio # <<>>
    /\ LET msg == Head(radio)
       IN  /\ msg = "Ping"
           /\ got' = TRUE
           /\ pc' = "Done"
           /\ radio' = Tail(radio)

Radio_process ==
    \/ Radio_start

Lose ==
    /\ \E i \in DOMAIN radio:
         /\ \A j \in 1..(i - 1): radio[j] # radio[i]
         /\ radio' = SubSeq(radio, 1, i - 1) \o SubSeq(radio, i + 1, Len(radio))
         /\ UNCHANGED <<got, pc>>

Next ==
    \/ Call
    \/ Radio_process
    \/ Lose

\* A run may stop where none of these is possible.
FairStep ==
    \/ Call

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Call /\ ~ENABLED (Call /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* a message may never get through
a_message_may_never_get_through == <>got
===========================================================

---- pause_lossy.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY a_message_may_never_get_through
