use piffo_pos::{Command, Command::*, Register};
use piffo_ru::Demo;
fn run(s: &mut Register, c: Command) {
    s.execute(&Demo, s.revision, 1, c).unwrap()
}
fn open() -> Register {
    let mut s = Register::default();
    run(&mut s, Start);
    run(
        &mut s,
        Product {
            name: "Чай".into(),
            price: 20000,
        },
    );
    run(&mut s, Add { item: 0 });
    s
}
#[test]
fn split_and_close() {
    let mut s = open();
    run(
        &mut s,
        Prepare {
            prepay: true,
            cash: 5000,
            card: 0,
        },
    );
    assert!(s.execute(&Demo, s.revision, 1, Confirm).is_err());
    assert!(s.execute(&Demo, s.revision, 1, Add { item: 0 }).is_err());
    run(&mut s, Issue);
    let revision = s.revision;
    run(&mut s, Confirm);
    assert!(s.execute(&Demo, revision, 1, Confirm).is_err());
    assert!(s.execute(&Demo, s.revision, 1, End).is_err());
    run(
        &mut s,
        Prepare {
            prepay: false,
            cash: 3000,
            card: 12000,
        },
    );
    run(&mut s, Issue);
    run(&mut s, Confirm);
    assert_eq!(s.history[1].1.credit, 5000);
    assert_eq!(
        s.history.iter().map(|(_, r)| r.cash + r.card).sum::<u64>(),
        20000
    );
    assert!(s.orders.is_empty());
    run(&mut s, End);
}
#[test]
fn fully_prepaid() {
    let mut s = open();
    run(
        &mut s,
        Prepare {
            prepay: true,
            cash: 0,
            card: 20000,
        },
    );
    run(&mut s, Issue);
    run(&mut s, Confirm);
    assert_eq!(s.history[0].1.kind, "full_prepayment");
    run(
        &mut s,
        Prepare {
            prepay: false,
            cash: 0,
            card: 0,
        },
    );
    run(&mut s, Issue);
    run(&mut s, Confirm);
    assert_eq!(s.history[1].1.credit, 20000);
}
#[test]
fn reject_invalid_amounts() {
    let mut s = open();
    for (prepay, cash, card) in [
        (true, 0, 0),
        (true, 20001, 0),
        (false, 19999, 0),
        (false, u64::MAX, 1),
    ] {
        assert!(
            s.execute(&Demo, s.revision, 1, Prepare { prepay, cash, card })
                .is_err()
        )
    }
    assert_eq!(s.orders[&1].prepaid, 0);
    assert!(s.orders[&1].pending.is_none());
}
