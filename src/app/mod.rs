use self::{
    filter::{Filter, FilterCriterion},
    sorter::{SortCriteria, SortOrder, Sorter},
    state::AppState,
};
use crate::settings::{ConfigContext, Settings};
use anyhow::{Context, anyhow, bail};
use backend::datetime::{DateTime, Utc};
use backend::{DataProvider, EntriesDTO, Entry, EntryDraft};
use colored_tags::ColoredTagsManager;
use filter::criterion::TagFilterOption;
use history::{Change, HistoryManager, HistoryStack};
use rayon::prelude::*;
use std::{
    collections::{BTreeSet, HashSet},
    fs::File,
    path::PathBuf,
};
use ui::themes::TagsColors;
use zeroize::Zeroize;

mod colored_tags;
mod export;
mod external_editor;
mod filter;
mod history;
pub mod journal_startup;
mod keymap;
mod prompts;
mod runner;
mod security;
mod sorter;
pub mod state;
pub mod ui;

#[cfg(test)]
mod test;

pub use runner::run;
pub use runner::{HandleInputReturnType, RunOutcome};
pub use ui::UIComponents;

pub use ui::themes::TagColors;

pub struct App<D>
where
    D: DataProvider,
{
    pub data_provide: D,
    pub entries: Vec<Entry>,
    pub current_entry_id: Option<u32>,
    /// Selected entries' IDs in multi-select mode
    pub selected_entries: HashSet<u32>,
    /// Inactive entries' IDs due to not meeting the filter criteria
    pub filtered_out_entries: HashSet<u32>,
    pub settings: Settings,
    pub config_context: Option<ConfigContext>,
    pub redraw_after_restore: bool,
    pub filter: Option<Filter>,
    state: AppState,
    /// Keeps history of the changes on entries, enabling undo & redo operations
    history: HistoryManager,
    colored_tags: Option<ColoredTagsManager>,
    /// Tag colors of the active theme, kept while colored tags are disabled too.
    tag_palette: Vec<TagColors>,
    security: security::SecurityState,
}

impl<D: DataProvider> Drop for App<D> {
    fn drop(&mut self) {
        for entry in &mut self.entries {
            entry.title.zeroize();
            entry.content.zeroize();
            entry.tags.zeroize();
            entry.priority.zeroize();
            entry.mood.zeroize();
            entry.journal_prompt.zeroize();
        }
    }
}

