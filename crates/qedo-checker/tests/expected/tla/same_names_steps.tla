-------------------- MODULE same_names_steps --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

Min(set) ==
    CHOOSE x \in {CHOOSE m \in S: \A n \in S: m <= n: S \in {set}}: TRUE
Q == {1}

VARIABLES s, n, m, h, pc, alive, loop, i
vars == <<s, n, m, h, pc, alive, loop, i>>

h_of(q) == h[q]

TypeOK ==
    /\ s \in SUBSET (0..2)
    /\ n \in 0..3
    /\ m \in [0..2 -> 0..2]
    /\ h \in [Q -> SUBSET (0..2)]
    /\ alive \in [Q -> BOOLEAN]

Init ==
    /\ s = {0, 1, 2}
    /\ n = 0
    /\ m = [x \in 0..2 |-> 0]
    /\ h = [self \in Q |-> {}]
    /\ pc = [self \in Q |-> "start"]
    /\ alive = [self \in Q |-> FALSE]
    /\ loop = [self \in Q |-> none]
    /\ i = [self \in Q |-> none]

Loop ==
    /\ LET all == {x \in s: x > 1}
           x_1 == Min({y \in s: y >= 0} \cup {0})
           x_2 == Min({y \in s: y >= 1} \cup {1})
           x_3 == Min({y \in s: y >= 2} \cup {2})
           new_n == ((IF 1 \in all THEN ((IF 0 \in all THEN (n + x_1) % 4 ELSE n) + x_2) % 4 ELSE IF 0 \in all THEN (n + x_1) % 4 ELSE n) + x_3) % 4
       IN  /\ \E new_s \in {s \ {IF 2 \in all THEN new_n ELSE IF 1 \in all THEN ((IF 0 \in all THEN (n + x_1) % 4 ELSE n) + x_2) % 4 ELSE IF 0 \in all THEN (n + x_1) % 4 ELSE n}}:
                /\ s' = new_s
                /\ n' = (IF 2 \in all THEN new_n ELSE IF 1 \in all THEN ((IF 0 \in all THEN (n + x_1) % 4 ELSE n) + x_2) % 4 ELSE IF 0 \in all THEN (n + x_1) % 4 ELSE n)
                /\ UNCHANGED <<m, h, pc, alive, loop, i>>

Place ==
    /\ m' = [m EXCEPT ![Min({2, 1})] = (Cardinality({i_1 \in s: i_1 > 0 /\ i_1 < 2 /\ n > 0}) + Cardinality({k \in s: k < n /\ k > 0})) % 3]
    /\ UNCHANGED <<s, n, h, pc, alive, loop, i>>

Start ==
    /\ (\E c \in Q: ~alive[c]) = TRUE
    /\ LET new_1 == Min({c \in Q: ~alive[c]})
       IN  /\ h' = [h EXCEPT ![new_1] = {new \in s: new > 1}]
           /\ alive' = [alive EXCEPT ![new_1] = TRUE]
           /\ UNCHANGED <<s, n, m, pc, loop, i>>

Q_start(self) ==
    /\ alive[self]
    /\ pc[self] = "start"
    /\ LET all == {x \in s: x > 0}
       IN  /\ IF 0 \in all
              THEN /\ \E new_loop \in {SelectSeq(<<1, 2>>, LAMBDA x: x \in all)}:
                        /\ h' = [h EXCEPT ![self] = h[self] \cup {0}]
                        /\ pc' = [pc EXCEPT ![self] = "next_"]
                        /\ loop' = [loop EXCEPT ![self] = new_loop]
                        /\ i' = [i EXCEPT ![self] = 0]
                        /\ UNCHANGED <<s, n, m, alive>>
              ELSE /\ IF 1 \in all
                      THEN /\ \E new_loop_1 \in {SelectSeq(<<2>>, LAMBDA x: x \in all)}:
                                /\ h' = [h EXCEPT ![self] = h[self] \cup {1}]
                                /\ pc' = [pc EXCEPT ![self] = "next_"]
                                /\ loop' = [loop EXCEPT ![self] = new_loop_1]
                                /\ i' = [i EXCEPT ![self] = 1]
                                /\ UNCHANGED <<s, n, m, alive>>
                      ELSE /\ IF 2 \in all
                              THEN /\ \E new_loop_2 \in {SelectSeq(<<>>, LAMBDA x: x \in all)}:
                                        /\ h' = [h EXCEPT ![self] = h[self] \cup {2}]
                                        /\ pc' = [pc EXCEPT ![self] = "next_"]
                                        /\ loop' = [loop EXCEPT ![self] = new_loop_2]
                                        /\ i' = [i EXCEPT ![self] = 2]
                                        /\ UNCHANGED <<s, n, m, alive>>
                              ELSE /\ h' = [h EXCEPT ![self] = {}]
                                   /\ pc' = [pc EXCEPT ![self] = "start"]
                                   /\ alive' = [alive EXCEPT ![self] = FALSE]
                                   /\ loop' = [loop EXCEPT ![self] = none]
                                   /\ i' = [i EXCEPT ![self] = none]
                                   /\ UNCHANGED <<s, n, m>>

Q_next_(self) ==
    /\ alive[self]
    /\ pc[self] = "next_"
    /\ IF loop[self] = <<>>
       THEN /\ h' = [h EXCEPT ![self] = {}]
            /\ pc' = [pc EXCEPT ![self] = "start"]
            /\ alive' = [alive EXCEPT ![self] = FALSE]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ i' = [i EXCEPT ![self] = none]
            /\ UNCHANGED <<s, n, m>>
       ELSE /\ h' = [h EXCEPT ![self] = h[self] \cup {Head(loop[self])}]
            /\ pc' = [pc EXCEPT ![self] = "next_"]
            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
            /\ i' = [i EXCEPT ![self] = Head(loop[self])]
            /\ UNCHANGED <<s, n, m, alive>>

Q_process(self) ==
    \/ Q_start(self)
    \/ Q_next_(self)

Next ==
    \/ Loop
    \/ Place
    \/ Start
    \/ \E self \in Q: Q_process(self)

Spec == Init /\ [][Next]_vars

\* n
n_2 == n <= 3

\* h
h_2 == Cardinality(h_of(1)) <= 3
================================================================

---- same_names_steps.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT n_2
INVARIANT h_2
