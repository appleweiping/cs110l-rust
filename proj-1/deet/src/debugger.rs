use crate::debugger_command::DebuggerCommand;
use crate::dwarf_data::{DwarfData, Error as DwarfError};
use crate::inferior::{Inferior, Status};
use rustyline::error::ReadlineError;
use rustyline::Editor;

pub struct Debugger {
    target: String,
    history_path: String,
    readline: Editor<()>,
    inferior: Option<Inferior>,
    debug_data: DwarfData,
    /// Breakpoint addresses the user has requested. These are applied to each new inferior at
    /// launch, and applied immediately if an inferior is already running.
    breakpoints: Vec<usize>,
}

impl Debugger {
    /// Initializes the debugger.
    pub fn new(target: &str) -> Debugger {
        // Load DWARF debugging information from the target executable so we can map addresses to
        // source lines / function names and resolve symbolic breakpoints.
        let debug_data = match DwarfData::from_file(target) {
            Ok(val) => val,
            Err(DwarfError::ErrorOpeningFile) => {
                println!("Could not open file {}", target);
                std::process::exit(1);
            }
            Err(DwarfError::DwarfFormatError(err)) => {
                println!("Could not load debugging symbols from {}: {:?}", target, err);
                std::process::exit(1);
            }
        };
        // Print the loaded debug info for reference (useful when picking breakpoints).
        debug_data.print();

        let history_path = format!("{}/.deet_history", std::env::var("HOME").unwrap());
        let mut readline = Editor::<()>::new();
        // Attempt to load history from ~/.deet_history if it exists
        let _ = readline.load_history(&history_path);

        Debugger {
            target: target.to_string(),
            history_path,
            readline,
            inferior: None,
            debug_data,
            breakpoints: Vec::new(),
        }
    }

    pub fn run(&mut self) {
        loop {
            match self.get_next_command() {
                DebuggerCommand::Run(args) => {
                    // If there's already a running inferior, kill it before starting a new one.
                    self.kill_existing_inferior();
                    if let Some(inferior) = Inferior::new(&self.target, &args, &self.breakpoints) {
                        // Create the inferior
                        self.inferior = Some(inferior);
                        // Resume the freshly-started (currently stopped) inferior and report.
                        self.resume_and_report();
                    } else {
                        println!("Error starting subprocess");
                    }
                }
                DebuggerCommand::Continue => {
                    if self.inferior.is_none() {
                        println!(
                            "Error: there is no running process to continue. Use \"run\" first."
                        );
                    } else {
                        self.resume_and_report();
                    }
                }
                DebuggerCommand::Backtrace => match &self.inferior {
                    Some(inferior) => {
                        if let Err(err) = inferior.print_backtrace(&self.debug_data) {
                            println!("Error printing backtrace: {:?}", err);
                        }
                    }
                    None => println!("Error: there is no running process. Use \"run\" first."),
                },
                DebuggerCommand::Break(location) => {
                    self.handle_breakpoint(&location);
                }
                DebuggerCommand::Quit => {
                    // Make sure we don't leave the inferior running when we exit.
                    self.kill_existing_inferior();
                    return;
                }
            }
        }
    }

    /// Kills and reaps any currently-running inferior.
    fn kill_existing_inferior(&mut self) {
        if let Some(inferior) = self.inferior.as_mut() {
            println!("Killing running inferior (pid {})", inferior.pid());
            if let Err(err) = inferior.kill() {
                println!("Error killing existing inferior: {:?}", err);
            }
            self.inferior = None;
        }
    }

