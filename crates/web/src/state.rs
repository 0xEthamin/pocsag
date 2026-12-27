//! State of the page.

use std::collections::BTreeMap;

use figures::Entry;
use leptos::prelude::*;
use scenarios::input::{Checked, InputError, MaskInput, ReceiverInput, StudyInput};
use scenarios::{Scenario, ScenarioError, presets};

use crate::names;

/// Name of the scenario that holds the changes of the user.
pub(crate) const USER: &str = "User scenario";

/// Base scenario: name in the page, scenario of the report, study in it.
type Base = (&'static str, fn() -> Result<Scenario, ScenarioError>, usize);

/// Base scenarios. The top bar offers the first [`PICKED`].
const BASES: [Base; 4] =
[
    ("1. Reference", presets::reference, 0),
    ("2. DAB+ 4 kW", presets::power, 2),
    ("3. EN 300 113", presets::receiver, 1),
    ("DAB+ 250 W", presets::power, 0),
];

/// Number of base scenarios in the top bar.
pub(crate) const PICKED: usize = 3;

/// Place of a scenario in the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot
{
    /// Base scenario, which never changes.
    Base(usize),
    /// Scenario with the changes of the user.
    User,
    /// Other study of the last loaded file.
    File(usize),
}

/// Views of the results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab
{
    Map,
    Spectrum,
    Levels,
    Ratio,
    Budget,
    Compare,
}

/// Reason why a scenario has no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Problem
{
    /// Field to correct, if one is known.
    pub(crate) field: Option<&'static str>,
    /// What is wrong.
    pub(crate) detail: String,
}

impl Problem
{
    /// Describes a field whose text is not a number.
    pub(crate) fn unread(field: &'static str) -> Self
    {
        let detail = "enter a number, with a point for decimals".to_owned();
        Self { field: Some(field), detail }
    }

    /// States the problem with the name that the page gives to the field.
    pub(crate) fn text(&self) -> String
    {
        match self.field.and_then(names::describe)
        {
            Some(label) => format!("{label}: {}.", self.detail),
            None => format!("{}.", self.detail),
        }
    }
}

/// Scenario under edition and those it can be compared with. The copies of this
/// value share the same signals.
#[derive(Clone, Copy)]
pub(crate) struct Workspace
{
    bases: StoredValue<Vec<StudyInput>>,
    /// Scenario on screen.
    study: RwSignal<StudyInput>,
    slot: RwSignal<Slot>,
    user: RwSignal<Option<StudyInput>>,
    /// Studies of the last loaded file after the first one.
    others: RwSignal<Vec<StudyInput>>,
    /// User scenario that the last action replaced.
    replaced: RwSignal<Option<StudyInput>>,
    /// Texts that are not numbers, by field. The scenario keeps the last value of
    /// these fields, so the results stay hidden.
    unread: RwSignal<BTreeMap<&'static str, String>>,
    pub(crate) tab: RwSignal<Tab>,
    /// Shows the notes instead of the tool.
    pub(crate) notes: RwSignal<bool>,
    /// Scenario A of the comparison. The scenario on screen is B.
    pub(crate) other: RwSignal<Slot>,
    /// Pager at the edge of coverage instead of the level computed for Metz.
    edge: RwSignal<bool>,
    /// Column of the mask to edit: up to 1 kW or above. `None` is the one in use.
    pub(crate) mask_column: RwSignal<Option<bool>>,
    /// Outcome of the last action.
    pub(crate) message: RwSignal<String>,
    /// Scenario on screen, or the reason why it has no result.
    valid: Memo<Result<StudyInput, Problem>>,
}

/// Validated study with its texts.
pub(crate) struct Ready
{
    pub(crate) checked: Checked,
    pub(crate) entry: Entry,
}

/// Validates a study and prepares its results.
pub(crate) fn ready(input: &StudyInput) -> Result<Ready, Problem>
{
    let checked = input.check().map_err(|error| problem(&error))?;
    let study = checked.study.clone();
    Entry::new(&input.name, &input.receiver.origin, &input.mask.origin, study)
        .map(|entry| Ready { checked, entry })
        .map_err(|error| Problem { field: None, detail: error.to_string() })
}

/// States a defect without the name that the field has in a scenario file.
fn problem(error: &InputError) -> Problem
{
    let text = error.to_string();
    let detail = text.split_once(": ").map(|(_, detail)| detail.to_owned());
    Problem { field: Some(error.field), detail: detail.unwrap_or(text) }
}

/// Builds the base scenarios, under their names in the page.
pub(crate) fn bases() -> Result<Vec<StudyInput>, ScenarioError>
{
    let mut studies = Vec::with_capacity(BASES.len());
    for (name, scenario, index) in BASES
    {
        let study = scenario()?.study.into_iter().nth(index);
        let mut study = study.ok_or(ScenarioError::StudyCount(index))?;
        study.name = name.to_owned();
        studies.push(study);
    }
    Ok(studies)
}

impl Workspace
{
    /// Opens the page on the reference scenario.
    pub(crate) fn new() -> Result<Self, ScenarioError>
    {
        let bases = bases()?;
        let first = bases.first().cloned().ok_or(ScenarioError::StudyCount(0))?;
        let study = RwSignal::new(first);
        let unread = RwSignal::new(BTreeMap::<&'static str, String>::new());
        let valid = Memo::new(move |_|
        {
            if let Some(field) = unread.with(|fields| fields.keys().next().copied())
            {
                return Err(Problem::unread(field));
            }
            let study = study.get();
            study.check().map_err(|error| problem(&error))?;
            Ok(study)
        });
        Ok(Self
        {
            bases: StoredValue::new(bases),
            study,
            slot: RwSignal::new(Slot::Base(0)),
            user: RwSignal::new(None),
            others: RwSignal::new(Vec::new()),
            replaced: RwSignal::new(None),
            unread,
            tab: RwSignal::new(Tab::Map),
            notes: RwSignal::new(false),
            other: RwSignal::new(Slot::Base(0)),
            edge: RwSignal::new(false),
            mask_column: RwSignal::new(None),
            message: RwSignal::new(String::new()),
            valid,
        })
    }

    /// Returns the scenario on screen if it can be computed.
    pub(crate) fn valid(self) -> Result<StudyInput, Problem>
    {
        self.valid.get()
    }

    /// Validates the scenario on screen and prepares its results.
    pub(crate) fn ready(self) -> Result<Ready, Problem>
    {
        self.valid().and_then(|study| ready(&study))
    }

    /// Reads a value of the scenario on screen.
    pub(crate) fn read<T>(self, get: impl FnOnce(&StudyInput) -> T) -> T
    {
        self.study.with(get)
    }

    /// Returns the scenario of a slot.
    pub(crate) fn scenario(self, slot: Slot) -> Option<StudyInput>
    {
        match slot
        {
            Slot::Base(index) => self.bases.with_value(|bases| bases.get(index).cloned()),
            Slot::User => self.user.get(),
            Slot::File(index) => self.others.with(|others| others.get(index).cloned()),
        }
    }

    /// Lists the slots that hold a scenario, with their names.
    pub(crate) fn slots(self) -> Vec<(Slot, String)>
    {
        let mut slots: Vec<_> = BASES
            .iter()
            .enumerate()
            .map(|(index, (name, _, _))| (Slot::Base(index), (*name).to_owned()))
            .collect();
        if self.user.with(Option::is_some)
        {
            slots.push((Slot::User, USER.to_owned()));
        }
        self.others.with(|others| slots.extend(others.iter().enumerate().map(|(index, study)|
        {
            (Slot::File(index), format!("File: {}", study.name))
        })));
        slots
    }

    /// Tells whether the last loaded file holds other scenarios.
    pub(crate) fn has_others(self) -> bool
    {
        self.others.with(|others| !others.is_empty())
    }

    /// Returns the slot on screen.
    pub(crate) fn slot(self) -> Slot
    {
        self.slot.get()
    }

    /// Shows a scenario. The user scenario starts as a copy of the one on screen.
    pub(crate) fn open(self, slot: Slot)
    {
        if slot == Slot::User && self.user.with_untracked(Option::is_none)
        {
            let copy = StudyInput { name: USER.to_owned(), ..self.study.get_untracked() };
            self.user.set(Some(copy));
        }
        if let Some(study) = untrack(|| self.scenario(slot))
        {
            self.slot.set(slot);
            self.show(study);
        }
    }

    /// Replaces the scenario on screen.
    fn show(self, study: StudyInput)
    {
        self.study.set(study);
        // The texts belong to the former scenario.
        self.unread.update(BTreeMap::clear);
    }

    /// Changes the scenario on screen. The change goes to the user scenario, so
    /// the base scenarios stay as they are.
    pub(crate) fn edit(self, change: impl FnOnce(&mut StudyInput))
    {
        let before = self.study.get_untracked();
        let mut study = before.clone();
        change(&mut study);
        if study == before
        {
            return;
        }
        if study.dab.conducted_w.to_bits() != before.dab.conducted_w.to_bits()
        {
            // Both fields write this value.
            self.mark("dab.conducted_w", None);
            self.mark("eirp", None);
        }
        // The name of a file no longer describes the values.
        USER.clone_into(&mut study.name);
        let slot = self.slot.get_untracked();
        if slot != Slot::User
        {
            self.keep_user();
            if self.other.get_untracked() == Slot::User
            {
                // The comparison then shows what the user changed.
                self.other.set(slot);
            }
            self.slot.set(Slot::User);
        }
        self.user.set(Some(study.clone()));
        self.study.set(study);
    }

    /// Keeps the user scenario that a new one replaces.
    fn keep_user(self)
    {
        let before = self.user.get_untracked();
        let text = if before.is_some() { "Your previous user scenario was replaced." } else { "" };
        self.message.set(text.to_owned());
        self.replaced.set(before);
    }

    /// Tells whether an earlier user scenario can come back.
    pub(crate) fn can_undo(self) -> bool
    {
        self.replaced.with(Option::is_some)
    }

    /// Exchanges the user scenario with the one it replaced.
    pub(crate) fn undo(self)
    {
        if let Some(before) = self.replaced.get_untracked()
        {
            self.replaced.set(self.user.get_untracked());
            self.user.set(Some(before));
            self.message.set("Your previous user scenario is back.".to_owned());
            self.open(Slot::User);
        }
    }

    /// Closes the message and its undo.
    pub(crate) fn dismiss(self)
    {
        self.message.set(String::new());
        self.replaced.set(None);
    }

    /// Reports an action that changes no scenario. The undo stays.
    pub(crate) fn say(self, text: String)
    {
        self.message.set(text);
    }

    /// Takes the content of a file: the first study becomes the user scenario.
    pub(crate) fn load(self, scenario: Scenario)
    {
        let mut studies = scenario.study.into_iter();
        let Some(first) = studies.next() else { return };
        let name = first.name.clone();
        self.keep_user();
        self.user.set(Some(first));
        if matches!(self.other.get_untracked(), Slot::File(_) | Slot::User)
        {
            self.other.set(Slot::Base(0));
        }
        self.others.set(studies.collect());
        self.open(Slot::User);
        let others = self.others.with_untracked(Vec::len);
        self.message.update(|message|
        {
            let more = match others
            {
                0 => "",
                _ => " The other scenarios of the file are in the Compare tab.",
            };
            *message = format!("Loaded: {name}.{more} {message}").trim_end().to_owned();
        });
    }

    /// Tells whether the results are those of a pager at the edge of coverage.
    /// The I/N criterion does not depend on the wanted signal.
    pub(crate) fn is_edge(self) -> bool
    {
        self.edge.get() && !self.has_noise_rule()
    }

    /// Chooses between the level computed for Metz and the edge of coverage.
    pub(crate) fn set_edge(self, edge: bool)
    {
        self.edge.set(edge);
    }

    /// Tells whether the scenario uses the I/N criterion.
    pub(crate) fn has_noise_rule(self) -> bool
    {
        self.read(|study| study.criterion.rule == scenarios::input::Rule::NoiseRatio)
    }

    /// Replaces the selectivity and the blocking of the receiver.
    pub(crate) fn set_limits(self, limits: &ReceiverInput)
    {
        self.edit(|study|
        {
            let receiver = &mut study.receiver;
            receiver.origin.clone_from(&limits.origin);
            receiver.selectivity.clone_from(&limits.selectivity);
            receiver.blocking_dbm = limits.blocking_dbm;
            receiver.blocking_from_mhz = limits.blocking_from_mhz;
            receiver.blocking_to_mhz = limits.blocking_to_mhz;
        });
        self.forget(&["receiver.origin", "receiver.selectivity", "receiver.blocking_"]);
    }

    /// Replaces the emission mask.
    pub(crate) fn set_mask(self, mask: MaskInput)
    {
        self.edit(|study| study.mask = mask);
        self.forget(&["mask."]);
    }

    /// Drops the texts that cannot be read in the fields that start with one of
    /// `names`.
    pub(crate) fn forget(self, names: &[&str])
    {
        self.unread.update(|fields|
        {
            fields.retain(|field, _| !names.iter().any(|name| field.starts_with(name)));
        });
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
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn with_page(check: impl FnOnce(Workspace))
    {
        Owner::new().with(|| check(Workspace::new().unwrap()));
    }

    #[test]
    fn a_change_goes_to_the_user_scenario()
    {
        with_page(|page|
        {
            let reference = page.valid().unwrap();
            page.edit(|_| ());
            assert_eq!(page.slot(), Slot::Base(0));
            page.edit(|study| study.dab.conducted_w = 500.0);
            assert_eq!(page.slot(), Slot::User);
            assert_eq!(page.valid().unwrap().name, USER);
            assert_eq!(page.scenario(Slot::Base(0)), Some(reference));
            assert!(!page.can_undo());
        });
    }

    #[test]
    fn a_replaced_user_scenario_can_come_back()
    {
        with_page(|page|
        {
            let power = || page.read(|study| study.dab.conducted_w);
            page.edit(|study| study.dab.conducted_w = 500.0);
            page.open(Slot::Base(1));
            page.edit(|study| study.dab.gain_dbi = 3.0);
            assert!(page.can_undo() && (power() - 4000.0).abs() < 1e-9);
            page.undo();
            assert!((power() - 500.0).abs() < 1e-9);
            page.undo();
            assert!((power() - 4000.0).abs() < 1e-9);
        });
    }

    #[test]
    fn the_comparison_keeps_the_base_of_a_change()
    {
        with_page(|page|
        {
            page.open(Slot::User);
            page.other.set(Slot::User);
            page.open(Slot::Base(2));
            page.edit(|study| study.dab.conducted_w = 500.0);
            assert_eq!(page.other.get(), Slot::Base(2));
        });
    }

    #[test]
    fn a_file_gives_the_user_scenario_and_the_others()
    {
        with_page(|page|
        {
            page.load(presets::power().unwrap());
            assert_eq!(page.slot(), Slot::User);
            assert_eq!(page.valid().unwrap().name, "S2 250 W");
            assert_eq!(page.slots().len(), 7);
            assert!(page.scenario(Slot::File(1)).is_some());
            assert!(page.message.get().starts_with("Loaded: S2 250 W. The other"));
            page.edit(|study| study.dab.conducted_w = 1000.0);
            assert_eq!(page.valid().unwrap().name, USER);
        });
    }

    #[test]
    fn a_text_that_is_not_a_number_hides_the_result()
    {
        with_page(|page|
        {
            page.mark("dab.gain_dbi", Some("x".to_owned()));
            assert_eq!(page.valid().unwrap_err().field, Some("dab.gain_dbi"));
            page.open(Slot::Base(1));
            assert!(page.valid().is_ok());
            page.edit(|study| study.dab.conducted_w = -5.0);
            let text = page.valid().unwrap_err().text();
            assert!(text.starts_with("DAB+ power: ") && !text.contains("dab."), "{text}");
        });
    }
}
