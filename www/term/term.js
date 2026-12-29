// www/term/term.js: the docs' terminal. The Terminal button in the docs'
// top bar opens a panel along the bottom of the page, boots Alpine Linux in
// the browser with unkernel, puts the real xs and Nushell in it, starts
// `xs serve` on a store in its default place and opens `nu` with xs.nu loaded, so a page's
// examples can be pasted and run. Nothing loads until the button is pressed.
// The files come from /term/files/, fetched by www/term/fetch.nu.

const FILES = "/term/files";
const XTERM = "https://cdnjs.cloudflare.com/ajax/libs/xterm/5.5.0";
const FIT = "https://cdn.jsdelivr.net/npm/@xterm/addon-fit@0.10.0/lib/addon-fit.js";

const load = (tag, attrs) => new Promise((ok, fail) => {
  const el = Object.assign(document.createElement(tag), attrs);
  el.onload = ok; el.onerror = () => fail(new Error(`couldn't load ${attrs.src || attrs.href}`));
  document.head.append(el);
});

const gunzip = async (url) => {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return new Uint8Array(await new Response(r.body.pipeThrough(new DecompressionStream("gzip"))).arrayBuffer());
};

let started = false;

// The page scrolls in a box of its own (www/docs/docs.css), so it takes the
// focus on load: the keys that scroll (Space, Page Down, the arrows) then
// scroll it before anything is clicked, as they would a whole window.
const page = document.querySelector(".page");
page?.focus({preventScroll: true});
// the panel shows or hides, and the Terminal button says which, so it keeps
// its highlight while the terminal is open
const show = (panel, on) => { panel.hidden = !on; document.getElementById("term-open")?.setAttribute("aria-expanded", String(on)); };

async function open(panel, status) {
  show(panel, true);
  if (started) { panel.refit?.(); return; }
  started = true;
  const say = (t) => { status.textContent = t; };
  try {
    const { createKernel, checkSupport } = await import(`${FILES}/unkernel/web.mjs`);
    const support = await checkSupport();
    if (!support.ok) { say(`This browser can't run the terminal: ${support.problems.join("; ")}`); return; }
    await Promise.all([
      load("link", { rel: "stylesheet", href: `${XTERM}/xterm.min.css` }),
      load("script", { src: `${XTERM}/xterm.js` }).then(() => load("script", { src: FIT })),
    ]);
    // the terminal fills its panel, and follows it when the window resizes
    // in the page's font, loaded before xterm measures a character
    const font = getComputedStyle(document.documentElement).getPropertyValue("--font-mono");
    await Promise.all(["", "bold "].map((w) => document.fonts.load(`${w}16px ${font}`, "a─")));
    const term = new window.Terminal({ fontFamily: font });
    const fit = new window.FitAddon.FitAddon();
    term.loadAddon(fit);
    term.open(panel.querySelector(".term-screen"));
    fit.fit();
    const cols = term.cols, rows = term.rows;
    say("Downloading xs and Nushell, about 50 MB the first time...");
    const [xs, nu, xsnu, config] = await Promise.all([gunzip(`${FILES}/xs.gz`), gunzip(`${FILES}/nu.gz`), fetch(`${FILES}/xs.nu`).then((r) => r.text()), fetch("/term/config.nu").then((r) => r.text())]);
    say("Booting Linux...");
    const vm = await createKernel({ distro: `${FILES}/alpine.erofs`, mounts: { "/mnt/xs": { xs, nu, "xs.nu": xsnu, "config.nu": config } }, consoleSize: { cols, rows } });
    await vm.exec("install", ["-m", "755", "/mnt/xs/xs", "/mnt/xs/nu", "/usr/local/bin/"], { user: "root" });
    // set up out of sight: Nushell's config (www/term/config.nu: no banner,
    // the xs commands loaded) and a store served in xs.nu's default place,
    // waited on until it answers, so the terminal opens on a quiet prompt
    const setup = [
      "mkdir -p ~/.config/nushell ~/.local/share/cross.stream",
      "printf '' > ~/.config/nushell/env.nu",
      "cp /mnt/xs/config.nu ~/.config/nushell/config.nu",
      "(xs serve ~/.local/share/cross.stream/store > /tmp/xs.log 2>&1 &)",
      "while [ ! -S ~/.local/share/cross.stream/store/sock ]; do sleep 0.1; done",
    ].join(" && ");
    const sh = await vm.spawn("sh", ["-c", `${setup}; clear; exec nu`], { cols, rows });
    // the first prompt gets a .cat typed at it, so the terminal opens on the
    // store's first frame, xs.start, as a first look at what's in it
    let typed = false;
    const prompt = new TextDecoder();
    sh.output.pipeTo(new WritableStream({ write: (b) => {
      term.write(b);
      if (!typed && prompt.decode(b, {stream: true}).includes(" > ")) { typed = true; sh.write(".cat\r"); }
    } }));
    term.onData((d) => sh.write(d));
    const refit = () => { if (panel.hidden) return; fit.fit(); sh.resize(term.cols, term.rows); };
    window.addEventListener("resize", refit);
    panel.refit = refit;
    // the status line is for waiting and failing; once the prompt is up it
    // credits what runs the terminal
    const link = (href, text) => Object.assign(document.createElement("a"), {href, textContent: text});
    status.replaceChildren("Linux in your browser by ", link("https://github.com/pithings/unkernel", "unkernel"), ", from ", link("https://x.com/_pi0_", "Pooya Parsa"));
    term.focus();
    window.__term = { vm, sh, term };
  } catch (e) {
    say(`The terminal failed to start: ${e.message}`);
    started = false;
  }
}

const btn = document.getElementById("term-open"), panel = document.getElementById("term");
if (btn && panel) {
  const status = panel.querySelector(".term-status");
  btn.addEventListener("click", () => (panel.hidden ? open(panel, status) : show(panel, false)));
  panel.querySelector(".term-close").addEventListener("click", () => show(panel, false));
  // a link to #term-open in a page opens the terminal too
  document.addEventListener("click", (e) => {
    if (!e.target.closest?.('a[href="#term-open"]')) return;
    e.preventDefault(); if (panel.hidden) btn.click();
  });
  btn.setAttribute("aria-expanded", String(!panel.hidden));
}
