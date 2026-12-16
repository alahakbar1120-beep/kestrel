use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, input: &str, cursor: usize, suggestions: &[(&str, &str)]) {
    // top and bottom horizontal lines via borders top+bottom
    let block = Block::default()
        .borders(Borders::TOP | Borders::BOTTOM)
        .border_style(Style::default().fg(Color::Rgb(232, 168, 124)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    // cursor marker
    let before = &input[..cursor.min(input.len())];
    let after = &input[cursor.min(input.len())..];
    let line = Line::from(vec![
        Span::raw(before),
        Span::styled("█", Style::default().add_modifier(Modifier::SLOW_BLINK)),
        Span::raw(after),
    ]);
    let para = Paragraph::new(line);
    frame.render_widget(para, inner);

    // suggestions overlay above input area? render as separate handled by caller if needed
    let _ = suggestions;
}
