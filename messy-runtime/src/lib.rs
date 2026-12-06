use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

pub type Value = i64;

pub type ProcessFn = fn(&ProcessContext) -> Result<(), Error>;

/// A run-time error, shown as `error: <message>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Error {
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

/// The shared program state: process mailboxes, sleep status, any errors.
struct RuntimeState {
    mailboxes: Vec<VecDeque<Value>>,
    waiting: Vec<bool>,
    blocked: usize,
    finished: usize,
    abort: Option<Error>,
}

impl RuntimeState {
    /// Set the program state as failed with given `error` (if not already failed).
    fn fail(&mut self, error: Error) {
        if self.abort.is_none() {
            self.abort = Some(error);
        }
    }

    /// Deadlock if all unfinished processes are sleeping (and at least one sleeping).
    fn check_deadlock(&mut self) {
        if self.blocked > 0 && self.blocked + self.finished == self.mailboxes.len() {
            self.fail(Error::new("deadlock: every unfinished process is waiting"));
        }
    }
}

/// The lock around `RuntimeState`, and the signal used to wake sleeping processes.
struct SharedRuntime {
    state: Mutex<RuntimeState>,
    wakeup: Condvar,
}

impl SharedRuntime {
    fn new(processes: usize) -> Self {
        SharedRuntime {
            state: Mutex::new(RuntimeState {
                mailboxes: vec![VecDeque::new(); processes],
                waiting: vec![false; processes],
                blocked: 0,
                finished: 0,
                abort: None,
            }),
            wakeup: Condvar::new(),
        }
    }

    /// Helper function for taking the lock.
    fn lock(&self) -> MutexGuard<'_, RuntimeState> {
        // if another thread holding the lock panicked, continue
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Thread finishes, record status, check deadlock, wake all threads.
    fn finish(&self, result: Result<(), Error>) {
        let mut state: MutexGuard<'_, RuntimeState> = self.lock();
        state.finished += 1;
        if let Err(error) = result {
            state.fail(error);
        }
        state.check_deadlock();
        self.wakeup.notify_all();
    }
}

/// A process's handle on the runtime: id, shared state, its inputs.
pub struct ProcessContext {
    id: usize,
    shared: Arc<SharedRuntime>,
    inputs: HashMap<String, Value>,
}

impl ProcessContext {
    /// Put a `Value` in `to` process's mailbox.
    pub fn send(&self, to: usize, value: Value) {
        let mut state: MutexGuard<'_, RuntimeState> = self.shared.lock();
        state.mailboxes[to].push_back(value);
        // if to is sleeping, mark it as awake, wake all threads
        if state.waiting[to] {
            state.waiting[to] = false;
            state.blocked -= 1;
            self.shared.wakeup.notify_all();
        }
    }

