use anyhow::Result;
use image::{GrayImage, Luma};
use qrcode::{Color, QrCode};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use uuid::Uuid;

pub const DEFAULT_PORT: u16 = 45454;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingPayload {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub enum ConnectEvent {
    Listening { ip: String, port: u16 },
    DeviceConnected { name: String, addr: String },
    Error(String),
}

pub fn build_pairing_payload(port: u16) -> Result<PairingPayload> {
    let ip = local_ip_address::local_ip()?.to_string();
    let name = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "Desktop".to_string());

    Ok(PairingPayload {
        id: Uuid::new_v4().to_string(),
        name,
        ip,
        port,
    })
}

pub fn generate_qr_png(payload: &PairingPayload) -> Result<Vec<u8>> {
    let data = serde_json::to_string(payload)?;
    let code = QrCode::new(data.as_bytes())?;

    let quiet = 4u32;
    let modules = code.width() as u32;
    let scale = (260 / (modules + quiet * 2)).max(1);
    let img_size = (modules + quiet * 2) * scale;

    let mut img = GrayImage::from_pixel(img_size, img_size, Luma([255u8]));
    for y in 0..modules {
        for x in 0..modules {
            if code[(x as usize, y as usize)] == Color::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        img.put_pixel(
                            (x + quiet) * scale + dx,
                            (y + quiet) * scale + dy,
                            Luma([0u8]),
                        );
                    }
                }
            }
        }
    }

    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    img.write_to(&mut cursor, image::ImageFormat::Png)?;
    Ok(bytes)
}

pub async fn start_pairing_server(port: u16, tx: mpsc::UnboundedSender<ConnectEvent>) {
    let addr = format!("0.0.0.0:{port}");
    let listener = match TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            let _ = tx.send(ConnectEvent::Error(format!("Failed to bind {addr}: {e}")));
            return;
        }
    };

    let ip = local_ip_address::local_ip()
        .map(|i| i.to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    let _ = tx.send(ConnectEvent::Listening { ip, port });

    loop {
        match listener.accept().await {
            Ok((socket, peer_addr)) => {
                let tx_inner = tx.clone();
                tokio::spawn(async move {
                    let (reader, mut writer) = socket.into_split();
                    let mut lines = BufReader::new(reader).lines();

                    // expect first line to be JSON or plain device name
                    let device_name = match lines.next_line().await {
                        Ok(Some(line)) if !line.trim().is_empty() => line.trim().to_string(),
                        _ => "Unknown Phone".to_string(),
                    };

                    let _ = writer.write_all(b"OK_PAIRED\n").await;
                    let _ = tx_inner.send(ConnectEvent::DeviceConnected {
                        name: device_name,
                        addr: peer_addr.to_string(),
                    });
                });
            }
            Err(e) => {
                let _ = tx.send(ConnectEvent::Error(format!("Accept error: {e}")));
            }
        }
    }
}