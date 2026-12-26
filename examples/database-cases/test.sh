#!/bin/sh
# Runs the tests that need a database in the languages given (default: all).
# Each test must pass, and must fail once the code is broken as the pages say.
# The tests start a PostgreSQL of their own. It usually refuses to start as root.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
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

# Borrows a second connection. $1: test file, $2: the line that starts the
# helper, $3: the line that borrows, $4: what the failure must say, then the
# test command.
connections() {
    file=$1 helper=$2 borrow=$3 failure=$4
    shift 4
    try "$file" "s/^.*$helper.*{\$/&\\
$borrow/" "$failure" "$@"
}

# Looks behind the biggest number that has a mark, and then marks what was not
# on the paper too. $1: test file, $2 and $3: how a failure shows the list of
# printed orders, before and after it, then the test command.
orders() {
    file=$1 before=$2 after=$3
    shift 3
    old="id > (SELECT coalesce(max(id), 0) FROM orders WHERE printed_at IS NOT NULL)"
    try "$file" "s/WHERE printed_at IS NULL/WHERE $old/" "${before}2$after" "$@"
    try "$file" 's/= ANY ([$1?]*)/& OR printed_at IS NULL/' "${before}1$after" "$@"
}

for language in ${*:-go rust typescript java kotlin}; do
    cd "$here/$language"
    case $language in
    go)
        connections connections_test.go ') remember(' 'if conn, err = s.pool.Acquire(ctx); err != nil { return err }' \
            "context deadline exceeded" go test -run Connections .
        orders orders_test.go 'printed \[' '\]' go test -run Order .
        ;;
    rust)
        connections tests/connections.rs 'fn remember(' 'let mut conn = self.pool.get()?;' \
            "timed out" cargo test --test connections
        orders tests/orders.rs 'left: \[' '\]' cargo test --test orders
        ;;
    typescript)
        [ -d node_modules ] || npm install --no-package-lock
        connections connections.test.ts 'async remember(' 'connection = await this.pool.connect();' \
            "timeout exceeded when trying to connect" npx vitest run connections.test.ts
        orders orders.test.ts 'expected \[ ' ' \] to' npx vitest run orders.test.ts
        ;;
    java)
        connections src/test/java/ConnectionsTest.java 'void remember(' \
            'connection = pool.getConnection();' "request timed out after" \
            gradle test --tests ConnectionsTest
        orders src/test/java/OrdersTest.java 'but was: <\[' '\]>' gradle test --tests OrdersTest
        ;;
    kotlin)
        connections src/test/kotlin/ConnectionsTest.kt 'fun remember(' \
            'val connection = pool.connection' "request timed out after" \
            gradle test --tests ConnectionsTest
        orders src/test/kotlin/OrdersTest.kt 'but was: <\[' '\]>' gradle test --tests OrdersTest
        ;;
    esac
    echo "$language: passes, and fails when broken"
done
