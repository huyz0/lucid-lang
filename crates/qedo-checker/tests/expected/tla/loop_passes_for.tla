-------------------- MODULE loop_passes_for --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x
vars == <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

TypeOK ==
    /\ s \in SUBSET (0..1)
    /\ Len(l) <= 1 /\ l \in Seq(0..1)
    /\ n \in 0..1

Init ==
    /\ s = {0}
    /\ l = <<>>
    /\ Changing_pc = "start"
    /\ Empty_list_pc = "start"
    /\ Range__pc = "start"
    /\ Names_pc = "start"
    /\ Items_pc = "start"
    /\ Written_pc = "start"
    /\ In_order_pc = "start"
    /\ No_range_pc = "start"
    /\ Later_pc = "start"
    /\ n = 0
    /\ Last_pc = "start"
    /\ loop = none
    /\ x = none
    /\ Empty_list_loop = none
    /\ Empty_list_x = none
    /\ Range__loop = none
    /\ Range__x = none
    /\ Names_loop = none
    /\ Names_x = none
    /\ Items_loop = none
    /\ Items_x = none
    /\ Written_loop = none
    /\ Written_x = none
    /\ In_order_loop = none
    /\ In_order_x = none
    /\ No_range_loop = none
    /\ No_range_x = none
    /\ Later_loop = none
    /\ Later_x = none
    /\ Last_loop = none
    /\ Last_x = none

Empty ==
    /\ s' = {}
    /\ UNCHANGED <<l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Changing_start ==
    /\ Changing_pc = "start"
    /\ IF 0 \in s
       THEN /\ Changing_pc' = "a_"
            /\ loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in s)
            /\ x' = 0
            /\ UNCHANGED <<s, l, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ IF 1 \in s
               THEN /\ Changing_pc' = "a_"
                    /\ loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in s)
                    /\ x' = 1
                    /\ UNCHANGED <<s, l, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
               ELSE /\ Changing_pc' = "start"
                    /\ loop' = none
                    /\ x' = none
                    /\ UNCHANGED <<s, l, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Changing_a_ ==
    /\ Changing_pc = "a_"
    /\ IF loop = <<>>
       THEN /\ IF 0 \in s
               THEN /\ Changing_pc' = "a_"
                    /\ loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in s)
                    /\ x' = 0
                    /\ UNCHANGED <<s, l, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
               ELSE /\ IF 1 \in s
                       THEN /\ Changing_pc' = "a_"
                            /\ loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in s)
                            /\ x' = 1
                            /\ UNCHANGED <<s, l, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
                       ELSE /\ Changing_pc' = "start"
                            /\ loop' = none
                            /\ x' = none
                            /\ UNCHANGED <<s, l, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ Changing_pc' = "a_"
            /\ loop' = Tail(loop)
            /\ x' = Head(loop)
            /\ UNCHANGED <<s, l, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Changing_process ==
    \/ Changing_start
    \/ Changing_a_

Empty_list_start ==
    /\ Empty_list_pc = "start"
    /\ IF 1 <= Len(l)
       THEN /\ Empty_list_pc' = "a_"
            /\ Empty_list_loop' = SubSeq(l, 2, Len(l))
            /\ Empty_list_x' = l[1]
            /\ UNCHANGED <<s, l, Changing_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ Empty_list_pc' = "start"
            /\ Empty_list_loop' = none
            /\ Empty_list_x' = none
            /\ UNCHANGED <<s, l, Changing_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Empty_list_a_ ==
    /\ Empty_list_pc = "a_"
    /\ IF 1 <= Len(l)
       THEN /\ Empty_list_pc' = "a_"
            /\ Empty_list_loop' = SubSeq(l, 2, Len(l))
            /\ Empty_list_x' = l[1]
            /\ UNCHANGED <<s, l, Changing_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ Empty_list_pc' = "start"
            /\ Empty_list_loop' = none
            /\ Empty_list_x' = none
            /\ UNCHANGED <<s, l, Changing_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Empty_list_process ==
    \/ Empty_list_start
    \/ Empty_list_a_

Range__start ==
    /\ Range__pc = "start"
    /\ Range__pc' = "a_"
    /\ Range__loop' = <<>>
    /\ Range__x' = 0
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Range__a_ ==
    /\ Range__pc = "a_"
    /\ Range__pc' = "a_"
    /\ Range__loop' = <<>>
    /\ Range__x' = 0
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Range__process ==
    \/ Range__start
    \/ Range__a_

Names_start ==
    /\ Names_pc = "start"
    /\ Names_pc' = "a_"
    /\ Names_loop' = <<"b">>
    /\ Names_x' = "a"
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Names_a_ ==
    /\ Names_pc = "a_"
    /\ IF Names_loop = <<>>
       THEN /\ Names_pc' = "a_"
            /\ Names_loop' = <<"b">>
            /\ Names_x' = "a"
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ Names_pc' = "a_"
            /\ Names_loop' = Tail(Names_loop)
            /\ Names_x' = Head(Names_loop)
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Names_process ==
    \/ Names_start
    \/ Names_a_

Items_start ==
    /\ Items_pc = "start"
    /\ Items_pc' = "a_"
    /\ Items_loop' = <<>>
    /\ Items_x' = 1
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Items_a_ ==
    /\ Items_pc = "a_"
    /\ Items_pc' = "a_"
    /\ Items_loop' = <<>>
    /\ Items_x' = 1
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Items_process ==
    \/ Items_start
    \/ Items_a_

