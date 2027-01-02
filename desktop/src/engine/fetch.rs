//! One list: the asking, the asking for every match when the order is the window's own,
//! and the arranging of what came.

use std::time::{Duration, Instant};

use kojast::{Code, Reply, Sort};

use super::link::{Connected, Lost, Start};
use super::worker::{Made, Session, Wanted, Worker};
use super::{Asked, BUSY_ASKS_AGAIN, Cause, List, News, Next, Refusal, Tried, Wish};
use crate::figures::Timing;
use crate::listing::{Listing, Order, Step, settle};
use crate::query::{MOST_ROWS, Want, one_line};

/// What the asking for one list took so far: every question of it together.
#[derive(Default)]
struct Cost {
    round_trip: Duration,
    read: Duration,
    bytes: usize,
}

impl Cost {
    /// The figures of a list of `rows` rows whose key waited so long to be asked.
    fn timing(&self, waited: Duration, rows: usize) -> Timing {
        Timing {
            waited,
            round_trip: self.round_trip,
            read: self.read,
            bytes: self.bytes,
            rows,
            to_screen: None,
        }
    }
}

/// The rows in the order asked for, and the order they are then in: the engine's own
/// orders as sent; another one arranged here, unless there were too many matches to ask
/// for them all, which stay by path.
fn arranged(rows: Reply, order: Order, too_many: bool) -> (Listing, Order) {
    match (order.of_engine(), too_many) {
        (None, false) => (Listing::arranged(rows, order), order),
        (None, true) => (Listing::as_sent(rows), Order::USUAL),
        (Some(_), _) => (Listing::as_sent(rows), order),
    }
}

/// Which list is asked for, and why.
struct Question<'a> {
    asked: &'a Asked,
    cause: Cause,
    serial: u64,
    /// From the key to the first question, for a list that a key asked for.
    waited: Duration,
}

impl<C: Fn(&Start, &dyn Fn(bool)) -> Result<Connected, String>> Worker<C> {
    /// Whether a newer search, or another engine, was wished for meanwhile. What has come is
    /// kept in `early` for the next turn of the loop.
    fn is_overtaken(&self, early: &mut Vec<Wish>) -> bool {
        early.extend(self.wishes.try_iter());
        let overtakes = |wish: &Wish| matches!(wish, Wish::Search(_) | Wish::Start(..));
        early.iter().any(overtakes)
    }

    /// Asks for the list that is wanted and tells it, or tells why there is none. Gives
    /// what is to be known of a list that was told. The error is that the engine is gone.
    /// A search that the engine was too busy for is asked again, unless a newer one has
    /// been wished for meanwhile; such wishes are left in `early`.
    pub(super) fn list(
        &self,
        engine: &mut Session,
        wanted: &mut Wanted,
        cause: Cause,
        serial: u64,
        early: &mut Vec<Wish>,
    ) -> Result<Option<Made>, String> {
        let order = wanted.asked.order;
        let mut want = Want {
            text: one_line(&wanted.asked.text),
            view: wanted.asked.view,
            sort: order.of_engine().unwrap_or(Sort::Path),
            limit: wanted.limit,
        };
        let began = Instant::now();
        let waited = match cause {
            Cause::Key => began.saturating_duration_since(wanted.asked.at),
            _ => Duration::ZERO,
        };
        let mut cost = Cost::default();
        let answered = self.ask_until_shown(engine, wanted, &mut want, cause, &mut cost, early)?;
        let Some((reply, too_many)) = answered else {
            return Ok(None);
        };
        wanted.is_refused = false;
        let question = Question {
            asked: &wanted.asked,
            cause,
            serial,
            waited,
        };
        Ok(Some(self.tell_list(
            engine, reply, too_many, &question, want.limit, cost,
        )))
    }

