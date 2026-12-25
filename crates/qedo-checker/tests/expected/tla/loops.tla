-------------------- MODULE loops --------------------
\* Loops
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE

VARIABLES todo, row, done, turn, sum, pc, loop, n, Walker_loop, job, Walker_loop_2, k
vars == <<todo, row, done, turn, sum, pc, loop, n, Walker_loop, job, Walker_loop_2, k>>

TypeOK ==
    /\ todo \in SUBSET (1..3)
    /\ Len(row) <= 2 /\ row \in Seq([type: {"Wash"}] \cup [type: {"Dry"}, minutes: 1..2])
    /\ done \in 0..9
    /\ turn \in BOOLEAN
    /\ sum \in 0..12

Init ==
    /\ todo = {1, 3}
    /\ row = <<[type |-> "Dry", minutes |-> 2], [type |-> "Wash"]>>
    /\ done = 0
    /\ turn = FALSE
    /\ sum = 0
    /\ pc = "start"
    /\ loop = none
    /\ n = none
    /\ Walker_loop = none
    /\ job = none
    /\ Walker_loop_2 = none
    /\ k = none

Walker_start ==
    /\ pc = "start"
    /\ IF 1 \in todo
       THEN /\ LET new_loop == SelectSeq(<<2, 3>>, LAMBDA x: x \in todo)
               IN  /\ sum' = sum + 1
                   /\ pc' = "between"
                   /\ loop' = new_loop
                   /\ n' = 1
                   /\ Walker_loop' = none
                   /\ job' = none
                   /\ Walker_loop_2' = none
                   /\ k' = none
                   /\ UNCHANGED <<todo, row, done, turn>>
       ELSE /\ IF 2 \in todo
               THEN /\ LET new_loop_1 == SelectSeq(<<3>>, LAMBDA x: x \in todo)
                       IN  /\ sum' = sum + 2
                           /\ pc' = "between"
                           /\ loop' = new_loop_1
                           /\ n' = 2
                           /\ Walker_loop' = none
                           /\ job' = none
                           /\ Walker_loop_2' = none
                           /\ k' = none
                           /\ UNCHANGED <<todo, row, done, turn>>
               ELSE /\ IF 3 \in todo
                       THEN /\ LET new_loop_2 == SelectSeq(<<>>, LAMBDA x: x \in todo)
                               IN  /\ sum' = sum + 3
                                   /\ pc' = "between"
                                   /\ loop' = new_loop_2
                                   /\ n' = 3
                                   /\ Walker_loop' = none
                                   /\ job' = none
                                   /\ Walker_loop_2' = none
                                   /\ k' = none
                                   /\ UNCHANGED <<todo, row, done, turn>>
                       ELSE /\ pc' = "rest"
                            /\ loop' = none
                            /\ n' = none
                            /\ Walker_loop' = none
                            /\ job' = none
                            /\ Walker_loop_2' = none
                            /\ k' = none
                            /\ UNCHANGED <<todo, row, done, turn, sum>>

Walker_rest ==
    /\ pc = "rest"
    /\ sum' = 0
    /\ pc' = "again"
    /\ loop' = none
    /\ n' = none
    /\ Walker_loop' = none
    /\ job' = none
    /\ Walker_loop_2' = <<2>>
    /\ k' = 1
    /\ UNCHANGED <<todo, row, done, turn>>

Walker_again ==
    /\ pc = "again"
    /\ IF done + k > 4
       THEN /\ done' = done + k
            /\ pc' = "Done"
            /\ loop' = none
            /\ n' = none
            /\ Walker_loop' = none
            /\ job' = none
            /\ Walker_loop_2' = none
            /\ k' = none
            /\ UNCHANGED <<todo, row, turn, sum>>
       ELSE /\ IF Walker_loop_2 = <<>>
               THEN /\ done' = done + k
                    /\ pc' = "Done"
                    /\ loop' = none
                    /\ n' = none
                    /\ Walker_loop' = none
                    /\ job' = none
                    /\ Walker_loop_2' = none
                    /\ k' = none
                    /\ UNCHANGED <<todo, row, turn, sum>>
               ELSE /\ done' = done + k
                    /\ sum' = 0
                    /\ pc' = "again"
                    /\ loop' = none
                    /\ n' = none
                    /\ Walker_loop' = none
                    /\ job' = none
                    /\ Walker_loop_2' = Tail(Walker_loop_2)
                    /\ k' = Head(Walker_loop_2)
                    /\ UNCHANGED <<todo, row, turn>>

