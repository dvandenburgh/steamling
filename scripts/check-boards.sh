#!/usr/bin/env bash
# check-boards.sh — the device half of make check: every SoC family and board carries what the
# handheld's scripts read from it (devices/README.md is the contract). check.sh sources it and gives
# it note, fail and lib.sh. Each checker that could go blind has a self-test that must catch a fault.
# shellcheck disable=SC2034  # check.sh reads fail
[ -n "${STEAMLING_ROOT:-}" ] && declare -F note >/dev/null || { echo "check.sh runs this: make check" >&2; exit 2; }

# --- SoC families: what a new SoC or board must carry (all SoCs, not just DEVICE) ----
# An unreferenced board never loads.
# devices/README.md's key table as "<key> required|optional" (the Absent column says "required"
# or what an absent key means) plus its "Env overrides" names as "<key> env". A table that stops
# parsing empties REQUIRED_KEYS, which the family-key loop below fails on.
_doc="${STEAMLING_ROOT}/devices/README.md"
_keys="$(awk -F'|' '/^\| `STEAMLING_/ { k = $2; a = $4; gsub(/^ +| +$/, "", a)
           while (match(k, /STEAMLING_[A-Z0-9_]+/)) { print substr(k, RSTART, RLENGTH), (a == "required" ? "required" : "optional"); k = substr(k, RSTART + RLENGTH) } }' "${_doc}"
         sed -n '/^Env overrides/,/^$/p' "${_doc}" | grep -oE 'STEAMLING_[A-Z0-9_]+' | sed 's/$/ env/' || true)"

# Prints "<key> <file>" for each STEAMLING_* name that device.conf consumers $@ expand but never
# assign: assigned names are the script's own state, not keys.
contract_reads() {  # $@ = consumer files
  local f k
  for f in "$@"; do
    # In Rust a key is read with get("KEY"); what follows the tests' marker reads made-up ones.
    for k in $(sed '/^#\[cfg(test)\]/,$d' "${f}" | grep -oE '(\$\{?|\.get\(")STEAMLING_[A-Z0-9_]+' |
               grep -oE 'STEAMLING_.*' | sort -u); do
      grep -qE "(^|[[:space:];])(export[[:space:]]+)?${k}=" "${f}" || echo "${k} ${f#"${STEAMLING_ROOT}"/}"
    done
  done
}

# Prints one problem per line: a name consumers $2.. read that the key list $1 lacks.
check_contract() {  # $1 = "<key> <kind>" lines, $2.. = consumer files
  local known="$1" k f
  shift
  contract_reads "$@" | while read -r k f; do
    grep -q "^${k} " <<< "${known}" || echo "${f} reads ${k}, which devices/README.md's key table lacks"
  done
}

# The consumers are whatever names device.conf, cores.sh or steamlingd's Board, so a key one of them
# starts reading must get a table row saying whether every board sets it.
mapfile -t _consumers < <(cd "${STEAMLING_ROOT}" && git grep -l -F -e /usr/lib/steamling/device.conf \
  -e /usr/lib/steamling/cores.sh -e 'board::Board' -e 'board::{self, Board}' \
  -- packages devices overlay ':!*/PKGBUILD' | sed "s|^|${STEAMLING_ROOT}/|")
_bad="$(check_contract "${_keys}" "${_consumers[@]}" | paste -sd ';' -)"
if [ -z "${_bad}" ]; then note "device.conf keys vs consumers" "ok (${#_consumers[@]} consumers)"
else note "device.conf keys vs consumers" "${_bad}"; fail=1; fi
_t="$(mktemp -d)"
printf '. /usr/lib/steamling/device.conf\necho "${STEAMLING_PANEL_W:-1080} ${STEAMLING_BOGUS:-x}"\n' > "${_t}/stray"
_out="$(check_contract "${_keys}" "${_t}/stray")"
if grep -q 'reads STEAMLING_BOGUS, which' <<< "${_out}" && ! grep -q PANEL_W <<< "${_out}"; then
  note "device.conf keys self-test" "ok"
