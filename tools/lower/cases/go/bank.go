package cases

// The model lets bob reach 130, which does not fit in eight bits.
// host: Small
type Small struct{ alice, bob int8 }

// expect: wrong update
func (b *Small) Transfer() bool {
	if b.alice < 10 {
		return false
	}
	b.alice -= 10
	b.bob += 10 // here
	return true
}

// host: Large
type Large struct{ alice, bob uint8 }

// expect: proved
func (b *Large) TransferLarge() bool {
	if b.alice < 10 {
		return false
	}
	b.alice, b.bob = b.alice-10, b.bob+10
	return true
}
