#!/bin/sh
# Runs the code of the practical cases in the languages given (default: all).
# Each test must pass, and must fail once the code is broken as the pages say.
# QEDO names the qedo command.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
export QEDO="${QEDO:-qedo}"
work=$(mktemp -d)
source=
# Also puts back the source, in case the script stops while the code is broken.
clean() {
    if [ -f "$work/source" ]; then cp "$work/source" "$source"; fi
    rm -rf "$work"
}
trap clean EXIT
trap 'exit 130' INT TERM

# $1: test file, $2: sed script that breaks it, $3: what the failure must say,
# then the test command.
try() {
    source=$1 change=$2 failure=$3
    shift 3
    if ! "$@" >"$work/out" 2>&1; then
        cat "$work/out"
        echo "$source must pass"
        exit 1
    fi
    cp "$source" "$work/source"
    sed "$change" "$work/source" >"$source"
    if cmp -s "$source" "$work/source"; then echo "Nothing changed in $source"; exit 1; fi
    if "$@" >"$work/out" 2>&1 || ! grep -q "$failure" "$work/out"; then
        cat "$work/out"
        echo "$source must fail when broken: $failure"
        exit 1
    fi
    cp "$work/source" "$source"
    rm "$work/source"
}

# Looks whether the robot is paid before the checkpoint, not after it.
# $1: test file, $2: the line that looks, then the test command.
click() {
    file=$1 look=$2
    shift 2
    try "$file" "/seen :*= /d; s/.*heckpoint(click)/$look &/" \
        "4 of 6 orders fail" "$@"
}

# Writes the tag without comparing. $1: test file, then the test command.
price() {
    file=$1
    shift
    try "$file" 's/[a-z.]*tag < version/true/' "3 of 20 orders fail" "$@"
}

for language in ${*:-go rust typescript java kotlin}; do
    cd "$here/$language"
    for model in *.qed; do
        # Some models are only for one language.
        [ ! -f "../go/$model" ] || cmp "$model" "../go/$model"
        "$QEDO" check "$model" >"$work/out" || { cat "$work/out"; exit 1; }
    done
    case $language in
    go)
        click click_test.go 'seen := b.paid;' go test -run DoubleClick .
        price price_test.go go test -run OldPrice .
        ;;
    rust)
        click tests/click.rs 'let seen = self.account.lock().unwrap().paid;' \
            cargo test --test click
        price tests/price.rs cargo test --test price
        ;;
    typescript)
        [ -d node_modules ] || npm install --no-package-lock
        click click.test.ts 'const seen = this.paid;' npx vitest run click.test.ts
        price price.test.ts npx vitest run price.test.ts
        try search.test.ts '/if (mine /d' "4 of 6 orders fail" npx vitest run search.test.ts
        ;;
    java)
        click src/test/java/ClickTest.java 'boolean seen = paid;' gradle test --tests ClickTest
        price src/test/java/PriceTest.java gradle test --tests PriceTest
        ;;
    kotlin)
        click src/test/kotlin/ClickTest.kt 'val seen = paid;' gradle test --tests ClickTest
        price src/test/kotlin/PriceTest.kt gradle test --tests PriceTest
        ;;
    esac
    echo "$language: passes, and fails when broken"
done
