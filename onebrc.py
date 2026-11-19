import math
import sys

OUTPUT_PATH = "./expected-py.txt"


def main(path):
    stats = {}  # city -> [min, max, sum, count]
    with open(path, encoding="utf-8") as f:
        for line in f:
            city, _, temp = line.partition(";")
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

    parts = []
    for city in sorted(stats):
        mn, mx, total, count = stats[city]
        avg = math.floor(total / count * 10.0 + 0.5) / 10.0  # round half up
        parts.append(f"{city}={mn:.1f}/{avg:.1f}/{mx:.1f}")
    with open(OUTPUT_PATH, "w", encoding="utf-8") as out:
        out.write("{" + ", ".join(parts) + "}")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "measurements.txt")
