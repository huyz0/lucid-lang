---- MODULE MCSumSequence ----
EXTENDS Sequences, SumSequence
Numbers == -1 .. 3
Short(S) == UNION {[1 .. k -> S] : k \in 0 .. 4}
RECURSIVE Sum(_)
Sum(s) == IF s = <<>> THEN 0 ELSE s[1] + Sum(Tail(s))
====
