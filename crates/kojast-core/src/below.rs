//! A folder that a text names, and where it is below the root of an index. It is compared name
//! by name, letter by letter in lower case, with the root in the spellings that [`Roots`] has
//! and in no other: nothing here asks the disk what else leads to the same folder.

use std::path::{MAIN_SEPARATOR, MAIN_SEPARATOR_STR, Path, PathBuf};

use crate::search::lower;

/// A full path as it was typed, with the system's separator, each once, and none at its end
/// but for the top of a disk, which is none without it.
pub(crate) fn regular(typed: &str) -> String {
    let typed = typed.replace(std::path::is_separator, MAIN_SEPARATOR_STR);
    let path: PathBuf = Path::new(&typed).components().collect();
    path.to_string_lossy().into_owned()
}

/// The names of a full path in lower case. What stands before the first separator is one too,
/// so that a path from the top of a disk is not taken for one from anywhere else.
fn names(path: &str) -> Vec<String> {
    let path = path.trim_end_matches(MAIN_SEPARATOR);
    path.split(MAIN_SEPARATOR).map(lower).collect()
}

/// A path that Windows resolved, `\\?\C:\dir`, as a person writes it. Any other as it is.
fn plain(resolved: &str) -> String {
    let Some(rest) = resolved.strip_prefix(r"\\?\") else {
        return resolved.into();
    };
    match rest.strip_prefix(r"UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => rest.into(),
    }
}

/// The spellings of a root under which an index knows its folders.
pub struct Roots {
    given: String,
    names: Vec<Vec<String>>,
}

impl Roots {
    /// The root as it was `given`, and as the system resolved it, if that is known.
    pub fn new(given: &Path, resolved: Option<&Path>) -> Self {
        let given = given.to_string_lossy().into_owned();
        let mut all = vec![names(&given)];
        if let Some(resolved) = resolved {
            let resolved = resolved.to_string_lossy();
            all.extend([names(&resolved), names(&plain(&resolved))]);
        }
        Roots { given, names: all }
    }

    /// The root as it was given.
    pub(crate) fn given(&self) -> &str {
        &self.given
    }

    /// The names that lead from the root to `folder`: none for the root itself, and `None` for
    /// a folder that is not below it.
    pub(crate) fn names_to(&self, folder: &str) -> Option<Vec<String>> {
        let folder = names(folder);
        let mut roots = self.names.iter();
        roots.find_map(|root| folder.strip_prefix(&root[..]).map(<[_]>::to_vec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With `/` for the separator of the system.
    fn native(path: &str) -> String {
        path.replace('/', MAIN_SEPARATOR_STR)
    }

    #[test]
    fn a_typed_folder_has_one_form() {
        for (typed, expected) in [
            ("/srv/dir", "/srv/dir"),
            ("/srv/dir/", "/srv/dir"),
            ("/srv//My Dir/./x//", "/srv/My Dir/x"),
            ("/", "/"),
            // It is not followed, so no index has it.
            ("/srv/../x", "/srv/../x"),
        ] {
            assert_eq!(regular(typed), native(expected), "{typed}");
        }
    }

    #[test]
    fn a_folder_is_below_the_root_in_its_own_spellings_alone() {
        let roots = Roots::new(native("/Srv/One").as_ref(), Some(native("/disk").as_ref()));
        let to = |folder: &str| roots.names_to(&native(folder));
        let names = |names: &[&str]| Some(names.iter().map(|name| name.to_string()).collect());
        for (folder, expected) in [
            ("/srv/one", names(&[])),
            ("/SRV/ONE/Sub/\u{c4}", names(&["sub", "\u{e4}"])),
            ("/disk/sub", names(&["sub"])),
            ("/srv/one2", None),
            ("/srv/on", None),
            ("/srv", None),
            ("/", None),
            ("srv/one", None),
        ] {
            assert_eq!(to(folder), expected, "{folder}");
        }
        let top = Roots::new(native("/").as_ref(), None);
        assert_eq!(top.names_to(&native("/")), names(&[]));
        assert_eq!(top.names_to(&native("/srv")), names(&["srv"]));
        assert_eq!(top.names_to("c:"), None);
    }

    #[test]
    fn a_resolved_root_of_windows_has_a_plain_form() {
        for (resolved, expected) in [
            (r"\\?\C:\dir", r"C:\dir"),
            (r"\\?\UNC\server\share\dir", r"\\server\share\dir"),
            (r"\\server\share", r"\\server\share"),
            ("/srv", "/srv"),
        ] {
            assert_eq!(plain(resolved), expected);
        }
    }
}
