use std::env;
use std::fs::File;
use std::io::{self, BufRead};
use std::process;

/// A small clone of the Unix `wc` utility. Reads the file at the supplied path
/// and prints the number of lines, words, and bytes it contains.
fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("Too few arguments.");
        process::exit(1);
    }
    let filename = &args[1];

    let file = match File::open(filename) {
        Ok(f) => f,
        Err(err) => {
            eprintln!("Could not open {}: {}", filename, err);
            process::exit(1);
        }
    };

    let mut num_lines: usize = 0;
    let mut num_words: usize = 0;
    let mut num_bytes: usize = 0;

    let reader = io::BufReader::new(file);
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(err) => {
                eprintln!("Error reading {}: {}", filename, err);
                process::exit(1);
            }
        };
        num_lines += 1;
        // split_whitespace collapses runs of whitespace, matching `wc`'s word count.
        num_words += line.split_whitespace().count();
        // Add back the newline byte that `lines()` strips, so byte counts match `wc -c`
        // for newline-terminated files.
        num_bytes += line.len() + 1;
    }

    println!("{:>8}{:>8}{:>8} {}", num_lines, num_words, num_bytes, filename);
}
