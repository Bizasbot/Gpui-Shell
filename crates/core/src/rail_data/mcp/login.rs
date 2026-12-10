//! The login of a server that signs in through a provider
//! (`gentle-shell auth login <provider>`): the command prints the sign-in
//! page and waits for the browser to finish. Here the command runs in the
//! background, the first address it prints is handed over and the process
//! ends with its answer, or when the time is up.

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::proc::{kill_tree, prepare};

/// How long a login may take before it is abandoned (the panel stops
/// watching after the same 3 minutes).
pub const LOGIN_LIMIT: Duration = Duration::from_secs(180);

/// The first `http(s)` address on `text`, without the punctuation that
/// closes a sentence; control characters (colors) end it.
pub fn first_url(text: &str) -> Option<String> {
    let start = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| text.find(scheme))
        .min()?;
    let url: String = text[start..]
        .chars()
        .take_while(|c| {
            !c.is_whitespace() && !c.is_control() && !matches!(c, '"' | '\'' | '<' | '>')
        })
        .collect();
    let url = url.trim_end_matches(['.', ',', ';', ':', ')', ']', '}']);
    (url.len() > "https://".len()).then(|| url.to_string())
}

/// Runs `command` (already holding its program and arguments) without a
/// window. `on_url` is called once, from a background thread, with the first
/// address it prints; the process is killed when it exits on its own or
/// after `limit`. `Err` when it cannot start.
pub fn run(
    mut command: Command,
    limit: Duration,
    on_url: impl FnOnce(String) + Send + 'static,
) -> Result<(), String> {
    prepare(&mut command);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("no arrancó: {e}"))?;
    let callback = Arc::new(Mutex::new(Some(on_url)));
    let pipes: Vec<Box<dyn Read + Send>> = [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    for pipe in pipes {
        let callback = callback.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if let Some(url) = first_url(&line)
                    && let Some(call) = callback.lock().ok().and_then(|mut c| c.take())
                {
                    call(url);
                }
            }
        });
    }
    std::thread::spawn(move || {
        let deadline = Instant::now() + limit;
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(250));
        }
        kill_tree(&mut child);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::first_url;

    #[test]
    fn finds_the_sign_in_page_in_a_line() {
        assert_eq!(
            first_url("Open https://auth.example.com/login?code=ab12&s=1 to continue.").as_deref(),
            Some("https://auth.example.com/login?code=ab12&s=1")
        );
        assert_eq!(
            first_url("visit (http://localhost:1455/auth).").as_deref(),
            Some("http://localhost:1455/auth")
        );
        assert_eq!(
            first_url("\u{1b}[36mhttps://x.test/a\u{1b}[0m").as_deref(),
            Some("https://x.test/a"),
            "a color code ends the address"
        );
    }

    #[test]
    fn lines_without_an_address_give_nothing() {
        assert_eq!(first_url("waiting for the browser…"), None);
        assert_eq!(first_url("https://"), None);
        assert_eq!(first_url(""), None);
    }
}
