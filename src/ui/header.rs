use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

pub struct HeaderState {
    pub model: String,
    pub project: String,
    pub mascot_frame: usize,
    pub blink: bool,
    pub last_actions: Vec<String>,
}

pub fn render(frame: &mut Frame, area: Rect, st: &HeaderState) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(232, 168, 124)))
        .title(Span::styled(" Kestrel ", Style::default().fg(Color::Rgb(232, 168, 124)).add_modifier(Modifier::BOLD)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner);

    // left: greeting + mascot
    let mascot = mascot_art(st.mascot_frame, st.blink);
    let mut left_lines: Vec<Line> = Vec::new();
    let greet = Span::styled("Привет! Я Kestrel — твой помощник в коде.", Style::default().fg(Color::Rgb(232, 168, 124)));
    left_lines.push(Line::from(greet));
    for l in mascot {
        left_lines.push(Line::from(Span::raw(l)));
    }
    let left = Paragraph::new(left_lines);
    frame.render_widget(left, cols[0]);

    // right: model, project, last actions
    let mut right_lines: Vec<Line> = Vec::new();
    right_lines.push(Line::from(vec![Span::styled("Модель: ", Style::default().fg(Color::Rgb(124, 184, 232))), Span::raw(&st.model)]));
    right_lines.push(Line::from(vec![Span::styled("Папка: ", Style::default().fg(Color::Rgb(124, 184, 232))), Span::raw(&st.project)]));
    right_lines.push(Line::from(Span::styled("Последние действия:", Style::default().fg(Color::Rgb(124, 184, 232)))));
    for a in st.last_actions.iter().take(2) {
        right_lines.push(Line::from(Span::raw(format!("  {}", a))));
    }
    let right = Paragraph::new(right_lines);
    frame.render_widget(right, cols[1]);
}

fn mascot_art(frame: usize, blink: bool) -> Vec<String> {
    // small owl from blocks
    let eyes = if blink { "--" } else { "oo" };
    let sway = if frame.is_multiple_of(2) { " " } else { "" };
    vec![
        format!("{}  /\\_/\\  ", sway),
        format!("{} ( {} ) ", sway, eyes),
        format!("{}  >^<   ", sway),
    ]
}
