"""Ubuntu AI Lab package integration for the ChatGPT Linux power picker.

No network, user profiles or desktop process control. Match the legacy
composer, popover and slider as a unit, never by asset filename or version.
"""
import argparse
from hashlib import file_digest, sha256
import json
import mmap
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

RESOURCE = Path("/usr/lib/chatgpt/resources/webview.asar")
STATE = Path("/var/lib/cc-switch-ai-lab")
# A previously installed manual patch belongs to the user. Adopt it without
# rewriting it, and don't uninstall it when our package is removed.
MANUAL = "1a119f227c533917a7528129ee14cd0bf858fb4ef32df9a6ceae198e45e3f9e9"
COMPOSER = b'"composer.intelligenceDropdown.lockedModel.effortTooltip.v2"'
SLIDER = b'"composer.modelPicker.lockedModel.ariaLabel"'
VAR = re.compile(r"@([a-zA-Z]+)")
IDENT = r"[a-zA-Z_$][a-zA-Z0-9_$]{0,31}"


class Unsupported(Exception):
    pass


def require(value, message):
    if not value:
        raise Unsupported(message)


def bindings(source, *templates):
    """Unify names across independent, exact pieces of minified code."""
    names = {}
    for template in templates:
        pattern, offset = "", 0
        seen = set()
        for token in VAR.finditer(template):
            name = token[1]
            pattern += re.escape(template[offset:token.start()])
            if name in names:
                pattern += re.escape(names[name])
            elif name in seen:
                pattern += f"(?P={name})"
            else:
                pattern += f"(?P<{name}>" + (r"[0-9]{1,4}" if name == "slot" else IDENT) + ")"
                seen.add(name)
            offset = token.end()
        hits = list(re.finditer(pattern + re.escape(template[offset:]), source))
        require(len(hits) == 1, "missing or ambiguous picker binding")
        names.update(hits[0].groupdict())
    # Avoid shadowing a minified name captured from the outer scope.
    arg = "x"
    while arg in names.values():
        arg += "_"
    return lambda template: VAR.sub(lambda token: names[token[1]], template.replace("__cc", arg))


def composer_edits(source):
    require("astraPersistent" not in source, "unexpected partial adaptation")
    popover = bindings(source,
        'powerSelections:@powers,reasoningEffort:@current,reasoningEffortDisabled:',
        'model:@model,modelPickerTriggerConfig:@trigger,models:@items,modelOptions:',
        ',@levels=(0,@helper.uR)(@items,@model),@selected=(0,@helper.MD)(@current,@levels);')
    ui = bindings(source,
        'supportsPersistent:@ticksForTooltip.some(@isPersistent)}}));let ',
        'function @isPersistent(@input){let{reasoningEffort:@name}=@input;return"persistent"===@name}',
        'serviceTierDefaults:@service,conversationId:@thread,hasThreadResumeFailed:',
        ',@home=null!=@homeProp,@compact=void 0!==@label&&@label&&!@hidden&&!@home,',
        ',@special=@flag&&@agent?.isAeon!==!0,@alt=@special||@account&&@agent?.isAeon!==!0,',
        ',@disabled=@auth?.authMethod==="copilot"||@models?.find(@item=>{let{model:@entry}=@item;return @entry.model===@model})?.disabledReason!=null,@choices=(0,@picker.uR)(@list,@model);',
        ',@meta=(0,@find.bs)(@list,@model),',
        '@choices=(0,@picker.uR)(@list,@model);@memo[@slot]!==@allowed?',
        ',@mode=null!=(0,@power.ig)(@defaults,@model,@effort)?@pref??"default":"model",@ticks=@defaults;',
        '@ticks=@filtered.filter(@row=>@row.model===@model).map(@map));let @fallback=(0,@power.Pd)(',
        ',@valid=(0,@check.eE)(@active)&&"persistent"!==@active,@width=null==@thread?',
        'onSelectModel:(@target,@level)=>{@select(@target,@level,@target===@model?void 0:{persistAsDefault:!0})}')
    return [
        [popover('@selected=(0,@helper.MD)(@current,@levels);'),
         popover('@selected=@model==="gpt-6.3-astra"&&@current==="persistent"'
                 '&&@powers.some(__cc=>__cc.model===@model&&__cc.reasoningEffort===@current)'
                 '?@current:(0,@helper.MD)(@current,@levels);')],
        [ui('@choices=(0,@picker.uR)(@list,@model);'),
         ui('@choices=(0,@picker.uR)(@list,@model),'
            'astraPersistent=@model==="gpt-6.3-astra"&&!@home&&!@special&&!@agent?.isAeon&&!@disabled'
            '&&@allowed.has("persistent")&&(0,@check.eE)("persistent")'
            '&&@meta?.supportedReasoningEfforts?.find(x=>x.reasoningEffort==="persistent");'
            'if(astraPersistent&&!@choices.some(@isPersistent))'
            '@choices=[...@choices,astraPersistent];')],
        [ui('@ticks=@filtered.filter(@row=>@row.model===@model).map(@map));let @fallback='),
         ui('@ticks=@filtered.filter(@row=>@row.model===@model).map(@map));'
            'if(astraPersistent&&@mode==="model"&&@ticks.length&&'
            '@ticks.every(__cc=>__cc.model===@model&&!@isPersistent(__cc)))'
            '@ticks=[...@ticks,{id:@model+":persistent",model:@model,modelLabel:@ticks[0].modelLabel,'
            'reasoningEffort:"persistent",powerSettingIndex:@ticks.length}];let @fallback=')],
        [ui('@valid=(0,@check.eE)(@active)&&"persistent"!==@active,'),
         ui('@valid=(0,@check.eE)(@active)&&("persistent"!==@active||!!astraPersistent),')],
        [ui('@select(@target,@level,@target===@model?void 0:{persistAsDefault:!0})'),
         ui('@select(@target,@level,@target===@model?(astraPersistent&&@thread?'
            '{persistAsDefault:!1}:void 0):{persistAsDefault:!0})')],
    ]


