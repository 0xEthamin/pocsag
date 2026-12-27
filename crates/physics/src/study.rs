//! Inputs of a study.

use crate::mask::EmissionMask;
use crate::pattern::HorizontalPattern;
use crate::propagation::LogDistance;
use crate::units::{Db, Dbi, Dbm, Hertz, Metres};

/// DAB+ transmitter and its antenna system.
#[derive(Clone, Debug, PartialEq)]
pub struct DabTransmitter
{
    /// Centre frequency of the block.
    pub centre: Hertz,
    /// Occupied bandwidth of the block.
    pub bandwidth: Hertz,
    /// Power at the antenna port. It selects the column of the mask.
    pub conducted: Dbm,
    /// Antenna gain minus feeder loss.
    pub gain: Dbi,
    /// Unwanted emission limits.
    pub mask: EmissionMask,
    /// Horizontal pattern of the map.
    pub pattern: HorizontalPattern,
    /// Horizontal pattern attenuation on the distance curves.
    pub axis_attenuation: Db,
    /// Vertical pattern attenuation, on the curves and on the map.
    pub vertical_attenuation: Db,
}

/// POCSAG transmitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PocsagTransmitter
{
    /// Centre frequency of the channel.
    pub frequency: Hertz,
    /// Channel bandwidth.
    pub bandwidth: Hertz,
    /// Transmitter power.
    pub power: Dbm,
    /// Antenna gain minus feeder loss.
    pub gain: Dbi,
}

/// Blocking limit of a receiver, with the test condition that defines it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blocking
{
    /// Highest DAB+ level that the receiver tolerates.
    pub level: Dbm,
    /// Lowest offset of the unwanted signal in the test.
    pub nearest: Hertz,
    /// Highest offset of the unwanted signal in the test.
    pub farthest: Hertz,
}

/// POCSAG receiver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Receiver
{
    /// Lowest wanted level that the receiver decodes.
    pub sensitivity: Dbm,
    /// Antenna gain minus losses.
    pub gain: Dbi,
    /// Adjacent channel selectivity, as the ETSI test defines it.
    pub selectivity: Db,
    /// Blocking limit.
    pub blocking: Blocking,
}

/// Protection criterion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Criterion
{
    /// Required ratio of the wanted signal to the total interference.
    pub ratio: Db,
    /// Wanted level of a receiver at the edge of coverage.
    pub edge_wanted: Dbm,
}

/// Complete set of inputs. [`crate::Model::new`] validates it.
#[derive(Clone, Debug, PartialEq)]
pub struct Study
{
    /// Interfering transmitter.
    pub dab: DabTransmitter,
    /// Wanted transmitter.
    pub pocsag: PocsagTransmitter,
    /// Victim receiver.
    pub receiver: Receiver,
    /// Path loss model of both links, at the frequency of `pocsag`.
    pub propagation: LogDistance,
    /// Protection criterion.
    pub criterion: Criterion,
    /// Distance between the two transmitters on the distance curves.
    pub separation: Metres,
}
