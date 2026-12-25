-------------------- MODULE mixed_361 --------------------
\* Random 361
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

\* TLC compares fields in the order in which it finds their names.
FieldOrder == [type |-> 0, kind |-> 0, actor |-> 0, channel |-> 0]

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Elems(seq) == UNION {{s[i]: i \in DOMAIN s}: s \in {seq}}
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
Actor1 == {"red", "green"}
Actor2 == {"red", "green"}

VARIABLES v5, v6, v7, w8, Actor1_crashed, w9, pc, Actor2_crashed, last
vars == <<v5, v6, v7, w8, Actor1_crashed, w9, pc, Actor2_crashed, last>>

TypeOK ==
    /\ v5 \in BOOLEAN
    /\ Len(v6) <= 1 /\ v6 \in Seq({"red", "green"})
    /\ v7 \in [BOOLEAN -> -1..1]
    /\ w8 \in [Actor1 -> BOOLEAN]
    /\ Actor1_crashed \in [Actor1 -> BOOLEAN]
    /\ w9 \in [Actor2 -> Actor2]
    /\ Actor2_crashed \in [Actor2 -> BOOLEAN]

Init ==
    /\ v5 = TRUE
    /\ v6 = <<"green">>
    /\ v7 = (FALSE :> 0) @@ (TRUE :> 1)
    /\ w8 = [self \in Actor1 |-> FALSE]
    /\ Actor1_crashed = [self \in Actor1 |-> FALSE]
    /\ w9 = [self \in Actor2 |-> "green"]
    /\ pc = [self \in Actor2 |-> "start"]
    /\ Actor2_crashed = [self \in Actor2 |-> FALSE]
    /\ last = [events |-> <<>>]

\* What the rules need to know about the last step: its events, and
\* whether it was marked as progress.
Record(events, progress) ==
    /\ last' = [events |-> events]

