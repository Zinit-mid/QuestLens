// This page runs on a phone over HTTP. It only receives display data.
type HistoryEntry = {
  index: number;
  time: number;
  label: string;
  hasAnswer?: boolean;
};
type SharedShot = {
  version: string;
  index?: number;
  history?: HistoryEntry[];
  image: string;
  game?: string;
  area: string;
  topic: string;
  answer?: string;
  chat?: { role: string; text: string }[];
  manual?: boolean;
  aiError?: string;
  time: number;
  working?: boolean;
  failed?: boolean;
  missing?: boolean;
  items?: { snippet?: { title: string }; id?: { videoId: string } }[];
};
type Match = { title: string; id: string; why: string; at?: number };
type Elements = {
  topic: HTMLSelectElement;
  history: HTMLSelectElement;
  edit: HTMLInputElement;
  ask: HTMLInputElement;
  shot: HTMLImageElement;
};

const catalog: [string, number][] = [
  ["Echoing Waves Cave", 0],
  ["Dawn Cave", 62],
  ["Whispering Grotto", 114],
  ["Echoing Tunnel", 168],
  ["Black Claw Cave", 228],
  ["Death's Grip Cave", 267],
  ["Cloudmist Cave", 322],
  ["Shadowheart Grotto", 367],
  ["Blade Cavern", 419],
  ["Duskwood Cave", 482],
  ["Starlight Storm Cave", 518],
  ["Frozen Soul Cave", 566],
  ["Frostclaw Cave", 605],
  ["Everfrost Cave", 651],
  ["Heart of the Saint Cave", 709],
  ["Three Saints' Falls Cave", 744],
  ["Nightstorm Cave", 793],
  ["King's Rest Cavern", 830],
  ["Cave of Oblivion", 880],
  ["Stormtalon Ridge Twinrock Crevice", 930],
  ["Stormtalon Ridge Cave", 1016],
  ["Stormtalon Cave of Time", 1055],
  ["Deepfog Basin Mistwind Cavern", 1101],
  ["Bloodsucker's Hollow", 1137],
  ["Wolf's Molar Cave", 1168],
  ["Sage's Peak Cave", 1202],
  ["Echidna Cave", 1243],
  ["Silver Wolf Cave", 1287],
  ["Wayward Woods Lizard Cave", 1340],
  ["Second-Finger Cave", 1396],
  ["Wayward Woods Cave", 1439],
  ["The Four Pits of Wayward Woods", 1506],
  ["Silver Wolf Mountain Glacier Cave", 1639],
  ["Dragon's Breath Cave", 1672],
  ["Silver Wolf Mountain Abandoned Mine", 1723],
  ["Silver Wolf Mountain Lava Cave", 1751],
  ["Silver Wolf Mountain Mines", 1793],
  ["Iceblade Cave", 1829],
  ["Deeproot Cave", 1895],
  ["Claggy Chasm", 1955],
  ["Frostpierce Cave", 2019],
  ["Silver Wolf Mountain Northern Cave", 2070],
  ["Suspicious Pit", 2129],
  ["Upper Denn River Cave", 2198],
  ["Weeping Silver Cave", 2245],
  ["Snowwind Cave", 2288],
  ["Silver Wolf Mountain Lakeside Cavern", 2346],
  ["Ancient Mine Site Ruins II", 2383],
  ["Ancient Mine Site Ruins I", 2417],
  ["Cave of Desire", 2448],
  ["Ancient Mine Site Ruins VII", 2492],
  ["Ancient Mine Site Ruins VI", 2520],
  ["Ancient Mine Site Ruins VIII", 2605],
  ["Ancient Mine Site Ruins IV", 2637],
  ["Ancient Mine Site Ruins V", 2700],
  ["Ancient Mine Site Ruins III", 2745],
  ["Ator's Hidden Cave", 2791],
  ["Cave of Truth", 2927],
  ["Rock Cave Hermitage", 2994],
  ["Frostwind Cave", 3034],
  ["Cave of the Ancients", 3059],
  ["Ancient Heart Cave", 3127],
  ["Ancient Rift Cave", 3203],
  ["Arboria Spider Cave", 3243],
  ["The Kingshield Silver Mine", 3286],
  ["Twilight Grotto", 3328],
  ["Cascade Grotto", 3385],
  ["Anvil Hill Gust Cave", 3440],
  ["Anvil Hill Cave", 3518],
];
function el<K extends keyof Elements>(id: K): Elements[K];
function el(id: string): HTMLElement;
function el(id: string) {
  const node = document.getElementById(id);
  if (!node) throw new Error(id);
  return node;
}
const filters: Record<string, [string, RegExp]> = {
  "Tự nhận diện": ["guide", /./],
  Rương: [
    "treasure chest entrance",
    /\b(chest|chests|treasure|ruong|kho bau)\b/,
  ],
  "Hang động": [
    "cave entrance",
    /\b(cave|cavern|grotto|hang|entrance|loi vao)\b/,
  ],
  "Nhiệm vụ": [
    "quest walkthrough",
    /\b(quest|walkthrough|nhiem vu|chapter|mission)\b/,
  ],
  "Câu đố": ["puzzle solution", /\b(puzzle|solution|cau do|giai do)\b/],
  "Đường đi": [
    "how to reach entrance",
    /\b(entrance|how to reach|location|loi vao|duong di)\b/,
  ],
  "Vật phẩm": ["item location", /\b(item|location|obtain|get|vat pham)\b/],
  Boss: ["boss fight", /\b(boss|defeat|fight)\b/],
  Khác: ["guide", /./],
};
for (const k in filters) el("topic").add(new Option(k, k));
const norm = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/đ/g, "d")
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
const has = (s: string, k: string) =>
  (" " + norm(s) + " ").includes(" " + norm(k) + " ");
