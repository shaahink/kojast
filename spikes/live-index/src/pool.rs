//! Threads for one question: `rayon`, a pool of our own, threads started for it, or none
//! but the one that asks.

use rayon::prelude::*;

pub enum Way {
    /// Its global pool, there from the first question on.
    Rayon,
    Own(own::Pool),
    /// So many threads with the one that asks, started for each question.
    Started(usize),
    One,
}

impl Way {
    pub fn threads(&self) -> usize {
        match self {
            Way::Rayon => rayon::current_num_threads(),
            Way::Own(pool) => pool.threads(),
            Way::Started(threads) => *threads,
            Way::One => 1,
        }
    }

    /// `share(0)` to `share(count - 1)`, in this order.
    pub fn share_out<T, F>(&self, count: usize, share: F) -> Vec<T>
    where
        T: Send + 'static,
        F: Fn(usize) -> T + Send + Sync + 'static,
    {
        match self {
            Way::Rayon => (0..count).into_par_iter().map(share).collect(),
            Way::Own(pool) => pool.run(count, share),
            Way::Started(threads) => started(*threads, count, share),
            Way::One => (0..count).map(share).collect(),
        }
    }
}

fn started<T: Send>(threads: usize, count: usize, share: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if i >= count {
                return done;
            }
            done.push((i, share(i)));
        }
    };
    let mut all = std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads.min(count)).map(|_| scope.spawn(work)).collect();
        let mut all = work();
        for other in others {
            all.extend(other.join().expect("a share does not panic"));
        }
        all
    });
    all.sort_unstable_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, value)| value).collect()
}

/// The pool of our own. All of it is in this module, so that its lines can be counted.
pub mod own {
    use std::collections::VecDeque;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::thread::{self, JoinHandle};

    /// Threads that wait for questions. Who asks works too, so there is one less of them
    /// than the machine runs at once, and with one processor there is none.
    pub struct Pool {
        shared: Arc<Shared>,
        threads: Vec<JoinHandle<()>>,
    }

    #[derive(Default)]
    struct Shared {
        /// The oldest question first, and whether the pool is over.
        questions: Mutex<(VecDeque<Arc<dyn Work>>, bool)>,
        wake: Condvar,
    }

    trait Work: Send + Sync {
        /// Does shares until none is left to begin.
        fn work(&self);
        fn is_begun(&self) -> bool;
    }

    struct Question<T, F> {
        share: F,
        count: usize,
        next: AtomicUsize,
        /// What the shares gave, and how many are done; `None` stays where one panicked.
        done: Mutex<(Vec<Option<T>>, usize)>,
        all_done: Condvar,
    }

    /// No share runs under a lock, so what a lock holds is right even after a panic.
    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl<T: Send, F: Fn(usize) -> T + Send + Sync> Work for Question<T, F> {
        fn work(&self) {
            loop {
                let i = self.next.fetch_add(1, Ordering::Relaxed);
                if i >= self.count {
                    return;
                }
                let value = catch_unwind(AssertUnwindSafe(|| (self.share)(i))).ok();
                let mut done = lock(&self.done);
                done.0[i] = value;
                done.1 += 1;
                if done.1 == self.count {
                    self.all_done.notify_one();
                }
            }
        }

        fn is_begun(&self) -> bool {
            self.next.load(Ordering::Relaxed) >= self.count
        }
    }

    impl Pool {
        pub fn new(threads: usize) -> std::io::Result<Self> {
            let shared = Arc::<Shared>::default();
            let mut pool = Pool {
                shared,
                threads: Vec::new(),
            };
            for _ in 1..threads {
                let shared = Arc::clone(&pool.shared);
                let thread = thread::Builder::new().name("search".into());
                pool.threads.push(thread.spawn(move || shared.serve())?);
            }
            Ok(pool)
        }

        pub fn threads(&self) -> usize {
            self.threads.len() + 1
        }

        /// `share(0)` to `share(count - 1)`, in this order. Panics if one of them does.
        pub fn run<T, F>(&self, count: usize, share: F) -> Vec<T>
        where
            T: Send + 'static,
            F: Fn(usize) -> T + Send + Sync + 'static,
        {
            if count < 2 || self.threads.is_empty() {
                return (0..count).map(share).collect();
            }
            let question = Arc::new(Question {
                share,
                count,
                next: AtomicUsize::new(0),
                done: Mutex::new(((0..count).map(|_| None).collect(), 0)),
                all_done: Condvar::new(),
            });
            let work: Arc<dyn Work> = question.clone();
            lock(&self.shared.questions).0.push_back(work);
            for _ in 1..count.min(self.threads()) {
                self.shared.wake.notify_one();
            }
            question.work();
            // It must not stay in the queue: it holds a snapshot of the index.
            lock(&self.shared.questions).0.retain(|q| !q.is_begun());
            let mut done = lock(&question.done);
            while done.1 < count {
                let woken = question.all_done.wait(done);
                done = woken.unwrap_or_else(PoisonError::into_inner);
            }
            let values = std::mem::take(&mut done.0).into_iter();
            values.map(|v| v.expect("no share panicked")).collect()
        }
    }

    impl Shared {
        fn serve(&self) {
            let mut questions = lock(&self.questions);
            loop {
                if let Some(question) = questions.0.iter().find(|q| !q.is_begun()).cloned() {
                    drop(questions);
                    question.work();
                    drop(question);
                    questions = lock(&self.questions);
                } else if questions.1 {
                    return;
                } else {
                    let woken = self.wake.wait(questions);
                    questions = woken.unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
    }

    impl Drop for Pool {
        fn drop(&mut self) {
            lock(&self.shared.questions).1 = true;
            self.shared.wake.notify_all();
            for thread in self.threads.drain(..) {
                // It only ends by returning: a share's panic was caught.
                let _ = thread.join();
            }
        }
    }
}
