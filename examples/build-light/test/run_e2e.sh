#!/bin/sh
# light-run on this computer: a build that passes, one that fails, one that is stopped, and a light that is not there. Usage: run_e2e.sh GATEWAY DEVICE PTY_WIRE GRPCURL
. "$(dirname "$0")/rig.sh"
RUN="$(dirname "$0")/../light-run"
PATH="$(dirname "$CURL"):$PATH"; export PATH
plug
start_gateway
wait_board 10
LIGHT_GATEWAY=$ADDR; export LIGHT_GATEWAY

echo "== passed and failed, with the output and the status of the command"
out=$(echo typed | sh "$RUN" sh -c 'cat; echo to-stdout; exit 0' 2> "$DIR/run.err") || fail "light-run failed: $out"
[ "$out" = "typed
to-stdout" ] || fail "light-run changed the output: $out"
[ ! -s "$DIR/run.err" ] || fail "light-run complained"
shows PASSED
sh "$RUN" sh -c 'exit 7'; [ $? -eq 7 ] || fail "light-run lost the exit status"
shows FAILED "sh -c exit 7"
sh "$RUN" no-such-command-here 2> /dev/null; [ $? -eq 127 ] || fail "light-run lost the status 127"
shows FAILED no-such-command-here

echo "== running while it runs"
sh "$RUN" sleep 3 &
RPID=$!
sleep 1.5
shows RUNNING "sleep 3"
wait $RPID || fail "light-run sleep failed"
shows PASSED "sleep 3"

echo "== names that need care"
sh "$RUN" true 'a"b\c' '${HOME}' 'äöü' 0123456789012345678901234567890123456789 2> "$DIR/run.err" || fail "light-run true failed"
[ ! -s "$DIR/run.err" ] || fail "a name was refused"
shows PASSED "true abc HOME  01234567890123456"
LIGHT_BUILD=nightly sh "$RUN" true; shows PASSED nightly

echo "== stopped with Ctrl-C"
set -m  # a process group of its own, which is what a terminal sends the signal to
sh "$RUN" sleep 30 2> /dev/null &
RPID=$!
set +m
sleep 1.5
kill -INT -$RPID; wait $RPID; [ $? -eq 130 ] || fail "light-run did not end with 130"
shows CLEARED

echo "== no light and no gateway: the build goes on"
unplug
sh "$RUN" sh -c 'exit 3' 2> "$DIR/run.err"; [ $? -eq 3 ] || fail "no light changed the exit status"
grep -q "does not show FAILED" "$DIR/run.err" || fail "light-run said nothing about the light"
kill $GPID; wait $GPID
sh "$RUN" true 2> "$DIR/run.err" || fail "no gateway failed the build"
grep -q "does not show PASSED" "$DIR/run.err" || fail "light-run said nothing about the gateway"
sh "$RUN" 2> /dev/null; [ $? -eq 2 ] || fail "light-run without a command did not say how it is called"
echo "PASS"
