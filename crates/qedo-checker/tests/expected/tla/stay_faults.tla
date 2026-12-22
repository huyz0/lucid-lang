-------------------- MODULE stay_faults --------------------
\* Faults that need not happen
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES ran, sent, again, up, crashed, net
vars == <<ran, sent, again, up, crashed, net>>

TypeOK ==
    /\ ran \in BOOLEAN
    /\ sent \in BOOLEAN
    /\ again \in BOOLEAN
    /\ up \in BOOLEAN
    /\ crashed \in BOOLEAN
    /\ Len(net) <= 1 /\ net \in Seq({"Ping", "Pong"})

Init ==
    /\ ran = FALSE
    /\ sent = FALSE
    /\ again = FALSE
    /\ up = FALSE
    /\ crashed = FALSE
    /\ net = <<>>

Send ==
    /\ ~sent
    /\ Len(net) < 1
    /\ sent' = TRUE
    /\ net' = Append(net, "Ping")
    /\ UNCHANGED <<ran, again, up, crashed>>

Again ==
    /\ sent /\ ~again
    /\ Len(net) < 1
    /\ again' = TRUE
    /\ net' = Append(net, "Pong")
    /\ UNCHANGED <<ran, sent, up, crashed>>

Run ==
    /\ ~ran
    /\ ran' = TRUE
    /\ UNCHANGED <<sent, again, up, crashed, net>>

Start ==
    /\ ~crashed
    /\ ~up
    /\ up' = TRUE
    /\ UNCHANGED <<ran, sent, again, crashed, net>>

Crash ==
    /\ ~crashed
    /\ crashed' = TRUE
    /\ UNCHANGED <<ran, sent, again, up, net>>

Restart ==
    /\ crashed
    /\ up' = FALSE
    /\ crashed' = FALSE
    /\ UNCHANGED <<ran, sent, again, net>>

Lose ==
    /\ \E i \in DOMAIN net:
         /\ \A j \in 1..(i - 1): net[j] # net[i]
         /\ net' = SubSeq(net, 1, i - 1) \o SubSeq(net, i + 1, Len(net))
         /\ UNCHANGED <<ran, sent, again, up, crashed>>

Next ==
    \/ Send
    \/ Again
    \/ Run
    \/ Start
    \/ Crash
    \/ Restart
    \/ Lose

\* A run may stop where none of these is possible.
FairStep ==
    \/ Send
    \/ Again
    \/ Start

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Send /\ ~ENABLED (Send /\ UNCHANGED vars))
    /\ WF_vars(Again /\ ~ENABLED (Again /\ UNCHANGED vars))
    /\ WF_vars(Start /\ ~ENABLED (Start /\ UNCHANGED vars))

Spec == Init /\ [][Next]_vars /\ Fairness

\* a paused actor may never run
a_paused_actor_may_never_run == <>ran

\* a crashed server may never restart
a_crashed_server_may_never_restart == up ~> (~up)

\* a message may never be lost
a_message_may_never_be_lost == <>again

\* the first message is sent
the_first_message_is_sent == <>sent
===========================================================

---- stay_faults.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY a_paused_actor_may_never_run
PROPERTY a_crashed_server_may_never_restart
PROPERTY a_message_may_never_be_lost
PROPERTY the_first_message_is_sent
