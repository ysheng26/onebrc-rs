import math
import mmap
import os
import sys
from concurrent.futures import ProcessPoolExecutor

OUTPUT_PATH = "./expected_py.txt"  # not expected.txt, so the reference output is not overwritten
CHUNK_BYTES = int(os.environ.get("CHUNK_BYTES", 32 * 1024 * 1024))


def chunk_by(mm, size, chunk_bytes):
    """Rough cut, search forward for the next newline, end the chunk after it."""
    res = []
    i = 0
    while i < size:
        cut = min(i + chunk_bytes, size)
        r = mm.find(b"\n", cut)  # absolute index of the next newline, or -1
        if r < 0:
            res.append((i, size))
            break
        res.append((i, r + 1))
        i = r + 1
    return res


def handle_chunk(args):
    """Runs in a worker process: map the file, process one chunk, return a dict."""
    path, start, end = args
    stats = {}  # city (bytes) -> [min, max, sum, count]
    with open(path, "rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as mm:
        data = mm[start:end]  # copies just this chunk's bytes
    for line in data.split(b"\n"):
        city, sep, temp = line.partition(b";")
        if not sep:  # empty line (end of chunk) or malformed row
            continue
        t = float(temp)
        s = stats.get(city)
        if s is None:
            stats[city] = [t, t, t, 1]
        else:
            if t < s[0]:
                s[0] = t
            if t > s[1]:
                s[1] = t
            s[2] += t
            s[3] += 1
    return stats


def merge(dst, src):
    for city, v in src.items():
        d = dst.get(city)
        if d is None:
            dst[city] = v
        else:
            if v[0] < d[0]:
                d[0] = v[0]
            if v[1] > d[1]:
                d[1] = v[1]
            d[2] += v[2]
            d[3] += v[3]


def write_output(stats):
    parts = []
    for city in sorted(stats):  # bytes sort in byte order, same as the other versions
        mn, mx, total, count = stats[city]
        avg = math.floor(total / count * 10.0 + 0.5) / 10.0  # round half up
        parts.append(f"{city.decode('utf-8')}={mn:.1f}/{avg:.1f}/{mx:.1f}")
    with open(OUTPUT_PATH, "w", encoding="utf-8") as out:
        out.write("{" + ", ".join(parts) + "}")


def main(path):
    size = os.path.getsize(path)
    if size == 0:
        return
    with open(path, "rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as mm:
        chunks = chunk_by(mm, size, CHUNK_BYTES)

    merged = {}
    # Threads would not help: the GIL lets only one run Python code at a time.
    # Processes get real parallelism; each opens its own read-only mapping,
    # and the OS page cache is shared between them.
    with ProcessPoolExecutor(max_workers=os.cpu_count()) as pool:
        tasks = [(path, s, e) for s, e in chunks]
        for partial in pool.map(handle_chunk, tasks):
            merge(merged, partial)

    write_output(merged)


if __name__ == "__main__":  # required: macOS starts workers with "spawn"
    main(sys.argv[1] if len(sys.argv) > 1 else "measurements.txt")
