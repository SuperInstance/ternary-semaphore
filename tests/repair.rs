use ternary_semaphore::{Acquire, TernarySemaphore};

#[test]
fn release_admits_highest_priority_first_come_among_equals() {
    // Slow model: the waiter with the largest priority, earliest among equals.
    let mut seed = 7u64;
    let mut rnd = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 33) % n
    };
    for _ in 0..300 {
        let mut sem = TernarySemaphore::new(1);
        sem.force_acquire("holder");
        let mut model: Vec<(i8, String)> = Vec::new();
        for i in 0..1 + rnd(8) {
            let p = rnd(3) as i8 - 1;
            sem.try_acquire(&i.to_string(), p);
            model.push((p, i.to_string()));
        }
        while !model.is_empty() {
            let top = model.iter().map(|m| m.0).max().unwrap();
            let at = model.iter().position(|m| m.0 == top).unwrap();
            assert_eq!(sem.release().unwrap().kernel, model.remove(at).1);
        }
    }
}

#[test]
fn permit_ids_are_never_reused() {
    let mut sem = TernarySemaphore::new(1);
    let mut ids = vec![sem.try_acquire("a", 0).unwrap()];
    sem.try_acquire("queued", 0);
    ids.push(sem.force_acquire("b"));
    ids.push(sem.release().map_or(0, |p| p.id));
    ids.push(sem.release().unwrap().id);
    ids.retain(|&i| i != 0);
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "{ids:?}");
}

#[test]
fn a_queued_caller_learns_its_id() {
    let mut sem = TernarySemaphore::new(1);
    assert_eq!(sem.acquire_or_queue("a", 0), Acquire::Granted(1));
    let Acquire::Queued(id) = sem.acquire_or_queue("b", 0) else {
        panic!("not queued");
    };
    assert_eq!(sem.release().unwrap().id, id);
    assert_eq!(sem.issued(), 2);
}
