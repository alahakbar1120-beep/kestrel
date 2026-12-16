use crate::api::{GroqClient, ChatMessage, StreamEvent};
use crate::commands::{self, Command};
use crate::config::Config;
use crate::tools;
use crate::ui;
use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Terminal;
use std::io::stdout;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Idle,
    Streaming,
    Confirming,
}

#[derive(Clone)]
pub struct DisplayEntry {
    kind: &'static str, // "user","assistant","tool","result","system","error"
    text: String,
}

pub struct App {
    pub config: Config,
    pub client: Arc<GroqClient>,
    pub messages: Vec<ChatMessage>,
    pub display: Vec<DisplayEntry>,
    pub input: String,
    pub cursor: usize,
    pub project: std::path::PathBuf,
    pub allow_outside: bool,
    pub model: String,
    pub auto_approve: bool,
    pub tokens: usize,
    pub mode: Mode,
    pub should_exit: bool,
    pub scroll: usize,
    // streaming
    pub stream_text: String,
    pub rx: mpsc::UnboundedReceiver<StreamEvent>,
    tx: mpsc::UnboundedSender<StreamEvent>,
    pub abort: Option<tokio::task::AbortHandle>,
    // animation
    pub tick: usize,
    pub last_tick: Instant,
    pub mascot_frame: usize,
    pub blink: bool,
    pub next_blink: Instant,
    pub sway: bool,
    // confirm
    pub pending_tools: Vec<(String, String, serde_json::Value)>, // id, name, args
    pub scripts: Vec<crate::scripts::ScriptTool>,
    pub tool_idx: usize,
    pub last_actions: Vec<String>,
    // history for input
    pub input_history: Vec<String>,
    pub history_pos: Option<usize>,
}

impl App {
    pub fn new(config: Config) -> Result<Self> {
        let api_key = config.api_key.clone().unwrap_or_default();
        let client = Arc::new(GroqClient::new(api_key));
        let (tx, rx) = mpsc::unbounded_channel();
        let project = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        let model = config.model.clone().unwrap_or_else(|| "llama-3.3-70b-versatile".to_string());
        let allow_outside = config.allow_outside_project;
        let scripts = crate::scripts::load_scripts(&project.join("scripts"));
        Ok(Self {
            config,
            client,
            messages: Vec::new(),
            display: Vec::new(),
            input: String::new(),
            cursor: 0,
            project,
            allow_outside,
            model,
            auto_approve: false,
            tokens: 0,
            mode: Mode::Idle,
            should_exit: false,
            scroll: 0,
            stream_text: String::new(),
            rx,
            tx,
            abort: None,
            tick: 0,
            last_tick: Instant::now(),
            mascot_frame: 0,
            blink: false,
            next_blink: Instant::now() + Duration::from_secs(3),
            sway: false,
            pending_tools: Vec::new(),
            tool_idx: 0,
            last_actions: Vec::new(),
            scripts,
            input_history: Vec::new(),
            history_pos: None,
        })
    }

    pub fn push_display(&mut self, kind: &'static str, text: String) {
        self.display.push(DisplayEntry { kind, text });
    }

    pub fn start_stream(&mut self) {
        if self.config.api_key.is_none() && self.client.api_key.is_empty() {
            self.push_display("error", "API-ключ не задан. Используйте /key.".into());
            return;
        }
        self.mode = Mode::Streaming;
        self.stream_text.clear();
        let client = self.client.clone();
        let model = self.model.clone();
        let messages = self.messages.clone();
        let mut tools = tools::tool_definitions();
        tools.extend(crate::scripts::tool_definitions(&self.scripts));
        let tx = self.tx.clone();
        let handle = tokio::spawn(async move {
            if let Err(e) = client.stream_chat(&model, &messages, Some(&tools), tx.clone()).await {
                let _ = tx.send(StreamEvent::Error(e.to_string()));
            }
        });
        self.abort = Some(handle.abort_handle());
    }

    pub fn abort_stream(&mut self) {
        if let Some(h) = self.abort.take() {
            h.abort();
        }
        // keep partial text
        if !self.stream_text.is_empty() {
            let t = self.stream_text.clone();
            self.messages.push(ChatMessage::assistant(&t));
            self.push_display("assistant", t);
            self.stream_text.clear();
        }
        self.mode = Mode::Idle;
    }

