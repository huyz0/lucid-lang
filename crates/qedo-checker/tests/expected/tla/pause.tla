-------------------- MODULE pause --------------------
\* Pauses
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES ran, stepped, got, steady, nagged, beat, Paused_pc, Steady_pc, Nagger_pc, net, other
vars == <<ran, stepped, got, steady, nagged, beat, Paused_pc, Steady_pc, Nagger_pc, net, other>>

TypeOK ==
    /\ ran \in BOOLEAN
    /\ stepped \in BOOLEAN
    /\ got \in BOOLEAN
    /\ steady \in BOOLEAN
    /\ nagged \in BOOLEAN
    /\ beat \in BOOLEAN
    /\ Len(net) <= 1 /\ net \in Seq({"Ping", "Pong"})
    /\ Len(other) <= 1 /\ other \in Seq({"Ping", "Pong"})

Init ==
    /\ ran = FALSE
    /\ stepped = FALSE
    /\ got = FALSE
    /\ steady = FALSE
    /\ nagged = FALSE
    /\ beat = FALSE
    /\ Paused_pc = "start"
    /\ Steady_pc = "start"
    /\ Nagger_pc = "start"
    /\ net = <<>>
    /\ other = <<>>

Tick ==
    /\ beat' = (~beat)
    /\ UNCHANGED <<ran, stepped, got, steady, nagged, Paused_pc, Steady_pc, Nagger_pc, net, other>>

Paused_start ==
    /\ Paused_pc = "start"
    /\ stepped' = TRUE
    /\ Paused_pc' = "Done"
    /\ UNCHANGED <<ran, got, steady, nagged, beat, Steady_pc, Nagger_pc, net, other>>

Paused_process ==
    \/ Paused_start

Run ==
    /\ ran' = TRUE
    /\ UNCHANGED <<stepped, got, steady, nagged, beat, Paused_pc, Steady_pc, Nagger_pc, net, other>>

On_Ping ==
    /\ net # <<>>
    /\ LET msg == Head(net)
       IN  /\ msg = "Ping"
           /\ got' = TRUE
           /\ net' = Tail(net)
           /\ UNCHANGED <<ran, stepped, steady, nagged, beat, Paused_pc, Steady_pc, Nagger_pc, other>>

Deaf_On_Ping ==
    /\ other # <<>>
    /\ LET msg == Head(other)
       IN  /\ msg = "Ping"
           /\ other' = Tail(other)
           /\ UNCHANGED <<ran, stepped, got, steady, nagged, beat, Paused_pc, Steady_pc, Nagger_pc, net>>

Ignore ==
    /\ other # <<>>
    /\ LET msg == Head(other)
       IN  /\ msg = "Pong"
           /\ other' = Tail(other)
           /\ UNCHANGED <<ran, stepped, got, steady, nagged, beat, Paused_pc, Steady_pc, Nagger_pc, net>>

Steady_start ==
    /\ Steady_pc = "start"
    /\ Len(net) < 1
    /\ steady' = TRUE
    /\ Steady_pc' = "Done"
    /\ net' = Append(net, "Ping")
    /\ UNCHANGED <<ran, stepped, got, nagged, beat, Paused_pc, Nagger_pc, other>>

Steady_process ==
    \/ Steady_start

Nagger_start ==
    /\ Nagger_pc = "start"
    /\ Len(other) < 1
    /\ Nagger_pc' = "line 40"
    /\ other' = Append(other, "Pong")
    /\ UNCHANGED <<ran, stepped, got, steady, nagged, beat, Paused_pc, Steady_pc, net>>

Nagger_line_40 ==
    /\ Nagger_pc = "line 40"
    /\ Len(other) < 1
    /\ nagged' = TRUE
    /\ Nagger_pc' = "Done"
    /\ other' = Append(other, "Pong")
    /\ UNCHANGED <<ran, stepped, got, steady, beat, Paused_pc, Steady_pc, net>>

Nagger_process ==
    \/ Nagger_start
    \/ Nagger_line_40

Next ==
    \/ Tick
    \/ Paused_process
    \/ Run
    \/ On_Ping
    \/ Deaf_On_Ping
    \/ Ignore
    \/ Steady_process
    \/ Nagger_process

\* A run may stop where none of these is possible.
FairStep ==
    \/ Tick
    \/ Steady_process
    \/ Nagger_process

\* The run may stop here, so this is no deadlock.
Ended == Paused_pc = "Done" /\ Steady_pc = "Done" /\ Nagger_pc = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Tick /\ ~ENABLED (Tick /\ UNCHANGED vars))
    /\ WF_vars(Steady_process)
    /\ WF_vars(Nagger_process)

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* an action may never run
an_action_may_never_run == <>ran

\* a process may never step
a_process_may_never_step == <>stepped

\* a message may stay
a_message_may_stay == <>got

\* an ignored message may stay
an_ignored_message_may_stay == <>nagged

\* other actors keep going
other_actors_keep_going == <>steady

\* it can still run
\* Possible if TLC finds this violated.
it_can_still_run == TypeOK => ~(ran /\ stepped /\ got /\ nagged)
=====================================================

---- pause.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY an_action_may_never_run
PROPERTY a_process_may_never_step
PROPERTY a_message_may_stay
PROPERTY an_ignored_message_may_stay
PROPERTY other_actors_keep_going

---- pause_it_can_still_run.cfg: it can still run
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT it_can_still_run
