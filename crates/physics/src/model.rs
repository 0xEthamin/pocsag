//! Link budget of the DAB+ and POCSAG paths, term by term.

use crate::error::PhysicsError;
use crate::pattern::{HorizontalPattern, Position};
use crate::propagation::LogDistance;
use crate::solver::{Contour, first_compliant};
use crate::study::{Criterion, NoiseLimit, Receiver, Study};
use crate::units::{Db, Dbm, Hertz, Metres, power_sum};

/// Largest gap between the mask read at the channel centre and its integral, in
/// dB. The case study is reproduced within the same tolerance.
const MASK_READING_TOLERANCE: f64 = 0.1;

/// What makes a criterion fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mechanism
{
    /// DAB+ power radiated in the POCSAG channel.
    UnwantedEmissions,
    /// DAB+ power that leaks through the receiver filter.
    Selectivity,
    /// DAB+ power above the blocking level of the receiver.
    Blocking,
}

/// Radiated DAB+ terms, before pattern attenuation and path loss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emissions
{
    /// EIRP of the DAB+ block.
    pub eirp: Dbm,
    /// Offset between the DAB+ and POCSAG centre frequencies.
    pub offset: Hertz,
    /// Mask level at the antenna port, in the reference bandwidth of the mask.
    pub mask_level: Dbm,
    /// Correction from the reference bandwidth to the POCSAG channel.
    pub bandwidth_correction: Db,
    /// EIRP of the unwanted emissions in the POCSAG channel.
    pub unwanted: Dbm,
    /// Equivalent filter rejection S over the block: selectivity plus required
    /// C/I.
    pub rejection: Db,
    /// EIRP equivalent of the DAB+ block after the receiver filter.
    pub selectivity: Dbm,
    /// Power sum of `unwanted` and `selectivity`.
    pub interference: Dbm,
    /// Adjacent channel leakage ratio of the transmitter.
    pub aclr: Db,
    /// Adjacent channel interference ratio of the pair.
    pub acir: Db,
    /// The block starts closer to the channel than the first point of the
    /// selectivity curve, or inside the channel, so `rejection` is out of its
    /// domain.
    pub rejection_extrapolated: bool,
    /// The offset lies outside the test that defines the blocking level.
    pub blocking_extrapolated: bool,
    /// The mask level at the channel centre differs from the mean over the
    /// channel by more than 0.1 dB, or the channel leaves the mask.
    pub mask_reading_coarse: bool,
}

/// Thermal noise of the receiver, for the I/N criterion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise
{
    /// Noise power in the POCSAG channel, noise figure included.
    pub level: Dbm,
    /// Highest total interference that the criterion allows.
    pub limit: Dbm,
}

/// Source of the wanted signal at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Wanted
{
    /// Level computed at this distance from the POCSAG transmitter.
    From(Metres),
    /// Level given at the receiver.
    Level(Dbm),
}

/// Links that reach a receiver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Path
{
    /// Distance to the DAB+ transmitter.
    pub dab: Metres,
    /// Horizontal pattern attenuation of the DAB+ antenna.
    pub pattern: Db,
    /// Wanted signal.
    pub wanted: Wanted,
}

/// Side of the DAB+ transmitter on the line of the two sites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side
{
    /// Between the two transmitters.
    Towards,
    /// Behind the DAB+ transmitter.
    Away,
}

/// Wanted level at the receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case
{
    /// Case A: level from the POCSAG transmitter.
    Geometry,
    /// Case B: receiver at the edge of coverage.
    Edge,
}

/// Limits of the model at a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Domain
{
    /// The DAB+ transmitter is closer than d0.
    pub dab_too_close: bool,
    /// The POCSAG transmitter is closer than d0.
    pub pocsag_too_close: bool,
    /// The wanted signal is below the sensitivity, without any DAB+ signal.
    pub below_sensitivity: bool,
}

impl Domain
{
    /// Tells whether no limit applies at this point.
    /// [`Emissions`] holds the flags of the whole study.
    #[must_use]
    pub fn is_valid(self) -> bool
    {
        !(self.dab_too_close || self.pocsag_too_close || self.below_sensitivity)
    }
}

