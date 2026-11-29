// Desktop entry point (for development only); Android starts the library.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    breeze_mobile_lib::run()
}
