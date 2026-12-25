-------------------- MODULE work_once --------------------
\* Work once
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
\* The first element of a sequence that fits. SubSeq computes all elements.
First(seq, Fits(_)) ==
    CHOOSE x \in {
        s[CHOOSE i \in DOMAIN s: Fits(s[i]) /\ \A j \in 1..(i - 1): ~Fits(s[j])]:
            s \in {SubSeq(seq, 1, Len(seq))}}: TRUE
\* The last of the results: each comes from the one before and an element.
Fold(seq, start, Step(_, _)) ==
    CHOOSE x \in {
        LET f[i \in 0..Len(s)] ==
            IF i = 0 THEN start ELSE CHOOSE y \in {Step(t, s[i]): t \in {f[i - 1]}}: TRUE
        IN  f[Len(s)]: s \in {SubSeq(seq, 1, Len(seq))}}: TRUE
RECURSIVE SumOver(_, _)
SumOver(f, S) ==
    IF S = {} THEN 0
    ELSE CHOOSE n \in {
        f[p[1]] + SumOver(f, p[2]):
            p \in {LET x == CHOOSE x \in S: TRUE IN <<x, S \ {x}>>}}: TRUE
Sum(fun) == CHOOSE n \in {SumOver(f, DOMAIN f): f \in {fun}}: TRUE
RECURSIVE Closure(_)
Closure(set) ==
    CHOOSE C \in {
        IF p[2] \subseteq p[1] THEN p[1] ELSE Closure(p[1] \cup p[2]):
            p \in {
                <<R, {<<q[1][1], q[2][2]>>: q \in {q \in R \X R: q[1][2] = q[2][1]}}>>:
                    R \in {set}}}: TRUE

VARIABLES x, n, l, e, big, m
vars == <<x, n, l, e, big, m>>

turn(k) == Fold([i \in 1..5 |-> i], 0, LAMBDA t, j: ((t + k) + j) % 4)

TypeOK ==
    /\ x \in 0..3
    /\ n \in 0..2
    /\ Len(l) <= 3 /\ l \in Seq(0..2)
    /\ e \in SUBSET ((0..5) \X (0..5))
    /\ big \in Int
    /\ m \in [0..9 -> BOOLEAN]

Init ==
    /\ x = 0
    /\ n = 0
    /\ l = <<0, 1, 2>>
    /\ e = {<<x_1, x_1 + 1>>: x_1 \in 0..4}
    /\ big = 0
    /\ m = [x_1 \in 0..9 |-> FALSE]

InFold ==
    /\ n < 2
    /\ LET new_x == Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 1 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + x) + j) % 4 ELSE t)
       IN  /\ \E new_x_1 \in {Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 2 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + new_x) + j) % 4 ELSE t)}:
                /\ Assert(new_x \in 0..3, "x would leave its type")
                /\ LET new_x_2 == Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 3 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + new_x_1) + j) % 4 ELSE t)
                   IN  /\ Assert(new_x_1 \in 0..3, "x would leave its type")
                       /\ \E new_x_3 \in {Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 4 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + new_x_2) + j) % 4 ELSE t)}:
                            /\ Assert(new_x_2 \in 0..3, "x would leave its type")
                            /\ LET new_x_4 == Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 5 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + new_x_3) + j) % 4 ELSE t)
                               IN  /\ Assert(new_x_3 \in 0..3, "x would leave its type")
                                   /\ \E new_x_5 \in {Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 6 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + new_x_4) + j) % 4 ELSE t)}:
                                        /\ Assert(new_x_4 \in 0..3, "x would leave its type")
                                        /\ LET new_x_6 == Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 7 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + new_x_5) + j) % 4 ELSE t)
                                           IN  /\ Assert(new_x_5 \in 0..3, "x would leave its type")
                                               /\ \E new_x_7 \in {Fold([i \in 1..10 |-> i], 0, LAMBDA t, j: IF j + 8 >= 0 /\ j <= 10 /\ t < 1000 THEN ((t + new_x_6) + j) % 4 ELSE t)}:
                                                    /\ Assert(new_x_6 \in 0..3, "x would leave its type")
                                                    /\ x' = new_x_7
                                                    /\ n' = n + 1
                                                    /\ UNCHANGED <<l, e, big, m>>

