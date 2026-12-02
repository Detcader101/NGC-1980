//! A single-producer, single-consumer queue of fixed capacity, without locks: how the game thread's calls reach the
//! audio thread (and finished nodes come back to be dropped). Pushing and popping never allocate; a full queue
//! refuses the push and the producer keeps the item (see `AudioCtx`'s overflow).

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Shared<T> {
    buf: Box<[UnsafeCell<MaybeUninit<T>>]>,
    /// next slot to read (written by the consumer)
    head: AtomicUsize,
    /// next slot to write (written by the producer)
    tail: AtomicUsize,
}

// The producer only writes slots between tail and head + cap, the consumer only reads slots between head and tail;
// the atomics order those accesses.
unsafe impl<T: Send> Sync for Shared<T> {}
unsafe impl<T: Send> Send for Shared<T> {}

impl<T> Drop for Shared<T> {
    fn drop(&mut self) {
        let (mut h, t) = (*self.head.get_mut(), *self.tail.get_mut());
        let cap = self.buf.len();
        while h != t {
            unsafe { (*self.buf[h % cap].get()).assume_init_drop() };
            h = h.wrapping_add(1);
        }
    }
}

pub struct Producer<T> {
    s: Arc<Shared<T>>,
}
pub struct Consumer<T> {
    s: Arc<Shared<T>>,
}

/// A queue holding up to `cap` items.
pub fn channel<T: Send>(cap: usize) -> (Producer<T>, Consumer<T>) {
    let buf = (0..cap).map(|_| UnsafeCell::new(MaybeUninit::uninit())).collect();
    let s = Arc::new(Shared { buf, head: AtomicUsize::new(0), tail: AtomicUsize::new(0) });
    (Producer { s: s.clone() }, Consumer { s })
}

impl<T> Producer<T> {
    /// `Err(item)` when the queue is full.
    pub fn push(&mut self, item: T) -> Result<(), T> {
        let cap = self.s.buf.len();
        let t = self.s.tail.load(Ordering::Relaxed);
        if t.wrapping_sub(self.s.head.load(Ordering::Acquire)) >= cap {
            return Err(item);
        }
        unsafe { (*self.s.buf[t % cap].get()).write(item) };
        self.s.tail.store(t.wrapping_add(1), Ordering::Release);
        Ok(())
    }
}

impl<T> Consumer<T> {
    /// The next item, left in the queue.
    pub fn peek(&self) -> Option<&T> {
        let h = self.s.head.load(Ordering::Relaxed);
        if h == self.s.tail.load(Ordering::Acquire) {
            return None;
        }
        Some(unsafe { (*self.s.buf[h % self.s.buf.len()].get()).assume_init_ref() })
    }
    pub fn pop(&mut self) -> Option<T> {
        let h = self.s.head.load(Ordering::Relaxed);
        if h == self.s.tail.load(Ordering::Acquire) {
            return None;
        }
        let item = unsafe { (*self.s.buf[h % self.s.buf.len()].get()).assume_init_read() };
        self.s.head.store(h.wrapping_add(1), Ordering::Release);
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_and_capacity() {
        let (mut p, mut c) = channel::<u32>(4);
        for i in 0..4 {
            p.push(i).unwrap();
        }
        assert_eq!(p.push(9), Err(9));
        assert_eq!(c.peek(), Some(&0));
        assert_eq!(c.pop(), Some(0));
        p.push(4).unwrap();
        let got: Vec<u32> = std::iter::from_fn(|| c.pop()).collect();
        assert_eq!(got, vec![1, 2, 3, 4]);
    }

    #[test]
    fn across_threads() {
        let (mut p, mut c) = channel::<u64>(64);
        let h = std::thread::spawn(move || {
            let mut i = 0u64;
            while i < 100_000 {
                if p.push(i).is_ok() {
                    i += 1;
                }
            }
        });
        let mut want = 0u64;
        while want < 100_000 {
            if let Some(v) = c.pop() {
                assert_eq!(v, want);
                want += 1;
            }
        }
        h.join().unwrap();
    }
}
