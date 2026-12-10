#!/usr/bin/env python3
"""What VerilogEval asks for, against what qed's hardware language expresses
(roadmap step 19d, the deterministic part: no LLM).

For every problem of VerilogEval v2 (spec-to-RTL), Yosys elaborates the
reference solution (`proc; flatten; opt -full; memory -nomap`) and the cells
it keeps are sorted into the constructs a qed model would need:

- registers (flip-flops) or none (purely combinational outputs);
- whole-number arithmetic and comparisons, multiplexers;
- bit-level logic on vectors (and, or, xor, not on more than one bit;
  reductions; shifts; bit selects by a variable), and bit-level wiring
  (a cell input or an output that is not a whole word: concatenation,
  selection, reordering);
- memories, latches, asynchronous resets or loads, falling-edge clocks.

qed's hardware target today: registers holding whole numbers with ranges,
truth values and enumerations, one event per clock cycle, arithmetic and
comparisons; outputs are registers. So a problem is *in reach* when it needs
registers and nothing beyond that; *combinational* problems need outputs
computed in the same cycle; the other categories name the construct missing.

usage: verilog-eval-census.py DATASET_DIR OUT.json   (Yosys on PATH)
"""
import json
import os
import re
import subprocess
import sys
import tempfile

BITWISE = {"$and", "$or", "$xor", "$xnor", "$not"}
REDUCE = {"$reduce_and", "$reduce_or", "$reduce_xor", "$reduce_xnor"}
SHIFT = {"$shl", "$shr", "$sshl", "$sshr", "$shift", "$shiftx"}
ARITH = {"$add", "$sub", "$mul", "$div", "$mod", "$neg", "$pos", "$divfloor", "$modfloor", "$pow"}
COMPARE = {"$lt", "$le", "$gt", "$ge", "$eq", "$ne", "$eqx", "$nex"}
LOGIC = {"$logic_and", "$logic_or", "$logic_not", "$reduce_bool"}
MUX = {"$mux", "$pmux", "$bmux", "$demux"}
FF = {"$dff", "$dffe", "$sdff", "$sdffe", "$sdffce"}
ASYNC = {"$adff", "$adffe", "$aldff", "$aldffe", "$dffsr", "$dffsre"}
LATCH = {"$dlatch", "$adlatch", "$dlatchsr", "$sr"}
MEMORY = {"$mem", "$mem_v2", "$memrd", "$memrd_v2", "$memwr", "$memwr_v2", "$meminit", "$meminit_v2"}


def width(cell):
    p = cell.get("parameters", {})
    w = 0
    for k in ("WIDTH", "A_WIDTH", "Y_WIDTH"):
        if k in p:
            w = max(w, int(p[k], 2) if set(p[k]) <= {"0", "1"} else int(p[k]))
    return w


def census(ref):
    with tempfile.TemporaryDirectory() as d:
        out = os.path.join(d, "n.json")
        # Yosys 0.33 refuses an `always_comb` that leaves a signal unassigned
        # on some path (several references do, with a default before the
        # case); read it as the `always @(*)` it means.
        src = os.path.join(d, "ref.sv")
        text = open(ref).read()
        converted = re.search(r"\balways_comb\b", text) is not None
        open(src, "w").write(re.sub(r"\balways_comb\b", "always @(*)", text))
        ref = src
        script = (
            f"read_verilog -sv {ref}; hierarchy -top RefModule; proc; flatten; "
            f"opt -full; memory -nomap; opt_clean; write_json {out}"
        )
        r = subprocess.run(["yosys", "-q", "-p", script], capture_output=True, text=True)
        if r.returncode != 0:
            return {"error": (r.stderr or r.stdout).strip().splitlines()[-1:]}
        net = json.load(open(out))
    mod = net["modules"]["RefModule"]
    types = {}
    needs = set()
    for c in mod["cells"].values():
        t = c["type"]
        types[t] = types.get(t, 0) + 1
        w = width(c)
        if t in FF:
            needs.add("registers")
            if c["parameters"].get("CLK_POLARITY") in ("0", "00000000000000000000000000000000"):
                needs.add("falling edge")
        elif t in ASYNC:
            needs.update(["registers", "asynchronous reset"])
        elif t in LATCH:
            # A latch from an `always_comb` read as `always @(*)` is the
            # unassigned path Yosys complained about, not a latch meant.
            if not converted:
                needs.add("latch")
        elif t in MEMORY:
            needs.add("memory")
        elif t in BITWISE and w > 1:
            needs.add("bit-level logic")
        elif t in REDUCE and w > 1:
            needs.add("bit-level logic")
        elif t in SHIFT:
            needs.add("bit-level logic")
        elif t in ARITH:
            needs.add("arithmetic")
        elif t in COMPARE:
            needs.add("comparison")
        elif t in MUX or t in LOGIC or t in BITWISE or t in REDUCE:
            pass
        else:
            needs.add("other: " + t)
    # Words: what cells drive and what the module takes as inputs. A cell
    # input or a module output that is not a whole word (extended with zeros
    # or its sign bit) is wired bit by bit: concatenation, selection,
    # reordering.
    words = {tuple(p["bits"]) for p in mod["ports"].values() if p["direction"] == "input"}
    for c in mod["cells"].values():
        for port, d in c.get("port_directions", {}).items():
            if d == "output":
                words.add(tuple(c["connections"][port]))

    def whole(bits):
        bits = list(bits)
        if len(bits) <= 1 or all(isinstance(b, str) for b in bits):
            return True
        # Drop the extension: constant zeros, or copies of the top bit.
        while len(bits) > 1 and (bits[-1] in ("0", "x") or bits[-1] == bits[-2]):
            bits.pop()
        return any(tuple(bits) == w[: len(bits)] and all(x in ("0", "x") or x == w[len(bits) - 1] for x in w[len(bits):]) or tuple(bits) == w for w in words)

    for c in mod["cells"].values():
        for port, d in c.get("port_directions", {}).items():
            if d == "input" and not whole(c["connections"][port]):
                needs.add("bit-level wiring")
    for p in mod["ports"].values():
        if p["direction"] == "output" and not whole(p["bits"]):
            needs.add("bit-level wiring")
    ports = {n: len(p["bits"]) for n, p in mod["ports"].items()}
    if "registers" not in needs:
        needs.add("combinational outputs")
    beyond = sorted(needs - {"registers", "arithmetic", "comparison"})
    category = "in reach" if not beyond else ("combinational" if beyond == ["combinational outputs"] else "beyond")
    return {"cells": types, "needs": sorted(needs), "ports": ports, "category": category}


def main():
    data, out = sys.argv[1], sys.argv[2]
    problems = sorted(f[: -len("_ref.sv")] for f in os.listdir(data) if f.endswith("_ref.sv"))
    results = {p: census(os.path.join(data, p + "_ref.sv")) for p in problems}
    count = {}
    needs = {}
    for r in results.values():
        count[r.get("category", "error")] = count.get(r.get("category", "error"), 0) + 1
        for n in r.get("needs", []):
            needs[n] = needs.get(n, 0) + 1
    summary = {"problems": len(problems), "categories": count, "needs": dict(sorted(needs.items()))}
    json.dump({"summary": summary, "problems": results}, open(out, "w"), indent=1, sort_keys=True)
    open(out, "a").write("\n")
    print(json.dumps(summary, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
