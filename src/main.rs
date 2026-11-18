use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Write},
};

#[derive(Debug)]
struct Row {
    city: String,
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
    // let file = File::open("./measurements.txt")?;
    let file = File::open(INPUT_PATH)?;
    let reader = BufReader::new(file);
    let mut hashmap = HashMap::<String, Stat>::new();
    for line in reader.lines() {
        let line = line?;
        let row = parse_row(line)?;
        update_hashmap(&mut hashmap, row);
        // println!("{:?}", hashmap);
    }
    write_output(hashmap)?;
    Ok(())
}

// - Format: `{Abha=-23.0/18.0/59.2, Abidjan=-16.2/26.0/67.3, ...}`
fn write_output(hashmap: HashMap<String, Stat>) -> Result<(), Box<dyn std::error::Error>> {
    let mut f = File::create(OUTPUT_PATH)?;
    f.write(b"{")?;

    let mut city_list: Vec<_> = hashmap.keys().collect();
    city_list.sort();

    let mut output: Vec<String> = Vec::new();

    // for (i, (city, stat)) in hashmap.iter().enumerate() {
    for (_, city) in city_list.iter().enumerate() {
        let stat = hashmap.get(*city).ok_or("missing city")?;
        let min = stat.min;
        let max = stat.max;
        let avg = stat.sum / (stat.count as f64);
        let avg = (avg * 10.0 + 0.5).floor() / 10.0;
        let s = format!("{city}={min:.1}/{max:.1}/{avg:.1}");
        output.push(s);
    }
    let s = output.join(", ");
    f.write_all(s.as_bytes())?;
    f.write(b"}")?;
    Ok(())
}

fn update_hashmap(hashmap: &mut HashMap<String, Stat>, row: Row) {
    // match city_list.binary_search(&row.city) {
    //     Ok(_) => {}
    //     Err(pos) => {
    //         city_list.insert(pos, row.city.clone());
    //     }
    // }

    let x = hashmap.entry(row.city).or_insert(Stat {
        min: row.temp,
        max: row.temp,
        sum: 0.0,
        count: 0,
    });
    x.min = f64::min(x.min, row.temp);
    x.max = f64::max(x.max, row.temp);
    x.sum += row.temp;
    x.count += 1;
}

fn parse_row(line: String) -> Result<Row, Box<dyn std::error::Error>> {
    // asdf;1234
    let xs: Vec<&str> = line.split(';').collect();
    let city = xs.get(0).ok_or("missing city")?.to_string();
    let temp = xs.get(1).ok_or("missing temp")?.parse::<f64>()?;

    Ok(Row { city, temp })
}
