#!/usr/bin/env python3
"""Makes the OpenABL 1.2 image that takes an SM8550 handheld back from OpenABL 1.3.

OpenABL 1.3 can update itself from \\openabl\\update\\ on the SD card, but only takes an image
that carries an image tag ("OABLIMG1", the chip, the version), and 1.2 predates the tag. This
writes one into 40 bytes of the 1.2 release elf that are empty padding, between its hash segment
and its code. No segment hash or signature covers those bytes, so the bootloader is the release
byte for byte; steamling-update-abl reads them as zeros for the same reason.

    make-openabl-restore.py <abl_signed-SM8550.elf from the v1.2 release> <output folder>

The input is checked against the release's checksum before anything is written (an elf this
script already tagged is accepted too). The output folder gets openabl/update/ with the tagged
elf and its .sha256, ready to copy to the top of a FAT32 microSD card;
docs/recovering-the-bootloader.md says what to do with it.
"""
import hashlib
import os
import sys

# The untouched abl_signed-SM8550.elf in OpenHandheldCollective/OpenABL's v1.2 release.
RELEASE_SHA256 = "2a2808d12f2d494ddd2c39093bbffa90bc43402050be1a87baf6a4c37c830163"
NAME = "abl_signed-SM8550.elf"
TAG_AT, TAG_LEN = 0x1A00, 40
# The tag OpenABL 1.3 looks for: magic, chip and version, each NUL-padded to its field.
TAG = b"OABLIMG1" + b"SM8550".ljust(16, b"\0") + b"1.2".ljust(16, b"\0")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__.split("\n\n")[2])
    elf = bytearray(open(sys.argv[1], "rb").read())
    region = bytes(elf[TAG_AT:TAG_AT + TAG_LEN])
    if region not in (bytes(TAG_LEN), TAG):
        sys.exit(f"{sys.argv[1]}: bytes {TAG_AT:#x}-{TAG_AT + TAG_LEN:#x} are neither empty nor our tag; not the 1.2 release")
    elf[TAG_AT:TAG_AT + TAG_LEN] = bytes(TAG_LEN)
    if hashlib.sha256(elf).hexdigest() != RELEASE_SHA256:
        sys.exit(f"{sys.argv[1]}: not OpenABL 1.2's {NAME} (its checksum doesn't match the release)")
    elf[TAG_AT:TAG_AT + TAG_LEN] = TAG

    out = os.path.join(sys.argv[2], "openabl", "update")
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, NAME), "wb") as f:
        f.write(elf)
    with open(os.path.join(out, NAME + ".sha256"), "w") as f:
        f.write(f"{hashlib.sha256(elf).hexdigest()}  {NAME}\n")
    print(f"wrote {out}/{NAME} and its .sha256")


if __name__ == "__main__":
    main()
