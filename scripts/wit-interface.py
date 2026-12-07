#!/usr/bin/env python3
"""Print the body of `interface NAME` from a WIT text printed by
`wasm-tools component wit`, without doc comments or indentation, so that the
interface of a built component can be compared with the generated WIT.
Usage: wit-interface.py NAME < file.wit"""
import re, sys
name, text = sys.argv[1], sys.stdin.read()
m = re.search(r"interface %s \{" % re.escape(name), text)
if not m:
    sys.exit(f"no interface {name}")
depth, i = 1, m.end()
while depth:
    depth += {"{": 1, "}": -1}.get(text[i], 0)
    i += 1
for line in text[m.end():i - 1].splitlines():
    line = line.strip()
    if line and not line.startswith("///"):
        print(line)
