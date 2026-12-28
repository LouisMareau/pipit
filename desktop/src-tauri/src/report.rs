//! "Does this game work?": opens a player's filled-in entry on GitHub in
//! their own browser, as the app's window opens no links.
//!
//! The page passes the address, and this accepts only the one it may build
//! (`web/src/features/gamelist/github.ts`): Pipit's form for a new entry,
//! with the form's own fields. Nothing else can be opened from the page. The
//! reasons are in `docs/research/game-report-sending.md`.

use std::io;

use tauri::Url;

use crate::bridge::{BridgeError, BridgeResult};

const HOST: &str = "github.com";
const PATH: &str = "/LouisMareau/pipit/issues/new";
/// The form's file in `.github/ISSUE_TEMPLATE/`.
const TEMPLATE: &str = "game-report.yml";
/// What the address may fill in: the title and the form's field ids.
const FIELDS: &[&str] = &[
    "title",
    "console",
    "game-name",
    "game-number",
    "file-fingerprint",
    "pipit-version",
    "answer",
    "report",
    "line",
];
/// In bytes. The page cuts a problem report to stay within it (`MAX_ADDRESS`).
const MAX_LEN: usize = 4000;

/// The address, parsed, when it is one the page may open.
fn check(address: &str) -> BridgeResult<Url> {
    let bad = |why: &str| BridgeError::new("bad_address", why);
    if address.len() > MAX_LEN {
        return Err(bad("too long"));
    }
    let url = Url::parse(address).map_err(|e| bad(&e.to_string()))?;
    if url.as_str().len() > MAX_LEN {
        return Err(bad("too long"));
    }
    if url.scheme() != "https" || url.host_str() != Some(HOST) || url.port().is_some() {
        return Err(bad("not GitHub"));
    }
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(bad("more than an address and its fields"));
    }
    if url.path() != PATH {
        return Err(bad("not Pipit's page for a new entry"));
    }
    let mut seen = Vec::new();
    for (name, value) in url.query_pairs() {
        let known = if name == "template" { value == TEMPLATE } else { FIELDS.contains(&&*name) };
        if !known || seen.contains(&name) {
            return Err(bad("a field the form does not have, or has once"));
        }
        seen.push(name);
    }
    if !seen.iter().any(|name| name == "template") {
        return Err(bad("no form"));
    }
    Ok(url)
}

/// Opens an address in the default browser, with no shell in between.
#[cfg(windows)]
fn open(address: &str) -> io::Result<()> {
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(address));
    // SAFETY: both strings are NUL-terminated and outlive the call, the other
    // pointers may be null, and COM is released only where it was readied.
    let result = unsafe {
        let com = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let result = ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
        if com >= 0 {
            CoUninitialize();
        }
        result as isize
    };
    // Above 32 is success; the rest are error numbers.
    if result > 32 {
        Ok(())
    } else {
        Err(io::Error::other(format!("ShellExecute error {result}")))
    }
}

/// Opens an address in the default browser, with no shell in between.
#[cfg(not(windows))]
fn open(address: &str) -> io::Result<()> {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let status = std::process::Command::new(opener).arg(address).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{opener}: {status}")))
    }
}

