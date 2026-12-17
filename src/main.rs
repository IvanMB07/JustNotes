#![windows_subsystem = "windows"]

fn main() {
    if let Err(error) = justnotes::window::run() {
        justnotes::window::show_error_dialog(&error);
    }
}
