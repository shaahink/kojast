What a client adds to a typed text by the methods of a question, and not by writing into the
text. An open quote in what is typed goes on to the end of the text and would swallow it.

```
use kojast::{Entry, Index, Kind, Only, Question, Row, SavedIndex, search};
let row = |path: &str, kind| Row::new(path.into(), Entry::new(kind, None, 0));
let rows = vec![
    row("my song.mp3", Kind::File),
    row("my song.flac", Kind::File),
    row("my song.txt", Kind::File),
    row("other.mp3", Kind::File),
    row("my song ext:mp3", Kind::Folder),
    row("my song.mp3 old", Kind::Folder),
];
let index = SavedIndex {
    root: std::path::absolute("/made-up").unwrap(),
    taken_at: 1,
    refused: Vec::new(),
    failed: Vec::new(),
    entries: Index::from_rows(rows).unwrap(),
};
let total = |question: &Question| search(&index, &question.query(), 2).map(|found| found.total);
let typed = || Question::new("\"my song");
assert_eq!(total(&typed()).unwrap(), 5);
assert_eq!(total(&typed().endings(["mp3"])).unwrap(), 1);
assert_eq!(total(&typed().endings(["MP3", ".flac"])).unwrap(), 2);
assert_eq!(total(&typed().only(Only::Audio)).unwrap(), 2);
assert_eq!(total(&typed().only(Only::Files)).unwrap(), 3);
assert_eq!(total(&typed().only(Only::Folders)).unwrap(), 2);
// Each narrows the rest, and what is typed does too.
assert_eq!(total(&typed().only(Only::Audio).endings(["mp3"])).unwrap(), 1);
assert_eq!(total(&typed().only(Only::Folders).endings(["mp3"])).unwrap(), 0);
assert_eq!(total(&Question::new("*.mp3 my").only(Only::Audio)).unwrap(), 1);
// What a text cannot say is refused, and is never looked for as something else.
for wrong in ["", "my song", "mp3;flac", "a\"b", "m*", "a/b"] {
    assert!(total(&typed().endings([wrong])).is_err(), "{wrong}");
}
assert!(total(&typed().endings([""; 0])).is_err());
```