    /// Resumes the current inferior (via cont, which handles stepping over breakpoints) and prints
    /// a message describing why it stopped or how it exited.
    fn resume_and_report(&mut self) {
        let status = self.inferior.as_mut().unwrap().cont();
        match status {
            Ok(Status::Stopped(signal, rip)) => {
                println!("Child stopped (signal {})", signal);
                // Milestone 4: print the source location where we stopped.
                if let Some(line) = self.debug_data.get_line_from_addr(rip) {
                    println!("Stopped at {}", line);
                } else if let Some(func) = self.debug_data.get_function_from_addr(rip) {
                    println!("Stopped in {} (at {:#x})", func, rip);
                }
            }
            Ok(Status::Exited(code)) => {
                println!("Child exited (status {})", code);
                self.inferior = None;
            }
            Ok(Status::Signaled(signal)) => {
                println!("Child exited due to signal {}", signal);
                self.inferior = None;
            }
            Err(err) => {
                println!("Error continuing inferior: {:?}", err);
            }
        }
    }

    /// Parses a breakpoint location (address, line number, or function name), stores it, and, if an
    /// inferior is already running, installs it immediately.
    fn handle_breakpoint(&mut self, location: &str) {
        let addr = match self.resolve_breakpoint_location(location) {
            Some(addr) => addr,
            None => {
                println!("Could not resolve breakpoint location \"{}\"", location);
                return;
            }
        };

        println!("Set breakpoint {} at {:#x}", self.breakpoints.len(), addr);
        self.breakpoints.push(addr);

        // If the inferior is already running, install the breakpoint into it right now.
        if let Some(inferior) = self.inferior.as_mut() {
            if !inferior.has_breakpoint(addr) {
                if let Err(err) = inferior.install_breakpoint(addr) {
                    println!("Error installing breakpoint into running inferior: {:?}", err);
                }
            }
        }
    }

    /// Resolves a user-supplied breakpoint location to an address. Supports:
    ///   * `*0xADDRESS` — a raw address
    ///   * `LINENUMBER` — a line in the (first) source file
    ///   * `FUNCTIONNAME` — a function symbol
    fn resolve_breakpoint_location(&self, location: &str) -> Option<usize> {
        if let Some(rest) = location.strip_prefix('*') {
            // Raw address form: *0x1234 or *4660.
            parse_address(rest)
        } else if let Ok(line) = location.parse::<usize>() {
            // Line-number form.
            self.debug_data.get_addr_for_line(None, line)
        } else {
            // Function-name form.
            self.debug_data.get_addr_for_function(None, location)
        }
    }

    /// This function prompts the user to enter a command, and continues re-prompting until the user
    /// enters a valid command. It uses DebuggerCommand::from_tokens to do the command parsing.
    ///
    /// You don't need to read, understand, or modify this function.
    fn get_next_command(&mut self) -> DebuggerCommand {
        loop {
            // Print prompt and get next line of user input
            match self.readline.readline("(deet) ") {
                Err(ReadlineError::Interrupted) => {
                    // User pressed ctrl+c. We're going to ignore it
                    println!("Type \"quit\" to exit");
                }
                Err(ReadlineError::Eof) => {
                    // User pressed ctrl+d, which is the equivalent of "quit" for our purposes
                    return DebuggerCommand::Quit;
                }
                Err(err) => {
                    panic!("Unexpected I/O error: {:?}", err);
                }
                Ok(line) => {
                    if line.trim().len() == 0 {
                        continue;
                    }
                    self.readline.add_history_entry(line.as_str());
                    if let Err(err) = self.readline.save_history(&self.history_path) {
                        println!(
                            "Warning: failed to save history file at {}: {}",
                            self.history_path, err
                        );
                    }
                    let tokens: Vec<&str> = line.split_whitespace().collect();
                    if let Some(cmd) = DebuggerCommand::from_tokens(&tokens) {
                        return cmd;
                    } else {
                        println!("Unrecognized command.");
                    }
                }
            }
        }
    }
}

/// Parses an address string that may be in hex ("0x1234") or decimal ("4660") form.
fn parse_address(addr: &str) -> Option<usize> {
    if addr.to_lowercase().starts_with("0x") {
        usize::from_str_radix(&addr[2..], 16).ok()
    } else {
        addr.parse::<usize>().ok()
    }
}
