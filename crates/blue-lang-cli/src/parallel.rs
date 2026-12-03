use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

pub(crate) fn each<T: Send>(
    order: &[usize],
    len: usize,
    work: impl Fn(usize) -> T + Sync,
) -> Vec<Option<T>> {
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(order.len().max(1));
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<T>>> =
        Mutex::new(std::iter::repeat_with(|| None).take(len).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(scope, || loop {
                    let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    let done = work(i);
                    if let Ok(mut slots) = slots.lock() {
                        slots[i] = Some(done);
                    }
                })
                .expect("spawn a worker");
        }
    });
    slots.into_inner().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_index_is_worked_once_and_lands_in_its_own_slot() {
        let order = [3, 0, 2, 1];
        let calls = AtomicUsize::new(0);
        let out = each(&order, 5, |i| {
            calls.fetch_add(1, Ordering::Relaxed);
            i * 10
        });
        assert_eq!(out, vec![Some(0), Some(10), Some(20), Some(30), None]);
        assert_eq!(calls.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn nothing_to_do_gives_empty_slots() {
        assert_eq!(each(&[], 2, |i| i), vec![None, None]);
    }
}
