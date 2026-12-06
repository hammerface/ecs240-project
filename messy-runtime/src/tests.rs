use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| arg.to_string()).collect()
}

static FIFO_OUT: Mutex<Vec<Value>> = Mutex::new(Vec::new());

fn fifo_sender(ctx: &ProcessContext) -> Result<(), Error> {
    for n in 1..=3 {
        ctx.send(1, n);
    }
    Ok(())
}

fn fifo_receiver(ctx: &ProcessContext) -> Result<(), Error> {
    for _ in 0..3 {
        let value = ctx.receive()?;
        FIFO_OUT.lock().unwrap().push(value);
    }
    Ok(())
}

#[test]
fn messages_arrive_in_order() {
    let result = run_with(&["A", "B"], &[fifo_sender, fifo_receiver], &[]);
    assert_eq!(result, Ok(()));
    assert_eq!(*FIFO_OUT.lock().unwrap(), vec![1, 2, 3]);
}

fn wait_forever(ctx: &ProcessContext) -> Result<(), Error> {
    ctx.receive().map(|_| ())
}

#[test]
fn deadlock_is_reported() {
    let result = run_with(&["A", "B"], &[wait_forever, wait_forever], &[]);
    assert_eq!(
        result,
        Err(Error::new("deadlock: every unfinished process is waiting"))
    );
}

fn finish_immediately(_: &ProcessContext) -> Result<(), Error> {
    Ok(())
}

fn panic_now(_: &ProcessContext) -> Result<(), Error> {
    panic!("boom");
}

#[test]
fn a_panic_stops_every_process() {
    let result = run_with(&["A", "B"], &[panic_now, wait_forever], &[]);
    assert_eq!(result, Err(Error::new("process panicked")));
}

const ROUNDS: Value = 2000;

fn ping(ctx: &ProcessContext) -> Result<(), Error> {
    for n in 0..ROUNDS {
        ctx.send(1, n);
        let reply = ctx.receive()?;
        assert_eq!(reply, n + 1);
    }
    Ok(())
}

fn pong(ctx: &ProcessContext) -> Result<(), Error> {
    for _ in 0..ROUNDS {
        let n = ctx.receive()?;
        ctx.send(0, n + 1);
    }
    Ok(())
}

#[test]
fn ping_pong_never_hangs_or_reports_a_false_deadlock() {
    for _ in 0..20 {
        assert_eq!(run_with(&["Ping", "Pong"], &[ping, pong], &[]), Ok(()));
    }
}

static INPUT_OUT: Mutex<Vec<Option<Value>>> = Mutex::new(Vec::new());

fn read_input(ctx: &ProcessContext) -> Result<(), Error> {
    INPUT_OUT.lock().unwrap().push(ctx.input("x"));
    Ok(())
}

#[test]
fn inputs_reach_the_right_processes() {
    let result = run_with(
        &["A", "B"],
        &[read_input, read_input],
        &args(&["-i", "x=1", "--input", "B.x=2"]),
    );
    assert_eq!(result, Ok(()));
    let mut seen = INPUT_OUT.lock().unwrap().clone();
    seen.sort();
    assert_eq!(seen, vec![Some(1), Some(2)]);
}

#[test]
fn bad_inputs_are_rejected() {
    let run = |list: &[&str]| run_with(&["A"], &[finish_immediately], &args(list));
    assert_eq!(
        run(&["-i", "x=y"]),
        Err(Error::new("`y` is not an integer"))
    );
    assert_eq!(
        run(&["-i", "x"]),
        Err(Error::new("expected NAME=VALUE or PROCESS.NAME=VALUE"))
    );
    assert_eq!(
        run(&["-i", "C.x=1"]),
        Err(Error::new("input for unknown process `C`"))
    );
    assert_eq!(run(&["-i"]), Err(Error::new("`-i` needs a value")));
    assert_eq!(
        run(&["oops"]),
        Err(Error::new("unexpected argument `oops`"))
    );
}