impl<D> App<D>
where
    D: DataProvider,
{
    pub fn new(data_provide: D, settings: Settings) -> Self {
        let entries = Vec::new();
        let selected_entries = HashSet::new();
        let filtered_out_entries = HashSet::new();
        let history = HistoryManager::new(settings.history_limit);
        let tag_palette = TagsColors::default().palette;
        let colored_tags = settings
            .colored_tags
            .then(|| ColoredTagsManager::new(&tag_palette));

        Self {
            data_provide,
            entries,
            current_entry_id: None,
            selected_entries,
            filtered_out_entries,
            settings,
            config_context: None,
            redraw_after_restore: false,
            filter: None,
            state: Default::default(),
            history,
            colored_tags,
            tag_palette,
            security: Default::default(),
        }
    }

    /// Apply preferences that do not replace session storage or discard undo history.
    pub fn apply_live_settings(&mut self, saved: Settings) {
        self.settings.show_entry_priority = saved.show_entry_priority;
        self.settings.show_entry_mood = saved.show_entry_mood;
        self.settings.journal_prompts = saved.journal_prompts;
        self.settings.export = saved.export;
        self.settings.external_editor = saved.external_editor;
        self.settings.default_journal_priority = saved.default_journal_priority;
        self.settings.auto_title = saved.auto_title;
        self.settings.custom_title = saved.custom_title;
        self.settings.scroll_per_page = saved.scroll_per_page;
        self.settings.sync_os_clipboard = saved.sync_os_clipboard;
        self.settings.editor_word_wrap = saved.editor_word_wrap;
        self.settings.security = saved.security;
        self.settings.datum_visibility = saved.datum_visibility;
        self.settings.date_format = saved.date_format;
        self.settings.show_entry_time = saved.show_entry_time;
        self.settings.entry_time_format = saved.entry_time_format;
        if self.settings.colored_tags != saved.colored_tags {
            self.settings.colored_tags = saved.colored_tags;
            self.colored_tags = saved
                .colored_tags
                .then(|| ColoredTagsManager::new(&self.tag_palette));
            self.update_colored_tags();
        }
    }

    /// Uses the given theme palette for the tags, reassigning their colors in order if it changed.
    pub fn set_tag_palette(&mut self, palette: &[TagColors]) {
        if self.tag_palette == palette {
            return;
        }
        self.tag_palette = palette.to_vec();
        if self.colored_tags.is_some() {
            self.colored_tags = Some(ColoredTagsManager::new(&self.tag_palette));
            self.update_colored_tags();
        }
    }

    /// Get entries that meet the filter criteria if any otherwise it returns all entries
    pub fn get_active_entries(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(|entry| !self.filtered_out_entries.contains(&entry.id))
    }

    pub fn get_entry(&self, entry_id: u32) -> Option<&Entry> {
        let stored = self.get_active_entries().find(|e| e.id == entry_id)?;
        Some(
            self.security
                .sessions
                .get(&entry_id)
                .map_or(stored, |session| &session.entry),
        )
    }

    /// Gives a mutable reference to the entry with given id if exist, registering it in
    /// the history according to the given [`EntryEditPart`] and [`HistoryStack`]
    fn get_entry_mut(
        &mut self,
        entry_id: u32,
        edit_target: EntryEditPart,
        history_target: HistoryStack,
    ) -> Option<&mut Entry> {
        let entry_opt = self.entries.iter_mut().find(|e| e.id == entry_id);

        if let Some(entry) = entry_opt.as_ref() {
            match edit_target {
                EntryEditPart::Attributes => self
                    .history
                    .register_change_attributes(history_target, entry),
                EntryEditPart::Content => {
                    self.history.register_change_content(history_target, entry)
                }
            };
        }

        entry_opt
    }

    /// Gets' the selected entry currently.
    pub fn get_current_entry(&self) -> Option<&Entry> {
        self.current_entry_id.and_then(|id| self.get_entry(id))
    }

    pub async fn load_entries(&mut self) -> anyhow::Result<()> {
        log::trace!("Loading entries");

        anyhow::ensure!(
            !self.has_sealed_drafts(),
            "Unlock and save or discard encrypted drafts before reloading"
        );
        let entries = self.data_provide.load_all_entries().await?;
        // Reload adopts external storage state, including native metadata that
        // Entry does not expose. Old history and selections may refer to reused IDs.
        self.history.clear();
        self.retain_restore_metadata();
        self.selected_entries.clear();
        self.lock_all_saved_notes();
        self.entries = entries;

        self.sort_entries();

        self.update_filtered_out_entries();

        self.update_colored_tags();

        Ok(())
    }

    pub async fn add_entry(
        &mut self,
        title: String,
        date: DateTime<Utc>,
        tags: Vec<String>,
        priority: Option<u32>,
        mood: Option<backend::Mood>,
        include_prompt: bool,
    ) -> anyhow::Result<u32> {
        let mut draft = EntryDraft::new(date, title, tags, priority);
        draft.mood = mood.filter(|_| self.settings.show_entry_mood);
        if include_prompt && self.settings.journal_prompts {
            draft.journal_prompt = draft.mood.and_then(prompts::choose);
        }
        let entry = self.data_provide.add_entry(draft).await?;
        let entry_id = entry.id;

        self.history.register_add(HistoryStack::Undo, &entry);
        self.retain_restore_metadata();

        self.entries.push(entry);

        self.sort_entries();
        self.update_filtered_out_entries();
        self.update_colored_tags();

        Ok(entry_id)
    }

    async fn restore_entry_intern(
        &mut self,
        entry: Entry,
        history_target: HistoryStack,
    ) -> anyhow::Result<u32> {
        log::trace!("Restoring entry");

        let entry = self.data_provide.restore_entry(entry).await?;
        let entry_id = entry.id;

        self.history.register_add(history_target, &entry);
        self.retain_restore_metadata();

        self.entries.push(entry);

        self.sort_entries();
        self.update_filtered_out_entries();
        self.update_colored_tags();

        Ok(entry_id)
    }

    /// Updates the attributes of the currently selected [`Entry`]
    pub async fn update_current_entry_attributes(
        &mut self,
        title: String,
        date: DateTime<Utc>,
        tags: Vec<String>,
        priority: Option<u32>,
        mood: Option<backend::Mood>,
    ) -> anyhow::Result<()> {
        let current_entry_id = self
            .current_entry_id
            .context("No journal is selected for updating attributes")?;
        self.update_entry_attributes(
            history::EntryAttributes {
                id: current_entry_id,
                title,
                date,
                tags,
                priority,
                mood,
            },
            HistoryStack::Undo,
        )
        .await?;
        self.history.forget_redo_for(current_entry_id);
        Ok(())
    }

    /// Updates the attributes of the given [`Entry`], registering its state before the change on
    /// the given [`HistoryStack`]
    async fn update_entry_attributes(
        &mut self,
        attributes: history::EntryAttributes,
        history_target: HistoryStack,
    ) -> anyhow::Result<()> {
        let history::EntryAttributes {
            id: entry_id,
            title,
            date,
            tags,
            priority,
            mood,
        } = attributes;
        log::trace!("Updating entry");

        if self.is_protected(entry_id) {
            anyhow::ensure!(
                !self.is_locked(entry_id),
                "Unlock this note before editing it"
            );
            let mut candidate = self
                .get_entry(entry_id)
                .context("No note selected")?
                .clone();
            candidate.title = title;
            candidate.date = date;
            candidate.tags.zeroize();
            candidate.tags = tags;
            candidate.priority = priority;
            candidate.mood = mood;
            return self.save_protected_entry(candidate).await;
        }

        let mut candidate = self
            .entries
            .iter()
            .find(|entry| entry.id == entry_id)
            .cloned()
            .with_context(|| format!("Entry {entry_id} is no longer loaded"))?;
        candidate.title = title;
        candidate.date = date;
        candidate.tags = tags;
        candidate.priority = priority;
        candidate.mood = mood;

        let persisted_entry = self.data_provide.update_entry(candidate).await?;
        let entry = self
            .get_entry_mut(entry_id, EntryEditPart::Attributes, history_target)
            .expect("Updated entry must remain in the entries list");
        *entry = persisted_entry;
        self.retain_restore_metadata();

        self.sort_entries();

        self.update_filter();
        self.update_filtered_out_entries();
        self.update_colored_tags();

        Ok(())
    }

    /// Updates the content of the currently selected [`Entry`]
    pub async fn update_current_entry_content(
        &mut self,
        entry_content: String,
    ) -> anyhow::Result<()> {
        let current_entry_id = self
            .current_entry_id
            .context("No journal is selected for saving content")?;
        self.update_entry_content(current_entry_id, entry_content, HistoryStack::Undo)
            .await?;
        self.history.forget_redo_for(current_entry_id);
        Ok(())
    }

    /// Update the content of the given [`Entry`], registering its previous content to the given
    /// [`HistoryStack`]
    pub async fn update_entry_content(
        &mut self,
        entry_id: u32,
        entry_content: String,
        history_target: HistoryStack,
    ) -> anyhow::Result<()> {
        log::trace!("Updating entry content");

        if self.is_protected(entry_id) {
            anyhow::ensure!(
                !self.is_locked(entry_id),
                "Unlock this note before editing it"
            );
            let mut candidate = self
                .get_entry(entry_id)
                .context("No note selected")?
                .clone();
            candidate.content.zeroize();
            candidate.content = entry_content;
            return self.save_protected_entry(candidate).await;
        }

        let mut candidate = self
            .entries
            .iter()
            .find(|entry| entry.id == entry_id)
            .cloned()
            .with_context(|| format!("Entry {entry_id} is no longer loaded"))?;
        candidate.content = entry_content;

        let persisted_entry = self.data_provide.update_entry(candidate).await?;
        let entry = self
            .get_entry_mut(entry_id, EntryEditPart::Content, history_target)
            .expect("Updated entry must remain in the entries list");
        *entry = persisted_entry;
        self.retain_restore_metadata();

        self.update_filtered_out_entries();

        Ok(())
    }

    pub async fn delete_entry(&mut self, entry_id: u32) -> anyhow::Result<()> {
        self.delete_entry_intern(entry_id, HistoryStack::Undo)
            .await?;
        self.history.forget_redo_for(entry_id);
        Ok(())
    }

    /// Removes the given entry, registering it to the given [`HistoryStack`]
    pub async fn delete_entry_intern(
        &mut self,
        entry_id: u32,
        history_target: HistoryStack,
    ) -> anyhow::Result<()> {
        log::trace!("Deleting entry with id: {entry_id}");
        anyhow::ensure!(
            !self.has_sealed_draft(entry_id),
            "Unlock and save or explicitly discard this note's unsaved encrypted draft before deleting it"
        );
        let index = self
            .entries
            .iter()
            .position(|entry| entry.id == entry_id)
            .with_context(|| format!("Entry {entry_id} is no longer loaded"))?;

        self.data_provide.remove_entry(entry_id).await?;
        if self.is_protected(entry_id) {
            self.security.sessions.remove(&entry_id);
            self.history.forget_entry(entry_id);
        }
        self.discard_sealed_draft(entry_id);
        let removed_entry = self.entries.remove(index);
        self.selected_entries.remove(&entry_id);

        self.history.register_remove(history_target, removed_entry);
        self.retain_restore_metadata();

        self.update_filter();
        self.update_filtered_out_entries();
        self.update_colored_tags();

        Ok(())
    }

    async fn export_entry_content(
        &self,
        entry_id: u32,
        target: impl Into<export::ExportTarget>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.is_locked(entry_id),
            "Unlock this note before exporting plaintext"
        );
        let target = target.into();
        self.validate_export_target(&target)?;
        let entry = self.get_entry(entry_id).expect("Entry should exist");
        target.write(|file| {
            use std::io::Write;
            file.write_all(entry.content.as_bytes())?;
            Ok(())
        })?;

        Ok(())
    }

    async fn export_entries(
        &mut self,
        target: impl Into<export::ExportTarget>,
    ) -> anyhow::Result<()> {
        let target = target.into();
        self.validate_export_target(&target)?;
        let selected_ids: Vec<u32> = self.selected_entries.iter().cloned().collect();

        let entries_dto = if self.journal_is_protected() {
            // This route follows the UI's mandatory plaintext-export confirmation.
            // Native encrypted backups use the CLI and retain the wrapped journal key.
            EntriesDTO::new(
                self.entries
                    .iter()
                    .filter(|entry| selected_ids.contains(&entry.id))
                    .cloned()
                    .map(EntryDraft::from_entry)
                    .collect(),
            )
        } else {
            self.data_provide.get_export_object(&selected_ids).await?
        };

        target.write(|file| {
            serde_json::to_writer_pretty(file, &entries_dto)?;
            Ok(())
        })?;

        Ok(())
    }

    async fn import_entries(&mut self, file_path: PathBuf) -> anyhow::Result<()> {
        if !file_path.exists() {
            bail!("Import file doesn't exist: path {}", file_path.display())
        }

        let file = File::open(file_path)
            .map_err(|err| anyhow!("Error while opening import file: Error: {err}"))?;

        let entries_dto: EntriesDTO = serde_json::from_reader(&file)
            .map_err(|err| anyhow!("Error while parsing import file. Error: {err}"))?;

        self.data_provide
            .import_entries(entries_dto)
            .await
            .map_err(|err| anyhow!("Error while importing the entry. Error: {err}"))?;

        Ok(())
    }

    pub fn get_all_tags(&self) -> Vec<String> {
        let mut tags = BTreeSet::new();

        for tag in self.entries.iter().flat_map(|entry| &entry.tags) {
            tags.insert(tag);
        }

        tags.into_iter().map(String::from).collect()
    }

    /// Sets and applies the given filter on the entries
    pub fn apply_filter(&mut self, filter: Option<Filter>) {
        self.filter = filter;
        self.update_filtered_out_entries();
    }

    /// Checks if the filter criteria still valid and update them if needed
    fn update_filter(&mut self) {
        if self.filter.is_some() {
            let all_tags = self.get_all_tags();
            let filter = self.filter.as_mut().unwrap();

            filter.criteria.retain(|cr| match cr {
                FilterCriterion::Tag(TagFilterOption::Tag(tag)) => all_tags.contains(tag),
                FilterCriterion::Tag(TagFilterOption::NoTags) => !all_tags.is_empty(),
                FilterCriterion::Title(_) => true,
                FilterCriterion::Content(_) => true,
                FilterCriterion::Priority(_) => true,
            });

            if filter.criteria.is_empty() {
                self.filter = None;
            }
        }
    }

    /// Applies filter on the entries and filter out the ones who don't meet the filter's criteria
    fn update_filtered_out_entries(&mut self) {
        if let Some(filter) = self.filter.as_ref() {
            self.filtered_out_entries = self
                .entries
                .par_iter()
                .filter(|entry| !filter.check_entry(entry))
                .map(|entry| entry.id)
                .collect();
        } else {
            self.filtered_out_entries.clear();
        }
    }

    /// Updates the colors tags mapping, assigning colors to new one and removing the non existing
    /// tags from the colors map.
    fn update_colored_tags(&mut self) {
        if self.colored_tags.is_none() {
            return;
        }

        let tags = { self.get_all_tags() };
        if let Some(colored_tags) = self.colored_tags.as_mut() {
            colored_tags.update_tags(tags);
        }
    }

    /// Gets the matching color for the giving tag if colored tags are enabled and tag exists.
    pub fn get_color_for_tag(&self, tag: &str) -> Option<TagColors> {
        self.colored_tags
            .as_ref()
            .and_then(|c| c.get_tag_color(tag))
    }

    pub fn cycle_tags_in_filter(&mut self) {
        let all_tags = self.get_all_tags();
        if all_tags.is_empty() {
            return;
        }
        let all_tags_criteria: Vec<_> = all_tags
            .into_iter()
            .map(TagFilterOption::Tag)
            .chain(std::iter::once(TagFilterOption::NoTags))
            .collect();

        if let Some(mut filter) = self.filter.take() {
            let applied_tags_criteria: Vec<_> = filter
                .criteria
                .iter()
                .filter_map(|c| match c {
                    FilterCriterion::Tag(tag) => Some(tag),
                    _ => None,
                })
                .collect();
            match applied_tags_criteria.len() {
                // No existing tags => apply the first one.
                0 => {
                    filter.criteria.push(FilterCriterion::Tag(
                        all_tags_criteria
                            .into_iter()
                            .next()
                            .expect("Bound check done at the beginning"),
                    ));
                }
                // One tag exist only => Cycle to the next one.
                1 => {
                    let current_tag_criteria = filter
                        .criteria
                        .iter_mut()
                        .find_map(|c| match c {
                            FilterCriterion::Tag(tag) => Some(tag),
                            _ => None,
                        })
                        .expect("Criteria checked for having one Tag only");

                    let tag_pos = all_tags_criteria
                        .iter()
                        .position(|t| t == current_tag_criteria)
                        .unwrap_or_default();

                    let next_index = (tag_pos + 1) % all_tags_criteria.len();
                    *current_tag_criteria = all_tags_criteria.into_iter().nth(next_index).unwrap();
                }
                // Many tags exist => Clean them and apply the first one.
                _ => {
                    filter
                        .criteria
                        .retain(|c| !matches!(c, FilterCriterion::Tag(_)));
                    filter.criteria.push(FilterCriterion::Tag(
                        all_tags_criteria
                            .into_iter()
                            .next()
                            .expect("Bound check done at the beginning"),
                    ));
                }
            }

            self.apply_filter(Some(filter));
        } else {
            // Apply filter with the first criteria
            let mut filter = Filter::default();
            filter.criteria.push(FilterCriterion::Tag(
                all_tags_criteria
                    .into_iter()
                    .next()
                    .expect("Bound check done at the beginning"),
            ));
            self.apply_filter(Some(filter));
        }
    }

    /// Assigns priority to all entries that don't have a priority assigned to
    async fn assign_priority_to_entries(&mut self, priority: u32) -> anyhow::Result<()> {
        self.data_provide
            .assign_priority_to_entries(priority)
            .await?;

        Ok(())
    }

    pub fn apply_sort(&mut self, criteria: Vec<SortCriteria>, order: SortOrder) {
        self.state.sorter.set_criteria(criteria);
        self.state.sorter.order = order;

        self.sort_entries();
    }

    fn sort_entries(&mut self) {
        self.entries
            .sort_by(|entry1, entry2| self.state.sorter.sort(entry1, entry2));
    }

    pub fn load_state(&mut self, ui_components: &mut UIComponents) {
        let state = match AppState::load(&self.settings, self.config_context.as_ref()) {
            Ok(state) => state,
            Err(err) => {
                ui_components.show_err_msg(format!(
                    "Loading state failed. Falling back to default state\n\rError Info: {err}"
                ));
                AppState::default()
            }
        };

        self.state = state;
    }

    pub fn persist_state(&self) -> anyhow::Result<()> {
        self.state
            .save(&self.settings, self.config_context.as_ref())
    }

    /// Apply undo on entries returning the id of the effected entry.
    pub async fn undo(&mut self) -> anyhow::Result<Option<u32>> {
        match self.history.pop_undo() {
            Some(change) => {
                let result = self
                    .apply_history_change(change.clone(), HistoryStack::Redo)
                    .await;
                if result.is_err() {
                    self.history
                        .restore_failed_change(change, HistoryStack::Undo);
                }
                result
            }
            None => Ok(None),
        }
    }

    /// Apply redo on entries returning the id of the effected entry.
    pub async fn redo(&mut self) -> anyhow::Result<Option<u32>> {
        match self.history.pop_redo() {
            Some(change) => {
                let result = self
                    .apply_history_change(change.clone(), HistoryStack::Undo)
                    .await;
                if result.is_err() {
                    self.history
                        .restore_failed_change(change, HistoryStack::Redo);
                }
                result
            }
            None => Ok(None),
        }
    }

    fn retain_restore_metadata(&mut self) {
        self.data_provide
            .retain_restore_metadata(&self.history.restorable_entry_ids());
    }

    async fn apply_history_change(
        &mut self,
        change: Change,
        history_target: HistoryStack,
    ) -> anyhow::Result<Option<u32>> {
        match change {
            Change::AddEntry { id } => {
                log::trace!("History Apply: Add Entry: ID {id}");
                self.delete_entry_intern(id, history_target).await?;
                Ok(None)
            }
            Change::RemoveEntry(entry) => {
                log::trace!("History Apply: Remove Entry: {entry:?}");
                let id = self.restore_entry_intern(*entry, history_target).await?;

                Ok(Some(id))
            }
            Change::EntryAttribute(attr) => {
                log::trace!("History Apply: Change Attributes: ID {}", attr.id);
                let id = attr.id;
                self.update_entry_attributes(*attr, history_target).await?;

                Ok(Some(id))
            }
            Change::EntryContent { id, content } => {
                log::trace!("History Apply: Change Content: ID: {id}");
                self.update_entry_content(id, content, history_target)
                    .await?;
                Ok(Some(id))
            }
        }
    }
}

/// Represents what part of [`Entry`] will be changed.
enum EntryEditPart {
    /// The attributes (Name, Date...) of the entry will be changed
    Attributes,
    /// The content of the entry will be changed.
    Content,
}
