//! Who waits at a listener, and who gives way.
//!
//! Every caller is in one state, and a state says what is read, how long it may
//! last and who leaves first when a place is needed:
//!
//! | state | what is read | leaves by itself | gives way to one outside |
//! |---|---|---|---|
//! | refused | and thrown away, so the answer arrives | after 1 s | first, at once |
//! | head | at most 64 KiB | 408 after 5 s | second, after 250 ms |
//! | body, open | at most 64 KiB with its head: all of a small one, the beginning of a large one | 408 after 5 slow seconds | third, after 1 s |
//! | body, in line | nothing, until there is room for all of it | 503 after 30 s, and at once when it hung up | when the line is too long: who stands in it longest, after 250 ms, else who came last; its place, only when no file is left |
//! | body, its turn | all of it | 408 after 5 slow seconds | its turn, after 2 slow seconds, or 2 s and a second for each 256 KiB at any speed |
//! | whole | nothing | never | never |
//!
//! **One rule for giving way: while somebody waits, who has held it longest leaves, however
//! fast they send.** Speed says nothing about it, since a caller just above any limit would
//! keep a place for ever. Speed only ends those nobody waits for.
//!
//! **A large body is a small one until its first 64 KiB are here.** What a head announces takes
//! no turn and no place in the line, so callers who only announce shut nobody out.
//!
//! A slow second brings fewer bytes than `slowest`, and does not end the body. Turns are given
//! before anybody is judged, and what has arrived is read before that, so the time a handler
//! takes costs nobody who sent in time. Nothing here knows a socket or a clock: the
//! promises are tested over random mixes of callers.

use super::serve::{encode_response, find, parse_head, Request, ServeError};
use std::collections::VecDeque;
use std::io::{ErrorKind, Result as Io};
use std::time::{Duration, Instant};

pub const MAX_HEAD: usize = 64 * 1024;
const SMALL: usize = 64 * 1024;
const CHUNK: usize = 16 * 1024;
/// What one caller may bring in one pass, so that none keeps the others waiting.
const PASS: usize = 256 * 1024;
const SECOND: Duration = Duration::from_secs(1);
const HEAD_TIME: Duration = Duration::from_secs(5);
const TURN_TIME: Duration = Duration::from_secs(30);
const PATIENCE: Duration = Duration::from_millis(250);
const SLOW_SECONDS: u32 = 5;
const SLOW_SECONDS_CONTENDED: u32 = 2;
/// What a turn may last while others wait for one, beside a second for each `TURN_BYTES`.
const TURN_AT_LEAST: Duration = Duration::from_secs(2);
const TURN_BYTES: usize = 256 * 1024;

/// One caller's connection, which never blocks.
pub trait Line {
    fn read(&self, buf: &mut [u8]) -> Io<usize>;
    fn write(&self, bytes: &[u8]) -> Io<usize>;
    /// No more is written; what the caller still sends can be read.
    fn end(&self);
    fn has_news(&self) -> bool;
    /// The caller hung up and nothing they sent is left to read.
    fn is_gone(&self) -> bool;
}

#[derive(Debug, Clone, Copy)]
pub struct Rules {
    pub places: usize,
    pub max_request: usize,
    pub slowest: u64,
}

impl Rules {
    fn large_places(&self) -> usize {
        (self.places / 4).max(2)
    }

    /// The bytes all large requests together may hold.
    pub fn room(&self) -> usize {
        self.max_request.saturating_mul(2).max(8 * 1024 * 1024)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Open,
    InLine,
    Turn,
}

struct Body {
    head: Request,
    length: usize,
    /// The request with its head: what a large one takes of the room.
    size: usize,
    stage: Stage,
    /// When the present second began, and with how many bytes.
    second: (Instant, usize),
    slow: u32,
}

enum State {
    Refused,
    Head { searched: usize },
    Body(Box<Body>),
    Whole { request: Request, size: usize },
}

struct Caller<L> {
    line: L,
    buf: Vec<u8>,
    state: State,
    /// When this state began.
    since: Instant,
}

type Refusal = (u16, String);

#[derive(Default, Clone, Copy)]
struct Crowd {
    /// A large body waits for its turn.
    contended: bool,
}

pub struct Callers<L> {
    pub(super) rules: Rules,
    all: VecDeque<Caller<L>>,
}

impl<L: Line> Callers<L> {
    pub fn new(rules: Rules) -> Self {
        Callers {
            rules,
            all: VecDeque::new(),
        }
    }

    /// Whether one more may come in. One may stand over the places, since only then is it
    /// known that somebody waits outside and another has to give way.
    pub fn admits(&mut self, now: Instant) -> bool {
        self.all.len() <= self.rules.places || self.make_place(now)
    }