InSum ==
    /\ n < 2
    /\ LET new_x == Sum([j \in 1..4 |-> IF (j + 1 >= 0 /\ j <= 4 /\ j * 1 < 1000000) THEN (x + j) % 4 ELSE 0]) % 4
       IN  /\ \E new_x_1 \in {Sum([j \in 1..4 |-> IF (j + 2 >= 0 /\ j <= 4 /\ j * 2 < 1000000) THEN (new_x + j) % 4 ELSE 0]) % 4}:
                /\ LET new_x_2 == Sum([j \in 1..4 |-> IF (j + 3 >= 0 /\ j <= 4 /\ j * 3 < 1000000) THEN (new_x_1 + j) % 4 ELSE 0]) % 4
                   IN  /\ \E new_x_3 \in {Sum([j \in 1..4 |-> IF (j + 4 >= 0 /\ j <= 4 /\ j * 4 < 1000000) THEN (new_x_2 + j) % 4 ELSE 0]) % 4}:
                            /\ LET new_x_4 == Sum([j \in 1..4 |-> IF (j + 5 >= 0 /\ j <= 4 /\ j * 5 < 1000000) THEN (new_x_3 + j) % 4 ELSE 0]) % 4
                               IN  /\ \E new_x_5 \in {Sum([j \in 1..4 |-> IF (j + 6 >= 0 /\ j <= 4 /\ j * 6 < 1000000) THEN (new_x_4 + j) % 4 ELSE 0]) % 4}:
                                        /\ LET new_x_6 == Sum([j \in 1..4 |-> IF (j + 7 >= 0 /\ j <= 4 /\ j * 7 < 1000000) THEN (new_x_5 + j) % 4 ELSE 0]) % 4
                                           IN  /\ \E new_x_7 \in {Sum([j \in 1..4 |-> IF (j + 8 >= 0 /\ j <= 4 /\ j * 8 < 1000000) THEN (new_x_6 + j) % 4 ELSE 0]) % 4}:
                                                    /\ x' = new_x_7
                                                    /\ n' = n + 1
                                                    /\ UNCHANGED <<l, e, big, m>>

