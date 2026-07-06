pub enum DebuggerCommand {
    Quit,
    Run(Vec<String>),
    Continue,
    Backtrace,
    /// A breakpoint request. The String is the raw location token the user typed (e.g. "*0x1234",
    /// "12", or "main"); the debugger resolves it to an address.
    Break(String),
}

impl DebuggerCommand {
    pub fn from_tokens(tokens: &Vec<&str>) -> Option<DebuggerCommand> {
        match tokens[0] {
            "q" | "quit" => Some(DebuggerCommand::Quit),
            "r" | "run" => {
                let args = tokens[1..].to_vec();
                Some(DebuggerCommand::Run(
                    args.iter().map(|s| s.to_string()).collect(),
                ))
            }
            "c" | "cont" | "continue" => Some(DebuggerCommand::Continue),
            "bt" | "back" | "backtrace" => Some(DebuggerCommand::Backtrace),
            "b" | "break" => {
                // A break command must be followed by exactly one location token.
                if tokens.len() != 2 {
                    None
                } else {
                    Some(DebuggerCommand::Break(tokens[1].to_string()))
                }
            }
            // Default case:
            _ => None,
        }
    }
}
