import { invoke } from "@tauri-apps/api/core";
type Slot = { id: number; hint: string; pause: number; saved: boolean };
type KeyPool = { active: number; slots: Slot[] };
type KeyChange = {
  keys?: string[];
  remove?: number;
  toggle?: number;
  choose?: number;
  persist?: boolean;
};
type ImagePart = { data: string; mime: string };
type AnswerPart = {
  type: string;
  text?: string;
  annotations?: { url?: string }[];
};
type ModelStep = AnswerPart & { content?: AnswerPart[] };
type VisionResponse = {
  content?: AnswerPart[];
  output_text?: string;
  steps?: ModelStep[];
  outputs?: ModelStep[];
  choices?: { message?: { content?: string | AnswerPart[] } }[];
  usage?: Record<string, number>;
};
type Cached = { id: string; t: number; a: string };
type DailyUsage = { date: string; count: number; hits: number; cost: number };
type Provider = {
  name: string;
  model: string;
  rate: [number, number];
  tip: string;
};
const keyPages: Record<string, [string, string]> = {
    router: [
      "https://openrouter.ai/settings/keys",
      "Chọn openrouter/free để dùng mô hình miễn phí còn khả dụng.",
    ],
    groq: [
      "https://console.groq.com/keys",
      "Có hạn mức miễn phí tùy tài khoản và mô hình.",
    ],
    gemini: [
      "https://aistudio.google.com/apikey",
      "Có hạn mức miễn phí cho một số mô hình và dự án đủ điều kiện.",
    ],
    openai: [
      "https://platform.openai.com/api-keys",
      "API có thể tính phí riêng với gói ChatGPT.",
    ],
    claude: [
      "https://platform.claude.com/keys/api-keys",
      "Kiểm tra số dư và quyền tạo khóa của tài khoản Claude.",
    ],
    mistral: [
      "https://console.mistral.ai/api-keys",
      "Kiểm tra hạn mức và gói API của tài khoản Mistral.",
    ],
  },
  providers: Record<string, Provider> = {
    router: {
      name: "OpenRouter",
      model: "openrouter/free",
      rate: [0, 0],
      tip: "Bộ định tuyến miễn phí chọn mô hình đọc ảnh còn khả dụng. Ảnh được chuyển tới nhà cung cấp của mô hình.",
    },
    ollama: {
      name: "Ollama · trên PC",
      model: "qwen3-vl:8b",
      rate: [0, 0],
      tip: "Cần Ollama và mô hình thị giác đã tải trên máy. Kết nối tới 127.0.0.1:11434.",
    },
    groq: {
      name: "Groq",
      model: "qwen/qwen3.8-27b",
      rate: [0.8, 4],
      tip: "Dùng khóa Groq. Hạn mức miễn phí tùy tài khoản. Phần mềm dự trù theo giá trả phí.",
    },
    gemini: {
      name: "Google Gemini",
      model: "gemini-3.5-flash-lite",
      rate: [0.3, 2.5],
      tip: "Có thể bật Google Search. Phí tìm kiếm phụ thuộc số truy vấn và hạn mức tài khoản.",
    },
    openai: {
      name: "OpenAI",
      model: "gpt-4.1-mini",
      rate: [0.4, 1.6],
      tip: "Dùng khóa OpenAI API của bạn.",
    },
    claude: {
      name: "Anthropic Claude",
      model: "claude-haiku-5-5",
      rate: [0.1, 0.5],
      tip: "Dùng khóa Anthropic API của bạn.",
    },
    mistral: {
      name: "Mistral",
      model: "mistral-small-2603",
      rate: [0.15, 0.6],
      tip: "Dùng khóa Mistral API của bạn.",
    },
  },
  prefix = "ql5.",
  cacheKey = prefix + "answers",
  dayKey = prefix + "day",
  setting = (name: string, value: string) =>
    localStorage.getItem(prefix + name) ?? value,
  writeSetting = (name: string, value: string) =>
    localStorage.setItem(prefix + name, value),
  today = () => new Date().toLocaleDateString("sv-SE");
function usageToday(): DailyUsage {
  let usage: DailyUsage | null = null;
  try {
    usage = JSON.parse(localStorage.getItem(dayKey) || "null");
  } catch {
    return { date: today(), cost: 0, count: 0, hits: 0 };
  }
  return usage?.date === today()
    ? usage
    : {
        date: today(),
        count: 0,
        hits: 0,
        cost: 0,
      };
}
const currency = (amount: number) =>
  Math.ceil(amount).toLocaleString("vi-VN") + " đ";
