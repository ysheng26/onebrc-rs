package main

import (
	"bytes"
	"fmt"
	"math"
	"os"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"sync"
	"syscall"
)

const outputPath = "./expected_go.txt" // not expected.txt, so the reference output is not overwritten

type Stat struct {
	min, max, sum float64
	count         int64
}

func main() {
	inputPath := "./measurements.txt"
	if len(os.Args) > 1 {
		inputPath = os.Args[1]
	}

	f, err := os.Open(inputPath)
	if err != nil {
		panic(err)
	}
	defer f.Close()

	fi, err := f.Stat()
	if err != nil {
		panic(err)
	}
	size := int(fi.Size())
	if size == 0 {
		return
	}

	data, err := syscall.Mmap(int(f.Fd()), 0, size, syscall.PROT_READ, syscall.MAP_SHARED)
	if err != nil {
		panic(err)
	}
	defer syscall.Munmap(data)

	// More chunks than cores: the Go scheduler hands the next goroutine to
	// whichever thread is free, which evens out the load.
	n := runtime.NumCPU() * 8
	chunks := chunkBy(n, data)

	// One slot per chunk: each goroutine writes only its own slot, and
	// wg.Wait() guarantees the writes are visible afterwards.
	results := make([]map[string]*Stat, len(chunks))
	var wg sync.WaitGroup
	for idx, c := range chunks {
		wg.Add(1)
		go func(idx int, chunk []byte) {
			defer wg.Done()
			results[idx] = handleChunk(chunk)
		}(idx, data[c[0]:c[1]])
	}
	wg.Wait()

	merged := make(map[string]*Stat)
	for _, partial := range results {
		merge(merged, partial)
	}

	if err := writeOutput(merged); err != nil {
		panic(err)
	}
}

// chunkBy cuts data into at most about n line-aligned chunks: make a rough
// cut, search forward for the next '\n', and end the chunk just after it.
func chunkBy(n int, data []byte) [][2]int {
	var res [][2]int
	rough := len(data) / n
	i := 0
	for i < len(data) {
		cut := min(i+rough, len(data))
		r := bytes.IndexByte(data[cut:], '\n')
		if r < 0 {
			res = append(res, [2]int{i, len(data)})
			break
		}
		j := cut + r + 1
		res = append(res, [2]int{i, j})
		i = j
	}
	return res
}

func handleChunk(data []byte) map[string]*Stat {
	m := make(map[string]*Stat, 1024)
	pos := 0
	for pos < len(data) {
		var line []byte
		rel := bytes.IndexByte(data[pos:], '\n')
		if rel < 0 { // last line without a trailing newline
			line = data[pos:]
			pos = len(data)
		} else {
			line = data[pos : pos+rel]
			pos += rel + 1
		}

		semi := bytes.IndexByte(line, ';')
		if semi < 0 {
			continue
		}
		city := line[:semi]
		t, err := strconv.ParseFloat(string(line[semi+1:]), 64)
		if err != nil {
			panic(err)
		}

		// m[string(city)] as a lookup does not allocate; the insert does,
		// but only once per station per chunk.
		// k := string(city)
		if s, ok := m[string(city)]; ok {
			if t < s.min {
				s.min = t
			}
			if t > s.max {
				s.max = t
			}
			s.sum += t
			s.count++
		} else {
			// this lets k escape
			// m[k] = &Stat{min: t, max: t, sum: t, count: 1}
			m[string(city)] = &Stat{min: t, max: t, sum: t, count: 1}
		}
	}
	return m
}

func merge(dst, src map[string]*Stat) {
	for k, v := range src {
		if d, ok := dst[k]; ok {
			if v.min < d.min {
				d.min = v.min
			}
			if v.max > d.max {
				d.max = v.max
			}
			d.sum += v.sum
			d.count += v.count
		} else {
			dst[k] = v
		}
	}
}

// Format: {Abha=-23.0/18.0/59.2, Abidjan=-16.2/26.0/67.3, ...}
func writeOutput(m map[string]*Stat) error {
	keys := make([]string, 0, len(m))
	for k := range m {
		keys = append(keys, k)
	}
	sort.Strings(keys) // byte order, same as the Rust version

	parts := make([]string, 0, len(keys))
	for _, k := range keys {
		s := m[k]
		avg := s.sum / float64(s.count)
		avg = math.Floor(avg*10.0+0.5) / 10.0 // round half up
		parts = append(parts, fmt.Sprintf("%s=%.1f/%.1f/%.1f", k, s.min, avg, s.max))
	}
	out := "{" + strings.Join(parts, ", ") + "}"
	return os.WriteFile(outputPath, []byte(out), 0o644)
}
