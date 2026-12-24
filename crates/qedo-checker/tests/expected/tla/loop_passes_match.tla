-------------------- MODULE loop_passes_match --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

VARIABLES op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc
vars == <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>

TypeOK ==
    /\ op \in {"up", "down"}
    /\ msg \in [type: {"Got"}, n: 0..1] \cup [type: {"Lost"}]
    /\ skip_ \in BOOLEAN

Init ==
    /\ op = "up"
    /\ msg = [type |-> "Got", n |-> 0]
    /\ All_pc = "start"
    /\ Rest_pc = "start"
    /\ Some__pc = "start"
    /\ skip_ = FALSE
    /\ First_pc = "start"
    /\ Fields_pc = "start"
    /\ OneField_pc = "start"
    /\ Later_pc = "b"

All_start ==
    /\ All_pc = "start"
    /\ IF op = "up"
       THEN /\ All_pc' = "a"
            /\ UNCHANGED <<op, msg, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ IF op = "down"
               THEN /\ All_pc' = "b"
                    /\ UNCHANGED <<op, msg, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

All_b ==
    /\ All_pc = "b"
    /\ IF op = "up"
       THEN /\ All_pc' = "a"
            /\ UNCHANGED <<op, msg, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ IF op = "down"
               THEN /\ All_pc' = "b"
                    /\ UNCHANGED <<op, msg, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

All_a ==
    /\ All_pc = "a"
    /\ IF op = "up"
       THEN /\ All_pc' = "a"
            /\ UNCHANGED <<op, msg, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ IF op = "down"
               THEN /\ All_pc' = "b"
                    /\ UNCHANGED <<op, msg, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

All_process ==
    \/ All_start
    \/ All_b
    \/ All_a

Rest_start ==
    /\ Rest_pc = "start"
    /\ IF op = "down"
       THEN /\ Rest_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ IF TRUE
               THEN /\ Rest_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

Rest_b ==
    /\ Rest_pc = "b"
    /\ IF op = "down"
       THEN /\ Rest_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ IF TRUE
               THEN /\ Rest_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

Rest_a ==
    /\ Rest_pc = "a"
    /\ IF op = "down"
       THEN /\ Rest_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ IF TRUE
               THEN /\ Rest_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

Rest_process ==
    \/ Rest_start
    \/ Rest_b
    \/ Rest_a

Some__start ==
    /\ Some__pc = "start"
    /\ IF op = "down"
       THEN /\ Some__pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ Some__pc' = "start"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>

Some__a ==
    /\ Some__pc = "a"
    /\ Some__pc' = "start"
    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, skip_, First_pc, Fields_pc, OneField_pc, Later_pc>>

Some__process ==
    \/ Some__start
    \/ Some__a

First_start ==
    /\ First_pc = "start"
    /\ IF op = "up"
       THEN /\ skip_' = (~skip_)
            /\ First_pc' = "start"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, Fields_pc, OneField_pc, Later_pc>>
       ELSE /\ IF op = "down"
               THEN /\ First_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, Fields_pc, OneField_pc, Later_pc>>
               ELSE /\ First_pc' = "start"
                    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, Fields_pc, OneField_pc, Later_pc>>

First_b ==
    /\ First_pc = "b"
    /\ First_pc' = "start"
    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, Fields_pc, OneField_pc, Later_pc>>

First_process ==
    \/ First_start
    \/ First_b

Fields_start ==
    /\ Fields_pc = "start"
    /\ IF msg.type = "Got"
       THEN /\ Fields_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, OneField_pc, Later_pc>>
       ELSE /\ IF msg.type = "Lost"
               THEN /\ Fields_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

Fields_b ==
    /\ Fields_pc = "b"
    /\ IF msg.type = "Got"
       THEN /\ Fields_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, OneField_pc, Later_pc>>
       ELSE /\ IF msg.type = "Lost"
               THEN /\ Fields_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

Fields_a ==
    /\ Fields_pc = "a"
    /\ IF msg.type = "Got"
       THEN /\ Fields_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, OneField_pc, Later_pc>>
       ELSE /\ IF msg.type = "Lost"
               THEN /\ Fields_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, OneField_pc, Later_pc>>
               ELSE /\ FALSE

Fields_process ==
    \/ Fields_start
    \/ Fields_b
    \/ Fields_a

OneField_start ==
    /\ OneField_pc = "start"
    /\ IF msg.type = "Got" /\ msg.n = 1
       THEN /\ OneField_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, Later_pc>>
       ELSE /\ IF msg.type = "Lost"
               THEN /\ OneField_pc' = "b"
                    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, Later_pc>>
               ELSE /\ OneField_pc' = "start"
                    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, Later_pc>>

OneField_b ==
    /\ OneField_pc = "b"
    /\ OneField_pc' = "start"
    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, Later_pc>>

OneField_a ==
    /\ OneField_pc = "a"
    /\ OneField_pc' = "start"
    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, Later_pc>>

OneField_process ==
    \/ OneField_start
    \/ OneField_b
    \/ OneField_a

Later_b ==
    /\ Later_pc = "b"
    /\ Later_pc' = "a"
    /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc>>

Later_a ==
    /\ Later_pc = "a"
    /\ IF op = "down"
       THEN /\ Later_pc' = "b"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc>>
       ELSE /\ Later_pc' = "a"
            /\ UNCHANGED <<op, msg, All_pc, Rest_pc, Some__pc, skip_, First_pc, Fields_pc, OneField_pc>>

Later_process ==
    \/ Later_b
    \/ Later_a

Next ==
    \/ All_process
    \/ Rest_process
    \/ Some__process
    \/ First_process
    \/ Fields_process
    \/ OneField_process
    \/ Later_process

Spec == Init /\ [][Next]_vars

\* first
\* Possible if TLC finds this violated.
first == TypeOK => ~skip_
=================================================================

---- loop_passes_match.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- loop_passes_match_first.cfg: first
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT first
