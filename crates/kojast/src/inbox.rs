//! What waits for the thread that owns the index: questions, and everything else. It
//! takes them in turn: after a question come messages, until they have taken as long as
//! the question did or none is left. So a question does not wait behind a burst of events,
//! and while questions wait, the index gets at least as much time as they do. One by one
//! would not do: a message can be a single event, and a question can cost a thousand times
//! as much.
//!
//! A thread cannot wait for two channels at once. So everything it can wait for comes
//! through one: a question goes into a channel of its own first, and then a bare wake-up
//! into the other. One may be met while looking for a message, for a question that came
//! after the last look at the questions. It must not be lost, or the owner would sleep
//! over that question: it makes the next waiting end at once.

use std::sync::mpsc::{Receiver, RecvError, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// What the owner takes next.
#[derive(Debug, PartialEq, Eq)]
pub enum Next<M, Q> {
    Message(M),
    Question(Q),
}

/// The owner's end.
pub struct Inbox<M, Q> {
    /// `None` is a wake-up for a question.
    messages: Receiver<Option<M>>,
    questions: Receiver<Q>,
    /// Came in while waiting, and is the next message.
    held: Option<M>,
    /// A wake-up was met, and its question perhaps not.
    is_woken: bool,
    /// How long messages go first, for the question before them; at least one, even if
    /// that took no time. `None` if nothing is owed.
    owed: Option<Duration>,
    /// What the owner has taken and not said the time of.
    in_hand: Option<Kind>,
}

enum Kind {
    Message,
    Question,
}

/// The end of all others.
pub struct Post<M, Q> {
    messages: Sender<Option<M>>,
    questions: Sender<Q>,
}

impl<M, Q> Clone for Post<M, Q> {
    fn clone(&self) -> Self {
        Post {
            messages: self.messages.clone(),
            questions: self.questions.clone(),
        }
    }
}

impl<M, Q> Post<M, Q> {
    /// False if nobody will ever take it.
    pub fn send(&self, message: M) -> bool {
        self.messages.send(Some(message)).is_ok()
    }

    /// False if nobody will ever take it.
    pub fn ask(&self, question: Q) -> bool {
        self.questions.send(question).is_ok() && self.messages.send(None).is_ok()
    }
}

impl<M, Q> Inbox<M, Q> {
    pub fn new() -> (Post<M, Q>, Self) {
        let (send_message, messages) = channel();
        let (send_question, questions) = channel();
        let post = Post {
            messages: send_message,
            questions: send_question,
        };
        let inbox = Inbox {
            messages,
            questions,
            held: None,
            is_woken: false,
            owed: None,
            in_hand: None,
        };
        (post, inbox)
    }

    /// What is there already, if anything.
    pub fn take(&mut self) -> Option<Next<M, Q>> {
        debug_assert!(self.in_hand.is_none(), "the time of the last is not known");
        if self.owed.is_some() {
            if let Some(message) = self.message() {
                self.in_hand = Some(Kind::Message);
                return Some(Next::Message(message));
            }
            self.owed = None;
        }
        if let Ok(question) = self.questions.try_recv() {
            self.in_hand = Some(Kind::Question);
            return Some(Next::Question(question));
        }
        let message = self.message()?;
        self.in_hand = Some(Kind::Message);
        Some(Next::Message(message))
    }

    fn message(&mut self) -> Option<M> {
        if self.held.is_some() {
            return self.held.take();
        }
        while let Ok(next) = self.messages.try_recv() {
            if next.is_some() {
                return next;
            }
            self.is_woken = true;
        }
        None
    }

    /// To be told, before the next is taken, how long the owner was busy with the last.
    pub fn took(&mut self, time: Duration) {
        match self.in_hand.take() {
            Some(Kind::Question) => self.owed = Some(time),
            Some(Kind::Message) => {
                let left = self.owed.and_then(|owed| owed.checked_sub(time));
                self.owed = left.filter(|left| !left.is_zero());
            }
            None => {}
        }
    }

    /// Waits until there may be something to take. To be called when [`Self::take`] gave
    /// nothing. It may end for nothing, and does after `most`, if that is given. An error if
    /// nobody can send any more.
    pub fn wait(&mut self, most: Option<Duration>) -> Result<(), RecvError> {
        if std::mem::take(&mut self.is_woken) {
            return Ok(());
        }
        self.held = match most.map(|most| self.messages.recv_timeout(most)) {
            None => self.messages.recv()?,
            Some(Ok(message)) => message,
            Some(Err(RecvTimeoutError::Timeout)) => None,
            Some(Err(RecvTimeoutError::Disconnected)) => return Err(RecvError),
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Inbox, Next, Next::Message, Next::Question, channel};

    const MS: Duration = Duration::from_millis(1);

    /// Takes all there is. A question takes the owner `question`, a message `message`.
    fn all_with(
        inbox: &mut Inbox<i32, char>,
        question: Duration,
        message: Duration,
    ) -> Vec<Next<i32, char>> {
        let take = || {
            let next = inbox.take()?;
            inbox.took(match next {
                Question(_) => question,
                Message(_) => message,
            });
            Some(next)
        };
        std::iter::from_fn(take).collect()
    }

    fn all(inbox: &mut Inbox<i32, char>) -> Vec<Next<i32, char>> {
        all_with(inbox, Duration::ZERO, Duration::ZERO)
    }

    /// While questions wait, the messages get as much time as the questions, and one
    /// that is cheap does not count for more than it is.
    #[test]
    fn after_a_question_messages_get_as_much_time_as_it_took() {
        let (post, mut inbox) = Inbox::new();
        for n in 1..=8 {
            assert!(post.send(n));
        }
        for q in ['a', 'b', 'c'] {
            assert!(post.ask(q));
        }
        let turns = [
            Question('a'),
            Message(1),
            Message(2),
            Message(3),
            Question('b'),
            Message(4),
            Message(5),
            Message(6),
            // Then there is none left to wait for.
            Question('c'),
            Message(7),
            Message(8),
        ];
        assert_eq!(all_with(&mut inbox, 60 * MS, 20 * MS), turns);
        // A little less is not enough, and what one took too long is not kept for later.
        for n in 1..=5 {
            assert!(post.send(n));
        }
        for q in ['a', 'b'] {
            assert!(post.ask(q));
        }
        let turns = [
            Question('a'),
            Message(1),
            Message(2),
            Question('b'),
            Message(3),
            Message(4),
            Message(5),
        ];
        assert_eq!(all_with(&mut inbox, 60 * MS, 59 * MS), turns);
    }

    /// What was owed is forgotten when no message is left, so a question that comes by
    /// itself later is next after the message in hand.
    #[test]
    fn a_question_that_comes_alone_waits_for_one_message_at_most() {
        let (post, mut inbox) = Inbox::new();
        assert!(post.ask('a'));
        assert_eq!(all_with(&mut inbox, 60 * MS, MS), [Question('a')]);
        for n in 1..=3 {
            assert!(post.send(n));
        }
        assert_eq!(inbox.take(), Some(Message(1)));
        assert!(post.ask('b'));
        inbox.took(MS);
        let turns = [Question('b'), Message(2), Message(3)];
        assert_eq!(all_with(&mut inbox, 60 * MS, MS), turns);
    }

    /// Everything is there before the first is taken, so nothing depends on time.
    #[test]
    fn questions_and_messages_take_turns() {
        let (post, mut inbox) = Inbox::new();
        for n in 1..=5 {
            assert!(post.send(n));
        }
        for q in ['a', 'b', 'c'] {
            assert!(post.ask(q));
        }
        let turns = [
            Question('a'),
            Message(1),
            Question('b'),
            Message(2),
            Question('c'),
            Message(3),
            Message(4),
            Message(5),
        ];
        assert_eq!(all(&mut inbox), turns);
        // Whichever kind there is more of, and whichever came first.
        for q in ['a', 'b', 'c'] {
            assert!(post.ask(q));
        }
        assert!(post.send(1));
        let turns = [Question('a'), Message(1), Question('b'), Question('c')];
        assert_eq!(all(&mut inbox), turns);
        assert_eq!(inbox.take(), None);
    }

    /// A question that comes while messages are taken waits for one of them at most.
    #[test]
    fn a_question_is_next_after_the_message_in_hand() {
        let (post, mut inbox) = Inbox::new();
        assert!(post.send(1) && post.send(2) && post.send(3));
        assert_eq!(inbox.take(), Some(Message(1)));
        inbox.took(MS);
        assert!(post.ask('a'));
        assert_eq!(all(&mut inbox), [Question('a'), Message(2), Message(3)]);
    }

    /// Waiting ends for either kind and takes nothing away.
    #[test]
    fn waiting_ends_with_a_message_or_a_question_or_when_all_are_gone() {
        let (post, mut inbox) = Inbox::new();
        for turn in [true, false, true] {
            let other = post.clone();
            let sent =
                std::thread::spawn(move || if turn { other.ask('a') } else { other.send(1) });
            assert!(inbox.wait(None).is_ok());
            assert!(sent.join().is_ok_and(|sent| sent));
            let expected = if turn { Question('a') } else { Message(1) };
            assert_eq!(all(&mut inbox), [expected]);
        }
        drop(post);
        assert!(inbox.wait(None).is_err());
        assert!(inbox.wait(Some(MS)).is_err());
    }

    /// That nothing came in time does not mean that nobody can send any more.
    #[test]
    fn waiting_for_a_time_ends_without_an_error_and_takes_nothing_away() {
        let (post, mut inbox) = Inbox::new();
        assert!(inbox.wait(Some(MS)).is_ok());
        assert_eq!(inbox.take(), None);
        assert!(post.send(1) && post.ask('a'));
        assert!(inbox.wait(Some(MS)).is_ok());
        assert_eq!(all(&mut inbox), [Question('a'), Message(1)]);
    }

    /// [`Inbox::take`] looks for a question and then for a message. Here one comes between
    /// the two looks, so its wake-up is thrown away by the second.
    #[test]
    fn a_question_between_two_looks_is_not_slept_over() {
        let (post, mut inbox) = Inbox::new();
        assert!(inbox.questions.try_recv().is_err());
        assert!(post.ask('a'));
        assert_eq!(inbox.message(), None::<i32>);
        let (done, waited) = channel();
        std::thread::spawn(move || {
            let woken = inbox.wait(None).is_ok();
            done.send((woken, inbox.take()))
        });
        let limit = std::time::Duration::from_secs(30);
        assert_eq!(waited.recv_timeout(limit), Ok((true, Some(Question('a')))));
    }
}
