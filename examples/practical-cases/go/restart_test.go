package cases

import (
	"context"
	"io"
	"net/http"
	"net/http/httptest"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

// A Server is a real web server, but its work is only to wait.
type Server struct {
	http    *httptest.Server
	leaving atomic.Bool
}

func startServer() *Server {
	s := &Server{}
	s.http = httptest.NewServer(http.HandlerFunc(s.answer))
	return s
}

func (s *Server) answer(w http.ResponseWriter, r *http.Request) {
	switch r.URL.Path {
	case "/ready":
		if s.leaving.Load() {
			w.WriteHeader(http.StatusServiceUnavailable) // The sign on the door.
		}
		return
	case "/slow":
		time.Sleep(2000 * time.Millisecond)
	default:
		time.Sleep(20 * time.Millisecond)
	}
	io.WriteString(w, "Here you are")
}

func (s *Server) Stop() {
	s.leaving.Store(true)
	time.Sleep(time.Second)                      // The load balancer notices.
	s.http.Config.Shutdown(context.Background()) // Closes the door, and waits for the last answer.
}

// ask returns whether there was a good answer.
func (s *Server) ask(path string) bool {
	response, err := http.Get(s.http.URL + path)
	if err != nil {
		return false
	}
	defer response.Body.Close()
	_, err = io.ReadAll(response.Body)
	return err == nil && response.StatusCode == http.StatusOK
}

func TestRestart(t *testing.T) {
	old, fresh := startServer(), startServer()
	if !old.ask("/ready") {
		t.Fatal("the old server must be ready at the start")
	}

	// The pretend load balancer sends everybody to the same server.
	var target atomic.Pointer[Server]
	target.Store(old)
	var done atomic.Bool
	var lost atomic.Int32
	var customers sync.WaitGroup
	for range 3 {
		customers.Add(1)
		go func() {
			defer customers.Done()
			for !done.Load() {
				if !target.Load().ask("/") {
					lost.Add(1)
				}
			}
		}()
	}
	slow, stopped := make(chan bool), make(chan bool)
	go func() { slow <- old.ask("/slow") }()
	time.Sleep(200 * time.Millisecond)

	go func() { old.Stop(); close(stopped) }()
	time.Sleep(100 * time.Millisecond) // It takes a moment until the load balancer looks.
	if !old.ask("/ready") {
		target.Store(fresh)
	}
	<-stopped
	done.Store(true)
	customers.Wait()
	fresh.Stop()

	if n := lost.Load(); n > 0 {
		t.Errorf("lost requests: %d", n)
	}
	if !<-slow {
		t.Error("the slow request: no answer")
	}
	if target.Load() != fresh {
		t.Error("the load balancer didn’t notice")
	}
}
