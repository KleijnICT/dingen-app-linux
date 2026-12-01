#!/usr/bin/env python3
"""A mail server for tests that delivers nothing: it accepts SMTP on
127.0.0.1 and writes every mail to a file in a directory.

    python3 -I dev/screen/smtp-sink.py <port> <directory> [refuse]

With `refuse` it answers every mail with 550, so the Dingen server reports
`mail_failed`. No TLS and no login: point the server at it with
SMTP_HOST=127.0.0.1 SMTP_PORT=<port> SMTP_FROM=... and nothing else.
"""

import os
import socketserver
import sys
import time

PORT = int(sys.argv[1])
DIRECTORY = sys.argv[2]
REFUSE = len(sys.argv) > 3 and sys.argv[3] == "refuse"


class Session(socketserver.StreamRequestHandler):
    def say(self, line):
        self.wfile.write((line + "\r\n").encode())
        self.wfile.flush()

    def handle(self):
        self.say("220 sink ESMTP")
        envelope = {"from": "", "to": []}
        while True:
            raw = self.rfile.readline()
            if not raw:
                return
            line = raw.decode("utf-8", "replace").rstrip("\r\n")
            verb = line[:4].upper()
            if verb in ("EHLO", "HELO"):
                self.say("250-sink" if verb == "EHLO" else "250 sink")
                if verb == "EHLO":
                    self.say("250 8BITMIME")
            elif verb == "MAIL":
                envelope = {"from": line[10:].strip(), "to": []}
                self.say("250 OK")
            elif verb == "RCPT":
                envelope["to"].append(line[8:].strip())
                self.say("550 refused by the test sink" if REFUSE else "250 OK")
            elif verb == "DATA":
                self.say("354 go on")
                lines = []
                while True:
                    data = self.rfile.readline()
                    if not data or data in (b".\r\n", b".\n"):
                        break
                    if data.startswith(b".."):
                        data = data[1:]
                    lines.append(data)
                name = os.path.join(DIRECTORY, f"{time.time_ns()}.eml")
                with open(name, "wb") as out:
                    out.write(f"X-Envelope-From: {envelope['from']}\r\n".encode())
                    out.write(f"X-Envelope-To: {', '.join(envelope['to'])}\r\n".encode())
                    out.writelines(lines)
                self.say("250 OK stored")
            elif verb == "RSET":
                envelope = {"from": "", "to": []}
                self.say("250 OK")
            elif verb == "NOOP":
                self.say("250 OK")
            elif verb == "QUIT":
                self.say("221 bye")
                return
            else:
                self.say("502 not here")


class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


os.makedirs(DIRECTORY, exist_ok=True)
with Server(("127.0.0.1", PORT), Session) as server:
    server.serve_forever()
