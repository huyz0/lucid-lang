#!/bin/sh
# Run from the repository root after building qedo.
set -eu
bind() {
    "${QEDO:-qedo}" bind "$1" -o "$2"
}
jvm=libs/jvm/examples/bank-kotlin/src
for src in "$jvm/main/kotlin/bank/Bank.kt" "$jvm/test/java/bank/JavaBankTest.java" \
    libs/go/examples/bank/bank.go web/qedo-trace/examples/bank.ts \
    crates/qedo-trace/tests/bank.rs
do
    "${QEDO:-qedo}" instrument "$src" --write
done
"${QEDO:-qedo}" instrument crates/qedo-trace/tests/bank.rs crates/qedo-trace/tests/bank/racy.rs --write
"${QEDO:-qedo}" instrument libs/go/examples/bank/bank.go libs/go/examples/bank/racy.go --write
"${QEDO:-qedo}" instrument web/qedo-trace/examples/bank.ts web/qedo-trace/examples/racy-bank.ts --write
"${QEDO:-qedo}" instrument libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/RacyBank.kt --write
"${QEDO:-qedo}" instrument libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java libs/jvm/examples/bank-kotlin/src/test/java/bank/RacyJavaBank.java --write
"${QEDO:-qedo}" instrument crates/qedo-trace/tests/bank.rs crates/qedo-trace/examples/bank.rs --write
bind "$jvm/main/kotlin/bank/Bank.kt" "$jvm/test/kotlin/bank/KotlinBankBinding.kt"
bind "$jvm/test/java/bank/JavaBankTest.java" "$jvm/test/java/bank/JavaBankBinding.java"
bind libs/go/examples/bank/bank.go libs/go/examples/bank/binding_test.go
bind web/qedo-trace/examples/bank.ts web/qedo-trace/examples/binding.ts
mkdir -p crates/qedo-trace/tests/generated
bind crates/qedo-trace/tests/bank.rs crates/qedo-trace/tests/generated/bank.rs

# The wallet: actions with arguments. The stand: other results than true or false.
# The desk: no methods for tests.
wallet() {
    "${QEDO:-qedo}" bind examples/wallet.qed "$1" -o "$2"
}
stand() {
    "${QEDO:-qedo}" bind examples/stand.qed "$1" -o "$2"
}
desk() {
    "${QEDO:-qedo}" bind examples/desk.qed "$1" -o "$2"
}
stand "$jvm/main/kotlin/stand/Stand.kt" "$jvm/test/kotlin/stand/KotlinStandBinding.kt"
stand "$jvm/test/java/stand/Booth.java" "$jvm/test/java/stand/JavaBoothBinding.java"
stand libs/go/examples/stand/stand.go libs/go/examples/stand/binding_test.go
stand web/qedo-trace/stand/stand.ts web/qedo-trace/stand/binding.ts
stand crates/qedo-trace/stand/stand.rs crates/qedo-trace/stand/binding.rs
wallet "$jvm/main/kotlin/wallet/Wallet.kt" "$jvm/test/kotlin/wallet/KotlinWalletBinding.kt"
wallet "$jvm/test/java/wallet/Pocket.java" "$jvm/test/java/wallet/JavaPocketBinding.java"
wallet libs/go/examples/wallet/wallet.go libs/go/examples/wallet/binding_test.go
wallet web/qedo-trace/wallet/wallet.ts web/qedo-trace/wallet/binding.ts
wallet crates/qedo-trace/wallet/wallet.rs crates/qedo-trace/wallet/binding.rs
desk "$jvm/main/kotlin/desk/Desk.kt" "$jvm/test/kotlin/desk/KotlinDeskBinding.kt"
desk "$jvm/test/java/desk/Counter.java" "$jvm/test/java/desk/JavaCounterBinding.java"
desk libs/go/examples/desk/desk.go libs/go/examples/desk/binding_test.go
desk web/qedo-trace/desk/desk.ts web/qedo-trace/desk/binding.ts
desk crates/qedo-trace/desk/desk.rs crates/qedo-trace/desk/binding.rs
