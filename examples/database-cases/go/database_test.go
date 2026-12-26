package cases

import (
	"fmt"
	"net"
	"testing"
	"time"

	embedded "github.com/fergusstrange/embedded-postgres"
)

// startDatabase starts a PostgreSQL of its own, with nothing in it, and
// returns its address. The first time, it downloads the program.
func startDatabase(t *testing.T) string {
	t.Helper()
	door, err := net.Listen("tcp", "localhost:0") // Finds a free port.
	check(t, err)
	port := door.Addr().(*net.TCPAddr).Port
	door.Close()
	database := embedded.NewDatabase(embedded.DefaultConfig().
		Port(uint32(port)).
		RuntimePath(t.TempDir()).
		StartTimeout(time.Minute).
		Logger(nil))
	check(t, database.Start())
	t.Cleanup(func() {
		if err := database.Stop(); err != nil {
			t.Error(err)
		}
	})
	return fmt.Sprintf("postgres://postgres:postgres@localhost:%d/postgres?sslmode=disable", port)
}

func check(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}