/// Received levels and margins at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assessment
{
    /// Path loss from the DAB+ transmitter.
    pub dab_loss: Db,
    /// Path loss from the POCSAG transmitter, if the wanted level uses it.
    pub wanted_loss: Option<Db>,
    /// Horizontal plus vertical pattern attenuation of the DAB+ antenna.
    pub attenuation: Db,
    /// Received DAB+ power.
    pub dab: Dbm,
    /// Received unwanted emissions.
    pub unwanted: Dbm,
    /// Received DAB+ power after the receiver filter.
    pub selectivity: Dbm,
    /// Power sum of `unwanted` and `selectivity`.
    pub interference: Dbm,
    /// Received POCSAG power.
    pub wanted: Dbm,
    /// C/I: `wanted` over `interference`.
    pub ratio: Db,
    /// C/I minus the required ratio.
    pub ratio_margin: Db,
    /// I/N: `interference` over the noise, if the study has an I/N limit.
    pub noise_ratio: Option<Db>,
    /// Margin of the selected criterion on `interference`: C/I, or I/N if the
    /// study has a limit. The criterion fails below zero.
    pub interference_margin: Db,
    /// Blocking level minus `dab`. The criterion fails below zero.
    pub blocking_margin: Db,
    /// Limits of the model at this point.
    pub domain: Domain,
}

impl Assessment
{
    /// Tells whether the selected criterion on the interference fails.
    #[must_use]
    pub fn interference_fails(&self) -> bool
    {
        self.interference_margin.value() < 0.0
    }

    /// Tells whether the blocking criterion fails.
    #[must_use]
    pub fn blocking_fails(&self) -> bool
    {
        self.blocking_margin.value() < 0.0
    }

    /// Returns the mechanism that excludes the point, or `None` if both
    /// criteria hold.
    #[must_use]
    pub fn exclusion(&self) -> Option<Mechanism>
    {
        (self.interference_fails() || self.blocking_fails()).then(|| self.limiting())
    }

    /// Returns the mechanism with the lowest margin.
    #[must_use]
    pub fn limiting(&self) -> Mechanism
    {
        if self.blocking_margin < self.interference_margin
        {
            Mechanism::Blocking
        }
        else
        {
            in_channel(self.unwanted, self.selectivity)
        }
    }
}

/// Returns the larger of the two terms of the interference.
pub(crate) fn in_channel(unwanted: Dbm, selectivity: Dbm) -> Mechanism
{
    if unwanted < selectivity
    {
        Mechanism::Selectivity
    }
    else
    {
        Mechanism::UnwantedEmissions
    }
}

/// Validated study, ready to evaluate points.
#[derive(Clone, Debug, PartialEq)]
pub struct Model
{
    emissions: Emissions,
    wanted_eirp: Dbm,
    receiver: Receiver,
    propagation: LogDistance,
    criterion: Criterion,
    noise: Option<Noise>,
    separation: Metres,
    pattern: HorizontalPattern,
    axis_attenuation: Db,
    vertical_attenuation: Db,
}

