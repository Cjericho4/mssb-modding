//! Several threads must look like one from outside: the same results in the same order, the same error.
use sluggers::fail::*;
use sluggers::workers::in_order;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Later items are faster, so that they are ready in the wrong order.
fn slow_then_fast(i: usize) {
    std::thread::sleep(Duration::from_millis(12 - 4 * (i as u64 % 4)));
}
#[test]
fn many_threads_give_the_same_as_one() {
    let items: Vec<usize> = (0..40).collect();
    for threads in [1, 2, 8, 100] {
        let (mut got, busy, most) = (vec![], AtomicUsize::new(0), AtomicUsize::new(0));
        let work = |i: &usize| {
            most.fetch_max(busy.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            slow_then_fast(*i);
            busy.fetch_sub(1, Ordering::SeqCst);
            Ok(i * i)
        };
        in_order(threads, &items, work, |i, r| {
            got.push((i, r));
            Ok(())
        })
        .unwrap();
        assert!(got == items.iter().map(|i| (*i, i * i)).collect::<Vec<_>>(), "{threads} threads: {got:?}");
        let most = most.into_inner();
        assert!(most <= threads && (threads == 1 || most > 1), "{threads} threads, {most} at a time");
    }
    in_order(8, &[] as &[usize], |_| Ok(()), |_, _| panic!("nothing to do")).unwrap();
}
#[test]
fn the_first_failure_counts_and_everything_before_it_arrives() {
    let items: Vec<usize> = (0..40).collect();
    for threads in [1, 8] {
        let (mut got, begun) = (vec![], Mutex::new(vec![]));
        // 13 fails long before 10 does
        let work = |i: &usize| {
            begun.lock().unwrap().push(*i);
            slow_then_fast(*i);
            match i {
                10 => {
                    std::thread::sleep(Duration::from_millis(50));
                    fault("ten")
                }
                13 => fault("thirteen"),
                _ => Ok(*i),
            }
        };
        let e = in_order(threads, &items, work, |_, r| {
            got.push(r);
            Ok(())
        });
        assert_eq!((e, got), (fault("ten"), (0..10).collect()), "{threads} threads");
        let begun = begun.into_inner().unwrap().len();
        assert!(if threads == 1 { begun == 11 } else { begun < 35 }, "{threads} threads: {begun} begun, the rest must not be done after a failure");
    }
}
#[test]
fn stop_and_a_fault_in_the_work() {
    let items: Vec<usize> = (0..40).collect();
    let (mut got, begun) = (vec![], AtomicUsize::new(0));
    let work = |i: &usize| {
        begun.fetch_add(1, Ordering::SeqCst);
        slow_then_fast(*i);
        Ok(*i)
    };
    let e = in_order(4, &items, work, |i, _| {
        got.push(i);
        if i == 5 { Err(Fail::Stopped) } else { Ok(()) }
    });
    assert_eq!((e, got), (Err(Fail::Stopped), (0..6).collect()));
    assert!(begun.into_inner() < 30, "the rest is not done");

    let e = in_order(4, &items, |i| if *i == 3 { panic!("this message belongs to the test") } else { Ok(*i) }, |_, _| Ok(()));
    assert_eq!(e, fault("an unexpected value"));
}
