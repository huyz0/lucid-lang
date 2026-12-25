-------------------- MODULE tuple_order --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* The members of a set as a sequence. TLC may compute an argument again
\* wherever its name is used, but not what a bound name stands for.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE

VARIABLES a, b, flags, on_
vars == <<a, b, flags, on_>>

TypeOK ==
    /\ a \in (0..1) \X (0..1) \X (0..1)
    /\ b \in (0..1) \X (0..1) \X (0..1)
    /\ flags \in SUBSET BOOLEAN
    /\ on_ \in BOOLEAN

Init ==
    /\ a = <<0, 0, 0>>
    /\ b = <<0, 1, 0>>
    /\ flags = {TRUE, FALSE}
    /\ on_ = TRUE

Up ==
    /\ (a[1] < b[1] \/ (a[1] = b[1] /\ (a[2] < b[2] \/ (a[2] = b[2] /\ a[3] < b[3])))) = TRUE
    /\ a' = b
    /\ UNCHANGED <<b, flags, on_>>

Down ==
    /\ (~(a[1] < b[1] \/ (a[1] = b[1] /\ (a[2] < b[2] \/ (a[2] = b[2] /\ a[3] < b[3]))))) = TRUE
    /\ b' = <<(b[2] + 1) % 2, b[1], 1 - b[3]>>
    /\ UNCHANGED <<a, flags, on_>>

Drop ==
    /\ flags # {}
    /\ flags' = flags \ {Sorted(flags, LAMBDA a_1, b_1: ~a_1 /\ b_1)[1]}
    /\ on_' = Sorted(flags, LAMBDA a_1, b_1: ~a_1 /\ b_1)[1]
    /\ UNCHANGED <<a, b>>

Next ==
    \/ Up
    \/ Down
    \/ Drop

Spec == Init /\ [][Next]_vars

\* never above
never_above == ~(b[1] < a[1] \/ (b[1] = a[1] /\ (b[2] < a[2] \/ (b[2] = a[2] /\ b[3] < a[3])))) \/ b[1] < a[1] \/ (b[1] = a[1] /\ (b[2] < a[2] \/ (b[2] = a[2] /\ b[3] < a[3])))

\* same
same == (~(b[1] < a[1] \/ (b[1] = a[1] /\ (b[2] < a[2] \/ (b[2] = a[2] /\ b[3] < a[3]))))) = (~(b[1] < a[1] \/ (b[1] = a[1] /\ (b[2] < a[2] \/ (b[2] = a[2] /\ b[3] < a[3])))))

\* same again
same_again == (~(a[1] < b[1] \/ (a[1] = b[1] /\ (a[2] < b[2] \/ (a[2] = b[2] /\ a[3] < b[3]))))) = (~(a[1] < b[1] \/ (a[1] = b[1] /\ (a[2] < b[2] \/ (a[2] = b[2] /\ a[3] < b[3])))))

\* first of a fixed set
first_of_a_fixed_set == Sorted({TRUE, FALSE} \ {on_}, LAMBDA a_1, b_1: ~a_1 /\ b_1)[1] = (~on_)

\* above
\* Possible if TLC finds this violated.
above == TypeOK => ~(b[1] < a[1] \/ (b[1] = a[1] /\ (b[2] < a[2] \/ (b[2] = a[2] /\ b[3] < a[3]))))
===========================================================

---- tuple_order.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT never_above
INVARIANT same
INVARIANT same_again
INVARIANT first_of_a_fixed_set

---- tuple_order_above.cfg: above
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT above
