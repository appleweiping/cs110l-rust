use crate::dwarf_data::DwarfData;
use nix::sys::ptrace;
use nix::sys::signal;
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
use nix::unistd::Pid;
use std::collections::HashMap;
use std::mem::size_of;
use std::os::unix::process::CommandExt;
use std::process::Child;
use std::process::Command;

/// The single-byte x86 "int3" instruction. Writing this over the first byte of an instruction
/// causes the CPU to raise SIGTRAP when the inferior reaches it, which is how software breakpoints
/// are implemented.
pub const INT3: u8 = 0xcc;

pub enum Status {
    /// Indicates inferior stopped. Contains the signal that stopped the process, as well as the
    /// current instruction pointer that it is stopped at.
    Stopped(signal::Signal, usize),

    /// Indicates inferior exited normally. Contains the exit status code.
    Exited(i32),

    /// Indicates the inferior exited due to a signal. Contains the signal that killed the
    /// process.
    Signaled(signal::Signal),
}

/// Records the original byte that a breakpoint's 0xcc overwrote, so it can be restored.
#[derive(Clone)]
pub struct Breakpoint {
    pub addr: usize,
    pub orig_byte: u8,
}

/// This function calls ptrace with PTRACE_TRACEME to enable debugging on a process. You should use
/// pre_exec with Command to call this in the child process.
fn child_traceme() -> Result<(), std::io::Error> {
    ptrace::traceme().or(Err(std::io::Error::new(
        std::io::ErrorKind::Other,
        "ptrace TRACEME failed",
    )))
}

/// Aligns `addr` down to the nearest word boundary. ptrace reads/writes a whole word at a time,
/// so to poke a single byte we read the aligned word, patch one byte, and write it back.
fn align_addr_to_word(addr: usize) -> usize {
    addr & (-(size_of::<usize>() as isize) as usize)
}

pub struct Inferior {
    child: Child,
    /// Active breakpoints, keyed by address, storing the byte we replaced with 0xcc.
    breakpoints: HashMap<usize, Breakpoint>,
}

impl Inferior {
    /// Attempts to start a new inferior process running `target` with `args`, installing the
    /// requested breakpoints. Returns Some(Inferior) if the child launches and stops with the
    /// expected SIGTRAP after exec, or None if an error is encountered.
    pub fn new(
        target: &str,
        args: &Vec<String>,
        breakpoint_addrs: &Vec<usize>,
    ) -> Option<Inferior> {
        let mut cmd = Command::new(target);
        cmd.args(args);
        // Register child_traceme() to run in the child, between fork and exec, so the child enables
        // tracing on itself before running the target program.
        unsafe {
            cmd.pre_exec(child_traceme);
        }
        let child = cmd.spawn().ok()?;

        let mut inferior = Inferior {
            child,
            breakpoints: HashMap::new(),
        };

        // After exec, the child is stopped with SIGTRAP. Wait for that stop before doing anything.
        match inferior.wait(None).ok()? {
            Status::Stopped(signal::Signal::SIGTRAP, _) => {}
            other => {
                // Unexpected: the child didn't stop as expected. Report and give up.
                match other {
                    Status::Exited(code) => {
                        println!("Child exited (status {}) before we could trace it", code)
                    }
                    Status::Signaled(sig) => {
                        println!("Child was killed by signal {} before we could trace it", sig)
                    }
                    Status::Stopped(sig, _) => {
                        println!("Child stopped with unexpected signal {}", sig)
                    }
                }
                return None;
            }
        }

        // Install all requested breakpoints now that the child is stopped and its memory is mapped.
        for &addr in breakpoint_addrs {
            if let Err(err) = inferior.install_breakpoint(addr) {
                println!("Warning: could not set breakpoint at {:#x}: {:?}", addr, err);
            }
        }

        Some(inferior)
    }

    /// Returns the pid of this inferior.
    pub fn pid(&self) -> Pid {
        nix::unistd::Pid::from_raw(self.child.id() as i32)
    }

    /// Calls waitpid on this inferior and returns a Status to indicate the state of the process
    /// after the waitpid call.
    pub fn wait(&self, options: Option<WaitPidFlag>) -> Result<Status, nix::Error> {
        Ok(match waitpid(self.pid(), options)? {
            WaitStatus::Exited(_pid, exit_code) => Status::Exited(exit_code),
            WaitStatus::Signaled(_pid, signal, _core_dumped) => Status::Signaled(signal),
            WaitStatus::Stopped(_pid, signal) => {
                let regs = ptrace::getregs(self.pid())?;
                Status::Stopped(signal, regs.rip as usize)
            }
            other => panic!("waitpid returned unexpected status: {:?}", other),
        })
    }

