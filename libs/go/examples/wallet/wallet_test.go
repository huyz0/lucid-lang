package wallet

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
		t.Skip("set QEDO to the qedo command to run the wallet example")
	}
	out, err := exec.Command(bin, "tests", "--negative", "../../../../examples/wallet.qed").Output()
	if err != nil {
		t.Fatal(err)
	}
	f, err := qedo.ParseTests(out)
	if err != nil {
		t.Fatal(err)
	}
	return f
}

func TestPurse(t *testing.T) {
	qedo.ForEach(t, tests(t), func() qedo.Adapter { return WalletBinding{&Purse{}} }, qedo.Options{})
}

func TestCareless(t *testing.T) {
	r := qedo.Run(tests(t), func() qedo.Adapter { return WalletBinding{&Careless{}} }, qedo.Options{})
	if !strings.Contains(r.Summary(), "(spend(n: 3)): refusal check failed: accepted disabled action") {
		t.Fatal(r.Summary())
	}
}
