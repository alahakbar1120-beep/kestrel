pub const FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];

pub const VERBS: &[&str] = &[
    "Думаю",
    "Ищу в коде",
    "Читаю файлы",
    "Анализирую",
    "Пишу ответ",
    "Проверяю",
];

pub fn frame(i: usize) -> &'static str {
    FRAMES[i % FRAMES.len()]
}

pub fn verb(i: usize) -> &'static str {
    VERBS[i % VERBS.len()]
}
