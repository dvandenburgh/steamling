#!/usr/bin/env bash
# build-kernel.sh — build the linux-steamling kernel for the selected device's SoC
# (kernel/${SOC}/, chosen by the device profile) and stage the boot artifact for
# the SoC's qcom-abl bootloader (mkbootimg Android boot image). The recipe:
#
#   stock kernel.org linux-${KERNEL_VERSION}   (pinned in kernel/${SOC}/kernel.conf)
#     + patch stack in numeric subdir order: kernel/${SOC}/patches/*/
#     + the SoC-neutral patches every SoC carries: kernel/common/patches/
#     + the SoC tree's device trees (kernel/${SOC}/dts) with ensured Makefile entries
#     + the SoC config (kernel/${SOC}/config/linux.aarch64.conf)
#   -> make Image modules + the shipped boards' dtbs
#   -> boot image = gzip(Image) ++ appended DTBs, empty cpio ramdisk, mkbootimg (header v0)
#
# We boot a btrfs root with NO initramfs (UFS/SCSI/btrfs are built-in), so the
# cmdline uses a standard root= spec (KERNEL_CMDLINE), not a
# boot=/disk=LABEL= convention, and the ramdisk stays an empty cpio.
#
# The build is incremental. The tarball is unpacked once into linux-<ver>.orig; each run patches a
# hardlinked copy of it (linux-stage) and syncs that into linux-src by content, so only files whose
# text changed get a new timestamp, and make, building into linux-obj, recompiles only what those
# files reach. A patch to one driver rebuilds that driver, not the 4,000 objects around it.
#
# Outputs (per SoC):
#   build/kernel/<soc>/out/{Image,dtbs/,modroot/lib/modules/<ver>/,kernelrelease,soc}
#   build/image/<soc>/KERNEL   (the boot image, deployed to /flash/KERNEL)

source "$(dirname "$0")/lib.sh"
need_linux
# pahole (pkg: dwarves) is required for CONFIG_DEBUG_INFO_BTF; without it olddefconfig
# silently drops BTF and the config gate dies late with a confusing message.
for t in curl tar xz gzip make gcc bc flex bison python3 git rsync patch pahole; do need_tool "$t"; done

KBUILD="${KERNEL_BUILD_DIR}"   # per-SoC: build/kernel/${SOC} (set in lib.sh)
KORIG="${KBUILD}/linux-${KERNEL_VERSION}.orig"   # the tarball, unpacked once per version
KSTAGE="${KBUILD}/linux-stage"                   # KORIG hardlinked, then patched
KSRC="${KBUILD}/linux-src"                       # what make reads; rewritten only where it changed
KOBJ="${KBUILD}/linux-obj"                       # what make writes (O=)
JOBS="${JOBS:-$(nproc)}"
MKBOOTIMG=""

# native on aarch64, else require an aarch64 cross toolchain
if [ "$(uname -m)" = "aarch64" ]; then
  CROSS=""
else
  CROSS="${CROSS_COMPILE:-aarch64-linux-gnu-}"
  have "${CROSS}gcc" || die "cross-building on $(uname -m): need ${CROSS}gcc (or set CROSS_COMPILE)"
  log "cross-compiling with ${CROSS}"
fi
# Every kernel is started in a virtual machine before it can be packaged (boot_test).
# KERNEL_BOOT_TEST=0 leaves that out, for a host whose qemu can't do it.
: "${KERNEL_BOOT_TEST:=1}"
[ "${KERNEL_BOOT_TEST}" = 0 ] || have qemu-system-aarch64 \
  || die "no qemu-system-aarch64, which starts the finished kernel once before it is packaged: run make host-setup"
