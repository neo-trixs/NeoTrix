//! L1 Shell Layer - NSH 风格极简壳层
//! 
//! 核心：命令语法解析 + 执行路由 + 补全 + 历史
//! 吸收自 https://github.com/longbridge/nsh (2026-10-27)

use std::collections::VecDeque;

/// Shell command token
#[derive(Debug, Clone, PartialEq)]
pub enum ShellToken {
    Command(String),
    Arg(String),
    Flag(String),
    Value(String),
    Pipe,
}

/// Parsed shell command
#[derive(Debug, Clone)]
pub struct ShellCommand {
    pub cmd: String,
    pub args: Vec<String>,
    pub flags: Vec<(String, Option<String>)>,
    pub pipes: Vec<Box<ShellCommand>>,
}

impl ShellCommand {
    /// Parse shell-style input: `command --flag value arg1 arg2 | next_cmd`
    pub fn parse(input: &str) -> Result<Self, String> {
        let input = input.trim();
        if input.is_empty() {
            return Err("empty command".into());
        }

        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.is_empty() {
            return Err("no command".into());
        }

        let cmd = parts[0].to_string();
        let mut args = Vec::new();
        let mut flags = Vec::new();
        let mut i = 1;

        while i < parts.len() {
            let part = parts[i];
            if part.starts_with("--") {
                let flag = part[2..].to_string();
                let value = if i + 1 < parts.len() && !parts[i + 1].starts_with("--") {
                    i += 1;
                    Some(parts[i].to_string())
                } else {
                    None
                };
                flags.push((flag, value));
            } else if part.starts_with("-") {
                let flag = part[1..].to_string();
                flags.push((flag, None));
            } else if part == "|" {
                // TODO: pipe support (P2)
                return Err("pipes not yet supported".into());
            } else {
                args.push(part.to_string());
            }
            i += 1;
        }

        Ok(ShellCommand {
            cmd,
            args,
            flags,
            pipes: Vec::new(),
        })
    }

    /// Get flag value by name
    pub fn flag(&self, name: &str) -> Option<Option<String>> {
        self.flags
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    }

    /// Check if flag exists
    pub fn has_flag(&self, name: &str) -> bool {
        self.flags.iter().any(|(k, _)| k == name)
    }
}

/// Shell history (FIFO, max 100 entries)
pub struct ShellHistory {
    entries: VecDeque<String>,
    max_size: usize,
}

impl ShellHistory {
    pub fn new(max_size: usize) -> Self {
        ShellHistory {
            entries: VecDeque::new(),
            max_size,
        }
    }

    pub fn push(&mut self, cmd: String) {
        if self.entries.len() >= self.max_size {
            self.entries.pop_front();
        }
        self.entries.push_back(cmd);
    }

    pub fn entries(&self) -> Vec<String> {
        self.entries.iter().cloned().collect()
    }

    pub fn search(&self, prefix: &str) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.starts_with(prefix))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_command() {
        let cmd = ShellCommand::parse("help").unwrap();
        assert_eq!(cmd.cmd, "help");
        assert!(cmd.args.is_empty());
    }

    #[test]
    fn test_parse_with_args() {
        let cmd = ShellCommand::parse("chat --model gpt-4 hello world").unwrap();
        assert_eq!(cmd.cmd, "chat");
        assert_eq!(cmd.args, vec!["hello", "world"]);
        assert_eq!(cmd.flag("model"), Some(Some("gpt-4".to_string())));
    }

    #[test]
    fn test_shell_history() {
        let mut history = ShellHistory::new(3);
        history.push("cmd1".into());
        history.push("cmd2".into());
        history.push("cmd3".into());
        history.push("cmd4".into()); // overflow
        assert_eq!(history.entries().len(), 3);
        assert_eq!(history.entries()[0], "cmd2");
    }
}
