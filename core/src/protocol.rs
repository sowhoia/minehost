//! Прикладной протокол туннеля поверх QUIC-потоков.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Первый байт каждого bidi-потока.
pub const STREAM_CTRL: u8 = 0x00;
pub const STREAM_TCP: u8 = 0x01;

/// Максимальный размер одного контрольного JSON-сообщения (защита от OOM на
/// незавершённом потоке без `\n`).
pub const MAX_CTRL_MSG_LEN: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum CtrlMsg {
    /// Гость представляется (первое сообщение гостя).
    Hello {
        name: String,
    },
    /// Хост сообщает имя мира (ответ на Hello).
    Info {
        world_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        voice_port: Option<u16>,
    },
    Ping {
        seq: u64,
    },
    /// mc_online=false — Minecraft хоста не отвечает на локальном порту.
    Pong {
        seq: u64,
        mc_online: bool,
    },
}

/// JSON-строка с \n — простой самосинхронизирующийся фрейминг.
pub async fn write_msg<W: AsyncWrite + Unpin>(w: &mut W, msg: &CtrlMsg) -> Result<()> {
    let mut line = serde_json::to_vec(msg)?;
    line.push(b'\n');
    w.write_all(&line).await?;
    w.flush().await?;
    Ok(())
}

/// None — поток закрыт пиром.
pub async fn read_msg<R: AsyncBufRead + Unpin>(r: &mut R) -> Result<Option<CtrlMsg>> {
    let mut buf = Vec::new();
    let mut limited = r.take((MAX_CTRL_MSG_LEN + 1) as u64);
    let n = limited.read_until(b'\n', &mut buf).await?;
    if n == 0 {
        return Ok(None);
    }
    if buf.len() > MAX_CTRL_MSG_LEN {
        anyhow::bail!("control message exceeds {} bytes", MAX_CTRL_MSG_LEN);
    }
    let line = std::str::from_utf8(&buf)?.trim();
    if line.is_empty() {
        anyhow::bail!("empty control message");
    }
    Ok(Some(serde_json::from_str(line)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn msg_roundtrip_over_duplex() {
        let (client, mut server) = tokio::io::duplex(1024);
        write_msg(&mut server, &CtrlMsg::Hello { name: "Стив".into() }).await.unwrap();
        write_msg(&mut server, &CtrlMsg::Ping { seq: 7 }).await.unwrap();
        // drop закрывает сторону сервера → у клиента после сообщений будет EOF
        drop(server);
        let mut reader = tokio::io::BufReader::new(client);
        assert_eq!(
            read_msg(&mut reader).await.unwrap(),
            Some(CtrlMsg::Hello { name: "Стив".into() })
        );
        assert_eq!(read_msg(&mut reader).await.unwrap(), Some(CtrlMsg::Ping { seq: 7 }));
        assert_eq!(read_msg(&mut reader).await.unwrap(), None);
    }

    #[tokio::test]
    async fn info_voice_port_roundtrip_and_backwards_compat() {
        let (client, mut server) = tokio::io::duplex(1024);
        write_msg(
            &mut server,
            &CtrlMsg::Info { world_name: "Voice World".into(), voice_port: Some(24454) },
        )
        .await
        .unwrap();
        write_msg(
            &mut server,
            &CtrlMsg::Info { world_name: "Plain World".into(), voice_port: None },
        )
        .await
        .unwrap();
        // Legacy JSON без поля voice_port и с \r\n.
        server.write_all(b"{\"t\":\"info\",\"world_name\":\"Legacy\"}\r\n").await.unwrap();
        drop(server);

        // Проверяем, что voice_port=None не попадает в JSON.
        let serialized =
            serde_json::to_string(&CtrlMsg::Info { world_name: "Plain".into(), voice_port: None })
                .unwrap();
        assert!(!serialized.contains("voice_port"), "unexpected field in {serialized}");

        let mut reader = tokio::io::BufReader::new(client);
        assert_eq!(
            read_msg(&mut reader).await.unwrap(),
            Some(CtrlMsg::Info { world_name: "Voice World".into(), voice_port: Some(24454) })
        );
        assert_eq!(
            read_msg(&mut reader).await.unwrap(),
            Some(CtrlMsg::Info { world_name: "Plain World".into(), voice_port: None })
        );
        assert_eq!(
            read_msg(&mut reader).await.unwrap(),
            Some(CtrlMsg::Info { world_name: "Legacy".into(), voice_port: None })
        );
        assert_eq!(read_msg(&mut reader).await.unwrap(), None);
    }

    #[tokio::test]
    async fn read_msg_rejects_oversized_payload() {
        // Незавершённый поток без \n длиннее MAX_CTRL_MSG_LEN.
        let (client, mut server) = tokio::io::duplex(MAX_CTRL_MSG_LEN * 2);
        let payload = vec![b'a'; MAX_CTRL_MSG_LEN + 64];
        let writer = tokio::spawn(async move {
            let _ = server.write_all(&payload).await;
        });

        let mut reader = tokio::io::BufReader::new(client);
        let err = read_msg(&mut reader).await.unwrap_err();
        assert!(err.to_string().contains("exceeds"), "expected size limit error, got: {err:#}");
        writer.abort();
    }
}