else note "device.conf keys self-test" "a consumer reading an undocumented key went unflagged"; fail=1; fi
rm -rf "${_t}"

# Lays out boards dir $1 as family $2's BSP installs it (with what scripts/render-bsp.sh renders:
# device.conf and family.conf) in a scratch dir (printed). Installed paths point into it, so
# nested sources (variant -> base -> family.conf) and the dispatcher resolve against the tree.
stage_boards() {  # $1 = boards dir, $2 = SoC
  local t r f dev="${STEAMLING_ROOT}/devices/$2"
  t="$(mktemp -d)"; r="$(mktemp -d)"
  BOOTLOADER="$(profile_get "${dev}" BOOTLOADER)" SD_FAT_LABEL="$(profile_get "${dev}" SD_FAT_LABEL)" \
    ROOT_LABEL="$(profile_get "${dev}" ROOT_LABEL)" "${STEAMLING_ROOT}/scripts/render-bsp.sh" "$1" "${r}" ||
    { rm -rf "${t}" "${r}"; return 1; }
  for f in "$1"/*.conf "${r}"/*.conf; do
    sed -e "s|/usr/lib/steamling/boards/|${t}/|g" -e "s|/proc/device-tree/model|${t}/model|g" "${f}" > "${t}/${f##*/}"
  done
  rm -rf "${r}"
  printf '%s' "${t}"
}

# Prints "<key>=<value>" for each STEAMLING_* key board $3 of family $2 resolves from boards dir $1.
board_values() {  # $1 = boards dir, $2 = SoC, $3 = board
  local t rc=0
  t="$(stage_boards "$1" "$2")" || return 1
  env -i bash -c '. "$1" >/dev/null || exit 1; for k in ${!STEAMLING_@}; do printf "%s=%s\n" "${k}" "${!k}"; done' sh "${t}/$3.conf" || rc=1
  rm -rf "${t}"
  return "${rc}"
}

# A consumer missing a key runs on its fallback, so a required key's must be the reference
# board's value and an optional key's must change nothing (0 or empty). A fallback naming
# another variable defers to it and is skipped. Allow file $3 rows ("<key> :: <reason>") are the
# exceptions; a row that matches no fallback fails, so the list only shrinks.
check_fallbacks() {  # $1 = "<key> <kind>" lines, $2 = "<key>=<value>" reference, $3 = allow file, $4.. = consumers
  local known="$1" ref="$2" allow="$3" f k v kind want r used=" "
  shift 3
  while IFS= read -r r; do
    f="${r%%:\$\{*}"; r="${r#*\$\{}"; k="${r%%:-*}"; v="${r#*:-}"; v="${v%\}}"
    kind="$(printf '%s\n' "${known}" | awk -v k="${k}" '$1 == k { print $2; exit }')"
    case "${kind}" in required|optional) ;; *) continue ;; esac
    if grep -q "^${k} :: " "${allow}"; then used="${used}${k} "; continue; fi
    if [ "${kind}" = required ]; then
      want="$(printf '%s\n' "${ref}" | sed -n "s/^${k}=//p")"
      [ "${v}" = "${want}" ] || echo "${f#"${STEAMLING_ROOT}"/}: required ${k} falls back to '${v}', the reference board has '${want}'"
    else
      case "${v}" in ''|0) ;; *) echo "${f#"${STEAMLING_ROOT}"/}: optional ${k} falls back to '${v}', not 0 or empty" ;; esac
    fi
  done < <(grep -oHE '\$\{STEAMLING_[A-Z0-9_]+:-[^${}]*\}' "$@")
  while IFS= read -r r; do
    case "${r}" in ''|'#'*) continue ;; esac
    case "${used}" in *" ${r%% :: *} "*) ;; *) echo "${allow##*/}: '${r%% :: *}' matches no fallback" ;; esac
  done < "${allow}"
}

