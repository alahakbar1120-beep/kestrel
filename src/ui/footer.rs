use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, model: &str, tokens: usize) {
    let left = "? справка · Esc прервать · Ctrl+D выход";
    let right = format!("{} · {} ток.", model, tokens);
    let width = area.width as usize;
    let pad = width.saturating_sub(left.chars().count() + right.chars().count());
    let line = Line::from(vec![
        Span::raw(left),
        Span::raw(" ".repeat(pad)),
        Span::styled(right, Style::default().fg(Color::Rgb(124, 184, 232))),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}
