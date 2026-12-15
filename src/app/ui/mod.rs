use backend::DataProvider;
pub use themes::Styles;

use self::{
    config_popup::{ConfigAction, ConfigPopup},
    editor::{Editor, EditorMode},
    entries_list::EntriesList,
    entry_popup::{EntryPopup, EntryPopupInputReturn},
    export_popup::{ExportFormat, ExportPopup},
    filter_popup::FilterPopup,
    footer::{get_footer_height, render_footer},
    fuzz_find::FuzzFindPopup,
    help_popup::{HelpInputInputReturn, HelpPopup},
    msg_box::{MsgBox, MsgBoxActions, MsgBoxType},
    sort_popup::SortPopup,
};

use super::{
    App,
    keymap::{
        Input, Keymap, get_editor_mode_keymaps, get_entries_list_keymaps, get_global_keymaps,
        get_multi_select_keymaps,
    },
    runner::HandleInputReturnType,
};
use anyhow::Result;

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::Color,
    widgets::Paragraph,
};

mod commands;
mod concealment;
#[cfg(test)]
mod concealment_tests;
mod config_handlers;
mod config_popup;
#[cfg(test)]
mod config_tests;
mod divider;
mod editor;
mod empty_note;
mod entries_list;
mod entry_popup;
mod export_popup;
mod filter_popup;
mod footer;
mod fuzz_find;
mod help_popup;
#[cfg(test)]
mod journal_exit_tests;
mod journal_move_handlers;
pub(crate) mod journal_move_popup;
mod journal_security_handlers;
pub mod journal_security_popup;
pub mod journal_selector;
mod msg_box;
mod prompt;
mod security_handlers;
mod security_popup;
#[cfg(test)]
mod security_tests;
#[cfg(test)]
mod selection_tests;
mod sort_popup;
#[cfg(test)]
mod startup_artwork_tests;
mod text_mask;
pub mod themes;
pub mod ui_functions;

pub use commands::UICommand;
pub use msg_box::MsgBoxResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlType {
    EntriesList,
    EntryContentTxt,
}

