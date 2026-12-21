package bank

// @lucid.part Bank
internal class Account(@Volatile var balance: Int)

internal class Book {
    val accounts = mutableMapOf(
        1 to Account(INITIAL_ALICE),
        2 to Account(0),
    )

    fun openAccount(id: Int): Boolean {
        if (id <= 2 || accounts.containsKey(id)) return false
        accounts[id] = Account(0)
        return true
    }

    fun closeAccount(id: Int): Boolean {
        if (id <= 2 || !accounts.containsKey(id)) return false
        if (accounts.getValue(id).balance != 0) return false
        accounts.remove(id)
        return true
    }
}
