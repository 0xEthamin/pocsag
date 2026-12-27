//! Protection distances, by mechanism.

use crate::model::{Case, Domain, Mechanism, Model, Side, in_channel};
use crate::solver::Contour;
use crate::units::{Dbm, Metres};

/// Contour with the limits of the model at its distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit
{
    /// Limit of the exclusion area.
    pub contour: Contour,
    /// Limits of the model at the contour. Without crossing, they concern the
    /// end of the search range that decides: the shortest distance for
    /// [`Contour::NoExclusion`], the longest for [`Contour::BeyondRange`].
    pub domain: Domain,
}

impl Limit
{
    /// Returns the limit with the larger contour.
    fn larger(self, other: Self) -> Self
    {
        if self.contour.larger(other.contour) == self.contour { self } else { other }
    }
}

/// Limits of a criterion on both sides of the DAB+ transmitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoSided
{
    /// Between the two transmitters.
    pub towards: Limit,
    /// Behind the DAB+ transmitter.
    pub away: Limit,
}

impl TwoSided
{
    /// Returns the larger limit, which gives the protection distance.
    #[must_use]
    pub fn largest(self) -> Limit
    {
        self.away.larger(self.towards)
    }
}

/// Contour of the interference to compare with the blocking contour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach
{
    /// Case A, between the two transmitters.
    Towards,
    /// Case A, behind the DAB+ transmitter.
    Away,
    /// Case B.
    Edge,
}

/// Protection distances of a study, on the line of the two sites.
///
/// If the study has an I/N limit, this limit replaces C/I. The interference
/// contours are then circles, the same for both sides and both cases.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Protection
{
    /// Criterion on the interference with the unwanted emissions alone.
    pub unwanted: TwoSided,
    /// Criterion on the interference with the selectivity term alone.
    pub selectivity: TwoSided,
    /// Criterion on the total interference, case A.
    pub interference: TwoSided,
    /// Criterion on the total interference, case B.
    pub edge: Limit,
    /// Blocking criterion. Its domain compares the wanted signal behind the
    /// DAB+ transmitter, case A, with the sensitivity.
    pub blocking: Limit,
    /// Larger term of the interference.
    in_channel: Mechanism,
}

impl Protection
{
    /// Returns the mechanism that sets the exclusion distance, or `None`
    /// without exclusion. [`Contour::BeyondRange`] ranks above any blocking
    /// distance, also between the sites, where the search of a C/I contour ends at
    /// the POCSAG transmitter.
    #[must_use]
    pub fn limiting(&self, reach: Reach) -> Option<Mechanism>
    {
        let ratio = match reach
        {
            Reach::Towards => self.interference.towards,
            Reach::Away => self.interference.away,
            Reach::Edge => self.edge,
        };
        let (ratio, blocking) = (ratio.contour, self.blocking.contour);
        if ratio.larger(blocking) == Contour::NoExclusion
        {
            None
        }
        else if blocking > ratio
        {
            Some(Mechanism::Blocking)
        }
        else
        {
            Some(self.in_channel)
        }
    }
}

impl Model
{
    /// Solves the protection distances.
    #[must_use]
    pub fn protection(&self) -> Protection
    {
        let emissions = self.emissions();
        let both = |eirp: Dbm| TwoSided
        {
            towards: self.interference_limit(eirp, Side::Towards),
            away: self.interference_limit(eirp, Side::Away),
        };
        let edge_level = self.edge_limit();
        let edge = self.level_contour(emissions.interference, edge_level);
        let blocking = self.level_contour(emissions.eirp, self.receiver().blocking.level);
        Protection
        {
            unwanted: both(emissions.unwanted),
            selectivity: both(emissions.selectivity),
            interference: both(emissions.interference),
            edge: self.limit(edge, Side::Away, Case::Edge),
            blocking: self.limit(blocking, Side::Away, Case::Geometry),
            in_channel: in_channel(emissions.unwanted, emissions.selectivity),
        }
    }

