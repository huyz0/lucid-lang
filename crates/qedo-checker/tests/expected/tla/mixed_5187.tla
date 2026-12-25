-------------------- MODULE mixed_5187 --------------------
\* Random 5187
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
Actor1 == 1..2
Actor2 == 1..2

VARIABLES v5, v6, net7
vars == <<v5, v6, net7>>

TypeOK ==
    /\ Len(v5) <= 1 /\ v5 \in Seq(0..1)
    /\ v6 \in {"red", "green"}
    /\ \A c \in Actor2: Len(net7[c]) <= 1 /\ net7[c] \in Seq([type: {"Ping"}] \cup [type: {"Data"}, f4: Actor1])

Init ==
    /\ v5 = <<0>>
    /\ v6 = "green"
    /\ net7 = [self \in Actor2 |-> <<>>]
    /\ v5 # v5

Act8 ==
    /\ (\A x9 \in Elems(v5): 2 <= x9)
    /\ Assert(Len((IF Len(v5) < 1 THEN Append(v5, Min({Max({-1, 0}), 1})) ELSE v5)) <= 1 /\ (IF Len(v5) < 1 THEN Append(v5, Min({Max({-1, 0}), 1})) ELSE v5) \in Seq(0..1), "v5 would leave its type")
    /\ v5' = (IF Len(v5) < 1 THEN Append(v5, Min({Max({-1, 0}), 1})) ELSE v5)
    /\ v6' = (IF 1 \in {0} THEN "red" ELSE v6)
    /\ net7' = (IF 1 \in {0} THEN net7 ELSE [q \in Actor2 |-> IF Len(net7[q]) < 1 THEN Append(net7[q], [type |-> "Ping"]) ELSE net7[q]])

Act11 ==
    /\ Cardinality({i \in DOMAIN v5: LET x12 == v5[i] IN x12 # 1}) # 2
    /\ \E p13 \in (-1)..1:
         /\ (1 <= Len(v5) => Assert(v5[1] # 0, "checked"))
         /\ v6' = "green"
         /\ UNCHANGED <<v5, net7>>

Act15(self) ==
    /\ \E q16 \in 0..2:
         /\ LET test == \A x17 \in {"red", "green"}: x17 # "green"
                new_v5 == IF Len(IF Len(v5) > 0 THEN Tail(v5) ELSE v5) < 1 THEN Append(IF Len(v5) > 0 THEN Tail(v5) ELSE v5, IF self = q16 THEN 1 ELSE 1) ELSE IF Len(v5) > 0 THEN Tail(v5) ELSE v5
            IN  /\ (~test => (~(~(self = q16)) => Assert(q16 > -1 => self <= q16, "checked")))
                /\ v5' = (IF test THEN IF Len(v5) > 0 THEN Tail(v5) ELSE v5 ELSE IF ~(self = q16) THEN new_v5 ELSE IF Len(v5) > 0 THEN Tail(v5) ELSE v5)
                /\ v6' = (IF test THEN "green" ELSE "red")
                /\ UNCHANGED net7

Act18(self) ==
    /\ v5' = <<>>
    /\ net7' = [q \in Actor2 |-> IF Len(net7[q]) < 1 THEN Append(net7[q], [type |-> "Ping"]) ELSE net7[q]]
    /\ UNCHANGED v6

On_Data(self) ==
    /\ net7[self] # <<>>
    /\ LET msg == Head(net7[self])
       IN  /\ msg.type = "Data"
           /\ v5' = (IF Len(v5) < 1 THEN Append(v5, IF Len(v5) > 0 THEN v5[1] ELSE 1) ELSE v5)
           /\ net7' = [net7 EXCEPT ![self] = Tail(net7[self])]
           /\ UNCHANGED v6

Next ==
    \/ Act8
    \/ Act11
    \/ \E self \in Actor1: Act15(self)
    \/ \E self \in Actor2: Act18(self)
    \/ \E self \in Actor2: On_Data(self)

\* A run may stop where none of these is possible.
FairStep ==
    \/ Act11
    \/ (\E self \in Actor1: Act15(self))
    \/ (\E self \in Actor2: Act18(self))
    \/ (\E self \in Actor2: On_Data(self))

\* A step that would change nothing counts as taken.
Fairness ==
    /\ (SF_vars(Act11) \/ []<>(ENABLED (Act11 /\ UNCHANGED vars)))
    /\ \A self \in Actor1: WF_vars(Act15(self) /\ ~ENABLED (Act15(self) /\ UNCHANGED vars))
    /\ \A self \in Actor2: WF_vars(Act18(self) /\ ~ENABLED (Act18(self) /\ UNCHANGED vars))
    /\ \A self \in Actor2: WF_vars(On_Data(self))

Spec == Init /\ [][Next]_vars /\ Fairness

\* live
live == <>([](-1 >= 1 => v6 # "red"))
==========================================================

---- mixed_5187.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
PROPERTY live
