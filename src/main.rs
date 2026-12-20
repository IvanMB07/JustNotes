#![windows_subsystem = "windows"]

fn main() {
    let initial_file = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    if let Err(error) = justnotes::window::run(initial_file) {
        justnotes::window::show_error_dialog(&error);
    }
}
