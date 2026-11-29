use std::{env, path::PathBuf};

use backend::{DataProvider, Entry};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use tui_textarea::{CursorMove, TextArea};

use crate::app::{App, export::ExportTarget, keymap::Input};

use super::{PopupReturn, Styles, ui_functions::menu_key_style};

type ExportPopupInputReturn = PopupReturn<(ExportTarget, Option<u32>, ExportFormat)>;

const DEFAULT_FILE_NAME: &str = "mjournal_export.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    Default,
    DayOneZip,
    DayOneJson,
}

pub struct ExportPopup<'a> {
    path_txt: TextArea<'a>,
    path_err_msg: String,
    entry_id: Option<u32>,
    paragraph_text: String,
    replacement: Option<ExportTarget>,
    plaintext_confirmation: Option<ExportTarget>,
    protected_selection: bool,
    format: ExportFormat,
    suggested_path: Option<PathBuf>,
}

impl ExportPopup<'_> {
    pub fn create_entry_content<D: DataProvider>(
        entry: &Entry,
        app: &App<D>,
    ) -> anyhow::Result<Self> {
        let mut default_path = if let Some(path) = &app.settings.export.default_path {
            path.clone()
        } else {
            env::current_dir()?
        };

        let suggested = default_path.is_dir() || has_trailing_separator(&default_path);
        if suggested {
            default_path.push(suggested_filename(entry));
        }

        let mut path_txt = TextArea::new(vec![default_path.to_string_lossy().to_string()]);
        path_txt.move_cursor(CursorMove::End);

        let paragraph_text = format!("Entry: {}", entry.title);

        let mut export_popup = ExportPopup {
            path_txt,
            path_err_msg: String::default(),
            entry_id: Some(entry.id),
            paragraph_text,
            replacement: None,
            plaintext_confirmation: None,
            protected_selection: false,
            format: ExportFormat::Default,
            suggested_path: suggested.then_some(default_path),
        };

        export_popup.validate_path();

        Ok(export_popup)
    }

    pub fn create_multi_select<D: DataProvider>(app: &App<D>) -> anyhow::Result<Self> {
        let mut default_path = if let Some(path) = &app.settings.export.default_path {
            path.clone()
        } else {
            env::current_dir()?
        };

        let suggested = default_path.is_dir() || has_trailing_separator(&default_path);
        if suggested {
            default_path.push(DEFAULT_FILE_NAME);
        }

        let mut path_txt = TextArea::new(vec![default_path.to_string_lossy().to_string()]);
        path_txt.move_cursor(CursorMove::End);

        let paragraph_text = format!("Export the selected {} entries", app.selected_entries.len());

        let mut export_popup = ExportPopup {
            path_txt,
            path_err_msg: String::default(),
            entry_id: None,
            paragraph_text,
            replacement: None,
            plaintext_confirmation: None,
            protected_selection: app.selected_entries.iter().any(|id| app.is_protected(*id)),
            format: ExportFormat::Default,
            suggested_path: suggested.then_some(default_path),
        };

        export_popup.validate_path();

        Ok(export_popup)
    }

    fn validate_path(&mut self) {
        let path = self
            .path_txt
            .lines()
            .first()
            .expect("Path Textbox should always have one line");

        let required_extension = match self.format {
            ExportFormat::Default => None,
            ExportFormat::DayOneZip => Some("zip"),
            ExportFormat::DayOneJson => Some("json"),
        };
        if path.is_empty() {
            self.path_err_msg = "Path can't be empty".into();
        } else if let Some(required) = required_extension
            && !std::path::Path::new(path)
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case(required))
        {
            self.path_err_msg = format!("Use a .{required} filename");
        } else {
            self.path_err_msg.clear();
        }
    }

    fn is_input_valid(&self) -> bool {
        self.path_err_msg.is_empty()
    }

    fn is_multi_select_mode(&self) -> bool {
        self.entry_id.is_none()
    }

    pub fn render_widget(&mut self, frame: &mut Frame, bounds: Rect, styles: &Styles) {
        let title = if self.is_multi_select_mode() {
            "Export entries"
        } else {
            "Export entry"
        };
        let message = if self.plaintext_confirmation.is_some() {
            "Export protected entries as plaintext? The exported file will not be encrypted."
        } else if self.replacement.is_some() {
            "This file already exists. Replace it?"
        } else {
            self.paragraph_text.as_str()
        };
        let format_name = match self.format {
            ExportFormat::Default if self.is_multi_select_mode() => "MynaJournal JSON",
            ExportFormat::Default => "Body text",
            ExportFormat::DayOneZip => "Day One ZIP",
            ExportFormat::DayOneJson => "Day One JSON",
        };
        let intro = Paragraph::new(message).wrap(Wrap { trim: false });
        let format = Paragraph::new(Line::from(vec![
            Span::raw("Format: "),
            Span::styled(format_name, menu_key_style()),
        ]))
        .wrap(Wrap { trim: false });
        let warning = Paragraph::new(if self.format == ExportFormat::Default {
            ""
        } else {
            "Day One exports are not encrypted."
        })
        .wrap(Wrap { trim: false });
        let footer = Paragraph::new(self.footer())
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: false });
        let width = ((u32::from(bounds.width) * 70 / 100) as u16).max(bounds.width.min(48));
        let horizontal_margin = if width >= 60 { 3 } else { 1 };
        let inner_width = width.saturating_sub(horizontal_margin * 2).max(1);
        let intro_height = intro.line_count(inner_width).min(3) as u16;
        let format_height = format.line_count(inner_width).min(2) as u16;
        let warning_height = if self.format == ExportFormat::Default {
            0
        } else {
            warning.line_count(inner_width).min(3) as u16
        };
        let footer_height = footer.line_count(inner_width).min(4) as u16;
        let height =
            (intro_height + format_height + warning_height + footer_height + 8).min(bounds.height);
        let area = Rect::new(
            bounds.x + (bounds.width - width) / 2,
            bounds.y + (bounds.height - height) / 2,
            width,
            height,
        );
        frame.render_widget(Clear, area);
        frame.render_widget(Block::default().borders(Borders::ALL).title(title), area);
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(intro_height),
                Constraint::Length(1),
                Constraint::Length(format_height),
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Length(warning_height),
                Constraint::Length(1),
                Constraint::Length(footer_height),
            ])
            .split(area.inner(Margin::new(horizontal_margin, 1)));
        frame.render_widget(intro, chunks[0]);
        frame.render_widget(format, chunks[2]);
        frame.render_widget(warning, chunks[5]);
        frame.render_widget(footer, chunks[7]);

        let (block_style, cursor_style, path_title) = if self.path_err_msg.is_empty() {
            (
                Style::from(styles.general.input_block_active),
                Style::from(styles.general.input_cursor_active),
                "Path".to_owned(),
            )
        } else {
            (
                Style::from(styles.general.input_block_invalid),
                Style::from(styles.general.input_cursor_invalid),
                format!("Path: {}", self.path_err_msg),
            )
        };
        self.path_txt.set_style(block_style);
        self.path_txt.set_cursor_style(cursor_style);
        self.path_txt.set_block(
            Block::default()
                .borders(Borders::ALL)
                .style(block_style)
                .title(path_title),
        );
        self.path_txt.set_cursor_line_style(Style::default());
        frame.render_widget(&self.path_txt, chunks[4]);
    }

    fn footer(&self) -> Line<'static> {
        let command = menu_key_style();
        if self.replacement.is_some() || self.plaintext_confirmation.is_some() {
            return Line::from(vec![
                Span::raw(if self.plaintext_confirmation.is_some() {
                    "Export plaintext: "
                } else {
                    "Replace file: "
                }),
                Span::styled("y", command),
                Span::raw(" | Go back: "),
                Span::styled("n", command),
                Span::raw(", "),
                Span::styled("Esc", command),
                Span::raw(" | Cancel: "),
                Span::styled("<Ctrl-c>", command),
            ]);
        }
        Line::from(vec![
            Span::raw("Format: "),
            Span::styled("Tab", command),
            Span::raw(" | Confirm: "),
            Span::styled("Enter", command),
            Span::raw(", "),
            Span::styled("<Ctrl-m>", command),
            Span::raw(" | Cancel: "),
            Span::styled("Esc", command),
            Span::raw(", "),
            Span::styled("<Ctrl-c>", command),
        ])
    }

    fn cycle_format(&mut self, backwards: bool) {
        self.format = match (self.format, backwards) {
            (ExportFormat::Default, false) | (ExportFormat::DayOneJson, true) => {
                ExportFormat::DayOneZip
            }
            (ExportFormat::DayOneZip, false) | (ExportFormat::Default, true) => {
                ExportFormat::DayOneJson
            }
            _ => ExportFormat::Default,
        };
        if let Some(original) = &self.suggested_path {
            let path = match self.format {
                ExportFormat::Default => original.clone(),
                ExportFormat::DayOneZip | ExportFormat::DayOneJson => {
                    let stem = original.file_stem().unwrap_or_default().to_string_lossy();
                    let extension = if self.format == ExportFormat::DayOneZip {
                        "zip"
                    } else {
                        "json"
                    };
                    original.with_file_name(format!("{stem}_day_one.{extension}"))
                }
            };
            self.path_txt = TextArea::new(vec![path.to_string_lossy().into_owned()]);
            self.path_txt.move_cursor(CursorMove::End);
        }
        self.validate_path();
    }

    fn confirm_plaintext(&mut self, target: ExportTarget) -> ExportPopupInputReturn {
        if self.format != ExportFormat::Default && self.protected_selection {
            self.plaintext_confirmation = Some(target);
            ExportPopupInputReturn::KeepPopup
        } else {
            ExportPopupInputReturn::Apply((target, self.entry_id, self.format))
        }
    }

    pub fn handle_input(&mut self, input: &Input) -> ExportPopupInputReturn {
        if self.plaintext_confirmation.is_some() {
            return match input.key_code {
                KeyCode::Char('y') if input.modifiers.is_empty() => {
                    ExportPopupInputReturn::Apply((
                        self.plaintext_confirmation.take().unwrap(),
                        self.entry_id,
                        self.format,
                    ))
                }
                KeyCode::Char('n') | KeyCode::Esc => {
                    self.plaintext_confirmation = None;
                    ExportPopupInputReturn::KeepPopup
                }
                KeyCode::Char('c') if input.modifiers.contains(KeyModifiers::CONTROL) => {
                    ExportPopupInputReturn::Cancel
                }
                _ => ExportPopupInputReturn::KeepPopup,
            };
        }
        if self.replacement.is_some() {
            return match input.key_code {
                KeyCode::Char('y') if input.modifiers.is_empty() => {
                    let target = self.replacement.take().unwrap();
                    self.confirm_plaintext(target)
                }
                KeyCode::Char('n') | KeyCode::Esc => {
                    self.replacement = None;
                    ExportPopupInputReturn::KeepPopup
                }
                KeyCode::Char('c') if input.modifiers.contains(KeyModifiers::CONTROL) => {
                    ExportPopupInputReturn::Cancel
                }
                _ => ExportPopupInputReturn::KeepPopup,
            };
        }
        let has_ctrl = input.modifiers.contains(KeyModifiers::CONTROL);
        match input.key_code {
            KeyCode::Esc => ExportPopupInputReturn::Cancel,
            KeyCode::Char('c') if has_ctrl => ExportPopupInputReturn::Cancel,
            KeyCode::Enter => self.handle_confirm(),
            KeyCode::Char('m') if has_ctrl => self.handle_confirm(),
            KeyCode::Tab | KeyCode::BackTab => {
                self.cycle_format(
                    input.key_code == KeyCode::BackTab
                        || input.modifiers.contains(KeyModifiers::SHIFT),
                );
                ExportPopupInputReturn::KeepPopup
            }
            _ => {
                let previous = self.path_txt.lines().to_owned();
                if self.path_txt.input(KeyEvent::from(input)) {
                    if self.path_txt.lines() != previous {
                        self.suggested_path = None;
                    }
                    self.validate_path();
                }
                ExportPopupInputReturn::KeepPopup
            }
        }
    }

    fn handle_confirm(&mut self) -> ExportPopupInputReturn {
        self.validate_path();
        if !self.is_input_valid() {
            return ExportPopupInputReturn::KeepPopup;
        }

        let path: PathBuf = self
            .path_txt
            .lines()
            .first()
            .expect("Path Textbox should always have one line")
            .parse()
            .expect("PathBuf from string should never fail");

        match ExportTarget::inspect(path) {
            Ok(target) if target.replaces_file() => {
                self.replacement = Some(target);
                ExportPopupInputReturn::KeepPopup
            }
            Ok(target) => self.confirm_plaintext(target),
            Err(error) => {
                self.path_err_msg = error.to_string();
                ExportPopupInputReturn::KeepPopup
            }
        }
    }
}

fn has_trailing_separator(path: &std::path::Path) -> bool {
    let text = path.as_os_str().to_string_lossy();
    text.ends_with(std::path::MAIN_SEPARATOR)
}

fn suggested_filename(entry: &Entry) -> String {
    let mut name = String::new();
    for ch in entry.title.chars() {
        let ch = if ch.is_control() || matches!(ch, '/' | '\\' | ':') {
            '_'
        } else {
            ch
        };
        if name.len() + ch.len_utf8() > 180 {
            break;
        }
        name.push(ch);
    }
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        format!("entry_{}.txt", entry.id)
    } else {
        format!("{name}.txt")
    }
}

#[cfg(test)]
mod tests;
