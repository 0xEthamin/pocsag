//! Comparison with the independent Python oracle.
//!
//! Each run executes `tools/oracle/case_study.py`, so the reference values
//! cannot drift from the script. The tests need `python3`.
//!
//! The tables hold rounded values. The tool must match them within 0.01 dB and
//! 0.01 m, and each column of a table must have a counterpart in the tool.

// `clippy.toml` accepts these in test functions, not in their helpers.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, process};

use physics::{Assessment, Case, Contour, Dbm, Limit, Mechanism, Metres, Model, Position, Reach};
use physics::{Db, Height, Hertz, NoiseLimit, SelectivityCurve, Side, Sight, Study};
use scenarios::cases::{self, NamedStudy};

/// Accepted difference with a value rounded to two decimals.
const TOLERANCE: f64 = 0.01;

/// Directory of oracle tables, deleted on drop.
struct Oracle(PathBuf);

impl Oracle
{
    /// Runs the oracle, which refuses to write inside the repository.
    fn run(test: &str) -> Self
    {
        let out = env::temp_dir().join(format!("pocsag-oracle-{}-{test}", process::id()));
        fs::create_dir(&out).unwrap();
        let oracle = Self(out);
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/oracle/case_study.py");
        let run = Command::new("python3").arg("-I").arg(script).arg(&oracle.0).output().unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        oracle
    }

    /// Reads a table.
    fn table(&self, name: &str) -> Table
    {
        let text = fs::read_to_string(self.0.join(name)).unwrap();
        let mut rows = text.lines().map(fields);
        let header = rows.next().unwrap();
        let rows: Vec<_> = rows.collect();
        assert!(rows.iter().all(|row| row.len() == header.len()), "{name}: ragged rows");
        Table { header, rows }
    }
}

