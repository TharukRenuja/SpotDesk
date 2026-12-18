#!/usr/bin/env python3
"""Check a release's SpotDesk downloads and write their checksums."""

import argparse
import fnmatch
import hashlib
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
from urllib.parse import quote

# The architectures the AppImages are built for, by their Linux archives'
# targets.
APPIMAGE_ARCHITECTURES = {
    "x86_64-unknown-linux-gnu": "x86_64",
    "aarch64-unknown-linux-gnu": "aarch64",
}


def update_information(arch):
    """What each AppImage must carry for AppImageUpdate and the updaters
    built on it: the newest stable release's .zsync file for its own
    architecture."""
    cpu = {"x86_64": "x64", "aarch64": "arm64"}[arch]
    return f"gh-releases-zsync|TharukRenuja|SpotDesk|latest|spotdesk-v*-linux-{cpu}-portable.AppImage.zsync"


def section_range(data, name):
    """The offset and size of a little-endian ELF64 file's section `name`, or None."""
    if data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
        raise ValueError("Expected a 64-bit little-endian AppImage runtime")
    (offset,) = struct.unpack_from("<Q", data, 0x28)
    size, count, names = struct.unpack_from("<3H", data, 0x3A)

    def header(index):
        start = offset + index * size
        (label,) = struct.unpack_from("<I", data, start)
        location, length = struct.unpack_from("<2Q", data, start + 0x18)
        return label, location, length

    _, strings, _ = header(names)
    wanted = name.encode() + b"\0"
    for index in range(count):
        label, location, length = header(index)
        if data[strings + label : strings + label + len(wanted)] == wanted:
            return location, length
    return None


def update_info_section(stream, path):
    # The runtime comes first; its sections are well inside this.
    data = stream.read(4 * 1024 * 1024)
    found = section_range(data, ".upd_info")
    if found is None:
        raise ValueError(f"{path.name} has no update information section")
    offset, length = found
    if not length or offset + length > len(data):
        raise ValueError(f"{path.name} has an invalid update information section")
    return offset, length, data[offset:offset + length].split(b"\0", 1)[0].decode()


def embedded_update_information(path):
    with path.open("rb") as stream:
        return update_info_section(stream, path)[2]


def legacy_update_information(arch):
    return f"gh-releases-zsync|TharukRenuja|SpotDesk|latest|spotdesk-*-{arch}.AppImage.zsync"


def replace_update_information(path, arch):
    with path.open("r+b") as stream:
        offset, length, current = update_info_section(stream, path)
        replacement = update_information(arch).encode()
        if current not in (legacy_update_information(arch), update_information(arch)):
            raise ValueError(f"{path.name} carries unexpected update information {current!r}")
        if len(replacement) >= length:
            raise ValueError(f"{path.name} has insufficient update information space")
        # Overwrite only the existing ELF section; the SquashFS payload stays
        # at the same offset and is copied outside this metadata operation.
        stream.seek(offset)
        stream.write(replacement.ljust(length, b"\0"))


def make_zsync(image):
    subprocess.run(
        ["zsyncmake", "-u", image.name, "-o", f"{image.name}.zsync", image.name],
        cwd=image.parent, check=True,
    )


def check_zsync(zsync, appimage):
    header = zsync.read_bytes().split(b"\n\n", 1)[0].decode()
    fields = dict(line.split(": ", 1) for line in header.splitlines() if ": " in line)
    with appimage.open("rb") as stream:
        sha1 = hashlib.file_digest(stream, "sha1").hexdigest()
    expected = {
        "Filename": appimage.name,
        "URL": appimage.name,
        "Length": str(appimage.stat().st_size),
        "SHA-1": sha1,
    }
    wrong = [key for key, value in expected.items() if fields.get(key) != value]
    if wrong:
        raise ValueError(f"{zsync.name} does not describe {appimage.name}: {', '.join(wrong)}")