    /// Returns the highest total interference of a receiver at the edge of
    /// coverage.
    #[must_use]
    pub fn edge_limit(&self) -> Dbm
    {
        let criterion = self.criterion();
        self.noise().map_or(criterion.edge_wanted - criterion.ratio, |noise| noise.limit)
    }

    /// Solves the selected criterion of case A for a term of the interference.
    fn interference_limit(&self, eirp: Dbm, side: Side) -> Limit
    {
        self.limit(self.interference_contour(eirp, side), side, Case::Geometry)
    }

    /// Adds the limits of the model to a contour.
    fn limit(&self, contour: Contour, side: Side, case: Case) -> Limit
    {
        let distance = match contour
        {
            Contour::NoExclusion => Metres::MIN,
            Contour::At(distance) => distance,
            Contour::BeyondRange => self.farthest(side),
        };
        Limit { contour, domain: self.on_axis(side, distance, case).domain }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::defaults;
    use crate::model::Case;
    use crate::selectivity::SelectivityCurve;
    use crate::study::{NoiseLimit, Study};
    use crate::units::{Db, Metres};

    fn flat(value: f64) -> SelectivityCurve
    {
        SelectivityCurve::flat(Db::new(value).unwrap()).unwrap()
    }

    /// Solves the reference study after a change.
    fn solve(change: impl FnOnce(&mut Study)) -> Protection
    {
        let mut study = defaults::reference().unwrap();
        change(&mut study);
        Model::new(&study).unwrap().protection()
    }

    fn metres(limit: Limit) -> f64
    {
        let Contour::At(distance) = limit.contour else { panic!("no crossing: {limit:?}") };
        distance.value()
    }

    fn close(got: Limit, want: f64)
    {
        assert!((metres(got) - want).abs() < 1e-6, "got {got:?}, want {want}");
    }

    #[test]
    fn distances_match_the_closed_forms_of_the_model()
    {
        for power in [50.0, 60.0, 66.0]
        {
            let mut study = defaults::reference().unwrap();
            study.dab.conducted = Dbm::new(power).unwrap();
            let model = Model::new(&study).unwrap();
            let protection = model.protection();
            let emissions = model.emissions();
            let loss = study.propagation.loss(Metres::new(100.0).unwrap());
            let terms =
            [
                (emissions.unwanted, protection.unwanted),
                (emissions.selectivity, protection.selectivity),
                (emissions.interference, protection.interference),
            ];
            for (eirp, contour) in terms
            {
                let excess = (eirp - model.wanted_eirp()).value() + 8.0;
                let r = 10.0_f64.powf(excess / 40.0);
                close(contour.towards, 4200.0 * r / (1.0 + r));
                close(contour.away, 4200.0 * r / (1.0 - r));
            }
            let circle = |eirp: Dbm, level: f64|
            {
                100.0 * 10.0_f64.powf(((eirp - loss).value() - level) / 40.0)
            };
            close(protection.edge, circle(emissions.interference, -115.0));
            close(protection.blocking, circle(emissions.eirp, -37.0));
        }
    }

    #[test]
    fn a_noise_limit_gives_circles_around_the_tower()
    {
        let mut study = defaults::reference().unwrap();
        let ratio = Db::new(-10.0).unwrap();
        study.criterion.noise = Some(NoiseLimit { figure: Db::new(8.0).unwrap(), ratio });
        let model = Model::new(&study).unwrap();
        let (protection, emissions) = (model.protection(), model.emissions());
        let limit = model.edge_limit();
        assert!((limit.value() - (-174.0 + 43.979_4 + 8.0 - 10.0)).abs() < 1e-3);
        let loss = study.propagation.loss(Metres::new(100.0).unwrap());
        let terms =
        [
            (emissions.unwanted, protection.unwanted),
            (emissions.selectivity, protection.selectivity),
            (emissions.interference, protection.interference),
        ];
        for (eirp, sides) in terms
        {
            // The contour passes the POCSAG transmitter without a limit there.
            let radius = 100.0 * 10.0_f64.powf(((eirp - loss) - limit).value() / 40.0);
            close(sides.towards, radius);
            close(sides.away, radius);
        }
        assert_eq!(protection.edge.contour, protection.interference.away.contour);
        let edge = metres(protection.edge);
        assert!(edge > 4200.0);
        for (side, case) in [(Side::Towards, Case::Geometry), (Side::Away, Case::Edge)]
        {
            let point = model.on_axis(side, Metres::new(edge).unwrap(), case);
            assert!(point.interference_margin.value().abs() < 1e-9);
        }
        assert_eq!(protection.limiting(Reach::Away), Some(Mechanism::UnwantedEmissions));
        let ratio = Db::new(-300.0).unwrap();
        let strict = solve(|study|
        {
            study.criterion.noise = Some(NoiseLimit { figure: Db::new(8.0).unwrap(), ratio });
        });
        assert_eq!(strict.interference.towards.contour, Contour::BeyondRange);
        assert!(strict.interference.towards.domain.below_sensitivity);
        assert!(!strict.interference.towards.domain.pocsag_too_close);
    }

    #[test]
    fn margins_are_zero_on_the_contours()
    {
        let model = Model::new(&defaults::reference().unwrap()).unwrap();
        let protection = model.protection();
        let margins = |side, contour, case|
        {
            let point = model.on_axis(side, Metres::new(metres(contour)).unwrap(), case);
            (point.ratio_margin.value(), point.blocking_margin.value())
        };
        let ratio = protection.interference;
        assert!(margins(Side::Towards, ratio.towards, Case::Geometry).0.abs() < 1e-9);
        assert!(margins(Side::Away, ratio.away, Case::Geometry).0.abs() < 1e-9);
        assert!(margins(Side::Away, protection.edge, Case::Edge).0.abs() < 1e-9);
        assert!(margins(Side::Away, protection.blocking, Case::Edge).1.abs() < 1e-9);
    }

    #[test]
    fn the_receiver_gain_and_the_attenuations_reach_the_distances()
    {
        let reference = solve(|_| ());
        let gain = solve(|study| study.receiver.gain = crate::Dbi::new(4.0).unwrap());
        close(gain.interference.away, metres(reference.interference.away));
        close(gain.blocking, metres(reference.blocking) * 10.0_f64.powf(0.1));

        let three = Db::new(3.0).unwrap();
        let both = solve(|study|
        {
            study.dab.axis_attenuation = three;
            study.dab.vertical_attenuation = three;
        });
        close(both.blocking, metres(reference.blocking) * 10.0_f64.powf(-0.15));
        assert!(metres(both.interference.largest()) < metres(reference.interference.largest()));
    }

    #[test]
    fn the_protection_distance_is_the_larger_side()
    {
        let sides = solve(|_| ()).interference;
        assert_eq!(sides.largest(), sides.away);
        let swapped = TwoSided { towards: sides.away, away: sides.towards };
        assert_eq!(swapped.largest(), sides.away);
    }

    #[test]
    fn a_weak_wanted_signal_has_no_limit_behind_the_tower()
    {
        let weak = solve(|study| study.pocsag.power = Dbm::new(-60.0).unwrap());
        assert_eq!(weak.interference.away.contour, Contour::BeyondRange);
        assert!(metres(weak.interference.towards) < 4199.0);
    }

    #[test]
    fn distant_sites_do_not_create_a_crossing_at_the_end_of_the_range()
    {
        // The closed form gives 1159 km, beyond the distances of the model.
        let far = solve(|study|
        {
            study.separation = Metres::new(5e5).unwrap();
            study.pocsag.power = Dbm::new(16.9).unwrap();
        });
        assert_eq!(far.interference.away.contour, Contour::BeyondRange);
    }

    #[test]
    fn the_search_stops_before_the_pocsag_site()
    {
        // The closed form crosses at 2.1 m. The search ends at 2 m, 1 m from the
        // site.
        let near = solve(|study|
        {
            study.separation = Metres::new(3.0).unwrap();
            study.receiver.selectivity = flat(900.0);
            let excess = 40.0 * 2.5_f64.log10();
            let eirp = 4.628 + 8.0 - excess;
            study.pocsag.power = Dbm::new(eirp - 2.15).unwrap();
        });
        assert_eq!(near.interference.towards.contour, Contour::BeyondRange);
    }

    #[test]
    fn each_limit_carries_its_domain()
    {
        let reference = solve(|_| ());
        assert!(reference.interference.towards.domain.is_valid());
        assert!(reference.interference.away.domain.is_valid());
        assert!(reference.blocking.domain.is_valid());

        let tolerant = solve(|study| study.receiver.blocking.level = Dbm::new(20.0).unwrap());
        assert!(metres(tolerant.blocking) < 100.0);
        assert!(tolerant.blocking.domain.dab_too_close);

        let immune = solve(|study| study.receiver.blocking.level = Dbm::new(100.0).unwrap());
        assert_eq!(immune.blocking.contour, Contour::NoExclusion);
        assert!(immune.blocking.domain.dab_too_close);

        let weak = solve(|study| study.pocsag.power = Dbm::new(-60.0).unwrap()).interference;
        assert!(weak.towards.domain.pocsag_too_close);
        assert!(!weak.towards.domain.dab_too_close);
        assert!(weak.away.domain.below_sensitivity);
        // On a tie, the side that reaches the end of the range comes first.
        let silent = solve(|study| study.pocsag.power = Dbm::new(-200.0).unwrap()).interference;
        assert_eq!(silent.towards.contour, silent.away.contour);
        assert_eq!(silent.largest(), silent.away);
        assert!(!weak.away.domain.dab_too_close);
    }

    #[test]
    fn the_domain_of_case_b_compares_the_given_wanted_level()
    {
        let frequency = defaults::reference().unwrap().pocsag.frequency;
        let d0 = Metres::new(100.0).unwrap();
        let steep = solve(|study|
        {
            study.propagation = crate::LogDistance::new(frequency, d0, 6.5).unwrap();
        });
        assert!(!steep.edge.domain.below_sensitivity);
        assert!(steep.interference.away.domain.below_sensitivity);
        let weak = solve(|study| study.criterion.edge_wanted = Dbm::new(-115.0).unwrap());
        assert!(weak.edge.domain.below_sensitivity);
    }

    #[test]
    fn names_the_limiting_mechanism()
    {
        let reference = solve(|_| ());
        assert_eq!(reference.limiting(Reach::Towards), Some(Mechanism::Blocking));
        assert_eq!(reference.limiting(Reach::Away), Some(Mechanism::Blocking));
        assert_eq!(reference.limiting(Reach::Edge), Some(Mechanism::UnwantedEmissions));
        // The C/I criterion comes first on a tie.
        let tie = Protection { edge: reference.blocking, ..reference };
        assert_eq!(tie.limiting(Reach::Edge), Some(Mechanism::UnwantedEmissions));

        let poor_filter = solve(|study|
        {
            study.receiver.selectivity = flat(40.0);
            study.receiver.blocking.level = Dbm::new(100.0).unwrap();
        });
        assert_eq!(poor_filter.limiting(Reach::Away), Some(Mechanism::Selectivity));

        let none = poor_filter.blocking;
        assert_eq!(Protection { edge: none, ..poor_filter }.limiting(Reach::Edge), None);
        let only_blocking = Protection { edge: none, ..reference }.limiting(Reach::Edge);
        assert_eq!(only_blocking, Some(Mechanism::Blocking));
    }
}
