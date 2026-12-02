//! A host's instrument (not in the JS): where the war's own step spends its time, by named span, exclusive of the
//! spans opened inside it. Off by default (a span then costs one thread-local read); a host turns it on with
//! [`enable`] and reads the accumulated milliseconds with [`take`]. Nothing here touches a result.
use std::cell::RefCell;
use std::time::Instant;

struct Prof {
    on: bool,
    /// the open spans: (name, start, time spent in spans opened inside it)
    stack: Vec<(&'static str, Instant, f64)>,
    /// exclusive ms by name, in first-seen order
    acc: Vec<(&'static str, f64)>,
}

thread_local! {
    static P: RefCell<Prof> = const { RefCell::new(Prof { on: false, stack: Vec::new(), acc: Vec::new() }) };
}

/// Turn the instrument on or off (and empty it).
pub fn enable(on: bool) {
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.on = on;
        p.stack.clear();
        p.acc.clear();
    });
}

/// Is it on?
pub fn enabled() -> bool {
    P.with(|p| p.borrow().on)
}

/// The exclusive milliseconds by span since the last take (and empty it).
pub fn take() -> Vec<(&'static str, f64)> {
    P.with(|p| std::mem::take(&mut p.borrow_mut().acc))
}

/// A span: timed from here to the guard's drop.
pub struct Span(bool);

/// Opens a span named `name` (a no-op when the instrument is off).
#[inline]
pub fn span(name: &'static str) -> Span {
    P.with(|p| {
        let mut p = p.borrow_mut();
        if !p.on {
            return Span(false);
        }
        p.stack.push((name, Instant::now(), 0.0));
        Span(true)
    })
}

impl Drop for Span {
    fn drop(&mut self) {
        if !self.0 {
            return;
        }
        P.with(|p| {
            let mut p = p.borrow_mut();
            let Some((name, t0, inner)) = p.stack.pop() else { return };
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if let Some(top) = p.stack.last_mut() {
                top.2 += ms;
            }
            let own = ms - inner;
            match p.acc.iter_mut().find(|a| a.0 == name) {
                Some(a) => a.1 += own,
                None => p.acc.push((name, own)),
            }
        });
    }
}
