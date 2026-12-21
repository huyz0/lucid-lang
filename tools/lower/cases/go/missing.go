package cases

// The model names a field that does not exist.
// host: Limited
type Limited struct{ limit int }

// expect: unsupported the type has no field limits
func (l *Limited) Keep() {}