/// Opens a filled-in entry on GitHub in the player's browser. `bad_address`
/// for any other address, `open_failed` when the system could not open it.
#[tauri::command]
pub async fn open_report(url: String) -> BridgeResult<bool> {
    let url = check(&url)?;
    let failed = |why: String| BridgeError::new("open_failed", why);
    // The parsed address, always plain ASCII, never the text received.
    tauri::async_runtime::spawn_blocking(move || open(url.as_str()))
        .await
        .map_err(|e| failed(e.to_string()))?
        .map_err(|e| failed(e.to_string()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Addresses the page builds for made-up entries, the longest one included;
    /// `web/tests/sender.test.mjs` checks that it still builds them so.
    fn page_addresses() -> Vec<String> {
        let entries: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../web/tests/fixtures/entry-addresses.json"))
                .unwrap();
        entries.iter().map(|e| e["address"].as_str().unwrap().to_owned()).collect()
    }

    fn refused(address: &str) {
        match check(address) {
            Err(e) => assert_eq!(e.code, "bad_address", "{address}"),
            Ok(url) => panic!("accepted {address} as {url}"),
        }
    }

    const GOOD: &str =
        "https://github.com/LouisMareau/pipit/issues/new?template=game-report.yml&title=T&answer=Yes";

    #[test]
    fn the_pages_own_addresses_pass_unchanged() {
        let addresses = page_addresses();
        assert!(addresses.iter().any(|a| a.len() > 2800), "the longest entry is among them");
        for address in &addresses {
            assert_eq!(check(address).unwrap().as_str(), address);
        }
        assert!(check(GOOD).is_ok());
    }

    #[test]
    fn the_fields_are_the_pages() {
        let full = page_addresses().into_iter().max_by_key(String::len).unwrap();
        let url = Url::parse(&full).unwrap();
        let names: Vec<String> = url.query_pairs().map(|(name, _)| name.into_owned()).collect();
        assert_eq!(names[0], "template");
        assert_eq!(names[1..], *FIELDS);
    }

    #[test]
    fn any_other_place_is_refused() {
        for (from, to) in [
            ("https:", "http:"),
            ("https:", "file:"),
            ("https:", "ms-settings:"),
            ("github.com", "example.org"),
            ("github.com", "github.com.example.org"),
            ("github.com", "github.com@example.org"),
            ("github.com", "gist.github.com"),
            ("github.com", "user@github.com"),
            ("github.com", "user:word@github.com"),
            ("github.com", "github.com:8443"),
            ("LouisMareau", "someone"),
            ("LouisMareau", "louismareau"),
            ("/pipit/", "/other/"),
            ("/issues/new", "/issues"),
            ("/issues/new", "/issues/new/"),
            ("/issues/new", "/issues/new/choose"),
            ("/issues/new", "/issues/%2e%2e/new"),
            ("/issues/new", "/issues/../../../new"),
            ("/issues/new", "/issues%2Fnew"),
        ] {
            let address = GOOD.replacen(from, to, 1);
            assert_ne!(address, GOOD);
            refused(&address);
        }
        for address in ["", "github.com", "C:\\Windows\\System32\\calc.exe", "javascript:alert(1)"]
        {
            refused(address);
        }
    }

    #[test]
    fn any_other_field_is_refused() {
        for more in ["&labels=x", "&body=x", "&assignees=x", "&Title=x", "&answer=No", "&title=x"] {
            refused(&format!("{GOOD}{more}"));
        }
        for more in ["&template=game-report.yml", "&template=other.yml", "#", "#x"] {
            refused(&format!("{GOOD}{more}"));
        }
        refused(&GOOD.replace("game-report.yml", "other.yml"));
        refused(&GOOD.replace("template=game-report.yml&", ""));
        refused("https://github.com/LouisMareau/pipit/issues/new");
    }

    #[test]
    fn a_long_address_is_refused() {
        let fill = |len: usize| format!("{GOOD}&line={}", "x".repeat(len - GOOD.len() - 6));
        assert!(check(&fill(MAX_LEN)).is_ok());
        refused(&fill(MAX_LEN + 1));
        // Short as received, long once encoded.
        refused(&format!("{GOOD}&line={}", "é".repeat(1000)));
    }

    /// Whether the system hands an address as long as the longest entry's to
    /// the browser whole. It opens a tab in the default browser, on a page
    /// of this test's own, so it runs only when asked for:
    /// `cargo test -- --ignored a_long_address_reaches_the_browser`.
    #[test]
    #[ignore = "opens a tab in the default browser"]
    fn a_long_address_reaches_the_browser_whole() {
        use std::io::{BufRead, BufReader, Write};
        use std::sync::mpsc;
        use std::time::Duration;

        let longest = page_addresses().into_iter().max_by_key(String::len).unwrap();
        let query = longest.split_once('?').unwrap().1;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        // As long as the real address, or a little longer.
        let target = format!("/pipit-test-you-can-close-this-tab/{}?{query}", "x".repeat(16));
        let address = format!("http://{}{target}", server.local_addr().unwrap());
        assert!(address.len() >= longest.len());

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                // A browser may open a connection ahead and send nothing on it.
                if BufReader::new(&stream).read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let page = "Pipit test: you can close this tab.";
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                    page.len()
                );
                let _ = tx.send(line);
            }
        });
        open(&address).unwrap();
        let line = rx.recv_timeout(Duration::from_secs(30)).expect("the browser asked for nothing");
        assert_eq!(line.trim_end(), format!("GET {target} HTTP/1.1"));
        println!("{} characters arrived whole", address.len());
    }
}