    /// Sleep until error is found or something in the mailbox.
    pub fn receive(&self) -> Result<Value, Error> {
        let mut state: MutexGuard<'_, RuntimeState> = self.shared.lock();
        loop {
            // program failed
            if let Some(error) = &state.abort {
                return Err(error.clone());
            }
            // entry found in mailbox
            if let Some(value) = state.mailboxes[self.id].pop_front() {
                return Ok(value);
            }
            // mark thread as asleep
            if !state.waiting[self.id] {
                state.waiting[self.id] = true;
                state.blocked += 1;
                // check if deadlock now -> if so, fail program, wake all
                state.check_deadlock();
                if state.abort.is_some() {
                    self.shared.wakeup.notify_all();
                    continue;
                }
            }
            // release lock, set thread to sleep
            state = self
                .shared
                .wakeup
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn input(&self, name: &str) -> Option<Value> {
        self.inputs.get(name).copied()
    }
}

// Arithmetic helper functions to check overflow

pub fn add(a: Value, b: Value) -> Result<Value, Error> {
    a.checked_add(b).ok_or_else(overflow)
}

pub fn sub(a: Value, b: Value) -> Result<Value, Error> {
    a.checked_sub(b).ok_or_else(overflow)
}

pub fn mul(a: Value, b: Value) -> Result<Value, Error> {
    a.checked_mul(b).ok_or_else(overflow)
}

/// Return variable's value, or error if it was never set.
pub fn var(value: Option<Value>, name: &str) -> Result<Value, Error> {
    value.ok_or_else(|| Error::new(format!("unbound variable `{name}`")))
}

fn overflow() -> Error {
    Error::new("integer overflow")
}

/// Main entry point for runtime environmnt.
pub fn run(process_names: &[&str], process_bodies: &[ProcessFn]) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run_with(process_names, process_bodies, &args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_with(
    process_names: &[&str],
    process_bodies: &[ProcessFn],
    args: &[String],
) -> Result<(), Error> {
    assert_eq!(process_names.len(), process_bodies.len());
    let tables: Vec<HashMap<String, i64>> = assign_inputs(process_names, parse_args(args)?)?;

    let shared: Arc<SharedRuntime> = Arc::new(SharedRuntime::new(process_names.len()));
    let thread_handles: Vec<_> = process_bodies
        .iter()
        .copied()
        .zip(tables)
        .enumerate()
        .map(|(id, (body, inputs))| {
            // build process context and start the thread
            let ctx: ProcessContext = ProcessContext {
                id,
                shared: Arc::clone(&shared),
                inputs,
            };
            thread::spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| body(&ctx)))
                    .unwrap_or_else(|_| Err(Error::new("process panicked")));
                ctx.shared.finish(result);
            })
        })
        .collect();
    
    // wait for all threads to finish
    for thread_handle in thread_handles {
        let _ = thread_handle.join();
    }

    // lock the sahred state and report any (first) error
    match shared.lock().abort.take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

// One parsed `-i` argument; `process` is None when it applies to every process.
struct Input {
    process: Option<String>,
    var_name: String,
    value: Value,
}

/// Return list of `Input` from CLI args, or `Error`.
fn parse_args(args: &[String]) -> Result<Vec<Input>, Error> {
    let mut inputs: Vec<Input> = Vec::new();
    let mut args: std::slice::Iter<'_, String> = args.iter();
    while let Some(arg) = args.next() {
        // first arg in pair should be input flag 
        if arg != "-i" && arg != "--input" {
            return Err(Error::new(format!("unexpected argument `{arg}`")));
        }
        // check that another value arg exists
        let value: &String = args
            .next()
            .ok_or_else(|| Error::new(format!("`{arg}` needs a value")))?;
        inputs.push(parse_input(value)?); // add if not an error
    }
    Ok(inputs)
}

/// Extract the variable name, value, process (if given) from a string.
fn parse_input(arg: &str) -> Result<Input, Error> {
    let bad_format_error = || Error::new("expected NAME=VALUE or PROCESS.NAME=VALUE");
    let (target, value) = arg.split_once('=').ok_or_else(bad_format_error)?;
    let value: Value = value
        .parse()
        .map_err(|_| Error::new(format!("`{value}` is not an integer")))?;
    let (process, var_name) = match target.split_once('.') {
        // process is given (PROCESS.NAME)
        Some((process, var_name)) => (Some(process.to_string()), var_name.to_string()),
        // no process given (NAME)
        None => (None, target.to_string()),
    };
    // error if either process name or var name is empty string
    if var_name.is_empty() || process.as_deref() == Some("") {
        return Err(bad_format_error());
    }
    Ok(Input {
        process,
        var_name,
        value,
    })
}

/// Assign given inputs to the corresponding processes.
fn assign_inputs(process_names: &[&str], inputs: Vec<Input>) -> Result<Vec<HashMap<String, Value>>, Error> {
    let mut tables: Vec<HashMap<String, i64>> = vec![HashMap::new(); process_names.len()];
    for input in inputs {
        match &input.process {
            // process given -> find its index in list of process_names (if exists)
            Some(process) => {
                let id: usize = process_names
                    .iter()
                    .position(|process_name| *process_name == process.as_str())
                    .ok_or_else(|| Error::new(format!("input for unknown process `{process}`")))?;
                tables[id].insert(input.var_name, input.value);
            }
            // no process given -> add var=value for all processes
            None => {
                for table in &mut tables {
                    table.insert(input.var_name.clone(), input.value);
                }
            }
        }
    }
    Ok(tables)
}

#[cfg(test)]
mod tests;