function readCache(): Cached[] {
  try {
    const rows: Cached[] = JSON.parse(localStorage.getItem(cacheKey) || "[]");
    return rows.filter(
      (row) => typeof row.a === "string" && Date.now() - row.t < 7 * 864e5,
    );
  } catch {
    return [];
  }
}
async function cacheId(text: string) {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(text),
  );
  return Array.from(new Uint8Array(digest), (d) =>
    d.toString(16).padStart(2, "0"),
  ).join("");
}
async function compressImage(data: string, compact: boolean) {
  const image = new Image();
  image.src = "data:image/png;base64," + data;
  await image.decode();
  const scale = Math.min(
      1,
      (compact ? 1280 : 2048) / Math.max(image.width, image.height),
    ),
    canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(image.width * scale));
  canvas.height = Math.max(1, Math.round(image.height * scale));
  const ctx = canvas.getContext("2d")!;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
  const jpeg = canvas
    .toDataURL("image/jpeg", compact ? 0.82 : 0.94)
    .split(",")[1];
  return scale === 1 && data.length < jpeg.length
    ? {
        data,
        mime: "image/png",
      }
    : {
        data: jpeg,
        mime: "image/jpeg",
      };
}
function makeRequest(
  provider: string,
  model: string,
  search: boolean,
  prompt: string,
  images: ImagePart[],
) {
  // Gemini accepts inline data. Claude and chat completion APIs use different image blocks.
  if (provider === "gemini")
    return {
      model,
      store: false,
      input: [
        {
          type: "text",
          text: prompt,
        },
        ...images.map((data) => ({
          type: "image",
          data: data.data,
          mime_type: data.mime,
        })),
      ],
      ...(search
        ? {
            tools: [
              {
                type: "google_search",
              },
            ],
          }
        : {}),
    };
  const parts = images.map(({ data, mime }) => {
    if (provider === "claude")
      return {
        type: "image",
        source: {
          type: "base64",
          media_type: mime,
          data,
        },
      };
    const url = "data:" + mime + ";base64," + data;
    return {
      type: "image_url",
      image_url:
        provider === "mistral"
          ? url
          : {
              url,
            },
    };
  });
  return {
    model,
    messages: [
      {
        role: "user",
        content: [
          {
            type: "text",
            text: prompt,
          },
          ...parts,
        ],
      },
    ],
    ...(provider === "openai" || provider === "groq"
      ? {
          max_completion_tokens: 1200,
        }
      : {
          max_tokens: 1200,
        }),
  };
}
function answerText(response: VisionResponse) {
  const parts =
    response.content ??
    (response.steps ?? response.outputs ?? []).flatMap((p) =>
      p.type === "model_output"
        ? (p.content ?? [])
        : p.type === "text"
          ? [p]
          : [],
    );
  const content =
    response.output_text || response.choices?.[0]?.message?.content || parts;
  const answer =
    typeof content === "string"
      ? content
      : content
          .filter((p) => p.type === "text")
          .map((p) => p.text)
          .join("\n");
  if (!answer.trim())
    throw Error("Không có câu trả lời. Kiểm tra mô hình có hỗ trợ ảnh.");
  const urls = parts.flatMap(
    (p) =>
      p.annotations
        ?.map((a) => a.url)
        .filter((link) => link?.startsWith("https://")) ?? [],
  );
  const sources = [...new Set(urls)].slice(0, 6);
  return sources.length ? answer + "\n\nNguồn\n" + sources.join("\n") : answer;
}
const emptyKeys: KeyPool = {
    active: 0,
    slots: [],
  },
  loadKeys = (provider: string, options: KeyChange = {}) =>
    invoke<KeyPool>("ai_key", {
      provider,
      ...options,
    });
function configuration(provider: string) {
  const config = providers[provider],
    model = setting(provider + ".model", config.model).trim(),
    search = provider === "gemini" && setting("search", "0") === "1",
    free =
      (provider === "router" || provider === "ollama") &&
      model === config.model;
  return {
    id: provider,
    cfg: config,
    name: model,
    web: search,
    free,
    reserve: free
      ? 0
      : Number(setting(provider + ".reserve", search ? "2500" : "1000")),
  };
}

export {
  type ImagePart,
  type VisionResponse,
  type KeyChange,
  keyPages,
  providers,
  prefix,
  cacheKey,
  dayKey,
  setting,
  writeSetting,
  today,
  usageToday,
  currency,
  readCache,
  cacheId,
  compressImage,
  makeRequest,
  answerText,
  emptyKeys,
  loadKeys,
  configuration,
};
