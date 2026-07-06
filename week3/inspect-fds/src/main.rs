use std::env;

mod open_file;
mod process;
mod ps_utils;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        println!("Usage: {} <name or pid of target>", args[0]);
        std::process::exit(1);
    }
    let target = &args[1];

    // Milestone 1: look up the target process by name or pid.
    let process = match ps_utils::get_target(target) {
        Ok(Some(process)) => process,
        Ok(None) => {
            println!("Target \"{}\" did not match any running PIDs or executables", target);
            std::process::exit(1);
        }
        Err(err) => {
            println!("Error running ps or pgrep: {}", err);
            std::process::exit(2);
        }
    };

    // Print basic info about the process.
    println!("Found {} (pid {}, ppid {})", process.command, process.pid, process.ppid);

    // Milestone 4/5: list the open files for this process, colorizing pipes.
    match process.list_open_files() {
        None => println!(
            "Warning: could not inspect file descriptors for this process! \
            It might have exited just as we were about to look at its fd table, \
            or it might have exited a while ago and is waiting for the parent \
            to reap it."
        ),
        Some(open_files) => {
            for (fd, file) in open_files {
                println!(
                    "{:<4} {:<15} cursor: {:<4} {}",
                    fd,
                    format!("({})", file.access_mode),
                    file.cursor,
                    file.colorized_name(),
                );
            }
        }
    }

    // Milestone 5: recursively print child processes and their open files.
    print_child_processes(&process, 0);
}

/// Recursively prints the child processes of `process`, indenting each level so the process tree
/// is visible. Each child's open files are printed underneath it.
fn print_child_processes(process: &process::Process, depth: usize) {
    let children = match ps_utils::get_child_processes(process.pid) {
        Ok(children) => children,
        Err(err) => {
            println!("Error listing child processes: {}", err);
            return;
        }
    };
    for child in children {
        let indent = "    ".repeat(depth + 1);
        println!(
            "{}Child {} (pid {}, ppid {})",
            indent, child.command, child.pid, child.ppid
        );
        if let Some(open_files) = child.list_open_files() {
            for (fd, file) in open_files {
                println!(
                    "{}  {:<4} {:<15} cursor: {:<4} {}",
                    indent,
                    fd,
                    format!("({})", file.access_mode),
                    file.cursor,
                    file.colorized_name(),
                );
            }
        }
        print_child_processes(&child, depth + 1);
    }
}

#[cfg(test)]
mod test {
    use std::process::{Child, Command};

    fn start_c_program(program: &str) -> Child {
        Command::new(program)
            .spawn()
            .expect(&format!("Could not find {}. Have you run make?", program))
    }

    #[test]
    fn test_exit_status_valid_target() {
        let mut subprocess = start_c_program("./multi_pipe_test");
        assert_eq!(
            Command::new("./target/debug/inspect-fds")
                .args(&[&subprocess.id().to_string()])
                .status()
                .expect("Could not find target/debug/inspect-fds. Is the binary compiled?")
                .code()
                .expect("Program was unexpectedly terminated by a signal"),
            0,
            "We expected the program to exit normally, but it didn't."
        );
        let _ = subprocess.kill();
    }

    #[test]
    fn test_exit_status_invalid_target() {
        assert_eq!(
            Command::new("./target/debug/inspect-fds")
                .args(&["./nonexistent"])
                .status()
                .expect("Could not find target/debug/inspect-fds. Is the binary compiled?")
                .code()
                .expect("Program was unexpectedly terminated by a signal"),
            1,
            "Program exited with unexpected return code. Make sure you handle the case where \
            ps_utils::get_target returns None and print an error message and return status \
            1."
        );
    }
}
