"use strict";

const API = "https://api.curseforge.com/v1/mods/search";
const PAGE_SIZE = 24;
const WINDOW_MS = 60_000;
const ERROR_LOG_WINDOW_MS = 60_000;
const MAX_REQUESTS_PER_WINDOW = 40;
const MAX_FILE_REQUESTS_PER_WINDOW = 240;
const requests = new Map();
const loggedErrors = new Map();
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

function rateLimited(address, scope, now, limit) {
  const bucket = `${scope}:${address}`;
  let record = requests.get(bucket);
  if (!record || now - record.startedAt >= WINDOW_MS) {
    record = { startedAt: now, count: 0 };
    requests.set(bucket, record);
  }
  record.count += 1;
  if (requests.size > 2000) {
    for (const [key, value] of requests) {
      if (now - value.startedAt >= WINDOW_MS) requests.delete(key);
    }
  }
  return record.count > limit;
}

function apiKey(res) {
  const key = process.env.CURSEFORGE_API_KEY;
  if (!key) {
    reply(res, 503, { error: "CurseForge search is not configured" });
    return null;
  }
  return key;
}

function validId(value) {
  return /^\d{1,12}$/.test(value || "") && Number(value) > 0;
}

function logFailure(operation, error) {
  const now = Date.now();
  const status = Number.isInteger(error && error.status) ? error.status : null;
  const key = `${operation}:${status || "network"}`;
  const record = loggedErrors.get(key);
  if (record && now - record.startedAt < ERROR_LOG_WINDOW_MS) {
    record.suppressed += 1;
    return;
  }

  const suppressed = record ? record.suppressed : 0;
  loggedErrors.set(key, { startedAt: now, suppressed: 0 });
  if (loggedErrors.size > 1000) {
    for (const [entry, value] of loggedErrors) {
      if (now - value.startedAt >= ERROR_LOG_WINDOW_MS) loggedErrors.delete(entry);
    }
  }
  const upstreamStatus = status ? ` (upstream HTTP ${status})` : "";
  const repeats = suppressed ? `; suppressed ${suppressed} repeats in the previous minute` : "";
  console.error(`[curseforge] ${operation} failed${upstreamStatus}: ${error.message}${repeats}`);
}

async function curseforgeJson(url, key) {
  const upstream = await fetch(url, {
    headers: { "x-api-key": key },
    signal: AbortSignal.timeout(10_000),
  });
  if (!upstream.ok) {
    const error = new Error("CurseForge search is temporarily unavailable");
    error.status = upstream.status;
    throw error;
  }
  return upstream.json();
}

async function search(req, res, url) {
  const key = apiKey(res);
  if (!key) return;
  if (rateLimited(clientAddress(req), "search", Date.now(), MAX_REQUESTS_PER_WINDOW)) {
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
    const payload = await curseforgeJson(`${API}?${params}`, key);
    const route = kind === "mod" ? "mc-mods" : "modpacks";
    const hits = Array.isArray(payload.data) ? payload.data.map(project => {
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
        provider: "curseforge",
        website_url: `https://www.curseforge.com/minecraft/${route}/${encodeURIComponent(slug)}`,
      };
    }) : [];
    return reply(res, 200, {
      hits,
      total_hits: Number(payload.pagination && payload.pagination.totalCount) || 0,
    });
  } catch (error) {
    logFailure("search request", error);
    return reply(res, 502, { error: "CurseForge search is temporarily unavailable" });
  }
}

