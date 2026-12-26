#!/usr/bin/env bash
# Fails when any function in src/, build.rs, tests/ or benches/ has cyclomatic complexity > 11 or
# cognitive complexity > 10. Also fails when nothing was analysed, so it cannot pass vacuously.
# Run as `bash tools/complexity.sh` (does not rely on the executable bit).
# Optional arguments replace the default paths (used to test the script itself).
set -euo pipefail

cd "$(dirname "$0")/.."

MAX_CYCLOMATIC=11
MAX_COGNITIVE=10

if ! command -v rust-code-analysis-cli >/dev/null 2>&1; then
  if [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
  fi
fi

paths=("$@")
if [ ${#paths[@]} -eq 0 ]; then
  if [ ! -d src ]; then
    echo "complexity: src directory not found" >&2
    exit 1
  fi
  paths=(src)
  [ -f build.rs ] && paths+=(build.rs)
  [ -d tests ] && paths+=(tests)
  [ -d benches ] && paths+=(benches)
fi

args=()
for path in "${paths[@]}"; do
  args+=(--paths "$path")
done

rust-code-analysis-cli --metrics --output-format json "${args[@]}" \
  | python3 -I -c '
import json, sys

max_cyc, max_cog = int(sys.argv[1]), int(sys.argv[2])
offenders = []
seen = {"documents": 0, "functions": 0}

def walk(space, name):
  m = space["metrics"]
  if space["kind"] == "function":
    seen["functions"] += 1
    cyc, cog = m["cyclomatic"]["sum"], m["cognitive"]["sum"]
    if cyc > max_cyc or cog > max_cog:
      offenders.append((name, space["name"], space["start_line"], cyc, cog))
  for child in space.get("spaces", []):
    walk(child, name)

decoder = json.JSONDecoder()
text = sys.stdin.read()
pos = 0
while pos < len(text):
  while pos < len(text) and text[pos].isspace():
    pos += 1
  if pos >= len(text):
    break
  doc, pos = decoder.raw_decode(text, pos)
  seen["documents"] += 1
  walk(doc, doc["name"])

for file, fn, line, cyc, cog in offenders:
  print(f"{file}:{line} {fn}: cyclomatic {cyc} (max {max_cyc}), cognitive {cog} (max {max_cog})")
if offenders:
  sys.exit(1)
docs, funcs = seen["documents"], seen["functions"]
if docs == 0 or funcs == 0:
  print(f"complexity: nothing analysed ({docs} files, {funcs} functions); check the paths", file=sys.stderr)
  sys.exit(1)
print(f"complexity ok ({docs} files, {funcs} functions)")
' "$MAX_CYCLOMATIC" "$MAX_COGNITIVE"
