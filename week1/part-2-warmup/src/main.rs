/* The following exercises were borrowed from Will Crichton's CS 242 Rust lab. */

use std::collections::HashSet;

fn main() {
    println!("Hi! Try running \"cargo test\" to run tests.");
}

/// Returns a new vector where every element of `v` has had `n` added to it.
/// `v` is consumed by value, so we build and return a fresh Vec.
fn add_n(v: Vec<i32>, n: i32) -> Vec<i32> {
    v.into_iter().map(|x| x + n).collect()
}

/// Adds `n` to every element of `v` in place, mutating the caller's vector.
fn add_n_inplace(v: &mut Vec<i32>, n: i32) {
    for x in v.iter_mut() {
        *x += n;
    }
}

/// Removes duplicate elements from `v`, keeping only the first occurrence of
/// each value and preserving order. Runs in O(n) using a HashSet of seen values.
fn dedup(v: &mut Vec<i32>) {
    let mut seen = HashSet::new();
    let mut write = 0;
    for read in 0..v.len() {
        if seen.insert(v[read]) {
            v[write] = v[read];
            write += 1;
        }
    }
    v.truncate(write);
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_add_n() {
        assert_eq!(add_n(vec![1], 2), vec![3]);
    }

    #[test]
    fn test_add_n_inplace() {
        let mut v = vec![1];
        add_n_inplace(&mut v, 2);
        assert_eq!(v, vec![3]);
    }

    #[test]
    fn test_dedup() {
        let mut v = vec![3, 1, 0, 1, 4, 4];
        dedup(&mut v);
        assert_eq!(v, vec![3, 1, 0, 4]);
    }
}
