package desk

import (
	"os"
	"os/exec"
	"strings"
	"testing"

	qedo "github.com/huyz0/qedo/libs/go"
)

func tests(t *testing.T) *qedo.TestFile {
	bin := os.Getenv("QEDO")
	if bin == "" {
		t.Skip("set QEDO to the qedo command to run the desk example")
	}
	out, err := exec.Command(bin, "tests", "--negative", "../../../../examples/desk.qed").Output()
	if err != nil {
		t.Fatal(err)
	}
	f, err := qedo.ParseTests(out)
	if err != nil {
		t.Fatal(err)
	}
	return f
}

func TestDesk(t *testing.T) {
	qedo.ForEach(t, tests(t), func() qedo.Adapter { return DeskBinding{NewDesk()} }, qedo.Options{})
}

func TestMistakes(t *testing.T) {
	forgetful := func() qedo.Adapter {
		d := NewDesk()
		d.forgetful = true
		return DeskBinding{d}
	}
	r := qedo.Run(tests(t), forgetful, qedo.Options{})
	if !strings.Contains(r.Summary(), "(finish): expected helped = [\"ana\"], the code has []") {
		t.Fatal(r.Summary())
	}
	// Without `reset`, a wrong start must fail.
	closed := func() qedo.Adapter { return DeskBinding{&Desk{closed: true}} }
	r = qedo.Run(tests(t), closed, qedo.Options{})
	if !strings.Contains(r.Summary(), "initial state: expected open = true, the code has false") {
		t.Fatal(r.Summary())
	}
}