# The reference board is the committed default image target's fallback (first models row).
_ref_soc="$(sed -nE 's/^: "\$\{DEVICE:=([a-z0-9]+)\}".*/\1/p' "${STEAMLING_ROOT}/config/steamling.conf")"
_ref_boards="${STEAMLING_ROOT}/devices/${_ref_soc}/packages/steamling-bsp-${_ref_soc}/boards"
_ref_board="$(awk '!/^[[:space:]]*(#|$)/ { print $1; exit }' "${_ref_boards}/models" 2>/dev/null || true)"
_fb_allow="${STEAMLING_ROOT}/scripts/fallbacks.allow"
if [ -z "${_ref_board}" ]; then _bad="no reference board (config/steamling.conf DEVICE default -> boards/models)"
elif ! _ref="$(board_values "${_ref_boards}" "${_ref_soc}" "${_ref_board}")"; then _bad="reference board ${_ref_board} fails to source"
else _bad="$(check_fallbacks "${_keys}" "${_ref}" "${_fb_allow}" "${_consumers[@]}" | paste -sd ';' -)"; fi
if [ -z "${_bad}" ]; then note "device.conf fallbacks" "ok (reference ${_ref_board})"
else note "device.conf fallbacks" "${_bad}"; fail=1; fi
_t="$(mktemp -d)"
printf '%s\n' 'w=${STEAMLING_PANEL_W:-1}' 'h=${STEAMLING_PANEL_H:-1920}' 'o=${STEAMLING_PAD_LETTERS:-nintendo}' \
  'r=${STEAMLING_ROTATE:-${STEAMLING_DESKTOP_ROTATE:-left}}' > "${_t}/stray"
_out="$(check_fallbacks "${_keys}" $'STEAMLING_PANEL_W=1080\nSTEAMLING_PANEL_H=1920\nSTEAMLING_DESKTOP_ROTATE=left' \
          /dev/null "${_t}/stray")"
if grep -q "required STEAMLING_PANEL_W falls back to '1'" <<< "${_out}" && grep -q 'optional STEAMLING_PAD_LETTERS' <<< "${_out}" &&
   ! grep -qE 'PANEL_H|ROTATE' <<< "${_out}"; then note "device.conf fallbacks self-test" "ok"
else note "device.conf fallbacks self-test" "a wrong fallback went unflagged (or a right one was flagged)"; fail=1; fi
rm -rf "${_t}"

# family.conf must carry the SoC and the install-to-internal contract, and every board must
# resolve each key the table marks required from the two (the consumers fall back to RP6 values
# without one, which is wrong on any other panel or disk).
REQUIRED_FAMILY_KEYS="STEAMLING_SOC STEAMLING_INTERNAL_DISK STEAMLING_BOOT_GPT_NAME
  STEAMLING_BOOT_STYLE STEAMLING_BOOT_FAT_LABEL STEAMLING_ROOT_LABEL"
REQUIRED_KEYS="$(printf '%s\n' "${_keys}" | awk '$2 == "required" { print $1 }' | paste -sd ' ' -)"
for _k in ${REQUIRED_FAMILY_KEYS} STEAMLING_DEVICE; do
  case " ${REQUIRED_KEYS} " in *" ${_k} "*) ;;
    *) note "device.conf required keys" "${_k} is not marked required in devices/README.md"; fail=1 ;; esac
done

# Sources $2 with nothing else set; prints "<unset keys>|<STEAMLING_SOC>".
resolve_keys() {  # $1 = keys, $2 = file
  env -i bash -c '. "$1" >/dev/null || exit 1; for k in $2; do eval "[ -n \"\${${k}:-}\" ]" || printf "%s " "${k}"; done
    printf "|%s" "${STEAMLING_SOC:-}"' sh "$2" "${1//$'\n'/ }"
}

