class Jar {
    private var cookies = 3
    private var eaten = 0

    /** Gives a kid one cookie, or says no when the jar is empty. */
    fun take(kid: Int): Boolean {
        if (cookies == 0) return false
        cookies--
        eaten++
        return true
    }

    fun reset(cookies: Int, eaten: Int) {
        this.cookies = cookies
        this.eaten = eaten
    }

    fun observe() = Pair(cookies, eaten)
}
