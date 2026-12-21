#!/bin/sh
# Run from the repository root after building lucid.
set -eu
bind() {
    "${LUCID:-lucid}" bind "$1" -o "$2"
}
jvm=libs/jvm/examples/bank-kotlin/src
for src in "$jvm/main/kotlin/bank/Bank.kt" "$jvm/test/java/bank/JavaBankTest.java" \
    libs/go/examples/bank/bank.go web/lucid-trace/examples/bank.ts \
    crates/lucid-trace/tests/bank.rs
do
    "${LUCID:-lucid}" instrument "$src" --write
done
"${LUCID:-lucid}" instrument crates/lucid-trace/tests/bank.rs crates/lucid-trace/tests/bank/racy.rs --write
"${LUCID:-lucid}" instrument libs/go/examples/bank/bank.go libs/go/examples/bank/racy.go --write
"${LUCID:-lucid}" instrument web/lucid-trace/examples/bank.ts web/lucid-trace/examples/racy-bank.ts --write
"${LUCID:-lucid}" instrument libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/RacyBank.kt --write
"${LUCID:-lucid}" instrument libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java libs/jvm/examples/bank-kotlin/src/test/java/bank/RacyJavaBank.java --write
"${LUCID:-lucid}" instrument crates/lucid-trace/tests/bank.rs crates/lucid-trace/examples/bank.rs --write
bind "$jvm/main/kotlin/bank/Bank.kt" "$jvm/test/kotlin/bank/KotlinBankBinding.kt"
bind "$jvm/test/java/bank/JavaBankTest.java" "$jvm/test/java/bank/JavaBankBinding.java"
bind libs/go/examples/bank/bank.go libs/go/examples/bank/binding_test.go
bind web/lucid-trace/examples/bank.ts web/lucid-trace/examples/binding.ts
mkdir -p crates/lucid-trace/tests/generated
bind crates/lucid-trace/tests/bank.rs crates/lucid-trace/tests/generated/bank.rs
