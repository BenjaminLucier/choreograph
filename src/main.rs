use std::io::Write;

fn main() -> std::io::Result<()> {
    writeln!(
        std::io::stdout(),
        "choreograph {}",
        env!("CARGO_PKG_VERSION")
    )
}
