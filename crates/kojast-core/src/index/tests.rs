//! What the live rules need of the index, asked of the map and of the blocks.

use super::*;
use crate::Kind;

pub fn entry(kind: Kind) -> Entry {
    Entry {
        kind,
        size: None,
        modified: 0,
    }
}

impl From<Map> for Index {
    fn from(map: Map) -> Self {
        Index(Held::Map(map))
    }
}

impl TryFrom<Index> for Map {
    type Error = String;

    fn try_from(index: Index) -> Result<Self, String> {
        match index.0 {
            Held::Map(map) => Ok(map),
            Held::Blocks(_) | Held::Both(_) => Err("this is no map alone".into()),
        }
    }
}

impl TryFrom<Index> for Blocks {
    type Error = String;

    fn try_from(index: Index) -> Result<Self, String> {
        match index.0 {
            Held::Blocks(blocks) => Ok(blocks),
            Held::Map(_) | Held::Both(_) => Err("these are no blocks alone".into()),
        }
    }
}

impl Index {
    /// The same entries, held by the map and by the blocks.
    pub fn both(rows: Vec<Row>) -> Result<[Index; 2], Misfit> {
        let blocks = Blocks::from_rows(rows.clone())?;
        Ok([Index::from_rows(rows)?, blocks.into()])
    }
}

/// `d` has the folders `e` with `x` in it and `empty`, and the file `f`; `d2` is after it.
fn tree() -> Result<[Index; 2], Misfit> {
    let paths = ["d", "d/e", "d/e/x", "d/empty", "d/f", "d2"];
    let row = |path: &str| Row {
        path: path.into(),
        entry: entry(match path {
            "d/e/x" | "d/f" => Kind::File,
            _ => Kind::Folder,
        }),
    };
    Index::both(paths.map(row).to_vec())
}

fn paths(index: &Index) -> Vec<String> {
    let shown = |row: Row| row.path.to_string_lossy().replace('\\', "/");
    index.rows().map(shown).collect()
}

/// A clone is the snapshot that answers are to be given from (`docs/decisions.md`, K60 to K83).
/// The functions about packing do nothing for a map.
#[test]
fn a_clone_stays_as_it_is_and_packing_changes_no_entry() -> Result<(), Misfit> {
    let [map, blocks] = tree()?;
    let mut shadow = Index::in_shadow(Compared::Everything);
    for row in map.rows() {
        // With the separator of the system, as the engine gives paths; the map keeps them as given.
        shadow.put(&row.path.components().collect::<PathBuf>(), row.entry)?;
    }
    for mut index in [map, blocks, shadow] {
        let (then, before) = (index.clone(), paths(&index));
        index.scan_is_over()?;
        assert!(!index.is_loose());
        index.remove("d/e".as_ref());
        while !index.pack_some(1)? {}
        assert_eq!(paths(&index), ["d", "d/empty", "d/f", "d2"]);
        assert_eq!(paths(&then), before);
        assert_eq!(index.shadow().and_then(Shadow::difference), None);
    }
    Ok(())
}

/// X35, first point: `Live` says of a folder that was given up either that it may be old or
/// that it failed, by whether something is known below it.
#[test]
fn it_is_known_whether_anything_is_below_a_folder() -> Result<(), Misfit> {
    for index in tree()? {
        let has = ["", "d", "d/e", "d/empty", "d/f", "d2", "no"];
        let has = has.map(|path| index.has_below(path.as_ref()));
        assert_eq!(has, [true, true, true, false, false, false, false]);
    }
    let [map, blocks] = Index::both(Vec::new())?;
    assert!(!map.has_below("".as_ref()) && !blocks.has_below("".as_ref()));
    Ok(())
}

/// X35, second point. A name that is not known stays unknown.
#[test]
fn a_name_whose_details_failed_is_kept_as_it_is_known() -> Result<(), Misfit> {
    let failed = ["e", "new"].map(OsString::from).into();
    let listed = [("f".into(), entry(Kind::File))].into();
    for mut index in tree()? {
        let gone = index.set_children("d".as_ref(), &listed, &BTreeSet::new(), &failed);
        assert_eq!(gone, Ok(vec!["empty".into()]));
        assert_eq!(paths(&index), ["d", "d/e", "d/e/x", "d/f", "d2"]);
    }
    Ok(())
}

/// X35, fourth point.
#[test]
fn what_went_below_a_refused_folder_is_said() -> Result<(), Misfit> {
    for mut index in tree()? {
        assert_eq!(index.clear_below("d2".as_ref()), [""; 0]);
        assert_eq!(index.clear_below("d".as_ref()), ["e", "empty", "f"]);
        assert_eq!(paths(&index), ["d", "d2"]);
        assert_eq!(index.clear_below("".as_ref()), ["d", "d2"]);
        assert_eq!(index.len(), 0);
    }
    Ok(())
}

/// K74. Both refuse the same, and nothing is changed then.
#[test]
fn an_entry_without_its_folder_or_twice_is_a_misfit() -> Result<(), Misfit> {
    let file = entry(Kind::File);
    let none = BTreeSet::new();
    for mut index in tree()? {
        let before = paths(&index);
        for path in ["no/x", "d/f/x", "", "..", "/x", "d/e/x/y"] {
            let misfit = Err(Misfit::NoFolder(path.into()));
            assert_eq!(index.put(path.as_ref(), file), misfit, "{path}");
        }
        for (folder, name) in [("no", "x"), ("d/f", "x"), ("d", "a/b"), ("d", "..")] {
            let path = Path::new(folder);
            let listed = [("a".into(), file), (name.into(), file)];
            let given = index.set_children(path, &listed.into(), &none, &none);
            assert!(matches!(given, Err(Misfit::NoFolder(_))), "{folder} {name}");
        }
        assert_eq!(paths(&index), before);
        // Nothing is said of a folder that is not known, and nothing is wrong.
        let given = index.set_children("no".as_ref(), &BTreeMap::new(), &none, &none);
        assert_eq!(given, Ok(Vec::new()));
        assert_eq!(index.put("d2/x".as_ref(), file), Ok(None));
    }
    let row = |path: &str| Row {
        path: path.into(),
        entry: file,
    };
    let twice = Index::both(vec![row("a"), row("b"), row("a")]).err();
    assert_eq!(twice, Some(Misfit::Twice("a".into())));
    let rows = vec![row("a"), row("a/x")];
    let none = [Map::from_rows(rows.clone()).err(), Index::both(rows).err()];
    assert_eq!(none, [(); 2].map(|()| Some(Misfit::NoFolder("a/x".into()))));
    Ok(())
}
