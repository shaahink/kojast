//! The index, taken from outside: builds the `kojast` program, runs it, and reads
//! the JSON it prints. The reader is written apart from the product's own, so that
//! a fault in how the product writes paths cannot cancel itself out.

use crate::Result;
use crate::compare::Listing;

/// What the index said about a root.
#[derive(Debug)]
pub struct Dump {
    pub listing: Listing,
    /// `complete` or `partial`.
    pub status: String,
    /// Entries the index admits it could not read. They are not in `listing`.
    pub failed: usize,
}

/// Reads the output of `kojast search "" --json`.
fn parse(_json: &[u8]) -> Result<Dump> {
    Ok(Dump {
        listing: Listing::default(),
        status: String::new(),
        failed: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::{Kind, Row};
    use std::ffi::OsString;

    #[cfg(unix)]
    const ODD: (&str, &str) = (r#"{"bytes":[111,255]}"#, r#"{"units":[111,55296]}"#);
    #[cfg(windows)]
    const ODD: (&str, &str) = (r#"{"units":[111,55296]}"#, r#"{"bytes":[111,255]}"#);

    fn odd_name() -> OsString {
        #[cfg(unix)]
        return std::os::unix::ffi::OsStringExt::from_vec(vec![111, 255]);
        #[cfg(windows)]
        return std::os::windows::ffi::OsStringExt::from_wide(&[111, 55296]);
    }

    fn answer(results: &str) -> String {
        format!(
            r#"{{"status":"partial","root":"r","taken_at":1,"age_seconds":0,
                "refused":[{{"path":"shut","error":"no"}}],"failed":[],
                "results":[{results}]}}"#
        )
    }

    #[test]
    fn every_part_of_the_dump_is_read() -> Result<()> {
        let results = format!(
            r#"{{"path":"a","kind":"file","size":5,"modified":-3}},
               {{"path":"a","kind":"folder","size":null,"modified":7}},
               {{"path":{},"kind":"link","size":null,"modified":7}}"#,
            ODD.0
        );
        let dump = parse(answer(&results).as_bytes())?;
        let row = |path: OsString, kind, size, modified| Row {
            path,
            kind,
            size,
            modified: Some(modified),
        };
        // Both rows for "a" are kept, so that the comparison sees the duplicate.
        let expected = [
            row("a".into(), Kind::File, Some(5), -3),
            row("a".into(), Kind::Folder, None, 7),
            row(odd_name(), Kind::Link, None, 7),
        ];
        assert_eq!(dump.listing.rows, expected);
        assert_eq!(dump.listing.unlisted, ["shut"]);
        assert_eq!((dump.status.as_str(), dump.failed), ("partial", 0));
        Ok(())
    }

    #[test]
    fn a_dump_that_is_not_understood_is_an_error() {
        let foreign = format!(
            r#"{{"path":{},"kind":"file","size":1,"modified":1}}"#,
            ODD.1
        );
        for bad in [
            String::new(),
            "{}".into(),
            answer(r#"{"path":"a","kind":"new","size":1,"modified":1}"#),
            answer(r#"{"path":"a","kind":"file","size":-1,"modified":1}"#),
            answer(r#"{"path":"a","kind":"file","size":1}"#),
            answer(r#"{"kind":"file","size":1,"modified":1}"#),
            answer(&foreign),
        ] {
            assert!(parse(bad.as_bytes()).is_err(), "accepted: {bad}");
        }
    }
}
