import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.io.IOException
import java.net.InetSocketAddress
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse.BodyHandlers
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

private val threads = Executors.newCachedThreadPool { work -> thread(start = false, isDaemon = true) { work.run() } }
private val client = HttpClient.newHttpClient()

/** A real web server, but its work is only to wait. */
private class Server {
    @Volatile
    var leaving = false
    val http: HttpServer = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)

    init {
        http.executor = threads
        http.createContext("/") { answer(it) }
        http.start()
    }

    fun answer(exchange: HttpExchange) {
        val path = exchange.requestURI.path
        var status = 200
        if (path == "/ready") {
            if (leaving) status = 503 // The sign on the door.
        } else {
            Thread.sleep(if (path == "/slow") 1500 else 20)
        }
        val text = "Here you are".toByteArray()
        exchange.responseHeaders.set("Connection", "close") // Each guest is a new one.
        exchange.sendResponseHeaders(status, text.size.toLong())
        exchange.responseBody.use { it.write(text) }
    }

    fun stop() {
        leaving = true
        Thread.sleep(1000) // The load balancer notices.
        http.stop(10) // Closes the door, and waits up to 10 seconds for the last answer.
    }

    /** Returns whether there was a good answer. */
    fun ask(path: String): Boolean {
        val address = URI("http://127.0.0.1:${http.address.port}$path")
        return try {
            client.send(HttpRequest.newBuilder(address).build(), BodyHandlers.ofString()).statusCode() == 200
        } catch (e: IOException) {
            false
        }
    }
}

class RestartTest {
    @Volatile
    private var target = Server()

    @Volatile
    private var busy = true

    @Test
    fun restart() {
        val old = target
        val fresh = Server()
        assertTrue(old.ask("/ready"), "ready at the start")

        // The pretend load balancer sends everybody to the same server: `target`.
        val lost = AtomicInteger()
        val customers = List(3) {
            thread { while (busy) if (!target.ask("/")) lost.incrementAndGet() }
        }
        val slow = threads.submit(Callable { old.ask("/slow") })
        Thread.sleep(200)

        val stopping = thread { old.stop() }
        Thread.sleep(100) // It takes a moment until the load balancer looks.
        if (!old.ask("/ready")) target = fresh
        stopping.join()
        busy = false
        customers.forEach { it.join() }
        fresh.stop()

        assertEquals(0, lost.get(), "lost requests")
        assertTrue(slow.get(), "the slow request")
        assertSame(fresh, target, "the server at the end")
    }
}
