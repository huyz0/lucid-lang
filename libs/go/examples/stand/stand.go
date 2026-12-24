// Package stand is examples/stand.qed in Go: a struct whose methods say in
// different ways that they refused.
package stand

import "errors"

// A Stand sells lemonade.
//
// @qedo.model Lemonade_stand Stand
// @qedo.state cups
// @qedo.reset Reset
// @qedo.observe Cups
// @qedo.action pour Pour
// @qedo.action sell Sell
// @qedo.action give Give
// @qedo.action spill Spill
type Stand struct {
	cups int
	// Forgetful is buggy: it does not say that the cups did not fit.
	forgetful bool
}

var errFull = errors.New("there is no room for more cups")

func (s *Stand) Reset(cups int) { s.cups = cups }

func (s *Stand) Cups() int { return s.cups }

// Pour returns an error if the cups do not fit.
func (s *Stand) Pour(n int) error {
	if s.cups+n > 3 {
		if s.forgetful {
			return nil
		}
		return errFull
	}
	s.cups += n
	return nil
}

// Sell returns the price of a cup, if there is one.
func (s *Stand) Sell() (int, bool) {
	if s.cups == 0 {
		return 0, false
	}
	s.cups--
	return 25, true
}

// Give returns false if there are too few cups. An error is something else.
func (s *Stand) Give(n int) (bool, error) {
	if n < 0 {
		return false, errors.New("cannot give fewer than no cups")
	}
	if n > s.cups {
		return false, nil
	}
	s.cups -= n
	return true, nil
}

// Spill always works.
func (s *Stand) Spill() { s.cups = 0 }