let version = "",
  polling = false,
  current: SharedShot | null = null;
function add(
  parent: HTMLElement,
  title: string,
  href: string,
  primary = false,
) {
  const a = document.createElement("a");
  a.href = href;
  a.target = "_blank";
  a.rel = "noopener noreferrer";
  a.className = primary ? "primary" : "";
  a.textContent = title;
  parent.append(a);
}
function search(d: SharedShot) {
  const area = d.area.trim(),
    game = (d.game || "").trim(),
    isCrimson = !game || /crimson\s*desert/i.test(game),
    topic = d.topic,
    [term, pattern] = filters[topic] || filters["Khác"];
  const box = el("matches"),
    other = el("other");
  box.replaceChildren();
  other.replaceChildren();
  const message = el("message"),
    matches = isCrimson ? catalog.filter(([n]) => has(area, n)) : [];
  const words = norm(area)
    .split(" ")
    .filter(
      (t) =>
        t.length > 2 &&
        !/^(tim|huong|dan|cach|cho|cai|ruong|loi|vao|hang|dong|the|and|tai|game|crimson|desert|cave|chest|treasure|boss|quest|map|how|where|get|find|entrance|guide|nhiem|dung|vung|khu|vuc|ngay|territory|unknown)$/.test(
          t,
        ),
    );
  if (d.working) {
    message.textContent = "Đang đọc ảnh và tìm hướng dẫn…";
    return;
  }
  if (
    !words.length ||
    matches.length > 1 ||
    (isCrimson &&
      /^(everfrost|duskwood|hernand|hernandian|demeniss|delesyia|pailune|pywel)$/.test(
        norm(area),
      ))
  ) {
    message.textContent =
      (area
        ? "Mới nhận ra khu vực hoặc có nhiều vị trí. "
        : "Chưa đọc được tên mục tiêu. ") +
      "Hãy chụp bản đồ lớn có tên địa điểm, mốc gần nhất hoặc tên nhiệm vụ.";
    if (isCrimson && norm(area) === "everfrost" && ["Rương", "Hang động"].includes(topic)) {
      const a = document.createElement("article");
      a.textContent =
        "Nếu thấy thác giữa hai vách đá nhô cao, hãy kiểm tra chân thác xem có đá xếp chồng. Đó là dấu hiệu để đối chiếu Frostclaw Cave, chưa xác nhận đây là rương của bạn.";
      box.append(a);
      add(
        other,
        "Đối chiếu địa danh Everfrost ↗",
        "https://thegameswiki.com/crimson-desert/wiki/everfrost",
      );
    } else if (game || area) {
      const q = encodeURIComponent([game, area, term].filter(Boolean).join(" "));
      add(other, "Tìm trên YouTube ↗", "https://www.youtube.com/results?search_query=" + q);
      add(other, "Tìm trên Google ↗", "https://www.google.com/search?q=" + q);
      add(other, "Tìm Wiki / Walkthrough ↗", "https://www.google.com/search?q=" + q + "%20wiki%20walkthrough");
    }
    return;
  }
  const videos: Match[] = [];
  if (
    matches.length === 1 &&
    ["Tự nhận diện", "Hang động", "Rương", "Đường đi"].includes(topic)
  ) {
    const [title, at] = matches[0];
    videos.push({
      title:
        title +
        " · " +
        Math.floor(at / 60) +
        ":" +
        String(at % 60).padStart(2, "0"),
      id: "TeKNT7zTB8g",
      at,
      why: "Trùng tên hang · Mastah Gaming · Mở đúng mốc thời gian",
    });
  }
  for (const row of d.items || []) {
    const title = String(row?.snippet?.title || "")
      .replace(/&#39;/g, "'")
      .replace(/&amp;/g, "&")
      .replace(/&quot;/g, '"');
    const t = norm(title),
      id = row?.id?.videoId ?? "";
    const gameNeedle = game || "crimson desert";
    if (
      !/^[a-zA-Z0-9_-]{11}$/.test(id || "") ||
      !has(t, gameNeedle) ||
      !pattern.test(t) ||
      videos.some((v) => v.id === id)
    )
      continue;
    if (!has(t, area) && !words.every((k) => has(t, k))) continue;
    if (
      /\b(all caves|all chests|all bosses|all quests|review|trailer|patch notes|all locations)\b/.test(
        t,
      )
    )
      continue;
    videos.push({
      id,
      title,
      why: "YouTube · Khớp trò chơi, từ khóa và loại mục tiêu",
    });
  }
  message.textContent = videos.length
    ? "Kết quả theo tên. Đối chiếu địa hình trước khi đi."
    : d.failed
      ? "Không truy vấn được YouTube. Dùng nút mở nhanh bên dưới."
      : d.missing
        ? "Mở nhanh YouTube, Google hoặc Wiki bên dưới (không cần khóa API)."
        : "Không có video đủ sát với ảnh. Thử tên cụ thể hơn hoặc mở nhanh bên dưới.";
  for (const v of videos.slice(0, 3)) {
    const item = document.createElement("article");
    const detail = document.createElement("small");
    detail.textContent = v.why;
    item.append(detail);
    add(
      item,
      "▶ " + v.title,
      "https://www.youtube.com/watch?v=" +
        v.id +
        (v.at ? "&t=" + v.at + "s" : ""),
      true,
    );
    box.append(item);
  }
  const q = encodeURIComponent(
    [game || (isCrimson ? "Crimson Desert" : ""), '"' + area + '"', term]
      .filter(Boolean)
      .join(" "),
  );
  add(
    other,
    "Tìm thêm trên YouTube ↗",
    "https://www.youtube.com/results?search_query=" + q,
  );
  add(other, "Tìm bài hướng dẫn ↗", "https://www.google.com/search?q=" + q);
  add(
    other,
    "Tìm Wiki / Walkthrough ↗",
    "https://www.google.com/search?q=" + q + "%20wiki%20walkthrough",
  );
}

function apiBase() {
  return location.pathname.replace(/\/index\.html$/, "").replace(/\/+$/, "");
}

async function sendRemote(payload: Record<string, unknown>, label: string) {
  const note = el("remotemsg");
  note.textContent = label;
  try {
    const r = await fetch(apiBase() + "/action", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    const res = await r.json().catch(() => ({}));
    if (!r.ok) throw Error(res.error || "PC từ chối yêu cầu.");
    note.textContent = "Đã gửi tới PC. Đang chờ kết quả…";
    setTimeout(poll, 600);
  } catch (e) {
    note.textContent = String(e instanceof Error ? e.message : e);
  }
}

el("cap").onclick = () => sendRemote({ cmd: "quick" }, "Đang yêu cầu PC chụp màn hình…");
el("trans").onclick = () => sendRemote({ cmd: "translate" }, "Đang yêu cầu PC chụp và dịch…");
el("analyze").onclick = () =>
  sendRemote(
    {
      cmd: "analyze",
      game: current?.game || "",
      area: el("edit").value.trim(),
      topic: el("topic").value,
    },
    "AI đang phân tích ảnh…",
  );
el("transcur").onclick = () =>
  sendRemote(
    {
      cmd: "translate_current",
      game: current?.game || "",
    },
    "AI đang dịch ảnh sang tiếng Việt…",
  );
el("pinq").onclick = () => sendRemote({ cmd: "pin" }, "Đang lưu vùng cho Alt + Q…");
el("pint").onclick = () =>
  sendRemote({ cmd: "pin_subtitle" }, "Đang lưu vùng phụ đề cho Alt + T…");

function submitAsk() {
  const q = el("ask").value.trim();
  if (!q) return;
  el("ask").value = "";
  void sendRemote(
    {
      cmd: "ask",
      question: q,
      game: current?.game || "",
      area: el("edit").value.trim(),
      topic: el("topic").value,
    },
    "Đang gửi câu hỏi tới AI…",
  );
}
el("sendask").onclick = submitAsk;
el("ask").addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    submitAsk();
  }
});

