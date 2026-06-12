//! Verdikt CLI entry point — a thin wrapper over [`verdikt::run`].

fn main() {
    let code = match verdikt::run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            2
        }
    };
    std::process::exit(code);
}
