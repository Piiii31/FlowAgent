//! What keeps an app in its box: what its pages may load, where they may go,
//! and what the web view is started with. Each layer stands on its own, so one
//! mistake does not open the box.

/// The private scheme an app is served from.
pub const SCHEME: &str = "flowapp";

/// Where that scheme appears to the page on Windows.
pub const APP_URL: &str = "http://flowapp.localhost/";

/// Sent with everything the box serves. The page may load only its own files.
pub const HEADERS: &[(&str, &str)] = &[
    (
        "Content-Security-Policy",
        "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; \
         connect-src 'self'; frame-src 'none'; child-src 'none'; worker-src 'none'; \
         object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; \
         webrtc 'block'; sandbox allow-scripts allow-same-origin allow-forms allow-modals",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("X-DNS-Prefetch-Control", "off"),
    (
        "Permissions-Policy",
        "camera=(), microphone=(), geolocation=(), usb=(), serial=(), hid=(), payment=(), \
         clipboard-read=(), display-capture=()",
    ),
    ("Cache-Control", "no-store"),
];

/// The web view has no way out: every connection goes to a proxy that cannot
/// exist (`.invalid` never resolves), this computer included, no name is looked
/// up, WebRTC may only go through that proxy, and there is no QUIC.
///
/// The proxy is the layer that matters most. Tried without it, the browser
/// still sent the request of a navigation the box had refused, and still looked
/// up names a page had only mentioned.
///
/// The first option repeats what the web view library would pass by itself,
/// which these replace.
pub const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --proxy-server=http://nowhere.invalid:9 --proxy-bypass-list=<-loopback> \
    --host-resolver-rules=\"MAP * ~NOTFOUND\" \
    --webrtc-ip-handling-policy=disable_non_proxied_udp \
    --disable-quic --dns-prefetch-disable --disable-background-networking";

/// Run before any of the app's own code: takes away what a content policy does
/// not govern.
pub const PAGE_GUARD: &str = r#"(() => {
  for (const name of [
    "RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel", "WebTransport",
    "showOpenFilePicker", "showSaveFilePicker", "showDirectoryPicker",
  ]) {
    try {
      Object.defineProperty(window, name, { value: undefined, configurable: false, writable: false });
    } catch {}
  }
})();"#;

/// Run in a window the person sees: loads the page again after a flow changed
/// the data, but not while they are in the middle of something.
pub const REFRESH: &str = r#"(() => {
  const typed = new Set();
  addEventListener("input", (event) => typed.add(event.target), true);
  addEventListener("submit", () => typed.clear(), true);
  let waiting = false;
  const again = () => {
    const busy = document.querySelector("dialog[open]") ||
      [...typed].some((field) => field.isConnected && field.type !== "search" && field.value);
    if (busy) return setTimeout(again, 1000);
    location.reload();
  };
  Object.defineProperty(window, "__flowChanged", {
    value: () => {
      if (waiting) return;
      waiting = true;
      again();
    },
  });
})();"#;

/// Run in the hidden window that checks an app. It gathers what goes wrong,
/// runs the app's own tests.js and reports both.
pub const TRIAL_HARNESS: &str = r#"(() => {
  const errors = [];
  const note = (what) => {
    if (errors.length < 20) errors.push(String(what?.stack ?? what?.message ?? what).slice(0, 600));
  };
  addEventListener("error", (event) => {
    const at = event.filename ? ` (${event.filename}:${event.lineno})` : "";
    if (event.error) note(event.error);
    else if (event.message) note(event.message + at);
    else note(`could not load ${event.target?.src ?? event.target?.href ?? "a file"}`);
  }, true);
  addEventListener("unhandledrejection", (event) => note(event.reason));
  addEventListener("securitypolicyviolation", (event) =>
    note(`the box blocked ${event.violatedDirective}: ${event.blockedURI || "inline code"}`));
  const log = console.error;
  console.error = (...said) => {
    note(said.join(" "));
    log(...said);
  };
  // Nobody is there to answer, and an open question would stop the page.
  window.confirm = () => true;
  window.alert = () => {};
  window.prompt = () => null;
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  addEventListener("load", async () => {
    await wait(1000);
    let tests = [];
    try {
      const flow = await import("/kit/flow.js");
      await import("/tests.js");
      tests = await flow.runTests();
    } catch (error) {
      note(error);
    }
    await wait(300);
    await fetch("/__flow/trial", { method: "POST", body: JSON.stringify({ errors, tests }) });
  });
})();"#;

/// Only the app's own pages may be shown in its window.
pub fn may_navigate(url: &str) -> bool {
    url.starts_with(APP_URL)
}
