package cases

// host: Setter
class Setter {
    private var alice = 10
    private var bob = 120
        set(value) {
            field = value
            alice = 99 // here
        }

    // expect: wrong update
    fun transfer(): Boolean {
        if (alice < 10) return false
        alice -= 10
        bob += 10
        return true
    }
}
