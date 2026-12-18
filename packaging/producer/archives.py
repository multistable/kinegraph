# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors, without the
# npm packages.
"""The archives and zips, written the same bytes on any machine."""

import io
import struct
import tarfile
import zipfile
import zlib
from pathlib import Path

from producer.release import EPOCH, EPOCH_SECONDS, PROGRAM, Release, licence_files

# A file of an archive or a zip: its name there, its bytes and its mode.
Entry = tuple[str, bytes, int]


def write_bytes(path: Path, data: bytes, mode: int = 0o644) -> None:
    """Writes `data` to `path`, with the folders that it needs and with `mode`."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    path.chmod(mode)


def tar_gz(path: Path, folder: str, files: list[tuple[str, bytes, int]]) -> Path:
    """A gzipped tar of `files` under `folder/`, with fixed times and owners."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, data, mode in files:
            info = tarfile.TarInfo(f"{folder}/{name}")
            info.size, info.mode, info.mtime = len(data), mode, EPOCH_SECONDS
            info.uname = info.gname = ""
            tar.addfile(info, io.BytesIO(data))
    write_bytes(path, gzip_bytes(buffer.getvalue()))
    return path


def gzip_bytes(data: bytes) -> bytes:
    """`data` gzipped the same way by any Python on zlib: a fixed header (no
    name, no time, `XFL` 0, `OS` 255), raw deflate at level 6, then the CRC-32
    and the length. `gzip.compress` leaves the header and the stream to the
    Python that runs it, and two runners wrote two files from one tar."""
    deflate = zlib.compressobj(6, zlib.DEFLATED, -15)
    body = deflate.compress(data) + deflate.flush()
    return (
        b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\xff"
        + body
        + struct.pack("<II", zlib.crc32(data), len(data) & 0xFFFFFFFF)
    )


def archive(release: Release, target: str, binary: bytes, out: Path) -> Path:
    """`kinegraph-<version>-<target>.tar.gz`: the program, its readme and licence."""
    path = out / release.archive_name(target)
    files = [(PROGRAM, binary, 0o755), ("README.md", release.readme.encode(), 0o644)]
    files += [(name, data, 0o644) for name, data in licence_files(release)]
    return tar_gz(path, path.name.removesuffix(".tar.gz"), files)


def write_zip(path: Path, files: list[tuple[str, bytes, int]]) -> Path:
    """A zip of `files`, each a regular file with its mode and a fixed time."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as zip_file:
        for entry, data, mode in files:
            item = zipfile.ZipInfo(entry, date_time=EPOCH)
            item.external_attr = (0o100000 | mode) << 16
            item.compress_type = zipfile.ZIP_DEFLATED
            zip_file.writestr(item, data)
    return path
