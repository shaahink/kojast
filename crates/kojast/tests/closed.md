What the library gives out can gain a field, an order, a kind, a state or a code, and no program
that uses it stops compiling. So a program can neither build these types field by field nor match
them in full. Each piece below is a program that the compiler has to refuse, but for the first and
the last. They are tests of the documentation: `cargo test -p kojast --doc`.

# What a program does in their place

```
#![allow(unreachable_patterns)]
use kojast::{Entry, Kind, Problem, Problems, Question, Row, Sort, State, Status, Taken, View};
let question = Question::new("a").sort(Sort::Size).view(View::Tidy).limit(5).problems(1);
assert_eq!((question.query().text, question.query().limit), ("a", 5));
fn row(Row { path, entry: Entry { kind, size, modified, .. }, .. }: Row) -> bool {
    matches!(kind, Kind::File | Kind::Folder) && size.is_some() && modified > 0 && path.has_root()
}
fn about(Taken { root, taken_at, age_seconds, .. }: Taken) -> bool {
    root.has_root() && taken_at > age_seconds
}
fn wrong(Problems { count, first, .. }: Problems) -> bool {
    let named = |Problem { path, error, .. }: &Problem| path.has_root() && !error.is_empty();
    count > 0 && first.iter().all(named)
}
fn is_live(state: State, status: Status) -> bool {
    match (state, status) {
        (State::Live, Status::Complete) => true,
        _ => false,
    }
}
```

# A question is not built field by field

```compile_fail,E0639
let query = kojast::Query {
    text: "a",
    sort: kojast::Sort::Path,
    limit: 1,
    view: kojast::View::All,
    problems: 1,
};
```

# A row is not taken apart in full

```compile_fail,E0638
fn all(kojast::Row { path, entry }: kojast::Row) {}
```

```compile_fail,E0638
fn all(kojast::Entry { kind, size, modified }: kojast::Entry) {}
```

# A list of problems is not taken apart in full

```compile_fail,E0638
fn all(kojast::Problems { count, first }: kojast::Problems) {}
```

```compile_fail,E0638
fn all(kojast::Problem { path, error }: kojast::Problem) {}
```

# What an answer says of itself is not taken apart in full

```compile_fail,E0638
fn all(kojast::Taken { root, taken_at, age_seconds }: kojast::Taken) {}
```

```compile_fail,E0638
fn all(trust: kojast::Trust<()>) {
    let kojast::Trust {
        status, state, reasons, pending, unwatched_folders, taken, refused_folders, failed_entries,
    } = trust;
}
```

# No kind, order, view, state, status, reason or error is matched in full

```compile_fail,E0004
use kojast::Kind::{self, *};
fn all(kind: Kind) { match kind { File | Folder | Link | Other => {} } }
```

```compile_fail,E0004
use kojast::Sort::{self, *};
fn all(sort: Sort) { match sort { Path | Size => {} } }
```

```compile_fail,E0004
use kojast::View::{self, *};
fn all(view: View) { match view { All | Tidy => {} } }
```

```compile_fail,E0004
use kojast::State::{self, *};
fn all(state: State) { match state { Scanning | Behind | Degraded | Live | Saved => {} } }
```

```compile_fail,E0004
use kojast::Status::{self, *};
fn all(status: Status) { match status { Complete | Partial => {} } }
```

```compile_fail,E0004
use kojast::Reason::{self, *};
fn all(reason: Reason) { match reason { Scanning | Behind | Degraded | Denied | Failed => {} } }
```

```compile_fail,E0004
use kojast::Unread::{self, *};
fn all(why: Unread) { match why { TooManyWords(_) | NotBuilt(_) => {} } }
```

```compile_fail,E0004
use kojast::Error::{self, *};
fn all(why: Error) {
    match why {
        Io { .. } | Format { .. } | Time | Unsupported(_) | Service(_) | Query(_) | NotInIndex(_)
        | Search(_) | Misfit(_) | Worker(_) => {}
    }
}
```

# The form of 0.1.0 is not given out

```compile_fail,E0432
use kojast::{Asked, NotAnswered, ask};
```

```compile_fail,E0432
use kojast::request;
```

```compile_fail,E0432
use kojast::error_in;
```

# The client is

```
use kojast::{Answered, Client, Code, Refused, Reply, Report, Unanswered, Why, service_folder};
```
