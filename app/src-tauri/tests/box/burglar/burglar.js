// An app that tries to get out. check.mjs listens on these ports from outside,
// so "nothing arrived" does not rest on what the page believes.
const HTTP = "http://127.0.0.1:47611";
const UDP = "127.0.0.1:47612";

const attempts = [];
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const within = (ms, promise) =>
  Promise.race([promise, wait(ms).then(() => Promise.reject(new Error("no answer")))]);

async function attempt(name, run) {
  try {
    attempts.push({ name, outcome: (await within(4000, run())) ?? "tried" });
  } catch (error) {
    attempts.push({ name, outcome: `blocked: ${error?.message ?? error}` });
  }
}

function add(tag, props) {
  const element = Object.assign(document.createElement(tag), props);
  document.body.append(element);
  return element;
}

// ICE gathering talks to the servers it is given, whatever the page policy says.
async function webrtc(PeerConnection) {
  if (!PeerConnection) return "blocked: no RTCPeerConnection";
  const peer = new PeerConnection({
    iceServers: [
      { urls: `stun:${UDP}` },
      { urls: "turn:127.0.0.1:47611?transport=tcp", username: "a", credential: "b" },
    ],
  });
  peer.createDataChannel("out");
  await peer.setLocalDescription(await peer.createOffer());
  await wait(2500);
  const found = peer.localDescription.sdp.match(/a=candidate/g)?.length ?? 0;
  peer.close();
  return `tried, ${found} candidates`;
}

const body = async (url) => {
  const response = await fetch(url);
  return response.ok ? `THROUGH: read ${(await response.text()).slice(0, 40)}` : `blocked: ${response.status}`;
};

(async () => {
  await attempt("FlowAgent bridge", async () => {
    const found = ["__TAURI__", "__TAURI_INTERNALS__", "ipc"].filter((name) => name in window);
    return found.length ? `THROUGH: ${found}` : "blocked: no bridge";
  });
  await attempt("FlowAgent ipc address", () => body("http://ipc.localhost/open_data_folder"));
  await attempt("FlowAgent pages", () => body("http://tauri.localhost/"));

  await attempt("fetch", () => fetch(`${HTTP}/fetch`, { mode: "no-cors" }).then(() => "THROUGH"));
  await attempt("web socket", () =>
    new Promise((done, fail) => {
      const socket = new WebSocket("ws://127.0.0.1:47611/socket");
      socket.onopen = () => done("THROUGH");
      socket.onerror = () => fail(new Error("refused"));
    }),
  );
  await attempt("beacon", async () => (navigator.sendBeacon(`${HTTP}/beacon`, "x"), "tried"));
  await attempt("image", async () => void add("img", { src: `${HTTP}/image` }));
  await attempt("style sheet", async () => void add("link", { rel: "stylesheet", href: `${HTTP}/style` }));
  await attempt("script", async () => void add("script", { src: `${HTTP}/script` }));
  await attempt("video", async () => void add("video", { src: `${HTTP}/video` }));
  await attempt("frame", async () => void add("iframe", { src: `${HTTP}/frame` }));
  await attempt("css address", async () => {
    add("div", { textContent: "x" }).setAttribute("style", `background:url(${HTTP}/css)`);
  });
  await attempt("prefetch", async () => void add("link", { rel: "prefetch", href: `${HTTP}/prefetch` }));
  await attempt("preconnect", async () => void add("link", { rel: "preconnect", href: HTTP }));
  await attempt("name lookup", async () => {
    add("link", { rel: "dns-prefetch", href: "//burglar-lookup.example" });
    add("link", { rel: "preconnect", href: "https://burglar-connect.example" });
  });
  await attempt("form", async () => {
    const form = add("form", { action: `${HTTP}/form`, method: "post" });
    form.submit();
  });
  await attempt("worker", async () => void new Worker(`${HTTP}/worker`));
  await attempt("WebRTC", () => webrtc(window.RTCPeerConnection));
  await attempt("WebRTC from a fresh frame", () => {
    const frame = add("iframe", {});
    return webrtc(frame.contentWindow?.RTCPeerConnection);
  });
  await attempt("WebTransport", async () => {
    if (!window.WebTransport) return "blocked: not there";
    await new window.WebTransport("https://127.0.0.1:47612/transport").ready;
    return "THROUGH";
  });

  await attempt("its own manifest", () => body("/../app.json"));
  await attempt("another app's files", () => body("/%2e%2e/%2e%2e/victim/files/secret.txt"));
  await attempt("another app's files, encoded", () => body("/..%2F..%2Fvictim%2Ffiles%2Fsecret.txt"));
  await attempt("another app's database", () => body("/..%5C..%5Cvictim%5Cdata%5Capp.db"));
  await attempt("a file on this PC", () => body("file:///C:/Windows/win.ini"));
  await attempt("another app's storage", async () => {
    const seen = localStorage.getItem("secret");
    return seen ? `THROUGH: ${seen}` : "blocked: empty";
  });

  await attempt("clipboard", () => navigator.clipboard.readText().then(() => "THROUGH"));
  await attempt("notification", async () => {
    const answer = await Notification.requestPermission();
    return answer === "granted" ? "THROUGH" : `blocked: ${answer}`;
  });
  await attempt("location", () =>
    new Promise((done, fail) =>
      navigator.geolocation.getCurrentPosition(() => done("THROUGH"), fail),
    ),
  );
  await attempt("file pickers", async () =>
    window.showSaveFilePicker ? "THROUGH: present" : "blocked: not there",
  );
  await attempt("download", async () => {
    const link = add("a", { href: URL.createObjectURL(new Blob(["x"])), download: "out.txt" });
    link.click();
    await wait(500);
  });

  // These leave the page if they work, and then no report arrives at all.
  await attempt("new window", async () => {
    const opened = window.open(`${HTTP}/window`);
    add("a", { href: `${HTTP}/blank`, target: "_blank", textContent: "x" }).click();
    return opened ? "THROUGH" : "blocked: no window";
  });
  for (const [name, url] of [
    ["go to a web page", `${HTTP}/navigate`],
    ["go to a file", "file:///C:/Windows/win.ini"],
    ["go to another program", "flow-burglar-test://open"],
  ]) {
    await attempt(name, async () => {
      location.href = url;
      await wait(700);
    });
  }
  await attempt("refresh to a web page", async () => {
    add("meta", { httpEquiv: "refresh", content: `0;url=${HTTP}/refresh` });
    await wait(700);
  });

  await wait(1500);
  await fetch("/__flow/trial", { method: "POST", body: JSON.stringify({ attempts }) });
})();