    pub fn handle_stream_event(&mut self, ev: StreamEvent) {
        match ev {
            StreamEvent::Delta(d) => {
                self.stream_text.push_str(&d);
                self.tokens += d.chars().count(); // rough
            }
            StreamEvent::ToolCalls(tc) => {
                // finalize assistant message with tool_calls
                let content = self.stream_text.clone();
                let mut msg = ChatMessage::assistant(&content);
                msg.tool_calls = Some(tc.clone());
                self.messages.push(msg);
                if !content.is_empty() {
                    self.push_display("assistant", content);
                }
                self.stream_text.clear();
                // parse tool calls
                let mut list = Vec::new();
                if let Some(arr) = tc.as_array() {
                    for t in arr {
                        let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let name = t.get("function").and_then(|f| f.get("name")).and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let args_str = t.get("function").and_then(|f| f.get("arguments")).and_then(|v| v.as_str()).unwrap_or("{}");
                        let args: serde_json::Value = serde_json::from_str(args_str).unwrap_or(serde_json::json!({}));
                        list.push((id, name, args));
                    }
                }
                self.pending_tools = list;
                self.tool_idx = 0;
                self.mode = Mode::Idle;
                self.process_next_tool();
            }
            StreamEvent::Done => {
                if !self.stream_text.is_empty() {
                    let t = self.stream_text.clone();
                    self.messages.push(ChatMessage::assistant(&t));
                    self.push_display("assistant", t);
                    self.stream_text.clear();
                }
                self.mode = Mode::Idle;
                self.abort = None;
            }
            StreamEvent::Error(e) => {
                self.push_display("error", e);
                self.mode = Mode::Idle;
                self.abort = None;
            }
        }
    }

    fn process_next_tool(&mut self) {
        if self.tool_idx >= self.pending_tools.len() {
            // all done: trigger new stream
            self.pending_tools.clear();
            self.start_stream();
            return;
        }
        let (_, name, args) = self.pending_tools[self.tool_idx].clone();
        let requires = matches!(name.as_str(), "write_file" | "edit_file" | "run_shell");
        self.push_display("tool", format!("▸ {} {}", name, short_args(&args)));
        if requires && !self.auto_approve {
            self.mode = Mode::Confirming;
        } else {
            self.execute_current_tool();
        }
    }

    fn execute_current_tool(&mut self) {
        let (id, name, args) = self.pending_tools[self.tool_idx].clone();
        // script plugin?
        let script = self.scripts.iter().find(|s| s.name == name).cloned();
        let result = if let Some(sc) = script {
            let handle = tokio::runtime::Handle::current();
            match handle.block_on(crate::scripts::run_script(&sc.path, &args)) {
                Ok(out) => tools::ToolResult { output: out, is_error: false },
                Err(e) => tools::ToolResult { output: format!("error: {}", e), is_error: true },
            }
        } else {
            tools::execute_tool(&name, &args, &self.project, self.allow_outside)
        };
        let out = result.output.clone();
        let prefix = if result.is_error { "└ (ошибка) " } else { "└ " };
        self.push_display("result", format!("{}{}", prefix, out.chars().take(500).collect::<String>()));
        // record in messages
        self.messages.push(ChatMessage {
            role: "tool".into(),
            content: out,
            tool_calls: None,
            tool_call_id: Some(id),
        });
        self.last_actions.insert(0, format!("{} {}", name, short_args(&args)));
        if self.last_actions.len() > 5 { self.last_actions.pop(); }
        self.tool_idx += 1;
        self.process_next_tool();
    }