impl Model
{
    /// Validates a study and computes its radiated terms.
    ///
    /// # Errors
    ///
    /// Rejects a value out of range, a negative attenuation, noise figure or
    /// rejection, a path loss at another frequency than the POCSAG channel, an
    /// offset outside the mask and a conducted power without mask column.
    pub fn new(study: &Study) -> Result<Self, PhysicsError>
    {
        let Study { dab, pocsag, receiver, propagation, criterion, separation } = study;
        if propagation.frequency() != pocsag.frequency
        {
            return Err(PhysicsError::FrequencyMismatch);
        }
        for power in [receiver.sensitivity, receiver.blocking.level, criterion.edge_wanted]
        {
            power.checked()?;
        }
        let ratio = Db::new(criterion.ratio.value())?;
        let noise = criterion.noise.map(|limit| noise(limit, pocsag.bandwidth)).transpose()?;
        let offset = (dab.centre.value() - pocsag.frequency.value()).abs();
        let offset = Hertz::new(offset).map_err(|_| PhysicsError::OffsetOutsideMask(offset))?;
        let edge_offset = offset.value() - dab.bandwidth.value() / 2.0;

        let eirp = dab.conducted.checked()? + dab.gain;
        let mask_level = dab.mask.level(offset, dab.conducted)?;
        let bandwidth_correction = pocsag.bandwidth.over(dab.mask.reference());
        let in_channel = mask_level + bandwidth_correction;
        let accurate = dab
            .mask
            .integrated_level(offset, pocsag.bandwidth, dab.conducted)
            .is_ok_and(|level| (level - in_channel).value().abs() < MASK_READING_TOLERANCE);
        let half_channel = pocsag.bandwidth.value() / 2.0;
        let nearest = receiver.selectivity.nearest().max(half_channel);
        let tested = receiver.blocking.nearest..=receiver.blocking.farthest;
        let unwanted = in_channel + dab.gain;
        let selectivity = receiver.selectivity.over_block(offset, dab.bandwidth);
        let rejection = (selectivity + ratio).attenuation("filter rejection (dB)")?;
        let filtered = eirp - rejection;
        let interference = power_sum(unwanted, [filtered]);
        Ok(Self
        {
            emissions: Emissions
            {
                eirp,
                offset,
                mask_level,
                bandwidth_correction,
                unwanted,
                rejection,
                selectivity: filtered,
                interference,
                aclr: eirp - unwanted,
                acir: eirp - interference,
                rejection_extrapolated: edge_offset < nearest,
                blocking_extrapolated: !tested.contains(&offset),
                mask_reading_coarse: !accurate,
            },
            wanted_eirp: pocsag.power.checked()? + pocsag.gain,
            receiver: receiver.clone(),
            propagation: *propagation,
            criterion: *criterion,
            noise,
            separation: *separation,
            pattern: dab.pattern,
            axis_attenuation: dab.axis_attenuation.attenuation("pattern attenuation (dB)")?,
            vertical_attenuation: dab
                .vertical_attenuation
                .attenuation("vertical attenuation (dB)")?,
        })
    }

    /// Returns the radiated DAB+ terms.
    #[must_use]
    pub fn emissions(&self) -> &Emissions
    {
        &self.emissions
    }

    /// Returns the EIRP of the POCSAG transmitter.
    #[must_use]
    pub fn wanted_eirp(&self) -> Dbm
    {
        self.wanted_eirp
    }

    /// Returns the noise of the receiver, if the study has an I/N limit.
    #[must_use]
    pub fn noise(&self) -> Option<Noise>
    {
        self.noise
    }

    /// Returns the wanted level above which blocking fails before C/I, or
    /// `None` if the I/N criterion replaces C/I.
    #[must_use]
    pub fn crossover(&self) -> Option<Dbm>
    {
        let level = self.receiver.blocking.level - self.emissions.acir + self.criterion.ratio;
        self.noise.is_none().then_some(level)
    }

    /// Evaluates a receiver position.
    pub(crate) fn assess(&self, path: &Path) -> Assessment
    {
        let dab_loss = self.propagation.loss(path.dab);
        let attenuation = path.pattern + self.vertical_attenuation;
        let received = |eirp: Dbm| eirp - attenuation - dab_loss + self.receiver.gain;
        let (wanted, wanted_loss, pocsag_too_close) = match path.wanted
        {
            Wanted::From(distance) =>
            {
                let loss = self.propagation.loss(distance);
                let level = self.wanted_eirp - loss + self.receiver.gain;
                (level, Some(loss), !self.propagation.covers(distance))
            }
            Wanted::Level(level) => (level, None, false),
        };
        let dab = received(self.emissions.eirp);
        let interference = received(self.emissions.interference);
        let ratio = wanted - interference;
        let ratio_margin = ratio - self.criterion.ratio;
        Assessment
        {
            dab_loss,
            wanted_loss,
            attenuation,
            dab,
            unwanted: received(self.emissions.unwanted),
            selectivity: received(self.emissions.selectivity),
            interference,
            wanted,
            ratio,
            ratio_margin,
            noise_ratio: self.noise.map(|noise| interference - noise.level),
            interference_margin: self
                .noise
                .map_or(ratio_margin, |noise| noise.limit - interference),
            blocking_margin: self.receiver.blocking.level - dab,
            domain: Domain
            {
                dab_too_close: !self.propagation.covers(path.dab),
                pocsag_too_close,
                below_sensitivity: wanted < self.receiver.sensitivity,
            },
        }
    }

