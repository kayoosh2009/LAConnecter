mod connect;
mod ui;

use ui::main::App;

fn main() -> iced::Result {
    tracing_subscriber::fmt::init();

    iced::application(App::title, App::update, App::view)
        .subscription(App::subscription)
        .window_size((520.0, 620.0))
        .run()
}