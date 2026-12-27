//! State of the page.

use std::collections::BTreeMap;

use figures::Entry;
use leptos::prelude::*;
use scenarios::input::{Checked, MaskInput, StudyInput};
use scenarios::{MAX_STUDIES, Scenario, ScenarioError, presets};

/// Group of input fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section
{
    Dab,
    Mask,
    Pocsag,
    Receiver,
    Geometry,
    Propagation,
    Criterion,
}

/// Studies under edition. The copies of this value share the same signals.
#[derive(Clone, Copy)]
pub(crate) struct Workspace
{
    scenario: RwSignal<Scenario>,
    /// Scenario as loaded or saved.
    reference: RwSignal<Scenario>,
    current: RwSignal<usize>,
    /// Texts that are not numbers, by field. The study keeps the last value of
    /// these fields, so the results stay hidden.
    unread: RwSignal<BTreeMap<&'static str, String>>,
    /// Counts the replacements of the edited study, to build the fields again.
    revision: RwSignal<u32>,
    pub(crate) section: RwSignal<Section>,
    /// Outcome of the last file operation.
    pub(crate) message: RwSignal<String>,
    /// Study under edition, or the reason why it has no result.
    valid: Memo<Result<StudyInput, String>>,
}

/// Validated study with its texts.
pub(crate) struct Ready
{
    pub(crate) checked: Checked,
    pub(crate) entry: Entry,
}

/// Validates a study and prepares its results.
pub(crate) fn ready(input: &StudyInput) -> Result<Ready, String>
{
    let checked = input.check().map_err(|error| error.to_string())?;
    let study = checked.study.clone();
    Entry::new(&input.name, &input.receiver.origin, &input.mask.origin, study)
        .map(|entry| Ready { checked, entry })
        .map_err(|error| error.to_string())
}

impl Workspace
{
    /// Opens the page on the reference case.
    pub(crate) fn new() -> Result<Self, ScenarioError>
    {
        let reference = presets::reference()?;
        let scenario = RwSignal::new(reference.clone());
        let current = RwSignal::new(0);
        let unread = RwSignal::new(BTreeMap::new());
        let valid = Memo::new(move |_|
        {
            if let Some(field) = unread.with(|fields| fields.keys().next().copied())
            {
                return Err(format!("{field}: not a number"));
            }
            let study = scenario.with(|scenario| scenario.study.get(current.get()).cloned());
            let study = study.ok_or("no study")?;
            study.check().map_err(|error| error.to_string()).map(|_| study)
        });
        Ok(Self
        {
            scenario,
            reference: RwSignal::new(reference),
            current,
            unread,
            revision: RwSignal::new(0),
            section: RwSignal::new(Section::Dab),
            message: RwSignal::new(String::new()),
            valid,
        })
    }

    /// Returns the study under edition if it can be computed.
    pub(crate) fn valid(self) -> Result<StudyInput, String>
    {
        self.valid.get()
    }

    /// Returns the whole scenario if each study can be computed.
    pub(crate) fn valid_scenario(self) -> Result<Scenario, String>
    {
        self.valid.get()?;
        let scenario = self.scenario.get();
        scenario.check().map_err(|error| error.to_string())?;
        Ok(scenario)
    }

    /// Reads a value of the study under edition.
    pub(crate) fn read<T: Default>(self, get: impl Fn(&StudyInput) -> T) -> T
    {
        self.scenario
            .with(|scenario| scenario.study.get(self.current.get()).map(get))
            .unwrap_or_default()
    }

    /// Changes the study under edition.
    pub(crate) fn edit(self, change: impl FnOnce(&mut StudyInput))
    {
        let current = self.current.get_untracked();
        self.scenario.update(|scenario|
        {
            if let Some(study) = scenario.study.get_mut(current)
            {
                change(study);
            }
        });
    }

    /// Replaces the mask of the study under edition.
    pub(crate) fn set_mask(self, mask: MaskInput)
    {
        self.edit(|study| study.mask = mask);
        self.unread.update(|fields| fields.retain(|field, _| !field.starts_with("mask.")));
        self.rebuild();
    }

