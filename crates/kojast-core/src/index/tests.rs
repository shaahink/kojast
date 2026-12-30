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

impl Index {
    /// The same entries, held by the map and by the blocks.
    pub fn both(rows: Vec<Row>) -> Result<[Index; 2], Misfit> {
        let blocks = Blocks::from_rows(rows.clone())?;
        Ok([Index::from_rows(rows)?, Index(Held::Blocks(blocks))])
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
