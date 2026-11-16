use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

/// Logs the one-time token and tries Mailpit. A down SMTP server does not fail the request.
pub async fn send_magic_link(host: &str, port: u16, email: &str, token: &str) {
    tracing::info!(%email, %token, "magic link issued; POST /v1/auth/verify");
    match tokio::time::timeout(Duration::from_secs(3), smtp(host, port, email, token)).await {
        Ok(Ok(())) => tracing::info!(%email, "magic link handed to smtp"),
        Ok(Err(error)) => tracing::warn!(%email, %error, "magic link smtp failed; token is in the log"),
        Err(_) => tracing::warn!(%email, "magic link smtp timed out; token is in the log"),
    }
}

async fn smtp(host: &str, port: u16, email: &str, token: &str) -> Result<(), String> {
    let stream = TcpStream::connect((host, port)).await.map_err(|err| err.to_string())?;
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    expect(&mut lines, "220").await?;
    write_line(&mut write, "EHLO heartgallery.local").await?;
    expect(&mut lines, "250").await?;
    write_line(&mut write, "MAIL FROM:<noreply@heartgallery.local>").await?;
    expect(&mut lines, "250").await?;
    write_line(&mut write, &format!("RCPT TO:<{email}>")).await?;
    expect(&mut lines, "250").await?;
    write_line(&mut write, "DATA").await?;
    expect(&mut lines, "354").await?;
    let body = format!(
        "From: Heart Gallery <noreply@heartgallery.local>\r\nTo: {email}\r\nSubject: Heart Gallery sign-in\r\n\r\nYour sign-in token:\r\n{token}\r\n\r\nPOST /v1/auth/verify {{\"token\":\"{token}\"}}\r\n.\r\n"
    );
    write.write_all(body.as_bytes()).await.map_err(|err| err.to_string())?;
    write.flush().await.map_err(|err| err.to_string())?;
    expect(&mut lines, "250").await?;
    write_line(&mut write, "QUIT").await?;
    Ok(())
}

async fn write_line(write: &mut (impl AsyncWriteExt + Unpin), line: &str) -> Result<(), String> {
    write
        .write_all(format!("{line}\r\n").as_bytes())
        .await
        .map_err(|err| err.to_string())?;
    write.flush().await.map_err(|err| err.to_string())
}

async fn expect(
    lines: &mut tokio::io::Lines<BufReader<tokio::net::tcp::OwnedReadHalf>>,
    code: &str,
) -> Result<(), String> {
    loop {
        let line = lines
            .next_line()
            .await
            .map_err(|err| err.to_string())?
            .ok_or_else(|| "smtp closed".to_string())?;
        if !line.starts_with(code) {
            return Err(format!("smtp expected {code}, got {line}"));
        }
        if line.as_bytes().get(3) != Some(&b'-') {
            return Ok(());
        }
    }
}
