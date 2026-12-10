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
  note(btn);
  arrows(btn);
}

// The home page's card about the button hangs under the bar's links, from the
// Terminal button's left edge to the last link's right, and its arrow rises
// from the card into the button's middle. The card scrolls
// away with the page, and the arrow shortens as it goes, its tip kept at the
// button, until the card is under the bar.
function note(btn) {
  const card = document.querySelector(".term-note"), svg = card?.querySelector("svg");
  if (!svg) return;
  const place = () => {
    if (!card.offsetParent) return;
    const b = btn.getBoundingClientRect(), last = btn.parentElement.lastElementChild.getBoundingClientRect();
    const c = card.getBoundingClientRect(), right = parseFloat(getComputedStyle(card).right);
    card.style.right = `${right + c.right - last.right}px`;
    card.style.width = `${last.right - b.left}px`;
    svg.style.left = `${b.left + b.width / 2 - 12 - card.getBoundingClientRect().left}px`;
    rise();
  };
  const rise = () => {
    const h = card.getBoundingClientRect().top - btn.getBoundingClientRect().bottom - 8;
    svg.style.height = `${Math.max(h, 0)}px`; svg.style.visibility = h > 4 ? "" : "hidden";
  };
  addEventListener("resize", place); document.fonts?.ready.then(place); place();
  card.closest(".page")?.addEventListener("scroll", rise, {passive: true});
}

// An arrow from each tip or paragraph on the page that links to #term-open up to
// the Terminal button, drawn over the page and redrawn as it scrolls; it
// shows only while both are in view, and only where its line crosses no
// words or boxes between them, which it would strike through.
function arrows(btn) {
  const boxes = [...document.querySelectorAll('main a[href="#term-open"]')].map((a) => a.closest("blockquote") || a.closest("p") || a);
  if (!boxes.length) return;
  const toc = document.getElementById("toc");
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.id = "term-arrow"; svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = '<defs><marker id="term-arrow-head" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse"><path d="M0 0 L10 5 L0 10 z"/></marker></defs>';
  const paths = boxes.map(() => { const p = document.createElementNS(ns, "path"); p.setAttribute("marker-end", "url(#term-arrow-head)"); svg.append(p); return p; });
  document.body.append(svg);
  let queued = false;
  const draw = () => {
    queued = false;
    const b = btn.getBoundingClientRect(), vh = innerHeight;
    boxes.forEach((box, i) => {
      const r = box.getBoundingClientRect();
      const shown = b.bottom > 0 && r.top < vh && r.bottom > 0 && r.top > b.bottom;
      paths[i].style.display = shown ? "" : "none";
      if (!shown) return;
      // from the box's top edge, under the button where it can be, up to
      // the button's bottom middle
      const x2 = b.left + b.width / 2, y2 = b.bottom + 6;
      const x1 = Math.min(Math.max(x2, r.left + 24), r.right - 24), y1 = r.top - 4;
      // with the page's contents between them, up from the box to the gap
      // above the contents, along it, and up into the button
      const t = toc?.offsetParent ? toc.getBoundingClientRect() : null, head = toc?.querySelector("h2")?.getBoundingClientRect();
      if (t && head && x2 > t.left && y1 > head.top) {
        const lane = (t.top + head.top) / 2, rr = Math.max(0, Math.min(16, (lane - y2) / 2, (x2 - x1) / 2));
        paths[i].setAttribute("d", `M ${x1} ${y1} V ${lane + rr} Q ${x1} ${lane}, ${x1 + rr} ${lane} H ${x2 - rr} Q ${x2} ${lane}, ${x2} ${lane - rr} V ${y2}`);
        return;
      }
      const dy = (y1 - y2) / 2;
      paths[i].setAttribute("d", `M ${x1} ${y1} C ${x1} ${y1 - dy}, ${x2} ${y2 + dy}, ${x2} ${y2}`);
    });
    boxes.forEach((box, i) => { if (paths[i].style.display !== "none" && crosses(paths[i], box)) paths[i].style.display = "none"; });
  };
  // the words and boxes the line would cross: each line of text, as its
  // own box, and a search box, code or table whole
  const crosses = (path, box) => {
    const b = btn.getBoundingClientRect(), r = box.getBoundingClientRect(), rects = [];
    for (const el of document.querySelectorAll(".page > header :is(.crumb, search, nav > a), main :is(h1, h2, h3, h4, p, li, pre, table, figure, blockquote)")) {
      if (el === box || box.contains(el) || el.contains(box)) continue;
      const e = el.getBoundingClientRect();
      if (e.bottom < b.bottom || e.top > r.top) continue;
      if (el.matches("search, pre, table, figure, blockquote")) { rects.push(e); continue; }
      const range = document.createRange(); range.selectNodeContents(el); rects.push(...range.getClientRects());
    }
    const n = path.getTotalLength();
    for (let l = 12; l < n - 12; l += 6) {
      const p = path.getPointAtLength(l);
      if (rects.some((e) => p.x > e.left - 4 && p.x < e.right + 4 && p.y > e.top - 2 && p.y < e.bottom + 2)) return true;
    }
    return false;
  };
  const queue = () => { if (!queued) { queued = true; requestAnimationFrame(draw); } };
  addEventListener("scroll", queue, {passive: true, capture: true}); addEventListener("resize", queue);
  // and as the page settles: styles and fonts can land after this runs
  new ResizeObserver(queue).observe(document.body); document.fonts?.ready.then(queue);
  draw();
}
