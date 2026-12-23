-------------------- MODULE recursive_line --------------------
\* 
\* Written by `qedo export --tla`.
EXTENDS Integers, Sequences, FiniteSets, Bags, TLC

CONSTANT none

VARIABLES n
vars == <<n>>

RECURSIVE d29(_)
RECURSIVE d28(_)
RECURSIVE d27(_)
RECURSIVE d26(_)
RECURSIVE d25(_)
RECURSIVE d24(_)
RECURSIVE d23(_)
RECURSIVE d22(_)
RECURSIVE d21(_)
RECURSIVE d20(_)
RECURSIVE d19(_)
RECURSIVE d18(_)
RECURSIVE d17(_)
RECURSIVE d16(_)
RECURSIVE d15(_)
RECURSIVE d14(_)
RECURSIVE d13(_)
RECURSIVE d12(_)
RECURSIVE d11(_)
RECURSIVE d10(_)
RECURSIVE d9(_)
RECURSIVE d8(_)
RECURSIVE d7(_)
RECURSIVE d6(_)
RECURSIVE d5(_)
RECURSIVE d4(_)
RECURSIVE d3(_)
RECURSIVE d2(_)
RECURSIVE d1(_)
d30(k) == d29(k)
d29(k) == IF k < 2 THEN d28(k) ELSE d30(k - 1)
d28(k) == IF k < 2 THEN d27(k) ELSE d29(k - 1)
d27(k) == IF k < 2 THEN d26(k) ELSE d28(k - 1)
d26(k) == IF k < 2 THEN d25(k) ELSE d27(k - 1)
d25(k) == IF k < 2 THEN d24(k) ELSE d26(k - 1)
d24(k) == IF k < 2 THEN d23(k) ELSE d25(k - 1)
d23(k) == IF k < 2 THEN d22(k) ELSE d24(k - 1)
d22(k) == IF k < 2 THEN d21(k) ELSE d23(k - 1)
d21(k) == IF k < 2 THEN d20(k) ELSE d22(k - 1)
d20(k) == IF k < 2 THEN d19(k) ELSE d21(k - 1)
d19(k) == IF k < 2 THEN d18(k) ELSE d20(k - 1)
d18(k) == IF k < 2 THEN d17(k) ELSE d19(k - 1)
d17(k) == IF k < 2 THEN d16(k) ELSE d18(k - 1)
d16(k) == IF k < 2 THEN d15(k) ELSE d17(k - 1)
d15(k) == IF k < 2 THEN d14(k) ELSE d16(k - 1)
d14(k) == IF k < 2 THEN d13(k) ELSE d15(k - 1)
d13(k) == IF k < 2 THEN d12(k) ELSE d14(k - 1)
d12(k) == IF k < 2 THEN d11(k) ELSE d13(k - 1)
d11(k) == IF k < 2 THEN d10(k) ELSE d12(k - 1)
d10(k) == IF k < 2 THEN d9(k) ELSE d11(k - 1)
d9(k) == IF k < 2 THEN d8(k) ELSE d10(k - 1)
d8(k) == IF k < 2 THEN d7(k) ELSE d9(k - 1)
d7(k) == IF k < 2 THEN d6(k) ELSE d8(k - 1)
d6(k) == IF k < 2 THEN d5(k) ELSE d7(k - 1)
d5(k) == IF k < 2 THEN d4(k) ELSE d6(k - 1)
d4(k) == IF k < 2 THEN d3(k) ELSE d5(k - 1)
d3(k) == IF k < 2 THEN d2(k) ELSE d4(k - 1)
d2(k) == IF k < 2 THEN d1(k) ELSE d3(k - 1)
d1(k) == IF k = 0 THEN 0 ELSE d2(k - 1)

TypeOK ==
    /\ n \in 0..3

Init ==
    /\ n = 0

A ==
    /\ n' = (n + 1) % 4

Next ==
    \/ A

Spec == Init /\ [][Next]_vars

\* x
x == d1(n % 2) = 0
==============================================================

---- recursive_line.cfg
SPECIFICATION Spec
CONSTANT none = none
INVARIANT TypeOK
INVARIANT x