Lists ==
    /\ n < 2
    /\ LET new_l == Fold(l, <<>>, LAMBDA r, y: IF y + 1 >= 0 /\ y <= 10 /\ 1 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
       IN  /\ \E new_l_1 \in {Fold(new_l, <<>>, LAMBDA r, y: IF y + 2 >= 0 /\ y <= 10 /\ 2 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                /\ Assert(Len(new_l) <= 3 /\ new_l \in Seq(0..2), "l would leave its type")
                /\ LET new_l_2 == Fold(new_l_1, <<>>, LAMBDA r, y: IF y + 3 >= 0 /\ y <= 10 /\ 3 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                   IN  /\ Assert(Len(new_l_1) <= 3 /\ new_l_1 \in Seq(0..2), "l would leave its type")
                       /\ \E new_l_3 \in {Fold(new_l_2, <<>>, LAMBDA r, y: IF y + 4 >= 0 /\ y <= 10 /\ 4 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                            /\ Assert(Len(new_l_2) <= 3 /\ new_l_2 \in Seq(0..2), "l would leave its type")
                            /\ LET new_l_4 == Fold(new_l_3, <<>>, LAMBDA r, y: IF y + 5 >= 0 /\ y <= 10 /\ 5 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                               IN  /\ Assert(Len(new_l_3) <= 3 /\ new_l_3 \in Seq(0..2), "l would leave its type")
                                   /\ \E new_l_5 \in {Fold(new_l_4, <<>>, LAMBDA r, y: IF y + 6 >= 0 /\ y <= 10 /\ 6 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                        /\ Assert(Len(new_l_4) <= 3 /\ new_l_4 \in Seq(0..2), "l would leave its type")
                                        /\ LET new_l_6 == Fold(new_l_5, <<>>, LAMBDA r, y: IF y + 7 >= 0 /\ y <= 10 /\ 7 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                                           IN  /\ Assert(Len(new_l_5) <= 3 /\ new_l_5 \in Seq(0..2), "l would leave its type")
                                               /\ \E new_l_7 \in {Fold(new_l_6, <<>>, LAMBDA r, y: IF y + 8 >= 0 /\ y <= 10 /\ 8 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                                    /\ Assert(Len(new_l_6) <= 3 /\ new_l_6 \in Seq(0..2), "l would leave its type")
                                                    /\ LET new_l_8 == Fold(new_l_7, <<>>, LAMBDA r, y: IF y + 9 >= 0 /\ y <= 10 /\ 9 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                                                       IN  /\ Assert(Len(new_l_7) <= 3 /\ new_l_7 \in Seq(0..2), "l would leave its type")
                                                           /\ \E new_l_9 \in {Fold(new_l_8, <<>>, LAMBDA r, y: IF y + 10 >= 0 /\ y <= 10 /\ 10 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                                                /\ Assert(Len(new_l_8) <= 3 /\ new_l_8 \in Seq(0..2), "l would leave its type")
                                                                /\ LET new_l_10 == Fold(new_l_9, <<>>, LAMBDA r, y: IF y + 11 >= 0 /\ y <= 10 /\ 11 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                                                                   IN  /\ Assert(Len(new_l_9) <= 3 /\ new_l_9 \in Seq(0..2), "l would leave its type")
                                                                       /\ \E new_l_11 \in {Fold(new_l_10, <<>>, LAMBDA r, y: IF y + 12 >= 0 /\ y <= 10 /\ 12 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                                                            /\ Assert(Len(new_l_10) <= 3 /\ new_l_10 \in Seq(0..2), "l would leave its type")
                                                                            /\ LET new_l_12 == Fold(new_l_11, <<>>, LAMBDA r, y: IF y + 13 >= 0 /\ y <= 10 /\ 13 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                                                                               IN  /\ Assert(Len(new_l_11) <= 3 /\ new_l_11 \in Seq(0..2), "l would leave its type")
                                                                                   /\ \E new_l_13 \in {Fold(new_l_12, <<>>, LAMBDA r, y: IF y + 14 >= 0 /\ y <= 10 /\ 14 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                                                                        /\ Assert(Len(new_l_12) <= 3 /\ new_l_12 \in Seq(0..2), "l would leave its type")
                                                                                        /\ LET new_l_14 == Fold(new_l_13, <<>>, LAMBDA r, y: IF y + 15 >= 0 /\ y <= 10 /\ 15 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                                                                                           IN  /\ Assert(Len(new_l_13) <= 3 /\ new_l_13 \in Seq(0..2), "l would leave its type")
                                                                                               /\ \E new_l_15 \in {Fold(new_l_14, <<>>, LAMBDA r, y: IF y + 16 >= 0 /\ y <= 10 /\ 16 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                                                                                    /\ Assert(Len(new_l_14) <= 3 /\ new_l_14 \in Seq(0..2), "l would leave its type")
                                                                                                    /\ LET new_l_16 == Fold(new_l_15, <<>>, LAMBDA r, y: IF y + 17 >= 0 /\ y <= 10 /\ 17 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                                                                                                       IN  /\ Assert(Len(new_l_15) <= 3 /\ new_l_15 \in Seq(0..2), "l would leave its type")
                                                                                                           /\ \E new_l_17 \in {Fold(new_l_16, <<>>, LAMBDA r, y: IF y + 18 >= 0 /\ y <= 10 /\ 18 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                                                                                                /\ Assert(Len(new_l_16) <= 3 /\ new_l_16 \in Seq(0..2), "l would leave its type")
                                                                                                                /\ LET new_l_18 == Fold(new_l_17, <<>>, LAMBDA r, y: IF y + 19 >= 0 /\ y <= 10 /\ 19 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)
                                                                                                                   IN  /\ Assert(Len(new_l_17) <= 3 /\ new_l_17 \in Seq(0..2), "l would leave its type")
                                                                                                                       /\ \E new_l_19 \in {Fold(new_l_18, <<>>, LAMBDA r, y: IF y + 20 >= 0 /\ y <= 10 /\ 20 <= 24 THEN <<(y + 1) % 3>> \o r ELSE r)}:
                                                                                                                            /\ Assert(Len(new_l_18) <= 3 /\ new_l_18 \in Seq(0..2), "l would leave its type")
                                                                                                                            /\ n' = n + 1
                                                                                                                            /\ l' = new_l_19
                                                                                                                            /\ UNCHANGED <<x, e, big, m>>

Short ==
    /\ n < 2
    /\ LET new_x == Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + x) + a) + 1) % 4)
       IN  /\ \E new_x_1 \in {Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + new_x) + a) + 2) % 4)}:
                /\ Assert(new_x \in 0..3, "x would leave its type")
                /\ LET new_x_2 == Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + new_x_1) + a) + 3) % 4)
                   IN  /\ Assert(new_x_1 \in 0..3, "x would leave its type")
                       /\ \E new_x_3 \in {Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + new_x_2) + a) + 4) % 4)}:
                            /\ Assert(new_x_2 \in 0..3, "x would leave its type")
                            /\ LET new_x_4 == Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + new_x_3) + a) + 5) % 4)
                               IN  /\ Assert(new_x_3 \in 0..3, "x would leave its type")
                                   /\ \E new_x_5 \in {Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + new_x_4) + a) + 6) % 4)}:
                                        /\ Assert(new_x_4 \in 0..3, "x would leave its type")
                                        /\ LET new_x_6 == Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + new_x_5) + a) + 7) % 4)
                                           IN  /\ Assert(new_x_5 \in 0..3, "x would leave its type")
                                               /\ \E new_x_7 \in {Fold([i \in 1..30 |-> i], 0, LAMBDA t, a: (((t + new_x_6) + a) + 8) % 4)}:
                                                    /\ Assert(new_x_6 \in 0..3, "x would leave its type")
                                                    /\ x' = new_x_7
                                                    /\ n' = n + 1
                                                    /\ UNCHANGED <<l, e, big, m>>

