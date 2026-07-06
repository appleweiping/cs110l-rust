use linked_list::LinkedList;
pub mod linked_list;

fn main() {
    let mut list: LinkedList<u32> = LinkedList::new();
    assert!(list.is_empty());
    assert_eq!(list.get_size(), 0);
    for i in 1..12 {
        list.push_front(i);
    }
    println!("{}", list);
    println!("list size: {}", list.get_size());
    println!("top element: {}", list.pop_front().unwrap());
    println!("{}", list);
    println!("size: {}", list.get_size());
    println!("{}", list.to_string()); // ToString impl for anything impl Display

    // Demonstrate Clone and PartialEq.
    let cloned = list.clone();
    println!("cloned == original: {}", cloned == list);

    // Borrowing iterator: iterate without consuming the list.
    print!("iterating by reference:");
    for val in &list {
        print!(" {}", val);
    }
    println!();
    println!("list still has {} elements after iteration", list.get_size());

    // The list is generic: it works with any type, e.g. String.
    let mut strings: LinkedList<String> = LinkedList::new();
    strings.push_front(String::from("world"));
    strings.push_front(String::from("hello"));
    println!("string list:{}", strings);

    // Consuming (by-value) iterator drains the list.
    let sum: u32 = list.into_iter().sum();
    println!("sum of consumed list: {}", sum);
}