KMAKE_ARGS=(ARCH=arm64 O="${KOBJ}")
[ -z "${CROSS}" ] || KMAKE_ARGS+=("CROSS_COMPILE=${CROSS}")
# linux-obj keeps a build's objects for the next one; ccache keeps them past what that can't: a
# version bump, a config change that comes and goes again, make trim. Its cache lives in build/cache
# for sudo and user runs alike; 10G holds both SoCs' debug-info objects.
if have ccache; then
  [ -n "${CCACHE_DIR:-}" ] || export CCACHE_DIR="${CACHE_DIR}/ccache" CCACHE_MAXSIZE="${CCACHE_MAXSIZE:-10G}"
  KMAKE_ARGS+=("CC=ccache ${CROSS}gcc")
  log "compiling through ccache (${CCACHE_DIR})"
fi
# Rust: the kernel's only binder driver (Waydroid's) is written in Rust now, so it needs
# rustc, its library source and bindgen (plus libclang, which bindgen loads). Ubuntu 24.04 ships
# new enough versions only under versioned names (rustc-1.NN in /usr/lib/rust-1.NN, bindgen-0.NN)
# next to older unversioned ones, so the newest versioned copy wins over a plain one. The kernel's
# own `make rustavailable` judges what was found, in configure().
# Each lookup may find nothing, which must reach the die below, not end the script under errexit.
RUSTC_BIN="$( { printf '%s\n' /usr/lib/rust-1.*/bin/rustc | grep -v '\*' || true; } | sort -V | tail -n 1)"
[ -n "${RUSTC_BIN}" ] || RUSTC_BIN="$(command -v rustc || true)"
BINDGEN_BIN="$( { compgen -c bindgen-0. || true; } | sort -uV | tail -n 1)"
[ -n "${BINDGEN_BIN}" ] || BINDGEN_BIN="$(command -v bindgen || true)"
[ -n "${RUSTC_BIN}" ] && [ -n "${BINDGEN_BIN}" ] \
  || die "no Rust toolchain for the kernel (rustc ${RUSTC_BIN:-missing}, bindgen ${BINDGEN_BIN:-missing}): run make host-setup"
KMAKE_ARGS+=("RUSTC=${RUSTC_BIN}" "BINDGEN=${BINDGEN_BIN}")
# What /proc/version says about where a kernel came from: Steamling, this package release and when
# the kernel was last changed in git, instead of the login, computer name and clock of whoever
# compiled it. With uncommitted changes the time is the clock's.
export KBUILD_BUILD_USER=steamling KBUILD_BUILD_HOST=steamling KBUILD_BUILD_VERSION="${KERNEL_PKGREL}"
_when="$(sources_time "${KERNEL_DIR}" "${STEAMLING_ROOT}/kernel/common" "${STEAMLING_ROOT}/scripts/build-kernel.sh")"
[ -z "${_when}" ] || { KBUILD_BUILD_TIMESTAMP="$(LC_ALL=C date -u -d "@${_when}")"; export KBUILD_BUILD_TIMESTAMP; }
kmake() { make -C "${KSRC}" "${KMAKE_ARGS[@]}" "$@"; }

# Everything the boot image is built from: kernel/<soc>/, this script, the profile values it bakes
# in and the compiler. Unchanged inputs and an intact out/ leave nothing for a build to do.
inputs_hash() {
  {
    printf '%s\n' "${KERNEL_VERSION}" "${KERNEL_SOURCE_SHA256}" "${KERNEL_CMDLINE}" \
      "${DEVICE_HOSTNAME}" "${BOOTLOADER}" "${MKBOOTIMG_COMMIT}" "$("${CROSS}gcc" --version | head -n 1)" \
      "$("${RUSTC_BIN}" --version)" "$("${BINDGEN_BIN}" --version)"
    # kernel.conf also carries the package's release and legacy names, which only repackage the
    # same kernel (build-packages.sh): a bump there must not recompile it.
    cd "${STEAMLING_ROOT}" && grep -vE '^: "\$\{KERNEL_(PKGREL|LEGACY_NAMES):=' "kernel/${SOC}/kernel.conf"
    find "${KERNEL_DIR#"${STEAMLING_ROOT}"/}" kernel/common scripts/build-kernel.sh -type f ! -path "kernel/${SOC}/kernel.conf" -print0 \
      | sort -z | xargs -0 sha256sum
  } | sha256sum | cut -d' ' -f1
}

