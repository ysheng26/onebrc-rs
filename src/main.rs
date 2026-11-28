use memchr::memchr;
use memmap2::Mmap;
use std::error::Error;
use std::{collections::HashMap, fs::File, io::Write, thread};

#[derive(Debug)]
struct Row<'a> {
    city: &'a [u8],
    temp: f64,
}

#[derive(Debug)]
struct Stat {
    min: f64,
    max: f64,
    sum: f64,
    count: i64,
}

// const INPUT_PATH: &str = "./measurements5.txt";
// const OUTPUT_PATH: &str = "./expected5.txt";
const INPUT_PATH: &str = "./measurements.txt";
const OUTPUT_PATH: &str = "./expected.txt";

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let file = File::open(INPUT_PATH)?;

    let mmap = unsafe { Mmap::map(&file)? };
    let mut hashmap = HashMap::<&[u8], Stat>::new();

    let n = std::thread::available_parallelism()?;
    let chunk_indicies = chunk_by(n, &mmap);

    let results = thread::scope(|s| {
        let mut handles = Vec::new();
        for p in chunk_indicies {
            let data = &mmap[p.0..p.1];
            let x = s.spawn(|| handle_chunk(data));
            handles.push(x);
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("thread panic"))
            .collect::<Vec<_>>()
    });

    for partial in results {
        let partial = partial?;
        merge(&mut hashmap, partial);
    }

    write_output(hashmap)?;
    Ok(())
}

fn merge<'a>(hashmap: &mut HashMap<&'a [u8], Stat>, partial: HashMap<&'a [u8], Stat>) {
    for (key, value) in partial {
        if let Some(x) = hashmap.get_mut(key) {
            x.min = f64::min(x.min, value.min);
            x.max = f64::max(x.max, value.max);
            x.sum += value.sum;
            x.count += value.count;
        } else {
            hashmap.insert(key, value);
        }
    }
}

fn chunk_by(n: std::num::NonZero<usize>, data: &[u8]) -> Vec<(usize, usize)> {
    // b"ab;1\nc;22\n"

    let mut i = 0;
    let rough_chunk_size = data.len() / n;
    let mut res = Vec::<(usize, usize)>::new();

    while i < data.len() {
        let rought_cut = std::cmp::min(i + rough_chunk_size, data.len());

        if let Some(r) = memchr(b'\n', &data[rought_cut..]) {
            let j = rought_cut + r + 1;
            res.push((i, j));
            i = j;
        } else {
            res.push((i, data.len()));
            break;
        }
    }

    res
}

fn handle_chunk(data: &[u8]) -> Result<HashMap<&[u8], Stat>, Box<dyn Error + Send + Sync>> {
    let mut prev_pos = 0;
    let mut hashmap = HashMap::<&[u8], Stat>::new();
    loop {
        let lineend_rel = memchr(b'\n', &data[prev_pos..]);
        match lineend_rel {
            Some(lineend_rel) => {
                let line_start = prev_pos;
                let line_end = prev_pos + lineend_rel;
                let line = &data[line_start..line_end];
                if let Some(semi_rel) = memchr(b';', line) {
                    let city = &line[..semi_rel];
                    let temp = std::str::from_utf8(&line[semi_rel + 1..])?;
                    let temp = temp.parse::<f64>().map_err(|e| format!("{e}: {temp:?}"))?;
                    // println!("{}, {}", city, temp);
                    let row = Row { city, temp };
                    update_hashmap(&mut hashmap, row);
                }
                prev_pos += lineend_rel;
                prev_pos += 1;
            }
            None => break,
        }
    }

    Ok(hashmap)
}

// - Format: `{Abha=-23.0/18.0/59.2, Abidjan=-16.2/26.0/67.3, ...}`
fn write_output(hashmap: HashMap<&[u8], Stat>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut f = File::create(OUTPUT_PATH)?;

    let mut city_list: Vec<_> = hashmap.keys().collect();
    city_list.sort();

    let mut output: Vec<String> = Vec::new();

    // for (i, (city, stat)) in hashmap.iter().enumerate() {
    for city in city_list.iter() {
        let stat = hashmap.get(*city).ok_or("missing city")?;
        let min = stat.min;
        let max = stat.max;
        let avg = stat.sum / (stat.count as f64);
        let avg = (avg * 10.0 + 0.5).floor() / 10.0;

        // why was city &&&[u8]
        let city = std::str::from_utf8(city)?;
        let s = format!("{city}={min:.1}/{avg:.1}/{max:.1}");
        output.push(s);
    }
    let s = format!("{{{}}}", output.join(", "));
    f.write_all(s.as_bytes())?;
    Ok(())
}

fn update_hashmap<'a>(hashmap: &mut HashMap<&'a [u8], Stat>, row: Row<'a>) {
    if let Some(x) = hashmap.get_mut(row.city) {
        x.min = f64::min(x.min, row.temp);
        x.max = f64::max(x.max, row.temp);
        x.sum += row.temp;
        x.count += 1;
    } else {
        hashmap.insert(
            row.city,
            Stat {
                min: row.temp,
                max: row.temp,
                sum: row.temp,
                count: 1,
            },
        );
    }
}

// fn parse_row(line: &str) -> Result<Row<'_>, Box<dyn std::error::Error>> {
//     // asdf;1234
//     // let xs: Vec<&str> = line.split(';').collect();
//     let line = line.trim_end();
//     let (city, temp) = line.split_once(';').ok_or("malform data")?;
//     let temp = temp.parse::<f64>()?;

//     Ok(Row { city, temp })
// }

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZero;

    #[test]
    fn two_lines_four_chunks() {
        let data = b"ab;1\nc;22\n";
        let chunks = chunk_by(NonZero::new(4).unwrap(), data);
        assert_eq!(chunks, vec![(0, 5), (5, 10)]);
    }
}