Pairs ==
    /\ n < 2 /\ Cardinality(Closure(Closure(Closure(e)))) = 15
    /\ LET new_x == Min({Max({Min({Max({x, 1 % 3}), 2}), Min({3, x})}), Max({x, 1})})
       IN  /\ \E new_x_1 \in {Min({Max({Min({Max({new_x, 2 % 3}), 2}), Min({3, new_x})}), Max({new_x, 1})})}:
                /\ LET new_x_2 == Min({Max({Min({Max({new_x_1, 3 % 3}), 2}), Min({3, new_x_1})}), Max({new_x_1, 1})})
                   IN  /\ \E new_x_3 \in {Min({Max({Min({Max({new_x_2, 4 % 3}), 2}), Min({3, new_x_2})}), Max({new_x_2, 1})})}:
                            /\ LET new_x_4 == Min({Max({Min({Max({new_x_3, 5 % 3}), 2}), Min({3, new_x_3})}), Max({new_x_3, 1})})
                               IN  /\ \E new_x_5 \in {Min({Max({Min({Max({new_x_4, 6 % 3}), 2}), Min({3, new_x_4})}), Max({new_x_4, 1})})}:
                                        /\ x' = new_x_5
                                        /\ n' = n + 1
                                        /\ UNCHANGED <<l, e, big, m>>

Calls ==
    /\ n < 2
    /\ LET new_x == turn(x)
       IN  /\ \E new_x_1 \in {turn(new_x)}:
                /\ Assert(new_x \in 0..3, "x would leave its type")
                /\ LET new_x_2 == turn(new_x_1)
                   IN  /\ Assert(new_x_1 \in 0..3, "x would leave its type")
                       /\ \E new_x_3 \in {turn(new_x_2)}:
                            /\ Assert(new_x_2 \in 0..3, "x would leave its type")
                            /\ LET new_x_4 == turn(new_x_3)
                               IN  /\ Assert(new_x_3 \in 0..3, "x would leave its type")
                                   /\ \E new_x_5 \in {turn(new_x_4)}:
                                        /\ Assert(new_x_4 \in 0..3, "x would leave its type")
                                        /\ LET new_x_6 == turn(new_x_5)
                                           IN  /\ Assert(new_x_5 \in 0..3, "x would leave its type")
                                               /\ \E new_x_7 \in {turn(new_x_6)}:
                                                    /\ Assert(new_x_6 \in 0..3, "x would leave its type")
                                                    /\ LET new_x_8 == turn(new_x_7)
                                                       IN  /\ Assert(new_x_7 \in 0..3, "x would leave its type")
                                                           /\ x' = new_x_8
                                                           /\ n' = n + 1
                                                           /\ UNCHANGED <<l, e, big, m>>

