-------------------- MODULE mixed_c10 --------------------
\* loop keep
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

W == 1..2

VARIABLES todo, l, got, pc, loop, i, W_loop, n, W_loop_2, a, W_loop_3, b
vars == <<todo, l, got, pc, loop, i, W_loop, n, W_loop_2, a, W_loop_3, b>>

TypeOK ==
    /\ todo \in SUBSET {"ana", "ben", "cid"}
    /\ Len(l) <= 3 /\ l \in Seq(0..3)
    /\ got \in [W -> 0..3]

Init ==
    /\ todo = {"ana", "cid"}
    /\ l = <<2, 1>>
    /\ got = [self \in W |-> 0]
    /\ pc = [self \in W |-> "start"]
    /\ loop = [self \in W |-> none]
    /\ i = [self \in W |-> none]
    /\ W_loop = [self \in W |-> none]
    /\ n = [self \in W |-> none]
    /\ W_loop_2 = [self \in W |-> none]
    /\ a = [self \in W |-> none]
    /\ W_loop_3 = [self \in W |-> none]
    /\ b = [self \in W |-> none]

W_start(self) ==
    /\ pc[self] = "start"
    /\ IF 1 <= Len(l)
       THEN /\ got' = [got EXCEPT ![self] = l[1]]
            /\ pc' = [pc EXCEPT ![self] = "next"]
            /\ loop' = [loop EXCEPT ![self] = SubSeq(l, 2, Len(l))]
            /\ i' = [i EXCEPT ![self] = l[1]]
            /\ W_loop' = [W_loop EXCEPT ![self] = none]
            /\ n' = [n EXCEPT ![self] = none]
            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
            /\ a' = [a EXCEPT ![self] = none]
            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
            /\ b' = [b EXCEPT ![self] = none]
            /\ UNCHANGED <<todo, l>>
       ELSE /\ IF 2 <= Len(l)
               THEN /\ got' = [got EXCEPT ![self] = l[2]]
                    /\ pc' = [pc EXCEPT ![self] = "next"]
                    /\ loop' = [loop EXCEPT ![self] = SubSeq(l, 3, Len(l))]
                    /\ i' = [i EXCEPT ![self] = l[2]]
                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                    /\ n' = [n EXCEPT ![self] = none]
                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                    /\ a' = [a EXCEPT ![self] = none]
                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                    /\ b' = [b EXCEPT ![self] = none]
                    /\ UNCHANGED <<todo, l>>
               ELSE /\ IF 3 <= Len(l)
                       THEN /\ got' = [got EXCEPT ![self] = l[3]]
                            /\ pc' = [pc EXCEPT ![self] = "next"]
                            /\ loop' = [loop EXCEPT ![self] = SubSeq(l, 4, Len(l))]
                            /\ i' = [i EXCEPT ![self] = l[3]]
                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                            /\ n' = [n EXCEPT ![self] = none]
                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                            /\ a' = [a EXCEPT ![self] = none]
                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                            /\ b' = [b EXCEPT ![self] = none]
                            /\ UNCHANGED <<todo, l>>
                       ELSE /\ IF "ana" \in todo
                               THEN /\ LET new_W_loop == SelectSeq(<<"ben", "cid">>, LAMBDA x: x \in todo)
                                       IN  /\ pc' = [pc EXCEPT ![self] = "took"]
                                           /\ loop' = [loop EXCEPT ![self] = none]
                                           /\ i' = [i EXCEPT ![self] = none]
                                           /\ W_loop' = [W_loop EXCEPT ![self] = new_W_loop]
                                           /\ n' = [n EXCEPT ![self] = "ana"]
                                           /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                           /\ a' = [a EXCEPT ![self] = none]
                                           /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                           /\ b' = [b EXCEPT ![self] = none]
                                           /\ UNCHANGED <<todo, l, got>>
                               ELSE /\ IF "ben" \in todo
                                       THEN /\ LET new_W_loop_1 == SelectSeq(<<"cid">>, LAMBDA x: x \in todo)
                                               IN  /\ pc' = [pc EXCEPT ![self] = "took"]
                                                   /\ loop' = [loop EXCEPT ![self] = none]
                                                   /\ i' = [i EXCEPT ![self] = none]
                                                   /\ W_loop' = [W_loop EXCEPT ![self] = new_W_loop_1]
                                                   /\ n' = [n EXCEPT ![self] = "ben"]
                                                   /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                                   /\ a' = [a EXCEPT ![self] = none]
                                                   /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                                   /\ b' = [b EXCEPT ![self] = none]
                                                   /\ UNCHANGED <<todo, l, got>>
                                       ELSE /\ IF "cid" \in todo
                                               THEN /\ LET new_W_loop_2 == SelectSeq(<<>>, LAMBDA x: x \in todo)
                                                       IN  /\ pc' = [pc EXCEPT ![self] = "took"]
                                                           /\ loop' = [loop EXCEPT ![self] = none]
                                                           /\ i' = [i EXCEPT ![self] = none]
                                                           /\ W_loop' = [W_loop EXCEPT ![self] = new_W_loop_2]
                                                           /\ n' = [n EXCEPT ![self] = "cid"]
                                                           /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                                           /\ a' = [a EXCEPT ![self] = none]
                                                           /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                                           /\ b' = [b EXCEPT ![self] = none]
                                                           /\ UNCHANGED <<todo, l, got>>
                                               ELSE /\ IF 1 <= Len(<<0, 1>>)
                                                       THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                                            /\ loop' = [loop EXCEPT ![self] = none]
                                                            /\ i' = [i EXCEPT ![self] = none]
                                                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                            /\ n' = [n EXCEPT ![self] = none]
                                                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<1>>]
                                                            /\ a' = [a EXCEPT ![self] = 0]
                                                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<0, 1>>, 2, Len(<<0, 1>>))]
                                                            /\ b' = [b EXCEPT ![self] = <<0, 1>>[1]]
                                                            /\ UNCHANGED <<todo, l, got>>
                                                       ELSE /\ IF 2 <= Len(<<0, 1>>)
                                                               THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                                                    /\ loop' = [loop EXCEPT ![self] = none]
                                                                    /\ i' = [i EXCEPT ![self] = none]
                                                                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                                    /\ n' = [n EXCEPT ![self] = none]
                                                                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<1>>]
                                                                    /\ a' = [a EXCEPT ![self] = 0]
                                                                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<0, 1>>, 3, Len(<<0, 1>>))]
                                                                    /\ b' = [b EXCEPT ![self] = <<0, 1>>[2]]
                                                                    /\ UNCHANGED <<todo, l, got>>
                                                               ELSE /\ IF 1 <= Len(<<1, 1>>)
                                                                       THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                                                            /\ loop' = [loop EXCEPT ![self] = none]
                                                                            /\ i' = [i EXCEPT ![self] = none]
                                                                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                                            /\ n' = [n EXCEPT ![self] = none]
                                                                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<>>]
                                                                            /\ a' = [a EXCEPT ![self] = 1]
                                                                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<1, 1>>, 2, Len(<<1, 1>>))]
                                                                            /\ b' = [b EXCEPT ![self] = <<1, 1>>[1]]
                                                                            /\ UNCHANGED <<todo, l, got>>
                                                                       ELSE /\ IF 2 <= Len(<<1, 1>>)
                                                                               THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                                                                    /\ loop' = [loop EXCEPT ![self] = none]
                                                                                    /\ i' = [i EXCEPT ![self] = none]
                                                                                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                                                    /\ n' = [n EXCEPT ![self] = none]
                                                                                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<>>]
                                                                                    /\ a' = [a EXCEPT ![self] = 1]
                                                                                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<1, 1>>, 3, Len(<<1, 1>>))]
                                                                                    /\ b' = [b EXCEPT ![self] = <<1, 1>>[2]]
                                                                                    /\ UNCHANGED <<todo, l, got>>
                                                                               ELSE /\ pc' = [pc EXCEPT ![self] = "Done"]
                                                                                    /\ loop' = [loop EXCEPT ![self] = none]
                                                                                    /\ i' = [i EXCEPT ![self] = none]
                                                                                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                                                    /\ n' = [n EXCEPT ![self] = none]
                                                                                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                                                                    /\ a' = [a EXCEPT ![self] = none]
                                                                                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                                                                    /\ b' = [b EXCEPT ![self] = none]
                                                                                    /\ UNCHANGED <<todo, l, got>>