pub enum Popup<'a> {
    Security(Box<security_popup::SecurityPopup>),
    JournalSecurity(Box<journal_security_popup::JournalSecurityPopup>),
    MoveJournal(Box<journal_move_popup::MoveJournalPopup>),
    Help(Box<HelpPopup>),
    Config(Box<ConfigPopup>),
    Entry(Box<EntryPopup<'a>>),
    MsgBox(Box<MsgBox>),
    Export(Box<ExportPopup<'a>>),
    Filter(Box<FilterPopup<'a>>),
    FuzzFind(Box<FuzzFindPopup<'a>>),
    Sort(Box<SortPopup>),
}

#[derive(Debug, Clone)]
pub enum PopupReturn<T> {
    KeepPopup,
    Cancel,
    Apply(T),
}

pub struct UIComponents<'a> {
    styles: Styles,
    active_theme_id: Option<String>,
    global_keymaps: Vec<Keymap>,
    entries_list_keymaps: Vec<Keymap>,
    editor_keymaps: Vec<Keymap>,
    multi_select_keymaps: Vec<Keymap>,
    entries_list: EntriesList,
    editor: Editor<'a>,
    popup_stack: Vec<Popup<'a>>,
    pub active_control: ControlType,
    pending_command: Option<UICommand>,
    pane_split: Option<divider::PaneSplit>,
    divider_drag: Option<divider::DividerDrag>,
    startup_artwork_visible: bool,
    privacy_shield: bool,
    details_hidden: bool,
    text_mask: Option<text_mask::TextMask>,
    concealed_exit: Option<concealment::ConcealedExit>,
    shielded_popups: Vec<Popup<'a>>,
    lock_all_requested: bool,
    prompt_hidden: bool,
    requested_journal_move: Option<crate::journal_move::MoveRequest>,
}

impl UIComponents<'_> {
    pub fn new(styles: Styles) -> Self {
        let global_keymaps = get_global_keymaps();
        let entries_list_keymaps = get_entries_list_keymaps();
        let editor_keymaps = get_editor_mode_keymaps();
        let multi_select_keymaps = get_multi_select_keymaps();
        let mut entries_list = EntriesList::new();
        let editor = Editor::new();

        let active_control = ControlType::EntriesList;
        entries_list.set_active(true);

        Self {
            styles,
            active_theme_id: Some("tui".into()),
            global_keymaps,
            entries_list_keymaps,
            editor_keymaps,
            multi_select_keymaps,
            entries_list,
            editor,
            popup_stack: Vec::new(),
            active_control,
            pending_command: None,
            pane_split: None,
            divider_drag: None,
            startup_artwork_visible: false,
            privacy_shield: false,
            details_hidden: false,
            text_mask: None,
            concealed_exit: None,
            shielded_popups: Vec::new(),
            lock_all_requested: false,
            prompt_hidden: false,
            requested_journal_move: None,
        }
    }

    pub fn has_popup(&self) -> bool {
        !self.popup_stack.is_empty()
    }

    pub fn journal_conversion_pending(&self) -> bool {
        self.popup_stack.iter().any(
            |popup| matches!(popup, Popup::JournalSecurity(popup) if popup.consolidating_entries()),
        )
    }

    pub fn take_lock_all_request(&mut self) -> bool {
        std::mem::take(&mut self.lock_all_requested)
    }

    pub fn set_active_theme(&mut self, id: Option<String>) {
        self.active_theme_id = id;
    }

    pub fn show_startup_artwork(&mut self) {
        self.change_active_control(ControlType::EntriesList);
        self.startup_artwork_visible = true;
    }

    pub fn dismiss_startup_artwork(&mut self) -> bool {
        std::mem::take(&mut self.startup_artwork_visible)
    }

    pub fn set_current_entry<D: DataProvider>(&mut self, entry_id: Option<u32>, app: &mut App<D>) {
        if entry_id != app.current_entry_id
            && app.settings.security.lock_on_leave
            && let Some(previous) = app.current_entry_id
        {
            app.lock_note(previous);
        }
        if app.current_entry_id != entry_id {
            self.prompt_hidden = false;
        }
        app.current_entry_id = entry_id;
        let entry_index =
            entry_id.and_then(|id| app.get_active_entries().position(|entry| entry.id == id));
        self.entries_list.state.select(entry_index);

        self.editor.set_current_entry(entry_id, app);
    }

    pub fn render_ui<D>(&mut self, f: &mut Frame, app: &App<D>)
    where
        D: DataProvider,
    {
        if self.privacy_shield {
            self.pane_split = None;
            f.render_widget(
                Paragraph::new(
                    "Notes hidden. Press Enter to unlock and recover your unsaved edits.",
                ),
                f.area(),
            );
            if matches!(self.popup_stack.last(), Some(Popup::Security(_))) {
                self.render_popup(f);
            }
            return;
        }
        self.editor.set_text_mask(self.text_mask);
        self.entries_list.set_text_mask(self.text_mask);
        if self.has_popup() || self.concealed_exit.is_some() {
            self.editor.clear_visible_word();
        }
        self.editor.set_word_wrap(app.settings.editor_word_wrap);
        self.pane_split = None;
        if f.area().width < divider::MIN_SPLIT_WIDTH || f.area().height < 4 {
            self.cancel_divider_drag();
            f.render_widget(Paragraph::new("Terminal too small"), f.area());
            return;
        }
        let footer_height = get_footer_height(f.area().width, self, app).min(f.area().height - 3);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(2), Constraint::Length(footer_height)])
            .split(f.area());

        render_footer(f, chunks[1], self, app);
        if app.state.full_screen {
            self.cancel_divider_drag();
            match self.active_control {
                ControlType::EntriesList => {
                    self.entries_list.render_widget(
                        f,
                        chunks[0],
                        app,
                        &self.entries_list_keymaps,
                        &self.styles,
                    );
                }
                ControlType::EntryContentTxt => {
                    self.render_note_pane(f, chunks[0], app);
                }
            }
        } else {
            let split = divider::PaneSplit::new(chunks[0], app.state.entries_list_percentage())
                .expect("render area has room for both panes");
            if !self.has_popup() && self.concealed_exit.is_none() {
                self.pane_split = Some(split);
            } else {
                self.cancel_divider_drag();
            }
            self.entries_list.render_widget(
                f,
                split.list,
                app,
                &self.entries_list_keymaps,
                &self.styles,
            );
            self.render_note_pane(f, split.editor, app);
            if self.divider_drag.is_some() {
                for y in split.area.y..split.area.bottom() {
                    for x in [split.list.right() - 1, split.editor.x] {
                        f.buffer_mut()[(x, y)].set_fg(Color::Yellow);
                    }
                }
            }
        }

        self.render_popup(f);
    }

    fn render_note_pane<D: DataProvider>(&mut self, f: &mut Frame, area: Rect, app: &App<D>) {
        if self.startup_artwork_visible
            || (app.current_entry_id.is_none() && self.editor.get_content().is_empty())
        {
            empty_note::render(
                f,
                area,
                &self.styles,
                self.active_control == ControlType::EntryContentTxt,
            );
        } else {
            self.render_editor_with_prompt(f, area, app);
        }
    }

    pub fn render_popup(&mut self, f: &mut Frame) {
        if self.details_hidden && !self.privacy_shield {
            self.render_concealed_popup(f);
            return;
        }
        if let Some(popup) = self.popup_stack.last_mut() {
            match popup {
                Popup::Security(popup) => popup.render_widget(f, f.area(), &self.styles),
                Popup::JournalSecurity(popup) => popup.render_widget(f, f.area(), &self.styles),
                Popup::MoveJournal(popup) => popup.render_widget(f, f.area(), &self.styles),
                Popup::Config(config) => config.render_widget(f, f.area(), &self.styles),
                Popup::Help(help_popup) => help_popup.render_widget(f, f.area()),
                Popup::Entry(entry_popup) => entry_popup.render_widget(f, f.area(), &self.styles),
                Popup::MsgBox(msg_box) => msg_box.render_widget(f, f.area(), &self.styles),
                Popup::Export(export_popup) => {
                    export_popup.render_widget(f, f.area(), &self.styles)
                }
                Popup::Filter(filter_popup) => {
                    filter_popup.render_widget(f, f.area(), &self.styles)
                }
                Popup::FuzzFind(fuzz_find) => fuzz_find.render_widget(f, f.area(), &self.styles),
                Popup::Sort(sort_popup) => sort_popup.render_widget(f, f.area(), &self.styles),
            }
        }
    }

    pub async fn handle_input<D: DataProvider>(
        &mut self,
        input: &Input,
        app: &mut App<D>,
    ) -> Result<HandleInputReturnType> {
        if !app.journal_is_protected()
            && self
                .global_keymaps
                .iter()
                .any(|keymap| keymap.key == *input && keymap.command == UICommand::LockAllNotes)
        {
            return UICommand::LockAllNotes.execute(self, app).await;
        }
        if self.privacy_shield {
            if matches!(self.popup_stack.last(), Some(Popup::Security(_))) {
                return self.handle_security_input(input, app).await;
            }
            if input.key_code == crossterm::event::KeyCode::Enter {
                self.show_security(app, true)?;
            }
            return Ok(HandleInputReturnType::Handled);
        }
        if self
            .global_keymaps
            .iter()
            .any(|keymap| keymap.key == *input && keymap.command == UICommand::ToggleDetailsHidden)
        {
            self.toggle_details_hidden(app);
            return Ok(HandleInputReturnType::Handled);
        }
        if self.details_hidden
            && (self.has_popup()
                || self.concealed_exit.is_some()
                || (!self.entries_list.multi_select_mode
                    && !self.editor.is_insert_mode()
                    && *input
                        == Input::new(
                            crossterm::event::KeyCode::Char('q'),
                            crossterm::event::KeyModifiers::NONE,
                        )))
        {
            return self.handle_concealed_input(input, app).await;
        }
        if self.has_popup() {
            return self.handle_popup_input(input, app).await;
        }

        if self.startup_artwork_visible
            && self.global_keymaps.iter().any(|keymap| {
                keymap.key == *input && keymap.command == UICommand::StartEditEntryContent
            })
        {
            self.dismiss_startup_artwork();
            if self.details_hidden {
                self.toggle_details_hidden(app);
            }
            return Ok(HandleInputReturnType::Handled);
        }

        if let Some(command) = self.global_keymaps.iter().find_map(|keymap| {
            (keymap.key == *input
                && matches!(
                    keymap.command,
                    UICommand::ShrinkEntriesPane
                        | UICommand::GrowEntriesPane
                        | UICommand::ToggleJournalPrompt
                ))
            .then_some(keymap.command)
        }) {
            return command.execute(self, app).await;
        }

        if self.editor.is_prioritized() {
            if let Some(key) = self.editor_keymaps.iter().find(|c| &c.key == input) {
                let command_result = key.command.clone().execute(self, app).await?;
                if matches!(command_result, HandleInputReturnType::Handled) {
                    return Ok(command_result);
                }
            }
            let handle_result = self.editor.handle_input_prioritized(input, app)?;
            if matches!(handle_result, HandleInputReturnType::Handled) {
                return Ok(handle_result);
            }
        }

        if self.entries_list.multi_select_mode {
            if let Some(key) = self.multi_select_keymaps.iter().find(|c| &c.key == input) {
                return key.command.to_owned().execute(self, app).await;
            }
            return Ok(HandleInputReturnType::Handled);
        }

        if let Some(cmd) = self
            .global_keymaps
            .iter()
            .find(|keymap| keymap.key == *input)
            .map(|keymap| keymap.command)
        {
            cmd.execute(self, app).await
        } else {
            match self.active_control {
                ControlType::EntriesList => {
                    if let Some(key) = self.entries_list_keymaps.iter().find(|c| &c.key == input) {
                        key.command.clone().execute(self, app).await
                    } else {
                        Ok(HandleInputReturnType::NotFound)
                    }
                }
                ControlType::EntryContentTxt => {
                    if let Some(key) = self.editor_keymaps.iter().find(|c| &c.key == input) {
                        key.command.clone().execute(self, app).await
                    } else {
                        self.editor.handle_input(input, app)
                    }
                }
            }
        }
    }

    async fn handle_popup_input<D: DataProvider>(
        &mut self,
        input: &Input,
        app: &mut App<D>,
    ) -> Result<HandleInputReturnType> {
        if matches!(self.popup_stack.last(), Some(Popup::Security(_))) {
            return self.handle_security_input(input, app).await;
        }
        if matches!(self.popup_stack.last(), Some(Popup::JournalSecurity(_))) {
            return self.handle_journal_security_input(input, app).await;
        }
        if matches!(self.popup_stack.last(), Some(Popup::MoveJournal(_))) {
            return self.handle_journal_move_input(input, app);
        }
        if let Some(Popup::Config(config)) = self.popup_stack.last_mut() {
            let action = config.handle_input(input);
            if action == ConfigAction::Close {
                self.popup_stack.pop();
            } else if let Err(error) = self.save_config(action, app)
                && let Some(Popup::Config(config)) = self.popup_stack.last_mut()
            {
                config.show_error(format!("{error:#}"));
            }
            return Ok(HandleInputReturnType::Handled);
        }
        match self.popup_stack.last_mut() {
            Some(popup) => {
                match popup {
                    Popup::Security(_) => unreachable!("security handled above"),
                    Popup::JournalSecurity(_) => unreachable!("journal security handled above"),
                    Popup::MoveJournal(_) => unreachable!("journal move handled above"),
                    Popup::Config(_) => unreachable!("configuration handled above"),
                    Popup::Help(help_popup) => {
                        if help_popup.handle_input(input) == HelpInputInputReturn::Close {
                            self.popup_stack.pop().expect("popup stack isn't empty");
                        }
                    }
                    Popup::Entry(entry_popup) => {
                        let close_popup = match entry_popup.handle_input(input, app).await? {
                            EntryPopupInputReturn::Cancel => true,
                            EntryPopupInputReturn::KeepPopup => false,
                            EntryPopupInputReturn::AddEntry(entry_id) => {
                                self.set_current_entry(Some(entry_id), app);
                                true
                            }
                            EntryPopupInputReturn::UpdateCurrentEntry => {
                                self.set_current_entry(app.current_entry_id, app);
                                true
                            }
                        };

                        if close_popup {
                            self.popup_stack.pop().expect("popup stack isn't empty");
                        }
                    }
                    Popup::MsgBox(msg_box) => match msg_box.handle_input(input) {
                        msg_box::MsgBoxInputResult::Keep => {}
                        msg_box::MsgBoxInputResult::Close(msg_box_result) => {
                            self.popup_stack.pop().expect("popup stack isn't empty");
                            if let Some(cmd) = self.pending_command.take() {
                                return cmd.continue_executing(self, app, msg_box_result).await;
                            }
                        }
                    },
                    Popup::Export(export_popup) => {
                        match export_popup.handle_input(input) {
                            PopupReturn::KeepPopup => {}
                            PopupReturn::Cancel => {
                                self.popup_stack.pop().expect("popup stack isn't empty");
                            }
                            PopupReturn::Apply((target, entry_id, format)) => {
                                self.handle_export_popup_return(target, entry_id, format, app)
                                    .await;
                            }
                        };
                    }
                    Popup::Filter(filter_popup) => match filter_popup.handle_input(input) {
                        PopupReturn::KeepPopup => {}
                        PopupReturn::Cancel => {
                            self.popup_stack.pop().expect("popup stack isn't empty");
                        }
                        PopupReturn::Apply(filter) => {
                            app.apply_filter(filter);
                            self.popup_stack.pop().expect("popup stack isn't empty");

                            self.update_current_entry(app);
                        }
                    },
                    Popup::FuzzFind(fuzz_find) => match fuzz_find.handle_input(input) {
                        fuzz_find::FuzzFindReturn::Close => {
                            self.popup_stack.pop().expect("popup stack isn't empty");
                        }
                        fuzz_find::FuzzFindReturn::SelectEntry(entry_id) => {
                            if entry_id.is_some() {
                                self.set_current_entry(entry_id, app);
                            }
                        }
                    },
                    Popup::Sort(sort_popup) => match sort_popup.handle_input(input) {
                        PopupReturn::KeepPopup => {}
                        PopupReturn::Cancel => {
                            self.popup_stack.pop().expect("popup stack isn't empty");
                        }
                        PopupReturn::Apply(sort_result) => {
                            self.popup_stack.pop().expect("popup stack isn't empty");

                            // Preserve current entry
                            let current_entry_id = app.current_entry_id;

                            app.apply_sort(sort_result.applied_criteria, sort_result.order);

                            self.set_current_entry(current_entry_id, app);
                        }
                    },
                }
                Ok(HandleInputReturnType::Handled)
            }
            _ => Ok(HandleInputReturnType::NotFound),
        }
    }

    async fn handle_export_popup_return<D: DataProvider>(
        &mut self,
        target: super::export::ExportTarget,
        entry_id: Option<u32>,
        format: ExportFormat,
        app: &mut App<D>,
    ) {
        let path = target.path().to_path_buf();
        let (result, confirmation_msg) = if format != ExportFormat::Default {
            let result = app.export_day_one(target, entry_id, format == ExportFormat::DayOneZip);
            let msg = format!("Entries exported to file {}", path.display());
            (result, msg)
        } else if let Some(entry_id) = entry_id {
            let result = app.export_entry_content(entry_id, target).await;
            let msg = format!("Entry content exported to file {}", path.display());

            (result, msg)
        } else {
            let result = app.export_entries(target).await;
            let msg = format!("Entries exported to file {}", path.display());

            (result, msg)
        };

        match result {
            Ok(_) => {
                self.popup_stack.pop().expect("popup stack isn't empty");

                if app.settings.export.show_confirmation {
                    self.show_msg_box(MsgBoxType::Info(confirmation_msg), MsgBoxActions::Ok, None);
                }
            }
            Err(err) => {
                self.show_err_msg(format!("Error while exporting entries. Err: {err}"));
            }
        };
    }

    fn set_control_is_active(&mut self, control: ControlType, is_active: bool) {
        match control {
            ControlType::EntriesList => self.entries_list.set_active(is_active),
            ControlType::EntryContentTxt => self.editor.set_active(is_active),
        }
    }

    pub fn change_active_control(&mut self, control: ControlType) {
        if self.startup_artwork_visible && control == ControlType::EntryContentTxt {
            return;
        }
        if self.active_control == control {
            return;
        }

        self.set_control_is_active(self.active_control, false);
        self.active_control = control;

        self.set_control_is_active(control, true);
    }

    fn start_edit_current_entry(&mut self) -> Result<HandleInputReturnType> {
        if self.startup_artwork_visible || self.entries_list.state.selected().is_none() {
            return Ok(HandleInputReturnType::Handled);
        }

        self.change_active_control(ControlType::EntryContentTxt);

        assert!(!self.editor.is_insert_mode());
        self.editor.set_editor_mode(EditorMode::Insert);
        Ok(HandleInputReturnType::Handled)
    }

    pub fn show_msg_box(
        &mut self,
        msg: MsgBoxType,
        msg_actions: MsgBoxActions,
        pending_cmd: Option<UICommand>,
    ) {
        self.editor.clear_visible_word();
        self.pending_command = pending_cmd;
        let msg_box = MsgBox::new(msg, msg_actions);

        self.popup_stack.push(Popup::MsgBox(Box::new(msg_box)));
    }

    pub fn show_unsaved_msg_box(&mut self, pending_cmd: Option<UICommand>) {
        self.pending_command = pending_cmd;
        let msg =
            MsgBoxType::Question("Do you want to save the changes on the current journal?".into());
        let msg_actions = MsgBoxActions::YesNoCancel;
        let msg_box = MsgBox::new(msg, msg_actions);

        self.popup_stack.push(Popup::MsgBox(Box::new(msg_box)));
    }

    #[inline]
    pub fn has_unsaved(&self) -> bool {
        self.editor.has_unsaved()
    }

    pub fn show_err_msg(&mut self, err_txt: String) {
        self.show_msg_box(MsgBoxType::Error(err_txt), MsgBoxActions::Ok, None);
    }

    pub fn update_current_entry<D: DataProvider>(&mut self, app: &mut App<D>) {
        if app.get_current_entry().is_none() {
            let first_entry = app.get_active_entries().next().map(|entry| entry.id);
            self.set_current_entry(first_entry, app);
        } else {
            let selected = app
                .get_active_entries()
                .position(|entry| Some(entry.id) == app.current_entry_id);
            self.entries_list.state.select(selected);
        }
    }
}