Ends ==
    /\ n < 2
    /\ LET new_big == Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, big}) + (IF j = 1 THEN 1 ELSE 0))
       IN  /\ IF (n = 0 \/ 1 # 3) => new_big \in -8..8
              THEN /\ \E new_big_1 \in {IF (n = 0 \/ 2 # 3) THEN Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, IF n = 0 \/ 1 # 3 THEN new_big ELSE big}) + (IF j = 2 THEN 1 ELSE 0)) ELSE none}:
                        /\ IF (n = 0 \/ 2 # 3) => new_big_1 \in -8..8
                           THEN /\ \E new_big_2 \in {IF (n = 0 \/ 3 # 3) THEN Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big}) + (IF j = 3 THEN 1 ELSE 0)) ELSE none}:
                                     /\ IF (n = 0 \/ 3 # 3) => new_big_2 \in -8..8
                                        THEN /\ \E new_big_3 \in {IF (n = 0 \/ 4 # 3) THEN Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, IF n = 0 \/ 3 # 3 THEN new_big_2 ELSE IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big}) + (IF j = 4 THEN 1 ELSE 0)) ELSE none}:
                                                  /\ IF (n = 0 \/ 4 # 3) => new_big_3 \in -8..8
                                                     THEN /\ \E new_big_4 \in {IF (n = 0 \/ 5 # 3) THEN Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, IF n = 0 \/ 4 # 3 THEN new_big_3 ELSE IF n = 0 \/ 3 # 3 THEN new_big_2 ELSE IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big}) + (IF j = 5 THEN 1 ELSE 0)) ELSE none}:
                                                               /\ IF (n = 0 \/ 5 # 3) => new_big_4 \in -8..8
                                                                  THEN /\ \E new_big_5 \in {IF (n = 0 \/ 6 # 3) THEN Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, IF n = 0 \/ 5 # 3 THEN new_big_4 ELSE IF n = 0 \/ 4 # 3 THEN new_big_3 ELSE IF n = 0 \/ 3 # 3 THEN new_big_2 ELSE IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big}) + (IF j = 6 THEN 1 ELSE 0)) ELSE none}:
                                                                            /\ IF (n = 0 \/ 6 # 3) => new_big_5 \in -8..8
                                                                               THEN /\ \E new_big_6 \in {IF (n = 0 \/ 7 # 3) THEN Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, IF n = 0 \/ 6 # 3 THEN new_big_5 ELSE IF n = 0 \/ 5 # 3 THEN new_big_4 ELSE IF n = 0 \/ 4 # 3 THEN new_big_3 ELSE IF n = 0 \/ 3 # 3 THEN new_big_2 ELSE IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big}) + (IF j = 7 THEN 1 ELSE 0)) ELSE none}:
                                                                                         /\ IF (n = 0 \/ 7 # 3) => new_big_6 \in -8..8
                                                                                            THEN /\ \E new_big_7 \in {IF (n = 0 \/ 8 # 3) THEN Fold([i \in 1..8 |-> i], 0, LAMBDA t, j: Max({t, IF n = 0 \/ 7 # 3 THEN new_big_6 ELSE IF n = 0 \/ 6 # 3 THEN new_big_5 ELSE IF n = 0 \/ 5 # 3 THEN new_big_4 ELSE IF n = 0 \/ 4 # 3 THEN new_big_3 ELSE IF n = 0 \/ 3 # 3 THEN new_big_2 ELSE IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big}) + (IF j = 8 THEN 1 ELSE 0)) ELSE none}:
                                                                                                      /\ LET new_big_8 == IF n = 0 \/ 8 # 3 THEN new_big_7 ELSE IF n = 0 \/ 7 # 3 THEN new_big_6 ELSE IF n = 0 \/ 6 # 3 THEN new_big_5 ELSE IF n = 0 \/ 5 # 3 THEN new_big_4 ELSE IF n = 0 \/ 4 # 3 THEN new_big_3 ELSE IF n = 0 \/ 3 # 3 THEN new_big_2 ELSE IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big
                                                                                                             new_big_9 == IF n = 0 \/ 8 # 3 THEN new_big_7 ELSE IF n = 0 \/ 7 # 3 THEN new_big_6 ELSE IF n = 0 \/ 6 # 3 THEN new_big_5 ELSE IF n = 0 \/ 5 # 3 THEN new_big_4 ELSE IF n = 0 \/ 4 # 3 THEN new_big_3 ELSE IF n = 0 \/ 3 # 3 THEN new_big_2 ELSE IF n = 0 \/ 2 # 3 THEN new_big_1 ELSE IF n = 0 \/ 1 # 3 THEN new_big ELSE big
                                                                                                         IN  /\ IF (n = 0 \/ 8 # 3) => new_big_7 \in -8..8
                                                                                                                THEN /\ n' = n + 1
                                                                                                                     /\ big' = 0
                                                                                                                     /\ UNCHANGED <<x, l, e, m>>
                                                                                                                ELSE UNCHANGED vars
                                                                                            ELSE UNCHANGED vars
                                                                               ELSE UNCHANGED vars
                                                                  ELSE UNCHANGED vars
                                                     ELSE UNCHANGED vars
                                        ELSE UNCHANGED vars
                           ELSE UNCHANGED vars
              ELSE UNCHANGED vars

Places ==
    /\ n < 2 /\ ~m[0]
    /\ LET at == First([i \in 1..10 |-> i - 1], LAMBDA k: ~m[k])
       IN  /\ \E at_1 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE][k])}:
                /\ \E at_2 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE, ![at_1] = TRUE][k])}:
                     /\ \E at_3 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE, ![at_1] = TRUE, ![at_2] = TRUE][k])}:
                          /\ \E at_4 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE, ![at_1] = TRUE, ![at_2] = TRUE, ![at_3] = TRUE][k])}:
                               /\ \E at_5 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE, ![at_1] = TRUE, ![at_2] = TRUE, ![at_3] = TRUE, ![at_4] = TRUE][k])}:
                                    /\ \E at_6 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE, ![at_1] = TRUE, ![at_2] = TRUE, ![at_3] = TRUE, ![at_4] = TRUE, ![at_5] = TRUE][k])}:
                                         /\ \E at_7 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE, ![at_1] = TRUE, ![at_2] = TRUE, ![at_3] = TRUE, ![at_4] = TRUE, ![at_5] = TRUE, ![at_6] = TRUE][k])}:
                                              /\ \E at_8 \in {First([i \in 1..10 |-> i - 1], LAMBDA k: ~[m EXCEPT ![at] = TRUE, ![at_1] = TRUE, ![at_2] = TRUE, ![at_3] = TRUE, ![at_4] = TRUE, ![at_5] = TRUE, ![at_6] = TRUE, ![at_7] = TRUE][k])}:
                                                   /\ LET new_m == [k \in 0..9 |-> FALSE]
                                                      IN  /\ n' = n + 1
                                                          /\ m' = new_m
                                                          /\ UNCHANGED <<x, l, e, big>>

Next ==
    \/ InFold
    \/ InSum
    \/ Lists
    \/ Short
    \/ Pairs
    \/ Calls
    \/ Ends
    \/ Places

Fairness ==
    /\ WF_vars(InFold)
    /\ WF_vars(InSum)
    /\ WF_vars(Lists)
    /\ WF_vars(Short)
    /\ WF_vars(Pairs)
    /\ WF_vars(Calls)
    /\ WF_vars(Ends)
    /\ WF_vars(Places)

Spec == Init /\ [][Next]_vars /\ Fairness

\* the end
the_end == <>(n = 2)

\* all
all == Len(l) = 3
=========================================================

---- work_once.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT all
PROPERTY the_end