    /// Keeps the text of a field that cannot be read, or forgets it.
    pub(crate) fn mark(self, field: &'static str, text: Option<String>)
    {
        let same = self.unread.with_untracked(|fields| fields.get(field) == text.as_ref());
        if !same
        {
            self.unread.update(|fields|
            {
                match text
                {
                    Some(text) => fields.insert(field, text),
                    None => fields.remove(field),
                };
            });
        }
    }

    /// Returns the text of a field that cannot be read.
    pub(crate) fn unread(self, field: &'static str) -> Option<String>
    {
        self.unread.with(|fields| fields.get(field).cloned())
    }

    /// Tells whether the user can leave the study. A text that cannot be read
    /// belongs to it, so the user corrects the text first.
    fn may_leave(self) -> bool
    {
        let field = self.unread.with_untracked(|fields| fields.keys().next().copied());
        if let Some(field) = field
        {
            self.message.set(format!("Correct this field first: {field} is not a number"));
        }
        field.is_none()
    }

    /// Follows the replacements of the edited study.
    pub(crate) fn track_revision(self)
    {
        self.revision.track();
    }

    /// Drops the texts that cannot be read and builds the fields again.
    fn refresh(self)
    {
        self.unread.update(BTreeMap::clear);
        self.rebuild();
    }

    /// Builds the fields again.
    fn rebuild(self)
    {
        self.revision.update(|revision| *revision = revision.wrapping_add(1));
    }

    /// Returns the title of the scenario.
    pub(crate) fn title(self) -> String
    {
        self.scenario.with(|scenario| scenario.title.clone())
    }

    /// Changes the title of the scenario.
    pub(crate) fn rename(self, title: String)
    {
        self.scenario.update(|scenario| scenario.title = title);
    }

    /// Returns the names of the studies.
    pub(crate) fn names(self) -> Vec<String>
    {
        self.scenario.with(|scenario|
        {
            scenario.study.iter().map(|study| study.name.clone()).collect()
        })
    }

    /// Returns the position of the study under edition.
    pub(crate) fn current(self) -> usize
    {
        self.current.get()
    }

    /// Edits another study.
    pub(crate) fn select(self, index: usize)
    {
        if self.may_leave()
        {
            self.current.set(index);
            self.rebuild();
        }
    }

    /// Tells whether the scenario differs from its file.
    pub(crate) fn is_modified(self) -> bool
    {
        self.scenario.with_untracked(|scenario|
        {
            self.reference.with_untracked(|reference| scenario != reference)
        })
    }

    /// Records that a file holds the scenario.
    pub(crate) fn mark_saved(self)
    {
        self.reference.set(self.scenario.get_untracked());
    }

    /// Replaces the scenario.
    pub(crate) fn replace(self, scenario: Scenario)
    {
        self.reference.set(scenario.clone());
        // The first study exists in both scenarios.
        self.current.set(0);
        self.scenario.set(scenario);
        self.refresh();
    }

    /// Adds a copy of the study under edition and edits it.
    pub(crate) fn duplicate(self)
    {
        if !self.may_leave()
        {
            return;
        }
        let mut scenario = self.scenario.get_untracked();
        let study = scenario.study.get(self.current.get_untracked()).cloned();
        let Some(mut copy) = study.filter(|_| scenario.study.len() < MAX_STUDIES) else { return };
        let names = self.names();
        let free = (1..=MAX_STUDIES + 1)
            .map(|number| format!("Study {number}"))
            .find(|name| !names.contains(name));
        copy.name = free.unwrap_or_default();
        scenario.study.push(copy);
        let last = scenario.study.len() - 1;
        self.scenario.set(scenario);
        self.select(last);
    }

    /// Removes the study under edition, unless it is the only one.
    pub(crate) fn remove(self)
    {
        let mut scenario = self.scenario.get_untracked();
        let current = self.current.get_untracked();
        if scenario.study.len() > 1 && current < scenario.study.len()
        {
            scenario.study.remove(current);
            self.current.set(0);
            self.scenario.set(scenario);
            self.refresh();
        }
    }
}
