#!/usr/bin/env python3
"""Decode a PS Vita crash dump (ux0:data/psp2core-*.psp2dmp) against slot's
unstripped ELF: which thread stopped and why, its registers, and the
functions behind PC, LR and the return addresses found on its stack.

    python3 vita.py get ux0:data/psp2core-....psp2dmp crash.psp2dmp
    python3 crashdump.py crash.psp2dmp build/vita/slot

Needs pyelftools (pip install pyelftools) and arm-vita-eabi-addr2line on
PATH. The note layout follows xyzz/vita-parse-core.
"""
import gzip
import struct
import subprocess
import sys

from elftools.elf.elffile import ELFFile

STOP_REASONS = {
    0x30002: "undefined instruction",
    0x30003: "prefetch abort",
    0x30004: "data abort",
}


def u16(b, o):
    return struct.unpack_from("<H", b, o)[0]


def u32(b, o):
    return struct.unpack_from("<I", b, o)[0]


def cstr(b, o):
    return b[o:b.index(b"\0", o)].decode(errors="replace")


def read_core(path):
    core = ELFFile(gzip.open(path, "rb"))
    notes, memory = {}, []
    for seg in core.iter_segments():
        if seg.header.p_type == "PT_NOTE":
            for note in seg.iter_notes():
                notes[note["n_name"]] = note["n_desc"]
        elif seg.header.p_type == "PT_LOAD":
            memory.append((seg.header.p_vaddr, seg.data()))
    return notes, memory


def modules(notes):
    out, d, off = [], notes["MODULE_INFO"], 8
    for _ in range(u32(d, 4)):
        head = d[off:off + 0x50]
        off += 0x50
        segs = []
        for i in range(u32(head, 0x4C)):
            s = d[off + 0x14 * i: off + 0x14 * (i + 1)]
            segs.append((i + 1, u32(s, 8), u32(s, 12)))
        off += len(segs) * 0x14 + 0x10
        out.append((cstr(head, 0x24), segs))
    return out


def threads(notes):
    out, d, off = {}, notes["THREAD_INFO"], 8
    for _ in range(u32(d, 4)):
        size = u32(d, off)
        t = d[off:off + size]
        out[u32(t, 4)] = {"name": cstr(t, 8), "stop": u32(t, 0x74), "status": u16(t, 0x30)}
        off += size
    d, off = notes["THREAD_REG_INFO"], 8
    for _ in range(u32(d, 4)):
        size = u32(d, off)
        r = d[off:off + size]
        if u32(r, 4) in out:
            out[u32(r, 4)]["gpr"] = [u32(r, 8 + 4 * i) for i in range(16)]
        off += size
    return out


def main(dump, elf_path):
    notes, memory = read_core(dump)
    mods = modules(notes)
    elf = ELFFile(open(elf_path, "rb"))
    text_base = min(s.header.p_vaddr for s in elf.iter_segments() if s.header.p_type == "PT_LOAD")

    def locate(addr):
        for name, segs in mods:
            for num, start, size in segs:
                if start <= addr < start + size:
                    return name, num, addr - start
        return None

    def ours(loc):
        return loc is not None and loc[1] == 1 and not loc[0].startswith("Sce")

    def symbols(offsets):
        if not offsets:
            return []
        lines = subprocess.run(
            ["arm-vita-eabi-addr2line", "-f", "-C", "-e", elf_path]
            + [hex(text_base + o) for o in offsets],
            capture_output=True, text=True, check=True).stdout.splitlines()
        return [f"{lines[i]}  {lines[i + 1].rsplit('/', 1)[-1]}" for i in range(0, len(lines) - 1, 2)]

    def read(addr, size):
        for va, data in memory:
            if va <= addr < va + len(data):
                return data[addr - va: addr - va + size]
        return b""

    print("modules:", ", ".join(name for name, _ in mods))
    for tid, t in threads(notes).items():
        if not t["stop"]:
            continue
        g = t.get("gpr", [0] * 16)
        reason = STOP_REASONS.get(t["stop"], "")
        print(f"\nthread '{t['name']}' 0x{tid:x}: stop 0x{t['stop']:x} {reason}")
        print("  " + " ".join(f"r{i}={g[i]:08x}" for i in range(13)))
        print(f"  sp={g[13]:08x} lr={g[14]:08x} pc={g[15]:08x}")
        for label, addr in (("pc", g[15]), ("lr", g[14])):
            loc = locate(addr & ~1)
            where = symbols([loc[2]])[0] if ours(loc) else loc
            print(f"  {label}: {where}")
        stack = read(g[13], 0x2000)
        callers = []
        for i in range(0, len(stack) - 3, 4):
            loc = locate(u32(stack, i) & ~1)
            if ours(loc) and loc[2] not in callers:
                callers.append(loc[2])
        if callers:
            print("  return addresses on the stack, innermost first:")
            for line in symbols(callers[:40]):
                print("    " + line)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
