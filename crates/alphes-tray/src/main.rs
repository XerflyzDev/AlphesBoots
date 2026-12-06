#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn should_open_ui_from_args() -> bool {
    let mut background = false;
    let mut open_ui = false;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--background" | "-b" | "--tray" => background = true,
            "--open-ui" | "--ui" => open_ui = true,
            _ => {}
        }
    }

    // Default direct double-click opens the dashboard automatically unless
    // `--background` / `--tray` was explicitly requested (without `--open-ui`).
    open_ui || !background
}

fn main() {
    let code = alphes_tray::run_tray(should_open_ui_from_args());
    std::process::exit(code);
}
