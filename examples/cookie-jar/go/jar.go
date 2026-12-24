package jar

// Jar is the real jar.
type Jar struct {
	cookies, eaten int
}

// Take gives a kid one cookie, or says no when the jar is empty.
func (j *Jar) Take(kid int) bool {
	if j.cookies == 0 {
		return false
	}
	j.cookies--
	j.eaten++
	return true
}
