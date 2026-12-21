#!/usr/bin/env python3
"""Builds a Debian package from a staged root and control fields."""
import io
import sys
import tarfile
import time
from pathlib import Path


def ar_member(name: str, data: bytes, mode: int = 0o644) -> bytes:
    header = (
        f"{name + '/':<16}"
        f"{int(time.time()):<12}"
        f"{0:<6}{0:<6}{format(mode, 'o'):<8}{len(data):<10}`\n"
    ).encode("ascii")
    return header + data + (b"\n" if len(data) % 2 else b"")


def tar_gz(root: Path, control: bytes, postinst: bytes) -> tuple[bytes, bytes]:
    control_buffer = io.BytesIO()
    with tarfile.open(fileobj=control_buffer, mode="w:gz", format=tarfile.GNU_FORMAT) as archive:
        for name, data, mode in (("./control", control, 0o644), ("./postinst", postinst, 0o755)):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mode = mode
            info.mtime = int(time.time())
            archive.addfile(info, io.BytesIO(data))
    data_buffer = io.BytesIO()
    with tarfile.open(fileobj=data_buffer, mode="w:gz", format=tarfile.GNU_FORMAT) as archive:
        archive.add(root / "usr", arcname="./usr")
    return control_buffer.getvalue(), data_buffer.getvalue()


def main() -> int:
    if len(sys.argv) != 5:
        print("usage: make_deb.py <root> <control> <postinst> <output.deb>", file=sys.stderr)
        return 2
    root, control_text, postinst_text, output = sys.argv[1:]
    control, data = tar_gz(
        Path(root),
        control_text.encode() + b"\n",
        postinst_text.encode() + b"\n",
    )
    output_path = Path(output)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_bytes(
        b"!<arch>\n"
        + ar_member("debian-binary", b"2.0\n")
        + ar_member("control.tar.gz", control)
        + ar_member("data.tar.gz", data)
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
