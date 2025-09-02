use std::collections::HashMap;
use std::io::{self, Write};

fn main() {
    let mut engine = Engine::new();
    engine.register(Box::new(Help));
    engine.register(Box::new(Echo));
    engine.register(Box::new(Exit));
    engine.register(Box::new(Alias));
    engine.register(Box::new(Unalias));
    engine.register(Box::new(Set));
    engine.register(Box::new(Get));
    engine.register(Box::new(History));

    println!("cmd-engine v0.1 — type 'help' to see commands, 'exit' to quit");
    engine.repl();
}

struct Engine {
    registry: HashMap<String, Box<dyn Command>>,
    aliases: HashMap<String, String>,
    vars: HashMap<String, String>,
    history: Vec<String>,
}

impl Engine {
    fn new() -> Self {
        Self {
            registry: HashMap::new(),
            aliases: HashMap::new(),
            vars: HashMap::new(),
            history: Vec::new(),
        }
    }

    fn register(&mut self, cmd: Box<dyn Command>) {
        self.registry.insert(cmd.name().to_string(), cmd);
    }

    fn repl(&mut self) {
        let mut line = String::new();
        loop {
            print!("$ ");
            io::stdout().flush().ok();
            line.clear();
            if io::stdin().read_line(&mut line).is_err() { println!("read error"); continue; }
            let line = line.trim();
            if line.is_empty() { continue; }
            self.history.push(line.to_string());
            if !self.execute(line) { break; }
        }
    }

    fn execute(&mut self, line: &str) -> bool {
        let mut args_owned = tokenize_owned(line);
        if args_owned.is_empty() { return true; }
        let alias_expansion = {
            let first = args_owned[0].clone();
            self.aliases.get(&first).cloned()
        };
        if let Some(expansion) = alias_expansion {
            let mut ex_tokens = tokenize_owned(&expansion);
            ex_tokens.extend_from_slice(&args_owned[1..]);
            args_owned = ex_tokens;
        }
        let cmd_key = args_owned[0].clone();
        if let Some(cmd_box) = self.registry.remove(&cmd_key) {
            let args_refs: Vec<&str> = args_owned.iter().map(|s| s.as_str()).collect();
            let status = cmd_box.run(&args_refs[1..], self);
            self.registry.insert(cmd_box.name().to_string(), cmd_box);
            match status {
                CmdStatus::Ok => true,
                CmdStatus::Exit => false,
                CmdStatus::Err(e) => { eprintln!("error: {}", e); true }
            }
        } else {
            eprintln!("unknown command: {}", cmd_key);
            true
        }
    }
}

trait Command {
    fn name(&self) -> &'static str;
    fn help(&self) -> &'static str;
    fn run(&self, args: &[&str], engine: &mut Engine) -> CmdStatus;
}

enum CmdStatus { Ok, Exit, Err(String) }

fn tokenize_owned(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == '\\' { if let Some(nxt) = chars.next() { cur.push(nxt); } }
                else if ch == q { quote = None; }
                else { cur.push(ch); }
            }
            None => {
                if ch == '\'' || ch == '"' { quote = Some(ch); }
                else if ch.is_whitespace() { if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); } }
                else if ch == '\\' { if let Some(nxt) = chars.next() { cur.push(nxt); } }
                else { cur.push(ch); }
            }
        }
    }
    if !cur.is_empty() { tokens.push(cur); }
    tokens
}

struct Help; impl Command for Help { fn name(&self) -> &'static str { "help" } fn help(&self) -> &'static str { "help [cmd] — show help for a command or list all" } fn run(&self, args: &[&str], engine: &mut Engine) -> CmdStatus { if let Some(name) = args.get(0) { if let Some(cmd) = engine.registry.get(*name) { println!("{}", cmd.help()); } else { eprintln!("no such command: {}", name); } return CmdStatus::Ok; } println!("Available commands:"); let mut names: Vec<_> = engine.registry.keys().map(|s| s.as_str()).collect(); names.sort_unstable(); for n in names { println!("  {}", n); } println!("\nType 'help <cmd>' for details."); CmdStatus::Ok } }

