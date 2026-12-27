//! The exported tables hold the bytes that the report quotes.
//!
//! `tests/golden` is a copy of these tables. A change of a default input or of
//! the model shows here as a difference. The oracle test checks the values.

// `clippy.toml` accepts these in test functions, not in their helpers.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, process};

/// Directory deleted on drop.
struct Scratch(PathBuf);

impl Drop for Scratch
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Reads the files of a directory, by name.
fn files(directory: &Path) -> BTreeMap<String, Vec<u8>>
{
    fs::read_dir(directory)
        .unwrap()
        .map(|entry|
        {
            let entry = entry.unwrap();
            (entry.file_name().into_string().unwrap(), fs::read(entry.path()).unwrap())
        })
        .collect()
}

#[test]
fn the_default_tables_keep_their_bytes()
{
    let scratch = Scratch(env::temp_dir().join(format!("pocsag-golden-{}", process::id())));
    fs::create_dir_all(&scratch.0).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_export")).arg(&scratch.0).output().unwrap();
    assert!(output.status.success());
    let exported = files(&scratch.0.join("data/tool"));
    let golden = files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden"));
    assert_eq!(golden.len(), 9);
    assert!(exported.keys().eq(golden.keys()), "{:?}", exported.keys());
    for (name, bytes) in &golden
    {
        let tool = String::from_utf8_lossy(&exported[name]);
        let golden = String::from_utf8_lossy(bytes);
        for (line, (tool, golden)) in (1..).zip(tool.lines().zip(golden.lines()))
        {
            assert_eq!(tool, golden, "{name}, line {line}");
        }
        assert_eq!(&exported[name], bytes, "{name}");
    }
}
