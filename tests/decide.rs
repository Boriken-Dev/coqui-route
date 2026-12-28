//! Staying, moving, and going on to the next.

use core::cell::RefCell;

use coqui_route::{
    Ask, Failed, Judge, Memory, Plain, SharedMemory, Standing, Strategy, Table, Why, attempt,
    decide,
};

fn routes() -> [Plain<bool>; 3] {
    [
        Plain::new("a", true).group("one").priority(1),
        Plain::new("b", true).group("two").priority(5),
        Plain::new("c", true).group("one"),
    ]
}

fn up(_: usize, route: &Plain<bool>) -> Result<Standing, &'static str> {
    route.payload.then(Standing::new).ok_or("away")
}

#[test]
fn what_runs_stays_while_it_can_and_moves_within_its_group_first() {
    let mut routes = routes();
    let mut memory = Memory::new();
    let ask = Ask::new(9).current(Some("a"));
    let kept = decide(&Table::new("t", &routes), &mut memory, &up, &ask).expect("a can");
    assert_eq!((kept.index, kept.why, kept.moved()), (0, Why::Kept, false));
    assert_eq!(
        (memory.last("t"), memory.last_used("t", "a")),
        (None, Some(9))
    );

    let again = decide(
        &Table::new("t", &routes),
        &mut memory,
        &up,
        &ask.keep(false),
    )
    .expect("a can");
    assert_eq!(
        (again.index, again.why),
        (0, Why::InTurn),
        "its group first"
    );

    routes[0].payload = false;
    let moved = decide(&Table::new("t", &routes), &mut memory, &up, &ask).expect("c can");
    assert_eq!((&*moved.id, moved.why), ("c", Why::Exhausted));
    assert!(moved.moved() && moved.same_group);
    assert_eq!((moved.from, moved.skipped[0].reason), (Some(0), "away"));

    routes[2].payload = false;
    let moved = decide(&Table::new("t", &routes), &mut memory, &up, &ask).expect("b can");
    assert!(!moved.same_group);

    let unknown = Ask::new(9).current(Some("gone"));
    let begun = decide(&Table::new("t", &routes), &mut memory, &up, &unknown).expect("b can");
    assert_eq!((&*begun.id, begun.why, begun.from), ("b", Why::Start, None));

    routes[1].payload = false;
    let none = decide(&Table::new("t", &routes), &mut memory, &up, &ask).expect_err("none can");
    assert_eq!(
        none.to_string(),
        "no route of t can serve: a: away; b: away; c: away"
    );
}

#[test]
fn the_closest_fit_goes_before_group_and_strategy() {
    let routes = routes();
    let fits = |at: usize, _: &Plain<bool>| {
        Ok::<_, &str>(Standing::new().closeness(if at == 2 { 2 } else { 1 }))
    };
    let ask = Ask::new(0).current(Some("b")).keep(false);
    let chosen = decide(&Table::new("t", &routes), &mut Memory::new(), &fits, &ask);
    assert_eq!(chosen.expect("each can").id, "c");
}

#[test]
fn the_next_one_is_tried_once_each_until_one_serves() {
    let mut routes = routes();
    routes[2].payload = false;
    let memory = RefCell::new(Memory::new());
    let table = Table::new("t", &routes);
    let mut asked = Vec::new();
    let served = attempt(&table, &memory, &up, &Ask::new(3), |route| {
        assert!(memory.try_borrow_mut().is_ok(), "nothing is lent meanwhile");
        asked.push(route.id.clone());
        if route.id == "b" {
            Err(Failed::Next("no answer"))
        } else {
            Ok(7)
        }
    })
    .expect("a serves");
    assert_eq!((served.value, &*served.chosen.id), (7, "a"));
    assert_eq!(
        (&*served.tried[0].id, served.tried[0].error),
        ("b", "no answer")
    );
    assert_eq!(asked, ["b", "a"]);

    let none = attempt(&table, &memory, &up, &Ask::new(3), |_| {
        Err::<(), _>(Failed::Next("no answer"))
    })
    .expect_err("none serves");
    assert!(!none.stopped);
    assert_eq!(
        none.to_string(),
        "no route of t served: b: no answer; a: no answer; not tried: c: away"
    );
}

#[test]
fn a_refusal_that_is_the_same_everywhere_ends_the_search() {
    let routes = routes();
    let memory = SharedMemory::new();
    let mut times = 0;
    let stopped = attempt(
        &Table::new("t", &routes),
        &memory,
        &up,
        &Ask::new(3),
        |_| {
            times += 1;
            Err::<(), _>(Failed::Stop("not allowed"))
        },
    )
    .expect_err("it is refused");
    assert_eq!((times, stopped.stopped, stopped.tried.len()), (1, true, 1));
}

#[test]
fn one_that_runs_goes_on_to_the_next_when_its_own_fails() {
    let routes = routes();
    let memory = SharedMemory::new();
    let ask = Ask::new(3).current(Some("a"));
    let served = attempt(&Table::new("t", &routes), &memory, &up, &ask, |route| {
        if route.id == "a" {
            Err(Failed::Next("lost"))
        } else {
            Ok(())
        }
    })
    .expect("c serves");
    assert_eq!(
        (&*served.chosen.id, served.chosen.why),
        ("c", Why::Exhausted)
    );
}

#[test]
fn a_type_of_its_own_can_be_the_judge() {
    struct Open(Vec<usize>);
    impl<R> Judge<R> for Open {
        type Reason = usize;
        fn judge(&self, at: usize, _: &R) -> Result<Standing, usize> {
            if self.0.contains(&at) {
                Ok(Standing::new())
            } else {
                Err(at)
            }
        }
    }
    let routes = routes();
    let table = Table::new("t", &routes).strategies(&[Strategy::LeastRecent]);
    let chosen = decide(&table, &mut Memory::new(), &Open(vec![2]), &Ask::new(0));
    assert_eq!(chosen.expect("the last can").index, 2);
}
