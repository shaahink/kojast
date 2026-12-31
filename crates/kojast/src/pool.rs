//! A small pool of threads for searching, there when a question comes. It is the second
//! [`Threads`]; the first is the thread that asks, `Caller`. How many threads there are is
//! for whoever makes the pool to say: nothing here asks the machine. How long a share takes
//! is not watched either; a search asks its `Stop` once a block.
//!
//! Who asks owns the question and does its shares too. The threads of the pool are only
//! told of it, so a thread that comes late finds nothing and holds no snapshot of the index.
//!
//! The engine searches through a pool for as many threads as it has listers. A saved index is
//! searched on the thread that asks.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};

use kojast_core::Threads;

use crate::Error;
use crate::threads::start;

/// A call to help with one question.
type Call = Box<dyn FnOnce() + Send>;

/// Threads that wait to be called. They end when the pool is dropped, because their
/// channels close then. Nobody waits for that: no share runs any more, as asking borrows
/// the pool until the last one is over.
pub struct Pool {
    /// One for each thread. With one for all, the threads would wake one after the other.
    helpers: Vec<Sender<Call>>,
    /// How many calls went out, which says whose turn is next. Were the first always called
    /// first, small questions asked at once would all wait for it while the others sleep.
    called: AtomicUsize,
}

impl Pool {
    /// For so many threads together with the one that asks. For one, none is started.
    pub fn new(threads: usize) -> Result<Self, Error> {
        let mut helpers = Vec::new();
        for _ in 1..threads {
            let (helper, calls) = channel::<Call>();
            start(move || calls.into_iter().for_each(|call| call()))?;
            helpers.push(helper);
        }
        Ok(Pool {
            helpers,
            called: AtomicUsize::new(0),
        })
    }
}

/// One question, held by the threads that work on it and by nobody else.
struct Question<T, F> {
    share: F,
    count: usize,
    /// The next share that nobody has begun.
    next: AtomicUsize,
    /// The last field, so dropped last: when this channel closes, `share` is gone, and with
    /// it the snapshot in it.
    done: Sender<(usize, T)>,
}

impl<T, F: Fn(usize) -> T> Question<T, F> {
    /// Does shares until none is left to begin. A share that panics is not handed in, and
    /// this thread does no more for the question; it stays there for the next one.
    fn work(self: Arc<Self>) {
        // What a panic leaves half done is dropped with the share, so nobody sees it.
        let worked = catch_unwind(AssertUnwindSafe(move || {
            loop {
                let i = self.next.fetch_add(1, Ordering::Relaxed);
                if i >= self.count || self.done.send((i, (self.share)(i))).is_err() {
                    return;
                }
            }
        }));
        // Dropped: who asks sees that the share is missing; the panic has printed its text.
        let _ = worked;
    }
}

impl Threads for Pool {
    fn count(&self) -> usize {
        self.helpers.len() + 1
    }

