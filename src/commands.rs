
#[derive(Debug, Clone)]
pub enum Command {
    Help,
    Model(Option<String>),
    Key,
    Clear,
    Compact,
    Cwd(String),
    Exit,
    Unknown(String),
}

pub const COMMANDS: &[(&str, &str)] = &[
    ("/help", "справка"),
    ("/model", "выбрать модель"),
    ("/key", "ввести API-ключ"),
    ("/clear", "очистить историю"),
    ("/compact", "сжать историю"),
    ("/cwd", "папка проекта"),
    ("/exit", "выход"),
];

pub fn parse(input: &str) -> Option<Command> {
    let t = input.trim();
    if !t.starts_with('/') { return None; }
    let parts: Vec<&str> = t.splitn(2, ' ').collect();
    match parts[0] {
        "/help" => Some(Command::Help),
        "/model" => Some(Command::Model(parts.get(1).map(|s| s.to_string()))),
        "/key" => Some(Command::Key),
        "/clear" => Some(Command::Clear),
        "/compact" => Some(Command::Compact),
        "/cwd" => Some(Command::Cwd(parts.get(1).copied().unwrap_or("").to_string())),
        "/exit" | "/quit" => Some(Command::Exit),
        other => Some(Command::Unknown(other.to_string())),
    }
}

pub fn filter_commands(query: &str) -> Vec<(&'static str, &'static str)> {
    let q = query.to_lowercase();
    COMMANDS.iter().copied().filter(|(name, _)| name.to_lowercase().starts_with(&q)).collect()
}

pub fn help_text() -> String {
    let mut s = String::from("Команды:\n");
    for (name, desc) in COMMANDS {
        s.push_str(&format!("  {} — {}\n", name, desc));
    }
    s.push_str("\nEsc — прервать запрос, Ctrl+D — выход.\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_empty_returns_all() {
        assert_eq!(filter_commands("/").len(), COMMANDS.len());
    }
    #[test]
    fn filter_model() {
        let r = filter_commands("/mo");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0, "/model");
    }
    #[test]
    fn filter_case_insensitive() {
        let r = filter_commands("/Mo");
        assert_eq!(r.len(), 1);
    }
    #[test]
    fn parse_cwd() {
        match parse("/cwd /tmp") {
            Some(Command::Cwd(p)) => assert_eq!(p, "/tmp"),
            _ => panic!("expected Cwd"),
        }
    }
}
