-------------------- MODULE mixed_c07 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

NameOrder == <<"red", "green", "blue">>
Abs(n) == IF n < 0 THEN -n ELSE n
\* Division that rounds towards zero.
Quot(n, d) ==
    LET q == (IF n < 0 THEN -n ELSE n) \div (IF d < 0 THEN -d ELSE d)
    IN  IF (n < 0) = (d < 0) THEN q ELSE -q
Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Max(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m >= n: S \in {set}}: TRUE
Before(a, b) ==
    \E i, j \in DOMAIN NameOrder:
        i < j /\ NameOrder[i] = a /\ NameOrder[j] = b
\* The members of a set as a sequence.
Sorted(set, Less(_, _)) ==
    CHOOSE s \in {
        [i \in 1..Cardinality(S) |->
            CHOOSE x \in S: Cardinality({y \in S: Less(y, x)}) = i - 1]: S \in {set}}: TRUE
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

VARIABLES i, a, l, s, ss, z
vars == <<i, a, l, s, ss, z>>

TypeOK ==
    /\ i \in 0..5
    /\ a \in -9..9
    /\ Len(l) <= 6 /\ l \in Seq(-9..9)
    /\ s \in SUBSET ({"red", "green", "blue"} \X BOOLEAN)
    /\ ss \in SUBSET (SUBSET (0..2))
    /\ z \in [-1..1 -> {"red", "green", "blue"} \cup {none}]

Init ==
    /\ i = 0
    /\ a = 0
    /\ l = <<>>
    /\ s = {}
    /\ ss = {}
    /\ z = [x \in (-1)..1 |-> none]

A ==
    /\ LET new_l == LET s_1 == SelectSeq([i_1 \in 1..((((i + 1) % 6) - 1) - (-2)) |-> (-2) + i_1 - 1], LAMBDA x: x # 0) IN [i_1 \in DOMAIN s_1 |-> LET x_1 == s_1[i_1] IN x_1 * (-1)]
       IN  /\ i' = (i + 1) % 6
           /\ a' = Quot(((i + 1) % 6) - 3, 2) + ((2 - ((i + 1) % 6)) % 3)
           /\ l' = new_l
           /\ s' = {<<"red", (i + 1) % 6 > 2>>, <<"blue", FALSE>>}
           /\ ss' = SUBSET {0, ((i + 1) % 6) % 3}
           /\ z' = [z EXCEPT ![(((i + 1) % 6) % 3) - 1] = IF (i + 1) % 6 > 3 THEN "red" ELSE none]

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* a
a_2 == a >= -2

\* b
b == l = <<>> \/ l[Len(l)] <= Head(l)

\* c
c == s = {} \/ Sorted(s, LAMBDA a_1, b_1: Before(a_1[1], b_1[1]) \/ (a_1[1] = b_1[1] /\ (~a_1[2] /\ b_1[2])))[1][1] = "red"

\* c2
c2 == s = {} \/ Sorted(s, LAMBDA a_1, b_1: Before(b_1[1], a_1[1]) \/ (b_1[1] = a_1[1] /\ (~b_1[2] /\ a_1[2])))[1] = <<"blue", FALSE>>

\* d
d == ss = {} \/ {} \in ss

\* e
e == Cardinality(ss) \in {0, 2, 4}

\* f
f == Min({-1, a}) = -1

\* g
g == Sum([i_1 \in DOMAIN l |-> LET x == l[i_1] IN x]) <= 3

\* h
h == Cardinality({<<i_1, i_2>> \in (DOMAIN l) \X (DOMAIN l): LET x == l[i_1] y == l[i_2] IN x < y}) <= 6

\* i
i_3 == \A k \in DOMAIN z: z[k] # none => z[k] = "red"

\* j
j == (LET ks == Sorted(DOMAIN z, LAMBDA a_1, b_1: a_1 < b_1) IN [i_1 \in DOMAIN ks |-> z[ks[i_1]]]) = <<z[-1], z[0], z[1]>>

\* k
k_2 == Abs(a) * (-1) <= 0 - a

\* l
l_2 == <<0, i % 3>> \in Closure({<<0, 1>>, <<1, 2>>})

\* m
m == ~(<<2, i % 3>> \in Closure({<<0, 1>>, <<1, 2>>}))

\* n
n == Max({a, i, -3}) = Max({a, i})

\* o
o == Cardinality(Closure({<<0, 1>>, <<1, 2>>, <<2, i % 3>>})) >= 5

\* p
p == (-a) + (-i) <= 3 - (-2)

\* q
q == 1 - (2 - i) = i - 1

\* r
r == 7 - (((i \div 2) * 2) % 3) >= 5

\* s
s_2 == (i % 2 = 0) = ((i \div 2) * 2 = i)
=========================================================

---- mixed_c07.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a_2
INVARIANT b
INVARIANT c
INVARIANT c2
INVARIANT d
INVARIANT e
INVARIANT f
INVARIANT g
INVARIANT h
INVARIANT i_3
INVARIANT j
INVARIANT k_2
INVARIANT l_2
INVARIANT m
INVARIANT n
INVARIANT o
INVARIANT p
INVARIANT q
INVARIANT r
INVARIANT s_2
