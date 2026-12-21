"""Disposable, in-memory bank. Run with python3 bank_service.py [port]."""
import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer


class Bank(BaseHTTPRequestHandler):
    def reply(self, data):
        body = json.dumps(data).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path != "/balances":
            return self.send_error(404)
        self.reply(self.server.balances)

    def do_POST(self):
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path == "/test/reset":
            self.server.balances = data
            return self.reply({})
        if self.path != "/transfer":
            return self.send_error(404)
        if data.get("teller") not in (1, 2):
            return self.send_error(400)
        balances = self.server.balances
        accepted = balances["fromBalance"] >= 10
        if accepted:
            balances["fromBalance"] -= 10
            balances["toBalance"] += 10
        self.reply({"ok": accepted})


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8080
    with HTTPServer(("127.0.0.1", port), Bank) as server:
        server.balances = {"fromBalance": 30, "toBalance": 0}
        print(f"http://127.0.0.1:{server.server_port}", flush=True)
        server.serve_forever()