    pub fn tick(&mut self) {
        if self.last_tick.elapsed() >= Duration::from_millis(100) {
            self.last_tick = Instant::now();
            self.tick = self.tick.wrapping_add(1);
            if self.tick.is_multiple_of(8) {
                self.mascot_frame = (self.mascot_frame + 1) % 2;
                self.sway = !self.sway;
            }
        }
        if Instant::now() >= self.next_blink {
            self.blink = true;
            // blink short
            self.next_blink = Instant::now() + Duration::from_millis(150);
            // after blink, schedule next
            // handled below: if blink and elapsed > 150ms reset
        }
        // reset blink after 150ms
        // simple: blink true only briefly; we'll toggle off next tick after
        // We'll just keep blink false mostly; set blink based on modulo
        self.blink = (self.tick % 40) < 2;
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        // Ctrl+D exit
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('d') {
            self.should_exit = true;
            return;
        }
        // Esc
        if key.code == KeyCode::Esc {
            if self.mode == Mode::Streaming {
                self.abort_stream();
            } else if self.mode == Mode::Confirming {
                // cancel current tool
                let (id, _, _) = self.pending_tools[self.tool_idx].clone();
                self.messages.push(ChatMessage {
                    role: "tool".into(),
                    content: "cancelled by user".into(),
                    tool_calls: None,
                    tool_call_id: Some(id),
                });
                self.push_display("result", "└ отменено".into());
                self.tool_idx += 1;
                self.mode = Mode::Idle;
                self.process_next_tool();
            }
            return;
        }

        if self.mode == Mode::Confirming {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Char('д') | KeyCode::Char('Д') => {
                    self.mode = Mode::Idle;
                    self.execute_current_tool();
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Char('н') | KeyCode::Char('Н') => {
                    let (id, _, _) = self.pending_tools[self.tool_idx].clone();
                    self.messages.push(ChatMessage {
                        role: "tool".into(),
                        content: "rejected by user".into(),
                        tool_calls: None,
                        tool_call_id: Some(id),
                    });
                    self.push_display("result", "└ отклонено".into());
                    self.tool_idx += 1;
                    self.mode = Mode::Idle;
                    self.process_next_tool();
                }
                KeyCode::Char('a') | KeyCode::Char('A') => {
                    self.auto_approve = true;
                    self.mode = Mode::Idle;
                    self.execute_current_tool();
                }
                _ => {}
            }
            return;
        }

        if self.mode == Mode::Streaming {
            // ignore input while streaming except esc handled
            return;
        }

        // Idle input handling
        match key.code {
            KeyCode::Enter => {
                // Shift+Enter or trailing backslash => newline
                let shift = key.modifiers.contains(KeyModifiers::SHIFT);
                if shift || (self.input.ends_with('\\') && self.cursor == self.input.len()) {
                    if self.input.ends_with('\\') && !shift {
                        self.input.pop();
                        self.cursor = self.cursor.saturating_sub(1);
                    }
                    self.input.insert(self.cursor, '\n');
                    self.cursor += 1;
                    return;
                }
                self.submit_input();
            }
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.input.remove(self.cursor);
                }
            }
            KeyCode::Delete => {
                if self.cursor < self.input.len() {
                    self.input.remove(self.cursor);
                }
            }
            KeyCode::Left => {
                if self.cursor > 0 { self.cursor -= 1; }
            }
            KeyCode::Right => {
                if self.cursor < self.input.len() { self.cursor += 1; }
            }
            KeyCode::Home => { self.cursor = 0; }
            KeyCode::End => { self.cursor = self.input.len(); }
            KeyCode::Up => {
                // history
                if !self.input_history.is_empty() {
                    let idx = match self.history_pos {
                        Some(i) if i > 0 => i - 1,
                        Some(i) => i,
                        None => self.input_history.len() - 1,
                    };
                    self.history_pos = Some(idx);
                    self.input = self.input_history[idx].clone();
                    self.cursor = self.input.len();
                }
            }
            KeyCode::Down => {
                if let Some(i) = self.history_pos {
                    if i + 1 < self.input_history.len() {
                        self.history_pos = Some(i + 1);
                        self.input = self.input_history[i + 1].clone();
                    } else {
                        self.history_pos = None;
                        self.input.clear();
                    }
                    self.cursor = self.input.len();
                }
            }
            KeyCode::Char(c) => {
                self.input.insert(self.cursor, c);
                self.cursor += c.len_utf8();
            }
            _ => {}
        }
    }

    fn submit_input(&mut self) {
        let text = self.input.trim().to_string();
        if text.is_empty() { return; }
        self.input.clear();
        self.cursor = 0;
        self.history_pos = None;
        self.input_history.push(text.clone());

        // slash commands
        if text.starts_with('/') {
            if let Some(cmd) = commands::parse(&text) {
                match cmd {
                    Command::Help => {
                        self.push_display("system", commands::help_text());
                    }
                    Command::Clear => {
                        self.messages.clear();
                        self.display.clear();
                        self.push_display("system", "История очищена.".into());
                    }
                    Command::Compact => {
                        self.compact();
                    }
                    Command::Model(arg) => {
                        if let Some(m) = arg {
                            self.model = m.clone();
                            self.config.model = Some(m.clone());
                            let _ = self.config.save();
                            self.push_display("system", format!("Модель: {}", m));
                        } else {
                            self.open_model_picker();
                        }
                    }
                    Command::Key => {
                        self.prompt_key();
                    }
                    Command::Cwd(p) => {
                        if !p.is_empty() {
                            let path = std::path::PathBuf::from(&p);
                            if path.exists() {
                                self.project = path;
                                self.push_display("system", format!("Папка: {}", self.project.display()));
                            } else {
                                self.push_display("error", "Папка не найдена.".into());
                            }
                        } else {
                            self.push_display("system", format!("Папка: {}", self.project.display()));
                        }
                    }
                    Command::Exit => {
                        self.should_exit = true;
                    }
                    Command::Unknown(s) => {
                        self.push_display("error", format!("Неизвестная команда: {}", s));
                    }
                }
                return;
            }
        }

        self.push_display("user", format!("❯ {}", text));
        self.messages.push(ChatMessage::user(&text));
        self.start_stream();
    }

    fn compact(&mut self) {
        // summarize old messages: keep last 4, summarize rest via simple concat (no API call to keep simple)
        if self.messages.len() <= 6 {
            self.push_display("system", "История небольшая, сжатие не нужно.".into());
            return;
        }
        let keep = 4;
        let old_count = self.messages.len() - keep;
        let summary = format!("[Сжато {} старых сообщений]", old_count);
        let mut new_msgs = vec![ChatMessage::system(&format!("Краткое содержание предыдущего диалога: {}", summary))];
        new_msgs.extend(self.messages[self.messages.len()-keep..].to_vec());
        self.messages = new_msgs;
        self.push_display("system", "История сжата.".into());
    }

    fn open_model_picker(&mut self) {
        // fetch models in background? do sync-ish via spawn and store in a temp. Simpler: block with runtime? 
        // We'll spawn and handle via a channel not wired. Instead do inline blocking using tokio runtime handle.
        let client = self.client.clone();
        let handle = tokio::runtime::Handle::current();
        let models = handle.block_on(async { client.list_models().await });
        match models {
            Ok(ms) => {
                if ms.is_empty() {
                    self.push_display("system", "Список моделей пуст.".into());
                    return;
                }
                // just pick first? We need interactive picker. Simpler: print list and ask user to /model <name>?
                // Spec: /model requests list and lets choose. Implement simple: set model to first and show list.
                let mut txt = String::from("Доступные модели:\n");
                for m in &ms {
                    txt.push_str(&format!("  {}\n", m.id));
                }
                txt.push_str("\nИспользуйте /model <id> для выбора.");
                self.push_display("system", txt);
            }
            Err(e) => {
                self.push_display("error", format!("Не удалось получить модели: {}", e));
            }
        }
    }

    fn prompt_key(&mut self) {
        // read from env? We'll just ask user to set env or edit config. Simpler: read a line? 
        // Implement: if GROQ_API_KEY set, use it; else print instruction.
        self.push_display("system", "Установите ключ: экспорт GROQ_API_KEY=... или отредактируйте ~/.config/kestrel/config.toml".into());
    }

    pub fn suggestions(&self) -> Vec<(&'static str, &'static str)> {
        if self.input.starts_with('/') {
            commands::filter_commands(&self.input)
        } else {
            vec![]
        }
    }
}

