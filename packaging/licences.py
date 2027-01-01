#!/usr/bin/env python3
"""Writes the licences of everything that is in the program.

    packaging/licences.py <file>

Fails if a licence text is missing, or if the about page does not name exactly the same libraries.

The licences of the Rust libraries ask for their text to be passed on, and so does the one of the emoji
list. The libraries' texts come from cargo's download folder.
"""
import json, pathlib, re, subprocess, sys

project = pathlib.Path(__file__).resolve().parent.parent


def cargo(*arguments):
    return subprocess.run(["cargo", *arguments], cwd=project, check=True, capture_output=True, text=True).stdout


def texts(folder):
    wanted = ("licen", "copying", "notice", "copyright")
    return [file for file in sorted(folder.iterdir()) if file.is_file() and file.name.lower().startswith(wanted)]


out = []


def section(title, text):
    out.append(f"{'=' * 80}\n{title}\n{'=' * 80}\n\n{text.strip()}\n")


section("rusty-emoji", (project / "LICENSE").read_text())

# The notice is the comment at the top of the list.
notice = []
for line in (project / "data/emoji.tsv").read_text().splitlines():
    if not line.startswith("#"):
        break
    notice.append(line.removeprefix("#").removeprefix(" "))
section("The emoji list, English names and search terms", "\n".join(notice))

# Only what ends up in the program, so no build tools and nothing for other systems.
tree = cargo("tree", "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}", "--locked")
used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
missing = []
for package in json.loads(cargo("metadata", "--format-version", "1", "--locked"))["packages"]:
    name, version = package["name"], package["version"]
    if (name, f"v{version}") not in used or name == "rusty-emoji":
        continue
    found = texts(pathlib.Path(package["manifest_path"]).parent)
    if not found:
        missing.append(name)
    parts = [f"Licence: {package['license']}", f"Source: {package['repository']}"]
    parts += [f"--- {file.name} ---\n\n{file.read_text(errors='replace').strip()}" for file in found]
    section(f"{name} {version}", "\n\n".join(parts))

pathlib.Path(sys.argv[1]).write_text("\n".join(out))
if missing:
    sys.exit(f"No licence text in the download of: {', '.join(missing)}")

source = (project / "src/text.rs").read_text()
listed = re.search(r'const LIBRARIES: &str = "(.*?)";', source, re.S)[1]
listed = {name.strip("\\\n ") for name in listed.split(",")}
wrong = listed ^ {name for name, _ in used if name != "rusty-emoji"}
if wrong:
    sys.exit(f"LIBRARIES in src/text.rs has too much or too little: {', '.join(sorted(wrong))}")