def check_appimages(directory, tag, files):
    """Every AppImage carries the update information for its architecture
    and has its .zsync file beside it. A stable release has one for each
    Linux archive, so the updater and AppImageUpdate find them."""
    version = tag[1:]
    names = {path.name for path in files}
    for target, arch in APPIMAGE_ARCHITECTURES.items():
        appimage = directory / f"spotdesk-{version}-{arch}.AppImage"
        zsync = directory / f"{appimage.name}.zsync"
        present = appimage.name in names
        if present != (zsync.name in names):
            raise ValueError(f"Expected {appimage.name} and {zsync.name} together")
        if not present:
            if "-" not in version and f"spotdesk-{tag}-{target}.tar.gz" in names:
                raise ValueError(f"Expected {appimage.name} beside the {target} archive")
            continue
        information = embedded_update_information(appimage)
        if information not in (update_information(arch), legacy_update_information(arch)):
            raise ValueError(f"{appimage.name} carries {information!r}, not {update_information(arch)!r}")
        check_zsync(zsync, appimage)


# Rows in the public download table. The legacy names also serve the updater
# and downstream recipes, so the new names are aliases of the same payload.
def downloads(tag):
    slug = f"spotdesk-{tag}"
    for target, arch in APPIMAGE_ARCHITECTURES.items():
        cpu = "x64" if arch == "x86_64" else "arm64"
        prefix = f"{slug}-linux-{cpu}"
        deb_arch = "amd64" if arch == "x86_64" else "arm64"
        yield f"Debian / Ubuntu {cpu}", "Installer", f"{slug}-linux-{deb_arch}.deb", None
        yield f"Fedora {cpu}", "Installer", f"{slug}-linux-{arch}.rpm", None
        legacy_appimage = f"spotdesk-{tag[1:]}-{arch}.AppImage"
        yield f"Linux {cpu}", "Portable AppImage", f"{prefix}-portable.AppImage", legacy_appimage
        yield f"Linux {cpu}", "Portable archive", f"{prefix}.tar.gz", f"{slug}-{target}.tar.gz"
        legacy_flatpak = f"{slug}-x86_64.flatpak" if cpu == "x64" else None
        yield f"Linux {cpu}", "Flatpak bundle", f"{prefix}.flatpak", legacy_flatpak
    for arch, cpu in [("x86_64", "x64"), ("aarch64", "arm64")]:
        prefix = f"{slug}-windows-{cpu}"
        legacy = f"{slug}-{arch}-pc-windows-msvc"
        yield f"Windows {cpu}", "Installer", f"{prefix}-installer.msi", f"{legacy}.msi"
        yield f"Windows {cpu}", "Portable ZIP", f"{prefix}-portable.zip", f"{legacy}.zip"
    yield "macOS Intel & Apple Silicon", "Universal installer", f"{slug}-macos-universal-installer.dmg", f"{slug}-macos-universal.dmg"


def stage_aliases(directory, tag, generate_zsync=make_zsync):
    for _, _, public, legacy in downloads(tag):
        if legacy is None or not (directory / legacy).exists():
            continue
        source = directory / legacy
        alias = directory / public
        if any(path.is_symlink() for path in (source, alias)) or not source.is_file():
            raise ValueError(f"Expected a regular release file: {source.name}")
        if alias.suffix == ".AppImage":
            metadata = Path(f"{source}.zsync")
            alias_metadata = Path(f"{alias}.zsync")
            if not metadata.is_file() or metadata.is_symlink() or alias_metadata.is_symlink():
                raise ValueError(f"Expected regular zsync files for {legacy} and {public}")
            check_zsync(metadata, source)
            arch = legacy.removesuffix(".AppImage").rsplit("-", 1)[1]
            # Upgrades via the old download must migrate to the new channel.
            replace_update_information(source, arch)
            pattern = embedded_update_information(source).rsplit("|", 1)[-1]
            if not fnmatch.fnmatchcase(alias_metadata.name, pattern):
                raise ValueError(f"{pattern} does not match {alias_metadata.name}")
            generate_zsync(source)
            check_zsync(metadata, source)
            shutil.copyfile(source, alias)
            generate_zsync(alias)
            check_zsync(alias_metadata, alias)
        else:
            shutil.copyfile(source, alias)


