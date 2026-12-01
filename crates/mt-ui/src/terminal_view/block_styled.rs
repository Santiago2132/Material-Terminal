//! ANSI TrueColor `StyledText` builder and empty-state Welcome card for Block Mode.

use crate::theme::UiTheme;
use gpui::prelude::FluentBuilder;
use gpui::{
    FontStyle, FontWeight, HighlightStyle, IntoElement, ParentElement, SharedString, Styled,
    StyledText, UnderlineStyle, div, px,
};
use mt_core::ThemeTokens;
use mt_vt::CommandBlock;
use std::ops::Range;

pub(super) const MAX_RENDERED_LINES_PER_BLOCK: usize = 350;

pub(super) fn render_welcome_card(
    cwd: &str,
    branch: Option<&str>,
    shell_prog: &str,
    mono: String,
    font_sz: f32,
    t: UiTheme,
) -> impl IntoElement {
    div()
        .relative()
        .rounded(px(10.0))
        .bg(t.surface_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .pl(px(16.0))
        .pr(px(14.0))
        .py(px(12.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .absolute()
                .left(px(0.0))
                .top(px(10.0))
                .bottom(px(10.0))
                .w(px(3.0))
                .rounded_r(px(2.0))
                .bg(t.accent),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.accent)
                        .child(cwd.to_string()),
                )
                .when_some(branch, |el, b| {
                    el.child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(5.0))
                            .bg(t.surface_raised)
                            .font_family(mono.clone())
                            .text_size(px(11.0))
                            .text_color(t.fg_muted)
                            .child(format!("git:{b}")),
                    )
                }),
        )
        .child(
            div()
                .font_family(mono.clone())
                .text_size(px(font_sz))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.fg)
                .child(format!("> Material Terminal Ready ({shell_prog}) · Native GPU")),
        )
        .child(
            div()
                .font_family(mono)
                .text_size(px((font_sz - 1.0).max(11.0)))
                .text_color(t.fg_muted)
                .child("Cmd+K Palette · Cmd+D Split · Cmd+Shift+M Blocks/Stream · Cmd+B Sidebar · Cmd+Shift+E Files · Cmd+Shift+G Changes"),
        )
}

pub(super) fn build_block_output_styled_text(
    block: &CommandBlock,
    theme: &UiTheme,
    tokens: &ThemeTokens,
    search_query_lower: &str,
) -> StyledText {
    let total = block.visible_line_count();
    let start_line = total.saturating_sub(MAX_RENDERED_LINES_PER_BLOCK);
    let mut text = String::new();
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();

    for (rel_idx, line) in block
        .output_lines
        .iter()
        .skip(start_line)
        .take(total - start_line)
        .enumerate()
    {
        if rel_idx > 0 {
            text.push('\n');
        }
        for span in line.spans() {
            let span_start = text.len();
            text.push_str(&span.text);
            let span_end = text.len();
            let (fg, bg) = theme.resolve_cell_colors(span.style, tokens);
            let hs = HighlightStyle {
                color: Some(fg),
                font_weight: span.style.is_bold().then_some(FontWeight::BOLD),
                font_style: span.style.is_italic().then_some(FontStyle::Italic),
                background_color: bg,
                underline: span.style.is_underline().then(|| UnderlineStyle {
                    thickness: px(1.0),
                    color: Some(fg),
                    wavy: false,
                }),
                ..Default::default()
            };
            highlights.push((span_start..span_end, hs));
        }
    }

    if !search_query_lower.is_empty() {
        let lower = text.to_ascii_lowercase();
        if lower.len() == text.len() {
            let mut pos = 0;
            while let Some(idx) = lower[pos..].find(search_query_lower) {
                let s = pos + idx;
                let e = s + search_query_lower.len();
                highlights.push((
                    s..e,
                    HighlightStyle {
                        color: Some(theme.accent_fg),
                        background_color: Some(theme.attention),
                        ..Default::default()
                    },
                ));
                pos = e;
            }
            highlights.sort_by_key(|(r, _)| r.start);
        }
    }

    StyledText::new(SharedString::from(text)).with_highlights(highlights)
}