struct Echo; impl Command for Echo { fn name(&self) -> &'static str { "echo" } fn help(&self) -> &'static str { "echo [args...] — print arguments" } fn run(&self, args: &[&str], _engine: &mut Engine) -> CmdStatus { println!("{}", args.join(" ")); CmdStatus::Ok } }

struct Exit; impl Command for Exit { fn name(&self) -> &'static str { "exit" } fn help(&self) -> &'static str { "exit — quit the engine" } fn run(&self, _args: &[&str], _engine: &mut Engine) -> CmdStatus { CmdStatus::Exit } }

struct Alias; impl Command for Alias { fn name(&self) -> &'static str { "alias" } fn help(&self) -> &'static str { "alias name=expansion — define an alias; 'alias' to list" } fn run(&self, args: &[&str], engine: &mut Engine) -> CmdStatus { if args.is_empty() { if engine.aliases.is_empty() { println!("(no aliases)"); } else { let mut pairs: Vec<_> = engine.aliases.iter().collect(); pairs.sort_by(|a,b| a.0.cmp(b.0)); for (k,v) in pairs { println!("{}={}", k, v); } } return CmdStatus::Ok; } if let Some(eq) = args[0].find('=') { let name = &args[0][..eq]; let value = &args[0][eq+1..]; if name.is_empty() || value.is_empty() { return CmdStatus::Err("usage: alias name=expansion".into()); } engine.aliases.insert(name.to_string(), value.to_string()); CmdStatus::Ok } else { CmdStatus::Err("usage: alias name=expansion".into()) } } }

struct Unalias; impl Command for Unalias { fn name(&self) -> &'static str { "unalias" } fn help(&self) -> &'static str { "unalias name — remove an alias" } fn run(&self, args: &[&str], engine: &mut Engine) -> CmdStatus { if let Some(name) = args.get(0) { if engine.aliases.remove(*name).is_some() { println!("removed alias '{}'", name); } else { eprintln!("no such alias: {}", name); } CmdStatus::Ok } else { CmdStatus::Err("usage: unalias name".into()) } } }

struct Set; impl Command for Set { fn name(&self) -> &'static str { "set" } fn help(&self) -> &'static str { "set key=value — set a variable" } fn run(&self, args: &[&str], engine: &mut Engine) -> CmdStatus { if let Some(kv) = args.get(0) { if let Some(eq) = kv.find('=') { let k = &kv[..eq]; let v = &kv[eq+1..]; engine.vars.insert(k.to_string(), v.to_string()); println!("{}={}", k, v); CmdStatus::Ok } else { CmdStatus::Err("usage: set key=value".into()) } } else { CmdStatus::Err("usage: set key=value".into()) } } }

struct Get; impl Command for Get { fn name(&self) -> &'static str { "get" } fn help(&self) -> &'static str { "get key — get a variable" } fn run(&self, args: &[&str], engine: &mut Engine) -> CmdStatus { if let Some(k) = args.get(0) { match engine.vars.get(*k) { Some(v) => println!("{}", v), None => eprintln!("(unset)"), } CmdStatus::Ok } else { CmdStatus::Err("usage: get key".into()) } } }

struct History; impl Command for History { fn name(&self) -> &'static str { "history" } fn help(&self) -> &'static str { "history — print entered commands" } fn run(&self, _args: &[&str], engine: &mut Engine) -> CmdStatus { for (i, item) in engine.history.iter().enumerate() { println!("{:>4}  {}", i+1, item); } CmdStatus::Ok } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn token_basic() { let t = tokenize_owned("a b  c"); assert_eq!(t, vec!["a","b","c"].iter().map(|s| s.to_string()).collect::<Vec<_>>()); }
    #[test]
    fn token_quotes() { let t = tokenize_owned("echo 'hello world' \"x y\""); assert_eq!(t, vec!["echo","hello world","x y"].iter().map(|s| s.to_string()).collect::<Vec<_>>()); }
    #[test]
    fn token_escapes() { let t = tokenize_owned("a\\ b c"); assert_eq!(t, vec!["a b","c"].iter().map(|s| s.to_string()).collect::<Vec<_>>()); }
}
