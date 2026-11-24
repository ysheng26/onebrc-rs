use memchr::memchr;
use memmap2::Mmap;
use std::{collections::HashMap, fs::File, io::Write};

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = File::open(INPUT_PATH)?;
    // let mut reader = BufReader::new(file);
    // let mut hashmap = HashMap::<String, Stat>::new();
    // let mut line = String::new();
    // loop {
    //     let count = reader.read_line(&mut line)?;
    //     if count == 0 {
    //         break;
    //     }
    //     let row = parse_row(&line)?;
    //     update_hashmap(&mut hashmap, row);
    //     line.clear();
    // }
    // write_output(hashmap)?;
    // Ok(())

    let mmap = unsafe { Mmap::map(&file)? };
    let mut hashmap = HashMap::<&[u8], Stat>::new();

    let mut prev_pos = 0;
    loop {
        let lineend_rel = memchr(b'\n', &mmap[prev_pos..]);
        match lineend_rel {
            Some(lineend_rel) => {
                let line_start = prev_pos;
                let line_end = prev_pos + lineend_rel;
                let line = &mmap[line_start..line_end];
                if let Some(semi_rel) = memchr(b';', line) {
                    let city = &line[..semi_rel];
                    let temp = std::str::from_utf8(&line[semi_rel + 1..])?;
                    let temp = temp.parse::<f64>()?;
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
    // let s = std::str::from_utf8(&mmap[..100])?;
    // println!("{}", s);

    write_output(hashmap)?;
    Ok(())
}

// - Format: `{Abha=-23.0/18.0/59.2, Abidjan=-16.2/26.0/67.3, ...}`
fn write_output(hashmap: HashMap<&[u8], Stat>) -> Result<(), Box<dyn std::error::Error>> {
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
