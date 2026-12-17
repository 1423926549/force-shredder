#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 4 && args[1] == "--elevated-worker" {
        force_shredder_lib::run_elevated_worker_cli(&args[2], &args[3]);
        return;
    }
    force_shredder_lib::run();
}
