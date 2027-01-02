#!/usr/bin/env bash
# Check what olddefconfig resolved, both before a build and from make check.
set -eu
soc="${1:?expected a SoC}"
config="${2:?expected the resolved .config}"
kernel="$(dirname "$0")/../kernel"
failed=0
require_config() {
  if ! grep -Eq "^CONFIG_$1=$2$" "$config"; then
    printf 'kernel config: expected CONFIG_%s=%s (%s)\n' "$1" "$2" "$3" >&2
    failed=1
  fi
}
for file in "$kernel/common/config-assert" "$kernel/$soc/config-assert"; do
  if [ ! -f "$file" ]; then
    if [ "$file" = "$kernel/common/config-assert" ] || [ "$soc" = sm8550 ]; then
      echo "kernel config: missing $file" >&2
      exit 1
    fi
    continue
  fi
  symbols=$(sed 's/#.*//' "$file")
  for symbol in $symbols; do
    require_config "$symbol" y "$file"
  done
done
require_config OVERLAY_FS '[ym]' "Steam's FEX guest mount"
require_config ZRAM '[ym]' "compressed swap"
if [ "$soc" = sm8550 ]; then
  # Built in, the DSPs can probe before the root with their firmware is mounted.
  require_config QCOM_Q6V5_PAS m "load the DSPs after mounting root"
fi
exit "$failed"
