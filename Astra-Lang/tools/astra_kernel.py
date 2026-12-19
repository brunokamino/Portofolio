"""Experimental Linux compiler for straight-line integer functions in ASTC 9."""
import argparse
import ctypes
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def integer(x):
    if type(x) is not int or not -(2**63) <= x < 2**63:
        raise ValueError("expected i64")
    return x


def emit(path, name):
    with open(path, "rb") as f:
        data = f.read(8388609)
    if (len(data) > 8388608 or data[:8] != b"ASTC\x09\x00\x00\x00"
            or int.from_bytes(data[8:12], "little") != len(data) - 12):
        raise ValueError("expected ASTC 9")
    program = json.loads(data[12:])
    fn, = [fn for fn in program["functions"] if fn["name"] == name]
    n = integer(fn["arity"])
    if not 1 <= n <= 8 or fn["generator"] or len(fn["code"]) > 512:
        raise ValueError("expected 1..8 inputs, at most 512 instructions")
    if any(t not in (None, "int") for t in fn.get("parameter_types", [])):
        raise ValueError("integer arguments only")
    code = ['#include <stdint.h>', 'int compute(const int64_t *x, int64_t *result) {']
    stack = []
    ops = {"Add": "add", "Sub": "sub", "Mul": "mul"}
    for i, ins in enumerate(fn["code"]):
        op = ins["op"]
        if isinstance(op, dict) and set(op) == {"LoadLocal"}:
            k = integer(op["LoadLocal"])
            if not 0 <= k < n:
                raise ValueError("only parameters can be read")
            stack.append(f"x[{k}]")
        elif isinstance(op, dict) and set(op) == {"Constant"}:
            k = integer(op["Constant"])
            if not 0 <= k < len(program["constants"]):
                raise ValueError("invalid constant")
            v = integer(program["constants"][k]["Int"])
            stack.append("INT64_MIN" if v == -(2**63) else f"((int64_t){v}LL)")
        elif op == "Return" and len(stack) == 1 and i + 1 == len(fn["code"]):
            code.append(f"*result = {stack.pop()}; return 0; }}")
            return n, "\n".join(code)
        elif isinstance(op, str) and (op in ops or op == "Neg"):
            b = stack.pop()
            a = "0" if op == "Neg" else stack.pop()
            operator = ops.get(op, "sub")
            code.append(f"int64_t v{i}; if (__builtin_{operator}_overflow({a}, {b}, &v{i})) return 1;")
            stack.append(f"v{i}")
        else:
            raise ValueError(f"unsupported instruction at {i}: {op!r}")
    raise ValueError("missing return")


def compile_c(code, output, shared):
    cc = shutil.which("cc")
    if not cc or not sys.platform.startswith("linux"):
        raise RuntimeError("requires Linux with GCC or Clang")
    flags = ["-shared", "-fPIC"] if shared else []
    subprocess.run([cc, "-O3", "-std=c11", *flags, "-x", "c", "-", "-o", str(output)],
                   input=code, text=True, check=True, timeout=30)


class Kernel:
    """Compile on first call and reuse the loaded function within this process."""
    def __init__(self, path, name):
        self.n, self.code = emit(path, name)
        self.fn = None

    def __call__(self, *args):
        if len(args) != self.n:
            raise ValueError("wrong arity")
        num = ctypes.c_int64
        inputs = (num * self.n)(*map(integer, args))
        if self.fn is None:
            with tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / "kernel.so"
                compile_c(self.code, path, True)
                self.fn = ctypes.CDLL(str(path)).compute
                self.fn.argtypes = [ctypes.POINTER(num), ctypes.POINTER(num)]
                self.fn.restype = ctypes.c_int
        out = num()
        if self.fn(inputs, ctypes.byref(out)):
            raise OverflowError("integer overflow")
        return out.value

    def build(self, path):
        main = """
#include <stdlib.h>
#include <stdio.h>
#include <inttypes.h>
#include <errno.h>
int main(int argc, char **argv) {
    int64_t x[8], y;
    if (argc != ARITY + 1) return 2;
    for (int i = 0; i < ARITY; ++i) {
        char *end;
        errno = 0;
        x[i] = strtoll(argv[i+1], &end, 10);
        if (errno || end == argv[i+1] || *end) return 2;
    }
    if (compute(x, &y)) return 3;
    printf("%" PRId64 "\\n", y);
    return 0;
}
"""
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp) / "kernel"
            compile_c(self.code + "\n" + main.replace("ARITY", str(self.n)), exe, False)
            with open(path, "xb") as dest:
                dest.write(exe.read_bytes())
            Path(path).chmod(0o755)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("astc")
    parser.add_argument("name")
    parser.add_argument("values", type=int, nargs="*")
    parser.add_argument("--exe", type=Path)
    opts = parser.parse_args()
    kernel = Kernel(opts.astc, opts.name)
    if opts.exe:
        kernel.build(opts.exe)
    else:
        print(kernel(*opts.values))
