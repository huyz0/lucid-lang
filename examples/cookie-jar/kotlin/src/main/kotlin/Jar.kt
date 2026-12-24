class Jar {
    var cookies = 3
        private set
    var eaten = 0
        private set

    /** Gives a kid one cookie, or says no when the jar is empty. */
    fun take(kid: Int): Boolean {
        if (cookies == 0) return false
        cookies--
        eaten++
        return true
    }
}
