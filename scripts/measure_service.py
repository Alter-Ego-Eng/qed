"""Resources of the running generated shop (local profile): request latency
of a health check, a write and a read through its API (sequential, one
client), then prints a Markdown table. The image size and memory are added
by scripts/e2e-local.sh. Usage: measure_service.py TOKEN_FILE [N]
"""

import json
import sys
import time
import urllib.request

BASE = "http://127.0.0.1:8080"
TOKEN = open(sys.argv[1]).read().strip()
N = int(sys.argv[2]) if len(sys.argv) > 2 else 300


def call(method, path, body=None):
    data = None if body is None else json.dumps(body).encode()
    r = urllib.request.Request(BASE + path, data=data, method=method)
    if data is not None:
        r.add_header("Content-Type", "application/json")
    r.add_header("Authorization", "Bearer " + TOKEN)
    with urllib.request.urlopen(r, timeout=10) as response:
        response.read()
        return response.status


def measure(what, method, path, body=None):
    times = []
    for i in range(N):
        b = body(i) if callable(body) else body
        start = time.perf_counter()
        call(method, path, b)
        times.append((time.perf_counter() - start) * 1000)
    times.sort()
    pick = lambda q: times[min(len(times) - 1, int(q * len(times)))]
    print(f"| {what} | {N} | {pick(0.5):.2f} | {pick(0.95):.2f} | {pick(0.99):.2f} |")


print("| Request | Count | p50 (ms) | p95 (ms) | p99 (ms) |")
print("| --- | ---: | ---: | ---: | ---: |")
measure("GET /health", "GET", "/health")
measure("POST /api/customers (insert)", "POST", "/api/customers",
        lambda i: {"name": f"Load {i}", "email": f"load{i}@example.org"})
measure("GET /api/customers (list)", "GET", "/api/customers")
