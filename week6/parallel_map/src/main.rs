use crossbeam_channel;
use std::{thread, time};

/// Applies `f` to every element of `input_vec` using `num_threads` worker threads, returning a new
/// vector where `output[i] == f(input[i])`. Results are placed back in their original positions
/// even though the work happens out of order.
fn parallel_map<T, U, F>(mut input_vec: Vec<T>, num_threads: usize, f: F) -> Vec<U>
where
    F: FnOnce(T) -> U + Send + Copy + 'static,
    T: Send + 'static,
    U: Send + 'static + Default,
{
    let len = input_vec.len();
    // Pre-size the output vector so we can drop each result into its correct index.
    let mut output_vec: Vec<U> = Vec::with_capacity(len);
    output_vec.resize_with(len, Default::default);

    // input channel: main thread -> workers, carrying (index, value) pairs.
    let (input_sender, input_receiver) = crossbeam_channel::unbounded::<(usize, T)>();
    // output channel: workers -> main thread, carrying (index, result) pairs.
    let (output_sender, output_receiver) = crossbeam_channel::unbounded::<(usize, U)>();

    // Spawn the workers. Each clones its receiver/sender handles and loops pulling work items off
    // the input channel until it is closed and empty.
    let mut threads = Vec::new();
    for _ in 0..num_threads {
        let input_receiver = input_receiver.clone();
        let output_sender = output_sender.clone();
        threads.push(thread::spawn(move || {
            while let Ok((index, value)) = input_receiver.recv() {
                output_sender
                    .send((index, f(value)))
                    .expect("output receiver dropped unexpectedly");
            }
        }));
    }

    // Feed all inputs (with their indices) into the channel. We drain from the back with pop() so
    // we don't need T: Clone; enumerate in reverse to keep the original indices.
    for index in (0..len).rev() {
        let value = input_vec.pop().unwrap();
        input_sender
            .send((index, value))
            .expect("input receiver dropped unexpectedly");
    }
    // Drop the senders so that, once all queued work is consumed, the workers' recv() returns Err
    // and they exit. Without this, recv() would block forever.
    drop(input_sender);
    drop(output_sender);

    // Collect results, placing each at its original index.
    while let Ok((index, result)) = output_receiver.recv() {
        output_vec[index] = result;
    }

    // Join all workers so the function doesn't return before threads have finished.
    for thread in threads {
        thread.join().expect("Panic occurred in worker thread");
    }

    output_vec
}

fn main() {
    let v = vec![6, 7, 8, 9, 10, 1, 2, 3, 4, 5, 12, 18, 11, 5, 20];
    let squares = parallel_map(v, 10, |num| {
        println!("{} squared is {}", num, num * num);
        thread::sleep(time::Duration::from_millis(500));
        num * num
    });
    println!("squares: {:?}", squares);
}
