use iced::widget::{button, column, container, image, row, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Subscription, Task, Theme};
use tokio::sync::mpsc;

use crate::connect::{
    build_pairing_payload, generate_qr_png, start_pairing_server, ConnectEvent, PairingPayload,
    DEFAULT_PORT,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActiveView {
    Home,
    ConnectQr,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Message {
    RefreshQr,
    ToggleQr,
    ToggleSettings,
    ServerEvent(ConnectEvent),
}

pub struct App {
    active_view: ActiveView,
    payload: Option<PairingPayload>,
    qr_handle: Option<image::Handle>,
    connect_icon: image::Handle,
    setting_icon: image::Handle,
    status: String,
    connected_devices: Vec<String>,
    error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        let mut app = Self {
            active_view: ActiveView::Home,
            payload: None,
            qr_handle: None,
            connect_icon: image::Handle::from_path("assets/icons/connect.png"),
            setting_icon: image::Handle::from_path("assets/icons/setting.png"),
            status: "Online".to_string(),
            connected_devices: Vec::new(),
            error: None,
        };
        app.regenerate_qr();
        app
    }
}

impl App {
    pub fn title(&self) -> String {
        "LAC - Online".to_string()
    }

    pub fn theme(&self) -> Theme {
        Theme::Dark
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RefreshQr => {
                self.regenerate_qr();
            }
            Message::ToggleQr => {
                self.active_view = if self.active_view == ActiveView::ConnectQr {
                    ActiveView::Home
                } else {
                    ActiveView::ConnectQr
                };
            }
            Message::ToggleSettings => {
                self.active_view = if self.active_view == ActiveView::Settings {
                    ActiveView::Home
                } else {
                    ActiveView::Settings
                };
            }
            Message::ServerEvent(event) => match event {
                ConnectEvent::Listening { ip, port } => {
                    self.status = format!("Waiting on {ip}:{port}");
                    self.error = None;
                }
                ConnectEvent::DeviceConnected { name, addr } => {
                    self.status = format!("Connected: {name}");
                    self.connected_devices.push(format!("{name} ({addr})"));
                }
                ConnectEvent::Error(err) => {
                    self.error = Some(err);
                }
            },
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::run(|| {
            iced::stream::channel(32, |mut output| async move {
                let (tx, mut rx) = mpsc::unbounded_channel();

                tokio::spawn(async move {
                    start_pairing_server(DEFAULT_PORT, tx).await;
                });

                while let Some(event) = rx.recv().await {
                    let _ = output.try_send(Message::ServerEvent(event));
                }
            })
        })
    }

    pub fn view(&self) -> Element<'_, Message> {
        let icon_btn_style = |_: &Theme, status: button::Status| {
            let bg = match status {
                button::Status::Hovered => Color::from_rgb(0.16, 0.16, 0.16),
                button::Status::Pressed => Color::from_rgb(0.22, 0.22, 0.22),
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                text_color: Color::WHITE,
                ..Default::default()
            }
        };

        let connect_btn = button(image(self.connect_icon.clone()).width(22).height(22))
            .on_press(Message::ToggleQr)
            .padding(8)
            .style(icon_btn_style);

        let setting_btn = button(image(self.setting_icon.clone()).width(22).height(22))
            .on_press(Message::ToggleSettings)
            .padding(8)
            .style(icon_btn_style);

        let top_bar = container(
            row![
                text("LAC - Online")
                    .size(20)
                    .color(Color::from_rgb(0.92, 0.92, 0.92)),
                Space::with_width(Length::Fill),
                connect_btn,
                setting_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([12, 16])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.05, 0.05, 0.05))),
            border: Border {
                color: Color::from_rgb(0.14, 0.14, 0.14),
                width: 1.0,
                ..Default::default()
            },
            ..Default::default()
        });

        let body: Element<'_, Message> = match self.active_view {
            ActiveView::Home => {
                let devices_list = self
                    .connected_devices
                    .iter()
                    .fold(column![].spacing(8), |col, d| {
                        col.push(text(format!("• {d}")).size(15))
                    });

                let mut home = column![text(&self.status)
                    .size(14)
                    .color(Color::from_rgb(0.65, 0.65, 0.65))]
                .spacing(12)
                .align_x(Alignment::Center);

                if !self.connected_devices.is_empty() {
                    home = home
                        .push(Space::with_height(10))
                        .push(text("Connected Devices").size(18))
                        .push(devices_list);
                }

                if let Some(err) = &self.error {
                    home = home.push(
                        text(format!("Error: {err}"))
                            .size(13)
                            .color(Color::from_rgb(1.0, 0.4, 0.4)),
                    );
                }

                home.into()
            }
            ActiveView::ConnectQr => {
                let qr_block: Element<'_, Message> = if let Some(handle) = &self.qr_handle {
                    container(image(handle.clone()).width(260).height(260))
                        .padding(10)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::WHITE)),
                            border: Border {
                                radius: 12.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .into()
                } else {
                    text("No QR code generated").size(14).into()
                };

                let info_text = if let Some(p) = &self.payload {
                    format!("{}  |  {}:{}", p.name, p.ip, p.port)
                } else {
                    "Local IP unavailable".to_string()
                };

                column![
                    text("Scan QR with phone").size(18),
                    qr_block,
                    text(info_text)
                        .size(13)
                        .color(Color::from_rgb(0.65, 0.65, 0.65)),
                    button("Refresh QR").on_press(Message::RefreshQr),
                ]
                .spacing(14)
                .align_x(Alignment::Center)
                .into()
            }
            ActiveView::Settings => column![
                text("Settings").size(20),
                text("Coming soon...")
                    .size(14)
                    .color(Color::from_rgb(0.6, 0.6, 0.6)),
            ]
            .spacing(10)
            .align_x(Alignment::Center)
            .into(),
        };

        let content = column![
            top_bar,
            container(body)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .padding(24),
        ];

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::BLACK)),
                ..Default::default()
            })
            .into()
    }

    fn regenerate_qr(&mut self) {
        match build_pairing_payload(DEFAULT_PORT) {
            Ok(payload) => match generate_qr_png(&payload) {
                Ok(png_bytes) => {
                    self.qr_handle = Some(image::Handle::from_bytes(png_bytes));
                    self.payload = Some(payload);
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(format!("QR error: {e}"));
                }
            },
            Err(e) => {
                self.error = Some(format!("Network error: {e}"));
            }
        }
    }
}