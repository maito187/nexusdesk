//! Authenticated, encrypted LAN transport. No public discovery or plaintext fallback.
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const MAX_MESSAGE: usize = 8 * 1024 * 1024;
const CHUNK: usize = 48_000;
const NOISE_PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";
const NOISE_TAG_LEN: usize = 16;
const MAX_HANDSHAKE_RECORD: usize = 1024;
const MAX_FILENAME_LEN: usize = 120;
const PAIRING_KEY_BYTES: usize = 16;
const FRAME_HEADER_LEN: usize = 4;
const BINARY_IMAGE_TAG: u8 = 0x01;
const IMAGE_META_LEN: usize = 9;

/// Session-level capabilities explicitly granted by the host user.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Permissions {
    pub screen: bool,
    pub keyboard: bool,
    pub mouse: bool,
    pub files: bool,
    pub clipboard: bool,
}

/// Wire protocol messages exchanged over an authenticated Noise [`Channel`].
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Message {
    Hello {
        name: String,
    },
    Accepted(Permissions),
    Denied,
    Frame,
    Image {
        jpeg: Vec<u8>,
        width: u32,
        height: u32,
    },
    Pointer {
        x: f64,
        y: f64,
        button: Option<u8>,
        down: bool,
        wheel: i32,
    },
    Key {
        vk: u16,
        down: bool,
    },
    ClipboardGet,
    ClipboardSet(String),
    Text(String),
    PutFile {
        name: String,
        bytes: Vec<u8>,
        sha256: String,
    },
    ListFiles,
    Files(Vec<String>),
    GetFile(String),
    File {
        name: String,
        bytes: Vec<u8>,
        sha256: String,
    },
    Bye,
    Ping,
    Ok,
    Error(String),
}

/// Derives a 256-bit Noise pre-shared key from a 32-character hexadecimal pairing code.
pub fn pairing_key(code: &str) -> Result<[u8; 32]> {
    let raw = hex::decode(code.trim().replace([' ', '-'], ""))?;
    ensure!(
        raw.len() == PAIRING_KEY_BYTES,
        "El código debe contener 32 caracteres hexadecimales"
    );
    Ok(Sha256::digest(raw).into())
}

/// Returns `true` only for safe single-segment Windows filenames without reserved device names.
pub fn safe_name(name: &str) -> bool {
    if name.is_empty()
        || name.len() > MAX_FILENAME_LEN
        || name.starts_with('.')
        || name.ends_with([' ', '.'])
    {
        return false;
    }
    if name
        .chars()
        .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    ![
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ]
    .contains(&stem.as_str())
}

/// Encrypted, length-framed Noise transport over a TCP stream.
pub struct Channel {
    socket: TcpStream,
    noise: snow::TransportState,
}

impl Channel {
    /// Performs the Noise `NNpsk0` handshake using the shared pairing key.
    pub async fn handshake(mut socket: TcpStream, key: &[u8; 32], initiator: bool) -> Result<Self> {
        socket.set_nodelay(true)?;
        let builder = snow::Builder::new(NOISE_PATTERN.parse()?).psk(0, key);
        let mut noise = if initiator {
            builder.build_initiator()?
        } else {
            builder.build_responder()?
        };
        let mut buf = vec![0u8; 65535];
        if initiator {
            let n = noise.write_message(&[], &mut buf)?;
            socket.write_u16(n as u16).await?;
            socket.write_all(&buf[..n]).await?;
        }
        let n = socket.read_u16().await? as usize;
        ensure!(n > 0 && n <= MAX_HANDSHAKE_RECORD, "Handshake inválido");
        socket.read_exact(&mut buf[..n]).await?;
        noise.read_message(&buf[..n], &mut [0u8; MAX_HANDSHAKE_RECORD])?;
        if !initiator {
            let n = noise.write_message(&[], &mut buf)?;
            socket.write_u16(n as u16).await?;
            socket.write_all(&buf[..n]).await?;
        }
        Ok(Self {
            socket,
            noise: noise.into_transport_mode()?,
        })
    }

    /// Serializes, frames, and encrypts one [`Message`] across Noise transport records.
    pub async fn send(&mut self, message: &Message) -> Result<()> {
        let payload = match message {
            Message::Image {
                jpeg,
                width,
                height,
            } => {
                let logical_len = IMAGE_META_LEN + jpeg.len();
                ensure!(logical_len <= MAX_MESSAGE, "Mensaje demasiado grande");
                let mut out = Vec::with_capacity(FRAME_HEADER_LEN + logical_len);
                out.extend_from_slice(&(logical_len as u32).to_be_bytes());
                out.push(BINARY_IMAGE_TAG);
                out.extend_from_slice(&width.to_be_bytes());
                out.extend_from_slice(&height.to_be_bytes());
                out.extend_from_slice(jpeg);
                out
            }
            _ => {
                let json = serde_json::to_vec(message)?;
                ensure!(json.len() <= MAX_MESSAGE, "Mensaje demasiado grande");
                let mut out = Vec::with_capacity(FRAME_HEADER_LEN + json.len());
                out.extend_from_slice(&(json.len() as u32).to_be_bytes());
                out.extend_from_slice(&json);
                out
            }
        };

        let mut encrypted = vec![0; 65535];
        for chunk in payload.chunks(CHUNK) {
            let n = self.noise.write_message(chunk, &mut encrypted)?;
            self.socket.write_u16(n as u16).await?;
            self.socket.write_all(&encrypted[..n]).await?;
        }
        Ok(())
    }

