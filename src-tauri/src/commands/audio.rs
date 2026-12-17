//! Optional Windows audio for the isolated Xish Play Netflix webview.
//! No caller-provided process IDs, microphone or desktop-wide loopback.
use std::time::Duration;
use tauri::{ipc::Response, AppHandle, State};
use tokio::sync::{mpsc, Mutex};

struct Capture {
    id: String,
    packets: mpsc::Receiver<Vec<u8>>,
}

#[derive(Default)]
pub struct NetflixAudio(Mutex<Option<Capture>>);

#[cfg(windows)]
async fn provider_pid(app: &AppHandle) -> Result<u32, String> {
    use tauri::Manager;
    let provider = app
        .get_webview_window(super::provider::PROVIDER_WINDOW)
        .ok_or("Open Netflix from Xish Play first.")?;
    let (send, receive) = tokio::sync::oneshot::channel();
    provider
        .with_webview(move |view| {
            let mut pid = 0;
            // SAFETY: COM is accessed on the owning webview thread. Only the
            // process ID crosses threads, never a WebView2 interface pointer.
            let result = unsafe {
                view.controller()
                    .CoreWebView2()
                    .and_then(|core| core.BrowserProcessId(&mut pid))
            };
            let _ = send.send(result.ok().map(|_| pid));
        })
        .map_err(|_| "Netflix window unavailable.")?;
    receive
        .await
        .ok()
        .flatten()
        .filter(|pid| *pid != 0)
        .ok_or_else(|| "Unable to identify the Netflix player.".into())
}

#[cfg(windows)]
fn capture(pid: u32, tx: mpsc::Sender<Vec<u8>>) -> Result<(), Box<dyn std::error::Error>> {
    use wasapi::{AudioClient, Direction, SampleType, StreamMode, WaveFormat};
    let mut client = AudioClient::new_application_loopback_client(pid, true)?;
    let format = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 0,
    };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let input = client.get_audiocaptureclient()?;
    client.start_stream()?;
    // Empty packet acknowledges initialization, even if the player is paused.
    tx.try_send(Vec::new())?;
    let mut last_delivery = std::time::Instant::now();
    let mut data = Vec::new();
    const BLOCK: usize = 960 * 2 * 4; // 20 ms, stereo interleaved float32
    while !tx.is_closed() && last_delivery.elapsed() < Duration::from_secs(5) {
        if event.wait_for_event(200).is_err() {
            if tx.try_send(Vec::new()).is_ok() {
                last_delivery = std::time::Instant::now();
            }
            continue;
        }
        while !tx.is_closed() {
            let frames = input.get_next_packet_size()?.unwrap_or_default() as usize;
            if frames == 0 {
                break;
            }
            let start = data.len();
            data.resize(start + frames * 8, 0);
            let (count, _) = input.read_from_device(&mut data[start..])?;
            data.truncate(start + count as usize * 8);
            if count == 0 {
                break;
            }
            while data.len() >= BLOCK {
                // Keep the queue bounded if the webview is temporarily busy.
                if tx.try_send(data.drain(..BLOCK).collect()).is_ok() {
                    last_delivery = std::time::Instant::now();
                }
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}

#[cfg(windows)]
#[tauri::command]
pub async fn start_netflix_audio(
    app: AppHandle,
    state: State<'_, NetflixAudio>,
) -> Result<String, String> {
    let pid = provider_pid(&app).await?;
    let (tx, mut packets) = mpsc::channel(16);
    std::thread::Builder::new()
        .name("window-audio".into())
        .spawn(move || {
            if wasapi::initialize_mta().is_ok() {
                let _ = capture(pid, tx);
                // SAFETY: paired with successful initialization on this thread,
                // after all COM objects owned by capture have been dropped.
                unsafe { wasapi::deinitialize() };
            }
        })
        .map_err(|_| "Unable to start the audio worker.")?;
    tokio::time::timeout(Duration::from_secs(4), packets.recv())
        .await
        .ok()
        .flatten()
        .ok_or("Windows could not capture Netflix audio. Check the player and audio output.")?;
    let id = uuid::Uuid::new_v4().to_string();
    *state.0.lock().await = Some(Capture {
        id: id.clone(),
        packets,
    });
    Ok(id)
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn start_netflix_audio(_app: AppHandle) -> Result<String, String> {
    Err("Netflix app audio requires Windows.".into())
}

#[tauri::command]
pub async fn read_netflix_audio(
    id: String,
    state: State<'_, NetflixAudio>,
) -> Result<Response, String> {
    let mut guard = state.0.lock().await;
    let stream = guard
        .as_mut()
        .filter(|c| c.id == id)
        .ok_or("Audio session closed.")?;
    let data = tokio::time::timeout(Duration::from_millis(500), stream.packets.recv())
        .await
        .unwrap_or_else(|_| Some(Vec::new()))
        .ok_or("Netflix audio stopped.")?;
    Ok(Response::new(data))
}

#[tauri::command]
pub async fn stop_netflix_audio(id: String, state: State<'_, NetflixAudio>) -> Result<(), String> {
    let mut guard = state.0.lock().await;
    if guard.as_ref().is_some_and(|c| c.id == id) {
        *guard = None;
    }
    Ok(())
}
