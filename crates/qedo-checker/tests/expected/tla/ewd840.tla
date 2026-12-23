-------------------- MODULE ewd840 --------------------
\* EWD 840
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES active, colour, token_at, token_colour
vars == <<active, colour, token_at, token_colour>>

termination_detected == token_at = 0 /\ token_colour = "white" /\ colour[0] = "white" /\ ~active[0]
terminated == \A i \in 0..(4 - 1): ~active[i]

TypeOK ==
    /\ active \in [0..3 -> BOOLEAN]
    /\ colour \in [0..3 -> {"white", "black"}]
    /\ token_at \in 0..3
    /\ token_colour \in {"white", "black"}

Init ==
    /\ active \in [0..3 -> BOOLEAN]
    /\ colour \in [0..3 -> {"white", "black"}]
    /\ token_at \in 0..3
    /\ token_colour = "black"

InitiateProbe ==
    /\ token_at = 0
    /\ (token_colour = "black" \/ colour[0] = "black") = TRUE
    /\ colour' = [colour EXCEPT ![0] = "white"]
    /\ token_at' = 4 - 1
    /\ token_colour' = "white"
    /\ UNCHANGED active

PassToken ==
    /\ \E i \in 1..3:
         /\ token_at = i
         /\ (~active[i] \/ colour[i] = "black" \/ token_colour = "black") = TRUE
         /\ colour' = [colour EXCEPT ![i] = "white"]
         /\ token_at' = i - 1
         /\ token_colour' = (IF colour[i] = "black" THEN "black" ELSE token_colour)
         /\ UNCHANGED active

SendMsg ==
    /\ \E i \in 0..3:
         /\ active[i]
         /\ \E j \in {k \in 0..(4 - 1): k # i}:
              /\ active' = [active EXCEPT ![j] = TRUE]
              /\ colour' = [colour EXCEPT ![i] = IF j > i THEN "black" ELSE colour[i]]
              /\ UNCHANGED <<token_at, token_colour>>

Deactivate ==
    /\ \E i \in 0..3:
         /\ active[i]
         /\ active' = [active EXCEPT ![i] = FALSE]
         /\ UNCHANGED <<colour, token_at, token_colour>>

Next ==
    \/ InitiateProbe
    \/ PassToken
    \/ SendMsg
    \/ Deactivate

\* A run may stop where none of these is possible.
FairStep ==
    \/ InitiateProbe
    \/ PassToken

\* The run may stop here, so this is no deadlock.
Ended == termination_detected
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(InitiateProbe /\ ~ENABLED (InitiateProbe /\ UNCHANGED vars))
    /\ WF_vars(PassToken /\ ~ENABLED (PassToken /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* detection is correct
detection_is_correct == termination_detected => terminated

\* termination is detected
termination_is_detected == (terminated = TRUE /\ vars = vars) ~> termination_detected
======================================================

---- ewd840.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT detection_is_correct
PROPERTY termination_is_detected
