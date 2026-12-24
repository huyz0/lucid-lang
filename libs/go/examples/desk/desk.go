// Package desk is `examples/desk.qed` in Go: a type without methods for tests.
package desk

// Kid is the name of a kid.
type Kid string

// Desk helps one kid at a time.
//
// @qedo.model Help_desk Desk
// @qedo.field now helping
// @qedo.action Kid.join Join
// @qedo.action call Call
// @qedo.action finish Finish
// @qedo.action close Close
type Desk struct {
	closed  bool
	line    []Kid
	helping *Kid
	helped  map[Kid]struct{}
	// Buggy: a kid that leaves is not noted.
	forgetful bool
}

// NewDesk opens a desk.
func NewDesk() *Desk { return &Desk{helped: map[Kid]struct{}{}} }

// IsOpen says whether kids can still join.
func (d *Desk) IsOpen() bool { return !d.closed }

// Join puts a kid at the end of the line.
func (d *Desk) Join(kid Kid) bool {
	if d.closed {
		return false
	}
	for _, other := range d.line {
		if other == kid {
			return false
		}
	}
	d.line = append(d.line, kid)
	return true
}

// Call helps the first kid of the line.
func (d *Desk) Call() bool {
	if d.helping != nil || len(d.line) == 0 {
		return false
	}
	kid := d.line[0]
	d.helping, d.line = &kid, d.line[1:]
	return true
}

// Finish says goodbye to the kid.
func (d *Desk) Finish() bool {
	if d.helping == nil {
		return false
	}
	if !d.forgetful {
		d.helped[*d.helping] = struct{}{}
	}
	d.helping = nil
	return true
}

// Close lets nobody else join.
func (d *Desk) Close() bool {
	was := !d.closed
	d.closed = true
	return was
}