    fn share_out<T: Send + 'static>(
        &self,
        count: usize,
        share: impl Fn(usize) -> T + Send + Sync + 'static,
    ) -> Option<Vec<T>> {
        let (done, parts) = channel();
        let question = Arc::new(Question {
            share,
            count,
            next: AtomicUsize::new(0),
            done,
        });
        let calls = count.saturating_sub(1).min(self.helpers.len());
        let turn = self.called.fetch_add(calls, Ordering::Relaxed) % self.helpers.len().max(1);
        for helper in self.helpers.iter().cycle().skip(turn).take(calls) {
            let question = Arc::downgrade(&question);
            let call = move || {
                if let Some(question) = question.upgrade() {
                    question.work();
                }
            };
            // Dropped: a thread that is gone cannot help, and who asks does its shares.
            drop(helper.send(Box::new(call)));
        }
        question.work();
        // Ends when the last thread has let go of the question, whatever became of it.
        let mut parts: Vec<_> = parts.into_iter().collect();
        parts.sort_unstable_by_key(|(i, _)| *i);
        let is_whole = parts.len() == count;
        is_whole.then(|| parts.into_iter().map(|(_, part)| part).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{RecvTimeoutError, Sender, TryRecvError, channel};
    use std::sync::{Arc, Barrier, Condvar, Mutex, PoisonError};
    use std::thread;
    use std::time::{Duration, Instant};

    use kojast_core::{Blocks, Caller, Stop, Stopped, Wanted};

    use super::*;
    use crate::{Entry, Kind, Query, Row, Sort, View};

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

    /// How long a test may take before it counts as hanging. None waits for this to pass.
    const LIMIT: Duration = Duration::from_secs(60);

    /// Runs a test on a thread of its own, so that one that hangs is red and says so.
    fn in_time(test: &str, body: impl FnOnce() -> Result<()> + Send + 'static) -> Result<()> {
        let (over, ended) = channel::<()>();
        let body = thread::spawn(move || {
            let _over = over;
            body()
        });
        let ended = ended.recv_timeout(LIMIT);
        assert_ne!(ended, Err(RecvTimeoutError::Timeout), "{test} hangs");
        body.join()
            .unwrap_or_else(|why| std::panic::resume_unwind(why))
    }

    thread_local! {
        /// Dropped when the thread ends.
        static HELD: RefCell<Option<Sender<()>>> = const { RefCell::new(None) };
    }

    /// Lets this thread hold `end` until it ends.
    fn hold(end: &Sender<()>) {
        HELD.with(|held| held.replace(Some(end.clone())));
    }

    #[test]
    fn the_shares_come_back_in_order() -> Result<()> {
        in_time("the_shares_come_back_in_order", || {
            let pool = Pool::new(4)?;
            // Four at once, and each is over only after the one that follows it.
            let turn = (Mutex::new(4), Condvar::new());
            let parts = pool.share_out(4, move |i| {
                let mut left = turn.0.lock().unwrap_or_else(PoisonError::into_inner);
                while *left != i + 1 {
                    left = turn.1.wait(left).unwrap_or_else(PoisonError::into_inner);
                }
                *left = i;
                turn.1.notify_all();
                i * 10
            });
            assert_eq!(parts, Some(vec![0, 10, 20, 30]));
            for count in [0, 1, 2, 3, 1000] {
                assert_eq!(pool.share_out(count, |i| i), Some((0..count).collect()));
            }
            Ok(())
        })
    }

    #[test]
    fn a_share_that_panics_gives_none_and_the_pool_goes_on() -> Result<()> {
        in_time("a_share_that_panics_gives_none", || {
            for threads in [1, 4] {
                let pool = Pool::new(threads)?;
                for bad in 0..8 {
                    let parts = pool.share_out(8, move |i| assert_ne!(i, bad, "on purpose"));
                    assert_eq!(parts, None, "share {bad} of 8 with {threads} threads");
                }
                // On every thread at once, also on the one that asks.
                let all = Barrier::new(threads);
                let parts = pool.share_out(threads, move |i| {
                    all.wait();
                    assert_eq!(i, usize::MAX, "on purpose");
                });
                assert_eq!(parts, None);
                // This needs every thread, so none was lost.
                let all = Barrier::new(threads);
                let parts = pool.share_out(threads, move |i| {
                    all.wait();
                    i
                });
                assert_eq!(parts, Some((0..threads).collect()));
            }
            Ok(())
        })
    }

    #[test]
    fn a_share_that_panics_costs_another_caller_nothing() -> Result<()> {
        in_time("a_share_that_panics_costs_another_caller_nothing", || {
            let pool = Arc::new(Pool::new(3)?);
            let (begun, open) = (Arc::new(Barrier::new(4)), Arc::new(Barrier::new(4)));
            let over = Arc::new(Barrier::new(2));
            let other = {
                let (pool, begun) = (pool.clone(), begun.clone());
                let (open, over) = (open.clone(), over.clone());
                thread::spawn(move || {
                    let parts = pool.share_out(3, move |i| {
                        begun.wait();
                        open.wait();
                        assert_ne!(i, 1, "on purpose");
                    });
                    over.wait();
                    parts
                })
            };
            begun.wait();
            // Begun before the panic, and over only after the other has its answer.
            let parts = pool.share_out(20, move |i| {
                match i {
                    0 => drop(open.wait()),
                    19 => drop(over.wait()),
                    _ => {}
                }
                ("own", i)
            });
            assert_eq!(parts, Some((0..20).map(|i| ("own", i)).collect()));
            assert_eq!(other.join().ok(), Some(None));
            Ok(())
        })
    }

    #[test]
    fn eight_callers_at_once_each_get_their_own_shares() -> Result<()> {
        in_time("eight_callers_at_once", || {
            let pool = Arc::new(Pool::new(4)?);
            let met = Arc::new(Barrier::new(8));
            let callers = (0..8).map(|caller| {
                let (pool, met) = (Arc::clone(&pool), Arc::clone(&met));
                thread::spawn(move || {
                    for question in 0..50 {
                        let met = Arc::clone(&met);
                        // The first shares of all eight meet, so all are asked at once.
                        let parts = pool.share_out(20, move |i| {
                            if i == 0 {
                                met.wait();
                            }
                            (caller, question, i)
                        });
                        let own = (0..20).map(|i| (caller, question, i)).collect();
                        assert_eq!(parts, Some(own));
                    }
                })
            });
            let callers: Vec<_> = callers.collect();
            for caller in callers {
                assert!(caller.join().is_ok(), "a caller got other shares");
            }
            Ok(())
        })
    }

    #[test]
    fn small_questions_call_different_threads() -> Result<()> {
        in_time("small_questions_call_different_threads", || {
            let pool = Arc::new(Pool::new(3)?);
            // More rounds than threads, so the turn comes round to the first again.
            for _ in 0..3 {
                let (begun, open) = (Arc::new(Barrier::new(3)), Arc::new(Barrier::new(3)));
                let other = {
                    let (pool, begun, open) = (pool.clone(), begun.clone(), open.clone());
                    thread::spawn(move || {
                        pool.share_out(2, move |i| {
                            begun.wait();
                            open.wait();
                            i
                        })
                    })
                };
                // One thread of the pool is held. The two shares meet, so one thread alone
                // cannot do both: it takes the thread that is free.
                begun.wait();
                let both = Barrier::new(2);
                let parts = pool.share_out(2, move |_| {
                    both.wait();
                    thread::current().id()
                });
                let parts = parts.ok_or("a share was lost")?;
                assert_ne!(parts[0], parts[1]);
                open.wait();
                assert_eq!(other.join().ok(), Some(Some(vec![0, 1])));
            }
            // The turn is now at the last thread, and a question for all calls the first too.
            assert_eq!(pool.share_out(2, |i| i), Some(vec![0, 1]));
            let all = Barrier::new(3);
            let parts = pool.share_out(3, move |i| {
                all.wait();
                i
            });
            assert_eq!(parts, Some(vec![0, 1, 2]));
            Ok(())
        })
    }

    #[test]
    fn with_one_processor_no_thread_is_started() -> Result<()> {
        in_time("with_one_processor", || {
            for threads in [0, 1] {
                let pool = Pool::new(threads)?;
                assert_eq!((pool.count(), pool.helpers.len()), (1, 0));
                let parts = pool.share_out(50, |_| thread::current().id());
                assert_eq!(parts, Some(vec![thread::current().id(); 50]));
            }
            Ok(())
        })
    }

    #[test]
    fn the_threads_end_with_the_pool() -> Result<()> {
        in_time("the_threads_end_with_the_pool", || {
            let pool = Pool::new(4)?;
            let (end, ended) = channel();
            let (all, asks) = (Barrier::new(4), thread::current().id());
            let parts = pool.share_out(4, move |_| {
                all.wait();
                if thread::current().id() != asks {
                    hold(&end);
                }
            });
            assert_eq!(parts.map(|parts| parts.len()), Some(4));
            // The three threads hold it, and nobody else does.
            assert_eq!(ended.try_recv(), Err(TryRecvError::Empty));
            drop(pool);
            assert_eq!(
                ended.recv_timeout(LIMIT),
                Err(RecvTimeoutError::Disconnected)
            );
            Ok(())
        })
    }

    #[test]
    fn who_asks_does_shares_too() -> Result<()> {
        in_time("who_asks_does_shares_too", || {
            let pool = Arc::new(Pool::new(3)?);
            let (begun, open) = (Arc::new(Barrier::new(4)), Arc::new(Barrier::new(4)));
            let other = {
                let (pool, begun, open) = (pool.clone(), begun.clone(), open.clone());
                thread::spawn(move || {
                    pool.share_out(3, move |i| {
                        begun.wait();
                        open.wait();
                        i
                    })
                })
            };
            // Both threads of the pool are held by the other question.
            begun.wait();
            let snapshot = Arc::new(());
            let held = Arc::clone(&snapshot);
            let parts = pool.share_out(9, move |_| {
                (Arc::strong_count(&held), thread::current().id())
            });
            assert_eq!(parts, Some(vec![(2, thread::current().id()); 9]));
            // The two have not looked at this question yet, and nothing of it waits for them.
            assert_eq!(Arc::strong_count(&snapshot), 1);
            open.wait();
            assert_eq!(other.join().ok(), Some(Some(vec![0, 1, 2])));
            Ok(())
        })
    }

    #[test]
    fn an_answered_question_leaves_nothing_behind() -> Result<()> {
        in_time("an_answered_question_leaves_nothing_behind", || {
            let pool = Pool::new(8)?;
            let snapshot = Arc::new(());
            for _ in 0..2000 {
                let held = Arc::clone(&snapshot);
                let parts = pool.share_out(8, move |_| Arc::strong_count(&held));
                assert_eq!(parts, Some(vec![2; 8]));
                assert_eq!(Arc::strong_count(&snapshot), 1);
            }
            Ok(())
        })
    }

    #[test]
    fn a_pool_dropped_during_a_question_answers_it_and_ends() -> Result<()> {
        in_time("a_pool_dropped_during_a_question", || {
            let pool = Arc::new(Pool::new(4)?);
            let (begun, open) = (Arc::new(Barrier::new(5)), Arc::new(Barrier::new(5)));
            let (end, ended) = channel();
            let asks = {
                let (pool, begun, open) = (pool.clone(), begun.clone(), open.clone());
                thread::spawn(move || {
                    pool.share_out(9, move |i| {
                        if i < 4 {
                            hold(&end);
                            begun.wait();
                            open.wait();
                        }
                        i
                    })
                })
            };
            begun.wait();
            // Now only who asks has the pool, and drops it with the answer in hand.
            drop(pool);
            open.wait();
            assert_eq!(asks.join().ok(), Some(Some((0..9).collect())));
            assert_eq!(
                ended.recv_timeout(LIMIT),
                Err(RecvTimeoutError::Disconnected)
            );
            Ok(())
        })
    }

    /// Folders with files in them, and some that `tidy` hides.
    fn made_up(folders: usize, files: usize) -> Vec<Row> {
        let entry = |kind, size| Entry {
            kind,
            size,
            modified: 0,
        };
        let mut rows = Vec::new();
        for i in 0..folders {
            let folder = PathBuf::from(format!("folder {i:04}"));
            rows.extend((0..files).map(|j| {
                let name = match j % 50 {
                    0 => format!(".DS_Store {j}"),
                    1 => format!("package {j}.json"),
                    2 => format!("Module {j}.js"),
                    _ => format!("File {j:05}.txt"),
                };
                Row {
                    path: folder.join(name),
                    entry: entry(Kind::File, Some((i * 31 + j * 7) as u64 % 5000)),
                }
            }));
            rows.push(Row {
                path: folder.join(".DS_Store"),
                entry: entry(Kind::File, Some(1)),
            });
            rows.push(Row {
                path: folder,
                entry: entry(Kind::Folder, None),
            });
        }
        rows
    }

    fn go_on() -> Stop {
        Arc::new(|| false)
    }

    fn wanted(text: &str, sort: Sort, view: View, limit: usize) -> Result<Wanted> {
        let query = Query {
            text,
            sort,
            limit,
            view,
            problems: 0,
        };
        Ok(Wanted::new(&query).map_err(|why| format!("{why:?}"))?)
    }

    #[test]
    fn the_pool_answers_as_who_asks_does() -> Result<()> {
        in_time("the_pool_answers_as_who_asks_does", || {
            let blocks = Blocks::from_rows(made_up(20, 1000)).map_err(|e| format!("{e:?}"))?;
            let pools = [1, 2, 3, 8].map(Pool::new);
            let mut hidden = 0;
            for (text, matches) in [
                ("zqxjkvbw", 0),
                ("e", 20_040),
                (".js", 800),
                ("folder 0007", 1),
                ("package json", 400),
                ("", 20_040),
            ] {
                for (sort, view, limit) in [Sort::Path, Sort::Size]
                    .into_iter()
                    .flat_map(|sort| [View::All, View::Tidy].map(|view| (sort, view)))
                    .flat_map(|(sort, view)| [0, 1, 100].map(|limit| (sort, view, limit)))
                {
                    let what = wanted(text, sort, view, limit)?;
                    let stopped = |why| format!("{why:?}");
                    let one = blocks.search(&what, &Caller, &go_on()).map_err(stopped)?;
                    assert_eq!(one.total() + one.hidden(), matches, "{text}");
                    hidden += one.hidden();
                    let rows: Vec<Row> = one.rows().collect();
                    for pool in &pools {
                        let pool = pool.as_ref().map_err(|why| why.to_string())?;
                        let many = blocks.search(&what, pool, &go_on()).map_err(stopped)?;
                        assert_eq!(many.total(), one.total());
                        assert_eq!(many.hidden(), one.hidden());
                        assert!(
                            many.rows().eq(rows.iter().cloned()),
                            "{text}, limit {limit}"
                        );
                    }
                }
            }
            assert!(hidden > 0, "the view hid nothing");
            Ok(())
        })
    }

    /// `Stop` is asked inside each share, so one that panics is a panic inside the search.
    #[test]
    fn a_panic_inside_a_search_gives_no_answer() -> Result<()> {
        in_time("a_panic_inside_a_search_gives_no_answer", || {
            let blocks = Blocks::from_rows(made_up(20, 1000)).map_err(|e| format!("{e:?}"))?;
            let pool = Pool::new(4)?;
            for (sort, view) in [
                (Sort::Path, View::All),
                (Sort::Size, View::All),
                (Sort::Path, View::Tidy),
            ] {
                let what = wanted("e", sort, view, 0)?;
                // Panics when it is asked for this time, and gives how often it was asked.
                let search = |bad: usize| {
                    let asked = Arc::new(AtomicUsize::new(0));
                    let counts = Arc::clone(&asked);
                    let stop: Stop = Arc::new(move || {
                        assert_ne!(counts.fetch_add(1, Ordering::Relaxed), bad, "on purpose");
                        false
                    });
                    let total = blocks.search(&what, &pool, &stop).map(|hits| hits.total());
                    (total, asked.load(Ordering::Relaxed))
                };
                let (whole, times) = search(usize::MAX);
                assert!(whole.is_ok_and(|total| total > 0) && times > 8);
                // By size it is asked once more, before the sort and outside the shares.
                let in_shares = times - usize::from(sort == Sort::Size);
                for bad in [0, times / 2, in_shares - 1] {
                    let (total, _) = search(bad);
                    assert_eq!(total, Err(Stopped::ShareLost), "{bad} of {times}");
                }
                // The pool goes on, and the answer is whole again.
                assert_eq!(search(usize::MAX), (whole, times));
            }
            Ok(())
        })
    }

    /// The command is in `docs/verification.md`, section 3. No name of the tree is printed.
    #[test]
    #[ignore = "measures and judges nothing"]
    fn the_time_of_three_questions() -> Result<()> {
        let rows = if let Some(file) = std::env::var_os("KOJAST_INDEX_FILE") {
            crate::load(Path::new(&file))?.entries.rows().collect()
        } else {
            println!("a made-up tree; KOJAST_INDEX_FILE names a real one");
            made_up(300, 1000)
        };
        let entries = rows.len();
        let blocks = Blocks::from_rows(rows).map_err(|why| format!("{why:?}"))?;
        let threads = thread::available_parallelism()?.get();
        let pool = Pool::new(threads)?;
        println!("{entries} entries, packed; {threads} threads; ms, with the first 100 rows");
        for (name, text, sort) in [
            ("no match", "zqxjkvbw", Sort::Path),
            ("e", "e", Sort::Path),
            ("e by size", "e", Sort::Size),
        ] {
            let what = wanted(text, sort, View::All, 100)?;
            let mut times = Vec::new();
            for _ in 0..200 {
                let start = Instant::now();
                let hits = blocks.search(&what, &pool, &go_on());
                let hits = hits.map_err(|why| format!("{why:?}"))?;
                assert_eq!(hits.rows().count(), hits.total().min(100));
                times.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            // 198 of the 200 took at most as long as the second figure.
            let (median, slowest) = (f64::midpoint(times[99], times[100]), times[197]);
            println!("{name:<10} median {median:.3}, slowest 1% {slowest:.3}");
        }
        Ok(())
    }
}
