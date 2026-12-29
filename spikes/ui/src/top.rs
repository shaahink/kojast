//! Reading an answer of the engine without keeping all of it.
//!
//! The engine sends every match, which for a short query is most of the index. The
//! window can show a list of any length but nobody reads half a million rows, so
//! only the first [`MOST`] in the wished order are kept, and the rest are counted as
//! they go by. Memory then depends on that number and not on the size of the index.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::fmt;
use std::path::MAIN_SEPARATOR;

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use crate::engine::{Problem, Problems, Row};

/// The most rows that are kept of one answer.
pub const MOST: usize = 100_000;

#[derive(Clone, Copy, PartialEq)]
pub enum By {
    Name,
    Path,
    Size,
    Modified,
}

/// What a row is ordered by. One answer uses one kind only.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Text(String),
    Number(i128),
}

struct Ranked {
    rank: Rank,
    /// Its place in the engine's answer, which is in the order of the paths.
    place: usize,
    down: bool,
    row: Row,
}

impl Ord for Ranked {
    fn cmp(&self, other: &Ranked) -> Ordering {
        let by_rank = self.rank.cmp(&other.rank);
        let by_rank = if self.down { by_rank.reverse() } else { by_rank };
        by_rank.then(self.place.cmp(&other.place))
    }
}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Ranked) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Ranked {
    fn eq(&self, other: &Ranked) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Ranked {}

/// The first rows of an answer in one order, and how many there were.
pub struct Top {
    by: By,
    down: bool,
    seen: usize,
    /// The last of the kept rows is on top, ready to make way for a better one.
    kept: BinaryHeap<Ranked>,
}

impl Top {
    pub fn new(by: By, down: bool) -> Top {
        Top {
            by,
            down,
            seen: 0,
            kept: BinaryHeap::new(),
        }
    }

    fn offer(&mut self, row: Row) {
        let rank = match self.by {
            By::Name => Rank::Text(name(&row.path.text).to_lowercase()),
            By::Path => Rank::Number(self.seen as i128),
            By::Modified => Rank::Number(row.modified.into()),
            // What has no size comes last, whichever way.
            By::Size => Rank::Number(match row.size {
                Some(size) => size.into(),
                None if self.down => -1,
                None => i128::MAX,
            }),
        };
        let ranked = Ranked {
            rank,
            place: self.seen,
            down: self.down,
            row,
        };
        self.seen += 1;
        if self.kept.len() < MOST {
            self.kept.push(ranked);
        } else if let Some(mut last) = self.kept.peek_mut()
            && ranked < *last
        {
            *last = ranked;
        }
    }

    /// The kept rows in their order, and the number of all rows.
    pub fn finish(self) -> (Vec<Row>, usize) {
        let rows = self.kept.into_sorted_vec();
        (rows.into_iter().map(|ranked| ranked.row).collect(), self.seen)
    }
}

/// Another order for rows that are all there. Equal rows stay as they were.
pub fn order(rows: &[Row], by: By, down: bool) -> Vec<u32> {
    let mut order: Vec<u32> = (0..rows.len() as u32).collect();
    let row = |i: &u32| &rows[*i as usize];
    match by {
        By::Path => order.sort_by(|a, b| row(a).path.text.cmp(&row(b).path.text)),
        By::Name => order.sort_by_cached_key(|i| name(&row(i).path.text).to_lowercase()),
        By::Modified => order.sort_by_key(|i| row(i).modified),
        By::Size if down => order.sort_by_key(|i| row(i).size),
        By::Size => order.sort_by_key(|i| (row(i).size.is_none(), row(i).size)),
    }
    if down {
        order.reverse();
    }
    order
}

pub fn name(path: &str) -> &str {
    path.rsplit(MAIN_SEPARATOR).next().unwrap_or(path)
}

/// What an answer says besides its rows.
pub struct Trouble {
    pub refused: Vec<Problem>,
    pub failed: Vec<Problem>,
}

/// Reads one answer to `search`, giving its rows to `top` one by one.
pub fn read(line: &[u8], top: &mut Top) -> Result<Trouble, serde_json::Error> {
    let mut input = serde_json::Deserializer::from_slice(line);
    let trouble = input.deserialize_map(Whole(top))?;
    input.end()?;
    Ok(trouble)
}

struct Whole<'a>(&'a mut Top);

impl<'de> Visitor<'de> for Whole<'_> {
    type Value = Trouble;

    fn expecting(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        text.write_str("an answer to a search")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Trouble, A::Error> {
        let (mut refused, mut failed) = (None, None);
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "refused_folders" => refused = Some(map.next_value::<Problems>()?.first),
                "failed_entries" => failed = Some(map.next_value::<Problems>()?.first),
                "results" => map.next_value_seed(Rows(&mut *self.0))?,
                _ => drop(map.next_value::<IgnoredAny>()?),
            }
        }
        let missing = serde::de::Error::missing_field;
        Ok(Trouble {
            refused: refused.ok_or_else(|| missing("refused_folders"))?,
            failed: failed.ok_or_else(|| missing("failed_entries"))?,
        })
    }
}

struct Rows<'a>(&'a mut Top);

impl<'de> DeserializeSeed<'de> for Rows<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, input: D) -> Result<(), D::Error> {
        input.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Rows<'_> {
    type Value = ();

    fn expecting(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        text.write_str("the rows of an answer")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut rows: A) -> Result<(), A::Error> {
        while let Some(row) = rows.next_element::<Row>()? {
            self.0.offer(row);
        }
        Ok(())
    }
}