Written_start ==
    /\ Written_pc = "start"
    /\ IF 0 \in {Len(l)}
       THEN /\ Written_pc' = "a_"
            /\ Written_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in {Len(l)})
            /\ Written_x' = 0
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ IF 1 \in {Len(l)}
               THEN /\ Written_pc' = "a_"
                    /\ Written_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in {Len(l)})
                    /\ Written_x' = 1
                    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
               ELSE /\ Written_pc' = "start"
                    /\ Written_loop' = none
                    /\ Written_x' = none
                    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Written_a_ ==
    /\ Written_pc = "a_"
    /\ IF Written_loop = <<>>
       THEN /\ IF 0 \in {Len(l)}
               THEN /\ Written_pc' = "a_"
                    /\ Written_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in {Len(l)})
                    /\ Written_x' = 0
                    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
               ELSE /\ IF 1 \in {Len(l)}
                       THEN /\ Written_pc' = "a_"
                            /\ Written_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in {Len(l)})
                            /\ Written_x' = 1
                            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
                       ELSE /\ Written_pc' = "start"
                            /\ Written_loop' = none
                            /\ Written_x' = none
                            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ Written_pc' = "a_"
            /\ Written_loop' = Tail(Written_loop)
            /\ Written_x' = Head(Written_loop)
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, In_order_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

Written_process ==
    \/ Written_start
    \/ Written_a_

In_order_start ==
    /\ In_order_pc = "start"
    /\ IF 1 <= Len(<<Len(l)>>)
       THEN /\ In_order_pc' = "a_"
            /\ In_order_loop' = SubSeq(<<Len(l)>>, 2, Len(<<Len(l)>>))
            /\ In_order_x' = <<Len(l)>>[1]
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ In_order_pc' = "start"
            /\ In_order_loop' = none
            /\ In_order_x' = none
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

In_order_a_ ==
    /\ In_order_pc = "a_"
    /\ IF 1 <= Len(<<Len(l)>>)
       THEN /\ In_order_pc' = "a_"
            /\ In_order_loop' = SubSeq(<<Len(l)>>, 2, Len(<<Len(l)>>))
            /\ In_order_x' = <<Len(l)>>[1]
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>
       ELSE /\ In_order_pc' = "start"
            /\ In_order_loop' = none
            /\ In_order_x' = none
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, No_range_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, No_range_loop, No_range_x, Later_loop, Later_x, Last_loop, Last_x>>

In_order_process ==
    \/ In_order_start
    \/ In_order_a_

No_range_start ==
    /\ No_range_pc = "start"
    /\ No_range_pc' = "start"
    /\ No_range_loop' = none
    /\ No_range_x' = none
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, Later_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, Later_loop, Later_x, Last_loop, Last_x>>

No_range_process ==
    \/ No_range_start

Later_start ==
    /\ Later_pc = "start"
    /\ Later_pc' = "b_"
    /\ Later_loop' = none
    /\ Later_x' = none
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Last_loop, Last_x>>

Later_b_ ==
    /\ Later_pc = "b_"
    /\ IF 0 \in s
       THEN /\ Later_pc' = "a_"
            /\ Later_loop' = SelectSeq(<<1>>, LAMBDA x_1: x_1 \in s)
            /\ Later_x' = 0
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Last_loop, Last_x>>
       ELSE /\ IF 1 \in s
               THEN /\ Later_pc' = "a_"
                    /\ Later_loop' = SelectSeq(<<>>, LAMBDA x_1: x_1 \in s)
                    /\ Later_x' = 1
                    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Last_loop, Last_x>>
               ELSE /\ Later_pc' = "b_"
                    /\ Later_loop' = none
                    /\ Later_x' = none
                    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Last_loop, Last_x>>

Later_a_ ==
    /\ Later_pc = "a_"
    /\ IF Later_loop = <<>>
       THEN /\ Later_pc' = "b_"
            /\ Later_loop' = none
            /\ Later_x' = none
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Last_loop, Last_x>>
       ELSE /\ Later_pc' = "a_"
            /\ Later_loop' = Tail(Later_loop)
            /\ Later_x' = Head(Later_loop)
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, n, Last_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Last_loop, Last_x>>

Later_process ==
    \/ Later_start
    \/ Later_b_
    \/ Later_a_

Last_start ==
    /\ Last_pc = "start"
    /\ Last_pc' = "a_"
    /\ Last_loop' = <<1>>
    /\ Last_x' = 0
    /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, n, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x>>

Last_a_ ==
    /\ Last_pc = "a_"
    /\ IF Last_loop = <<>>
       THEN /\ n' = 1 - n
            /\ Last_pc' = "start"
            /\ Last_loop' = none
            /\ Last_x' = none
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x>>
       ELSE /\ n' = 1 - n
            /\ Last_pc' = "a_"
            /\ Last_loop' = Tail(Last_loop)
            /\ Last_x' = Head(Last_loop)
            /\ UNCHANGED <<s, l, Changing_pc, Empty_list_pc, Range__pc, Names_pc, Items_pc, Written_pc, In_order_pc, No_range_pc, Later_pc, loop, x, Empty_list_loop, Empty_list_x, Range__loop, Range__x, Names_loop, Names_x, Items_loop, Items_x, Written_loop, Written_x, In_order_loop, In_order_x, No_range_loop, No_range_x, Later_loop, Later_x>>

Last_process ==
    \/ Last_start
    \/ Last_a_

Next ==
    \/ Empty
    \/ Changing_process
    \/ Empty_list_process
    \/ Range__process
    \/ Names_process
    \/ Items_process
    \/ Written_process
    \/ In_order_process
    \/ No_range_process
    \/ Later_process
    \/ Last_process

Spec == Init /\ [][Next]_vars

\* s
\* Possible if TLC finds this violated.
s_2 == TypeOK => ~(s = {})
===============================================================

---- loop_passes_for.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- loop_passes_for_s_2.cfg: s
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT s_2