Act10 ==
    /\ \E q11 \in {1, 2}:
         /\ 0 = q11
         /\ Assert(q11 # 2 /\ q11 > v7[v5], "checked")
         /\ v6' = (IF Len(v6) < 1 THEN Append(v6, "red") ELSE v6)
         /\ UNCHANGED <<v5, v7, w8, Actor1_crashed, w9, pc, Actor2_crashed>>
         /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Act10"]>>, FALSE)

Act12 ==
    /\ LET test == \A x14 \in 0..1: 3 > v7[v5]
           test_1 == Sum([i \in DOMAIN SelectSeq(v6, LAMBDA x13: v5) |-> LET x15 == SelectSeq(v6, LAMBDA x13: v5)[i] IN v7[TRUE]]) # v7[v5]
           new_v6 == IF Len(SelectSeq(v6, LAMBDA x13: v5)) < 1 THEN Append(SelectSeq(v6, LAMBDA x13: v5), IF w8["red"] THEN "green" ELSE "green") ELSE SelectSeq(v6, LAMBDA x13: v5)
       IN  /\ (test => (test_1 => Assert(Len(new_v6) <= 1 /\ new_v6 \in Seq({"red", "green"}), "v6 would leave its type")))
           /\ v6' = (IF test THEN IF test_1 THEN IF Len(new_v6) < 1 THEN Append(new_v6, IF w8["red"] THEN "green" ELSE "green") ELSE new_v6 ELSE SelectSeq(v6, LAMBDA x13: v5) ELSE SelectSeq(v6, LAMBDA x13: v5))
           /\ UNCHANGED <<v5, v7, w8, Actor1_crashed, w9, pc, Actor2_crashed>>
           /\ Record(<<[kind |-> "step", actor |-> none, id |-> none, name |-> "Act12"]>>, FALSE)

Act17(self) ==
    /\ ~Actor1_crashed[self]
    /\ v5' = w8[self]
    /\ v6' = (IF Len(v6) < 1 THEN Append(v6, "red") ELSE v6)
    /\ UNCHANGED <<v7, w8, Actor1_crashed, w9, pc, Actor2_crashed>>
    /\ Record(<<[kind |-> "step", actor |-> "Actor1", id |-> self, name |-> "Act17"]>>, FALSE)

Actor1_Crash(self) ==
    /\ ~Actor1_crashed[self]
    /\ Actor1_crashed' = [Actor1_crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<v5, v6, v7, w8, w9, pc, Actor2_crashed>>
    /\ Record(<<>>, FALSE)

Actor2_start(self) ==
    /\ ~Actor2_crashed[self]
    /\ pc[self] = "start"
    /\ self \notin {self}
    /\ IF 1 <= Len(v6)
       THEN /\ \E p20 \in {2} \cup {1, 3}:
                 /\ LET new_v7 == Min({Max({0, -1}), 1})
                    IN  /\ v7' = [v7 EXCEPT ![v5] = new_v7]
                        /\ pc' = [pc EXCEPT ![self] = "s24"]
                        /\ UNCHANGED <<v5, v6, w8, Actor1_crashed, w9, Actor2_crashed>>
                        /\ Record(<<[kind |-> "step", actor |-> "Actor2", id |-> self, name |-> "start"]>>, FALSE)
       ELSE /\ LET new_v7_1 == Min({Max({0, -1}), 1})
               IN  /\ v7' = [v7 EXCEPT ![v5] = new_v7_1]
                   /\ pc' = [pc EXCEPT ![self] = "s24"]
                   /\ UNCHANGED <<v5, v6, w8, Actor1_crashed, w9, Actor2_crashed>>
                   /\ Record(<<[kind |-> "step", actor |-> "Actor2", id |-> self, name |-> "start"]>>, FALSE)

Actor2_s24(self) ==
    /\ ~Actor2_crashed[self]
    /\ pc[self] = "s24"
    /\ (\E x25 \in Elems(v6): self = "red") = TRUE
    /\ LET new_v7_2 == [k27 \in {TRUE, FALSE} |-> Min({Max({v7[FALSE], -1}), 1})]
       IN  /\ \E new_v7_3 \in {[k27 \in {TRUE, FALSE} |-> Min({Max({new_v7_2[FALSE], -1}), 1})]}:
                /\ Assert(new_v7_2 \in [BOOLEAN -> -1..1], "v7 would leave its type")
                /\ v7' = new_v7_3
                /\ pc' = [pc EXCEPT ![self] = "start"]
                /\ UNCHANGED <<v5, v6, w8, Actor1_crashed, w9, Actor2_crashed>>
                /\ Record(<<[kind |-> "step", actor |-> "Actor2", id |-> self, name |-> "s24"]>>, FALSE)

Actor2_process(self) ==
    \/ Actor2_start(self)
    \/ Actor2_s24(self)

Actor2_Crash(self) ==
    /\ ~Actor2_crashed[self]
    /\ Actor2_crashed' = [Actor2_crashed EXCEPT ![self] = TRUE]
    /\ UNCHANGED <<v5, v6, v7, w8, Actor1_crashed, w9, pc>>
    /\ Record(<<>>, FALSE)

Actor2_Restart(self) ==
    /\ Actor2_crashed[self]
    /\ w9' = [w9 EXCEPT ![self] = "green"]
    /\ pc' = [pc EXCEPT ![self] = "start"]
    /\ Actor2_crashed' = [Actor2_crashed EXCEPT ![self] = FALSE]
    /\ UNCHANGED <<v5, v6, v7, w8, Actor1_crashed>>
    /\ Record(<<>>, FALSE)

Next ==
    \/ Act10
    \/ Act12
    \/ \E self \in Actor1: Act17(self)
    \/ \E self \in Actor1: Actor1_Crash(self)
    \/ \E self \in Actor2: Actor2_process(self)
    \/ \E self \in Actor2: Actor2_Crash(self)
    \/ \E self \in Actor2: Actor2_Restart(self)

Spec == Init /\ [][Next]_vars

\* rule 1
rule_1 == (\E e \in Elems(last.events): e.kind = "step" /\ e.name = "Act12" /\ e.actor = none) => (pc["green"] = "start" \/ pc["red"] = "start")

\* rule 2
rule_2 == pc["red"] = "s24" \/ w8["red"] \/ (pc["green"] = "Done" /\ v5)
=========================================================

---- mixed_361.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT rule_1
INVARIANT rule_2