    /// Decrypts and reassembles one [`Message`] from incoming Noise records.
    pub async fn recv(&mut self) -> Result<Message> {
        let mut bytes = Vec::new();
        let mut expected = None;
        let mut encrypted = vec![0; 65535];
        let mut plain = vec![0; 65535];
        loop {
            let n = self.socket.read_u16().await? as usize;
            ensure!(
                (NOISE_TAG_LEN..=CHUNK + NOISE_TAG_LEN).contains(&n),
                "Registro inválido"
            );
            self.socket.read_exact(&mut encrypted[..n]).await?;
            let len = self.noise.read_message(&encrypted[..n], &mut plain)?;
            ensure!(len > 0, "Registro vacío");
            if expected.is_none() {
                ensure!(len >= FRAME_HEADER_LEN, "Cabecera incompleta");
                let total = u32::from_be_bytes(plain[..FRAME_HEADER_LEN].try_into()?) as usize;
                ensure!(total <= MAX_MESSAGE && total > 0, "Longitud inválida");
                expected = Some(total);
                bytes.reserve(total);
                bytes.extend_from_slice(&plain[FRAME_HEADER_LEN..len]);
            } else {
                bytes.extend_from_slice(&plain[..len]);
            }
            let total = expected.unwrap();
            if bytes.len() > total {
                bail!("Longitud inconsistente");
            }
            if bytes.len() == total {
                if bytes.first() == Some(&BINARY_IMAGE_TAG) {
                    ensure!(bytes.len() >= IMAGE_META_LEN, "Imagen binaria incompleta");
                    let width = u32::from_be_bytes(bytes[1..5].try_into()?);
                    let height = u32::from_be_bytes(bytes[5..9].try_into()?);
                    return Ok(Message::Image {
                        jpeg: bytes[IMAGE_META_LEN..].to_vec(),
                        width,
                        height,
                    });
                }
                return Ok(serde_json::from_slice(&bytes)?);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filenames_cannot_escape_inbox() {
        for n in [
            "../a", "C:\\file", "x:y", "CON.txt", "LPT1", "a.", "", ".hidden", "a/b", "x\n",
        ] {
            assert!(!safe_name(n), "{n}");
        }
        assert!(safe_name("Informe 2026.pdf"));
    }
    #[test]
    fn permissions_start_denied() {
        let p = Permissions::default();
        assert!(!p.screen && !p.keyboard && !p.mouse && !p.files && !p.clipboard);
    }
    #[test]
    fn reject_weak_codes() {
        assert!(pairing_key("123456").is_err());
    }
    #[tokio::test]
    async fn encrypted_roundtrip_across_records() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let key = pairing_key("0123456789abcdef0123456789abcdef")?;
        let server = tokio::spawn(async move {
            let (s, _) = listener.accept().await?;
            let mut c = Channel::handshake(s, &key, false).await?;
            let m = c.recv().await?;
            c.send(&m).await
        });
        let mut client = Channel::handshake(TcpStream::connect(addr).await?, &key, true).await?;
        let value = "z".repeat(100_000);
        client.send(&Message::Text(value.clone())).await?;
        match client.recv().await? {
            Message::Text(s) => assert_eq!(s, value),
            _ => panic!("wrong reply"),
        }
        server.await??;
        Ok(())
    }
    #[tokio::test]
    async fn wrong_code_is_rejected() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let server = tokio::spawn(async move {
            let (s, _) = listener.accept().await.unwrap();
            Channel::handshake(s, &[1; 32], false).await.is_err()
        });
        let result = Channel::handshake(TcpStream::connect(addr).await?, &[2; 32], true).await;
        assert!(result.is_err());
        assert!(server.await?);
        Ok(())
    }

    #[tokio::test]
    async fn binary_image_roundtrip_preserves_bytes() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let key = pairing_key("0123456789abcdef0123456789abcdef")?;
        let jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 42, 99, 0xFF, 0xD9];
        let expected = jpeg.clone();

        let server = tokio::spawn(async move {
            let (s, _) = listener.accept().await?;
            let mut c = Channel::handshake(s, &key, false).await?;
            c.send(&Message::Image {
                jpeg,
                width: 1280,
                height: 720,
            })
            .await
        });

        let mut client = Channel::handshake(TcpStream::connect(addr).await?, &key, true).await?;
        match client.recv().await? {
            Message::Image {
                jpeg,
                width,
                height,
            } => {
                assert_eq!(width, 1280);
                assert_eq!(height, 720);
                assert_eq!(jpeg, expected);
            }
            _ => panic!("expected image"),
        }
        server.await??;
        Ok(())
    }
}