fetch_source() {
  mkdir -p "${CACHE_DIR}" "${KBUILD}"
  local tb="${CACHE_DIR}/linux-${KERNEL_VERSION}.tar.xz"
  if [ ! -f "${tb}" ]; then
    log "downloading kernel source: ${KERNEL_SOURCE_URL}"
    # Into a .part first: an interrupted download left a truncated tarball under the real name,
    # which every later run then reused and failed the checksum on.
    curl -fL --retry 3 -o "${tb}.part" "${KERNEL_SOURCE_URL}" || die "kernel source download failed"
    mv -f "${tb}.part" "${tb}"
  else
    log "using cached kernel source: ${tb}"
  fi
  local sum; sum="$(sha256sum "${tb}" | cut -d' ' -f1)"
  if [ -n "${KERNEL_SOURCE_SHA256}" ]; then
    [ "${sum}" = "${KERNEL_SOURCE_SHA256}" ] \
      || { rm -f "${tb}"; die "kernel source sha256 mismatch: removed the cached ${tb##*/}, run again to download it afresh (if it fails again, check KERNEL_SOURCE_SHA256)"; }
    ok "kernel source checksum verified"
  else
    warn "KERNEL_SOURCE_SHA256 unset — build is NOT reproducible (pin it for releases)"
  fi
  # Unpacked once per version and never written to again: every run patches a hardlinked copy, and
  # patch writes a new file instead of editing through the link. The marker holds the tarball's
  # hash, so a re-downloaded tarball is unpacked afresh.
  if [ "$(cat "${KORIG}/.steamling-tarball" 2>/dev/null)" != "${sum}" ]; then
    log "extracting source -> ${KORIG}"
    rm -rf "${KORIG}" "${KORIG}.part"
    mkdir -p "${KORIG}.part"
    tar -C "${KORIG}.part" --strip-components=1 -xf "${tb}"
    printf '%s\n' "${sum}" > "${KORIG}.part/.steamling-tarball"
    mv "${KORIG}.part" "${KORIG}"
  fi
  # Other versions' trees, and the single in-place tree older builds made (linux-<ver>, sources and
  # objects together), are only disk space now.
  local d
  for d in "${KBUILD}"/linux-*; do
    case "${d}" in "${KORIG}"|"${KSTAGE}"|"${KSRC}"|"${KOBJ}") continue ;; esac
    [ -d "${d}" ] && { log "removing old kernel tree ${d##*/}"; rm -rf "${d}"; }
  done
}

# Bring linux-src up to the patched tree by content. Without -t, a file whose text didn't change
# keeps its old timestamp, so make leaves everything built from it alone; a changed file is written
# and so is newer than its objects. -c compares contents rather than size and time, which differ
# between runs for every patched file even when its text is the same.
sync_source() {
  log "syncing the patched tree -> ${KSRC##*/} (changed files only)"
  mkdir -p "${KSRC}" "${KOBJ}"
  local changed
  changed="$(rsync -rlpc --delete --out-format='%n' "${KSTAGE}/" "${KSRC}/" | grep -cv '/$' || true)"
  log "  ${changed} files changed since the last build"
  rm -rf "${KSTAGE}"
}