# Sources the rendered $1/device.conf as a board reporting model $2 (empty = no model file)
# and expects "<STEAMLING_DEVICE>|<STEAMLING_BOARD_UNKNOWN>" = $3, with nothing on stdout.
probe_model() {  # $1 = scratch dir, $2 = model, $3 = expected
  local got
  rm -f "$1/model"; [ -z "$2" ] || printf '%s\0' "$2" > "$1/model"
  got="$(env -i sh -c '. "$1" > "$1.out" || exit 1; printf "%s|%s" "${STEAMLING_DEVICE:-}" "${STEAMLING_BOARD_UNKNOWN:-}"' \
    sh "$1/device.conf")" || got="(fails)"
  [ "${got}" = "$3" ] || echo "device.conf: model '$2' gives ${got}, want $3"
  [ ! -s "$1/device.conf.out" ] || echo "device.conf: model '$2' prints to stdout"
}

# Prints one problem per line for a BSP's boards/; nothing means it is fine. $2 lets the
# self-test below point it at a doctored copy.
check_boards() {  # $1 = SoC, $2 = boards dir
  local soc="$1" boards="$2" t f n b m r rows="" first="" firstm="" got want
  for f in family.conf models; do
    [ -f "${boards}/${f}" ] || { echo "missing boards/${f}"; return; }
  done
  t="$(stage_boards "${boards}" "${soc}")" || { echo "scripts/render-bsp.sh fails for ${soc}"; return; }
  r="$(resolve_keys "${REQUIRED_FAMILY_KEYS}" "${t}/family.conf")" || echo "family.conf fails to source"
  m="${r%%|*}"; [ -z "${m}" ] || echo "family.conf lacks ${m% }"

  while read -r b m; do
    case "${b}" in ''|'#'*) continue ;; esac
    [ -n "${m}" ] || { echo "models: ${b} has no model"; continue; }
    case "${m}" in *[\"\\\$\`]*) echo "models: '${m}' would need shell quoting" ;; esac
    [ -f "${boards}/${b}.conf" ] || echo "models: '${m}' names a missing boards/${b}.conf"
    # The dispatcher matches /proc/device-tree/model verbatim, so a typo never selects its board.
    git -C "${STEAMLING_ROOT}" grep -qF -- "model = \"${m}\";" -- "kernel/${soc}/dts" ||
      echo "models: '${m}' is the model of no dts under kernel/${soc}/dts"
    [ -n "${first}" ] || { first="${b}"; firstm="${m}"; }
    rows="${rows}${b}|${m}"$'\n'
  done < "${boards}/models"
  for m in $(printf '%s' "${rows}" | cut -d'|' -f2- | sort | uniq -d | tr ' ' '\001'); do
    echo "models: '${m//$'\001'/ }' is listed twice"
  done
  # The fallback board is the family's reference board: the first one its README bullet names.
  want="$(sed -nE "s/^\* \*\*${soc}\*\* \([^)]*\): ([^,;(]*[^,;( ]).*/\1/p" "${STEAMLING_ROOT}/devices/README.md")"
  [ "${firstm}" = "${want}" ] ||
    echo "models: first row (the fallback) is '${firstm}', devices/README.md names '${want}' first"

  for f in "${boards}"/*.conf; do
    n="${f##*/}"; b="${n%.conf}"
    [ "${n}" = family.conf ] && continue
    # Reachable = a models row, or sourced by another board (variants source their base).
    others=()
    for o in "${boards}"/*.conf; do [ "${o}" = "${f}" ] || others+=("${o}"); done
    grep -q "^${b}|" <<< "${rows}" ||
      { [ "${#others[@]}" -gt 0 ] && grep -qsE "^[[:space:]]*\. /usr/lib/steamling/boards/${n//./\\.}([[:space:]]|\$)" \
        "${others[@]}"; } || echo "${n} is in no models row and sourced by no board"
    grep -qx "STEAMLING_DEVICE=${b}" "${f}" || echo "${n} must set STEAMLING_DEVICE=${b} itself"
    r="$(resolve_keys "${REQUIRED_KEYS}" "${t}/${n}")" || { echo "${n} fails to source"; continue; }
    m="${r%%|*}"; [ -z "${m}" ] || echo "${n} lacks ${m% }"
    [ "${r#*|}" = "${soc}" ] || echo "${n} says STEAMLING_SOC=${r#*|}"
  done

  # The rendered dispatcher: each row picks its board, anything else the first board flagged
  # unknown, and nothing reaches stdout (cores.sh sources it inside $(...)).
  if sh -n "${t}/device.conf" 2>/dev/null; then
    while IFS='|' read -r b m; do
      probe_model "${t}" "${m}" "${b}|"
    done < <(printf '%s' "${rows}")
    probe_model "${t}" "Some Unknown Board" "${first}|1"
    probe_model "${t}" "" "${first}|1"
  else
    echo "rendered device.conf is not POSIX sh"
  fi
  rm -rf "${t}"
}

# A variable as kernel/<soc>/kernel.conf resolves it, in a clean environment like profile_get.
kernel_get() {  # $1 = SoC, $2 = variable name
  env -i bash -c '. "$1" && printf "%s" "${!2:-}"' sh "${STEAMLING_ROOT}/kernel/$1/kernel.conf" "$2"
}

# Prints one problem per line for a SoC family; nothing means it is fine.
check_family() {  # $1 = SoC
  local soc="$1" dev="${STEAMLING_ROOT}/devices/$1" bsp="${STEAMLING_ROOT}/devices/$1/packages/steamling-bsp-$1"
  local f p rel
  for f in "devices/${soc}/profile.conf" "devices/${soc}/tuning.conf" "kernel/${soc}/kernel.conf"; do
    [ -f "${STEAMLING_ROOT}/${f}" ] || echo "missing ${f}"
  done
  # The shared kernel recipe takes its pkgrel from here; makepkg dies on a missing one.
  if [ -f "${STEAMLING_ROOT}/kernel/${soc}/kernel.conf" ]; then
    rel="$(kernel_get "${soc}" KERNEL_PKGREL)"
    case "${rel}" in
      # a positive integer, or one with a minor release (a fork's 3.1 over upstream's 3)
      ''|*[!0-9.]*|0*|.*|*.|*.*.*) echo "kernel/${soc}/kernel.conf KERNEL_PKGREL='${rel}' is not a positive integer or N.M" ;;
    esac
  fi
  [ -f "${dev}/profile.conf" ] || return
  grep -q "^| kernel (${soc}" "${STEAMLING_ROOT}/PATCHES.md" || echo "no PATCHES.md kernel row"
  for p in DEVICE_BSP_PKG DEVICE_META_PKG; do
    [ -f "${dev}/packages/$(profile_get "${dev}" "${p}")/PKGBUILD" ] || echo "${p} has no package under devices/${soc}/packages/"
  done
  check_boards "${soc}" "${bsp}/boards"
  # The build renders the cmdline from the profile; a committed copy would be a second source.
  [ ! -e "${bsp}/root/usr/lib/steamling/kernel-cmdline" ] ||
    echo "BSP commits root/usr/lib/steamling/kernel-cmdline, which the build renders from the profile"
  # Without it the on-device boot image rebuild skips silently, leaving the old kernel booting.
  [ "$(profile_get "${dev}" BOOTLOADER)" != qcom-abl ] || grep -q 'staged/kernel-cmdline' "${bsp}/PKGBUILD" ||
    echo "qcom-abl BSP PKGBUILD does not install staged/kernel-cmdline"
}

# Either half alone is a family: a profile without a kernel dir must fail, not go unchecked.
for _soc in $(cd "${STEAMLING_ROOT}" && ls -d kernel/*/kernel.conf devices/*/profile.conf 2>/dev/null |
              cut -d/ -f2 | sort -u); do
  _bad="$(check_family "${_soc}" | paste -sd ';' -)"
  if [ -z "${_bad}" ]; then note "family: ${_soc}" "ok"; else note "family: ${_soc}" "${_bad}"; fail=1; fi
done

# HDR on these EDID-less panels needs two halves that must agree: the board's
# STEAMLING_PANEL_HDR_NITS (gamescope's target, Steam's HDR switch) and a gamescope panel profile
# in steamling-bsp-common matching its STEAMLING_DEVICE with the same max_content_light_level.
# Either half alone gives no HDR or a wrong peak, silently.
hdr_profiles() {  # prints "<device_id> <max_content_light_level> <lua>" for every profile match
  local lua n id
  for lua in "${STEAMLING_ROOT}"/packages/shared/steamling-bsp-common/*.lua; do
    n="$(sed -n 's/.*max_content_light_level *= *\([0-9][0-9]*\).*/\1/p' "${lua}" | head -1)"
    for id in $(grep -o 'device_id *== *"[^"]*"' "${lua}" | sed 's/.*"\(.*\)"/\1/'); do
      echo "${id} ${n:-0} ${lua##*/}"
    done
  done
}
check_hdr() {
  local profiles soc t b dev nits row seen=""
  profiles="$(hdr_profiles)"
  for soc in $(cd "${STEAMLING_ROOT}/devices" && ls -d */ | tr -d /); do
    [ -d "${STEAMLING_ROOT}/devices/${soc}/packages/steamling-bsp-${soc}/boards" ] || continue
    t="$(stage_boards "${STEAMLING_ROOT}/devices/${soc}/packages/steamling-bsp-${soc}/boards" "${soc}")" || continue
    for b in "${t}"/*.conf; do
      case "${b##*/}" in family.conf|device.conf) continue ;; esac
      read -r dev nits < <(env -i bash -c '. "$1" >/dev/null 2>&1; printf "%s %s\n" "${STEAMLING_DEVICE:-}" "${STEAMLING_PANEL_HDR_NITS:-0}"' sh "${b}")
      [ -n "${dev}" ] || continue
      seen="${seen} ${dev}"
      row="$(awk -v d="${dev}" '$1 == d' <<< "${profiles}" | head -1)"
      if [ "${nits:-0}" != 0 ]; then
        if [ -z "${row}" ]; then echo "${dev}: HDR_NITS=${nits} but no panel profile matches it"
        elif [ "$(cut -d' ' -f2 <<< "${row}")" != "${nits}" ]; then
          echo "${dev}: HDR_NITS=${nits}, its profile $(cut -d' ' -f3 <<< "${row}") says $(cut -d' ' -f2 <<< "${row}")"
        fi
      elif [ -n "${row}" ]; then
        echo "${dev}: profile $(cut -d' ' -f3 <<< "${row}") says HDR, but the board sets no HDR_NITS"
      fi
    done
    rm -rf "${t}"
  done
  while read -r dev _ lua; do
    [ -n "${dev}" ] || continue
    case " ${seen} " in *" ${dev} "*) ;; *) echo "${lua} matches '${dev}', which no board is" ;; esac
  done <<< "${profiles}"
}
_bad="$(check_hdr | paste -sd ';' -)"
if [ -z "${_bad}" ]; then note "HDR panel profiles" "ok"; else note "HDR panel profiles" "${_bad}"; fail=1; fi

# A board nothing selects never loads, so check_boards must flag one: a copy of a family's
# boards/ plus a stray board has to fail.
_t="$(mktemp -d)"
_bsp="${STEAMLING_ROOT}/devices/${SOC}/packages/steamling-bsp-${SOC}"
cp -R "${_bsp}/boards" "${_t}/"
printf '. /usr/lib/steamling/boards/family.conf\nSTEAMLING_DEVICE=stray\n' > "${_t}/boards/stray.conf"
_out="$(check_boards "${SOC}" "${_t}/boards")"
if grep -q '^stray.conf is in no models row' <<< "${_out}"; then
  note "board check self-test" "ok"
else note "board check self-test" "a board in no models row went unflagged"; fail=1; fi
rm -rf "${_t}"
