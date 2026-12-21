package bank

import (
	"encoding/json"
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	lucid "github.com/huyz0/lucid-lang/libs/go"
)

// The model, and the lucid command named by LUCID (CI builds it first).
const model = "bank.go"

func lucidCmd(t *testing.T) string {
	bin := os.Getenv("LUCID")
	if bin == "" {
		t.Skip("set LUCID to the lucid command to run the bank example")
	}
	return bin
}

func quiet() *lucid.Tracer { return lucid.NewTracer(lucid.SinkFunc(func(json.RawMessage) {})) }

type permissive struct{ *Locked }

func (b permissive) Transfer(teller int) bool {
	b.Locked.Transfer(teller)
	return true
}

func TestDisabledTransfer(t *testing.T) {
	r := lucid.Run(tests(t), func() lucid.Adapter {
		return BankBinding{permissive{NewLocked(quiet())}}
	}, lucid.Options{})
	if !strings.Contains(r.Summary(), "accepted disabled action") {
		t.Fatal(r.Summary())
	}
}

func tests(t *testing.T) *lucid.TestFile {
	out, err := exec.Command(lucidCmd(t), "tests", "--negative", model).Output()
	if err != nil {
		t.Fatal(err)
	}
	f, err := lucid.ParseTests(out)
	if err != nil {
		t.Fatal(err)
	}
	return f
}

func TestGeneratedTestsPassTheLockedBank(t *testing.T) {
	lucid.ForEach(t, tests(t), func() lucid.Adapter { return BankBinding{NewLocked(quiet())} }, lucid.Options{})
}

func TestGeneratedTestsFindTheStrictBank(t *testing.T) {
	r := lucid.Run(tests(t), func() lucid.Adapter { return BankBinding{Strict{NewLocked(quiet())}} }, lucid.Options{})
	want := "✗ test 1: step 3 (Teller[1] transfer): the code refused it: refused enabled action"
	if !strings.Contains(r.Summary(), want) {
		t.Fatal(r.Summary())
	}
}

func TestExploreAndReplay(t *testing.T) {
	bin := lucidCmd(t)
	data, err := exec.Command(bin, "schedules", model, "--action", "Teller.transfer").Output()
	if err != nil {
		t.Fatal(err)
	}
	plans := strings.Fields(string(data))
	if len(plans) != 6 {
		t.Fatal(plans)
	}
	replay := func(plan string, buggy bool) string {
		t.Helper()
		log, err := lucid.Replay(plan, func(tr *lucid.Tracer) func(int) bool {
			if buggy {
				return NewRacy(tr).Transfer
			}
			return NewLocked(tr).Transfer
		})
		if err != nil {
			t.Fatal(err)
		}
		return log
	}
	path := filepath.Join(t.TempDir(), "run.log")
	failures := map[string]string{}
	for _, plan := range plans {
		for _, buggy := range []bool{false, true} {
			log := replay(plan, buggy)
			if err := os.WriteFile(path, []byte(log), 0600); err != nil {
				t.Fatal(err)
			}
			out, err := exec.Command(bin, "verify", model, path).CombinedOutput()
			if err == nil {
				if !strings.Contains(string(out), "conforms (2 events)") {
					t.Fatal(string(out))
				}
				continue
			}
			var exit *exec.ExitError
			if !buggy || !errors.As(err, &exit) || exit.ExitCode() != 1 || !strings.Contains(string(out), "the model has alice = 10, the log has 20") {
				t.Fatal(plan, err, string(out))
			}
			t.Logf("lost update on %s", plan)
			failures[plan] = log
		}
	}
	if len(failures) != 4 {
		t.Fatal(failures)
	}
	if dir := os.Getenv("LUCID_REPLAY_DIR"); dir != "" {
		for _, plan := range plans {
			if log, ok := failures[plan]; ok {
				f, err := os.OpenFile(filepath.Join(dir, "go.log"), os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
				if err != nil {
					t.Fatal(err)
				}
				_, err = f.WriteString(log)
				if closeErr := f.Close(); err != nil || closeErr != nil {
					t.Fatal(err, closeErr)
				}
				break
			}
		}
	}
	for plan, log := range failures {
		if replay(plan, true) != log {
			t.Fatal("unstable replay", plan)
		}
	}
}

func TestAccountLifecycle(t *testing.T) {
	b := NewLocked(quiet())
	if b.CloseAccount(2) || b.OpenAccount(-1) || !b.OpenAccount(17) || !b.OpenAccount(42) || b.OpenAccount(17) || !b.Transfer(2) {
		t.Fatal("invalid open or transfer result")
	}
	old := b.book.accounts[17]
	old.balance = 5
	if b.CloseAccount(17) || b.OpenAccount(17) || b.book.accounts[17] != old {
		t.Fatal("lost funded account")
	}
	old.balance = 0
	if !b.CloseAccount(17) || b.CloseAccount(17) || b.book.accounts[17] != nil || !b.OpenAccount(17) {
		t.Fatal("invalid close or reopen")
	}
	old.balance = 99
	if b.book.accounts[17].balance != 0 || !b.CloseAccount(42) || !b.Transfer(1) {
		t.Fatal("stale reference or wrong deletion")
	}
	if a, c := b.Balances(); a != 10 || c != 20 {
		t.Fatal(a, c)
	}
}

func TestDynamicTransfers(t *testing.T) {
	b := NewLocked(quiet())
	if !b.OpenAccount(17) || !b.OpenAccount(42) || !b.TransferBetween(1, 1, 17, 20) || !b.TransferBetween(2, 17, 42, 7) {
		t.Fatal("failed to transfer between dynamic accounts")
	}
	if b.TransferBetween(1, 17, 17, 1) || b.TransferBetween(1, 17, 42, 14) || b.TransferBetween(1, 17, 42, -1) || b.TransferBetween(1, 17, 99, 1) || b.CloseAccount(17) {
		t.Fatal("accepted invalid operation")
	}
	a, _ := b.BalanceOf(17)
	c, _ := b.BalanceOf(42)
	if a != 13 || c != 7 || !b.TransferBetween(1, 17, 42, 13) || !b.CloseAccount(17) {
		t.Fatal(a, c)
	}
	if _, live := b.BalanceOf(17); live {
		t.Fatal("still live")
	}
}

func TestMutateMapDuringTransfer(t *testing.T) {
	for _, change := range []string{"replace", "remove", "insert", "other", "spend"} {
		plan := "1,2,1"
		if change == "spend" {
			plan = "1,2,1,2"
		}
		_, err := lucid.Replay(plan, func(tr *lucid.Tracer) func(int) bool {
			b := NewLocked(tr)
			if change != "insert" {
				b.OpenAccount(42)
			}
			return func(id int) bool {
				if id == 2 {
					switch change {
					case "replace":
						return b.CloseAccount(42) && b.OpenAccount(42)
					case "remove":
						return b.CloseAccount(42)
					case "insert":
						return b.OpenAccount(42)
					case "other":
						return b.OpenAccount(99)
					default:
						if b.TransferBetween(2, 1, 42, 20) {
							return false
						}
						a, _ := b.BalanceOf(1)
						c, _ := b.BalanceOf(42)
						return a == 10 && c == 20
					}
				}
				ok := change == "other" || change == "spend"
				moved := b.TransferBetween(1, 1, 42, 20)
				a, _ := b.BalanceOf(1)
				c, live := b.BalanceOf(42)
				return moved == ok && live == (change != "remove") && ((ok && a == 10 && c == 20) || (!ok && a == 30 && c == 0))
			}
		})
		if err != nil {
			t.Fatal(change, err)
		}
	}
}
