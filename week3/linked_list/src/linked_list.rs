use std::fmt;
use std::option::Option;

/// A singly linked list, generic over the element type `T`.
pub struct LinkedList<T> {
    head: Option<Box<Node<T>>>,
    size: usize,
}

struct Node<T> {
    value: T,
    next: Option<Box<Node<T>>>,
}

impl<T> Node<T> {
    pub fn new(value: T, next: Option<Box<Node<T>>>) -> Node<T> {
        Node { value, next }
    }
}

impl<T> LinkedList<T> {
    pub fn new() -> LinkedList<T> {
        LinkedList {
            head: None,
            size: 0,
        }
    }

    pub fn get_size(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.get_size() == 0
    }

    pub fn push_front(&mut self, value: T) {
        let new_node: Box<Node<T>> = Box::new(Node::new(value, self.head.take()));
        self.head = Some(new_node);
        self.size += 1;
    }

    pub fn pop_front(&mut self) -> Option<T> {
        let node: Box<Node<T>> = self.head.take()?;
        self.head = node.next;
        self.size -= 1;
        Some(node.value)
    }
}

impl<T: fmt::Debug> fmt::Debug for LinkedList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.into_iter()).finish()
    }
}

impl<T: fmt::Display> fmt::Display for LinkedList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut current: &Option<Box<Node<T>>> = &self.head;
        let mut result = String::new();
        loop {
            match current {
                Some(node) => {
                    result = format!("{} {}", result, node.value);
                    current = &node.next;
                }
                None => break,
            }
        }
        write!(f, "{}", result)
    }
}

impl<T> Drop for LinkedList<T> {
    fn drop(&mut self) {
        let mut current = self.head.take();
        while let Some(mut node) = current {
            current = node.next.take();
        }
    }
}

// Clone is implemented explicitly (rather than derived) so that we don't require Node<T> to
// implement Clone in a way that recurses via Box; we rebuild the list front-to-back.
impl<T: Clone> Clone for LinkedList<T> {
    fn clone(&self) -> Self {
        // Collect values front-to-back, then push them in reverse so the clone has the same order.
        let mut values: Vec<T> = Vec::with_capacity(self.size);
        let mut current = &self.head;
        while let Some(node) = current {
            values.push(node.value.clone());
            current = &node.next;
        }
        let mut new_list = LinkedList::new();
        for value in values.into_iter().rev() {
            new_list.push_front(value);
        }
        new_list
    }
}

impl<T: PartialEq> PartialEq for LinkedList<T> {
    fn eq(&self, other: &Self) -> bool {
        if self.size != other.size {
            return false;
        }
        let mut a = &self.head;
        let mut b = &other.head;
        loop {
            match (a, b) {
                (Some(node_a), Some(node_b)) => {
                    if node_a.value != node_b.value {
                        return false;
                    }
                    a = &node_a.next;
                    b = &node_b.next;
                }
                (None, None) => return true,
                _ => return false,
            }
        }
    }
}

/// A by-value iterator over the list. Consuming this iterator drains the list.
pub struct LinkedListIntoIter<T> {
    current: Option<Box<Node<T>>>,
}

impl<T> Iterator for LinkedListIntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        let node = self.current.take()?;
        self.current = node.next;
        Some(node.value)
    }
}

impl<T> IntoIterator for LinkedList<T> {
    type Item = T;
    type IntoIter = LinkedListIntoIter<T>;
    fn into_iter(mut self) -> Self::IntoIter {
        LinkedListIntoIter {
            current: self.head.take(),
        }
    }
}

/// A borrowing iterator over the list, yielding references to each element. This is what powers
/// `for val in &list`.
pub struct LinkedListIter<'a, T> {
    current: &'a Option<Box<Node<T>>>,
}

impl<'a, T> Iterator for LinkedListIter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        match self.current {
            Some(node) => {
                self.current = &node.next;
                Some(&node.value)
            }
            None => None,
        }
    }
}

impl<'a, T> IntoIterator for &'a LinkedList<T> {
    type Item = &'a T;
    type IntoIter = LinkedListIter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        LinkedListIter {
            current: &self.head,
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn build(values: &[u32]) -> LinkedList<u32> {
        let mut list = LinkedList::new();
        // push in reverse so the list reads in the same order as `values`
        for v in values.iter().rev() {
            list.push_front(*v);
        }
        list
    }

    #[test]
    fn test_push_pop_size() {
        let mut list: LinkedList<u32> = LinkedList::new();
        assert!(list.is_empty());
        for i in 1..=10 {
            list.push_front(i);
        }
        assert_eq!(list.get_size(), 10);
        assert_eq!(list.pop_front(), Some(10));
        assert_eq!(list.get_size(), 9);
    }

    #[test]
    fn test_display() {
        let list = build(&[1, 2, 3]);
        assert_eq!(list.to_string(), " 1 2 3");
    }

    #[test]
    fn test_clone_and_eq() {
        let list = build(&[3, 1, 4, 1, 5]);
        let cloned = list.clone();
        assert_eq!(list, cloned);
        // Mutating the clone should not affect the original.
        let mut cloned2 = list.clone();
        cloned2.pop_front();
        assert_ne!(list, cloned2);
    }

    #[test]
    fn test_ref_iterator() {
        let list = build(&[10, 20, 30]);
        let collected: Vec<u32> = (&list).into_iter().copied().collect();
        assert_eq!(collected, vec![10, 20, 30]);
        // The list is still usable after borrowing iteration.
        assert_eq!(list.get_size(), 3);
    }

    #[test]
    fn test_into_iterator() {
        let list = build(&[7, 8, 9]);
        let collected: Vec<u32> = list.into_iter().collect();
        assert_eq!(collected, vec![7, 8, 9]);
    }

    #[test]
    fn test_generic_string() {
        let mut list: LinkedList<String> = LinkedList::new();
        list.push_front(String::from("world"));
        list.push_front(String::from("hello"));
        assert_eq!(list.to_string(), " hello world");
        let collected: Vec<String> = list.into_iter().collect();
        assert_eq!(collected, vec!["hello".to_string(), "world".to_string()]);
    }
}
