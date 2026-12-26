package cases

import (
	"context"
	"slices"
	"testing"

	"github.com/jackc/pgx/v5"
)

type Printer struct {
	conn    *pgx.Conn
	printed []int64
}

// Print prints all orders that have no mark yet.
func (p *Printer) Print(ctx context.Context) ([]int64, error) {
	rows, err := p.conn.Query(ctx, "SELECT id FROM orders WHERE printed_at IS NULL ORDER BY id")
	if err != nil {
		return nil, err
	}
	paper, err := pgx.CollectRows(rows, pgx.RowTo[int64])
	p.printed = append(p.printed, paper...)
	return paper, err
}

// Mark marks the orders that are on the paper.
func (p *Printer) Mark(ctx context.Context, paper []int64) error {
	_, err := p.conn.Exec(ctx, "UPDATE orders SET printed_at = now() WHERE id = ANY ($1)", paper)
	return err
}

const add = "INSERT INTO orders (thing) VALUES ('robot')"

// newOrders starts a database with an empty table. It returns what Zoe and Tim
// use to run SQL, and the printer. Each has a connection.
func newOrders(t *testing.T) (zoe, tim func(sql string), printer *Printer) {
	address := startDatabase(t)
	connect := func() *pgx.Conn {
		conn, err := pgx.Connect(context.Background(), address)
		check(t, err)
		t.Cleanup(func() { conn.Close(context.Background()) })
		return conn
	}
	customer := func() func(string) {
		conn := connect()
		return func(sql string) {
			_, err := conn.Exec(context.Background(), sql)
			check(t, err)
		}
	}
	zoe, tim = customer(), customer()
	zoe("CREATE TABLE orders (id bigserial PRIMARY KEY, thing text, printed_at timestamptz)")
	return zoe, tim, &Printer{conn: connect()}
}

func TestOrderShowsUpLate(t *testing.T) {
	ctx := context.Background()
	zoe, tim, printer := newOrders(t)
	zoe("BEGIN")
	zoe(add) // Order 1. Nobody else can see it yet.
	tim(add) // Order 2.
	paper, err := printer.Print(ctx)
	check(t, err)
	zoe("COMMIT")
	check(t, printer.Mark(ctx, paper))
	paper, err = printer.Print(ctx)
	check(t, err)
	check(t, printer.Mark(ctx, paper))
	if !slices.Equal(printer.printed, []int64{2, 1}) {
		t.Errorf("printed %v", printer.printed)
	}
}

func TestOrderInTheMiddle(t *testing.T) {
	ctx := context.Background()
	zoe, tim, printer := newOrders(t)
	zoe(add) // Order 1.
	paper, err := printer.Print(ctx)
	check(t, err)
	tim(add) // Order 2, before the marks.
	check(t, printer.Mark(ctx, paper))
	paper, err = printer.Print(ctx)
	check(t, err)
	check(t, printer.Mark(ctx, paper))
	if !slices.Equal(printer.printed, []int64{1, 2}) {
		t.Errorf("printed %v", printer.printed)
	}
}
