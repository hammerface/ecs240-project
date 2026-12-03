
use crate::ast::{BinOp, CmpOp, Cond, Expr, Literal, Program, Span, Stmt, StmtKind};
use crate::diagnostic::Diagnostic;
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheduler {
    RoundRobin,
    Random { seed: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub process: Option<String>,
    pub name: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunConfig {
    pub scheduler: Scheduler,
    pub inputs: Vec<Input>,
    pub max_steps: usize,
}

struct State<'a> {
    vars: HashMap<String, i64>,
    mailbox: VecDeque<i64>,
    pending: Vec<&'a Stmt>,
}

impl State<'_> {
    fn ready(&self) -> bool {
        match self.pending.last() {
            None => false,
            Some(stmt) => !matches!(stmt.kind, StmtKind::Receive { .. }) || !self.mailbox.is_empty(),
        }
    }

    fn eval(&self, expr: &Expr, span: Span) -> Result<i64, Diagnostic> {
        match expr {
            Expr::Lit(Literal::Int(n)) => Ok(*n),
            Expr::Var(name) => self.vars.get(name).copied().ok_or_else(|| {
                Diagnostic::new(format!("unbound variable `{name}`"), span)
            }),
            Expr::Binary { op, lhs, rhs } => {
                let left = self.eval(lhs, span)?;
                let right = self.eval(rhs, span)?;
                match op {
                    BinOp::Add => left.checked_add(right),
                    BinOp::Sub => left.checked_sub(right),
                    BinOp::Mul => left.checked_mul(right),
                }
                .ok_or_else(|| Diagnostic::new("integer overflow", span))
            }
        }
    }

    fn test(&self, cond: &Cond, span: Span) -> Result<bool, Diagnostic> {
        let left = self.eval(&cond.lhs, span)?;
        let right = self.eval(&cond.rhs, span)?;
        Ok(match cond.op {
            CmpOp::Lt => left < right,
            CmpOp::Eq => left == right,
            CmpOp::Ne => left != right,
        })
    }
}

fn next_random(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

pub fn run(program: &Program, config: &RunConfig) -> Result<(), Diagnostic> {
    let mut ids = HashMap::new();
    let mut states = Vec::new();
    for (id, process) in program.processes.iter().enumerate() {
        ids.insert(process.name.as_str(), id);
        states.push(State {
            vars: HashMap::new(),
            mailbox: VecDeque::new(),
            pending: process.body.iter().rev().collect(),
        });
    }

    for input in &config.inputs {
        if let Some(name) = &input.process {
            let id = ids.get(name.as_str()).ok_or_else(|| {
                Diagnostic::without_span(format!("input for unknown process `{name}`"))
            })?;
            states[*id].vars.insert(input.name.clone(), input.value);
        } else {
            for state in &mut states {
                state.vars.insert(input.name.clone(), input.value);
            }
        }
    }

    let mut scheduler = config.scheduler;
    let mut cursor = 0;
    let mut steps = 0;
    let mut ready = Vec::new();
    loop {
        let id = match &mut scheduler {
            Scheduler::RoundRobin => (cursor..states.len())
                .chain(0..cursor)
                .find(|&i| states[i].ready()),
            Scheduler::Random { seed } => {
                ready.clear();
                ready.extend((0..states.len()).filter(|&i| states[i].ready()));
                if ready.is_empty() {
                    None
                } else {
                    let index = next_random(seed) % ready.len() as u64;
                    Some(ready[index as usize])
                }
            }
        };

        let Some(id) = id else {
            if states.iter().all(|s| s.pending.is_empty()) {
                return Ok(());
            }
            return Err(Diagnostic::without_span("deadlock: every unfinished process is waiting"));
        };

        let stmt = states[id].pending.pop().unwrap();
        if steps == config.max_steps {
            return Err(Diagnostic::new("maximum step count reached", stmt.span));
        }
        steps += 1;
        cursor = (id + 1) % states.len();

        match &stmt.kind {
            StmtKind::Let { var, value } => {
                let n = states[id].eval(value, stmt.span)?;
                states[id].vars.insert(var.clone(), n);
            }
            StmtKind::Send { to, value } => {
                let n = states[id].eval(value, stmt.span)?;
                let receiver = ids[to.as_str()];
                states[receiver].mailbox.push_back(n);
            }
            StmtKind::Receive { var } => {
                let n = states[id].mailbox.pop_front().unwrap();
                states[id].vars.insert(var.clone(), n);
            }
            StmtKind::Print(expr) => println!("{}", states[id].eval(expr, stmt.span)?),
            StmtKind::While { cond, body } => {
                if states[id].test(cond, stmt.span)? {
                    states[id].pending.push(stmt);
                    states[id].pending.extend(body.iter().rev());
                }
            }
            StmtKind::If { cond, then_branch, else_branch } => {
                if states[id].test(cond, stmt.span)? {
                    states[id].pending.extend(then_branch.iter().rev());
                } else if let Some(branch) = else_branch {
                    states[id].pending.extend(branch.iter().rev());
                }
            }
        }
    }
}



