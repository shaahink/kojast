//! What waits for the thread that owns the index: questions, and everything else.

use std::sync::mpsc::{Receiver, RecvError, Sender, channel};

/// What the owner takes next.
#[derive(Debug, PartialEq, Eq)]
pub enum Next<M, Q> {
    Message(M),
    Question(Q),
}

/// STUB: messages first, in the order of arrival.
pub struct Inbox<M, Q> {
    messages: Receiver<Option<M>>,
    questions: Receiver<Q>,
}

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
    pub fn send(&self, message: M) -> bool {
        self.messages.send(Some(message)).is_ok()
    }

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
        };
        (post, inbox)
    }

    /// What is there already, if anything.
    pub fn take(&mut self) -> Option<Next<M, Q>> {
        while let Ok(message) = self.messages.try_recv() {
            if let Some(message) = message {
                return Some(Next::Message(message));
            }
        }
        self.questions.try_recv().ok().map(Next::Question)
    }

    /// Waits until there is something to take. An error if nobody can send any more.
    pub fn wait(&mut self) -> Result<(), RecvError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Inbox, Next, Next::Message, Next::Question};

    fn all(inbox: &mut Inbox<i32, char>) -> Vec<Next<i32, char>> {
        std::iter::from_fn(|| inbox.take()).collect()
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
            assert!(inbox.wait().is_ok());
            assert!(sent.join().is_ok_and(|sent| sent));
            let expected = if turn { Question('a') } else { Message(1) };
            assert_eq!(all(&mut inbox), [expected]);
        }
        drop(post);
        assert!(inbox.wait().is_err());
    }
}
