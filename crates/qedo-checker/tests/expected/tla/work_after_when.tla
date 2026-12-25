-------------------- MODULE work_after_when --------------------
\* Work after when
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

\* The last of the results: each comes from the one before and an element.
Fold(seq, start, Step(_, _)) ==
    CHOOSE x \in {
        LET f[i \in 0..Len(s)] ==
            IF i = 0 THEN start ELSE CHOOSE y \in {Step(t, s[i]): t \in {f[i - 1]}}: TRUE
        IN  f[Len(s)]: s \in {SubSeq(seq, 1, Len(seq))}}: TRUE

VARIABLES l, x, n, once, free, out
vars == <<l, x, n, once, free, out>>

turn(k) == Fold(<<1, 2, 3>>, 0, LAMBDA t, j: ((t + k) + j) % 4)

TypeOK ==
    /\ Len(l) <= 2 /\ l \in Seq(0..3)
    /\ x \in 0..3
    /\ n \in 0..2
    /\ Len(once) <= 1 /\ once \in Seq(0..3)
    /\ free \in BOOLEAN
    /\ Len(out) <= 1 /\ out \in Seq(0..3)

Init ==
    /\ l = <<>>
    /\ x = 0
    /\ n = 0
    /\ once = <<2>>
    /\ free = FALSE
    /\ out = <<>>

Fill ==
    /\ Len(l) < 2
    /\ l' = l \o <<x>>
    /\ UNCHANGED <<x, n, once, free, out>>

Free ==
    /\ free' = (~free)
    /\ UNCHANGED <<l, x, n, once, out>>

