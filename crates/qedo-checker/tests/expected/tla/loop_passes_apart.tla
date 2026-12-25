-------------------- MODULE loop_passes_apart --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i
vars == <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>

TypeOK ==
    /\ op \in {"up", "down"}
    /\ lock_a \in BOOLEAN
    /\ lock_b \in BOOLEAN
    /\ more \in SUBSET (0..1)
    /\ x \in 0..1
    /\ A_uses \in 0..2
    /\ B_uses \in 0..2

Init ==
    /\ op = "up"
    /\ lock_a = FALSE
    /\ lock_b = FALSE
    /\ more = {}
    /\ x = 0
    /\ A_uses = 0
    /\ A_pc = "start"
    /\ B_uses = 0
    /\ B_pc = "start"
    /\ C_pc = "start"
    /\ D_pc = "start"
    /\ loop = none
    /\ i = none
    /\ C_loop = none
    /\ C_i = none
    /\ D_loop = none
    /\ D_i = none

Turn ==
    /\ op' = (IF op = "up" THEN "down" ELSE "up")
    /\ UNCHANGED <<lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>

A_start ==
    /\ A_pc = "start"
    /\ ~lock_a
    /\ lock_a' = TRUE
    /\ A_pc' = "critical"
    /\ loop' = none
    /\ i' = none
    /\ UNCHANGED <<op, lock_b, more, x, A_uses, B_uses, B_pc, C_pc, D_pc, C_loop, C_i, D_loop, D_i>>

A_critical ==
    /\ A_pc = "critical"
    /\ IF 0 \in more
       THEN /\ LET new_loop == SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
               IN  /\ lock_a' = FALSE
                   /\ A_uses' = Min({A_uses + 1, 2})
                   /\ A_pc' = "again_"
                   /\ loop' = new_loop
                   /\ i' = 0
                   /\ UNCHANGED <<op, lock_b, more, x, B_uses, B_pc, C_pc, D_pc, C_loop, C_i, D_loop, D_i>>
       ELSE /\ IF 1 \in more
               THEN /\ LET new_loop_1 == SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                       IN  /\ lock_a' = FALSE
                           /\ A_uses' = Min({A_uses + 1, 2})
                           /\ A_pc' = "again_"
                           /\ loop' = new_loop_1
                           /\ i' = 1
                           /\ UNCHANGED <<op, lock_b, more, x, B_uses, B_pc, C_pc, D_pc, C_loop, C_i, D_loop, D_i>>
               ELSE /\ lock_a' = FALSE
                    /\ A_uses' = Min({A_uses + 1, 2})
                    /\ A_pc' = "start"
                    /\ loop' = none
                    /\ i' = none
                    /\ UNCHANGED <<op, lock_b, more, x, B_uses, B_pc, C_pc, D_pc, C_loop, C_i, D_loop, D_i>>

A_again_ ==
    /\ A_pc = "again_"
    /\ IF loop = <<>>
       THEN /\ A_pc' = "start"
            /\ loop' = none
            /\ i' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, B_uses, B_pc, C_pc, D_pc, C_loop, C_i, D_loop, D_i>>
       ELSE /\ A_pc' = "again_"
            /\ loop' = Tail(loop)
            /\ i' = Head(loop)
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, B_uses, B_pc, C_pc, D_pc, C_loop, C_i, D_loop, D_i>>

A_process ==
    \/ A_start
    \/ A_critical
    \/ A_again_

B_start ==
    /\ B_pc = "start"
    /\ ~lock_b
    /\ lock_b' = TRUE
    /\ B_pc' = "critical"
    /\ UNCHANGED <<op, lock_a, more, x, A_uses, A_pc, B_uses, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>

B_critical ==
    /\ B_pc = "critical"
    /\ IF op = "down"
       THEN /\ lock_b' = FALSE
            /\ B_uses' = Min({B_uses + 1, 2})
            /\ B_pc' = "again_"
            /\ UNCHANGED <<op, lock_a, more, x, A_uses, A_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>
       ELSE /\ lock_b' = FALSE
            /\ B_uses' = Min({B_uses + 1, 2})
            /\ B_pc' = "start"
            /\ UNCHANGED <<op, lock_a, more, x, A_uses, A_pc, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>

B_again_ ==
    /\ B_pc = "again_"
    /\ B_pc' = "start"
    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, C_pc, D_pc, loop, i, C_loop, C_i, D_loop, D_i>>

B_process ==
    \/ B_start
    \/ B_critical
    \/ B_again_

C_start ==
    /\ C_pc = "start"
    /\ x = 0
    /\ C_pc' = "on_"
    /\ C_loop' = none
    /\ C_i' = none
    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, D_pc, loop, i, D_loop, D_i>>

