package cases

import (
	"context"
	"fmt"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"
)

type Shop struct{ pool *pgxpool.Pool }

// Show reads an order, and writes a line into the history.
func (s *Shop) Show(ctx context.Context, order int) (thing string, err error) {
	conn, err := s.pool.Acquire(ctx)
	if err != nil {
		return "", err
	}
	defer conn.Release()
	err = conn.QueryRow(ctx, "SELECT thing FROM orders WHERE id = $1", order).Scan(&thing)
	if err != nil {
		return "", err
	}
	return thing, s.remember(ctx, conn, fmt.Sprintf("Somebody looked at order %d", order))
}

func (s *Shop) remember(ctx context.Context, conn *pgxpool.Conn, line string) (err error) {
	_, err = conn.Exec(ctx, "INSERT INTO history (line) VALUES ($1)", line)
	return err
}

func TestConnections(t *testing.T) {
	config, err := pgxpool.ParseConfig(startDatabase(t))
	check(t, err)
	config.MaxConns = 1
	pool, err := pgxpool.NewWithConfig(context.Background(), config)
	check(t, err)
	_, err = pool.Exec(context.Background(), `
		CREATE TABLE orders (id bigint PRIMARY KEY, thing text);
		CREATE TABLE history (line text);
		INSERT INTO orders VALUES (1, 'robot')`)
	check(t, err)

	// Whoever waits 2 seconds gets an error.
	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()
	shop := &Shop{pool}
	thing, err := shop.Show(ctx, 1)
	if err != nil || thing != "robot" {
		t.Fatalf("got %q and the error %v", thing, err)
	}
	if n := pool.Stat().AcquiredConns(); n > 0 {
		t.Fatalf("connections that were not given back: %d", n)
	}
	var lines int
	err = pool.QueryRow(context.Background(), "SELECT count(*) FROM history").Scan(&lines)
	if err != nil || lines != 1 {
		t.Errorf("the history has %d lines, and the error is %v", lines, err)
	}
	pool.Close()
}
