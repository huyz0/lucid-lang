package jar

// CookieJar is the real jar.
type CookieJar struct {
	cookies, eaten int
}

// Take gives a kid one cookie, or says no when the jar is empty.
func (j *CookieJar) Take(kid int) bool {
	if j.cookies == 0 {
		return false
	}
	j.cookies--
	j.eaten++
	return true
}

func (j *CookieJar) Reset(cookies, eaten int) {
	j.cookies, j.eaten = cookies, eaten
}

func (j *CookieJar) Observe() (int, int) {
	return j.cookies, j.eaten
}

// Jar lists the methods that Qedo needs.
type Jar interface {
	Take(kid int) bool
	Reset(cookies, eaten int)
	Observe() (cookies, eaten int)
}
