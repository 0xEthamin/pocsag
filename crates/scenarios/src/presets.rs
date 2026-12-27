//! The three scenarios of the report, as scenario files, and the masks to choose.

use crate::input::MaskInput;
use crate::{Scenario, ScenarioError, parse};

/// Text of the first scenario.
const REFERENCE: &str = include_str!("../../../scenarios/reference.toml");

/// Text of the second scenario.
const POWER: &str = include_str!("../../../scenarios/power.toml");

/// Text of the third scenario.
const RECEIVER: &str = include_str!("../../../scenarios/receiver.toml");

/// Returns the reference case.
///
/// # Errors
///
/// None in practice: the file is valid.
pub fn reference() -> Result<Scenario, ScenarioError>
{
    parse(REFERENCE)
}

/// Returns the three conducted powers.
///
/// # Errors
///
/// None in practice: the file is valid.
pub fn power() -> Result<Scenario, ScenarioError>
{
    parse(POWER)
}

/// Returns the two receivers.
///
/// # Errors
///
/// None in practice: the file is valid.
pub fn receiver() -> Result<Scenario, ScenarioError>
{
    parse(RECEIVER)
}

/// Returns the mask of case 4 of EN 302 077 clause 4.2.5.2, table 5, medium and
/// high power columns.
#[must_use]
pub fn mask_case_4() -> MaskInput
{
    MaskInput
    {
        origin: "EN 302 077 case 4".to_owned(),
        reference_khz: 4.0,
        relative: vec![[0.77, 26.0], [0.97, 78.0], [2.2, 126.0], [3.0, 126.0]],
        absolute: vec![[0.77, 34.0], [0.97, -18.0], [2.2, -66.0], [3.0, -66.0]],
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::cases::{self, NamedStudy};
    use crate::write;
    use physics::defaults;

    /// Checks that a file holds the studies that the exporter computes.
    fn same(scenario: &Scenario, studies: &[NamedStudy])
    {
        assert_eq!(scenario.study.len(), studies.len());
        for (input, named) in scenario.study.iter().zip(studies)
        {
            let checked = input.check().unwrap();
            assert_eq!(checked.study, named.study, "{}", named.name);
            assert_eq!(input.name, named.name);
            assert_eq!(input.receiver.origin, named.receiver);
            assert_eq!(input.mask.origin, named.mask);
            assert_eq!(checked.dab, defaults::dab_site().unwrap());
            assert_eq!(checked.pocsag, defaults::pocsag_site().unwrap());
            let criterion = &input.criterion;
            assert_eq!((criterion.noise_figure_db, criterion.noise_ratio_db), (None, None));
            let heights = [input.dab.height_m, input.pocsag.height_m, input.receiver.height_m];
            assert_eq!(heights, [None; 3]);
        }
    }

    #[test]
    fn the_files_hold_the_studies_of_the_report()
    {
        same(&reference().unwrap(), &[cases::reference().unwrap()]);
        same(&power().unwrap(), &cases::powers().unwrap());
        same(&receiver().unwrap(), &cases::receivers().unwrap());
    }

    #[test]
    fn the_case_4_mask_is_the_one_of_the_report()
    {
        let mut scenario = reference().unwrap();
        let named = cases::mask_case_4().unwrap();
        scenario.study[0].mask = mask_case_4();
        // The report uses this mask at 1 kW, where both columns meet.
        for ([_, relative], [_, absolute]) in
            scenario.study[0].mask.relative.iter().zip(&scenario.study[0].mask.absolute)
        {
            assert!((60.0 - relative - absolute).abs() < 1e-9);
        }
        scenario.study[0].mask.absolute.clear();
        scenario.study[0].name = named.name.to_owned();
        same(&scenario, &[named]);
    }

    #[test]
    fn a_written_file_reads_back()
    {
        for scenario in [reference(), power(), receiver()].map(Result::unwrap)
        {
            assert_eq!(parse(&write(&scenario).unwrap()), Ok(scenario));
        }
    }
}
