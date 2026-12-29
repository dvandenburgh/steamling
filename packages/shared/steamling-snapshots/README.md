# steamling-snapshots

How the update snapshots and `steamling-rollback` work. The user guide is
[docs/snapshots.md](../../../docs/snapshots.md).

## Root layout

The root partition is btrfs with five subvolumes:

| Subvol | Mounted at | Rolls back? |
|---|---|---|
| `@` | `/` (as the filesystem **default**) | yes - the OS, including pacman's database |
| `@home` | `/home` | no - games, saves, settings survive |
| `@snapshots` | `/.snapshots` | no - the snapshots themselves |
| `@pacman-cache` | `/var/cache/pacman` | no - downloaded packages aren't duplicated per snapshot |
| `@var-log` | `/var/log` | no - logs survive for post-mortem |

Neither the kernel cmdline nor the fstab root line names a subvolume: the kernel mounts
whatever the filesystem's *default subvolume* is. That is the whole rollback mechanism -
`steamling-rollback` points the default at a restored root, and the next boot comes up in it. Zero boot-config
changes, one atomic btrfs operation as the commit point.

## Snapshots

Two alpm hooks fire inside *every* pacman transaction - the QAM updater, `steamling-update`, or a
plain `pacman -Syu` over ssh:

- `05-steamling-snapshot` (PreTransaction): read-only snapshot of `/` into
  `/.snapshots/<id>/snapshot` + metadata in `info.json` (date, targets, whether a kernel
  was in the transaction). Skipped when free space is below
  `STEAMLING_SNAPSHOT_MIN_FREE_MIB` - **never blocks the update**.
- `99-steamling-snapshot-post` (PostTransaction): marks the transaction committed, touches
  `/run/steamling/reboot-required` when a kernel changed, prunes old snapshots.

A third, `04-steamling-rollback-pending` (PreTransaction, `AbortOnFail`), runs first and is the one
that can stop a transaction: while a rollback waits for its restart (the default subvolume isn't
the mounted one), `steamling-snapshots guard` refuses it. Anything installed then would land in
the root being left behind, and a kernel would be rebuilt onto `/flash` for the rolled-back root
without the modules to match.

Retention: the newest `STEAMLING_SNAPSHOT_KEEP` snapshots + **1** abandoned root. Both tunables and
their defaults live in `/etc/steamling/snapshots.conf`.

## The kernel gap

Boot files live on the FAT partition (`/flash`), outside btrfs. When the rollback target's kernel
differs from the running one, `steamling-rollback` regenerates `/flash/KERNEL`
**from the snapshot's own tree** (via `steamling-boot-deploy` from `steamling-bsp-common`, in
`SRCROOT`/staging mode), staged as `*.new` before the commit and renamed after - so the kernel and its modules always match after the reboot. A crash inside
that tiny window is healed on the next boot by `steamling-rollback-repair.service`.

## Without a screen

`steamling-rescue.service` runs `steamlingd rescue` for the first three minutes of every start. Both
volume buttons held for eight seconds roll back the newest snapshot, or the one before the last one
rolled back to, and restart. The motor says what happens: a short buzz at two seconds, a long one when it
goes ahead, three short ones when it can't. It needs a kernel that starts and `/.snapshots` mounted;
nothing of the session.
