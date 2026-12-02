#!/usr/bin/env bash
# Run in a desktop session. Requires a Solari-capable adapter for the B side.
set -euo pipefail
cd "$(dirname "$0")/.."
output="${1:-/tmp/hafthi-renderers-$(date +%Y%m%d-%H%M%S)}"
seconds="${HAFTHI_BENCHMARK_SECONDS:-20}"
repeats="${HAFTHI_BENCHMARK_REPEATS:-3}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
if ! [[ "$repeats" =~ ^[1-9][0-9]*$ ]]; then
  echo 'HAFTHI_BENCHMARK_REPEATS must be a positive integer' >&2
  exit 2
fi
# Do not mix independent runs.
mkdir -p "$(dirname "$output")"
mkdir "$output"
output="$(cd "$output" && pwd)"
cargo build --release --locked --features solari-benchmark
binary="$CARGO_TARGET_DIR/release/hafthi_world"
{
  git rev-parse HEAD
  git status --short
  rustc --version
  uname -sm
  echo "requested_window=1280x800 daylight=16:00 quality=high hdr=on msaa=off warmup_seconds=10"
  echo "duration_seconds=$seconds repeats=$repeats"
  if [[ "$(uname -s)" == Darwin ]]; then
    sw_vers -productVersion
    sysctl -n machdep.cpu.brand_string
  fi
} > "$output/metadata.txt"
export RUST_LOG="${RUST_LOG:-bevy_render=info,wgpu_core=warn}"
for camera in strategy first-person; do
  for ((run=1; run<=repeats; run++)); do
    # Alternate which renderer goes first to reduce thermal/order bias.
    order=(raster solari)
    if ((run % 2 == 0)); then order=(solari raster); fi
    for renderer in "${order[@]}"; do
      name="$camera-$run-$renderer"
      log="$output/$name.log"
      if ! "$binary" --quality high --benchmark "$seconds" --benchmark-camera "$camera" \
          --benchmark-renderer "$renderer" --benchmark-output "$output/$name.csv" > "$log" 2>&1; then
        rm -f "$output/$name.csv"
        tail -n 25 "$log" >&2
        echo "No comparison result for $name; see $log" >&2
        exit 1
      fi
      if [[ "$renderer" == solari ]]; then grep '^SOLARI_CONFIGURED:' "$log"; fi
      grep '^BENCHMARK ' "$log"
    done
  done
done
