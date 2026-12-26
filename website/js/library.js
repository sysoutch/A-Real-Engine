// The library: free things for games. It shows the same list that the editor
// reads, so what is new there needs no new page.
(() => {
  const HOME = "https://arealengine.com/";
  const ADDRESS = "https://assets.arealengine.com/";
  const SPARE = "https://raw.githubusercontent.com/sysoutch/A-Real-Engine-Assets/main/";
  const KINDS = {
    Play: ["Ready to play", "puzzle"],
    Systems: ["Systems", "stack"],
    Things: ["Things", "chest"],
    Nature: ["Nature", "tree"],
    Figures: ["Figures", "person"],
    Vehicles: ["Vehicles", "car"],
    Effects: ["Effects", "sparkle"],
    Materials: ["Materials", "palette"],
    Sounds: ["Sounds", "speaker"],
    Music: ["Music", "music"],
  };
  // Kinds that share a shelf: its name, icon and what it has.
  const GROUPS = { Models: ["Models", "cube", ["Things", "Nature", "Figures", "Vehicles"]] };
  const groupOf = (name) => Object.keys(GROUPS).find((group) => group === name || GROUPS[group][2].includes(name));
  const SHELVES = [...new Set(Object.keys(KINDS).map((name) => groupOf(name) ?? name))];
  const isOn = (shelf, name) => !shelf || shelf === name || GROUPS[shelf]?.[2].includes(name);
  const LOOKS = { stylized: "Stylized", low_poly: "Low poly" };
  const LICENSES = {
    "CC0-1.0": "CC0: use it for anything, also in games you sell. Nobody has to be named.",
    "CC-BY-4.0": "CC BY 4.0: use it for anything, and name who made it.",
    MIT: "MIT: use it for anything, and keep the license text.",
  };
  const isHere = ["localhost", "127.0.0.1"].includes(location.hostname);
  const isOwnHost = location.hostname === new URL(ADDRESS).hostname;
  const sources = [isHere ? "/library/files/" : isOwnHost ? "/" : ADDRESS, SPARE];

  const shop = document.querySelector("[data-library]");
  const shelves = shop.querySelector(".shelves");
  const search = shop.querySelector("input");
  const kinds = shop.querySelector(".kinds");
  const parts = shop.querySelector(".parts");
  const status = shop.querySelector(".library-status");
  const sheet = document.querySelector("dialog.entry");
  const sound = new Audio();
  let source = sources[0];
  let entries = [];
  let look = "stylized";
  let kind = "";
  let heard = null;

  // Under its own address, the library has no other pages: they are on the website.
  if (isOwnHost) {
    for (const link of document.querySelectorAll('a[href^="../"]')) {
      const path = link.getAttribute("href").slice(3);
      link.href = path.startsWith("library/") ? `/${path.slice(8)}` : HOME + path;
    }
  }

  const make = (tag, attributes = {}, ...inside) => {
    const made = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) {
      if (name.startsWith("on")) made.addEventListener(name.slice(2), value);
      else if (value === true && !name.startsWith("aria-")) made.setAttribute(name, "");
      else if (value != null && (value !== false || name.startsWith("aria-"))) made.setAttribute(name, value);
    }
    made.append(...inside.filter((part) => part != null));
    return made;
  };
  const icon = (name) => make("span", { class: `icon ${name}`, "aria-hidden": "true" });
  const address = (entry, path) => `${source}entries/${entry.id}/${path}`;
  const isHeard = (entry) => /\.(wav|ogg|mp3)$/.test(entry.card.main);
  const byId = (id) => entries.find((entry) => entry.id === id);
  const withNeeds = (entry, found = new Set()) => {
    if (found.has(entry)) return found;
    found.add(entry);
    for (const id of entry.card.needs ?? []) if (byId(id)) withNeeds(byId(id), found);
    return found;
  };

  // Bars like those of a sound, the same ones for the same name.
  function wave(name) {
    let seed = 2166136261;
    for (const letter of name) seed = Math.imul(seed ^ letter.codePointAt(0), 16777619) >>> 0;
    const bars = Array.from({ length: 27 }, (_, at) => {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      const bow = Math.sin(((at + 1) / 28) * Math.PI);
      const high = Math.round(8 + bow * (20 + (seed / 4294967296) * 62));
      return `<rect x="${at * 8 + 14}" y="${88 - high / 2}" width="4" height="${high}" rx="2"/>`;
    });
    const box = make("span", { class: "wave", "aria-hidden": "true" });
    box.innerHTML = `<svg viewBox="0 0 240 176">${bars.join("")}</svg>`;
    return box;
  }

  function picture(entry, lazy = true) {
    if (!entry.pictures.length) return wave(entry.id);
    const file = entry.pictures.find(({ path }) => path === `${look}.jpg`) ?? entry.pictures[0];
    return make("img", { src: address(entry, file.path), alt: "", width: 480, height: 360, loading: lazy ? "lazy" : null });
  }

  function listen(entry) {
    if (heard === entry.id) {
      sound.pause();
      heard = null;
    } else {
      heard = entry.id;
      sound.src = address(entry, entry.card.main);
      sound.play().catch(() => { heard = null; showHeard(); });
    }
    showHeard();
  }
  sound.addEventListener("ended", () => { heard = null; showHeard(); });

  function showHeard() {
    for (const button of document.querySelectorAll("[data-listen]")) {
      const on = button.dataset.listen === heard;
      button.setAttribute("aria-pressed", on);
      button.querySelector(".icon").className = `icon ${on ? "stop" : "play"}`;
    }
  }
  const listenButton = (entry, words, more = "") => make("button", { type: "button", class: `listen ${more}`, "data-listen": entry.id, "aria-pressed": "false", "aria-label": `Listen to ${entry.card.name}`, onclick: () => listen(entry) }, icon("play"), words);

  // Every word has to be somewhere. What has it in its name comes first.
  function matching() {
    const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
    const rank = ({ card }) => {
      const name = card.name.toLowerCase();
      const all = [name, card.about, card.kind, KINDS[card.kind]?.[0], groupOf(card.kind), ...card.tags].join(" ").toLowerCase();
      if (!words.every((word) => all.includes(word))) return 0;
      return words.every((word) => name.includes(word)) ? 2 : 1;
    };
    return entries
      .filter((entry) => isOn(kind, entry.card.kind))
      .map((entry) => [rank(entry), entry])
      .filter(([rank]) => rank)
      .sort((a, b) => b[0] - a[0])
      .map(([, entry]) => entry);
  }

  const card = (entry) => make("li", {},
    make("a", { href: `#${entry.id}` }, make("span", { class: "picture" }, picture(entry)), make("span", { class: "name" }, entry.card.name)),
    isHeard(entry) ? listenButton(entry) : null);

  function draw() {
    const found = matching();
    const list = (some) => make("ul", {}, ...some.map(card));
    const of = (name) => found.filter((entry) => entry.card.kind === name);
    const heading = (level, [name, sign]) => make(level, {}, icon(sign), name);
    const section = (name) => {
      const some = found.filter((entry) => isOn(name, entry.card.kind));
      if (!some.length) return null;
      const inside = GROUPS[name]
        ? GROUPS[name][2].filter((part) => of(part).length).flatMap((part) => [heading("h3", KINDS[part]), list(of(part))])
        : [list(some)];
      return make("section", { "data-kind": name }, heading("h2", GROUPS[name] ?? KINDS[name]), ...inside);
    };
    const sections = search.value.trim() ? [found.length ? make("section", {}, list(found)) : null] : SHELVES.map(section);
    shelves.replaceChildren(...sections.filter(Boolean));
    if (!found.length) {
      const again = make("button", { type: "button", class: "button second", onclick: () => { search.value = ""; choose(""); search.focus(); } }, "Show everything");
      shelves.append(make("div", { class: "nothing" }, icon("storefront"), make("p", {}, "Nothing in the library fits these words."), again));
    }
    status.textContent = found.length ? "" : "Nothing found";
    showHeard();
  }

  const chip = (value, words, sign) => make("button", { type: "button", value, "aria-pressed": value === kind, onclick: () => choose(value, true) }, sign ? icon(sign) : null, words);
  // `isAsked`: somebody pressed a button, which keeps the keyboard's place.
  function choose(name, isAsked = false) {
    const inParts = isAsked && parts.contains(document.activeElement);
    kind = name;
    const group = groupOf(kind);
    for (const button of kinds.children) button.setAttribute("aria-pressed", button.value === (group ?? kind));
    parts.hidden = !group;
    if (group) {
      parts.setAttribute("aria-label", `Kinds of ${GROUPS[group][0].toLowerCase()}`);
      parts.replaceChildren(...[group, ...GROUPS[group][2]].map((name) => chip(name, name === group ? `All ${GROUPS[group][0].toLowerCase()}` : KINDS[name][0], name === group ? null : KINDS[name][1])));
    }
    const address = new URL(location.href);
    if (kind) address.searchParams.set("kind", kind.toLowerCase());
    else address.searchParams.delete("kind");
    history.replaceState(null, "", address);
    // On a phone the rows go on beyond the edge: the chosen button comes into sight.
    for (const row of [kinds, parts]) {
      const button = row.querySelector('[aria-pressed="true"]');
      if (button) row.scrollTo({ left: button.offsetLeft - (row.clientWidth - button.offsetWidth) / 2 });
    }
    if (inParts) [...parts.children].find((button) => button.value === kind)?.focus({ preventScroll: true });
    draw();
  }

  function chooseLook(name) {
    look = name;
    for (const button of document.querySelectorAll("[data-look]")) button.setAttribute("aria-pressed", button.dataset.look === look);
  }
  const looks = (entry) => entry && entry.pictures.length < 2 ? null : make("div", { class: "looks", role: "group", "aria-label": "Style" },
    ...Object.entries(LOOKS).map(([name, words]) => make("button", {
      type: "button", "data-look": name, "aria-pressed": look === name,
      onclick: () => {
        chooseLook(name);
        draw();
        if (sheet.open) sheet.querySelector(".picture").replaceChildren(picture(shown(), false));
      },
    }, words)));

  // A ZIP without compression, which needs no library. The folders are those
  // of a project, so it can be unpacked right there.
  const TABLE = Uint32Array.from({ length: 256 }, (_, value) => {
    for (let bit = 0; bit < 8; bit += 1) value = value & 1 ? (value >>> 1) ^ 0xedb88320 : value >>> 1;
    return value;
  });
  const checksum = (bytes) => {
    let sum = 0xffffffff;
    for (const byte of bytes) sum = TABLE[(sum ^ byte) & 255] ^ (sum >>> 8);
    return (sum ^ 0xffffffff) >>> 0;
  };
  function zip(files) {
    const parts = [];
    const list = [];
    let at = 0;
    const DAY = ((2026 - 1980) << 9) | (1 << 5) | 1;
    for (const [path, bytes] of files) {
      const name = new TextEncoder().encode(path);
      const about = new DataView(new ArrayBuffer(26));
      [[0, 20], [2, 0x800], [4, 0], [6, 0], [8, DAY]].forEach(([place, value]) => about.setUint16(place, value, true));
      about.setUint32(10, checksum(bytes), true);
      about.setUint32(14, bytes.length, true);
      about.setUint32(18, bytes.length, true);
      about.setUint16(22, name.length, true);
      const start = new Uint8Array([0x50, 0x4b, 3, 4]);
      parts.push(start, about.buffer, name, bytes);
      const end = new DataView(new ArrayBuffer(16));
      end.setUint32(12, at, true);
      list.push(new Uint8Array([0x50, 0x4b, 1, 2, 20, 0]), about.buffer, new Uint8Array(2), new Uint8Array(end.buffer, 4), name);
      at += 30 + name.length + bytes.length;
    }
    const size = list.reduce((sum, part) => sum + part.byteLength, 0);
    const last = new DataView(new ArrayBuffer(22));
    last.setUint32(0, 0x06054b50, true);
    last.setUint16(8, files.length, true);
    last.setUint16(10, files.length, true);
    last.setUint32(12, size, true);
    last.setUint32(16, at, true);
    return new Blob([...parts, ...list, last.buffer], { type: "application/zip" });
  }

  async function download(entry, button) {
    const words = button.lastChild;
    button.disabled = true;
    words.textContent = "Getting it";
    try {
      const all = [...withNeeds(entry)];
      const files = await Promise.all(all.flatMap((one) => one.files.map(async ({ path }) => {
        const answer = await fetch(address(one, path));
        if (!answer.ok) throw new Error(`${path}: ${answer.status}`);
        return [`library/${one.id}/${path}`, new Uint8Array(await answer.arrayBuffer())];
      })));
      const credits = all.map(({ card }) => `${card.name} by ${card.author}: ${card.license}`).join("\n");
      files.push([`library/${entry.id}/credits.txt`, new TextEncoder().encode(`${credits}\n`)]);
      const link = make("a", { href: URL.createObjectURL(zip(files)), download: `${entry.id}.zip` });
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
      words.textContent = "Download";
    } catch (error) {
      console.error(error);
      words.textContent = "It did not work. Try again";
    }
    button.disabled = false;
  }

  const shown = () => byId(decodeURIComponent(location.hash.slice(1)));
  const line = (name, ...words) => make("li", {}, icon(name), make("span", {}, ...words));
  function show(entry) {
    const { card } = entry;
    const code = entry.files.some(({ path }) => /\.(lua|js|ts|wgsl)$/.test(path));
    const needs = (card.needs ?? []).map(byId).filter(Boolean);
    const bytes = [...withNeeds(entry)].flatMap(({ files }) => files).reduce((sum, file) => sum + file.bytes, 0);
    const size = bytes < 1e6 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : `${(bytes / 1e6).toFixed(1)} MB`;
    const get = make("button", { type: "button", class: "button", onclick: () => download(entry, get) }, icon("download"), "Download");
    sheet.replaceChildren(
      make("button", { type: "button", class: "leave", "aria-label": "Close", onclick: () => sheet.close() }, icon("close")),
      make("div", { class: "entry-picture" }, make("div", { class: "picture" }, picture(entry, false)), looks(entry)),
      make("div", { class: "entry-text" },
        make("p", { class: "label" }, icon(KINDS[card.kind]?.[1] ?? "cube"), KINDS[card.kind]?.[0] ?? card.kind),
        make("h2", { id: "entry-name" }, card.name),
        make("p", { class: "about" }, card.about),
        make("div", { class: "actions" }, get, isHeard(entry) ? listenButton(entry, "Listen", "button second") : null),
        make("ul", { class: "entry-lines" },
          shop.dataset.library === "soon"
            ? line("storefront", "The next version of the editor puts it into your game with two clicks, in its Library tab.")
            : line("storefront", "In the editor, search for ", make("strong", {}, card.name), " in the Library tab. Two clicks put it into your game."),
          line("scales", `Made by ${card.author}. `, LICENSES[card.license] ?? card.license, code ? " Its code is under the MIT license." : ""),
          needs.length ? line("link", "Comes with ", ...needs.flatMap((other, at) => [at ? ", " : "", make("a", { href: `#${other.id}` }, other.card.name)])) : null,
          line("files", `${size} as a ZIP file. Unpack it in the folder of your project.`)),
        make("p", { class: "tags" }, ...card.tags.map((tag) => make("button", { type: "button", onclick: () => { sheet.close(); search.value = tag; choose(""); scrollTo({ top: 0 }); } }, tag)))),
    );
    if (!sheet.open) sheet.showModal();
    sheet.scrollTop = 0;
    showHeard();
  }
  function follow() {
    const entry = shown();
    if (entry) show(entry);
    else if (sheet.open) sheet.close();
  }
  sheet.addEventListener("close", () => {
    sound.pause();
    heard = null;
    showHeard();
    if (location.hash) history.pushState(null, "", location.pathname + location.search);
  });
  // A click beside the sheet closes it.
  sheet.addEventListener("click", (event) => { if (event.target === sheet) sheet.close(); });
  addEventListener("hashchange", follow);
  addEventListener("popstate", follow);

  async function read() {
    for (const place of sources) {
      try {
        const answer = await fetch(`${place}index.json`, { cache: "no-cache" });
        const list = await answer.json();
        if (list.format !== 1) throw new Error(`format ${list.format}`);
        source = place;
        return list.entries;
      } catch (error) {
        console.warn(`${place}: ${error.message}`);
      }
    }
    return null;
  }

  shop.querySelector(".library-bar").append(looks());
  kinds.append(...["", ...SHELVES].map((name) => {
    const [words, sign] = GROUPS[name] ?? KINDS[name] ?? ["Everything", "storefront"];
    return chip(name, words, sign);
  }));
  search.addEventListener("input", draw);
  search.form.addEventListener("submit", (event) => event.preventDefault());
  read().then((list) => {
    if (!list) {
      status.textContent = "The pictures cannot be shown right now. Please try again in a few minutes.";
      shop.classList.add("offline");
      return;
    }
    entries = list;
    shop.classList.add("ready");
    const asked = new URLSearchParams(location.search).get("kind");
    choose([...Object.keys(GROUPS), ...Object.keys(KINDS)].find((name) => name.toLowerCase() === asked) ?? "");
    // A link to one thing: the page behind it shows the same shelf.
    if (shown()) shelves.querySelector(`a[href="#${shown().id}"]`)?.scrollIntoView({ block: "center", behavior: "instant" });
    follow();
  });
})();
