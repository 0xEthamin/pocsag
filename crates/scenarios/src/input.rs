//! Inputs of a study in the units of the interface, and their validation.

use std::error::Error;
use std::fmt;

use physics::{Blocking, Criterion, DabTransmitter, Db, Dbi, Dbm, EmissionMask, Geographic, Height};
use physics::{Hertz, HorizontalPattern, LogDistance, Metres, Model, NoiseLimit, PhysicsError};
use physics::{PocsagTransmitter, Receiver, SelectivityCurve, Side, Study};
use serde::{Deserialize, Serialize};

/// Largest number of points of a mask or of a selectivity curve.
pub const MAX_POINTS: usize = 32;

/// Azimuths of a horizontal pattern, every 10 degrees.
pub const AZIMUTHS: usize = 36;

/// Longest name of a study, in characters.
pub const MAX_NAME: usize = 40;

/// Longest description of a source, in characters.
const MAX_ORIGIN: usize = 120;

/// Hertz in a kilohertz.
const KILO: f64 = 1e3;

/// Hertz in a megahertz.
const MEGA: f64 = 1e6;

/// Point given as `[offset, value]` or `[latitude, longitude]`.
pub type Pair = [f64; 2];

/// DAB+ transmitter.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DabInput
{
    /// Centre frequency of the block.
    pub centre_mhz: f64,
    /// Occupied bandwidth.
    pub bandwidth_mhz: f64,
    /// Power at the antenna port.
    pub conducted_w: f64,
    /// Antenna gain minus feeder loss.
    pub gain_dbi: f64,
    /// Antenna height above flat ground, for information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_m: Option<f64>,
    /// Vertical pattern attenuation, for all distances.
    pub vertical_attenuation_db: f64,
    /// Horizontal pattern attenuation on the line of the two sites.
    pub axis_attenuation_db: f64,
    /// Horizontal pattern attenuation every 10 degrees from north, on the map.
    pub pattern_db: Vec<f64>,
}

/// Emission mask.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MaskInput
{
    /// Source of the levels.
    pub origin: String,
    /// Bandwidth in which the levels hold.
    pub reference_khz: f64,
    /// Offset in MHz and attenuation in dB below the conducted power, for more
    /// than 25 W and up to 1 kW.
    pub relative: Vec<Pair>,
    /// Offset in MHz and level in dBm at the antenna port, above 1 kW.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absolute: Vec<Pair>,
}

/// POCSAG transmitter.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PocsagInput
{
    /// Centre frequency of the channel.
    pub frequency_mhz: f64,
    /// Channel bandwidth.
    pub bandwidth_khz: f64,
    /// Transmitter power.
    pub power_w: f64,
    /// Antenna gain minus feeder loss.
    pub gain_dbi: f64,
    /// Antenna height above flat ground, for information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_m: Option<f64>,
}

/// POCSAG receiver.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiverInput
{
    /// Source of the selectivity and of the blocking level.
    pub origin: String,
    /// Lowest wanted level that the receiver decodes.
    pub sensitivity_dbm: f64,
    /// Antenna gain minus losses.
    pub gain_dbi: f64,
    /// Offset in kHz and adjacent channel selectivity in dB.
    pub selectivity: Vec<Pair>,
    /// Blocking level.
    pub blocking_dbm: f64,
    /// Lowest offset of the blocking test.
    pub blocking_from_mhz: f64,
    /// Highest offset of the blocking test.
    pub blocking_to_mhz: f64,
    /// Antenna height above flat ground, for information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_m: Option<f64>,
}

/// Path loss model.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PathLoss
{
    /// Log-distance, with the exponent of the input.
    LogDistance,
    /// Free space: the exponent is 2.
    FreeSpace,
}

/// Propagation.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PropagationInput
{
    /// Model of both links.
    pub model: PathLoss,
    /// Reference distance d0.
    pub reference_m: f64,
    /// Exponent gamma of the log-distance model.
    pub exponent: f64,
}

/// How the receiver is placed.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Placement
{
    /// On the line of the sites, on the side of the POCSAG transmitter.
    Towards,
    /// On the line of the sites, behind the DAB+ transmitter.
    Away,
    /// At its coordinates on the map.
    Coordinates,
}