Take ==
    /\ n < 2
    /\ LET new_x == turn((x + l[1]) % 4)
       IN  /\ \E new_x_1 \in {IF (~free \/ 1 = 2) /\ Len(l) >= 1 - 1 /\ l # <<>> THEN turn((new_x + l[1]) % 4) ELSE none}:
                /\ ((~free \/ 1 = 2) => Len(l) >= 1 - 1)
                /\ ((~free \/ 1 = 2) => l # <<>>)
                /\ ((~free \/ 1 = 2) => Assert(new_x \in 0..3, "x would leave its type"))
                /\ LET new_x_2 == turn(IF ~free \/ 1 = 2 THEN new_x_1 ELSE x)
                   IN  /\ ((~free \/ 1 = 2) => Assert(new_x_1 \in 0..3, "x would leave its type"))
                       /\ \E new_x_3 \in {IF (~free \/ 2 = 2) /\ Len(l) >= 2 - 1 /\ l # <<>> THEN turn((new_x_2 + l[1]) % 4) ELSE none}:
                            /\ LET new_x_4 == turn((new_x_3 + l[1]) % 4)
                               IN  /\ Assert(new_x_2 \in 0..3, "x would leave its type")
                                   /\ ((~free \/ 2 = 2) => Len(l) >= 2 - 1)
                                   /\ ((~free \/ 2 = 2) => l # <<>>)
                                   /\ ((~free \/ 2 = 2) => Assert(new_x_3 \in 0..3, "x would leave its type"))
                                   /\ \E new_x_5 \in {turn(IF ~free \/ 2 = 2 THEN new_x_4 ELSE new_x_2)}:
                                        /\ ((~free \/ 2 = 2) => Assert(new_x_4 \in 0..3, "x would leave its type"))
                                        /\ LET new_x_6 == turn((new_x_5 + l[1]) % 4)
                                           IN  /\ \E new_x_7 \in {IF (~free \/ 3 = 2) /\ Len(l) >= 3 - 1 /\ l # <<>> THEN turn((new_x_6 + l[1]) % 4) ELSE none}:
                                                    /\ Assert(new_x_5 \in 0..3, "x would leave its type")
                                                    /\ ((~free \/ 3 = 2) => Len(l) >= 3 - 1)
                                                    /\ ((~free \/ 3 = 2) => l # <<>>)
                                                    /\ ((~free \/ 3 = 2) => Assert(new_x_6 \in 0..3, "x would leave its type"))
                                                    /\ LET new_x_8 == turn(IF ~free \/ 3 = 2 THEN new_x_7 ELSE new_x_5)
                                                       IN  /\ ((~free \/ 3 = 2) => Assert(new_x_7 \in 0..3, "x would leave its type"))
                                                           /\ x' = new_x_8
                                                           /\ n' = n + 1
                                                           /\ UNCHANGED <<l, once, free, out>>

Send ==
    /\ n < 2
    /\ LET new_out == Append(out, turn(x))
           new_x == turn((x + once[(1 - 1) + 1]) % 4)
       IN  /\ \E new_x_1 \in {IF (free \/ l = <<>>) /\ Len(out) < 1 THEN turn((new_x + once[(1 - 1) + 1]) % 4) ELSE none}:
                /\ ((free \/ l = <<>>) => Assert(turn(x) \in 0..3, "a message would leave its type"))
                /\ ((free \/ l = <<>>) => Len(out) < 1)
                /\ ((free \/ l = <<>>) => Assert(new_x \in 0..3, "x would leave its type"))
                /\ LET new_x_2 == turn(IF free \/ l = <<>> THEN new_x_1 ELSE x)
                   IN  /\ ((free \/ l = <<>>) => Assert(new_x_1 \in 0..3, "x would leave its type"))
                       /\ \E new_out_1 \in {IF (free \/ l = <<>>) /\ Len(IF free \/ l = <<>> THEN new_out ELSE out) < 1 THEN Append(IF free \/ l = <<>> THEN new_out ELSE out, turn(new_x_2)) ELSE none}:
                            /\ \E new_x_3 \in {IF (free \/ l = <<>>) /\ Len(IF free \/ l = <<>> THEN new_out ELSE out) < 1 THEN turn((new_x_2 + once[(2 - 1) + 1]) % 4) ELSE none}:
                                 /\ LET new_x_4 == turn((new_x_3 + once[(2 - 1) + 1]) % 4)
                                    IN  /\ Assert(new_x_2 \in 0..3, "x would leave its type")
                                        /\ ((free \/ l = <<>>) => Assert(turn(new_x_2) \in 0..3, "a message would leave its type"))
                                        /\ ((free \/ l = <<>>) => Len(IF free \/ l = <<>> THEN new_out ELSE out) < 1) = TRUE
                                        /\ ((free \/ l = <<>>) => Assert(new_x_3 \in 0..3, "x would leave its type"))
                                        /\ \E new_x_5 \in {turn(IF free \/ l = <<>> THEN new_x_4 ELSE new_x_2)}:
                                             /\ ((free \/ l = <<>>) => Assert(new_x_4 \in 0..3, "x would leave its type"))
                                             /\ x' = new_x_5
                                             /\ n' = n + 1
                                             /\ out' = (IF free \/ l = <<>> THEN new_out_1 ELSE IF free \/ l = <<>> THEN new_out ELSE out)
                                             /\ UNCHANGED <<l, once, free>>

Post ==
    /\ Len(out) < 1
    /\ out' = Append(out, x)
    /\ UNCHANGED <<l, x, n, once, free>>

On__ ==
    /\ out # <<>>
    /\ LET msg == Head(out)
       IN  /\ l' = <<1, 2>>
           /\ out' = Tail(out)
           /\ UNCHANGED <<x, n, once, free>>

Next ==
    \/ Fill
    \/ Free
    \/ Take
    \/ Send
    \/ Post
    \/ On__

Spec == Init /\ [][Next]_vars

\* small
small == x < 4
===============================================================

---- work_after_when.cfg
SPECIFICATION Spec
CONSTANT none = none
CHECK_DEADLOCK FALSE
INVARIANT TypeOK
INVARIANT small