    /// Evaluates the point at `distance` from the DAB+ transmitter, on the
    /// line of the two sites.
    #[must_use]
    pub fn on_axis(&self, side: Side, distance: Metres, case: Case) -> Assessment
    {
        self.assess(&self.axis_path(side, distance, case))
    }

    /// Evaluates a receiver on the map, for a POCSAG transmitter at `pocsag`.
    /// The horizontal pattern applies to the DAB+ link.
    #[must_use]
    pub fn on_map(&self, receiver: Position, pocsag: Position, case: Case) -> Assessment
    {
        self.assess(&Path
        {
            dab: receiver.range(),
            pattern: self.pattern.towards(receiver),
            wanted: self.wanted(case, receiver.distance(pocsag)),
        })
    }

    /// Returns the distance where a term of [`Emissions`] falls to `level` at
    /// the receiver, on the line of the two sites.
    #[must_use]
    pub fn level_contour(&self, eirp: Dbm, level: Dbm) -> Contour
    {
        let attenuation = self.axis_attenuation + self.vertical_attenuation;
        let margin = |distance|
        {
            level - (eirp - attenuation - self.propagation.loss(distance) + self.receiver.gain)
        };
        first_compliant(&margin, Metres::MIN, Metres::MAX)
    }

    /// Returns the distance where a term of [`Emissions`], alone, meets the
    /// selected criterion, in the geometry of the two sites.
    pub(crate) fn interference_contour(&self, eirp: Dbm, side: Side) -> Contour
    {
        if let Some(noise) = self.noise
        {
            return self.level_contour(eirp, noise.limit);
        }
        // Both margins differ by the excess of `interference` over the term.
        let excess = self.emissions.interference - eirp;
        let margin = |x| self.on_axis(side, x, Case::Geometry).interference_margin + excess;
        first_compliant(&margin, Metres::MIN, self.farthest(side))
    }

    /// Returns the end of the search range of the interference contours.
    pub(crate) fn farthest(&self, side: Side) -> Metres
    {
        match side
        {
            // The I/N criterion ignores the POCSAG transmitter.
            _ if self.noise.is_some() => Metres::MAX,
            Side::Towards => Metres::at_least_min(self.separation.value() - Metres::MIN.value()),
            Side::Away => Metres::MAX,
        }
    }

    /// Returns the receiver parameters.
    pub(crate) fn receiver(&self) -> &Receiver
    {
        &self.receiver
    }

    /// Returns the protection criterion.
    pub(crate) fn criterion(&self) -> &Criterion
    {
        &self.criterion
    }

    /// Returns the links of a point on the line of the two sites.
    fn axis_path(&self, side: Side, distance: Metres, case: Case) -> Path
    {
        let separation = self.separation.value();
        let to_pocsag = match side
        {
            Side::Towards => (separation - distance.value()).abs(),
            Side::Away => separation + distance.value(),
        };
        let wanted = self.wanted(case, Metres::at_least_min(to_pocsag));
        Path { dab: distance, pattern: self.axis_attenuation, wanted }
    }

    /// Returns the wanted signal of a case, `distance` away from the POCSAG
    /// transmitter.
    fn wanted(&self, case: Case, distance: Metres) -> Wanted
    {
        match case
        {
            Case::Geometry => Wanted::From(distance),
            Case::Edge => Wanted::Level(self.criterion.edge_wanted),
        }
    }
}