Walker_between ==
    /\ pc = "between"
    /\ IF 1 <= Len(row)
       THEN /\ turn
            /\ IF row[1].type = "Dry"
               THEN /\ LET new_sum_2 == Min({sum + row[1].minutes, 12})
                       IN  /\ sum' = new_sum_2
                           /\ pc' = "dried"
                           /\ loop' = loop
                           /\ n' = n
                           /\ Walker_loop' = SubSeq(row, 2, Len(row))
                           /\ job' = row[1]
                           /\ Walker_loop_2' = none
                           /\ k' = none
                           /\ UNCHANGED <<todo, row, done, turn>>
               ELSE /\ IF row[1].type = "Wash"
                       THEN /\ pc' = "washed"
                            /\ loop' = loop
                            /\ n' = n
                            /\ Walker_loop' = SubSeq(row, 2, Len(row))
                            /\ job' = row[1]
                            /\ Walker_loop_2' = none
                            /\ k' = none
                            /\ UNCHANGED <<todo, row, done, turn, sum>>
                       ELSE /\ IF 2 <= Len(row)
                               THEN /\ turn
                                    /\ IF row[2].type = "Dry"
                                       THEN /\ LET new_sum_5 == Min({sum + row[2].minutes, 12})
                                               IN  /\ sum' = new_sum_5
                                                   /\ pc' = "dried"
                                                   /\ loop' = loop
                                                   /\ n' = n
                                                   /\ Walker_loop' = SubSeq(row, 3, Len(row))
                                                   /\ job' = row[2]
                                                   /\ Walker_loop_2' = none
                                                   /\ k' = none
                                                   /\ UNCHANGED <<todo, row, done, turn>>
                                       ELSE /\ IF row[2].type = "Wash"
                                               THEN /\ pc' = "washed"
                                                    /\ loop' = loop
                                                    /\ n' = n
                                                    /\ Walker_loop' = SubSeq(row, 3, Len(row))
                                                    /\ job' = row[2]
                                                    /\ Walker_loop_2' = none
                                                    /\ k' = none
                                                    /\ UNCHANGED <<todo, row, done, turn, sum>>
                                               ELSE /\ pc' = "between 2"
                                                    /\ loop' = loop
                                                    /\ n' = n
                                                    /\ Walker_loop' = none
                                                    /\ job' = none
                                                    /\ Walker_loop_2' = none
                                                    /\ k' = none
                                                    /\ UNCHANGED <<todo, row, done, turn, sum>>
                               ELSE /\ pc' = "between 2"
                                    /\ loop' = loop
                                    /\ n' = n
                                    /\ Walker_loop' = none
                                    /\ job' = none
                                    /\ Walker_loop_2' = none
                                    /\ k' = none
                                    /\ UNCHANGED <<todo, row, done, turn, sum>>
       ELSE /\ IF 2 <= Len(row)
               THEN /\ turn
                    /\ IF row[2].type = "Dry"
                       THEN /\ LET new_sum_8 == Min({sum + row[2].minutes, 12})
                               IN  /\ sum' = new_sum_8
                                   /\ pc' = "dried"
                                   /\ loop' = loop
                                   /\ n' = n
                                   /\ Walker_loop' = SubSeq(row, 3, Len(row))
                                   /\ job' = row[2]
                                   /\ Walker_loop_2' = none
                                   /\ k' = none
                                   /\ UNCHANGED <<todo, row, done, turn>>
                       ELSE /\ IF row[2].type = "Wash"
                               THEN /\ pc' = "washed"
                                    /\ loop' = loop
                                    /\ n' = n
                                    /\ Walker_loop' = SubSeq(row, 3, Len(row))
                                    /\ job' = row[2]
                                    /\ Walker_loop_2' = none
                                    /\ k' = none
                                    /\ UNCHANGED <<todo, row, done, turn, sum>>
                               ELSE /\ pc' = "between 2"
                                    /\ loop' = loop
                                    /\ n' = n
                                    /\ Walker_loop' = none
                                    /\ job' = none
                                    /\ Walker_loop_2' = none
                                    /\ k' = none
                                    /\ UNCHANGED <<todo, row, done, turn, sum>>
               ELSE /\ pc' = "between 2"
                    /\ loop' = loop
                    /\ n' = n
                    /\ Walker_loop' = none
                    /\ job' = none
                    /\ Walker_loop_2' = none
                    /\ k' = none
                    /\ UNCHANGED <<todo, row, done, turn, sum>>

Walker_between_2 ==
    /\ pc = "between 2"
    /\ IF loop = <<>>
       THEN /\ done' = done + 1
            /\ pc' = "rest"
            /\ loop' = none
            /\ n' = none
            /\ Walker_loop' = none
            /\ job' = none
            /\ Walker_loop_2' = none
            /\ k' = none
            /\ UNCHANGED <<todo, row, turn, sum>>
       ELSE /\ done' = done + 1
            /\ sum' = sum + Head(loop)
            /\ pc' = "between"
            /\ loop' = Tail(loop)
            /\ n' = Head(loop)
            /\ Walker_loop' = none
            /\ job' = none
            /\ Walker_loop_2' = none
            /\ k' = none
            /\ UNCHANGED <<todo, row, turn>>

