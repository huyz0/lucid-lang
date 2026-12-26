use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::Mutex;
use std::thread::{scope, sleep};
use std::time::Duration;

/// A tiny real web server, but its work is only to wait. In your program, a
/// library does what `run` does.
struct Server {
    address: SocketAddr,
    leaving: AtomicBool,
    closed: AtomicBool,
}

impl Server {
    fn new(door: &TcpListener) -> Server {
        let address = door.local_addr().unwrap();
        Server { address, leaving: AtomicBool::new(false), closed: AtomicBool::new(false) }
    }

    /// Each request gets a thread. `scope` waits for all of them at the end.
    fn run(&self, door: TcpListener) {
        scope(|threads| {
            for guest in door.incoming() {
                if self.closed.load(SeqCst) {
                    break;
                }
                threads.spawn(|| self.answer(guest.unwrap()));
            }
            drop(door);
        });
    }

    fn answer(&self, mut guest: TcpStream) {
        let mut request = BufReader::new(&guest).lines().map_while(Result::ok);
        let first = request.next().unwrap_or_default();
        request.find(|line| line.is_empty()); // The end of the request.
        let mut status = "200 OK";
        if first.contains(" /ready ") {
            if self.leaving.load(SeqCst) {
                status = "503 Service Unavailable"; // The sign on the door.
            }
        } else {
            sleep(Duration::from_millis(if first.contains(" /slow ") { 2000 } else { 20 }));
        }
        let _ = write!(guest, "HTTP/1.1 {status}\r\nConnection: close\r\n\r\nHere you are");
    }

    fn stop(&self) {
        self.leaving.store(true, SeqCst);
        sleep(Duration::from_millis(1000)); // The load balancer notices.
        self.closed.store(true, SeqCst); // Closes the door.
        let _ = TcpStream::connect(self.address); // Wakes `run`, so that it sees it.
    }

    /// Returns whether there was a good answer.
    fn ask(&self, path: &str) -> bool {
        let mut answer = String::new();
        TcpStream::connect(self.address)
            .and_then(|mut server| {
                write!(server, "GET {path} HTTP/1.1\r\nHost: shop\r\nConnection: close\r\n\r\n")?;
                server.read_to_string(&mut answer)
            })
            .is_ok_and(|_| answer.starts_with("HTTP/1.1 200"))
    }
}

#[test]
fn restart() {
    let doors = [(); 2].map(|()| TcpListener::bind("127.0.0.1:0").unwrap());
    let [old, fresh] = [Server::new(&doors[0]), Server::new(&doors[1])];
    let [old_door, fresh_door] = doors;

    // The pretend load balancer sends everybody to the same server.
    let target = Mutex::new(&old);
    let busy = AtomicBool::new(true);
    let lost = AtomicUsize::new(0);
    let customer = || {
        while busy.load(SeqCst) {
            let server = *target.lock().unwrap();
            if !server.ask("/") {
                lost.fetch_add(1, SeqCst);
            }
        }
    };
    scope(|threads| {
        threads.spawn(|| fresh.run(fresh_door));
        let running = threads.spawn(|| old.run(old_door));
        let ready = old.ask("/ready");
        let customers = [(); 3].map(|()| threads.spawn(customer));
        let slow = threads.spawn(|| old.ask("/slow"));
        sleep(Duration::from_millis(200));

        threads.spawn(|| old.stop());
        sleep(Duration::from_millis(100)); // It takes a moment until the load balancer looks.
        if !old.ask("/ready") {
            *target.lock().unwrap() = &fresh;
        }
        running.join().unwrap();
        busy.store(false, SeqCst);
        for customer in customers {
            customer.join().unwrap();
        }
        fresh.stop();
        assert!(ready, "ready at the start");
        assert!(slow.join().unwrap(), "the slow request");
    });
    assert_eq!(lost.into_inner(), 0, "lost requests");
    assert!(std::ptr::eq(target.into_inner().unwrap(), &fresh), "the load balancer didn’t notice");
}
