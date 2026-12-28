//! What each strategy puts first, and how a list of them goes on.

use coqui_route::{
    Ask, ListIssue, Memory, Plain, Standing, Strategies, Strategy, Strategy::Headroom,
    Strategy::LeastRecent, Strategy::Priority, Strategy::RoundRobin, Table, check, decide, rank,
};

type Known = Plain<Standing>;

fn route(id: &str) -> Known {
    Plain::new(id, Standing::new())
}

fn standing(id: &str, standing: Standing) -> Known {
    Plain::new(id, standing)
}

#[allow(clippy::unnecessary_wraps, reason = "what a judge answers")]
fn all_can(_: usize, route: &Known) -> Result<Standing, &'static str> {
    Ok(route.payload)
}

fn names<'a>(routes: &'a [Known], strategies: &[Strategy], memory: &Memory) -> Vec<&'a str> {
    let table = Table::new("t", routes).strategies(strategies);
    rank(&table, memory, &all_can, &Ask::new(0))
        .order
        .into_iter()
        .map(|at| routes[at].id.as_str())
        .collect()
}

fn taken(routes: &[Known], strategies: &[Strategy], times: i64) -> Vec<String> {
    let table = Table::new("t", routes).strategies(strategies);
    let mut memory = Memory::new();
    (0..times)
        .map(|now| {
            decide(&table, &mut memory, &all_can, &Ask::new(now))
                .expect("each can")
                .id
        })
        .collect()
}

#[test]
fn an_empty_list_is_priority_and_equals_keep_the_listed_order() {
    let routes = [
        route("a"),
        route("b").priority(2),
        route("c").priority(2),
        route("d").priority(-1),
    ];
    let memory = Memory::new();
    assert_eq!(names(&routes, &[], &memory), ["b", "c", "a", "d"]);
    assert_eq!(names(&routes, &[Priority], &memory), ["b", "c", "a", "d"]);
    assert!(names(&[], &[Priority, RoundRobin], &memory).is_empty());
}

#[test]
fn headroom_goes_on_with_what_runs_then_the_last_use_then_the_priority() {
    let mut memory = Memory::new();
    memory.took("t", "d", 50);
    let used = |permille| Standing::new().used(permille);
    let routes = [
        standing("a", used(300)),
        standing("b", used(100).active(2)),
        standing("c", used(100).active(1).last_used(Some(60))),
        standing("d", used(100).active(1).last_used(Some(10))),
        standing("e", used(100).active(1).last_used(Some(60))).priority(1),
    ];
    assert_eq!(
        names(&routes, &[Headroom], &memory),
        ["d", "e", "c", "b", "a"]
    );
}

#[test]
fn the_round_is_among_the_equals_only() {
    let routes = [route("a").priority(1), route("b"), route("c").priority(1)];
    assert_eq!(
        taken(&routes, &[Priority, RoundRobin], 5),
        ["a", "c", "a", "c", "a"]
    );
    assert_eq!(taken(&routes, &[RoundRobin], 4), ["a", "b", "c", "a"]);
}

#[test]
fn a_weight_is_a_share_of_the_round_and_none_counts_as_one() {
    let routes = [route("a").weight(3), route("b").weight(0), route("c")];
    assert_eq!(
        taken(&routes, &[RoundRobin], 7),
        ["a", "a", "a", "b", "c", "a", "a"]
    );
}

#[test]
fn a_round_with_no_cursor_begins_after_the_current_one() {
    let routes = [route("a"), route("b"), route("c")];
    let table = Table::new("t", &routes).strategies(&[RoundRobin]);
    let ask = Ask::new(0).current(Some("b"));
    assert_eq!(
        rank(&table, &Memory::new(), &all_can, &ask).order,
        [2, 0, 1]
    );
    let mut memory = Memory::new();
    memory.took("t", "gone", 1);
    assert_eq!(rank(&table, &memory, &all_can, &ask).order, [2, 0, 1]);
    memory.took("t", "c", 2);
    assert_eq!(rank(&table, &memory, &all_can, &ask).order, [0, 1, 2]);
}

#[test]
fn the_least_recent_one_was_never_used_or_longest_ago() {
    let mut memory = Memory::new();
    memory.took("t", "a", 20);
    memory.touch("t", "b", 10);
    memory.took("another", "c", 90);
    let routes = [route("a"), route("b"), route("c")];
    assert_eq!(names(&routes, &[LeastRecent], &memory), ["c", "b", "a"]);
}

#[test]
fn a_list_is_read_written_and_checked() {
    let list: Strategies = " priority , round_robin".parse().expect("a list");
    assert_eq!(list.to_string(), "priority,round_robin");
    assert_eq!(check(list.as_slice()), Ok(()));
    assert_eq!(check(&[]), Ok(()));
    assert_eq!(
        check(&[Headroom, Headroom]),
        Err(ListIssue::NamedTwice(Headroom))
    );
    assert_eq!(
        check(&[RoundRobin, Priority]),
        Err(ListIssue::RoundRobinNotLast)
    );
    let unknown = "fastest".parse::<Strategies>().expect_err("no strategy");
    assert_eq!(unknown.word, "fastest");
}

#[test]
fn what_is_remembered_is_kept_and_given_back() {
    let mut memory = Memory::new();
    memory.took("t", "a", 5);
    memory.took("t", "a", 6);
    memory.touch("t", "b", 7);
    let back = Memory::restore(memory.export());
    assert_eq!(back, memory);
    assert_eq!((back.last("t"), back.turns("t")), (Some("a"), 2));
    assert_eq!(back.last_used("t", "b"), Some(7));

    let mut kept = memory.export();
    kept[0].turns = 0;
    let routes = [route("a"), route("b")];
    assert_eq!(
        names(&routes, &[RoundRobin], &Memory::restore(kept)),
        ["b", "a"],
        "a cursor kept without its count is a turn that was taken"
    );
}