Walker_washed ==
    /\ pc = "washed"
    /\ IF Walker_loop = <<>>
       THEN /\ turn' = FALSE
            /\ pc' = "between 2"
            /\ loop' = loop
            /\ n' = n
            /\ Walker_loop' = none
            /\ job' = none
            /\ Walker_loop_2' = none
            /\ k' = none
            /\ UNCHANGED <<todo, row, done, sum>>
       ELSE /\ FALSE
            /\ IF Head(Walker_loop).type = "Dry"
               THEN /\ turn' = FALSE
                    /\ sum' = Min({sum + Head(Walker_loop).minutes, 12})
                    /\ pc' = "dried"
                    /\ loop' = loop
                    /\ n' = n
                    /\ Walker_loop' = Tail(Walker_loop)
                    /\ job' = Head(Walker_loop)
                    /\ Walker_loop_2' = none
                    /\ k' = none
                    /\ UNCHANGED <<todo, row, done>>
               ELSE /\ IF Head(Walker_loop).type = "Wash"
                       THEN /\ turn' = FALSE
                            /\ pc' = "washed"
                            /\ loop' = loop
                            /\ n' = n
                            /\ Walker_loop' = Tail(Walker_loop)
                            /\ job' = Head(Walker_loop)
                            /\ Walker_loop_2' = none
                            /\ k' = none
                            /\ UNCHANGED <<todo, row, done, sum>>
                       ELSE /\ turn' = FALSE
                            /\ pc' = "between 2"
                            /\ loop' = loop
                            /\ n' = n
                            /\ Walker_loop' = none
                            /\ job' = none
                            /\ Walker_loop_2' = none
                            /\ k' = none
                            /\ UNCHANGED <<todo, row, done, sum>>

Walker_dried ==
    /\ pc = "dried"
    /\ IF Walker_loop = <<>>
       THEN /\ turn' = FALSE
            /\ pc' = "between 2"
            /\ loop' = loop
            /\ n' = n
            /\ Walker_loop' = none
            /\ job' = none
            /\ Walker_loop_2' = none
            /\ k' = none
            /\ UNCHANGED <<todo, row, done, sum>>
       ELSE /\ FALSE
            /\ IF Head(Walker_loop).type = "Dry"
               THEN /\ turn' = FALSE
                    /\ sum' = Min({sum + Head(Walker_loop).minutes, 12})
                    /\ pc' = "dried"
                    /\ loop' = loop
                    /\ n' = n
                    /\ Walker_loop' = Tail(Walker_loop)
                    /\ job' = Head(Walker_loop)
                    /\ Walker_loop_2' = none
                    /\ k' = none
                    /\ UNCHANGED <<todo, row, done>>
               ELSE /\ IF Head(Walker_loop).type = "Wash"
                       THEN /\ turn' = FALSE
                            /\ pc' = "washed"
                            /\ loop' = loop
                            /\ n' = n
                            /\ Walker_loop' = Tail(Walker_loop)
                            /\ job' = Head(Walker_loop)
                            /\ Walker_loop_2' = none
                            /\ k' = none
                            /\ UNCHANGED <<todo, row, done, sum>>
                       ELSE /\ turn' = FALSE
                            /\ pc' = "between 2"
                            /\ loop' = loop
                            /\ n' = n
                            /\ Walker_loop' = none
                            /\ job' = none
                            /\ Walker_loop_2' = none
                            /\ k' = none
                            /\ UNCHANGED <<todo, row, done, sum>>

Walker_process ==
    \/ Walker_start
    \/ Walker_rest
    \/ Walker_again
    \/ Walker_between
    \/ Walker_between_2
    \/ Walker_washed
    \/ Walker_dried

Flip ==
    /\ ~turn
    /\ turn' = TRUE
    /\ UNCHANGED <<todo, row, done, sum, pc, loop, n, Walker_loop, job, Walker_loop_2, k>>

Shrink ==
    /\ todo # {}
    /\ todo' = todo \ {3}
    /\ row' = (IF Len(row) > 1 THEN Tail(row) ELSE row)
    /\ UNCHANGED <<done, turn, sum, pc, loop, n, Walker_loop, job, Walker_loop_2, k>>

Next ==
    \/ Walker_process
    \/ Flip
    \/ Shrink

\* A run may stop where none of these is possible.
FairStep ==
    \/ Walker_process
    \/ Flip

\* The run may stop here, so this is no deadlock.
Ended == pc = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ WF_vars(Walker_process /\ ~ENABLED (Walker_process /\ UNCHANGED vars))
    /\ WF_vars(Flip /\ ~ENABLED (Flip /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* both are done
both_are_done == <>(pc = "Done" /\ vars = vars)

\* a pause
\* Possible if TLC finds this violated.
a_pause == TypeOK => ~(pc \in {"between 2", "between"})

\* sums are small
sums_are_small == sum <= 12
=====================================================

---- loops.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT sums_are_small
PROPERTY both_are_done

---- loops_a_pause.cfg: a pause
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT a_pause