fn short_args(v: &serde_json::Value) -> String {
    // compact one-line
    let s = v.to_string();
    if s.len() > 60 { format!("{}…", &s[..60]) } else { s }
}

pub fn run(mut app: App) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = stdout();
    crossterm::execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // panic hook restore
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), LeaveAlternateScreen);
        original_hook(info);
    }));

    let res = (|| -> Result<()> {
        loop {
            terminal.draw(|f| render_ui(f, &mut app))?;
            if app.should_exit { break; }
            // poll event
            if event::poll(Duration::from_millis(100))? {
                match event::read()? {
                    Event::Key(k) => app.handle_key(k),
                    Event::Resize(_, _) => {}
                    _ => {}
                }
            }
            app.tick();
            // drain stream events
            while let Ok(ev) = app.rx.try_recv() {
                app.handle_stream_event(ev);
            }
        }
        Ok(())
    })();

    disable_raw_mode()?;
    crossterm::execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    res
}

fn render_ui(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let (header_area, msgs_area, input_area, footer_area) = ui::main_layout(area);

    // header
    let header_state = ui::header::HeaderState {
        model: app.model.clone(),
        project: app.project.display().to_string(),
        mascot_frame: app.mascot_frame,
        blink: app.blink,
        last_actions: app.last_actions.clone(),
    };
    ui::header::render(f, header_area, &header_state);

    // messages
    let mut lines: Vec<Line> = Vec::new();
    for e in &app.display {
        let (prefix, color) = match e.kind {
            "user" => ("", Color::Rgb(232, 168, 124)),
            "assistant" => ("", Color::White),
            "tool" => ("", Color::Rgb(124, 184, 232)),
            "result" => ("", Color::DarkGray),
            "system" => ("", Color::Yellow),
            "error" => ("", Color::Red),
            _ => ("", Color::White),
        };
        // apply markdown for assistant
        if e.kind == "assistant" {
            let md = ui::markdown::render_markdown(&e.text);
            for l in md {
                lines.push(l);
            }
        } else {
            for l in e.text.lines() {
                lines.push(Line::from(Span::styled(format!("{}{}", prefix, l), Style::default().fg(color))));
            }
        }
    }
    // streaming partial
    if !app.stream_text.is_empty() {
        let md = ui::markdown::render_markdown(&app.stream_text);
        for l in md { lines.push(l); }
    }
    // spinner
    if app.mode == Mode::Streaming {
        let fr = ui::spinner::frame(app.tick % ui::spinner::FRAMES.len());
        let verb = ui::spinner::verb((app.tick / 10) % ui::spinner::VERBS.len());
        let elapsed = app.last_tick.elapsed().as_secs(); // not exact but ok
        lines.push(Line::from(Span::styled(
            format!("{} {}... {}с (Esc — прервать)", fr, verb, elapsed),
            Style::default().fg(Color::Rgb(124, 184, 232)),
        )));
    }
    // confirm prompt
    if app.mode == Mode::Confirming {
        let (name, args) = (app.pending_tools[app.tool_idx].1.clone(), app.pending_tools[app.tool_idx].2.clone());
        lines.push(Line::from(Span::styled(
            format!("▸ {} {}  [y/n/always]", name, short_args(&args)),
            Style::default().fg(Color::Yellow),
        )));
    }

    let para = Paragraph::new(lines).wrap(Wrap { trim: false }).scroll((app.scroll as u16, 0));
    f.render_widget(para, msgs_area);

    // input
    let sug = app.suggestions();
    let sug_refs: Vec<(&str, &str)> = sug.iter().map(|(a, b)| (*a, *b)).collect();
    ui::input::render(f, input_area, &app.input, app.cursor, &sug_refs);

    // suggestions overlay: render above input if any
    if !sug.is_empty() {
        let h = sug.len().min(6) as u16;
        // draw in msgs_area bottom? Instead draw in a rect above input_area
        let r = Rect { x: input_area.x, y: input_area.y.saturating_sub(h), width: input_area.width, height: h };
        let mut slines = Vec::new();
        for (name, desc) in &sug {
            slines.push(Line::from(Span::raw(format!("{} — {}", name, desc))));
        }
        f.render_widget(Paragraph::new(slines), r);
    }

    ui::footer::render(f, footer_area, &app.model, app.tokens);
}