function runManualSearch() {
  const area = el("edit").value.trim();
  const topic = el("topic").value;
  const d: SharedShot = current
    ? { ...current, area, topic }
    : { version: "", time: Date.now(), image: "", area, topic };
  el("name").textContent = area || "Chờ ảnh từ PC";
  el("ai").hidden = true;
  search(d);
}
el("find").onclick = runManualSearch;
el("edit").addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    runManualSearch();
  }
});
el("history").onchange = () => {
  const index = Number(el("history").value);
  if (Number.isFinite(index)) {
    void sendRemote({ cmd: "select", index }, "Đang chuyển sang ảnh đã chọn…");
  }
};
function render(d: SharedShot | null) {
  if (!d) {
    current = null;
    el("history").hidden = true;
    el("shotbox").hidden = true;
    el("imgactions").hidden = true;
    el("pinbox").hidden = true;
    version = "empty";
    el("name").textContent = "Chờ ảnh từ PC";
    return;
  }
  current = d;
  version = d.version;
  const hist = el("history");
  if (d.history && d.history.length > 1) {
    hist.replaceChildren();
    for (const h of d.history) {
      const t = new Date(h.time).toLocaleTimeString("vi-VN", {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      });
      const prefix = h.index === 0 ? "Mới nhất" : `Ảnh #${d.history.length - h.index}`;
      const badge = h.hasAnswer ? " · AI" : "";
      hist.add(new Option(`${prefix} · ${h.label} (${t})${badge}`, String(h.index)));
    }
    hist.value = String(d.index ?? 0);
    hist.hidden = false;
  } else {
    hist.hidden = true;
  }
  el("shotbox").hidden = !d.image;
  el("imgactions").hidden = !d.image;
  el("pinbox").hidden = !d.manual;
  if (d.image) el("shot").src = "data:image/png;base64," + d.image;
  el("name").textContent = d.area || (d.game?.trim() ? d.game : "Ảnh mới từ PC");
  el("edit").value = d.area;
  el("topic").value = d.topic;
  el("time").textContent =
    (d.game?.trim() || "QuestLens") +
    " · " +
    d.topic +
    " · " +
    new Date(d.time).toLocaleTimeString("vi-VN");
  const aiBox = el("ai");
  aiBox.replaceChildren();
  const turns = d.chat && d.chat.length ? d.chat : d.answer ? [{ role: "assistant", text: d.answer }] : [];
  for (const m of turns) {
    const div = document.createElement("div");
    div.className = "turn " + (m.role === "user" ? "user" : "assistant");
    div.textContent = (m.role === "user" ? "Bạn: " : "") + m.text;
    aiBox.append(div);
  }
  if (d.working) {
    const w = document.createElement("div");
    w.className = "turn";
    w.textContent = "AI đang suy nghĩ…";
    aiBox.append(w);
  }
  if (d.aiError) {
    const err = document.createElement("div");
    err.className = "turn aierr";
    err.textContent = "Lỗi AI: " + d.aiError;
    aiBox.append(err);
  }
  aiBox.hidden = turns.length === 0 && !d.working && !d.aiError;
  el("remotemsg").textContent = "";
  search(d);
}
async function poll() {
  if (polling || document.hidden) return;
  polling = true;
  const ctl = new AbortController(),
    t = setTimeout(() => ctl.abort(), 10000);
  try {
    const r = await fetch(apiBase() + "/latest?v=" + encodeURIComponent(version), {
      cache: "no-store",
      signal: ctl.signal,
    });
    if (!r.ok) throw Error();
    if (r.status !== 204) render(await r.json());
    el("status").textContent = "● Đã kết nối";
  } catch {
    el("status").textContent = "Mất kết nối · Thử lại…";
  } finally {
    clearTimeout(t);
    polling = false;
  }
}
setInterval(poll, 800);
document.addEventListener("visibilitychange", poll);
window.addEventListener("pageshow", poll);
poll();
