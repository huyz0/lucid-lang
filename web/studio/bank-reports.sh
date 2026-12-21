#!/bin/sh
# Run at the repository root after collecting one native log per language.
set -eu
: "${LUCID:?Set LUCID to the native CLI}"
: "${LUCID_REPLAY_DIR:?Set LUCID_REPLAY_DIR to the directory of native bank logs}"
dir=$LUCID_REPLAY_DIR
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
    compiler=
    if [ "${LUCID_COMPILER:-0}" = 1 ]; then
        compiler=--compiler
        "$LUCID" resolve "$1" --model Bank --impl "$4" --action Teller.transfer
        "$LUCID" instrument "$1" --model Bank --impl "$4" --action Teller.transfer --check
    fi
    "$LUCID" prove "$1" --model Bank $compiler --impl "$2" --action Teller.transfer --studio "$dir/$lang-safe.json"
    failure "$LUCID" prove "$1" --model Bank $compiler --impl "$3" --action Teller.transfer --studio "$dir/$lang-strict.json"
    failure "$LUCID" prove "$1" --model Bank $compiler --impl "$4" --action Teller.transfer --studio "$dir/$lang-racy.json"
    failure "$LUCID" verify "$1" "$dir/$lang.log" --model Bank --impl "$4" --studio "$dir/$lang-log.json"
}
bank crates/lucid-trace/tests/bank.rs Locked Strict Racy
bank libs/go/examples/bank/bank.go Locked Strict Racy
bank web/lucid-trace/examples/bank.ts SafeBank StrictBank RacyBank
bank libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt LockedBank StrictBank RacyBank
bank libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java JavaBank StrictJavaBank RacyJavaBank