W_inner(self) ==
    /\ pc[self] = "inner"
    /\ IF W_loop_3[self] = <<>>
       THEN /\ IF W_loop_2[self] = <<>>
               THEN /\ got' = [got EXCEPT ![self] = a[self] + b[self]]
                    /\ pc' = [pc EXCEPT ![self] = "Done"]
                    /\ loop' = [loop EXCEPT ![self] = none]
                    /\ i' = [i EXCEPT ![self] = none]
                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                    /\ n' = [n EXCEPT ![self] = none]
                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                    /\ a' = [a EXCEPT ![self] = none]
                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                    /\ b' = [b EXCEPT ![self] = none]
                    /\ UNCHANGED <<todo, l>>
               ELSE /\ LET all == <<Head(W_loop_2[self]), 1>>
                       IN  /\ IF 1 <= Len(all)
                              THEN /\ got' = [got EXCEPT ![self] = a[self] + b[self]]
                                   /\ pc' = [pc EXCEPT ![self] = "inner"]
                                   /\ loop' = [loop EXCEPT ![self] = none]
                                   /\ i' = [i EXCEPT ![self] = none]
                                   /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                   /\ n' = [n EXCEPT ![self] = none]
                                   /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = Tail(W_loop_2[self])]
                                   /\ a' = [a EXCEPT ![self] = Head(W_loop_2[self])]
                                   /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(all, 2, Len(all))]
                                   /\ b' = [b EXCEPT ![self] = all[1]]
                                   /\ UNCHANGED <<todo, l>>
                              ELSE /\ IF 2 <= Len(all)
                                      THEN /\ got' = [got EXCEPT ![self] = a[self] + b[self]]
                                           /\ pc' = [pc EXCEPT ![self] = "inner"]
                                           /\ loop' = [loop EXCEPT ![self] = none]
                                           /\ i' = [i EXCEPT ![self] = none]
                                           /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                           /\ n' = [n EXCEPT ![self] = none]
                                           /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = Tail(W_loop_2[self])]
                                           /\ a' = [a EXCEPT ![self] = Head(W_loop_2[self])]
                                           /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(all, 3, Len(all))]
                                           /\ b' = [b EXCEPT ![self] = all[2]]
                                           /\ UNCHANGED <<todo, l>>
                                      ELSE /\ got' = [got EXCEPT ![self] = a[self] + b[self]]
                                           /\ pc' = [pc EXCEPT ![self] = "Done"]
                                           /\ loop' = [loop EXCEPT ![self] = none]
                                           /\ i' = [i EXCEPT ![self] = none]
                                           /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                           /\ n' = [n EXCEPT ![self] = none]
                                           /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                           /\ a' = [a EXCEPT ![self] = none]
                                           /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                           /\ b' = [b EXCEPT ![self] = none]
                                           /\ UNCHANGED <<todo, l>>
       ELSE /\ got' = [got EXCEPT ![self] = a[self] + b[self]]
            /\ pc' = [pc EXCEPT ![self] = "inner"]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ i' = [i EXCEPT ![self] = none]
            /\ W_loop' = [W_loop EXCEPT ![self] = none]
            /\ n' = [n EXCEPT ![self] = none]
            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = W_loop_2[self]]
            /\ a' = [a EXCEPT ![self] = a[self]]
            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = Tail(W_loop_3[self])]
            /\ b' = [b EXCEPT ![self] = Head(W_loop_3[self])]
            /\ UNCHANGED <<todo, l>>