/// Geometry.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryInput
{
    /// Distance between the two transmitters on the distance curves.
    pub separation_km: f64,
    /// Latitude and longitude of the DAB+ transmitter, in degrees.
    pub dab: Pair,
    /// Latitude and longitude of the POCSAG transmitter, in degrees.
    pub pocsag: Pair,
    /// How the inspected receiver is placed.
    pub placement: Placement,
    /// Distance from the DAB+ transmitter to the inspected receiver.
    pub receiver_m: f64,
    /// Latitude and longitude of the inspected receiver, in degrees.
    pub receiver: Pair,
}

/// Criterion on the interference.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Rule
{
    /// Wanted signal over interference.
    #[serde(rename = "C/I")]
    WantedRatio,
    /// Interference over noise.
    #[serde(rename = "I/N")]
    NoiseRatio,
}

/// Protection criterion.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionInput
{
    /// Selected criterion.
    pub rule: Rule,
    /// Required C/I. It also sets the filter rejection.
    pub ratio_db: f64,
    /// Wanted level at the edge of coverage.
    pub edge_wanted_dbm: f64,
    /// Noise figure of the receiver. No source gives a default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub noise_figure_db: Option<f64>,
    /// Highest I/N. No source gives a default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub noise_ratio_db: Option<f64>,
}

/// Inputs of a study.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StudyInput
{
    /// Name shown to the user.
    pub name: String,
    /// DAB+ transmitter.
    pub dab: DabInput,
    /// Emission mask.
    pub mask: MaskInput,
    /// POCSAG transmitter.
    pub pocsag: PocsagInput,
    /// POCSAG receiver.
    pub receiver: ReceiverInput,
    /// Path loss of both links.
    pub propagation: PropagationInput,
    /// Positions.
    pub geometry: GeometryInput,
    /// Protection criterion.
    pub criterion: CriterionInput,
}

/// Defect of a field.
#[derive(Clone, Debug, PartialEq)]
pub enum Defect
{
    /// The computation core rejects the value.
    Physics(PhysicsError),
    /// A list has the wrong number of entries.
    Count
    {
        /// Entries found.
        found: usize,
        /// Fewest accepted entries.
        min: usize,
        /// Most accepted entries.
        max: usize,
    },
    /// The text is empty, too long or holds a control character.
    Text
    {
        /// Most accepted characters.
        max: usize,
    },
    /// The I/N criterion lacks the noise figure or the highest I/N.
    MissingNoise,
    /// The end of the range comes before its start.
    ReversedRange,
}

/// Field that prevents a computation.
#[derive(Clone, Debug, PartialEq)]
pub struct InputError
{
    /// Name of the field in a scenario file.
    pub field: &'static str,
    /// What is wrong.
    pub defect: Defect,
}

impl fmt::Display for InputError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        write!(f, "{}: ", self.field)?;
        match &self.defect
        {
            Defect::Physics(error) => write!(f, "{error}"),
            Defect::Count { found, min, max } =>
            {
                write!(f, "{found} entries, expected {min} to {max}")
            }
            Defect::Text { max } =>
            {
                write!(f, "expected 1 to {max} characters, without control character")
            }
            Defect::MissingNoise =>
            {
                write!(f, "the I/N criterion needs a noise figure and a highest I/N")
            }
            Defect::ReversedRange => write!(f, "the range ends before it starts"),
        }
    }
}

impl Error for InputError {}

/// Place of the inspected receiver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inspected
{
    /// On the line of the two sites.
    OnAxis(Side, Metres),
    /// On the map.
    OnMap(Geographic),
}

/// Heights of the antennas, where known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heights
{
    /// DAB+ antenna.
    pub dab: Option<Height>,
    /// POCSAG antenna.
    pub pocsag: Option<Height>,
    /// Receiver antenna.
    pub receiver: Option<Height>,
}

/// Validated inputs. The computation core accepts `study`.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked
{
    /// Inputs of the computation core.
    pub study: Study,
    /// Position of the DAB+ transmitter on the map.
    pub dab: Geographic,
    /// Position of the POCSAG transmitter on the map.
    pub pocsag: Geographic,
    /// Place of the inspected receiver.
    pub receiver: Inspected,
    /// Heights, which no result uses.
    pub heights: Heights,
}