    pub fn enter(&mut self, line: L, now: Instant) {
        self.all.push_back(Caller {
            line,
            buf: Vec::new(),
            state: State::Head { searched: 0 },
            since: now,
        });
        let last = self.all.len() - 1;
        let crowd = self.crowd();
        self.hear_one(last, now, crowd);
        self.shorten_the_line(now);
    }

    /// Read what has come, judge everybody, and give out turns. Whether anything came.
    pub fn hear(&mut self, now: Instant) -> bool {
        let mut came = self.give_turns(now);
        let mut i = 0;
        let mut crowd = self.crowd();
        while i < self.all.len() {
            let news = self.hear_one(i, now, crowd);
            if news != Some(false) {
                came = true;
                crowd = self.crowd();
            }
            i += usize::from(news.is_some());
        }
        came |= self.give_turns(now);
        self.shorten_the_line(now);
        came
    }

    /// The oldest whole request.
    pub fn take(&mut self) -> Option<(Request, L)> {
        let at = self
            .all
            .iter()
            .position(|c| matches!(c.state, State::Whole { .. }))?;
        let one = self.all.remove(at)?;
        match one.state {
            State::Whole { request, .. } => Some((request, one.line)),
            _ => None,
        }
    }

    /// Let one go, whoever is first by the table, however short their time was.
    pub fn drop_one(&mut self) -> bool {
        let at = [0, 1, 2, 3]
            .into_iter()
            .find_map(|rank| self.all.iter().position(|c| c.rank() == rank));
        at.is_some_and(|i| self.all.remove(i).is_some())
    }

    /// Whether `hear` would do something now, or `take`, when the server `takes` a request.
    pub fn stirs(&self, now: Instant, takes: bool) -> bool {
        let next = self.next_turn();
        self.all.iter().enumerate().any(|(i, c)| {
            (takes && matches!(c.state, State::Whole { .. }))
                || Some(i) == next
                || now >= c.since + c.lasts()
                || (c.reads() && c.line.has_news())
        })
    }

    fn make_place(&mut self, now: Instant) -> bool {
        let gives_way = |c: &Caller<L>| match &c.state {
            State::Refused => true,
            State::Head { .. } => now - c.since >= PATIENCE,
            State::Body(b) => b.stage == Stage::Open && now - c.since >= SECOND,
            State::Whole { .. } => false,
        };
        let at = [0, 1, 2].into_iter().find_map(|rank| {
            self.all
                .iter()
                .position(|c| c.rank() == rank && gives_way(c))
        });
        at.is_some_and(|i| self.all.remove(i).is_some())
    }

    fn larges(&self) -> impl Iterator<Item = (usize, bool)> + '_ {
        self.all.iter().filter_map(|c| match &c.state {
            State::Body(b) if b.stage != Stage::Open => Some((b.size, b.stage == Stage::Turn)),
            State::Whole { size, .. } if *size > SMALL => Some((*size, true)),
            _ => None,
        })
    }

    fn crowd(&self) -> Crowd {
        Crowd {
            contended: self.larges().any(|(_, turn)| !turn),
        }
    }