async function files(req, res, url) {
  const key = apiKey(res);
  if (!key) return;
  if (rateLimited(clientAddress(req), "files", Date.now(), MAX_FILE_REQUESTS_PER_WINDOW)) {
    return reply(res, 429, { error: "Too many CurseForge file requests; try again shortly" });
  }

  const projectId = url.searchParams.get("projectId") || "";
  const kind = url.searchParams.get("kind") || "mod";
  const mc = url.searchParams.get("mc") || "";
  const loader = url.searchParams.get("loader") || "";
  if (!validId(projectId) || !["mod", "modpack"].includes(kind) ||
      (mc && !/^[A-Za-z0-9._-]{1,32}$/.test(mc)) ||
      (loader && kind === "mod" && !Object.hasOwn(LOADER_IDS, loader))) {
    return reply(res, 400, { error: "Invalid CurseForge file query" });
  }

  const params = new URLSearchParams({ pageSize: "50", index: "0" });
  if (mc) params.set("gameVersion", mc);
  if (kind === "mod" && loader) params.set("modLoaderType", String(LOADER_IDS[loader]));

  try {
    const payload = await curseforgeJson(`https://api.curseforge.com/v1/mods/${projectId}/files?${params}`, key);
    const list = Array.isArray(payload.data) ? payload.data : [];
    const result = list.filter(file => file.isAvailable !== false).map(file => {
      const hash = Array.isArray(file.hashes) ? file.hashes.find(item => item.algo === 1) : null;
      return {
        id: String(file.id),
        displayName: typeof file.displayName === "string" ? file.displayName : "",
        fileName: typeof file.fileName === "string" ? file.fileName : "",
        downloadUrl: typeof file.downloadUrl === "string" ? file.downloadUrl : "",
        fileLength: Number(file.fileLength) || 0,
        sha1: hash && typeof hash.value === "string" ? hash.value : "",
        gameVersions: Array.isArray(file.gameVersions) ? file.gameVersions : [],
        fileDate: typeof file.fileDate === "string" ? file.fileDate : "",
        releaseType: Number(file.releaseType) || 0,
      };
    });
    return reply(res, 200, { files: result });
  } catch (error) {
    logFailure("file lookup", error);
    return reply(res, 502, { error: "CurseForge files are temporarily unavailable" });
  }
}

async function downloadUrl(req, res, url) {
  const key = apiKey(res);
  if (!key) return;
  if (rateLimited(clientAddress(req), "files", Date.now(), MAX_FILE_REQUESTS_PER_WINDOW)) {
    return reply(res, 429, { error: "Too many CurseForge file requests; try again shortly" });
  }

  const projectId = url.searchParams.get("projectId") || "";
  const fileId = url.searchParams.get("fileId") || "";
  if (!validId(projectId) || !validId(fileId)) {
    return reply(res, 400, { error: "Invalid CurseForge file identifier" });
  }

  try {
    const filePayload = await curseforgeJson(
      `https://api.curseforge.com/v1/mods/${projectId}/files/${fileId}`,
      key,
    );
    const file = filePayload.data;
    if (!file || file.isAvailable === false) {
      return reply(res, 404, { error: "This CurseForge file is no longer available" });
    }
    let target = typeof file.downloadUrl === "string" ? file.downloadUrl : "";
    if (!target.startsWith("https://")) {
      const downloadPayload = await curseforgeJson(
        `https://api.curseforge.com/v1/mods/${projectId}/files/${fileId}/download-url`,
        key,
      );
      target = typeof downloadPayload.data === "string" ? downloadPayload.data : "";
    }
    if (!target.startsWith("https://")) {
      return reply(res, 404, { error: "CurseForge does not allow this file to be downloaded directly" });
    }
    const hash = Array.isArray(file.hashes) ? file.hashes.find(item => item.algo === 1) : null;
    return reply(res, 200, {
      downloadUrl: target,
      fileName: typeof file.fileName === "string" ? file.fileName : "",
      fileLength: Number(file.fileLength) || 0,
      sha1: hash && typeof hash.value === "string" ? hash.value : "",
    });
  } catch (error) {
    logFailure("download URL lookup", error);
    return reply(res, 502, { error: "CurseForge download is temporarily unavailable" });
  }
}

function handle(req, res) {
  let url;
  try {
    url = new URL(req.url, "http://localhost");
  } catch {
    return false;
  }
  if (!["/curseforge/search", "/curseforge/files", "/curseforge/download-url"].includes(url.pathname)) return false;
  if (req.method === "OPTIONS") {
    res.writeHead(204, {
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Methods": "GET, OPTIONS",
    });
    res.end();
    return true;
  }
  if (req.method === "GET" && url.pathname === "/curseforge/files") {
    void files(req, res, url);
    return true;
  }
  if (req.method === "GET" && url.pathname === "/curseforge/download-url") {
    void downloadUrl(req, res, url);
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
