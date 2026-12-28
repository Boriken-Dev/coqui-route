//! Routing to a model: which account takes a request, by what it offers and what it has left.

use coqui_route::{Ask, Memory, Plain, Standing, Strategy, Table, Why, decide};

struct Account {
    models: &'static [&'static str],
    used: u16,
}

#[derive(Debug, PartialEq)]
enum No {
    NoSuchModel,
    UsedUp,
}

fn offers(model: &str) -> impl Fn(usize, &Plain<Account>) -> Result<Standing, No> {
    move |_, account| {
        let Account { models, used } = account.payload;
        let exact = models.contains(&model);
        if !exact && !models.contains(&"*") {
            Err(No::NoSuchModel)
        } else if used >= 1000 {
            Err(No::UsedUp)
        } else {
            Ok(Standing::new().used(used).closeness(u32::from(exact)))
        }
    }
}

#[test]
fn an_exact_offer_goes_first_then_the_one_with_the_most_left() {
    let mut accounts = [
        Plain::new(
            "anything",
            Account {
                models: &["*"],
                used: 0,
            },
        )
        .group("proxy"),
        Plain::new(
            "work",
            Account {
                models: &["large", "small"],
                used: 700,
            },
        )
        .group("maker"),
        Plain::new(
            "home",
            Account {
                models: &["large"],
                used: 200,
            },
        )
        .group("maker"),
    ];
    let strategies = [Strategy::Headroom];
    let mut memory = Memory::new();
    let mut ask = |accounts: &[Plain<Account>], model: &str, current| {
        let table = Table::new("coder", accounts).strategies(&strategies);
        let ask = Ask::new(0).current(current);
        decide(&table, &mut memory, &offers(model), &ask).expect("the proxy takes any")
    };
    assert_eq!(ask(&accounts, "large", None).id, "home");
    assert_eq!(ask(&accounts, "small", None).id, "work");
    assert_eq!(ask(&accounts, "other", None).id, "anything");
    assert_eq!(ask(&accounts, "large", Some("work")).why, Why::Kept);
    accounts[2].payload.used = 1000;
    let moved = ask(&accounts, "large", Some("home"));
    assert_eq!(
        (&*moved.id, moved.why, moved.same_group),
        ("work", Why::Exhausted, true)
    );
    assert_eq!(moved.skipped[0].reason, No::UsedUp);
}
