use iced::widget::{button, column, container, image, row, text, Space};
use iced::{Alignment, Element, Length, Subscription, Task};
use tokio::sync::mpsc;

use crate::connect::{
    build_pairing_payload, generate_qr_png, start_pairing_server, ConnectEvent, PairingPayload,
    DEFAULT_PORT,
};

#[derive(Debug, Clone)]
pub enum Message {
    RefreshQr,
    ServerEvent(ConnectEvent),
}

pub struct App {
    payload: Option<PairingPayload>,
    qr_handle: Option<image::Handle>,
    status: String,
    connected_devices: Vec<String>,
    error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        let mut app = Self {
            payload: None,
            qr_handle: None,
            status: "Starting server...".to_string(),
            connected_devices: Vec::new(),
            error: None,
        };
        app.regenerate_qr();
        app
    }
}

impl App {
    pub fn title(&self) -> String {
        "HyperConnect".to_string()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RefreshQr => {
                self.regenerate_qr();
            }
            Message::ServerEvent(event) => match event {
                ConnectEvent::Listening { ip, port } => {
                    self.status = format!("Waiting for phone on {ip}:{port}");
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

    pub fn view(&self) -> Element<Message> {
        let header = text("HyperConnect").size(30);
        let status = text(&self.status).size(15);

        let qr_block: Element<Message> = if let Some(handle) = &self.qr_handle {
            container(image(handle.clone()).width(260).height(260))
                .padding(12)
                .into()
        } else {
            text("No QR code generated").size(14).into()
        };

        let info_text = if let Some(p) = &self.payload {
            format!("PC: {}  |  {}:{}", p.name, p.ip, p.port)
        } else {
            "Local IP unavailable".to_string()
        };

        let devices_list = self
            .connected_devices
            .iter()
            .fold(column![].spacing(6), |col, d| {
                col.push(text(format!("• {d}")).size(14))
            });

        let mut content = column![
            header,
            status,
            Space::with_height(10),
            qr_block,
            text(info_text).size(13),
            row![button("Refresh QR").on_press(Message::RefreshQr)].spacing(10),
        ]
        .spacing(12)
        .align_x(Alignment::Center);

        if let Some(err) = &self.error {
            content = content.push(text(format!("Error: {err}")).size(13));
        }

        if !self.connected_devices.is_empty() {
            content = content
                .push(Space::with_height(10))
                .push(text("Paired Devices").size(18))
                .push(devices_list);
        }

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(24)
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