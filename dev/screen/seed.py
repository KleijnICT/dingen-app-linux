#!/usr/bin/env python3
"""seed.py: fills the test server on 8183 for the screen runs.

As test@example.com: an agent "Claude" with manage access to everything;
as that agent (MCP): an area, a project with tasks, one completed, one
changed; a second account invited@example.com made with an invitation.
Prints the agent's token on the last line. Only talks to localhost.
"""
import http.cookiejar, json, urllib.request

BASE = "http://localhost:8183"
jar = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))


def call(method, path, body=None, token=None, opener=jar):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(BASE + path, data=data, method=method)
    req.add_header("content-type", "application/json")
    req.add_header("accept", "application/json, text/event-stream")
    if token:
        req.add_header("authorization", "Bearer " + token)
    with opener.open(req) as res:
        text = res.read().decode()
    if text.startswith("event:") or "\ndata: " in text or text.startswith("data: "):
        text = next(l[6:] for l in text.splitlines() if l.startswith("data: "))
    return json.loads(text) if text else {}


def tool(token, name, args):
    answer = call("POST", "/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                                   "params": {"name": name, "arguments": args}}, token,
                  urllib.request.build_opener())
    text = answer["result"]["content"][0]["text"]
    assert not answer["result"].get("isError"), text
    return json.loads(text)


call("POST", "/api/auth/login", {"email": "test@example.com", "password": "correct horse battery"})
made = call("POST", "/api/agents", {"name": "Claude", "icon": "bot", "color": "purple",
                                    "grants": [{"scope": "all", "level": "manage"}]})
token = made["token"]
call("POST", "/mcp", {"jsonrpc": "2.0", "id": 0, "method": "initialize",
                      "params": {"protocolVersion": "2025-03-26", "capabilities": {},
                                 "clientInfo": {"name": "seed", "version": "1"}}},
     token, urllib.request.build_opener())
area = tool(token, "create_area", {"title": "Home"})
project = tool(token, "create_project", {"title": "Garden", "area": area["id"]})
water = tool(token, "create_task", {"title": "Water the plants", "when": "today", "project": project["id"]})
compost = tool(token, "create_task", {"title": "Buy compost", "notes": "two bags", "project": project["id"]})
tool(token, "create_task", {"title": "Call the plumber", "when": "today"})
tool(token, "complete_task", {"id": water["id"]})
tool(token, "update_task", {"id": compost["id"], "when": "anytime", "deadline": "2026-12-01"})

call("PUT", "/api/admin/registration", {"mode": "invite"})
invite = call("POST", "/api/invitations")["token"]
call("POST", "/api/auth/register", {"email": "invited@example.com", "password": "correct horse battery",
                                    "invite": invite}, opener=urllib.request.build_opener())
call("POST", "/api/admin/backups")
print(token)