def slider_edits(source):
    slider = bindings(source,
        'function @filter(@item){let{reasoningEffort:@effort}=@item;return"persistent"!==@effort}',
        ',@options=@all.filter(@filter),@steps=null==@last?@options:[...@options,@last],')
    return [[slider('@options=@all.filter(@filter),@steps=null==@last?'),
             slider('@options=@all.filter(__cc=>@filter(__cc)||__cc.model==="gpt-6.3-astra"),@steps=null==@last?')]]


def entries(node, prefix=""):
    for name, item in node["files"].items():
        if "files" in item:
            yield from entries(item, prefix+name+"/")
        elif "offset" in item:
            yield prefix+name, item


def parse(raw):
    n, header, payload, length = struct.unpack_from("<IIII", raw)
    require(n == 4 and header == payload+4 and 4 <= payload-length <= 7
            and header < len(raw)-8 and length <= 32 << 20, "unsupported archive header")
    tree = json.loads(raw[16:16+length])
    require(encode(tree) == raw[:8+header], "archive format changed")
    return tree, 8+header


def encode(tree):
    data = json.dumps(tree, separators=(",", ":"), ensure_ascii=False).encode()
    pad = bytes(-len(data) % 4)
    size = len(data) + len(pad) + 4
    return struct.pack("<IIII", 4, size+4, size, len(data)) + data + pad


def bounds(item, base, length):
    start = base + int(item["offset"])
    end = start + item["size"]
    require(base <= start <= end <= length, "invalid asset range")
    return start, end


def locate(raw):
    tree, base = parse(raw)
    found = {}
    for name, item in entries(tree):
        if not name.startswith("webview/assets/") or not name.endswith(".js"):
            continue
        start, end = bounds(item, base, len(raw))
        for anchor, rule in ((COMPOSER, composer_edits), (SLIDER, slider_edits)):
            if raw.find(anchor, start, end) == -1:
                continue
            require(rule not in found and end-start <= 4 << 20, "ambiguous or oversized selector")
            found[rule] = name, raw[start:end].decode()
    require(len(found) == 2, "legacy selectors not identified")
    edits = {}
    for rule, (name, source) in found.items():
        edits.setdefault(name, []).extend(rule(source))
    return edits


def render(raw, edits, reverse, node):
    """Keep non-target bytes intact, including shared entries and padding."""
    tree, base = parse(raw)
    files = dict(entries(tree))
    changes = []
    for name, instructions in edits.items():
        entry = files[name]
        start, end = bounds(entry, base, len(raw))
        data = raw[start:end]
        info = entry["integrity"]
        checksum = sha256(data).hexdigest()
        require(info["algorithm"] == "SHA256" and info["hash"] == checksum
                and info["blocks"] == [checksum], "asset integrity mismatch")
        for old, new in instructions:
            before, after = (new, old) if reverse else (old, new)
            require(data.count(before.encode()) == 1, "edit target not unique")
            data = data.replace(before.encode(), after.encode())
        require(len(data) <= info["blockSize"], "block size changed")
        # Parse only. Never run renderer code or load the user's Node config.
        subprocess.run([node, "--input-type=module", "--check"], input=data, check=True,
                       cwd="/", env={"PATH": "/usr/bin:/bin"}, stderr=subprocess.DEVNULL,
                       timeout=15, **({"user": "nobody", "group": "nogroup", "extra_groups": []}
                                      if os.geteuid() == 0 else {}))
        digest = sha256(data).hexdigest()
        info.update(hash=digest, blocks=[digest])
        changes.append((start, end, data, name))
    changes.sort()
    for name, item in files.items():
        start, end = bounds(item, base, len(raw))
        delta = 0
        for left, right, data, target in changes:
            require(name == target or start >= right or end <= left, "overlapping assets")
            if start >= right:
                delta += len(data)-(right-left)
        item["offset"] = str(start-base+delta)
    for _, _, data, name in changes:
        files[name]["size"] = len(data)
    yield encode(tree)
    cursor = base
    for left, right, data, _ in changes:
        yield from slices(raw, cursor, left)
        yield data
        cursor = right
    yield from slices(raw, cursor, len(raw))


