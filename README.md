# 1BRC in Rust: Requirements and Steps

Goal: solve the 1 Billion Row Challenge in Rust, starting from a slow-but-correct baseline and working up to a zero-copy, memory-mapped, parallel version. Measure what each step buys.

## Requirements

Based on the 1BRC README. Check the repo (`github.com/gunnarmorling/1brc`) for exact wording.

### Input (`measurements.txt`)

- One line per measurement: `<station name>;<temperature>`, e.g. `Hamburg;12.0`
- Station names are UTF-8, 1 to 100 bytes, and contain neither `;` nor a newline
- Up to 10,000 distinct stations (the generator's list has about 400)
- Temperatures range from -99.9 to 99.9, always with exactly one decimal digit
- Full size: 1 billion rows, roughly 14GB (the 10M-row file is about 144MB)

### Output

- A single line on stdout, sorted alphabetically by station name (byte order)
- Format: `{Abha=-23.0/18.0/59.2, Abidjan=-16.2/26.0/67.3, ...}`
- Each station shows `min/mean/max`, rounded to one decimal
- Rounding goes toward positive infinity (round half up). Verify this against the README; it is where float-based versions most often disagree with the reference

### Your own goals (not part of the official rules)

- Every version must match the baseline's output exactly on the 10M file
- Single-threaded zero-copy version first, then chunked and parallel
- Record wall time, throughput (GB/s) and `RssAnon` for every version
- Compare warm and cold page cache
- Always benchmark with `cargo run --release`; debug builds are 10-50x slower

## Setup

Generate data with the repo's Java generator. The full Maven build needs JDK 21, but you only need the one class:

1. From the repo root, compile just the generator into `target/classes`
2. Run it from the repo root: `java -cp target/classes dev.morling.onebrc.CreateMeasurements 10000000`
3. The argument is the row count, not millions
4. Sanity check: `head -n 5 measurements.txt` and `wc -l measurements.txt`
5. Keep `measurements.txt` out of git

Start with 10M rows; generate the full 1B rows later.

## Steps

### 1. Slow baseline

- Buffered line reading, `String` keys, standard `HashMap`
- Parse temperatures as `f64` (not `f32`: running sums lose precision)
- Aggregate min, max, sum, count per station using the `entry` API
- Print in the required format and save the output as `expected_10m.txt`
- Cloning and allocating freely is fine here; correctness is the point

### 2. Memory-map the file

- Map the file read-only and treat it as one `&[u8]`
- Create the mapping in `main` so it outlives everything that borrows from it
- Print the length to confirm it works

### 3. Parse one line from bytes

- Find `;` and `\n` with a fast byte search
- Keep the station name as a byte slice, never a `String`
- Parse the temperature by hand into an integer count of tenths of a degree (optional minus sign, digits, one decimal)
- No floats and no allocation per line

### 4. Aggregate into a map keyed by byte slices

- Map from `&[u8]` (borrowed from the mmap) to a small struct with min, max, sum, count as integers
- Run single-threaded over the whole file
- Benchmark against the baseline and note the gap

### 5. Split the file into chunks

- Pick a chunk count, at least the number of cores, possibly 4x for load balancing
- Rough boundaries at `i * len / N`, then move each forward to just after the next newline
- Each chunk is a disjoint, line-aligned `&[u8]` that can be processed independently

### 6. Run chunks in parallel and merge

- Each worker builds its own local map, with no shared state and no locks
- Merge by combining min of mins, max of maxes, sum of sums, count of counts
- The compiler will make you prove the mmap outlives the workers; this is the key lesson

### 7. Format the output exactly

- Sort stations by name as bytes
- Convert tenths back to one-decimal values, applying the required rounding
- Diff against `expected_10m.txt`

### 8. Profile and optimize

- Find real hotspots with `perf` or `flamegraph`
- Typical wins: custom open-addressing hash table with a cheap hash, skipping UTF-8 validation until printing, SWAR or SIMD delimiter search, tuning chunk count
- Record time, throughput and `RssAnon` after each change

## Why concurrency helps

Once the file is in the page cache, the job is CPU-bound: delimiter scanning, number parsing and hashing dominate. Three properties make it parallelize cleanly:

- Lines are independent, so you can cut anywhere on a newline
- The aggregates (min, max, sum, count) merge in any order
- Nothing is shared during processing; each thread owns a small map (about 400 entries) and you merge once at the end

Expect close to linear speedup on the compute part. The first cold run may be disk-bound.

## Memory measurement note

RSS (Resident Set Size) is the memory a process holds in physical RAM. With mmap, touched file pages count toward it, so scanning a large file can show a big peak even if your code allocates almost nothing. On Linux, `/proc/self/status` splits this into:

- `RssAnon`: heap and stack, which you control
- `RssFile`: mapped file pages

Judge your allocations by `RssAnon`.

## Library suggestions

- `memmap2`: memory mapping
- `memchr`: SIMD-accelerated byte and newline search
- `rayon`: data parallelism (or `std::thread::scope`)
- `hashbrown` or `ahash`/`fxhash`: fast hash maps and hashers
- `criterion`: benchmarks
- `clap`: CLI arguments
- Tools: `perf`, `flamegraph`, `/usr/bin/time -v`

## Concurrency traits to know

- `Send`: a value can be moved to another thread (`Rc` is not; `Arc` is)
- `Sync`: `&T` can be shared across threads (`RefCell` is not; `Mutex` is)
- `'static` bound on `std::thread::spawn`: spawned threads cannot borrow local data
- `std::thread::scope`: scoped threads finish before the scope ends, so they can borrow the mmap
- Closure traits `FnOnce`/`FnMut`/`Fn`: you will see these in error messages

## Next project: 50GB CSV

After 1BRC, extend to a fuller spec:

- Real CSV parsing: quoted fields, embedded newlines, missing trailing newline, malformed rows (count and skip)
- Per-column count, min, max, mean, variance using Welford's algorithm, merged across threads with Chan's formula
- Group-by on a categorical column, approximate percentiles, distinct count
- Peak `RssAnon` under 1GB, with benchmarks against a naive version and a Go version
