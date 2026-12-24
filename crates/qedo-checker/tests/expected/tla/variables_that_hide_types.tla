-------------------- MODULE variables_that_hide_types --------------------
\* Variables that hide types
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES hits, User_Reader, Few, pc
vars == <<hits, User_Reader, Few, pc>>

TypeOK ==
    /\ hits \in 0..2
    /\ User_Reader \in SUBSET (0..2)
    /\ Few \in SUBSET {"read", "write"}

Init ==
    /\ hits = 0
    /\ User_Reader = {1}
    /\ Few = {"write"}
    /\ pc = "start"

User_start ==
    /\ pc = "start"
    /\ \E n \in User_Reader:
         /\ n = 1
         /\ LET new_hits == IF 2 \in User_Reader THEN IF 2 = n THEN 1 ELSE IF 1 \in User_Reader THEN IF 1 = n THEN 1 ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits ELSE IF 1 \in User_Reader THEN IF 1 = n THEN 1 ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits
                new_hits_1 == IF 2 \in User_Reader THEN IF 2 = n THEN 1 ELSE IF 1 \in User_Reader THEN IF 1 = n THEN 1 ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits ELSE IF 1 \in User_Reader THEN IF 1 = n THEN 1 ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits ELSE IF 0 \in User_Reader THEN IF 0 = n THEN 1 ELSE hits ELSE hits
            IN  /\ hits' = new_hits_1
                /\ pc' = "turns"
                /\ UNCHANGED <<User_Reader, Few>>

User_turns ==
    /\ pc = "turns"
    /\ \E op \in Few:
         /\ IF op = "read"
            THEN /\ hits' = 2
                 /\ pc' = "line 21"
                 /\ UNCHANGED <<User_Reader, Few>>
            ELSE /\ pc' = "turns"
                 /\ UNCHANGED <<hits, User_Reader, Few>>

User_line_21 ==
    /\ pc = "line 21"
    /\ pc' = "turns"
    /\ UNCHANGED <<hits, User_Reader, Few>>

User_process ==
    \/ User_start
    \/ User_turns
    \/ User_line_21

Next ==
    \/ User_process

Spec == Init /\ [][Next]_vars

\* hits
hits_2 == hits < 2

\* once
\* Possible if TLC finds this violated.
once == TypeOK => ~(hits = 1)
=========================================================================

---- variables_that_hide_types.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT hits_2

---- variables_that_hide_types_once.cfg: once
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT once
