// Generates the parser: LALRPOP turns src/grammar.lalrpop into grammar.rs
// in Cargo's build folder, which src/lib.rs includes via `lalrpop_mod!`.
fn main() {
    lalrpop::process_src().unwrap();
}
