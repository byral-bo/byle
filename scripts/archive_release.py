#!/usr/bin/env python3
"""Create release archives with normalized ordering and timestamps."""

from __future__ import annotations

import argparse
import gzip
import os
from pathlib import Path
import stat
import tarfile
import time
import zipfile


def _paths(root: Path) -> list[Path]:
    return sorted(root.rglob("*"), key=lambda path: path.relative_to(root).as_posix())


def _normalize_tar_info(info: tarfile.TarInfo, epoch: int) -> tarfile.TarInfo:
    info.mtime = epoch
    info.uid = 0
    info.gid = 0
    info.uname = ""
    info.gname = ""
    info.pax_headers = {}
    if info.isdir():
        info.mode = 0o755
    elif info.issym() or info.islnk():
        info.mode = 0o777
    else:
        info.mode = 0o755 if info.mode & 0o111 else 0o644
    return info


def write_tar_gz(source: Path, destination: Path, epoch: int = 0) -> None:
    if epoch < 0:
        raise ValueError("SOURCE_DATE_EPOCH must be non-negative")
    source = source.resolve()
    with destination.open("wb") as raw_output:
        with gzip.GzipFile(
            filename="", fileobj=raw_output, mode="wb", compresslevel=9, mtime=0
        ) as compressed:
            with tarfile.open(
                fileobj=compressed, mode="w", format=tarfile.PAX_FORMAT
            ) as archive:
                for path in _paths(source):
                    archive.add(
                        path,
                        arcname=path.relative_to(source).as_posix(),
                        recursive=False,
                        filter=lambda info: _normalize_tar_info(info, epoch),
                    )


def _zip_timestamp(epoch: int) -> tuple[int, int, int, int, int, int]:
    timestamp = max(epoch, 315532800)  # ZIP's DOS timestamps start at 1980-01-01.
    timestamp = min(timestamp, 4354819198)  # 2107-12-31 23:59:58 UTC.
    parts = time.gmtime(timestamp)
    return parts.tm_year, parts.tm_mon, parts.tm_mday, parts.tm_hour, parts.tm_min, parts.tm_sec & ~1


def write_zip(source: Path, destination: Path, epoch: int = 0) -> None:
    source = source.resolve()
    timestamp = _zip_timestamp(epoch)
    with zipfile.ZipFile(destination, mode="w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path in _paths(source):
            relative = path.relative_to(source).as_posix()
            source_mode = path.lstat().st_mode
            if stat.S_ISDIR(source_mode):
                mode = 0o755
            elif stat.S_ISLNK(source_mode):
                mode = 0o777
            else:
                mode = 0o755 if source_mode & 0o111 else 0o644
            is_directory = stat.S_ISDIR(source_mode)
            is_symlink = stat.S_ISLNK(source_mode)
            info = zipfile.ZipInfo(relative + ("/" if is_directory else ""), timestamp)
            info.create_system = 3
            info.compress_type = zipfile.ZIP_DEFLATED
            file_type = stat.S_IFDIR if is_directory else stat.S_IFLNK if is_symlink else stat.S_IFREG
            info.external_attr = (file_type | mode) << 16
            if is_directory:
                payload = b""
            elif is_symlink:
                payload = os.readlink(path).encode("utf-8")
            elif stat.S_ISREG(source_mode):
                payload = path.read_bytes()
            else:
                raise ValueError(f"unsupported archive entry type: {relative}")
            archive.writestr(info, payload, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("format", choices=("tar.gz", "zip"))
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument(
        "--epoch",
        type=int,
        default=int(os.environ.get("SOURCE_DATE_EPOCH", "0")),
        help="normalized file timestamp (defaults to SOURCE_DATE_EPOCH or zero)",
    )
    args = parser.parse_args()
    if args.format == "tar.gz":
        write_tar_gz(args.source, args.destination, args.epoch)
    else:
        write_zip(args.source, args.destination, args.epoch)


if __name__ == "__main__":
    main()
