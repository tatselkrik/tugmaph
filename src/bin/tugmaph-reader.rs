// Keep the native PDF and imaging runtime in a console process that
// does not link the desktop windowing and graphics stack.
fn main() {
    tugmaph::parser::run_worker();
}