W_took(self) ==
    /\ pc[self] = "took"
    /\ IF W_loop[self] = <<>>
       THEN /\ IF 1 <= Len(<<0, 1>>)
               THEN /\ todo' = todo \ {n[self]}
                    /\ pc' = [pc EXCEPT ![self] = "inner"]
                    /\ loop' = [loop EXCEPT ![self] = none]
                    /\ i' = [i EXCEPT ![self] = none]
                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                    /\ n' = [n EXCEPT ![self] = none]
                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<1>>]
                    /\ a' = [a EXCEPT ![self] = 0]
                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<0, 1>>, 2, Len(<<0, 1>>))]
                    /\ b' = [b EXCEPT ![self] = <<0, 1>>[1]]
                    /\ UNCHANGED <<l, got>>
               ELSE /\ IF 2 <= Len(<<0, 1>>)
                       THEN /\ todo' = todo \ {n[self]}
                            /\ pc' = [pc EXCEPT ![self] = "inner"]
                            /\ loop' = [loop EXCEPT ![self] = none]
                            /\ i' = [i EXCEPT ![self] = none]
                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                            /\ n' = [n EXCEPT ![self] = none]
                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<1>>]
                            /\ a' = [a EXCEPT ![self] = 0]
                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<0, 1>>, 3, Len(<<0, 1>>))]
                            /\ b' = [b EXCEPT ![self] = <<0, 1>>[2]]
                            /\ UNCHANGED <<l, got>>
                       ELSE /\ IF 1 <= Len(<<1, 1>>)
                               THEN /\ todo' = todo \ {n[self]}
                                    /\ pc' = [pc EXCEPT ![self] = "inner"]
                                    /\ loop' = [loop EXCEPT ![self] = none]
                                    /\ i' = [i EXCEPT ![self] = none]
                                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                    /\ n' = [n EXCEPT ![self] = none]
                                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<>>]
                                    /\ a' = [a EXCEPT ![self] = 1]
                                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<1, 1>>, 2, Len(<<1, 1>>))]
                                    /\ b' = [b EXCEPT ![self] = <<1, 1>>[1]]
                                    /\ UNCHANGED <<l, got>>
                               ELSE /\ IF 2 <= Len(<<1, 1>>)
                                       THEN /\ todo' = todo \ {n[self]}
                                            /\ pc' = [pc EXCEPT ![self] = "inner"]
                                            /\ loop' = [loop EXCEPT ![self] = none]
                                            /\ i' = [i EXCEPT ![self] = none]
                                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                            /\ n' = [n EXCEPT ![self] = none]
                                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<>>]
                                            /\ a' = [a EXCEPT ![self] = 1]
                                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<1, 1>>, 3, Len(<<1, 1>>))]
                                            /\ b' = [b EXCEPT ![self] = <<1, 1>>[2]]
                                            /\ UNCHANGED <<l, got>>
                                       ELSE /\ todo' = todo \ {n[self]}
                                            /\ pc' = [pc EXCEPT ![self] = "Done"]
                                            /\ loop' = [loop EXCEPT ![self] = none]
                                            /\ i' = [i EXCEPT ![self] = none]
                                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                            /\ n' = [n EXCEPT ![self] = none]
                                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                            /\ a' = [a EXCEPT ![self] = none]
                                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                            /\ b' = [b EXCEPT ![self] = none]
                                            /\ UNCHANGED <<l, got>>
       ELSE /\ todo' = todo \ {n[self]}
            /\ pc' = [pc EXCEPT ![self] = "took"]
            /\ loop' = [loop EXCEPT ![self] = none]
            /\ i' = [i EXCEPT ![self] = none]
            /\ W_loop' = [W_loop EXCEPT ![self] = Tail(W_loop[self])]
            /\ n' = [n EXCEPT ![self] = Head(W_loop[self])]
            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
            /\ a' = [a EXCEPT ![self] = none]
            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
            /\ b' = [b EXCEPT ![self] = none]
            /\ UNCHANGED <<l, got>>

