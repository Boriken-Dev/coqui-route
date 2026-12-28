//! Routing to a network: the longest prefix, then the metric, and equal paths take turns.

use core::cell::RefCell;
use core::net::Ipv4Addr;

use coqui_route::{Ask, Failed, Memory, Route, Standing, Strategy, Table, attempt, decide};

struct Path {
    via: &'static str,
    network: Ipv4Addr,
    prefix: u32,
    metric: i32,
    up: bool,
}

impl Route for Path {
    fn id(&self) -> &str {
        self.via
    }

    fn priority(&self) -> i32 {
        -self.metric
    }
}

#[derive(Debug, PartialEq)]
enum No {
    Elsewhere,
    Down,
}

/// Whether a path leads to `to`, and how closely.
fn leads(to: Ipv4Addr) -> impl Fn(usize, &Path) -> Result<Standing, No> {
    move |_, path| {
        let mask = u32::MAX.checked_shl(32 - path.prefix).unwrap_or(0);
        if (path.network.to_bits() ^ to.to_bits()) & mask != 0 {
            Err(No::Elsewhere)
        } else if !path.up {
            Err(No::Down)
        } else {
            Ok(Standing::new().closeness(path.prefix))
        }
    }
}

const fn path(via: &'static str, network: [u8; 4], prefix: u32, metric: i32) -> Path {
    let [a, b, c, d] = network;
    Path {
        via,
        network: Ipv4Addr::new(a, b, c, d),
        prefix,
        metric,
        up: true,
    }
}

#[test]
fn the_longest_prefix_wins_then_the_metric_and_equal_paths_share() {
    let mut paths = [
        path("default", [0, 0, 0, 0], 0, 1),
        path("site", [192, 0, 2, 0], 24, 10),
        path("site-spare", [192, 0, 2, 0], 24, 50),
        path("site-beside", [192, 0, 2, 0], 24, 10),
        path("one-host", [192, 0, 2, 9], 32, 900),
    ];
    let mut memory = Memory::new();
    let mut to = |paths: &[Path], host: [u8; 4]| {
        let table =
            Table::new("main", paths).strategies(&[Strategy::Priority, Strategy::RoundRobin]);
        decide(&table, &mut memory, &leads(host.into()), &Ask::new(0))
            .expect("the default leads there")
            .id
    };
    assert_eq!(to(&paths, [198, 51, 100, 1]), "default");
    assert_eq!(to(&paths, [192, 0, 2, 9]), "one-host");
    assert_eq!(to(&paths, [192, 0, 2, 1]), "site");
    assert_eq!(to(&paths, [192, 0, 2, 1]), "site-beside");
    paths[1].up = false;
    paths[3].up = false;
    assert_eq!(to(&paths, [192, 0, 2, 1]), "site-spare");
    paths[0].up = false;
    let table = Table::new("main", &paths);
    let judge = leads([198, 51, 100, 1].into());
    let none = decide(&table, &mut memory, &judge, &Ask::new(0)).expect_err("nothing leads there");
    assert_eq!(none.skipped[0].reason, No::Down);
    assert_eq!(none.skipped[1].reason, No::Elsewhere);
}

#[test]
fn equals_behind_a_route_that_always_fails_take_turns() {
    let paths = [
        path("first", [0, 0, 0, 0], 0, 1),
        path("left", [0, 0, 0, 0], 0, 5),
        path("right", [0, 0, 0, 0], 0, 5),
    ];
    let table = Table::new("main", &paths).strategies(&[Strategy::Priority, Strategy::RoundRobin]);
    let memory = RefCell::new(Memory::new());
    let taken: Vec<String> = (0..4)
        .map(|at| {
            let judge = leads([198, 51, 100, 1].into());
            attempt(&table, &memory, &judge, &Ask::new(at), |path| {
                if path.via == "first" {
                    Err(Failed::Next("no answer"))
                } else {
                    Ok(())
                }
            })
            .expect("one of the equals serves")
            .chosen
            .id
        })
        .collect();
    assert_eq!(taken, ["left", "right", "left", "right"]);
    assert_eq!(
        memory.borrow().last_used("main", "first"),
        Some(3),
        "it was tried"
    );
}
