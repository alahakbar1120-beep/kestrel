use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

pub fn render_markdown(text: &str) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_buf = String::new();

    let ss = SyntaxSet::load_defaults_newlines();
    let ts = ThemeSet::load_defaults();

    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if in_code {
                // flush code
                flush_code(&mut lines, &code_buf, &code_lang, &ss, &ts);
                code_buf.clear();
                in_code = false;
            } else {
                in_code = true;
                code_lang = line.trim_start().trim_start_matches('`').trim().to_string();
            }
            continue;
        }
        if in_code {
            code_buf.push_str(line);
            code_buf.push('\n');
        } else {
            lines.push(Line::from(Span::raw(line.to_string())));
        }
    }
    if in_code {
        flush_code(&mut lines, &code_buf, &code_lang, &ss, &ts);
    }
    lines
}

fn flush_code(lines: &mut Vec<Line<'static>>, buf: &str, lang: &str, ss: &SyntaxSet, ts: &ThemeSet) {
    let syntax = ss.find_syntax_by_extension(if lang.is_empty() { "txt" } else { lang })
        .or_else(|| ss.find_syntax_by_name(lang))
        .unwrap_or_else(|| ss.find_syntax_plain_text());
    let mut h = HighlightLines::new(syntax, &ts.themes["base16-ocean-dark"]);
    for line in LinesWithEndings::from(buf) {
        let ranges = h.highlight_line(line, ss).unwrap_or_default();
        let mut spans = Vec::new();
        for (style, text) in ranges {
            let fg = Color::Rgb(style.foreground.r, style.foreground.g, style.foreground.b);
            spans.push(Span::styled(text.trim_end_matches('\n').to_string(), Style::default().fg(fg)));
        }
        lines.push(Line::from(spans));
    }
}