/// Computes the noise in a channel and the interference that a limit allows.
fn noise(limit: NoiseLimit, bandwidth: Hertz) -> Result<Noise, PhysicsError>
{
    let level = Dbm::thermal_noise(bandwidth) + limit.figure.attenuation("noise figure (dB)")?;
    Ok(Noise { level, limit: level + Db::new(limit.ratio.value())? })
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::defaults;
    use crate::selectivity::SelectivityCurve;
    use crate::units::Dbi;

    /// Builds the model of the reference study after a change.
    fn model(change: impl FnOnce(&mut Study)) -> Result<Model, PhysicsError>
    {
        let mut study = defaults::reference().unwrap();
        change(&mut study);
        Model::new(&study)
    }

    /// Returns the quantity whose range rejects a study.
    fn rejected(model: &Result<Model, PhysicsError>) -> &'static str
    {
        let Err(PhysicsError::OutOfRange { quantity, .. }) = model else { panic!("{model:?}") };
        quantity
    }

    fn metres(value: f64) -> Metres
    {
        Metres::new(value).unwrap()
    }

    fn db(value: f64) -> Db
    {
        Db::new(value).unwrap()
    }

    fn close(got: f64, want: f64)
    {
        assert!((got - want).abs() < 1e-3, "got {got}, want {want}");
    }

    #[test]
    fn the_emissions_detail_each_term()
    {
        let model = model(|_| ()).unwrap();
        let terms = model.emissions();
        close(terms.eirp.value(), 69.15);
        close(terms.offset.value(), 1.003e6);
        close(terms.mask_level.value(), 60.0 - 72.4808);
        close(terms.bandwidth_correction.value(), 7.9588);
        close(terms.unwanted.value(), 4.6280);
        close(terms.rejection.value(), 78.0);
        close(terms.selectivity.value(), -8.85);
        close(terms.aclr.value(), 64.5220);
        close(terms.acir.value(), 64.3307);
        close((terms.eirp - terms.interference).value(), terms.acir.value());
        close(model.crossover().unwrap().value(), -37.0 - 64.3307 + 8.0);
        assert!(!terms.rejection_extrapolated);
    }

    #[test]
    fn the_rejection_follows_the_required_ratio()
    {
        let ratio = model(|study| study.criterion.ratio = db(12.0)).unwrap();
        close(ratio.emissions().rejection.value(), 82.0);
    }

    #[test]
    fn the_rejection_leaves_its_domain_near_the_channel()
    {
        // The offset is 1.003 MHz and half the block must end 25 kHz earlier.
        let at_bandwidth = |bandwidth: f64|
        {
            let study = |study: &mut Study| study.dab.bandwidth = Hertz::new(bandwidth).unwrap();
            model(study).unwrap().emissions().rejection_extrapolated
        };
        assert!(!at_bandwidth(1.956e6));
        assert!(at_bandwidth(1.957e6));
    }

    #[test]
    fn a_curve_moves_the_rejection_and_its_domain()
    {
        let khz = |offset: f64| Hertz::new(offset * 1e3).unwrap();
        let with = |points: &[(Hertz, Db)]|
        {
            let curve = SelectivityCurve::new(points).unwrap();
            *model(|study| study.receiver.selectivity = curve).unwrap().emissions()
        };
        // The block spans 235 kHz to 1771 kHz from the channel. Two equal
        // halves of 60 dB and 80 dB leak like 62.967 dB. The step lasts 1 Hz.
        let step = [(khz(1003.0), db(60.0)), (Hertz::new(1_003_001.0).unwrap(), db(80.0))];
        close(with(&step).rejection.value(), 62.967 + 8.0);
        assert!(with(&step).rejection_extrapolated);
        assert!(!with(&[(khz(235.0), db(70.0))]).rejection_extrapolated);
        assert!(with(&[(khz(235.1), db(70.0))]).rejection_extrapolated);
        // The block starts 3 kHz from the centre of a channel of 25 kHz.
        let inside = model(|study|
        {
            study.dab.bandwidth = khz(2000.0);
            let curve = SelectivityCurve::new(&[(khz(1.0), db(0.0)), (khz(25.0), db(70.0))]);
            study.receiver.selectivity = curve.unwrap();
        });
        assert!(inside.unwrap().emissions().rejection_extrapolated);
    }

    #[test]
    fn the_noise_limit_replaces_the_required_ratio()
    {
        let limited = model(|study|
        {
            study.criterion.noise = Some(NoiseLimit { figure: db(9.0), ratio: db(-6.0) });
        })
        .unwrap();
        let reference = model(|_| ()).unwrap();
        let noise = limited.noise().unwrap();
        close(noise.level.value(), -174.0 + 43.9794 + 9.0);
        close(noise.limit.value(), noise.level.value() - 6.0);
        assert_eq!((reference.noise(), limited.crossover()), (None, None));
        assert_eq!(limited.emissions(), reference.emissions());
        for case in [Case::Geometry, Case::Edge]
        {
            let point = limited.on_axis(Side::Away, metres(500.0), case);
            let other = reference.on_axis(Side::Away, metres(500.0), case);
            close(point.noise_ratio.unwrap().value(), (point.interference - noise.level).value());
            close(
                point.interference_margin.value(),
                -6.0 - point.noise_ratio.unwrap().value(),
            );
            assert_eq!(point.ratio_margin, other.ratio_margin);
            assert_eq!((other.noise_ratio, other.interference_margin), (None, other.ratio_margin));
        }
    }

    #[test]
    fn the_blocking_level_holds_at_the_offsets_of_its_test()
    {
        let extrapolated = |centre: f64, blocking|
        {
            let study = |study: &mut Study|
            {
                study.dab.centre = Hertz::new(centre).unwrap();
                study.receiver.blocking = blocking;
            };
            model(study).unwrap().emissions().blocking_extrapolated
        };
        let baseline = defaults::reference().unwrap().receiver.blocking;
        let second = defaults::en_300_113_blocking().unwrap();
        // Offsets of 1.003, 2.715 and 0.875 MHz.
        assert!(!extrapolated(174.928e6, baseline));
        assert!(extrapolated(176.640e6, baseline));
        assert!(!extrapolated(176.640e6, second));
        assert!(extrapolated(174.8e6, baseline));
        assert!(extrapolated(174.8e6, second));
    }

    #[test]
    fn a_wide_channel_makes_the_mask_reading_coarse()
    {
        let coarse = |bandwidth: f64|
        {
            let study = |study: &mut Study| study.pocsag.bandwidth = Hertz::new(bandwidth).unwrap();
            model(study).unwrap().emissions().mask_reading_coarse
        };
        assert!(!coarse(25e3));
        assert!(coarse(200e3));
        // The channel leaves the mask.
        assert!(coarse(1e6));
    }

    #[test]
    fn the_offset_has_no_sign()
    {
        let below = model(|study| study.dab.centre = Hertz::new(172.922e6).unwrap()).unwrap();
        close(below.emissions().unwanted.value(), 4.6280);
    }

    #[test]
    fn rejects_inconsistent_studies()
    {
        let negative = db(-1.0);
        let limit = |figure, ratio| Some(NoiseLimit { figure, ratio });
        let figure = model(|study| study.criterion.noise = limit(negative, negative));
        assert_eq!(rejected(&figure), "noise figure (dB)");
        let noise = model(|study| study.criterion.noise = limit(db(0.0), db(-1000.0) - db(1.0)));
        assert_eq!(rejected(&noise), "ratio (dB)");
        assert!(model(|study| study.criterion.ratio = db(-70.0)).is_ok());
        let rejection = model(|study| study.criterion.ratio = db(-70.1));
        assert_eq!(rejected(&rejection), "filter rejection (dB)");
        let moved = model(|study| study.pocsag.frequency = Hertz::new(173.9e6).unwrap());
        assert_eq!(moved, Err(PhysicsError::FrequencyMismatch));
        let axis = model(|study| study.dab.axis_attenuation = negative);
        assert_eq!(rejected(&axis), "pattern attenuation (dB)");
        let vertical = model(|study| study.dab.vertical_attenuation = negative);
        assert_eq!(rejected(&vertical), "vertical attenuation (dB)");
        let weak = model(|study| study.dab.conducted = Dbm::new(40.0).unwrap());
        assert_eq!(weak, Err(PhysicsError::PowerOutsideMask(40.0)));
        let co_channel = model(|study| study.dab.centre = study.pocsag.frequency);
        assert_eq!(co_channel, Err(PhysicsError::OffsetOutsideMask(0.0)));
        let far = model(|study| study.dab.centre = Hertz::new(180e6).unwrap());
        assert_eq!(far, Err(PhysicsError::OffsetOutsideMask(6.075e6)));
    }

    #[test]
    fn rejects_sums_that_leave_the_accepted_range()
    {
        let level = Dbm::new(1000.0).unwrap() + db(1.0);
        let changes: [fn(&mut Study, Dbm); 5] =
        [
            |study, level| study.dab.conducted = level,
            |study, level| study.pocsag.power = level,
            |study, level| study.receiver.sensitivity = level,
            |study, level| study.receiver.blocking.level = level,
            |study, level| study.criterion.edge_wanted = level,
        ];
        for change in changes
        {
            assert_eq!(rejected(&model(|study| change(study, level))), "power (dBm)");
        }
        let ratio = model(|study| study.criterion.ratio = db(1000.0) + db(1.0));
        assert_eq!(rejected(&ratio), "ratio (dB)");
    }

    #[test]
    fn the_interference_falls_with_each_attenuation()
    {
        let level = |change: fn(&mut Study, Db), attenuation: i32|
        {
            let model = model(|study| change(study, db(f64::from(attenuation)))).unwrap();
            model.on_axis(Side::Away, metres(500.0), Case::Geometry).interference
        };
        let changes: [fn(&mut Study, Db); 3] =
        [
            |study, attenuation| study.dab.axis_attenuation = attenuation,
            |study, attenuation| study.dab.vertical_attenuation = attenuation,
            |study, attenuation|
            {
                study.receiver.selectivity = SelectivityCurve::flat(attenuation).unwrap();
            },
        ];
        for change in changes
        {
            assert!((0..80).all(|step| level(change, step + 1) < level(change, step)));
        }
    }

    #[test]
    fn a_point_details_each_term()
    {
        let model = model(|study|
        {
            study.receiver.gain = Dbi::new(2.0).unwrap();
            study.dab.vertical_attenuation = db(5.0);
        })
        .unwrap();
        let wanted = Wanted::From(metres(3200.0));
        let point = model.assess(&Path { dab: metres(1000.0), pattern: db(3.0), wanted });
        close(point.dab_loss.value(), 97.2550);
        close(point.attenuation.value(), 8.0);
        close(point.dab.value(), 69.15 - 8.0 - 97.2550 + 2.0);
        close(point.unwanted.value(), 4.6280 - 8.0 - 97.2550 + 2.0);
        close(point.selectivity.value(), -8.85 - 8.0 - 97.2550 + 2.0);
        close((point.dab - point.interference).value(), 64.3307);
        let loss = point.wanted_loss.unwrap().value();
        close(loss, 57.2550 + 40.0 * 32.0_f64.log10());
        close(point.wanted.value(), 45.1603 - loss + 2.0);
        close(point.ratio.value(), (point.wanted - point.interference).value());
        close(point.ratio_margin.value(), point.ratio.value() - 8.0);
        close(point.blocking_margin.value(), -37.0 - point.dab.value());
        assert!(point.domain.is_valid());
    }

    #[test]
    fn the_map_applies_the_pattern_to_the_dab_link()
    {
        let model = model(|study| study.dab.vertical_attenuation = db(1.0)).unwrap();
        let south = Position::new(0.0, -1000.0).unwrap();
        let pocsag = Position::new(0.0, 2000.0).unwrap();
        let point = model.on_map(south, pocsag, Case::Geometry);
        close(point.attenuation.value(), 1.6);
        close(point.dab.value(), 69.15 - 1.6 - 97.2550);
        close(point.wanted_loss.unwrap().value(), 57.2550 + 40.0 * 30.0_f64.log10());
        let edge = model.on_map(south, pocsag, Case::Edge);
        assert_eq!(edge.wanted, Dbm::new(-107.0).unwrap());
    }

    #[test]
    fn a_point_is_excluded_when_one_criterion_fails()
    {
        let point = model(|_| ()).unwrap().on_axis(Side::Away, metres(500.0), Case::Geometry);
        let exclusion = |ratio, blocking|
        {
            let margins =
                Assessment
                {
                    interference_margin: db(ratio),
                    blocking_margin: db(blocking),
                    ..point
                };
            margins.exclusion()
        };
        assert_eq!(exclusion(0.0, 0.0), None);
        assert_eq!(exclusion(5.0, -1.0), Some(Mechanism::Blocking));
        assert_eq!(exclusion(-1.0, 5.0), Some(Mechanism::UnwantedEmissions));
    }

    #[test]
    fn a_given_wanted_level_replaces_the_link()
    {
        let point = model(|_| ()).unwrap().on_axis(Side::Away, metres(500.0), Case::Edge);
        assert_eq!(point.wanted, Dbm::new(-107.0).unwrap());
        assert_eq!(point.wanted_loss, None);
        assert!(point.domain.is_valid());
    }

    #[test]
    fn the_axis_places_the_pocsag_site_on_one_side()
    {
        let model = model(|study| study.dab.axis_attenuation = db(1.5)).unwrap();
        let near = model.on_axis(Side::Towards, metres(200.0), Case::Geometry);
        let far = model.on_axis(Side::Away, metres(200.0), Case::Geometry);
        close(near.wanted_loss.unwrap().value(), 57.2550 + 40.0 * 40.0_f64.log10());
        close(far.wanted_loss.unwrap().value(), 57.2550 + 40.0 * 44.0_f64.log10());
        close(near.attenuation.value(), 1.5);
        assert_eq!(near.dab, far.dab);
    }

    #[test]
    fn each_limit_of_the_model_raises_its_flag()
    {
        let model = model(|_| ()).unwrap();
        let domain = |side, x| model.on_axis(side, metres(x), Case::Geometry).domain;
        let valid =
            Domain { dab_too_close: false, pocsag_too_close: false, below_sensitivity: false };
        assert_eq!(domain(Side::Towards, 100.0), valid);
        assert_eq!(domain(Side::Towards, 4100.0), valid);
        assert!(valid.is_valid());
        let cases =
        [
            (Side::Towards, 99.0, Domain { dab_too_close: true, ..valid }),
            (Side::Towards, 4101.0, Domain { pocsag_too_close: true, ..valid }),
            (Side::Towards, 4200.0, Domain { pocsag_too_close: true, ..valid }),
            (Side::Away, 30_000.0, Domain { below_sensitivity: true, ..valid }),
        ];
        for (side, x, expected) in cases
        {
            assert_eq!(domain(side, x), expected, "{x} m");
            assert!(!expected.is_valid());
        }
    }

    #[test]
    fn a_wanted_signal_at_the_sensitivity_is_valid()
    {
        let limit = model(|study| study.criterion.edge_wanted = study.receiver.sensitivity);
        let point = limit.unwrap().on_axis(Side::Away, metres(500.0), Case::Edge);
        assert!(!point.domain.below_sensitivity);
    }

    #[test]
    fn a_criterion_fails_below_a_zero_margin()
    {
        let point = model(|_| ()).unwrap().on_axis(Side::Away, metres(500.0), Case::Geometry);
        for (margin, fails) in [(-0.1, true), (0.0, false), (0.1, false)]
        {
            let margin = db(margin);
            let point =
                Assessment { interference_margin: margin, blocking_margin: margin, ..point };
            assert_eq!(point.interference_fails(), fails);
            assert_eq!(point.blocking_fails(), fails);
        }
    }

    #[test]
    fn the_lowest_margin_names_the_mechanism()
    {
        let point = model(|_| ()).unwrap().on_axis(Side::Away, metres(500.0), Case::Geometry);
        let limiting = |ratio, blocking, unwanted, selectivity|
        {
            let point = Assessment
            {
                interference_margin: db(ratio),
                blocking_margin: db(blocking),
                unwanted: Dbm::new(unwanted).unwrap(),
                selectivity: Dbm::new(selectivity).unwrap(),
                ..point
            };
            point.limiting()
        };
        assert_eq!(limiting(1.0, 0.0, -90.0, -100.0), Mechanism::Blocking);
        assert_eq!(limiting(0.0, 1.0, -90.0, -100.0), Mechanism::UnwantedEmissions);
        assert_eq!(limiting(0.0, 1.0, -100.0, -90.0), Mechanism::Selectivity);
        // On a tie, the C/I criterion comes first, then the unwanted emissions.
        assert_eq!(limiting(0.0, 0.0, -90.0, -90.0), Mechanism::UnwantedEmissions);
    }

    #[test]
    fn margins_grow_with_distance_and_stay_finite()
    {
        let model = model(|_| ()).unwrap();
        for (side, last) in [(Side::Towards, 4199), (Side::Away, 20_000)]
        {
            let points: Vec<Assessment> = (1..=last)
                .map(|x| model.on_axis(side, metres(f64::from(x)), Case::Geometry))
                .collect();
            for (near, far) in points.iter().zip(points.iter().skip(1))
            {
                assert!(near.ratio_margin < far.ratio_margin);
                assert!(near.blocking_margin < far.blocking_margin);
                assert!(near.ratio.value().is_finite() && near.dab.value().is_finite());
            }
        }
    }
}