impl Drop for Oracle
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// CSV table of the oracle.
struct Table
{
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table
{
    /// Returns the values of the first column.
    fn cases(&self) -> Vec<&str>
    {
        self.rows.iter().map(|row| row[0].as_str()).collect()
    }
}

/// Splits a CSV line. A field between quotes can hold commas.
fn fields(line: &str) -> Vec<String>
{
    let mut fields = vec![String::new()];
    let mut quoted = false;
    for character in line.chars()
    {
        match character
        {
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(String::new()),
            other => fields.last_mut().unwrap().push(other),
        }
    }
    fields
}

/// Asserts that the text of a table holds `got`, within `tolerance`.
fn close(text: &str, got: f64, tolerance: f64, place: &str)
{
    let want: f64 = text.parse().unwrap();
    assert!((got - want).abs() <= tolerance, "{place}: tool {got}, oracle {want}");
}

fn dbm(value: f64) -> Dbm
{
    Dbm::new(value).unwrap()
}

fn metres(value: f64) -> Metres
{
    Metres::new(value).unwrap()
}

/// Returns the distance of a contour that exists.
fn distance(contour: Contour) -> Metres
{
    match contour
    {
        Contour::At(distance) => distance,
        other => panic!("no crossing: {other:?}"),
    }
}

/// Value of a column.
enum Value
{
    Number(f64),
    Text(&'static str),
}

/// Returns the name the oracle gives to a mechanism.
fn mechanism(mechanism: Option<Mechanism>) -> Value
{
    Value::Text(match mechanism.expect("each case has an exclusion area")
    {
        Mechanism::Blocking => "blocking",
        Mechanism::UnwantedEmissions => "unwanted emissions",
        Mechanism::Selectivity => "selectivity",
    })
}

/// Returns the value of the tool for a column of `scenarios.csv`.
fn result(column: &str, study: &Study) -> Value
{
    let model = Model::new(study).unwrap();
    let terms = model.emissions();
    let protection = model.protection();
    let ratio = protection.interference;
    let away = |x| model.on_axis(Side::Away, x, Case::Geometry);
    // The oracle includes the pattern attenuation in its radiated terms.
    let radiated = |eirp: Dbm| (eirp - study.dab.axis_attenuation).value();
    let one_km: Assessment = away(metres(1000.0));
    let radius = |limit: Limit| distance(limit.contour).value();
    Value::Number(match column
    {
        "p_cond_dbm" => study.dab.conducted.value(),
        "eirp_dbm" => radiated(terms.eirp),
        "blk_dbm" => study.receiver.blocking.level.value(),
        "s_db" => terms.rejection.value(),
        "gamma" =>
        {
            let loss = |x| study.propagation.loss(metres(x));
            (loss(1000.0) - loss(100.0)).value() / 10.0
        }
        "ratio_db" => study.criterion.ratio.value(),
        "oob_eirp_dbm" => radiated(terms.unwanted),
        "sel_eirp_dbm" => radiated(terms.selectivity),
        "tot_eirp_dbm" => radiated(terms.interference),
        "oob_minus_sel_db" => (terms.unwanted - terms.selectivity).value(),
        "acir_db" => terms.acir.value(),
        "i_oob_1km_dbm" => one_km.unwanted.value(),
        "i_sel_1km_dbm" => one_km.selectivity.value(),
        "p_dab_1km_dbm" => one_km.dab.value(),
        "oob_near_m" => radius(protection.unwanted.towards),
        "oob_far_m" => radius(protection.unwanted.away),
        "ci_near_m" => radius(ratio.towards),
        "ci_far_m" => radius(ratio.away),
        "blk_m" => radius(protection.blocking),
        "edge_ci_m" => radius(protection.edge),
        "c_cross_dbm" => model.crossover().unwrap().value(),
        "limit_near" => return mechanism(protection.limiting(Reach::Towards)),
        "limit_far" => return mechanism(protection.limiting(Reach::Away)),
        "limit_edge_c" => return mechanism(protection.limiting(Reach::Edge)),
        "c_near_dbm" =>
        {
            let near = distance(ratio.towards.contour);
            model.on_axis(Side::Towards, near, Case::Geometry).wanted.value()
        }
        "c_far_dbm" => away(distance(ratio.away.contour)).wanted.value(),
        "c_at_tower_dbm" =>
        {
            let tower = Position::new(0.0, 0.0).unwrap();
            let pocsag = Position::new(study.separation.value(), 0.0).unwrap();
            model.on_map(tower, pocsag, Case::Geometry).wanted.value()
        }
        "c_min_within_edge_dbm" => away(distance(protection.edge.contour)).wanted.value(),
        "coverage" =>
        {
            let farthest = radius(ratio.away).max(radius(protection.blocking));
            let uncovered = away(metres(farthest)).domain.below_sensitivity;
            return Value::Text(if uncovered { "wanted signal below sensitivity" } else { "yes" });
        }
        other => panic!("no counterpart for the column {other}"),
    })
}

/// Compares each column of a table with the studies of the same names.
fn compare(table: &Table, studies: &[NamedStudy])
{
    let names: Vec<_> = studies.iter().map(|named| named.name).collect();
    assert_eq!(table.cases(), names);
    assert_eq!(table.header.len(), 30, "columns");
    for (row, NamedStudy { name, study, .. }) in table.rows.iter().zip(studies)
    {
        for (column, text) in table.header.iter().zip(row).skip(1)
        {
            let place = format!("{name}, {column}");
            match result(column, study)
            {
                Value::Number(got) => close(text, got, TOLERANCE, &place),
                Value::Text(got) => assert_eq!(got, text, "{place}"),
            }
        }
    }
}

#[test]
fn the_three_scenarios_match_the_oracle()
{
    let mut studies = vec![cases::reference().unwrap()];
    studies.extend(cases::powers().unwrap());
    studies.extend(cases::receivers().unwrap());
    compare(&Oracle::run("scenarios").table("scenarios.csv"), &studies);
}

#[test]
fn the_sensitivity_variants_match_the_oracle()
{
    compare(&Oracle::run("sensitivity").table("sensitivity.csv"), &cases::sensitivity().unwrap());
}

#[test]
fn the_mitigations_match_the_oracle()
{
    compare(&Oracle::run("mitigations").table("mitigations.csv"), &cases::mitigations().unwrap());
}

#[test]
fn the_curves_match_the_oracle()
{
    let table = Oracle::run("curves").table("s1_curves.csv");
    let model = Model::new(&cases::reference().unwrap().study).unwrap();
    assert_eq!((table.header.len(), table.rows.len()), (6, 161), "columns and rows");
    for row in &table.rows
    {
        let x = metres(row[0].parse().unwrap());
        let point = model.on_axis(Side::Towards, x, Case::Geometry);
        for (column, text) in table.header.iter().zip(row).skip(1)
        {
            let got = match column.as_str()
            {
                "c_dbm" => point.wanted.value(),
                "i_oob_dbm" => point.unwanted.value(),
                "i_sel_dbm" => point.selectivity.value(),
                "p_dab_dbm" => point.dab.value(),
                "ci_db" => point.ratio.value(),
                other => panic!("no counterpart for the column {other}"),
            };
            close(text, got, TOLERANCE, &format!("{} m, {column}", row[0]));
        }
    }
}

/// Checks the inputs that no study of the report uses. The values are test
/// inputs, without source.
#[test]
fn the_optional_inputs_match_the_oracle()
{
    let table = Oracle::run("options").table("options.csv");
    let db = |value| Db::new(value).unwrap();
    let reference = cases::reference().unwrap().study;
    let mut curved = reference.clone();
    let points = [(25e3, 70.0), (500e3, 80.0), (1.2e6, 95.0)];
    let points = points.map(|(offset, value)| (Hertz::new(offset).unwrap(), db(value)));
    curved.receiver.selectivity = SelectivityCurve::new(&points).unwrap();
    let curved = Model::new(&curved).unwrap();
    let mut limited = reference.clone();
    limited.criterion.noise = Some(NoiseLimit { figure: db(9.0), ratio: db(-6.0) });
    let limited = Model::new(&limited).unwrap();
    let [mast, pager] = [120.0, 1.5].map(|height| Height::new(height).unwrap());
    let sight = Sight::new(mast, pager, metres(565.0), reference.propagation);
    assert_eq!(table.rows.len(), 7, "rows");
    for row in &table.rows
    {
        let contours = curved.protection().interference;
        let got = match row[0].as_str()
        {
            "curve S" => curved.emissions().rejection.value(),
            "curve C/I near" => distance(contours.towards.contour).value(),
            "curve C/I far" => distance(contours.away.contour).value(),
            "noise I limit" => limited.noise().unwrap().limit.value(),
            "noise distance" => distance(limited.protection().interference.away.contour).value(),
            "elevation at 565 m" => sight.elevation,
            "slant loss at 565 m" => sight.unapplied_loss.value(),
            other => panic!("no counterpart for {other}"),
        };
        close(&row[1], got, 2e-4, &row[0]);
    }
}

#[test]
fn the_reference_values_match_the_oracle()
{
    let table = Oracle::run("reference").table("reference.csv");
    let reference = cases::reference().unwrap().study;
    let rounded = cases::case_study().unwrap().study;
    let mask_case_4 = cases::mask_case_4().unwrap().study.dab.mask;

    let model = Model::new(&reference).unwrap();
    let slides = Model::new(&rounded).unwrap();
    let terms = model.emissions();
    let contour = slides.protection().unwanted;
    let point = slides.on_axis(Side::Towards, metres(100.0), Case::Geometry);
    let in_channel = reference
        .dab
        .mask
        .integrated_level(terms.offset, reference.pocsag.bandwidth, reference.dab.conducted)
        .unwrap();
    let sensitivity =
        slides.level_contour(slides.emissions().unwanted, reference.receiver.sensitivity);
    let one_km = metres(1000.0);
    assert_eq!(table.rows.len(), 20, "rows");

    for row in &table.rows
    {
        let got = match row[0].as_str()
        {
            "wavelength at 173.925 MHz" => reference.propagation.wavelength(),
            "loss at 100 m" => reference.propagation.loss(metres(100.0)).value(),
            "slide 11 in-band EIRP recomputed" => slides.emissions().unwanted.value(),
            "in-band EIRP, unrounded mask" => terms.unwanted.value(),
            "ACLR in 25 kHz, centre value" => terms.aclr.value(),
            "ACLR in 25 kHz, integrated" => (reference.dab.conducted - in_channel).value(),
            "I at 100 m" => point.unwanted.value(),
            "C at x = 100 m" => point.wanted.value(),
            "C/I = 0 dB near side" => distance(contour.towards.contour).value(),
            "C/I = 0 dB far side" => distance(contour.away.contour).value(),
            "I = -111 dBm" => distance(sensitivity).value(),
            "free space loss at 1 km" => reference.propagation.free_space().loss(one_km).value(),
            "log-distance loss at 1 km" => reference.propagation.loss(one_km).value(),
            "mask case 4 at offset" =>
            {
                let level = mask_case_4.level(terms.offset, dbm(60.0)).unwrap();
                (level - dbm(60.0)).value()
            }
            "mask case 1 at offset" => (terms.mask_level - reference.dab.conducted).value(),
            "mask case 4 below case 1 at offset" =>
            {
                (terms.mask_level - mask_case_4.level(terms.offset, dbm(60.0)).unwrap()).value()
            }
            // Context for the report, outside the model.
            "block edge offsets from POCSAG, low"
            | "block edge offsets from POCSAG, high"
            | "DAB+ ERP"
            | "thermal noise in 25 kHz, NF 0" => continue,
            other => panic!("no counterpart for {other}"),
        };
        close(&row[1], got, 1e-4, &row[0]);
    }
}
