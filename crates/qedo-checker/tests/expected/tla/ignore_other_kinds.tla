-------------------- MODULE ignore_other_kinds --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

P == {"a", "b"}

VARIABLES n, up, got, nums, acks, maybe, copies, plain
vars == <<n, up, got, nums, acks, maybe, copies, plain>>

TypeOK ==
    /\ n \in 0..2
    /\ up \in [P -> BOOLEAN]
    /\ got \in 0..3
    /\ Len(nums) <= 1 /\ nums \in Seq(0..3)
    /\ Len(acks) <= 1 /\ acks \in Seq([type: {"Ack"}] \cup [type: {"Data"}, k: {"a", "b"}])
    /\ Len(maybe) <= 1 /\ maybe \in Seq(([type: {"Ack"}] \cup [type: {"Data"}, k: {"a", "b"}]) \cup {none})
    /\ Len(copies) <= 1 /\ copies \in Seq(P)
    /\ Len(plain) <= 1 /\ plain \in Seq({"a", "b"} \cup {none})

Init ==
    /\ n = 0
    /\ up = [self \in P |-> FALSE]
    /\ got = 0
    /\ nums = <<>>
    /\ acks = <<>>
    /\ maybe = <<>>
    /\ copies = <<>>
    /\ plain = <<>>

E ==
    /\ n < 2
    /\ Assert((n + 1) \in 0..2, "n would leave its type")
    /\ Len(nums) < 1
    /\ Len(acks) < 1
    /\ Len(maybe) < 1
    /\ Len(copies) < 1
    /\ Len(plain) < 1
    /\ n' = n + 1
    /\ nums' = Append(nums, n + 1)
    /\ acks' = Append(acks, [type |-> "Ack"])
    /\ maybe' = Append(maybe, ((1 :> none) @@ (2 :> [type |-> "Ack"]))[n + 1])
    /\ copies' = Append(copies, "a")
    /\ plain' = Append(plain, ((1 :> none) @@ (2 :> "a"))[n + 1])
    /\ UNCHANGED <<up, got>>

On_x ==
    /\ nums # <<>>
    /\ LET msg == Head(nums)
       IN  /\ got' = msg
           /\ nums' = Tail(nums)
           /\ UNCHANGED <<n, up, acks, maybe, copies, plain>>

On_Data ==
    /\ acks # <<>>
    /\ LET msg == Head(acks)
       IN  /\ msg.type = "Data"
           /\ got' = 0
           /\ acks' = Tail(acks)
           /\ UNCHANGED <<n, up, nums, maybe, copies, plain>>

On_message ==
    /\ maybe # <<>>
    /\ LET msg == Head(maybe)
       IN  /\ msg = none
           /\ got' = 1
           /\ maybe' = Tail(maybe)
           /\ UNCHANGED <<n, up, nums, acks, copies, plain>>

S_On_message ==
    /\ plain # <<>>
    /\ LET msg == Head(plain)
       IN  /\ msg = none
           /\ got' = 2
           /\ plain' = Tail(plain)
           /\ UNCHANGED <<n, up, nums, acks, maybe, copies>>

S_On_x ==
    /\ copies # <<>>
    /\ LET msg == Head(copies)
       IN  /\ msg = "b"
           /\ copies' = Tail(copies)
           /\ UNCHANGED <<n, up, got, nums, acks, maybe, plain>>

Ignore ==
    /\ acks # <<>>
    /\ LET msg == Head(acks)
       IN  /\ msg.type = "Ack"
           /\ acks' = Tail(acks)
           /\ UNCHANGED <<n, up, got, nums, maybe, copies, plain>>

S_Ignore ==
    /\ maybe # <<>>
    /\ LET msg == Head(maybe)
       IN  /\ msg # none /\ msg.type = "Ack"
           /\ maybe' = Tail(maybe)
           /\ UNCHANGED <<n, up, got, nums, acks, copies, plain>>

S_Ignore_2 ==
    /\ plain # <<>>
    /\ LET msg == Head(plain)
       IN  /\ msg # none /\ msg = "a"
           /\ plain' = Tail(plain)
           /\ UNCHANGED <<n, up, got, nums, acks, maybe, copies>>

S_Ignore_3 ==
    /\ copies # <<>>
    /\ LET msg == Head(copies)
       IN  /\ msg = "a"
           /\ copies' = Tail(copies)
           /\ UNCHANGED <<n, up, got, nums, acks, maybe, plain>>

Next ==
    \/ E
    \/ On_x
    \/ On_Data
    \/ On_message
    \/ S_On_message
    \/ S_On_x
    \/ Ignore
    \/ S_Ignore
    \/ S_Ignore_2
    \/ S_Ignore_3

Spec == Init /\ [][Next]_vars

\* p
\* Possible if TLC finds this violated.
p == TypeOK => ~(got = 2)
==================================================================

---- ignore_other_kinds.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK

---- ignore_other_kinds_p.cfg: p
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT p
