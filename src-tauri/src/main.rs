// Не показывать консоль в релизной сборке под Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    sunday_padel_lib::run()
}
