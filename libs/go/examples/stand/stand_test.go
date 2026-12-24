package stand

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
		t.Skip("set QEDO to the qedo command to run the stand example")
	}
	out, err := exec.Command(bin, "tests", "--negative", "../../../../examples/stand.qed").Output()
	if err != nil {
		t.Fatal(err)
	}
	f, err := qedo.ParseTests(out)
	if err != nil {
		t.Fatal(err)
	}
	return f
}

func TestStand(t *testing.T) {
	qedo.ForEach(t, tests(t), func() qedo.Adapter { return StandBinding{&Stand{}} }, qedo.Options{})
}

func TestForgetful(t *testing.T) {
	r := qedo.Run(tests(t), func() qedo.Adapter { return StandBinding{&Stand{forgetful: true}} }, qedo.Options{})
	if !strings.Contains(r.Summary(), "(pour(n: 1)): refusal check failed: accepted disabled action") {
		t.Fatal(r.Summary())
	}
}
