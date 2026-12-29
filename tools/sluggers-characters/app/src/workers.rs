//! Several characters at a time, with the results in the order in which they were asked for.
use crate::fail::*;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;

/// How many characters at a time, if nobody says otherwise.
pub fn usual() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).min(8)
}
/// Does `work` for all items, on `threads` threads. `each` gets the results on the caller's thread, one after another, in the order of the
/// items: everything outside looks as if one thread had done it. The first item that fails ends it with its own error, after the results
/// of all items before it. `each` can end it too. Work that has begun is finished, nothing new is begun.
pub fn in_order<T: Sync, R: Send>(threads: usize, items: &[T], work: impl Fn(&T) -> Res<R> + Sync, mut each: impl FnMut(usize, R) -> Res<()>) -> Res<()> {
    let (next, stop) = (AtomicUsize::new(0), AtomicBool::new(false));
    let (send, results) = mpsc::channel();
    std::thread::scope(|s| {
        for _ in 0..threads.clamp(1, items.len().max(1)) {
            // each thread has its own end of the channel. When all of them are gone, the results end
            let (send, next, stop, work) = (send.clone(), &next, &stop, &work);
            s.spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    // items are taken in order, and what is taken is done: so whatever fails, everything before it arrives
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(i) else { return };
                    let r = catch_unwind(AssertUnwindSafe(|| work(item))).unwrap_or_else(|_| fault("an unexpected value"));
                    if r.is_err() {
                        stop.store(true, Ordering::Relaxed);
                    }
                    if send.send((i, r)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        let (mut waiting, mut at) = (BTreeMap::new(), 0);
        for (i, r) in results {
            waiting.insert(i, r);
            while let Some(r) = waiting.remove(&at) {
                if let Err(e) = r.and_then(|r| each(at, r)) {
                    stop.store(true, Ordering::Relaxed);
                    return Err(e);
                }
                at += 1;
            }
        }
        Ok(())
    })
}