# kernel/common goes last: its patches sit on top of SoC-dir prerequisites
# (1062 needs the SoC dir's 0504).
apply_patches() {
  local d p n stray
  log "patching a copy of the pristine tree"
  rm -rf "${KSTAGE}"
  cp -al "${KORIG}" "${KSTAGE}"
  rm -f "${KSTAGE}/.steamling-tarball"
  # Every file under patches/ is applied, so files git does not track there (an old
  # STEAMLING_SYNC_SCOPE=all sync, a half-done edit) are the usual reason a patch stops applying.
  stray="$(git -c safe.directory='*' -C "${STEAMLING_ROOT}" status --porcelain -- \
             "${KERNEL_DIR#"${STEAMLING_ROOT}/"}/patches" kernel/common/patches 2>/dev/null || true)"
  for d in "${KERNEL_DIR}"/patches/*/ "${STEAMLING_ROOT}/kernel/common/patches/"; do
    [ -d "${d}" ] || continue
    n=0
    for p in "${d}"*.patch; do
      [ -f "${p}" ] || continue
      patch -p1 -d "${KSTAGE}" < "${p}" >/dev/null || die "patch failed to apply: ${p}${stray:+
  kernel/${SOC}/patches or kernel/common/patches differs from what git has committed:
${stray}
  if those changes are not yours: git checkout -- kernel/${SOC} kernel/common && git clean -fd kernel/${SOC} kernel/common}"
      n=$((n+1))
    done
    d="${d%/}"
    log "applied ${d#"${STEAMLING_ROOT}"/kernel/}: ${n} patches"
  done
}

install_dts() {
  log "installing ${SOC} device trees + ensuring Makefile entries"
  rsync -a "${KERNEL_DIR}/dts/" "${KSTAGE}/arch/arm64/boot/dts/"
  # Register exactly the dts files the SoC tree ships (whatever their prefix —
  # the boot image carries ALL of them; the qcom ABL selects by board id, which
  # is what lets one SoC kernel package serve every device on that SoC).
  local mk="${KSTAGE}/arch/arm64/boot/dts/qcom/Makefile" dts name
  # The Makefile is still a hardlink into the pristine tree, and >> writes through a link: give
  # the copy a file of its own first.
  cp "${mk}" "${mk}.new" && mv -f "${mk}.new" "${mk}"
  for dts in "${KERNEL_DIR}"/dts/qcom/*.dts; do
    [ -f "${dts}" ] || continue
    name="$(basename "${dts}" .dts)"
    if ! grep -q "${name}.dtb" "${mk}"; then
      echo "dtb-\$(CONFIG_ARCH_QCOM) += ${name}.dtb" >> "${mk}"
      log "  registered ${name}.dtb in qcom/Makefile"
    fi
  done
}

configure() {
  log "configuring kernel (.config from linux.aarch64.conf; no embedded initramfs)"
  # Without a usable toolchain olddefconfig drops RUST, and binder with it, without a word.
  kmake rustavailable >/dev/null \
    || die "the kernel can't use this Rust toolchain (${RUSTC_BIN}, ${BINDGEN_BIN}): see the output of make -C ${KSRC} O=${KOBJ} ARCH=arm64 rustavailable, or run make host-setup"
  sed -e "s|@DEVICENAME@|${DEVICE_HOSTNAME}|g" \
      -e "s|^CONFIG_DEFAULT_HOSTNAME=.*|CONFIG_DEFAULT_HOSTNAME=\"${DEVICE_HOSTNAME}\"|" \
      -e 's|@INITRAMFS_SOURCE@||g' \
      "${KERNEL_DIR}/config/linux.aarch64.conf" > "${KOBJ}/.config"

  # steamling kernel config deltas (applied on top of the synced ROCKNIX config, so
  # they survive `make sync`):
  #  - zstd-compressed firmware loading (Arch ships firmware as .zst)
  #  - Android binder for Waydroid: the synced config has it off, so the container can't start.
  #    The kernel's only binder is the Rust one now, which needs RUST and carries binderfs itself;
  #    binderfs creates the binder/hwbinder/vndbinder devices dynamically.
  #  - USB/IP vhci-hcd =m: InputPlumber's "Valve Steam Deck Controller" target is a
  #    virtual USB device on vhci-hcd; without it the physical gamepad is hidden and no
  #    virtual one appears, so Steam sees no controller.
  #  - sched_ext (SCHED_CLASS_EXT) + BTF (DEBUG_INFO_BTF), so scx_lavd (steamling-lavd.service)
  #    can load: a sched_ext program attaches only if /sys/kernel/btf/vmlinux exists, which
  #    needs DEBUG_INFO_BTF=y and pahole at compile time. BTF depends on !DEBUG_INFO_REDUCED
  #    (the synced base sets REDUCED), and the whole debug-info choice is hidden without
  #    DEBUG_KERNEL. olddefconfig drops BTF and SCHED_CLASS_EXT silently, with no "is not set"
  #    line: so DEBUG_KERNEL on, REDUCED off, the choice forced onto DWARF_TOOLCHAIN_DEFAULT.
  #  - KALLSYMS_ALL: also DEBUG_KERNEL-gated, so it is not a given in a synced base config.
  #    scx_lavd resolves the per-cpu 'runqueues' ksym via kallsyms, and DATA symbols are
  #    only listed with _ALL; without it the prog load dies with "ldimm64 failed to find".
  #  - SCHED_CLUSTER: cluster-aware scheduler topology for the big.LITTLE DynamIQ parts.
  #  - tracing / BPF events (FTRACE, KPROBES, KPROBE_EVENTS, PERF_EVENTS -> BPF_EVENTS):
  #    scx_lavd's BPF objects call bpf_trace_printk and attach tracepoints; with FTRACE off
  #    the helper proto is absent and the verifier rejects the whole scheduler (-EINVAL,
  #    crash-loop). BPF_EVENTS is def_bool y once KPROBE_EVENTS + PERF_EVENTS are on.
  #  - FUNCTION_TRACER + DYNAMIC_FTRACE: scx-scheds attaches fentry programs, which need
  #    the BPF trampoline, and on arm64 that needs dynamic-ftrace direct calls. Without them
  #    the attach fails -ENOTSUPP (524) and the session falls back to EEVDF, where Steam's
  #    nice-19 main thread starves. DYNAMIC_FTRACE NOPs the call sites at boot, so the idle
  #    cost is ~zero. The WITH_CALL_OPS/WITH_DIRECT_CALLS variants are not directly
  #    selectable; they follow from these two via olddefconfig (asserted below).
  #  - default cpufreq governor performance -> schedutil: LAVD does its own per-core DVFS
  #    via scx_bpf_cpuperf_set(), which only schedutil honours; under performance the
  #    clocks pin to max and the thermal headroom is lost. Still runtime-overridable.
  #  - HZ 250 -> 1000: sched_ext only ends a slice on the tick or on a kick, and scx_lavd
  #    preempts mostly by zeroing the running task's slice (its "yield-based" preemption) and
  #    caps a slice while a pinned task waits (--pinned-slice-us 500) in ops.tick. Its slices
  #    run from half a millisecond to five, so a 4 ms tick let a waiting game thread sit up to
  #    4 ms behind a half-millisecond slice; 1 ms bounds it. NO_HZ_IDLE keeps idle CPUs
  #    tickless, so only busy ones pay.
  #  - QCOM_Q6V5_PAS =m: built in, the adsp/cdsp remoteprocs would probe before the
  #    initramfs-less root holds /usr/lib/firmware, and remoteproc never retries a failed
  #    request_firmware: the DSPs stay offline and the q6 sound card never assembles. =m loads
  #    post-root. The synced config already ships =m; this keeps a resync from undoing it.
  #  - UNICODE =y: SteamOS formats SD cards with the ext4 `casefold` feature, and ext4
  #    refuses to mount a casefold filesystem without CONFIG_UNICODE, so a card from another
  #    Deck would never mount here. Built in, not a module: filesystems mount before modules.
  #  - BTRFS_FS =y: the root filesystem, and there is no initramfs, so a `make sync` flipping
  #    it to =m would ship an image that cannot mount its own root. Pinned + asserted below.
  #  - PM_DEBUG + PM_SLEEP_DEBUG: /sys/power/pm_wakeup_irq (which irq woke us) and
  #    /sys/power/pm_test (staged suspend entry that auto-resumes per stage) for
  #    suspend triage on a device with no serial console.
  "${KSRC}/scripts/config" --file "${KOBJ}/.config" \
    --module QCOM_Q6V5_PAS \
    --enable PM_DEBUG \
    --enable PM_SLEEP_DEBUG \
    --enable UNICODE \
    --enable BTRFS_FS \
    --enable FW_LOADER_COMPRESS \
    --enable FW_LOADER_COMPRESS_ZSTD \
    --enable RUST \
    --enable ANDROID_BINDER_IPC_RUST \
    --set-str ANDROID_BINDER_DEVICES "binder,hwbinder,vndbinder" \
    --module USBIP_CORE \
    --module USBIP_VHCI_HCD \
    --enable DEBUG_KERNEL \
    --enable KALLSYMS_ALL \
    --enable SCHED_CLUSTER \
    --disable DEBUG_INFO_NONE \
    --enable DEBUG_INFO_DWARF_TOOLCHAIN_DEFAULT \
    --disable DEBUG_INFO_REDUCED \
    --enable DEBUG_INFO_BTF \
    --enable SCHED_CLASS_EXT \
    --enable FTRACE \
    --enable FUNCTION_TRACER \
    --enable DYNAMIC_FTRACE \
    --enable KPROBES \
    --enable KPROBE_EVENTS \
    --enable UPROBE_EVENTS \
    --enable PERF_EVENTS \
    --enable BPF_EVENTS \
    --disable CPU_FREQ_DEFAULT_GOV_PERFORMANCE \
    --enable CPU_FREQ_DEFAULT_GOV_SCHEDUTIL \
    --disable HZ_250 \
    --enable HZ_1000 \
    --set-val HZ 1000

  # Deltas and assertions every SoC shares (kernel/common), then the tree's own, which live beside
  # its kernel.conf where make sync leaves them alone.
  local delta assert
  for delta in "${STEAMLING_ROOT}/kernel/common/config-delta" "${KERNEL_DIR}/config-delta"; do
    [ -f "${delta}" ] || continue
    local -a dargs=() words
    local line
    while IFS= read -r line; do
      read -r -a words <<< "${line%%#*}"
      [ "${#words[@]}" -eq 0 ] || dargs+=("${words[@]}")
    done < "${delta}"
    [ "${#dargs[@]}" -eq 0 ] || "${KSRC}/scripts/config" --file "${KOBJ}/.config" "${dargs[@]}"
  done

  # olddefconfig auto-accepts defaults for any new symbols (no prompts, no stdin).
  # NB: do NOT pipe `yes` into it — `yes` would take SIGPIPE and, under pipefail,
  # abort the script with exit 141.
  kmake olddefconfig >/dev/null

  # Assert the whole scx_lavd chain actually resolved: the fentry/BPF-trampoline
  # symbols (attach fails ENOTSUPP without them) AND BTF + sched_ext themselves —
  # olddefconfig silently drops any of these when a dependency is missing
  # (DEBUG_INFO_REDUCED in the synced base), and the failure only
  # shows up on-device as steamling-lavd's ConditionPathExists quietly skipping.
  local sym
  for sym in FUNCTION_TRACER DYNAMIC_FTRACE DYNAMIC_FTRACE_WITH_DIRECT_CALLS \
             DEBUG_INFO_BTF SCHED_CLASS_EXT KALLSYMS_ALL HZ_1000 RUST ANDROID_BINDER_IPC_RUST; do
    grep -q "^CONFIG_${sym}=y" "${KOBJ}/.config" \
      || die "kernel config: CONFIG_${sym} did not resolve to =y (scx_lavd or Waydroid's binder would not work — check the dependency olddefconfig dropped it for)"
  done

  # btrfs must be BUILT-IN: there is no initramfs, so =m means the kernel cannot
  # mount its own root on snapshot-capable (btrfs) images.
  grep -q "^CONFIG_BTRFS_FS=y" "${KOBJ}/.config" \
    || die "kernel config: CONFIG_BTRFS_FS did not resolve to =y (btrfs root would be unmountable — no initramfs)"

  for assert in "${STEAMLING_ROOT}/kernel/common/config-assert" "${KERNEL_DIR}/config-assert"; do
    [ -f "${assert}" ] || continue
    for sym in $(sed 's/#.*//' "${assert}"); do
      grep -q "^CONFIG_${sym}=y" "${KOBJ}/.config" \
        || die "kernel config: CONFIG_${sym} did not resolve to =y (listed in ${assert#"${STEAMLING_ROOT}/"})"
    done
  done
}

build_kernel() {
  # Only the boards kernel/<soc>/dts ships: `make dtbs` would also build ~400 that stage_dtbs drops.
  local dts dtbs=()
  for dts in "${KERNEL_DIR}"/dts/*/*.dts; do
    [ -f "${dts}" ] || continue
    dtbs+=("$(basename "$(dirname "${dts}")")/$(basename "${dts}" .dts).dtb")
  done
  log "building Image + modules + ${#dtbs[@]} dtbs (-j${JOBS}) — this takes a while"
  kmake -j"${JOBS}" Image modules "${dtbs[@]}"
}

# `make dtbs` builds ~400 upstream boards; shipping them all adds ~43 MB to the
# boot image and floods the ABL's device model menu with unrelated phones (it
# lists every appended dtb carrying qcom,msm-id). Keep only this SoC's boards.
stage_dtbs() {
  local dts name src n=0
  for dts in "${KERNEL_DIR}"/dts/*/*.dts; do
    [ -f "${dts}" ] || continue
    name="$(basename "${dts}" .dts)"
    src="$(find "${KOBJ}/arch/arm64/boot/dts" -name "${name}.dtb" -print -quit)"
    [ -n "${src}" ] || die "dtb not built for shipped board ${name}.dts — is it registered in the qcom Makefile? (install_dts)"
    cp "${src}" "${KBUILD}/out/dtbs/"
    n=$((n+1))
  done
  [ "${n}" -gt 0 ] || die "no dtbs staged — ${KERNEL_DIR}/dts ships no .dts files?"
}

stage() {
  log "staging artifacts -> ${KBUILD}/out"
  rm -rf "${KBUILD}/out"
  mkdir -p "${KBUILD}/out/dtbs"
  cp "${KOBJ}/arch/arm64/boot/Image" "${KBUILD}/out/Image"
  stage_dtbs
  # INSTALL_MOD_STRIP=1 is strip --strip-debug, as Arch's own kernel installs them: the DWARF that
  # DEBUG_INFO (needed for BTF) puts in every module is most of /usr/lib/modules otherwise. The
  # modules' .BTF sections are not debug info and stay (scx_lavd needs only the kernel's own).
  kmake INSTALL_MOD_PATH="${KBUILD}/out/modroot" INSTALL_MOD_STRIP=1 modules_install >/dev/null
  rm -f "${KBUILD}/out/modroot"/lib/modules/*/build "${KBUILD}/out/modroot"/lib/modules/*/source
  kmake -s kernelrelease > "${KBUILD}/out/kernelrelease"
  ok "kernel $(cat "${KBUILD}/out/kernelrelease") staged ($(ls "${KBUILD}/out/dtbs" | wc -l | tr -d ' ') dtbs)"
}

# A kernel that hangs before it can draw anything leaves the handheld on its maker's logo with no
# message, so it is started here first, with the boot options it will get there. One that fails is
# set aside under another name: nothing packages what isn't in out/.
boot_test() {
  if [ "${KERNEL_BOOT_TEST}" = 0 ]; then
    warn "KERNEL_BOOT_TEST=0: this kernel was not started once before packaging"
    return 0
  fi
  local modules=("${KBUILD}"/out/modroot/lib/modules/*/)
  CROSS="${CROSS}" bash "${STEAMLING_ROOT}/scripts/test-kernel.sh" \
    "${KBUILD}/out/Image" "${KERNEL_CMDLINE}" "${modules[0]%/}" && return 0
  rm -rf "${KBUILD}/out.failed"
  mv "${KBUILD}/out" "${KBUILD}/out.failed"
  die "the kernel is in ${KBUILD#"${STEAMLING_ROOT}/"}/out.failed"
}

fetch_mkbootimg() {
  MKBOOTIMG="${KBUILD}/mkbootimg/mkbootimg.py"
  [ -f "${MKBOOTIMG}" ] && return 0
  log "fetching mkbootimg (${MKBOOTIMG_COMMIT:0:12})"
  rm -rf "${KBUILD}/mkbootimg-src"
  git clone -q "${MKBOOTIMG_URL}" "${KBUILD}/mkbootimg-src" || die "mkbootimg clone failed"
  git -C "${KBUILD}/mkbootimg-src" checkout -q "${MKBOOTIMG_COMMIT}" \
    || warn "mkbootimg: pinned commit unavailable, using clone HEAD"
  mkdir -p "${KBUILD}/mkbootimg"
  cp -r "${KBUILD}/mkbootimg-src/gki" "${KBUILD}/mkbootimg-src/mkbootimg.py" "${KBUILD}/mkbootimg/"
}

# Assemble the qcom-abl boot image. $1 = optional ramdisk path; default is an empty
# cpio (we have no initramfs). gzip(Image) with all DTBs appended is the "kernel".
assemble_bootimg() {
  fetch_mkbootimg
  mkdir -p "${IMAGE_DIR}"
  log "assembling qcom-abl boot image -> ${IMAGE_DIR}/KERNEL"
  # The device rebuilds KERNEL with the same tool after a kernel update (steamling-build-bootimg).
  bash "${STEAMLING_ROOT}/packages/shared/steamling-bsp-common/steamling-mkkernel" \
    "${KBUILD}/out/Image" "${KBUILD}/out/dtbs" "${KERNEL_CMDLINE}" "${MKBOOTIMG}" \
    "${IMAGE_DIR}/KERNEL" "${1:-}" || die "mkbootimg failed"
  ok "boot image ready -> ${IMAGE_DIR}/KERNEL"
  log "cmdline: ${KERNEL_CMDLINE}"
}

# Built from exactly these inputs already, with the boot image in place: nothing to do.
kernel_is_current() {  # <inputs hash>
  [ "${STEAMLING_FORCE_REBUILD:-0}" != 1 ] && [ -f "${KBUILD}/out/Image" ] && [ -f "${IMAGE_DIR}/KERNEL" ] \
    && [ "$(cat "${KBUILD}/out/inputs" 2>/dev/null)" = "$1" ]
}

main() {
  local inputs; inputs="$(inputs_hash)"
  if [ "$#" -eq 0 ] && kernel_is_current "${inputs}"; then
    ok "${KERNEL_PKG}: nothing changed since the last build (STEAMLING_FORCE_REBUILD=1 rebuilds anyway)"
    return 0
  fi
  progress_detail "preparing linux ${KERNEL_VERSION} (source, patches, config)"
  fetch_source
  apply_patches
  install_dts
  sync_source
  configure
  progress_detail "compiling linux ${KERNEL_VERSION}"
  build_kernel
  progress_detail "staging the boot image"
  stage
  progress_detail "starting the kernel once"
  boot_test
  assemble_bootimg "$@"
  # Stage the on-device boot-image rebuild inputs into out/ for the linux-steamling-<soc>
  # package: the mkbootimg tool, so the package's alpm hook can rebuild /flash/KERNEL on the
  # device exactly the way this build does. (The cmdline the hook reads is shipped by the
  # device BSP; out/cmdline is kept as a build record of what the boot image was given.)
  rm -rf "${KBUILD}/out/mkbootimg"
  cp -r "${KBUILD}/mkbootimg" "${KBUILD}/out/mkbootimg"
  printf '%s' "${KERNEL_CMDLINE}" > "${KBUILD}/out/cmdline"
  # SoC marker: records which SoC produced out/, so downstream checks catch a copied/renamed dir.
  printf '%s' "${SOC}" > "${KBUILD}/out/soc"
  printf '%s\n' "${inputs}" > "${KBUILD}/out/inputs"
  ok "${KERNEL_PKG} build complete"
}

# --is-current: exit 0 when a build would do nothing (make image's time estimate asks).
if [ "${1:-}" = --is-current ]; then
  if kernel_is_current "$(inputs_hash)"; then exit 0; else exit 1; fi
fi
main "$@"