C_on_ ==
    /\ C_pc = "on_"
    /\ IF 0 \in more
       THEN /\ LET new_C_loop == SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
               IN  /\ x' = (IF op = "down" THEN 1 ELSE x)
                   /\ C_pc' = "again_"
                   /\ C_loop' = new_C_loop
                   /\ C_i' = 0
                   /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, D_pc, loop, i, D_loop, D_i>>
       ELSE /\ IF 1 \in more
               THEN /\ LET new_C_loop_1 == SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                       IN  /\ x' = (IF op = "down" THEN 1 ELSE x)
                           /\ C_pc' = "again_"
                           /\ C_loop' = new_C_loop_1
                           /\ C_i' = 1
                           /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, D_pc, loop, i, D_loop, D_i>>
               ELSE /\ x' = (IF op = "down" THEN 1 ELSE x)
                    /\ C_pc' = "start"
                    /\ C_loop' = none
                    /\ C_i' = none
                    /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, D_pc, loop, i, D_loop, D_i>>

C_again_ ==
    /\ C_pc = "again_"
    /\ IF C_loop = <<>>
       THEN /\ C_pc' = "start"
            /\ C_loop' = none
            /\ C_i' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, D_pc, loop, i, D_loop, D_i>>
       ELSE /\ C_pc' = "again_"
            /\ C_loop' = Tail(C_loop)
            /\ C_i' = Head(C_loop)
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, D_pc, loop, i, D_loop, D_i>>

C_process ==
    \/ C_start
    \/ C_on_
    \/ C_again_

D_start ==
    /\ D_pc = "start"
    /\ x = 0
    /\ D_pc' = "on_"
    /\ D_loop' = none
    /\ D_i' = none
    /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, loop, i, C_loop, C_i>>

D_on_ ==
    /\ D_pc = "on_"
    /\ IF 0 \in more
       THEN /\ LET new_D_loop == SelectSeq(<<1>>, LAMBDA x_1: x_1 \in more)
               IN  /\ x' = (IF 1 \in more THEN 1 ELSE IF 0 \in more THEN 1 ELSE x)
                   /\ D_pc' = "again_"
                   /\ D_loop' = new_D_loop
                   /\ D_i' = 0
                   /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, C_pc, loop, i, C_loop, C_i>>
       ELSE /\ IF 1 \in more
               THEN /\ LET new_D_loop_1 == SelectSeq(<<>>, LAMBDA x_1: x_1 \in more)
                       IN  /\ x' = (IF 1 \in more THEN 1 ELSE IF 0 \in more THEN 1 ELSE x)
                           /\ D_pc' = "again_"
                           /\ D_loop' = new_D_loop_1
                           /\ D_i' = 1
                           /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, C_pc, loop, i, C_loop, C_i>>
               ELSE /\ x' = (IF 1 \in more THEN 1 ELSE IF 0 \in more THEN 1 ELSE x)
                    /\ D_pc' = "start"
                    /\ D_loop' = none
                    /\ D_i' = none
                    /\ UNCHANGED <<op, lock_a, lock_b, more, A_uses, A_pc, B_uses, B_pc, C_pc, loop, i, C_loop, C_i>>

D_again_ ==
    /\ D_pc = "again_"
    /\ IF D_loop = <<>>
       THEN /\ D_pc' = "start"
            /\ D_loop' = none
            /\ D_i' = none
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, loop, i, C_loop, C_i>>
       ELSE /\ D_pc' = "again_"
            /\ D_loop' = Tail(D_loop)
            /\ D_i' = Head(D_loop)
            /\ UNCHANGED <<op, lock_a, lock_b, more, x, A_uses, A_pc, B_uses, B_pc, C_pc, loop, i, C_loop, C_i>>

D_process ==
    \/ D_start
    \/ D_on_
    \/ D_again_

Next ==
    \/ Turn
    \/ A_process
    \/ B_process
    \/ C_process
    \/ D_process

Spec == Init /\ [][Next]_vars

\* a is free
\* Possible if TLC finds this violated.
a_is_free == TypeOK => ~(A_uses = 1 /\ ~lock_a)

\* a is not kept
a_is_not_kept == A_uses >= 1 => lock_a

\* b is free
\* Possible if TLC finds this violated.
b_is_free == TypeOK => ~(B_uses = 1 /\ ~lock_b)

\* b is not kept
b_is_not_kept == B_uses >= 1 => lock_b

\* c is on
c_is_on == x = 1 => C_pc = "start"

\* c is off
\* Possible if TLC finds this violated.
c_is_off == TypeOK => ~(C_pc = "start" /\ op = "down")

\* d stops
\* Possible if TLC finds this violated.
d_stops == TypeOK => ~(D_pc = "start" /\ lock_a)
=================================================================

---- loop_passes_apart.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT a_is_not_kept
INVARIANT b_is_not_kept
INVARIANT c_is_on

---- loop_passes_apart_a_is_free.cfg: a is free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_is_free

---- loop_passes_apart_b_is_free.cfg: b is free
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT b_is_free

---- loop_passes_apart_c_is_off.cfg: c is off
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c_is_off

---- loop_passes_apart_d_stops.cfg: d stops
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT d_stops