TABLE_START = "<!-- spotdesk-downloads:start -->"
TABLE_END = "<!-- spotdesk-downloads:end -->"


def release_body(body, names, tag, repository):
    base = f"https://github.com/{repository}/releases/download/{quote(tag, safe='')}"
    def row(platform, kind, name):
        return f"| {platform} | [{name}]({base}/{quote(name)}) | {kind} |"

    header = ["| Platform | File | Type |", "| --- | --- | --- |"]
    primary = []
    compatibility = []
    for platform, kind, public, legacy in downloads(tag):
        if public in names:
            primary.append(row(platform, kind, public))
        if legacy and legacy in names:
            compatibility.append(row(platform, kind, legacy))
    if not primary:
        raise ValueError("No primary downloads were uploaded")
    table = [TABLE_START, "## Downloads", "", *header, *primary]
    if compatibility:
        table += [
            "", "<details>", "<summary>Legacy filenames</summary>", "",
            *header, *compatibility, "", "</details>",
        ]
    table.append(TABLE_END)
    generated = "\n".join(table)
    if TABLE_START in body or TABLE_END in body:
        before, start, rest = body.partition(TABLE_START)
        _, end, after = rest.partition(TABLE_END)
        if not start or not end or TABLE_START in after or TABLE_END in after:
            raise ValueError("Invalid generated download table markers")
        return before + generated + after
    return generated + "\n\n" + body


def prepare(directory, tag):
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?", tag):
        raise ValueError("Expected a release tag")
    # The AppImages keep the name native-packages gives them, without the v
    # and with the processor alone, as earlier releases published them.
    appimage = re.compile(re.escape(f"spotdesk-{tag[1:]}-") + r"(x86_64|aarch64)\.AppImage(\.zsync)?")
    files = []
    for path in directory.iterdir():
        if path.name.startswith("spotdesk-" + tag + "-") or appimage.fullmatch(path.name):
            if not path.is_file() or path.is_symlink():
                raise ValueError(f"Expected a regular release file: {path.name}")
            files.append(path)
    if not files:
        raise ValueError("No release downloads found")
    check_appimages(directory, tag, files)

    def digest(path):
        with path.open("rb") as stream:
            return hashlib.file_digest(stream, "sha256").hexdigest()

    manifest = "".join(f"{digest(path)}  {path.name}\n" for path in sorted(files))
    (directory / "checksums.txt").write_text(manifest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("tag")
    parser.add_argument("--aliases", action="store_true", help="stage public aliases before hashing")
    parser.add_argument("--draft", type=Path, help="render notes from a GitHub draft JSON response")
    parser.add_argument("--repository")
    args = parser.parse_args()
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?", args.tag):
        parser.error("Expected a release tag")
    if args.draft:
        draft = json.loads(args.draft.read_text())
        if not draft["isDraft"] or not args.repository:
            parser.error("rendering requires a draft release and repository")
        names = {asset["name"] for asset in draft["assets"]}
        manifest = (args.directory / "checksums.txt").read_text().splitlines()
        expected = {line.split("  ", 1)[1] for line in manifest}
        expected.update(("checksums.txt", "checksums.txt.sig"))
        if names != expected:
            parser.error(f"draft assets differ from staged downloads: {sorted(names ^ expected)}")
        print(release_body(draft["body"], names, args.tag, args.repository), end="")
        raise SystemExit(0)
    if args.aliases:
        stage_aliases(args.directory, args.tag)
    prepare(args.directory, args.tag)
