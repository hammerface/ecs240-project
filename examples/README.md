# Example Messy programs

These example programs were generated with AI assistance.

Run one with the interpreter, or just parse and check it:

```
cargo run -q -- run examples/ping_pong.messy
cargo run -q -- check examples/ping_pong.messy
```

Each file starts with a comment explaining what it shows. The expected
behavior below is written as values printed per process, since the exact
output format of `print` isn't decided yet.

| Program | Shows | Expected behavior |
|---|---|---|
| `proposal.messy` | The example from Section 3 of the proposal | With `-i input=5`, B prints 5 |
| `precedence.messy` | Operator precedence and associativity | A prints 7, -4, 9, 10 |
| `branches.messy` | `if`/`else` nested in a loop | A prints 0, 1, 100 |
| `comments.messy` | `//` comments in every position | A prints 3 |
| `ping_pong.messy` | Two processes passing a counter back and forth | Ping prints 1, 2, 3 |
| `deadlock.messy` | The simplest deadlock | Deadlock: A and B both wait to receive |
| `dining_deadlock.messy` | Dining philosophers, naive version | Deadlock under round-robin: all six processes wait |
| `dining_ordered.messy` | Dining philosophers, fixed by resource ordering | Each philosopher prints 1, 2 (round-robin order: P2, P1, P3, P2, P1, P3) |
| `producer_consumer_unbounded.messy` | Producer–consumer with no flow control | Consumer prints 1 to 10; its mailbox grows up to about 8 messages |
| `producer_consumer_bounded.messy` | Producer–consumer with credit-based flow control | Consumer prints 1 to 10; its mailbox never holds more than 3 |

Programs whose output depends on scheduling: `dining_ordered` (the order of
meals, not their count) and the mailbox sizes in the producer–consumer pair.
Everything else prints the same values under any scheduler, so those are the
ones to use for comparing interpreted and compiled output.

## `errors/`

Programs that should be rejected before anything runs:

| Program | Expected error |
|---|---|
| `errors/syntax_error.messy` | ``unexpected `)`, expected a number, a name or `(` `` |
| `errors/unknown_process.messy` | ``send to unknown process `C` `` |
