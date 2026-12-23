mod connect;
mod ui;

use ui::main::App;

fn main() -> iced::Result {
    tracing_subscriber::fmt::init();

    iced::application(App::title, App::update, App::view)
        .subscription(App::subscription)
        .theme(App::theme)
        .window_size((640.0, 520.0))
        .run()
}