    /// Reads a single word (usize) from the inferior's memory at `addr`.
    fn read_word(&self, addr: usize) -> Result<usize, nix::Error> {
        Ok(ptrace::read(self.pid(), addr as ptrace::AddressType)? as usize)
    }

    /// Writes a single byte into the inferior's memory at `addr`, preserving the surrounding bytes
    /// in the same word. Returns the byte that was previously at that location.
    fn write_byte(&mut self, addr: usize, val: u8) -> Result<u8, nix::Error> {
        let aligned_addr = align_addr_to_word(addr);
        let byte_offset = addr - aligned_addr;
        let word = ptrace::read(self.pid(), aligned_addr as ptrace::AddressType)? as u64;
        let orig_byte = ((word >> (8 * byte_offset)) & 0xff) as u8;
        let masked_word = word & !(0xff << (8 * byte_offset));
        let updated_word = masked_word | ((val as u64) << (8 * byte_offset));
        ptrace::write(
            self.pid(),
            aligned_addr as ptrace::AddressType,
            updated_word as *mut std::ffi::c_void,
        )?;
        Ok(orig_byte)
    }

    /// Installs a software breakpoint at `addr` by writing 0xcc and remembering the original byte.
    pub fn install_breakpoint(&mut self, addr: usize) -> Result<(), nix::Error> {
        let orig_byte = self.write_byte(addr, INT3)?;
        self.breakpoints.insert(addr, Breakpoint { addr, orig_byte });
        Ok(())
    }

    /// Returns true if a breakpoint is currently installed at `addr`.
    pub fn has_breakpoint(&self, addr: usize) -> bool {
        self.breakpoints.contains_key(&addr)
    }

    /// Resumes the inferior. Handles the case where we are currently stopped at a breakpoint: the
    /// original instruction byte must be restored and single-stepped over before the 0xcc is put
    /// back, otherwise we'd execute the trap byte instead of the real instruction.
    pub fn cont(&mut self) -> Result<Status, nix::Error> {
        let mut regs = ptrace::getregs(self.pid())?;
        let rip = regs.rip as usize;

        // If %rip is one past a breakpoint, we just hit that breakpoint (int3 advances rip by 1).
        let bp_addr = rip - 1;
        if let Some(bp) = self.breakpoints.get(&bp_addr).cloned() {
            // Restore the original instruction byte.
            self.write_byte(bp.addr, bp.orig_byte)?;
            // Rewind %rip to point back at the restored instruction.
            regs.rip = bp_addr as u64;
            ptrace::setregs(self.pid(), regs)?;
            // Single-step over the original instruction.
            ptrace::step(self.pid(), None)?;
            match self.wait(None)? {
                Status::Stopped(_, _) => {
                    // Re-install the breakpoint so we can hit it again next time.
                    self.write_byte(bp.addr, INT3)?;
                }
                // If the inferior exited/was signaled while stepping, report that directly.
                other => return Ok(other),
            }
        }

        // Resume normal execution until the next stop.
        ptrace::cont(self.pid(), None)?;
        self.wait(None)
    }

    /// Kills the inferior and reaps it, so we don't leave zombies behind.
    pub fn kill(&mut self) -> Result<(), nix::Error> {
        // It's fine if the child already exited; ignore errors from kill in that case.
        let _ = self.child.kill();
        self.wait(None)?;
        Ok(())
    }

    /// Prints a backtrace of the inferior's call stack, starting from the current instruction and
    /// walking saved %rbp frame pointers until reaching main. Uses DWARF data to resolve each
    /// return address to a function name and source location.
    pub fn print_backtrace(&self, debug_data: &DwarfData) -> Result<(), nix::Error> {
        let regs = ptrace::getregs(self.pid())?;
        let mut instruction_ptr = regs.rip as usize;
        let mut base_ptr = regs.rbp as usize;

        loop {
            let func = debug_data
                .get_function_from_addr(instruction_ptr)
                .unwrap_or_else(|| "unknown".to_string());
            let line = debug_data
                .get_line_from_addr(instruction_ptr)
                .map(|l| l.to_string())
                .unwrap_or_else(|| "unknown".to_string());
            println!("{} ({})", func, line);

            // Stop once we've printed the frame for main.
            if func == "main" {
                break;
            }

            // The saved return address is stored just above the saved base pointer:
            //   [rbp]     -> caller's saved rbp
            //   [rbp + 8] -> return address into the caller
            let saved_return_addr = self.read_word(base_ptr + 8)?;
            let saved_base_ptr = self.read_word(base_ptr)?;
            instruction_ptr = saved_return_addr;
            base_ptr = saved_base_ptr;

            // Guard against a null/garbage frame pointer to avoid looping forever.
            if base_ptr == 0 {
                break;
            }
        }
        Ok(())
    }
}