    /// Asks until there is an answer to show: once, then for every match if the order is the
    /// window's own, and again if the engine was busy. With the answer, whether there are
    /// too many matches to arrange. `None`: there is nothing to show, and the window has
    /// been told why, unless a newer search overtook this one.
    fn ask_until_shown(
        &self,
        engine: &mut Session,
        wanted: &mut Wanted,
        want: &mut Want,
        cause: Cause,
        cost: &mut Cost,
        early: &mut Vec<Wish>,
    ) -> Result<Option<(Reply, bool)>, String> {
        // The answer to the first question, kept in case every match is asked for next
        // and cannot be had.
        let mut cut: Option<Reply> = None;
        let tried = Tried {
            asked: wanted.asked.clone(),
            cause,
        };
        let mut asked_again = 0;
        loop {
            let refusal = match self.ask_once(engine, want, &tried, cost)? {
                None => {
                    // A question that is too long to be answered is not asked again.
                    if cause == Cause::More {
                        wanted.limit = wanted.limit_before;
                    }
                    return Ok(None);
                }
                Some(Ok(reply)) => {
                    let (held, total) = (reply.rows().len(), reply.total() as u64);
                    match settle(wanted.asked.order, held, total) {
                        Step::Show => return Ok(Some((reply, false))),
                        Step::TooMany => return Ok(Some((reply, true))),
                        Step::AskAll if want.limit >= MOST_ROWS => return Ok(Some((reply, true))),
                        Step::AskAll => {
                            want.limit = MOST_ROWS;
                            cut = Some(reply);
                            continue;
                        }
                    }
                }
                Some(Err(refusal)) => refusal,
            };
            // What is done about a refusal is read from its code, never from its words.
            match (refusal.code, cut.take()) {
                (Some(Code::Busy), kept) if asked_again < BUSY_ASKS_AGAIN => {
                    if self.is_overtaken(early) {
                        return Ok(None);
                    }
                    (asked_again, cut) = (asked_again + 1, kept);
                }
                (Some(Code::TooLarge), Some(cut)) => return Ok(Some((cut, true))),
                (Some(Code::TooLarge), None) if cause == Cause::More => {
                    wanted.limit = wanted.limit_before;
                    self.tell(News::NoMore(format!(
                        "The engine does not send {} rows at once: {}.",
                        crate::format::count(want.limit as u64),
                        refusal.why
                    )));
                    return Ok(None);
                }
                _ => {
                    wanted.is_refused = refusal.code != Some(Code::Busy);
                    self.tell(News::Refused(tried, refusal));
                    return Ok(None);
                }
            }
        }
    }

    /// Asks one question and gives the answer or the refusal. `None`: nothing that can be
    /// read came this time, and the window has been told. The error is that the engine is
    /// gone.
    fn ask_once(
        &self,
        engine: &mut Session,
        want: &Want,
        tried: &Tried,
        cost: &mut Cost,
    ) -> Result<Option<Result<Reply, Refusal>>, String> {
        let sent = Instant::now();
        let heard = engine.link.search(&want.question());
        let came = heard
            .as_ref()
            .map_or_else(|_| Instant::now(), |answer| answer.came);
        cost.round_trip += came - sent;
        match heard {
            Ok(answer) => {
                cost.bytes += answer.bytes;
                cost.read += came.elapsed();
                if let Some(clock) = &mut engine.clock {
                    clock.saw(&answer.holds.trust().state, sent, came);
                }
                Ok(Some(Ok(answer.holds)))
            }
            Err(Lost::Refused(refusal)) => Ok(Some(Err(refusal))),
            Err(Lost::Ended(why)) => Err(why),
            Err(Lost::NotNow(why)) => {
                let news = format!("No answer from the engine: {why}");
                self.tell(News::Unanswered(tried.clone(), news));
                Ok(None)
            }
        }
    }

    /// Arranges the rows of an answer, tells the list, and gives what is to be known of it.
    fn tell_list(
        &self,
        engine: &mut Session,
        reply: Reply,
        too_many: bool,
        question: &Question,
        limit: usize,
        mut cost: Cost,
    ) -> Made {
        let arranging = Instant::now();
        let source = reply.trust().clone();
        let (total, hidden) = (reply.total() as u64, reply.hidden() as u64);
        let held = reply.rows().len();
        let (listing, order) = arranged(reply, question.asked.order, too_many);
        cost.read += arranging.elapsed();
        let state = source.state;
        engine.state = Some(state);
        let timing = cost.timing(question.waited, held);
        let made = Instant::now();
        self.log_list(question, limit, total, &timing);
        self.tell(News::List(Box::new(List {
            serial: question.serial,
            asked: question.asked.clone(),
            cause: question.cause,
            listing,
            order,
            total,
            hidden,
            limit,
            source,
            timing,
            made,
            next: Next::default(),
        })));
        Made {
            asked: question.asked.clone(),
            state,
            marker: engine.marker,
            at: made,
            cost: cost.round_trip + cost.read,
            held,
            total,
        }
    }

    /// The line of a list in the file of timings.
    fn log_list(&self, question: &Question, limit: usize, total: u64, timing: &Timing) {
        self.log.line(|| {
            let micros = |time: Duration| time.as_micros();
            format!(
                "list\t{}\t{:?}\t{limit}\t{}\t{total}\t{}\t{}\t{}\t{}\t{}",
                question.serial,
                question.cause,
                timing.rows,
                timing.bytes,
                micros(timing.waited),
                micros(timing.round_trip),
                micros(timing.read),
                question.asked.text
            )
        });
    }
}
