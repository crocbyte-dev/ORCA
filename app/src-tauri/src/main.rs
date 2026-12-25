// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Claude Code runs this before it reads a message in a chat followed on the phone (phonelock.rs)
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--phone-check") {
        std::process::exit(yeacrew_lib::phone_check(&args[1..]));
    }
    yeacrew_lib::run()
}
