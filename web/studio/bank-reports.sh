#!/bin/sh
# Run at the repository root after collecting one native log per language.
set -eu
: "${QEDO:?Set QEDO to the native CLI}"
: "${QEDO_REPLAY_DIR:?Set QEDO_REPLAY_DIR to the directory of native bank logs}"
dir=$QEDO_REPLAY_DIR
failure() {
    code=0
    "$@" || code=$?
    if [ "$code" != 1 ]; then
        echo "Expected a counterexample, got exit $code" >&2
        exit 1
    fi
}
bank() {
    lang=${1##*.}
    entry=$1 safe=$2 strict=$3 racy=$4
    set --
    if [ "${QEDO_COMPILER:-0}" = 1 ]; then
        set -- --compiler
        "$QEDO" resolve "$entry" --model Bank --impl "$racy" --action Teller.transfer
        "$QEDO" instrument "$entry" --model Bank --impl "$racy" --action Teller.transfer --check
    fi
    "$QEDO" prove "$entry" --model Bank "$@" --impl "$safe" --action Teller.transfer --studio "$dir/$lang-safe.json"
    failure "$QEDO" prove "$entry" --model Bank "$@" --impl "$strict" --action Teller.transfer --studio "$dir/$lang-strict.json"
    failure "$QEDO" prove "$entry" --model Bank "$@" --impl "$racy" --action Teller.transfer --studio "$dir/$lang-racy.json"
    failure "$QEDO" verify "$entry" "$dir/$lang.log" --model Bank --impl "$racy" --studio "$dir/$lang-log.json"
}
bank crates/qedo-trace/tests/bank.rs Locked Strict Racy
bank libs/go/examples/bank/bank.go Locked Strict Racy
bank web/qedo-trace/examples/bank.ts SafeBank StrictBank RacyBank
bank libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt LockedBank StrictBank RacyBank
bank libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java JavaBank StrictJavaBank RacyJavaBank
