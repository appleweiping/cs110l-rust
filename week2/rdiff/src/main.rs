use grid::Grid; // For lcs()
use std::env;
use std::fs::File; // For read_file_lines()
use std::io::{self, BufRead}; // For read_file_lines()
use std::process;

pub mod grid;

/// Reads the file at the supplied path, and returns a vector of strings (one per line, with the
/// trailing newline stripped).
fn read_file_lines(filename: &String) -> Result<Vec<String>, io::Error> {
    let file = File::open(filename)?;
    let mut lines = Vec::new();
    for line in io::BufReader::new(file).lines() {
        lines.push(line?);
    }
    Ok(lines)
}

/// Computes the longest-common-subsequence dynamic-programming table for `seq1` and `seq2`.
///
/// `table[i][j]` holds the length of the LCS of the first `i` elements of `seq1` and the first `j`
/// elements of `seq2`. The table has `seq1.len()+1` rows and `seq2.len()+1` cols; row/col 0 are the
/// base cases (LCS with an empty sequence is 0).
fn lcs(seq1: &Vec<String>, seq2: &Vec<String>) -> Grid {
    let n = seq1.len();
    let m = seq2.len();
    let mut table = Grid::new(n + 1, m + 1);
    // Row 0 and column 0 are already zero-initialized by Grid::new.
    for i in 0..n {
        for j in 0..m {
            if seq1[i] == seq2[j] {
                table.set(i + 1, j + 1, table.get(i, j).unwrap() + 1).unwrap();
            } else {
                let up = table.get(i, j + 1).unwrap();
                let left = table.get(i + 1, j).unwrap();
                table.set(i + 1, j + 1, up.max(left)).unwrap();
            }
        }
    }
    table
}

/// Recursively walks the LCS table to print a diff of `lines1` vs `lines2`, in the style of the
/// Unix `diff` command: lines only in the first file are prefixed with "<", lines only in the
/// second with ">", and common lines with a leading space.
fn print_diff(lcs_table: &Grid, lines1: &Vec<String>, lines2: &Vec<String>, i: usize, j: usize) {
    if i > 0 && j > 0 && lines1[i - 1] == lines2[j - 1] {
        print_diff(lcs_table, lines1, lines2, i - 1, j - 1);
        println!("  {}", lines1[i - 1]);
    } else if j > 0
        && (i == 0 || lcs_table.get(i, j - 1).unwrap() >= lcs_table.get(i - 1, j).unwrap())
    {
        print_diff(lcs_table, lines1, lines2, i, j - 1);
        println!("> {}", lines2[j - 1]);
    } else if i > 0
        && (j == 0 || lcs_table.get(i, j - 1).unwrap() < lcs_table.get(i - 1, j).unwrap())
    {
        print_diff(lcs_table, lines1, lines2, i - 1, j);
        println!("< {}", lines1[i - 1]);
    }
    // Base case: i == 0 && j == 0 -> nothing to print.
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        println!("Too few arguments.");
        process::exit(1);
    }
    let filename1 = &args[1];
    let filename2 = &args[2];

    let lines1 = read_file_lines(filename1).expect("Unable to read first file");
    let lines2 = read_file_lines(filename2).expect("Unable to read second file");

    let lcs_table = lcs(&lines1, &lines2);
    print_diff(&lcs_table, &lines1, &lines2, lines1.len(), lines2.len());
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_read_file_lines() {
        let lines_result = read_file_lines(&String::from("handout-a.txt"));
        assert!(lines_result.is_ok());
        let lines = lines_result.unwrap();
        assert_eq!(lines.len(), 8);
        assert_eq!(
            lines[0],
            "This week's exercises will continue easing you into Rust and will feature some"
        );
    }

    #[test]
    fn test_lcs() {
        let mut expected = Grid::new(5, 4);
        expected.set(1, 1, 1).unwrap();
        expected.set(1, 2, 1).unwrap();
        expected.set(1, 3, 1).unwrap();
        expected.set(2, 1, 1).unwrap();
        expected.set(2, 2, 1).unwrap();
        expected.set(2, 3, 2).unwrap();
        expected.set(3, 1, 1).unwrap();
        expected.set(3, 2, 1).unwrap();
        expected.set(3, 3, 2).unwrap();
        expected.set(4, 1, 1).unwrap();
        expected.set(4, 2, 2).unwrap();
        expected.set(4, 3, 2).unwrap();

        println!("Expected:");
        expected.display();
        let result = lcs(
            &"abcd".chars().map(|c| c.to_string()).collect(),
            &"adb".chars().map(|c| c.to_string()).collect(),
        );
        println!("Got:");
        result.display();
        assert_eq!(result.size(), expected.size());
        for row in 0..expected.size().0 {
            for col in 0..expected.size().1 {
                assert_eq!(result.get(row, col), expected.get(row, col));
            }
        }
    }
}
