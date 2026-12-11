#!/usr/bin/env bash
# Hardware: every hardware model generates SystemVerilog that Verilator lints
# without a warning (-Wall), that behaves as modelled in simulation (a
# hand-written testbench, with the generated assertions enabled), and that
# Yosys synthesises.
# QED_VERILATOR_MAKEFLAGS: extra make flags for Verilator's C++ build.
set -euo pipefail
cd "$(dirname "$0")/.."
qed=target/debug/qed
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
status=0
for model in model/domain/pump.tuml model/domain/sampler.tuml; do
  name=$(basename "$model" .tuml)
  "$qed" gen hardware --model "$model" --out "$work/$name" >/dev/null
  src=$work/$name/verilog
  files=("$src/${name}_pkg.sv" "$src/$name.sv")
  verilator --lint-only -Wall --assert "${files[@]}"
  echo "lint (verilator -Wall): $model"
  (cd "$work" && verilator --binary --timing --assert ${QED_VERILATOR_MAKEFLAGS:+-MAKEFLAGS "$QED_VERILATOR_MAKEFLAGS"} \
      --top-module "${name}_tb" "${files[@]}" \
      "$OLDPWD/crates/cartridges/verilog/tests/sv/${name}_tb.sv" -o "${name}_tb" >/dev/null)
  if "$work/obj_dir/${name}_tb" | grep -q 'all checks pass'; then
    echo "simulation: $model"
  else
    echo "FAIL: simulation: $model"; status=1
  fi
  log=$work/yosys.log
  if yosys -p "read_verilog -sv -DSYNTHESIS ${files[*]}; synth -top $name; stat" >"$log" 2>&1 \
     && ! grep -qi '^warning' "$log"; then
    echo "synthesis (yosys): $model: $(grep -m1 'Number of cells' "$log" | tr -s ' ')"
  else
    echo "FAIL: synthesis: $model"; grep -iE '^(error|warning)' "$log" | head; status=1
  fi
done
exit $status
