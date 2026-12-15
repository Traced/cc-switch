"""Add the AI Lab Ubuntu integration to a Tauri Debian staging tree."""
from hashlib import md5
from pathlib import Path
import json
import re
import shutil
import sys

VERSION = json.loads((Path(__file__).resolve().parents[2] / "src/ai-lab.json").read_text())["version"]
if not re.fullmatch(r"[0-9]+(?:\.[0-9]+){3}", VERSION):
    raise ValueError("Invalid AI Lab version")


def prepare(root):
    deb = root / "DEBIAN"
    control = (deb / "control").read_text().splitlines()
    if ("Package: cc-switch" not in control or "Architecture: amd64" not in control
            or not {"Version: 4.0.53", "Version: 4.0.53.3"}.intersection(control)):
        raise ValueError("Unexpected CC Switch input package")
    if any((deb / name).exists() for name in ("postinst", "prerm", "postrm", "triggers")):
        raise ValueError("Existing maintainer hooks need to be merged first")
    for name in ["effort.py", "cc-switch-effort", "postinst", "triggers", "prerm", "postrm"]:
        if name == "effort.py":
            out = root/"usr/lib/cc-switch-ai-lab"/name
        elif name == "cc-switch-effort":
            out = root/"usr/bin"/name
        else:
            out = deb/name
        out.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(Path(__file__).with_name(name), out)
        out.chmod(0o644 if name in ("triggers", "effort.py") else 0o755)
    paths = sorted(path for path in root.rglob("*") if deb not in path.parents
                   and path.is_file() and not path.is_symlink())
    # dpkg records MD5 checksums for installed files independently of release SHA-256.
    (deb/"md5sums").write_text("".join(
        f"{md5(p.read_bytes(), usedforsecurity=False).hexdigest()}  {p.relative_to(root)}\n"
        for p in paths))
    size = sum((p.stat().st_size + 1023)//1024 for p in paths)
    for i, line in enumerate(control):
        if line.startswith("Version:"):
            control[i] = "Version: " + VERSION
        if line.startswith("Installed-Size:"):
            control[i] = f"Installed-Size: {size}"
        if line.startswith("Depends:"):
            control[i] = line + ", python3 (>= 3.11)"
    control += [" .", " Includes opt-in automatic GPT-6.3 Astra picker integration for",
                " compatible ChatGPT Linux packages. See cc-switch-effort --help."]
    (deb/"control").write_text("\n".join(control)+"\n")


if __name__ == "__main__":
    prepare(Path(sys.argv[1]).resolve())