/// Names the field of a value that the computation core rejects.
fn field<T>(field: &'static str, value: Result<T, PhysicsError>) -> Result<T, InputError>
{
    value.map_err(|error| InputError { field, defect: Defect::Physics(error) })
}

/// Checks the length and the characters of a text.
pub(crate) fn text(field: &'static str, value: &str, max: usize) -> Result<(), InputError>
{
    let count = value.chars().count();
    if value.trim().is_empty() || count > max || value.chars().any(char::is_control)
    {
        return Err(InputError { field, defect: Defect::Text { max } });
    }
    Ok(())
}

/// Checks the number of entries of a list.
fn count(field: &'static str, found: usize, min: usize, max: usize) -> Result<(), InputError>
{
    if (min..=max).contains(&found)
    {
        return Ok(());
    }
    Err(InputError { field, defect: Defect::Count { found, min, max } })
}

/// Converts a frequency given in a multiple of the hertz, to the millihertz.
/// The product alone can differ from the written value by its last digit.
fn hertz(value: f64, unit: f64) -> Result<Hertz, PhysicsError>
{
    Hertz::new((value * unit * KILO).round() / KILO)
}

/// Converts a list of points.
fn points<T>
(
    name: &'static str,
    list: &[Pair],
    unit: f64,
    level: impl Fn(f64) -> Result<T, PhysicsError>,
) -> Result<Vec<(Hertz, T)>, InputError>
{
    count(name, list.len(), 1, MAX_POINTS)?;
    let mut converted = Vec::with_capacity(list.len());
    for [offset, value] in list
    {
        converted.push((field(name, hertz(*offset, unit))?, field(name, level(*value))?));
    }
    Ok(converted)
}

/// Converts a latitude and a longitude.
fn site(name: &'static str, [latitude, longitude]: Pair) -> Result<Geographic, InputError>
{
    field(name, Geographic::new(latitude, longitude))
}

/// Converts an optional height.
fn height(name: &'static str, value: Option<f64>) -> Result<Option<Height>, InputError>
{
    field(name, value.map(Height::new).transpose())
}

impl MaskInput
{
    /// Builds the mask.
    fn check(&self) -> Result<EmissionMask, InputError>
    {
        text("mask.origin", &self.origin, MAX_ORIGIN)?;
        let reference = field("mask.reference_khz", hertz(self.reference_khz, KILO))?;
        let relative = points("mask.relative", &self.relative, MEGA, Db::new)?;
        let absolute = if self.absolute.is_empty()
        {
            None
        }
        else
        {
            Some(points("mask.absolute", &self.absolute, MEGA, Dbm::new)?)
        };
        field("mask", EmissionMask::new(reference, &relative, absolute.as_deref()))
    }
}

impl DabInput
{
    /// Builds the transmitter.
    fn check(&self, mask: EmissionMask) -> Result<DabTransmitter, InputError>
    {
        count("dab.pattern_db", self.pattern_db.len(), AZIMUTHS, AZIMUTHS)?;
        let mut pattern = [field("dab.pattern_db", Db::new(0.0))?; AZIMUTHS];
        for (entry, value) in pattern.iter_mut().zip(&self.pattern_db)
        {
            *entry = field("dab.pattern_db", Db::new(*value))?;
        }
        let vertical = Db::new(self.vertical_attenuation_db);
        Ok(DabTransmitter
        {
            centre: field("dab.centre_mhz", hertz(self.centre_mhz, MEGA))?,
            bandwidth: field("dab.bandwidth_mhz", hertz(self.bandwidth_mhz, MEGA))?,
            conducted: field("dab.conducted_w", Dbm::from_watts(self.conducted_w))?,
            gain: field("dab.gain_dbi", Dbi::new(self.gain_dbi))?,
            mask,
            pattern: field("dab.pattern_db", HorizontalPattern::new(pattern))?,
            axis_attenuation: field("dab.axis_attenuation_db", Db::new(self.axis_attenuation_db))?,
            vertical_attenuation: field("dab.vertical_attenuation_db", vertical)?,
        })
    }
}

impl PocsagInput
{
    /// Builds the transmitter.
    fn check(&self) -> Result<PocsagTransmitter, InputError>
    {
        Ok(PocsagTransmitter
        {
            frequency: field("pocsag.frequency_mhz", hertz(self.frequency_mhz, MEGA))?,
            bandwidth: field("pocsag.bandwidth_khz", hertz(self.bandwidth_khz, KILO))?,
            power: field("pocsag.power_w", Dbm::from_watts(self.power_w))?,
            gain: field("pocsag.gain_dbi", Dbi::new(self.gain_dbi))?,
        })
    }
}

impl ReceiverInput
{
    /// Builds the receiver.
    fn check(&self) -> Result<Receiver, InputError>
    {
        text("receiver.origin", &self.origin, MAX_ORIGIN)?;
        let selectivity = points("receiver.selectivity", &self.selectivity, KILO, Db::new)?;
        let nearest = field("receiver.blocking_from_mhz", hertz(self.blocking_from_mhz, MEGA))?;
        let farthest = field("receiver.blocking_to_mhz", hertz(self.blocking_to_mhz, MEGA))?;
        if farthest < nearest
        {
            let field = "receiver.blocking_to_mhz";
            return Err(InputError { field, defect: Defect::ReversedRange });
        }
        let level = field("receiver.blocking_dbm", Dbm::new(self.blocking_dbm))?;
        Ok(Receiver
        {
            sensitivity: field("receiver.sensitivity_dbm", Dbm::new(self.sensitivity_dbm))?,
            gain: field("receiver.gain_dbi", Dbi::new(self.gain_dbi))?,
            selectivity: field("receiver.selectivity", SelectivityCurve::new(&selectivity))?,
            blocking: Blocking { level, nearest, farthest },
        })
    }
}

impl CriterionInput
{
    /// Builds the criterion. The noise values reach it if I/N is selected.
    fn check(&self) -> Result<Criterion, InputError>
    {
        let figure = field(
            "criterion.noise_figure_db",
            self.noise_figure_db.map(Db::new).transpose(),
        )?;
        let ratio = field(
            "criterion.noise_ratio_db",
            self.noise_ratio_db.map(Db::new).transpose(),
        )?;
        let noise = match (self.rule, figure, ratio)
        {
            (Rule::WantedRatio, _, _) => None,
            (Rule::NoiseRatio, Some(figure), Some(ratio)) => Some(NoiseLimit { figure, ratio }),
            (Rule::NoiseRatio, _, _) =>
            {
                let field = "criterion.rule";
                return Err(InputError { field, defect: Defect::MissingNoise });
            }
        };
        Ok(Criterion
        {
            ratio: field("criterion.ratio_db", Db::new(self.ratio_db))?,
            edge_wanted: field("criterion.edge_wanted_dbm", Dbm::new(self.edge_wanted_dbm))?,
            noise,
        })
    }
}

impl StudyInput
{
    /// Validates each field, then the study as a whole.
    ///
    /// # Errors
    ///
    /// Returns the first field that prevents a computation.
    pub fn check(&self) -> Result<Checked, InputError>
    {
        text("name", &self.name, MAX_NAME)?;
        let pocsag = self.pocsag.check()?;
        let propagation = &self.propagation;
        let reference = field("propagation.reference_m", Metres::new(propagation.reference_m))?;
        let log_distance = field(
            "propagation.exponent",
            LogDistance::new(pocsag.frequency, reference, propagation.exponent),
        )?;
        let geometry = &self.geometry;
        let separation = Metres::new(geometry.separation_km * KILO);
        let study = Study
        {
            dab: self.dab.check(self.mask.check()?)?,
            pocsag,
            receiver: self.receiver.check()?,
            propagation: match propagation.model
            {
                PathLoss::LogDistance => log_distance,
                PathLoss::FreeSpace => log_distance.free_space(),
            },
            criterion: self.criterion.check()?,
            separation: field("geometry.separation_km", separation)?,
        };
        let distance = field("geometry.receiver_m", Metres::new(geometry.receiver_m))?;
        let point = site("geometry.receiver", geometry.receiver)?;
        let checked = Checked
        {
            dab: site("geometry.dab", geometry.dab)?,
            pocsag: site("geometry.pocsag", geometry.pocsag)?,
            receiver: match geometry.placement
            {
                Placement::Towards => Inspected::OnAxis(Side::Towards, distance),
                Placement::Away => Inspected::OnAxis(Side::Away, distance),
                Placement::Coordinates => Inspected::OnMap(point),
            },
            heights: Heights
            {
                dab: height("dab.height_m", self.dab.height_m)?,
                pocsag: height("pocsag.height_m", self.pocsag.height_m)?,
                receiver: height("receiver.height_m", self.receiver.height_m)?,
            },
            study,
        };
        field("study", Model::new(&checked.study))?;
        Ok(checked)
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::presets;

    fn reference() -> StudyInput
    {
        presets::reference().unwrap().study.remove(0)
    }

    /// Returns the defect of the reference after a change.
    fn defect(change: impl FnOnce(&mut StudyInput)) -> InputError
    {
        let mut input = reference();
        change(&mut input);
        input.check().unwrap_err()
    }

    /// Field and how to change it.
    type Change<T> = (&'static str, fn(&mut T, f64));

    #[test]
    fn each_field_names_itself()
    {
        let nan = f64::NAN;
        let cases: [Change<StudyInput>; 29] =
        [
            ("dab.centre_mhz", |s, x| s.dab.centre_mhz = x),
            ("dab.bandwidth_mhz", |s, x| s.dab.bandwidth_mhz = x),
            ("dab.conducted_w", |s, x| s.dab.conducted_w = x),
            ("dab.gain_dbi", |s, x| s.dab.gain_dbi = x),
            ("dab.height_m", |s, x| s.dab.height_m = Some(x)),
            ("dab.vertical_attenuation_db", |s, x| s.dab.vertical_attenuation_db = x),
            ("dab.axis_attenuation_db", |s, x| s.dab.axis_attenuation_db = x),
            ("dab.pattern_db", |s, x| s.dab.pattern_db[35] = x),
            ("mask.reference_khz", |s, x| s.mask.reference_khz = x),
            ("mask.relative", |s, x| s.mask.relative[1][0] = x),
            ("mask.relative", |s, x| s.mask.relative[1][1] = x),
            ("mask.absolute", |s, x| s.mask.absolute[1][1] = x),
            ("pocsag.frequency_mhz", |s, x| s.pocsag.frequency_mhz = x),
            ("pocsag.bandwidth_khz", |s, x| s.pocsag.bandwidth_khz = x),
            ("pocsag.power_w", |s, x| s.pocsag.power_w = x),
            ("pocsag.gain_dbi", |s, x| s.pocsag.gain_dbi = x),
            ("pocsag.height_m", |s, x| s.pocsag.height_m = Some(x)),
            ("receiver.sensitivity_dbm", |s, x| s.receiver.sensitivity_dbm = x),
            ("receiver.gain_dbi", |s, x| s.receiver.gain_dbi = x),
            ("receiver.selectivity", |s, x| s.receiver.selectivity[0][1] = x),
            ("receiver.blocking_dbm", |s, x| s.receiver.blocking_dbm = x),
            ("receiver.blocking_from_mhz", |s, x| s.receiver.blocking_from_mhz = x),
            ("receiver.blocking_to_mhz", |s, x| s.receiver.blocking_to_mhz = x),
            ("receiver.height_m", |s, x| s.receiver.height_m = Some(x)),
            ("propagation.reference_m", |s, x| s.propagation.reference_m = x),
            ("propagation.exponent", |s, x| s.propagation.exponent = x),
            ("criterion.ratio_db", |s, x| s.criterion.ratio_db = x),
            ("criterion.edge_wanted_dbm", |s, x| s.criterion.edge_wanted_dbm = x),
            ("criterion.noise_figure_db", |s, x| s.criterion.noise_figure_db = Some(x)),
        ];
        for value in [nan, f64::INFINITY]
        {
            for (field, change) in cases
            {
                let error = defect(|input| change(input, value));
                assert_eq!(error.field, field);
                assert!(matches!(error.defect, Defect::Physics(_)), "{error}");
            }
        }
        let geometry: [Change<GeometryInput>; 5] =
        [
            ("geometry.separation_km", |g, x| g.separation_km = x),
            ("geometry.dab", |g, x| g.dab[0] = x),
            ("geometry.pocsag", |g, x| g.pocsag[1] = x),
            ("geometry.receiver", |g, x| g.receiver[0] = x),
            ("geometry.receiver_m", |g, x| g.receiver_m = x),
        ];
        for (field, change) in geometry
        {
            assert_eq!(defect(|input| change(&mut input.geometry, nan)).field, field);
        }
        assert_eq!(
            defect(|input| input.criterion.noise_ratio_db = Some(nan)).field,
            "criterion.noise_ratio_db",
        );
    }

    #[test]
    fn a_study_that_the_core_rejects_names_no_single_field()
    {
        let error = defect(|input| input.dab.centre_mhz = 180.0);
        assert_eq!(error.field, "study");
        assert_eq!(error.to_string(), "study: the mask gives no level at an offset of 6075000 Hz");
        let error = defect(|input| input.mask.relative.truncate(1));
        assert_eq!(error.field, "mask");
    }

    #[test]
    fn lists_and_texts_have_bounds()
    {
        let many = |count: usize| vec![[1.0, 2.0]; count];
        let error = defect(|input| input.receiver.selectivity.clear());
        assert_eq!(error.to_string(), "receiver.selectivity: 0 entries, expected 1 to 32");
        let error = defect(|input| input.mask.relative = many(33));
        assert_eq!(error.defect, Defect::Count { found: 33, min: 1, max: 32 });
        // The offsets do not rise, so the core rejects the list that the count accepts.
        let error = defect(|input| input.receiver.selectivity = many(32));
        assert!(matches!(error.defect, Defect::Physics(PhysicsError::SelectivityPoints)));
        let error = defect(|input| input.dab.pattern_db.truncate(35));
        assert_eq!(error.defect, Defect::Count { found: 35, min: 36, max: 36 });

        let names = [String::new(), " ".to_owned(), "a\nb".to_owned(), "a".repeat(41)];
        for name in names
        {
            let error = defect(|input| input.name = name);
            assert_eq!(
                error.to_string(),
                "name: expected 1 to 40 characters, without control character",
            );
        }
        assert_eq!(defect(|input| input.mask.origin.clear()).field, "mask.origin");
        assert_eq!(defect(|input| input.receiver.origin.clear()).field, "receiver.origin");
        let mut longest = reference();
        longest.name = "\u{e9}".repeat(40);
        assert!(longest.check().is_ok());
    }

    #[test]
    fn the_blocking_range_runs_upwards()
    {
        let error = defect(|input| input.receiver.blocking_to_mhz = 0.5);
        assert_eq!(
            error.to_string(),
            "receiver.blocking_to_mhz: the range ends before it starts",
        );
        let mut point = reference();
        point.receiver.blocking_to_mhz = point.receiver.blocking_from_mhz;
        assert!(point.check().is_ok());
    }

    #[test]
    fn the_noise_criterion_needs_both_values()
    {
        let mut input = reference();
        input.criterion.noise_figure_db = Some(9.0);
        assert_eq!(input.check().unwrap().study.criterion.noise, None);
        input.criterion.rule = Rule::NoiseRatio;
        let error = input.check().unwrap_err();
        assert_eq!(
            error.to_string(),
            "criterion.rule: the I/N criterion needs a noise figure and a highest I/N",
        );
        input.criterion.noise_ratio_db = Some(-6.0);
        let limit = input.check().unwrap().study.criterion.noise.unwrap();
        assert_eq!((limit.figure, limit.ratio), (Db::new(9.0).unwrap(), Db::new(-6.0).unwrap()));
        input.criterion.noise_figure_db = None;
        assert_eq!(input.check().unwrap_err().defect, Defect::MissingNoise);
    }

    #[test]
    fn free_space_replaces_the_exponent()
    {
        let mut input = reference();
        input.propagation.model = PathLoss::FreeSpace;
        let exponent = input.check().unwrap().study.propagation.exponent();
        assert!((exponent - 2.0).abs() < 1e-12);
    }

    #[test]
    fn the_receiver_and_the_heights_keep_their_place()
    {
        let mut input = reference();
        input.geometry.receiver_m = 700.0;
        input.geometry.receiver = [49.1, 6.2];
        let distance = Metres::new(700.0).unwrap();
        let places =
        [
            (Placement::Towards, Inspected::OnAxis(Side::Towards, distance)),
            (Placement::Away, Inspected::OnAxis(Side::Away, distance)),
            (Placement::Coordinates, Inspected::OnMap(Geographic::new(49.1, 6.2).unwrap())),
        ];
        for (placement, place) in places
        {
            input.geometry.placement = placement;
            assert_eq!(input.check().unwrap().receiver, place);
        }
        let without = input.check().unwrap();
        assert_eq!(without.heights, Heights { dab: None, pocsag: None, receiver: None });
        input.dab.height_m = Some(100.0);
        input.pocsag.height_m = Some(30.0);
        input.receiver.height_m = Some(1.5);
        let checked = input.check().unwrap();
        let heights = [checked.heights.dab, checked.heights.pocsag, checked.heights.receiver];
        assert_eq!(heights.map(|h| h.map(Height::value)), [Some(100.0), Some(30.0), Some(1.5)]);
        assert_eq!(checked.study, without.study);
    }
}
