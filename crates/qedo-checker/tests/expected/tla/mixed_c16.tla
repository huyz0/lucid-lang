-------------------- MODULE mixed_c16 --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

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

VARIABLES t, m, s, k
vars == <<t, m, s, k>>

TypeOK ==
    /\ t.p \in (0..1) \X {"a1", "b1"} /\ (Len(t.q) <= 2 /\ (\A i \in DOMAIN t.q: Len(t.q[i]) <= 2 /\ t.q[i] \in Seq(0..1)))
    /\ m \in [(0..1) \X {"a1", "b1"} -> 0..2]
    /\ s \in SUBSET ({"a1", "b1"} \X {"a1", "b1"})
    /\ k \in 0..9

Init ==
    /\ t = [p |-> <<0, "a1">>, q |-> <<<<0>>, <<>>>>]
    /\ m = (<<1, "b1">> :> 0) @@ (<<1, "a1">> :> 2) @@ (<<0, "b1">> :> 1) @@ (<<0, "a1">> :> 0)
    /\ s = {<<x, x_1>> \in ({"a1", "b1"}) \X ({"a1", "b1"}): x # x_1}
    /\ k = 0

A ==
    /\ \E i \in 0..1:
         /\ \E n \in {"a1", "b1"}:
              /\ LET new_t == IF Len([t EXCEPT !.p = <<i, n>>].q[i + 1]) < 2 THEN Append([t EXCEPT !.p = <<i, n>>].q[i + 1], i) ELSE <<>>
                 IN  /\ Assert(i + 1 \in DOMAIN [t EXCEPT !.p = <<i, n>>].q, "t has no such place")
                     /\ t' = [t EXCEPT !.p = <<i, n>>, !.q[i + 1] = new_t]
                     /\ m' = [m EXCEPT ![<<i, n>>] = (m[<<i, n>>] + 1) % 3]
                     /\ UNCHANGED <<s, k>>

B ==
    /\ LET new_s == {<<y, x>>: <<x, y>> \in {<<x, y>> \in ({"a1", "b1"}) \X ({"a1", "b1"}): <<x, y>> \in s \/ x = t.p[2]}}
           new_k == Sum([<<x, y>> \in (0..2) \X (0..2) |-> IF x < y THEN x * y ELSE 0]) + Len([t EXCEPT !.p[1] = 1 - t.p[1]].q[1])
       IN  /\ t' = [t EXCEPT !.p[1] = 1 - t.p[1]]
           /\ m' = [m EXCEPT ![[t EXCEPT !.p[1] = 1 - t.p[1]].p] = Cardinality(new_s) % 3]
           /\ s' = new_s
           /\ k' = new_k

C ==
    /\ k > 5
    /\ LET new_k == (Sum([i \in DOMAIN t.q |-> LET e == t.q[i] IN Len(e)]) + Cardinality({<<a, b>> \in (s) \X (s): a # b})) + Max({0} \cup {m[q]: q \in DOMAIN m})
       IN  /\ t' = [t EXCEPT !.q = LET s_1 == t.q IN [i \in DOMAIN s_1 |-> LET e == s_1[i] IN IF e # <<>> THEN Tail(e) ELSE <<1>>]]
           /\ k' = new_k
           /\ UNCHANGED <<m, s>>

Next ==
    \/ A
    \/ B
    \/ C

Spec == Init /\ [][Next]_vars

\* a
a_2 == ~(k = 9)

\* b
b_2 == \A e \in Elems(t.q): Len(e) <= 2 /\ (\A v \in Elems(e): v \in 0..1)

\* c
\* Possible if TLC finds this violated.
c == TypeOK => ~(\E x, y \in DOMAIN m: x # y /\ (m[x] = 2 /\ m[y] = 2 /\ k = 7))

\* d
d == m[t.p] = 0 \/ m # <<>>
=========================================================

---- mixed_c16.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT a_2
INVARIANT b_2
INVARIANT d

---- mixed_c16_c.cfg: c
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
CONSTRAINT TypeOK
INVARIANT c