def slices(raw, start, end):
    for offset in range(start, end, 1 << 20):
        yield raw[offset:min(end, offset+(1 << 20))]


def digest_file(path):
    with path.open("rb") as reader:
        return file_digest(reader, "sha256").hexdigest()


def store(path, value):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        temp = Path(tmp.name)
        try:
            tmp.write((json.dumps(value, sort_keys=True)+"\n").encode())
            os.fchmod(tmp.fileno(), 0o644)
            os.fsync(tmp.fileno())
            tmp.close()
            os.replace(temp, path)
        finally:
            temp.unlink(missing_ok=True)


def replace(archive, node, edits, before, receipt, restore=False):
    # A receipt contains just the exact changed fragments and both digests.
    # Save it before the rename so an interrupted installation is recoverable.
    with tempfile.NamedTemporaryFile(dir=archive.parent, delete=False) as out:
        temp = Path(out.name)
        try:
            with archive.open("rb") as reader, mmap.mmap(reader.fileno(), 0, access=mmap.ACCESS_READ) as raw:
                for chunk in render(raw, edits, restore, node):
                    out.write(chunk)
            os.fchmod(out.fileno(), archive.stat().st_mode & 0o777)
            os.fsync(out.fileno())
            out.close()
            with temp.open("rb") as reader, mmap.mmap(reader.fileno(), 0, access=mmap.ACCESS_READ) as raw:
                after = sha256(raw).hexdigest()
                inverse = sha256()
                for chunk in render(raw, edits, not restore, node):
                    inverse.update(chunk)
            require(inverse.hexdigest() == before and digest_file(archive) == before,
                    "resource changed or round trip failed")
            if restore:
                require(after == json.loads(receipt.read_text())["before"], "restore mismatch")
            else:
                store(receipt, {"before": before, "after": after, "edits": edits})
            os.replace(temp, archive)
            return after
        finally:
            temp.unlink(missing_ok=True)


def sync(archive, state, action):
    receipt = state/"changes.json"
    enabled = state/"enabled"
    if action == "enable":
        enabled.touch()
    elif action == "disable":
        enabled.unlink(missing_ok=True)
    if not archive.is_file():
        return "absent", None
    node = archive.with_name("node")
    for path in (archive, node):
        require(path.is_file() and path.resolve() == path and path.stat().st_uid == os.geteuid()
                and path.stat().st_mode & 0o022 == 0, "unexpected resource owner, link or permissions")
    current = digest_file(archive)
    # /usr/lib is vendor-managed. If another version replaced the archive,
    # never apply undo information from a different version.
    record = json.loads(receipt.read_text()) if receipt.exists() else {}
    own_patch = current == record.get("after")
    if action in ("remove", "disable"):
        if own_patch:
            current = replace(archive, node, record["edits"], current, receipt, restore=True)
        receipt.unlink(missing_ok=True)
        return ("restored" if own_patch else "unchanged"), current
    if not enabled.exists():
        return "disabled", current
    if own_patch:
        return "adapted", current
    if current == MANUAL:
        return "preexisting", current
    with archive.open("rb") as reader, mmap.mmap(reader.fileno(), 0, access=mmap.ACCESS_READ) as raw:
        edits = locate(raw)
    return "adapted", replace(archive, node, edits, current, receipt)


def run(root, action):
    archive = root / RESOURCE.relative_to("/")
    state = root / STATE.relative_to("/")
    state.mkdir(mode=0o755, parents=True, exist_ok=True)
    require(state.resolve() == state and state.stat().st_uid == os.geteuid()
            and not (state.stat().st_mode & 0o022), "invalid package state directory")
    import fcntl
    with (state/"lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            result, digest = sync(archive, state, action)
            status = {"result": result, "sha256": digest}
        except (Unsupported, OSError, ValueError, KeyError, TypeError, struct.error,
                subprocess.SubprocessError) as exc:
            status = {"result": "skipped", "reason": str(exc) if isinstance(exc, Unsupported)
                      else type(exc).__name__}
        status["enabled"] = (state/"enabled").exists()
        store(state/"status.json", status)
        return status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", nargs="?", default="status",
                        choices=("status", "enable", "disable", "sync", "remove"))
    args = parser.parse_args()
    root = Path(os.environ.get("DPKG_ROOT") or "/")
    if args.action == "status":
        print((root/STATE.relative_to("/")/"status.json").read_text().strip())
        return
    if os.geteuid() == 0:
        require(root == Path("/"), "foreign roots require offline configuration")
    else:
        require(root.is_absolute() and root != Path("/") and root.stat().st_uid == os.geteuid(),
                "installation requires administrator privileges")
    result = run(root, args.action)
    print("CC Switch AI Lab:", json.dumps(result, sort_keys=True))
    if result["result"] == "skipped":
        sys.exit(2)


if __name__ == "__main__":
    main()
