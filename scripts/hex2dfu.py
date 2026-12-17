#!/usr/bin/env python3
"""
Convert an nRF52840 Intel HEX image (linked at 0x1000 for Nordic Open DFU
Bootloader, no SoftDevice) into a standard Nordic SDFU .zip package that works
directly with nRF Connect for Desktop (Programmer v4+) and `nrfutil device`.

This avoids the `InitCommandInvalid` error triggered when nRF Connect Programmer
v4.x converts raw .hex files to DFU packages for third-party nRF52840 Open DFU
dongles such as Holyiot-22046-USB.
"""

import argparse
import hashlib
import json
import os
import zipfile


def hex_to_bin(hex_path: str) -> tuple[int, bytes]:
    mem: dict[int, int] = {}
    upper = 0
    with open(hex_path, "r", encoding="utf-8") as f:
        for raw in f:
            line = raw.strip()
            if not line.startswith(":"):
                continue
            count = int(line[1:3], 16)
            addr = int(line[3:7], 16)
            rec_type = int(line[7:9], 16)
            if rec_type == 4:
                upper = int(line[9:13], 16) << 16
            elif rec_type == 2:
                upper = int(line[9:13], 16) << 4
            elif rec_type == 0:
                data = bytes.fromhex(line[9 : 9 + 2 * count])
                base = upper + addr
                for i, b in enumerate(data):
                    mem[base + i] = b
    if not mem:
        raise ValueError(f"No data records found in {hex_path}")
    start = min(mem)
    end = max(mem) + 1
    out = bytearray([0xFF] * (end - start))
    for k, v in mem.items():
        out[k - start] = v
    return start, bytes(out)


def _varint(val: int) -> bytes:
    out = bytearray()
    while True:
        b = val & 0x7F
        val >>= 7
        if val:
            out.append(b | 0x80)
        else:
            out.append(b)
            break
    return bytes(out)


def _field_varint(num: int, val: int) -> bytes:
    return _varint((num << 3) | 0) + _varint(val)


def _field_bytes(num: int, data: bytes) -> bytes:
    return _varint((num << 3) | 2) + _varint(len(data)) + data


def build_dfu_zip(
    hex_path: str,
    out_zip: str,
    hw_version: int = 52,
    fw_version: int = 1,
    sd_req: tuple[int, ...] = (0x00,),
) -> None:
    start, bin_data = hex_to_bin(hex_path)
    # Nordic DFU stores SHA-256 in little-endian (reversed) byte order
    digest = hashlib.sha256(bin_data).digest()[::-1]
    hash_msg = _field_varint(1, 3) + _field_bytes(2, digest)  # HashType.SHA256 = 3

    init = bytearray()
    init += _field_varint(1, fw_version)  # fw_version
    init += _field_varint(2, hw_version)  # hw_version
    packed_sd_req = b"".join(_varint(x) for x in sd_req)
    init += _field_bytes(3, packed_sd_req)  # sd_req [packed = true]
    init += _field_varint(4, 0)  # FwType.APPLICATION = 0
    init += _field_varint(7, len(bin_data))  # app_size
    init += _field_bytes(8, hash_msg)  # hash
    init += _field_varint(9, 0)  # is_debug = false

    cmd = _field_varint(1, 1) + _field_bytes(2, bytes(init))  # OpCode.INIT = 1
    packet = _field_bytes(1, cmd)  # Packet.command

    manifest = {
        "manifest": {
            "application": {
                "bin_file": "application.bin",
                "dat_file": "application.dat",
            }
        }
    }

    os.makedirs(os.path.dirname(os.path.abspath(out_zip)), exist_ok=True)
    with zipfile.ZipFile(out_zip, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("manifest.json", json.dumps(manifest, indent=4))
        zf.writestr("application.bin", bin_data)
        zf.writestr("application.dat", packet)

    print(f"Packed {out_zip} (start=0x{start:x}, size={len(bin_data)} bytes)")


def main() -> None:
    parser = argparse.ArgumentParser(description="Pack nRF52840 .hex into Nordic SDFU .zip")
    parser.add_argument("hex_file", help="Input Intel HEX file")
    parser.add_argument("out_zip", help="Output DFU .zip path")
    parser.add_argument("--hw-version", type=int, default=52)
    parser.add_argument("--fw-version", type=int, default=1)
    args = parser.parse_args()
    build_dfu_zip(
        args.hex_file,
        args.out_zip,
        hw_version=args.hw_version,
        fw_version=args.fw_version,
    )


if __name__ == "__main__":
    main()