W_next(self) ==
    /\ pc[self] = "next"
    /\ (got[self] = i[self] \/ self = 1) = TRUE
    /\ IF loop[self] = <<>>
       THEN /\ IF "ana" \in todo
               THEN /\ LET new_W_loop_3 == SelectSeq(<<"ben", "cid">>, LAMBDA x: x \in todo)
                       IN  /\ pc' = [pc EXCEPT ![self] = "took"]
                           /\ loop' = [loop EXCEPT ![self] = none]
                           /\ i' = [i EXCEPT ![self] = none]
                           /\ W_loop' = [W_loop EXCEPT ![self] = new_W_loop_3]
                           /\ n' = [n EXCEPT ![self] = "ana"]
                           /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                           /\ a' = [a EXCEPT ![self] = none]
                           /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                           /\ b' = [b EXCEPT ![self] = none]
                           /\ UNCHANGED <<todo, l, got>>
               ELSE /\ IF "ben" \in todo
                       THEN /\ LET new_W_loop_4 == SelectSeq(<<"cid">>, LAMBDA x: x \in todo)
                               IN  /\ pc' = [pc EXCEPT ![self] = "took"]
                                   /\ loop' = [loop EXCEPT ![self] = none]
                                   /\ i' = [i EXCEPT ![self] = none]
                                   /\ W_loop' = [W_loop EXCEPT ![self] = new_W_loop_4]
                                   /\ n' = [n EXCEPT ![self] = "ben"]
                                   /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                   /\ a' = [a EXCEPT ![self] = none]
                                   /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                   /\ b' = [b EXCEPT ![self] = none]
                                   /\ UNCHANGED <<todo, l, got>>
                       ELSE /\ IF "cid" \in todo
                               THEN /\ LET new_W_loop_5 == SelectSeq(<<>>, LAMBDA x: x \in todo)
                                       IN  /\ pc' = [pc EXCEPT ![self] = "took"]
                                           /\ loop' = [loop EXCEPT ![self] = none]
                                           /\ i' = [i EXCEPT ![self] = none]
                                           /\ W_loop' = [W_loop EXCEPT ![self] = new_W_loop_5]
                                           /\ n' = [n EXCEPT ![self] = "cid"]
                                           /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                           /\ a' = [a EXCEPT ![self] = none]
                                           /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                           /\ b' = [b EXCEPT ![self] = none]
                                           /\ UNCHANGED <<todo, l, got>>
                               ELSE /\ IF 1 <= Len(<<0, 1>>)
                                       THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                            /\ loop' = [loop EXCEPT ![self] = none]
                                            /\ i' = [i EXCEPT ![self] = none]
                                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                            /\ n' = [n EXCEPT ![self] = none]
                                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<1>>]
                                            /\ a' = [a EXCEPT ![self] = 0]
                                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<0, 1>>, 2, Len(<<0, 1>>))]
                                            /\ b' = [b EXCEPT ![self] = <<0, 1>>[1]]
                                            /\ UNCHANGED <<todo, l, got>>
                                       ELSE /\ IF 2 <= Len(<<0, 1>>)
                                               THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                                    /\ loop' = [loop EXCEPT ![self] = none]
                                                    /\ i' = [i EXCEPT ![self] = none]
                                                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                    /\ n' = [n EXCEPT ![self] = none]
                                                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<1>>]
                                                    /\ a' = [a EXCEPT ![self] = 0]
                                                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<0, 1>>, 3, Len(<<0, 1>>))]
                                                    /\ b' = [b EXCEPT ![self] = <<0, 1>>[2]]
                                                    /\ UNCHANGED <<todo, l, got>>
                                               ELSE /\ IF 1 <= Len(<<1, 1>>)
                                                       THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                                            /\ loop' = [loop EXCEPT ![self] = none]
                                                            /\ i' = [i EXCEPT ![self] = none]
                                                            /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                            /\ n' = [n EXCEPT ![self] = none]
                                                            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<>>]
                                                            /\ a' = [a EXCEPT ![self] = 1]
                                                            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<1, 1>>, 2, Len(<<1, 1>>))]
                                                            /\ b' = [b EXCEPT ![self] = <<1, 1>>[1]]
                                                            /\ UNCHANGED <<todo, l, got>>
                                                       ELSE /\ IF 2 <= Len(<<1, 1>>)
                                                               THEN /\ pc' = [pc EXCEPT ![self] = "inner"]
                                                                    /\ loop' = [loop EXCEPT ![self] = none]
                                                                    /\ i' = [i EXCEPT ![self] = none]
                                                                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                                    /\ n' = [n EXCEPT ![self] = none]
                                                                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = <<>>]
                                                                    /\ a' = [a EXCEPT ![self] = 1]
                                                                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = SubSeq(<<1, 1>>, 3, Len(<<1, 1>>))]
                                                                    /\ b' = [b EXCEPT ![self] = <<1, 1>>[2]]
                                                                    /\ UNCHANGED <<todo, l, got>>
                                                               ELSE /\ pc' = [pc EXCEPT ![self] = "Done"]
                                                                    /\ loop' = [loop EXCEPT ![self] = none]
                                                                    /\ i' = [i EXCEPT ![self] = none]
                                                                    /\ W_loop' = [W_loop EXCEPT ![self] = none]
                                                                    /\ n' = [n EXCEPT ![self] = none]
                                                                    /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
                                                                    /\ a' = [a EXCEPT ![self] = none]
                                                                    /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
                                                                    /\ b' = [b EXCEPT ![self] = none]
                                                                    /\ UNCHANGED <<todo, l, got>>
       ELSE /\ got' = [got EXCEPT ![self] = Head(loop[self])]
            /\ pc' = [pc EXCEPT ![self] = "next"]
            /\ loop' = [loop EXCEPT ![self] = Tail(loop[self])]
            /\ i' = [i EXCEPT ![self] = Head(loop[self])]
            /\ W_loop' = [W_loop EXCEPT ![self] = none]
            /\ n' = [n EXCEPT ![self] = none]
            /\ W_loop_2' = [W_loop_2 EXCEPT ![self] = none]
            /\ a' = [a EXCEPT ![self] = none]
            /\ W_loop_3' = [W_loop_3 EXCEPT ![self] = none]
            /\ b' = [b EXCEPT ![self] = none]
            /\ UNCHANGED <<todo, l>>

W_process(self) ==
    \/ W_start(self)
    \/ W_inner(self)
    \/ W_took(self)
    \/ W_next(self)

Next ==
    \/ \E self \in W: W_process(self)

\* The run may stop here, so this is no deadlock.
Ended == \A c \in W: pc[c] = "Done"
Terminating == Ended /\ UNCHANGED vars

\* A step that would change nothing counts as taken.
Fairness ==
    /\ \A self \in W: WF_vars(W_process(self) /\ ~ENABLED (W_process(self) /\ UNCHANGED vars))

Spec == Init /\ [][Next \/ Terminating]_vars /\ Fairness

\* e
e == <>((\A w \in W: pc[w] = "Done") = TRUE)
=========================================================

---- mixed_c10.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
PROPERTY e
