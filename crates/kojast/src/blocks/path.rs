//! Paths as bytes.

/// Names that are not valid Unicode, each in its own way: on Linux bytes that are no
/// UTF-8, on Windows a lone surrogate (`a_name_need_not_be_unicode_and_is_listed_unchanged`).
#[cfg(test)]
pub fn odd_names() -> Vec<std::ffi::OsString> {
    #[cfg(unix)]
    let odd = |before: &str, after: &str| {
        let bytes = [before.as_bytes(), b"\xFF", after.as_bytes()].concat();
        std::os::unix::ffi::OsStringExt::from_vec(bytes)
    };
    #[cfg(windows)]
    let odd = |before: &str, after: &str| {
        let units = before.encode_utf16().chain([0xD800]);
        let units: Vec<u16> = units.chain(after.encode_utf16()).collect();
        std::os::windows::ffi::OsStringExt::from_wide(&units)
    };
    vec![odd("x", "Y"), odd("", ""), odd("\u{c4}a", ".csproj")]
}
