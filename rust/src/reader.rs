use super::*;
use egui::{TextFormat, text::LayoutJob};
use regex::Regex;
use std::sync::LazyLock;
const MINT: C = C::from_rgb(155, 222, 201);
const AMBER: C = C::from_rgb(255, 217, 137);
static LEVEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(TRACE|DEBUG|INFO|WARNING|WARN|ERROR|FATAL)\b").unwrap());
static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\((https?://[^)\s]+)\)").unwrap()
});
fn span(job: &mut LayoutJob, s: &str, font: FontId, color: C) {
    job.append(
        s,
        0.,
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
}
pub fn log_line(line: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(15.);
    if let Some(level) = LEVEL.find(line) {
        span(&mut job, &line[..level.start()], font.clone(), MUTED);
        span(
            &mut job,
            level.as_str(),
            font.clone(),
            match level.as_str() {
                "ERROR" | "FATAL" => ACCENT,
                "WARN" | "WARNING" => AMBER,
                _ => MINT,
            },
        );
        span(&mut job, &line[level.end()..], font, PAPER);
    } else {
        span(&mut job, line, font, PAPER);
    }
    job
}
pub fn notes(ui: &mut egui::Ui, body: &str, display: &egui::FontFamily) {
    let mut code = false;
    for raw in body.lines() {
        let mut line = raw.trim_end();
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            code = !code;
            continue;
        }
        if line.is_empty() {
            ui.add_space(4.);
            continue;
        }
        if code {
            ui.add(egui::Label::new(RichText::new(line).monospace().color(MINT)).wrap());
            continue;
        }
        line = line.trim_start().trim_start_matches('>').trim_start();
        let heading = line.starts_with('#') && line.trim_start_matches('#').starts_with(' ');
        if heading {
            line = line.trim_start_matches('#').trim_start();
            ui.add_space(6.);
        }
        let font = if heading {
            FontId::new(20., display.clone())
        } else {
            FontId::proportional(16.)
        };
        let color = if heading { ACCENT } else { PAPER };
        let mut job = LayoutJob::default();
        if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            span(&mut job, "•  ", font.clone(), ACCENT);
            line = item;
        }
        let mut start = 0;
        for c in INLINE.captures_iter(line) {
            let m = c.get(0).unwrap();
            span(&mut job, &line[start..m.start()], font.clone(), color);
            if let Some(v) = c.get(1) {
                span(
                    &mut job,
                    v.as_str(),
                    FontId::new(font.size, display.clone()),
                    color,
                )
            } else if let Some(v) = c.get(2) {
                span(&mut job, v.as_str(), FontId::monospace(15.), MINT)
            } else {
                span(
                    &mut job,
                    &format!("{} ({})", &c[3], &c[4]),
                    font.clone(),
                    MINT,
                )
            }
            start = m.end();
        }
        span(&mut job, &line[start..], font, color);
        ui.add(egui::Label::new(job).selectable(true).wrap());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlighting_preserves_log_text() {
        for s in [
            "2026-12-11 WARN teste com acentuação",
            "offline-pending 30",
            "ERROR módulo indisponível",
        ] {
            assert_eq!(log_line(s).text, s)
        }
    }
}
