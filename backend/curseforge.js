"use strict";

const API = "https://api.curseforge.com/v1/mods/search";
const PAGE_SIZE = 24;
const WINDOW_MS = 60_000;
const MAX_REQUESTS_PER_WINDOW = 40;
const requests = new Map();
const LOADER_IDS = { forge: 1, fabric: 4, quilt: 5, neoforge: 6 };
const SORT_IDS = { relevance: 2, updated: 3, downloads: 6, newest: 11 };

function reply(res, status, body) {
  res.writeHead(status, {
    "Content-Type": "application/json",
    "Cache-Control": "no-store",
    "Access-Control-Allow-Origin": "*",
    "Access-Control-Allow-Methods": "GET, OPTIONS",
  });
  res.end(JSON.stringify(body));
}

function clientAddress(req) {
  const cloudflare = req.headers["cf-connecting-ip"];
  if (typeof cloudflare === "string" && cloudflare.length <= 64) return cloudflare;
  return req.socket.remoteAddress || "unknown";
}

function rateLimited(address, now) {
  let record = requests.get(address);
  if (!record || now - record.startedAt >= WINDOW_MS) {
    record = { startedAt: now, count: 0 };
    requests.set(address, record);
  }
  record.count += 1;
  if (requests.size > 2000) {
    for (const [key, value] of requests) {
      if (now - value.startedAt >= WINDOW_MS) requests.delete(key);
    }
  }
  return record.count > MAX_REQUESTS_PER_WINDOW;
}

async function search(req, res, url) {
  const key = process.env.CURSEFORGE_API_KEY;
  if (!key) return reply(res, 503, { error: "CurseForge search is not configured" });
  if (rateLimited(clientAddress(req), Date.now())) {
    return reply(res, 429, { error: "Too many CurseForge searches; try again shortly" });
  }

  const kind = url.searchParams.get("kind") || "mod";
  if (kind !== "mod" && kind !== "modpack") {
    return reply(res, 400, { error: "Unsupported CurseForge project type" });
  }
  const query = (url.searchParams.get("query") || "").trim();
  const offsetText = url.searchParams.get("offset") || "0";
  const offset = Number(offsetText);
  if (query.length > 100 || !/^\d+$/.test(offsetText) || !Number.isSafeInteger(offset) || offset > 10000) {
    return reply(res, 400, { error: "Invalid CurseForge search parameters" });
  }

  const params = new URLSearchParams({
    gameId: "432",
    classId: kind === "mod" ? "6" : "4471",
    index: String(offset),
    pageSize: String(PAGE_SIZE),
    sortField: String(SORT_IDS[url.searchParams.get("sort")] || SORT_IDS.relevance),
    sortOrder: "desc",
  });
  if (query) params.set("searchFilter", query);
  if (kind === "mod") {
    const mc = url.searchParams.get("mc") || "";
    if (mc && !/^[A-Za-z0-9._-]{1,32}$/.test(mc)) {
      return reply(res, 400, { error: "Invalid Minecraft version" });
    }
    if (mc) params.set("gameVersion", mc);
    const loader = url.searchParams.get("loader") || "";
    if (Object.hasOwn(LOADER_IDS, loader)) params.set("modLoaderType", String(LOADER_IDS[loader]));
  }

  try {
    const upstream = await fetch(`${API}?${params}`, {
      headers: { "x-api-key": key },
      signal: AbortSignal.timeout(10_000),
    });
    if (!upstream.ok) {
      console.error(`[curseforge] upstream returned ${upstream.status}`);
      return reply(res, 502, { error: "CurseForge search is temporarily unavailable" });
    }
    const data = await upstream.json();
    const route = kind === "mod" ? "mc-mods" : "mc-modpacks";
    const hits = Array.isArray(data.data) ? data.data.map(project => {
      const slug = typeof project.slug === "string" ? project.slug : "";
      const author = Array.isArray(project.authors) && project.authors[0] &&
        typeof project.authors[0].name === "string" ? project.authors[0].name : "Unknown";
      return {
        project_id: String(project.id),
        project_type: kind,
        title: typeof project.name === "string" ? project.name : "Untitled",
        slug,
        author,
        downloads: Number(project.downloadCount) || 0,
        description: typeof project.summary === "string" ? project.summary : "",
        icon_url: project.logo && typeof project.logo.url === "string" ? project.logo.url : "",
        featured_gallery: "",
        website_url: `https://www.curseforge.com/minecraft/${route}/${encodeURIComponent(slug)}`,
      };
    }) : [];
    return reply(res, 200, {
      hits,
      total_hits: Number(data.pagination && data.pagination.totalCount) || 0,
    });
  } catch (error) {
    console.error("[curseforge] search request failed:", error.message);
    return reply(res, 502, { error: "CurseForge search is temporarily unavailable" });
  }
}

function handle(req, res) {
  let url;
  try {
    url = new URL(req.url, "http://localhost");
  } catch {
    return false;
  }
  if (url.pathname !== "/curseforge/search") return false;
  if (req.method === "OPTIONS") {
    res.writeHead(204, {
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Methods": "GET, OPTIONS",
    });
    res.end();
    return true;
  }
  if (req.method !== "GET") {
    reply(res, 405, { error: "Method not allowed" });
    return true;
  }
  void search(req, res, url);
  return true;
}

module.exports = { handle };
