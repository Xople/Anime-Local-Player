use std::time::{SystemTime, UNIX_EPOCH};

const REQUEST_ID: i64 = 1;

pub fn ipc_name_prefix() -> &'static str {
    "local-watch-library-mpv"
}

pub fn generate_session_id(video_id: i64) -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default();

    format!("{video_id}-{millis}")
}

#[cfg(windows)]
pub fn ipc_path(session_id: &str) -> String {
    format!(r"\\.\pipe\{}-{}", ipc_name_prefix(), session_id)
}

#[cfg(not(windows))]
pub fn ipc_path(session_id: &str) -> String {
    format!("/tmp/{}-{}.sock", ipc_name_prefix(), session_id)
}

pub fn get_property(ipc_path: &str, property: &str) -> Result<Option<serde_json::Value>, String> {
    let response = send_command(
        ipc_path,
        serde_json::json!({
            "command": ["get_property", property],
        }),
    )?;

    let error = response
        .get("error")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown");

    if error != "success" {
        return Ok(None);
    }

    Ok(response.get("data").cloned())
}

pub fn quit(ipc_path: &str) -> Result<(), String> {
    send_command(
        ipc_path,
        serde_json::json!({
            "command": ["quit"],
        }),
    )
    .map(|_| ())
}

#[cfg(windows)]
fn send_command(ipc_path: &str, command: serde_json::Value) -> Result<serde_json::Value, String> {
    use std::fs::OpenOptions;
    use std::io::{BufReader, Write};

    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(ipc_path)
        .map_err(|error| format!("Unable to connect to mpv IPC: {error}"))?;

    pipe.write_all(command_payload(command).as_bytes())
        .and_then(|_| pipe.write_all(b"\n"))
        .and_then(|_| pipe.flush())
        .map_err(|error| format!("Unable to write mpv IPC command: {error}"))?;

    let mut reader = BufReader::new(pipe);
    read_command_response(&mut reader)
}

#[cfg(unix)]
fn send_command(ipc_path: &str, command: serde_json::Value) -> Result<serde_json::Value, String> {
    use std::io::{BufReader, Write};
    use std::os::unix::net::UnixStream;

    let mut stream = UnixStream::connect(ipc_path)
        .map_err(|error| format!("Unable to connect to mpv IPC: {error}"))?;

    stream
        .write_all(command_payload(command).as_bytes())
        .and_then(|_| stream.write_all(b"\n"))
        .and_then(|_| stream.flush())
        .map_err(|error| format!("Unable to write mpv IPC command: {error}"))?;

    let mut reader = BufReader::new(stream);
    read_command_response(&mut reader)
}

fn command_payload(mut command: serde_json::Value) -> String {
    if let Some(object) = command.as_object_mut() {
        object.insert("request_id".to_string(), serde_json::json!(REQUEST_ID));
    }

    command.to_string()
}

fn read_command_response<R: std::io::BufRead>(reader: &mut R) -> Result<serde_json::Value, String> {
    for _ in 0..32 {
        let mut response = String::new();
        let bytes_read = reader
            .read_line(&mut response)
            .map_err(|error| format!("Unable to read mpv IPC response: {error}"))?;

        if bytes_read == 0 {
            break;
        }

        let trimmed = response.trim();

        if trimmed.is_empty() {
            continue;
        }

        let value = serde_json::from_str::<serde_json::Value>(trimmed)
            .map_err(|error| format!("Unable to parse mpv IPC response: {error}"))?;

        if value.get("request_id").and_then(serde_json::Value::as_i64) == Some(REQUEST_ID)
            || value.get("error").is_some()
        {
            return Ok(value);
        }
    }

    Err("mpv IPC did not return a command response.".to_string())
}