    /// The large body whose turn is next, when there is room for it.
    fn next_turn(&self) -> Option<usize> {
        let taken: usize = self
            .larges()
            .filter(|(_, turn)| *turn)
            .map(|(n, _)| n)
            .sum();
        let (at, size) = self
            .all
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match &c.state {
                State::Body(b) if b.stage == Stage::InLine => Some((c.since, i, b.size)),
                _ => None,
            })
            .min()
            .map(|(_, i, size)| (i, size))?;
        (taken.saturating_add(size) <= self.rules.room()).then_some(at)
    }

    /// Too many large bodies: of those in line, who waited longest gives way to who came,
    /// unless nobody waited at all yet.
    fn shorten_the_line(&mut self, now: Instant) {
        let too_many = self
            .larges()
            .count()
            .saturating_sub(self.rules.large_places());
        for _ in 0..too_many {
            let line = self
                .all
                .iter()
                .enumerate()
                .filter_map(|(i, c)| match &c.state {
                    State::Body(b) if b.stage == Stage::InLine => Some((c.since, i)),
                    _ => None,
                });
            let (first, last) = (line.clone().min(), line.max());
            let Some((_, at)) = first.filter(|(since, _)| now - *since >= PATIENCE).or(last) else {
                return;
            };
            self.all[at].refuse(503, "too many large requests at once", now);
        }
    }

    fn give_turns(&mut self, now: Instant) -> bool {
        let mut gave = false;
        while let Some(at) = self.next_turn() {
            let one = &mut self.all[at];
            one.since = now;
            if let State::Body(b) = &mut one.state {
                b.stage = Stage::Turn;
                one.buf.reserve_exact(b.length - one.buf.len());
                b.second = (now, one.buf.len());
            }
            gave = true;
        }
        gave
    }

    /// Hear one caller; none when they are gone, else whether anything came.
    fn hear_one(&mut self, at: usize, now: Instant, crowd: Crowd) -> Option<bool> {
        let rules = self.rules;
        let one = &mut self.all[at];
        let mut came = false;
        let mut room_in_pass = PASS;
        let mut chunk = [0u8; CHUNK];
        let refusal = loop {
            if !one.reads() || room_in_pass == 0 {
                break None;
            }
            let most = one.wants().min(CHUNK).min(room_in_pass);
            match one.line.read(&mut chunk[..most]) {
                Ok(0) => {
                    self.all.remove(at);
                    return None;
                }
                Ok(n) => {
                    came = true;
                    room_in_pass -= n;
                    if let Err(refusal) = one.take_in(&chunk[..n], now, rules) {
                        break Some(refusal);
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => break one.judge(now, rules, crowd),
                Err(_) => {
                    self.all.remove(at);
                    return None;
                }
            }
        };
        let refusal = if refusal.is_none() && !one.reads() {
            one.judge(now, rules, crowd)
        } else {
            refusal
        };
        if let Some((status, why)) = refusal {
            one.refuse(status, &why, now);
            came = true;
        }
        if one.is_over(now) {
            self.all.remove(at);
            return None;
        }
        Some(came)
    }

    #[cfg(test)]
    pub fn held(&self) -> usize {
        let whole = |c: &Caller<L>| match &c.state {
            State::Whole { request, .. } => request.body.len(),
            _ => 0,
        };
        self.all.iter().map(|c| c.buf.capacity() + whole(c)).sum()
    }

    #[cfg(test)]
    pub fn is_idle(&self) -> bool {
        self.all.iter().all(|c| matches!(c.state, State::Refused))
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.all.len()
    }
}

impl Body {
    /// How much of the request is here, its head with it, when `body` bytes of the body are.
    fn arrived(&self, body: usize) -> usize {
        self.size - self.length + body
    }

    fn go_on<L: Line>(&self, line: &L) {
        let asked =
            |(k, v): &(String, String)| k == "expect" && v.eq_ignore_ascii_case("100-continue");
        if self.head.headers.iter().any(asked) {
            let _ = line.write(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
    }
}

impl<L: Line> Caller<L> {
    fn rank(&self) -> usize {
        match &self.state {
            State::Refused => 0,
            State::Head { .. } => 1,
            State::Body(b) if b.stage == Stage::Open => 2,
            State::Body(_) => 3,
            State::Whole { .. } => 4,
        }
    }

    fn reads(&self) -> bool {
        match &self.state {
            State::Refused | State::Head { .. } => true,
            State::Body(b) => b.stage != Stage::InLine,
            State::Whole { .. } => false,
        }
    }

    fn wants(&self) -> usize {
        match &self.state {
            State::Body(b) if b.stage == Stage::Open && b.size > SMALL => {
                SMALL - b.arrived(self.buf.len())
            }
            State::Body(b) => b.length - self.buf.len(),
            _ => CHUNK,
        }
    }

    fn lasts(&self) -> Duration {
        match &self.state {
            State::Refused => SECOND,
            State::Head { .. } => HEAD_TIME,
            State::Body(b) if b.stage != Stage::InLine => b.second.0 + SECOND - self.since,
            State::Body(_) => TURN_TIME,
            State::Whole { .. } => TURN_TIME,
        }
    }

    fn is_over(&self, now: Instant) -> bool {
        matches!(self.state, State::Refused) && now - self.since >= SECOND
    }

    fn take_in(&mut self, bytes: &[u8], now: Instant, rules: Rules) -> Result<(), Refusal> {
        if matches!(self.state, State::Refused) {
            return Ok(());
        }
        if self.buf.capacity() - self.buf.len() < bytes.len() {
            self.buf.reserve_exact(CHUNK);
        }
        self.buf.extend_from_slice(bytes);
        if let State::Head { searched } = self.state {
            let too_long = || (431, "the head of the request is too large".to_string());
            let from = searched.saturating_sub(3);
            let Some(end) = find(&self.buf[from..], b"\r\n\r\n").map(|i| from + i) else {
                if self.buf.len() > MAX_HEAD {
                    return Err(too_long());
                }
                self.state = State::Head {
                    searched: self.buf.len(),
                };
                return Ok(());
            };
            if end > MAX_HEAD {
                return Err(too_long());
            }
            let (head, length) = parse_head(&self.buf[..end]).map_err(|e| match e {
                ServeError::TooLarge(why) => (431, why),
                e => (400, e.to_string()),
            })?;
            let start = end + 4;
            let size = usize::try_from(length)
                .ok()
                .and_then(|n| start.checked_add(n))
                .filter(|n| *n <= rules.max_request)
                .ok_or_else(|| (413, "request too large".to_string()))?;
            self.buf = self.buf.split_off(start);
            self.since = now;
            let body = Body {
                head,
                length: size - start,
                size,
                stage: Stage::Open,
                second: (now, self.buf.len()),
                slow: 0,
            };
            if self.buf.len() < body.length {
                body.go_on(&self.line);
            }
            self.state = State::Body(Box::new(body));
        }
        if let State::Body(b) = &mut self.state {
            if self.buf.len() >= b.length {
                self.buf.truncate(b.length);
                let mut request = std::mem::take(&mut b.head);
                request.body = std::mem::take(&mut self.buf);
                self.state = State::Whole {
                    request,
                    size: b.size,
                };
                self.since = now;
            } else if b.stage == Stage::Open && b.size > SMALL && b.arrived(self.buf.len()) >= SMALL
            {
                b.stage = Stage::InLine;
                self.since = now;
            }
        }
        Ok(())
    }

    /// Whether this caller had their time, once all that has arrived is read.
    fn judge(&mut self, now: Instant, rules: Rules, crowd: Crowd) -> Option<Refusal> {
        let late = || Some((408, "the request took too long".to_string()));
        match &mut self.state {
            State::Head { .. } if now - self.since >= HEAD_TIME => late(),
            State::Body(b) if b.stage == Stage::InLine => (now - self.since >= TURN_TIME
                || self.line.is_gone())
            .then(|| (503, "too many large requests at once".to_string())),
            State::Body(b) => {
                let (began, had) = b.second;
                if now - began >= SECOND {
                    // After a long absence only what fits a socket can have come.
                    let enough = usize::try_from(rules.slowest)
                        .unwrap_or(usize::MAX)
                        .min(CHUNK);
                    let fast = self.buf.len() - had >= enough;
                    let seconds = u32::try_from((now - began).as_secs()).unwrap_or(u32::MAX);
                    b.slow = if fast {
                        0
                    } else {
                        b.slow.saturating_add(seconds)
                    };
                    b.second = (now, self.buf.len());
                }
                let turn =
                    TURN_AT_LEAST + SECOND * u32::try_from(b.size / TURN_BYTES).unwrap_or(u32::MAX);
                let waited_for = crowd.contended && b.stage == Stage::Turn;
                let slow = if waited_for {
                    SLOW_SECONDS_CONTENDED
                } else {
                    SLOW_SECONDS
                };
                if b.slow >= slow || (waited_for && now - self.since >= turn) {
                    late()
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// One try to say why, and never a wait for it.
    fn refuse(&mut self, status: u16, why: &str, now: Instant) {
        if let Ok(wire) = encode_response(status, &[], why.as_bytes()) {
            let _ = self.line.write(&wire);
        }
        self.line.end();
        self.buf = Vec::new();
        self.state = State::Refused;
        self.since = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const TICK: Duration = Duration::from_millis(5);
    const SOCKET: usize = 128 * 1024;

    #[derive(Default)]
    struct Wire {
        there: VecDeque<u8>,
        closed: bool,
        said: Vec<u8>,
    }

    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<Wire>>);

    impl Line for Fake {
        fn read(&self, buf: &mut [u8]) -> Io<usize> {
            let mut w = self.0.borrow_mut();
            if w.there.is_empty() {
                return if w.closed {
                    Ok(0)
                } else {
                    Err(ErrorKind::WouldBlock.into())
                };
            }
            let n = buf.len().min(w.there.len());
            for (at, b) in buf.iter_mut().zip(w.there.drain(..n)) {
                *at = b;
            }
            Ok(n)
        }

        fn write(&self, bytes: &[u8]) -> Io<usize> {
            self.0.borrow_mut().said.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn end(&self) {}

        fn is_gone(&self) -> bool {
            let w = self.0.borrow();
            w.closed && w.there.is_empty()
        }

        fn has_news(&self) -> bool {
            let w = self.0.borrow();
            w.closed || !w.there.is_empty()
        }
    }

    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            usize::try_from((z ^ (z >> 31)) % n as u64).unwrap()
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Kind {
        Small,
        Upload,
        Bad,
    }

    /// Somebody who connects at `at` and sends `bytes`, `rate` of them a second and `first`
    /// at once, but never the last `kept`.
    struct Client {
        kind: Kind,
        at: Duration,
        bytes: Vec<u8>,
        first: usize,
        rate: usize,
        kept: usize,
        sent: usize,
        line: Fake,
        entered: bool,
        answered: Option<Duration>,
    }

    impl Client {
        fn new(
            kind: Kind,
            at: Duration,
            bytes: Vec<u8>,
            first: usize,
            rate: usize,
            kept: usize,
        ) -> Self {
            Client {
                kind,
                at,
                bytes,
                first,
                rate,
                kept,
                sent: 0,
                line: Fake::default(),
                entered: false,
                answered: None,
            }
        }

        fn send(&mut self, t: Duration) {
            if t < self.at {
                return;
            }
            let gone = usize::try_from((t - self.at).as_millis()).unwrap();
            let due = (self.first + self.rate.saturating_mul(gone) / 1_000)
                .min(self.bytes.len() - self.kept);
            let mut w = self.line.0.borrow_mut();
            let n = due.saturating_sub(self.sent).min(SOCKET - w.there.len());
            w.there.extend(&self.bytes[self.sent..self.sent + n]);
            self.sent += n;
        }
    }

    fn post(length: usize) -> Vec<u8> {
        let mut b = format!("POST /up HTTP/1.1\r\nContent-Length: {length}\r\n\r\n").into_bytes();
        b.resize(b.len() + length, b'x');
        b
    }

    fn small(at: Duration, rate: usize, rng: &mut Rng) -> Client {
        let bytes = post(rng.below(2_000));
        let first = if rng.below(2) == 0 { bytes.len() } else { 10 };
        Client::new(Kind::Small, at, bytes, first, rate, 0)
    }

    fn upload(at: Duration, max: usize, rng: &mut Rng) -> Client {
        let bytes = post(SMALL + rng.below(max - SMALL - 100));
        Client::new(
            Kind::Upload,
            at,
            bytes,
            0,
            200_000 + rng.below(5_000_000),
            0,
        )
    }

    fn bad(at: Duration, max: usize, large: bool, rng: &mut Rng) -> Client {
        let which = if large { rng.below(12) } else { rng.below(5) };
        let (bytes, first, rate, kept) = match which {
            0 => (b"GET / HT".to_vec(), 8, 0, 0),
            1 => (Vec::new(), 0, 0, 0),
            2 => (vec![b'a'; 300_000], 0, 1 + rng.below(300_000), 0),
            3 => (post(rng.below(SMALL - 100) + 1), SMALL, 0, 1),
            // Below and above the slow limit: no speed may keep a place.
            4 => (post(SMALL - 100), 60, 1 + rng.below(60_000), 1),
            5..=7 => (post(max.min(400_000) - 100), 60, 1 + rng.below(60_000), 1),
            _ => (post(max - 100), max, 0, 1 + rng.below(3)),
        };
        let first = first.min(bytes.len() - kept);
        Client::new(Kind::Bad, at, bytes, first, rate, kept)
    }

    /// Play `clients` until `end`; `work` is what a handler takes. The most that was held.
    fn play(
        rules: Rules,
        clients: &mut [Client],
        end: Duration,
        mut work: impl FnMut() -> Duration,
    ) -> (usize, usize) {
        let zero = Instant::now();
        let mut callers = Callers::new(rules);
        let mut t = Duration::ZERO;
        let mut most = 0;
        clients.sort_by_key(|c| c.at);
        while t < end {
            clients.iter_mut().for_each(|c| c.send(t));
            let now = zero + t;
            for c in clients.iter_mut().filter(|c| !c.entered && c.at <= t) {
                if !callers.admits(now) {
                    break;
                }
                c.entered = true;
                callers.enter(c.line.clone(), now);
            }
            let came = callers.hear(now);
            most = most.max(callers.held());
            assert!(callers.len() <= rules.places + 1);
            if let Some((request, line)) = callers.take() {
                let one = clients
                    .iter_mut()
                    .find(|c| Rc::ptr_eq(&c.line.0, &line.0))
                    .unwrap();
                assert!(one.bytes.ends_with(&request.body));
                assert_ne!(one.kind, Kind::Bad);
                one.answered = Some(t);
                t += work();
            } else if !came {
                assert!(
                    !callers.stirs(now, true),
                    "asleep with something to do: {:?}",
                    callers
                        .all
                        .iter()
                        .filter(|c| now >= c.since + c.lasts() || (c.reads() && c.line.has_news()))
                        .map(|c| (
                            c.rank(),
                            c.reads(),
                            c.line.has_news(),
                            now - c.since,
                            c.lasts()
                        ))
                        .collect::<Vec<_>>()
                );
                t += TICK;
            }
        }
        (most, callers.len())
    }

    fn most_held(rules: Rules) -> usize {
        (rules.places + 1) * (MAX_HEAD + 2 * CHUNK) + rules.room()
    }

    fn told(c: &Client) -> String {
        let said = c.line.0.borrow().said.clone();
        String::from_utf8_lossy(&said)
            .lines()
            .next()
            .unwrap_or("")
            .to_string()
    }

    #[test]
    fn whatever_the_others_do_a_small_request_is_answered_and_memory_is_bounded() {
        for seed in 0..100 {
            let mut rng = Rng(seed);
            let rules = Rules {
                places: 8 + rng.below(120),
                max_request: 200_000 + rng.below(3_000_000),
                slowest: 8 * 1024,
            };
            let crowd = rng.below(4 * rules.places);
            let at = |rng: &mut Rng| Duration::from_millis(rng.below(3_000) as u64);
            let mut clients: Vec<_> = (0..crowd)
                .map(|_| bad(at(&mut rng), rules.max_request, true, &mut rng))
                .collect();
            clients.extend((0..20).map(|_| small(at(&mut rng), 100_000, &mut rng)));
            let (most, left) = play(rules, &mut clients, Duration::from_secs(75), || {
                Duration::ZERO
            });
            assert!(
                most <= most_held(rules),
                "seed {seed}: {most} held of {rules:?}"
            );
            assert_eq!(left, 0, "seed {seed}: somebody stays for ever");
            let waves = u32::try_from(crowd / rules.places + 1).unwrap();
            let limit = Duration::from_millis(1_300) * waves;
            for c in clients.iter().filter(|c| c.kind == Kind::Small) {
                let took = c.answered.map(|t| t - c.at);
                assert!(
                    took.is_some_and(|t| t <= limit),
                    "seed {seed}: {took:?} of {limit:?}, told {:?}, {crowd} others, {rules:?}",
                    told(c)
                );
            }
        }
    }

    #[test]
    fn a_good_upload_arrives_beside_those_who_stall() {
        for seed in 0..60 {
            let mut rng = Rng(seed);
            let rules = Rules {
                places: 64 + rng.below(190),
                max_request: 200_000 + rng.below(3_000_000),
                slowest: 8 * 1024,
            };
            let at = |rng: &mut Rng| Duration::from_millis(rng.below(2_000) as u64);
            let mut clients: Vec<_> = (0..rng.below(2 * rules.places))
                .map(|_| bad(at(&mut rng), rules.max_request, false, &mut rng))
                .collect();
            clients.extend((0..6).map(|_| {
                let bytes = post(rules.max_request - 100);
                let first = bytes.len() - 1;
                Client::new(Kind::Bad, at(&mut rng), bytes, first, 0, 1)
            }));
            clients.extend((0..8).map(|_| upload(at(&mut rng), rules.max_request, &mut rng)));
            play(rules, &mut clients, Duration::from_secs(60), || {
                Duration::ZERO
            });
            for c in clients.iter().filter(|c| c.kind == Kind::Upload) {
                let took = c.answered.map(|t| t - c.at);
                assert!(
                    took.is_some_and(|t| t <= Duration::from_secs(18)),
                    "seed {seed}: {took:?}, told {:?}, {rules:?}",
                    told(c)
                );
            }
        }
    }

    #[test]
    fn a_busy_server_loses_no_good_caller_and_keeps_no_silent_one() {
        for seed in 0..60 {
            let mut rng = Rng(seed);
            let rules = Rules {
                places: 64,
                max_request: 1024 * 1024,
                slowest: 8 * 1024,
            };
            let at = |rng: &mut Rng| Duration::from_millis(rng.below(5_000) as u64);
            let mut clients: Vec<_> = (0..12)
                .map(|_| small(at(&mut rng), 1_500, &mut rng))
                .collect();
            clients.extend((0..4).map(|_| upload(at(&mut rng), rules.max_request, &mut rng)));
            clients.extend(
                (0..5).map(|_| Client::new(Kind::Bad, at(&mut rng), b"GET / HT".to_vec(), 8, 0, 0)),
            );
            let mut hours = Rng(seed);
            let work = || Duration::from_millis([20, 120, 900, 7_000][hours.below(4)]);
            let (_, left) = play(rules, &mut clients, Duration::from_secs(200), work);
            assert_eq!(left, 0, "seed {seed}");
            for c in clients.iter().filter(|c| c.kind != Kind::Bad) {
                assert!(
                    c.answered.is_some(),
                    "seed {seed}: {:?} told {:?}",
                    c.kind,
                    told(c)
                );
            }
        }
    }

    const FEW: Rules = Rules {
        places: 8,
        max_request: 1024 * 1024,
        slowest: 8 * 1024,
    };

    fn half(at: u64) -> Client {
        let bytes = b"GET / HT".to_vec();
        Client::new(Kind::Bad, Duration::from_millis(at), bytes, 8, 0, 0)
    }

    /// A good request whose first bytes come at once and the rest within about 100 ms.
    fn in_two_parts(at: u64) -> Client {
        let bytes = b"GET /good HTTP/1.1\r\nx: aaaaaaaaaaaaaaa\r\n\r\n".to_vec();
        Client::new(Kind::Small, Duration::from_millis(at), bytes, 10, 400, 0)
    }

    fn took(clients: &[Client]) -> Option<Duration> {
        let good = clients.iter().find(|c| c.kind == Kind::Small).unwrap();
        good.answered.map(|t| t - good.at)
    }

    #[test]
    fn silent_callers_make_room_for_one_outside() {
        let stall = |i: u64| {
            let bytes = post(5_000);
            let first = bytes.len() - 1;
            Client::new(Kind::Bad, Duration::from_millis(i), bytes, first, 0, 1)
        };
        for (silent, limit) in [
            ((0..40).map(half).collect::<Vec<_>>(), 2),
            ((0..40).map(stall).collect(), 8),
        ] {
            let mut clients = silent;
            clients.push(in_two_parts(50));
            let end = Duration::from_secs(60);
            play(FEW, &mut clients, end, || Duration::ZERO);
            let took = took(&clients);
            let limit = Duration::from_secs(limit);
            assert!(took.is_some_and(|t| t <= limit), "{took:?} of {limit:?}");
        }
    }

    #[test]
    fn who_has_just_begun_is_not_pushed_out() {
        let mut clients: Vec<_> = (0..60).map(half).collect();
        clients.push(in_two_parts(0));
        let end = Duration::from_secs(5);
        clients.rotate_right(1);
        play(FEW, &mut clients, end, || Duration::ZERO);
        assert!(took(&clients).is_some());
    }

    #[test]
    fn what_came_while_the_server_worked_is_read_before_anybody_is_judged() {
        let whole = b"GET / HTTP/1.1\r\n\r\n".to_vec();
        let first = whole.len();
        let mut clients = vec![
            in_two_parts(0),
            Client::new(Kind::Upload, Duration::ZERO, whole, first, 0, 0),
        ];
        let end = Duration::from_secs(30);
        play(FEW, &mut clients, end, || Duration::from_secs(7));
        assert!(took(&clients).is_some());
    }

    #[test]
    fn who_stalls_leaves_sooner_while_others_wait_for_a_turn() {
        let rules = Rules {
            places: 240,
            max_request: 4_500_000,
            slowest: 8 * 1024,
        };
        let at = |i: u64| Duration::from_millis(i);
        let mut clients: Vec<_> = (0..20)
            .map(|i| {
                let bytes = post(4_400_000);
                let first = bytes.len() - 1;
                Client::new(Kind::Bad, at(i), bytes, first, 0, 1)
            })
            .collect();
        clients.push(Client::new(
            Kind::Upload,
            at(100),
            post(4_400_000),
            0,
            9_000_000,
            0,
        ));
        play(rules, &mut clients, Duration::from_secs(40), || {
            Duration::ZERO
        });
        let upload = clients.iter().find(|c| c.kind == Kind::Upload).unwrap();
        assert!(upload.answered.is_some(), "told {:?}", told(upload));
    }

    const USUAL: Rules = Rules {
        places: 256,
        max_request: 1024 * 1024,
        slowest: 8 * 1024,
    };

    fn trickle(length: usize) -> Client {
        Client::new(Kind::Bad, Duration::ZERO, post(length), 60, 10_000, 1)
    }

    #[test]
    fn a_speed_just_above_the_limit_keeps_no_place_from_others() {
        let mut clients: Vec<_> = (0..296).map(|_| trickle(65_000)).collect();
        clients.push(in_two_parts(50));
        play(USUAL, &mut clients, Duration::from_secs(20), || {
            Duration::ZERO
        });
        let took = took(&clients);
        assert!(
            took.is_some_and(|t| t <= Duration::from_millis(1_500)),
            "{took:?}"
        );
    }

    #[test]
    fn a_speed_just_above_the_limit_keeps_no_turn_from_others() {
        let mut clients: Vec<_> = (0..8).map(|_| trickle(1_000_000)).collect();
        clients.push(Client::new(
            Kind::Upload,
            Duration::from_millis(5),
            post(500_000),
            0,
            5_000_000,
            0,
        ));
        play(USUAL, &mut clients, Duration::from_secs(20), || {
            Duration::ZERO
        });
        let took = clients
            .iter()
            .find(|c| c.kind == Kind::Upload)
            .unwrap()
            .answered;
        assert!(
            took.is_some_and(|t| t <= Duration::from_secs(8)),
            "{took:?}"
        );
    }

    #[test]
    fn who_hung_up_waits_for_no_turn() {
        let mut clients: Vec<_> = (0..8).map(|_| trickle(1_000_000)).collect();
        let gone = |_| {
            let bytes = post(900_000);
            let head = bytes.len() - 900_000;
            let c = Client::new(Kind::Bad, Duration::from_millis(5), bytes, head, 0, 1);
            c.line.0.borrow_mut().closed = true;
            c
        };
        clients.extend((0..64).map(gone));
        let bytes = post(500_000);
        clients.push(Client::new(
            Kind::Upload,
            Duration::from_millis(50),
            bytes,
            0,
            5_000_000,
            0,
        ));
        play(USUAL, &mut clients, Duration::from_secs(20), || {
            Duration::ZERO
        });
        let upload = clients.iter().find(|c| c.kind == Kind::Upload).unwrap();
        assert!(upload.answered.is_some(), "told {:?}", told(upload));
    }

    #[test]
    fn turns_are_given_before_anybody_is_judged() {
        let mut clients: Vec<_> = (0..9)
            .map(|_| {
                let bytes = post(1_000_000);
                let first = bytes.len();
                Client::new(Kind::Upload, Duration::ZERO, bytes, first, 0, 0)
            })
            .collect();
        let mut first = true;
        let work = || Duration::from_secs(if std::mem::take(&mut first) { 31 } else { 0 });
        play(USUAL, &mut clients, Duration::from_secs(60), work);
        let said: Vec<_> = clients
            .iter()
            .filter(|c| c.answered.is_none())
            .map(told)
            .collect();
        assert!(said.is_empty(), "{said:?}");
    }

    #[test]
    fn who_sent_nothing_through_a_long_absence_had_their_time() {
        let mut callers = Callers::new(USUAL);
        let zero = Instant::now();
        let line = Fake::default();
        line.0.borrow_mut().there.extend(&post(5_000)[..200]);
        callers.enter(line, zero);
        callers.hear(zero + Duration::from_millis(5));
        assert!(!callers.is_idle());
        callers.hear(zero + Duration::from_secs(7));
        assert!(callers.is_idle(), "seven silent seconds counted as one");
    }

    #[test]
    fn a_long_absence_counts_for_those_who_stall() {
        for (seconds, stalled) in [(1, 8), (7, 8), (7, 24), (16, 8)] {
            let mut clients: Vec<_> = (0..stalled)
                .map(|_| Client::new(Kind::Bad, Duration::ZERO, post(1_000_000), 200, 0, 1))
                .collect();
            let bytes = post(500_000);
            let whole = bytes.len();
            let at = Duration::from_millis(1);
            clients.push(Client::new(Kind::Upload, at, bytes, whole, 0, 0));
            clients.extend((0..12).map(|i| {
                let bytes = post(10);
                let whole = bytes.len();
                Client::new(
                    Kind::Small,
                    Duration::from_millis(2 + i),
                    bytes,
                    whole,
                    0,
                    0,
                )
            }));
            let work = || Duration::from_secs(seconds);
            play(USUAL, &mut clients, Duration::from_secs(300), work);
            let upload = clients.iter().find(|c| c.kind == Kind::Upload).unwrap();
            let why = format!("handler {seconds} s, {stalled} stall: {:?}", told(upload));
            assert!(upload.answered.is_some(), "{why}");
        }
    }

    #[test]
    fn a_large_body_is_asked_for_at_once() {
        let rules = Rules {
            places: 64,
            max_request: 6_000_000,
            slowest: 8 * 1024,
        };
        let ask = |n: usize| {
            format!("POST / HTTP/1.1\r\nExpect: 100-continue\r\nContent-Length: {n}\r\n\r\n")
                .into_bytes()
        };
        let mut clients: Vec<_> = (0..3)
            .map(|i| {
                let bytes = ask(5_900_000);
                let first = bytes.len();
                Client::new(Kind::Bad, Duration::from_millis(i), bytes, first, 0, 0)
            })
            .collect();
        play(rules, &mut clients, Duration::from_millis(200), || {
            Duration::ZERO
        });
        let said: Vec<_> = clients.iter().map(told).collect();
        assert_eq!(said, ["HTTP/1.1 100 Continue"; 3]);
    }

    /// Comes again `every` so often and sends nothing but the head of a large body.
    fn announces(from: u64, every: u64, until: u64) -> impl Iterator<Item = Client> {
        (from..until)
            .step_by(usize::try_from(every).unwrap())
            .map(|at| {
                let bytes = post(1_000_000);
                Client::new(Kind::Bad, Duration::from_millis(at), bytes, 60, 0, 1)
            })
    }

    #[test]
    fn who_only_announces_a_large_body_shuts_no_other_out() {
        let mut clients: Vec<_> = announces(0, 13, 20_000).collect();
        clients.extend((0..30).map(|i| {
            let at = Duration::from_millis(1_000 + 500 * i);
            Client::new(Kind::Upload, at, post(300_000), 0, 5_000_000, 0)
        }));
        play(USUAL, &mut clients, Duration::from_secs(60), || {
            Duration::ZERO
        });
        for c in clients.iter().filter(|c| c.kind == Kind::Upload) {
            let took = c.answered.map(|t| t - c.at);
            assert!(
                took.is_some_and(|t| t <= Duration::from_millis(1_500)),
                "{took:?}, told {:?}",
                told(c)
            );
        }
    }

    #[test]
    fn a_line_that_is_too_long_lets_go_who_stood_in_it_longest() {
        let paid = |at: u64| {
            let bytes = post(1_000_000);
            Client::new(Kind::Bad, Duration::from_millis(at), bytes, 70_000, 0, 1)
        };
        let mut clients: Vec<_> = (0..64).map(paid).collect();
        clients.push(paid(400));
        play(USUAL, &mut clients, Duration::from_millis(600), || {
            Duration::ZERO
        });
        let refused: Vec<_> = (0..65)
            .filter(|i| told(&clients[*i]).contains("503"))
            .collect();
        assert_eq!(
            refused,
            [8],
            "the first eight have a turn, the ninth waits longest"
        );
    }
}
