// Generates transparent PNG icons, multi-resolution Windows .ico files, theme icon packs,
// and rasterized banner/social preview PNGs via headless Chrome Canvas rendering.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const CHROME_CANDIDATES = [
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
];
const BROWSER = CHROME_CANDIDATES.find((p) => fs.existsSync(p));
if (!BROWSER) throw new Error("No headless Chromium/Edge binary found for rasterization");

const THEME_PALETTES = {
  beige: { bg0: "#0B132B", bg1: "#1E295E", bg2: "#4C1D95", rim: "#E2E8F0", t1: "#60A5FA", t2: "#818CF8", t3: "#A78BFA", t4: "#E2E8F0" },
  obsidian: { bg0: "#090D16", bg1: "#1E293B", bg2: "#334155", rim: "#CBD5E1", t1: "#94A3B8", t2: "#64748B", t3: "#A78BFA", t4: "#F8FAFC" },
  cobalt: { bg0: "#0A192F", bg1: "#1D4ED8", bg2: "#312E81", rim: "#BFDBFE", t1: "#38BDF8", t2: "#60A5FA", t3: "#818CF8", t4: "#EFF6FF" },
  purple: { bg0: "#170B2B", bg1: "#4C1D95", bg2: "#7E22CE", rim: "#DDD6FE", t1: "#C084FC", t2: "#A855F7", t3: "#818CF8", t4: "#F5F3FF" },
  teal: { bg0: "#071E26", bg1: "#0F766E", bg2: "#1E3A8A", rim: "#A5F3FC", t1: "#2DD4BF", t2: "#38BDF8", t3: "#818CF8", t4: "#ECFEFF" },
  frost: { bg0: "#1E293B", bg1: "#475569", bg2: "#6366F1", rim: "#F8FAFC", t1: "#BAE6FD", t2: "#93C5FD", t3: "#C4B5FD", t4: "#FFFFFF" },
  rose: { bg0: "#240B1F", bg1: "#831843", bg2: "#581C87", rim: "#FBCFE8", t1: "#F472B6", t2: "#C084FC", t3: "#818CF8", t4: "#FDF2F8" },
  orange: { bg0: "#1F1209", bg1: "#9A3412", bg2: "#4C1D95", rim: "#FED7AA", t1: "#FB923C", t2: "#FBBF24", t3: "#A78BFA", t4: "#FFF7ED" },
  cerulean: { bg0: "#081C3A", bg1: "#0284C7", bg2: "#4338CA", rim: "#BAE6FD", t1: "#38BDF8", t2: "#60A5FA", t3: "#A5B4FC", t4: "#F0F9FF" },
  black: { bg0: "#05070E", bg1: "#111827", bg2: "#311B6B", rim: "#CBD5E1", t1: "#60A5FA", t2: "#818CF8", t3: "#A855F7", t4: "#E2E8F0" },
};

const bannerSvg = fs.readFileSync(path.join(ROOT, "assets/branding/glassdock-banner.svg"), "utf8");
const socialSvg = fs.readFileSync(path.join(ROOT, "assets/branding/glassdock-social-preview.svg"), "utf8");

function buildHtml() {
  const payload = JSON.stringify({ palettes: THEME_PALETTES, bannerSvg, socialSvg });
  return `<!DOCTYPE html><html><head><meta charset="utf-8"></head><body style="margin:0;background:transparent">
<script>
const { palettes, bannerSvg, socialSvg } = ${payload};
function roundRectPath(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}
function drawIcon(size, pal) {
  const c = document.createElement("canvas");
  c.width = size; c.height = size;
  const ctx = c.getContext("2d");
  const s = size / 1024;
  ctx.scale(s, s);
  ctx.clearRect(0, 0, 1024, 1024);

  roundRectPath(ctx, 76, 76, 872, 872, 212);
  const bg = ctx.createLinearGradient(120, 80, 904, 944);
  bg.addColorStop(0, pal.bg0);
  bg.addColorStop(0.52, pal.bg1);
  bg.addColorStop(1, pal.bg2);
  ctx.fillStyle = bg;
  ctx.fill();

  const glow1 = ctx.createRadialGradient(260, 220, 20, 260, 220, 520);
  glow1.addColorStop(0, "rgba(56,189,248,0.42)");
  glow1.addColorStop(1, "rgba(11,19,43,0)");
  ctx.fillStyle = glow1;
  ctx.fill();

  const glow2 = ctx.createRadialGradient(790, 800, 20, 790, 800, 500);
  glow2.addColorStop(0, "rgba(168,85,247,0.5)");
  glow2.addColorStop(1, "rgba(30,27,75,0)");
  ctx.fillStyle = glow2;
  ctx.fill();

  ctx.strokeStyle = pal.rim;
  ctx.globalAlpha = 0.85;
  ctx.lineWidth = 14;
  ctx.stroke();
  ctx.globalAlpha = 1;

  // Floating glass prism facet
  roundRectPath(ctx, 258, 206, 508, 328, 88);
  const pg = ctx.createLinearGradient(258, 206, 766, 534);
  pg.addColorStop(0, "rgba(248,250,252,0.52)");
  pg.addColorStop(0.5, "rgba(147,197,253,0.22)");
  pg.addColorStop(1, "rgba(196,181,253,0.10)");
  ctx.fillStyle = pg;
  ctx.fill();
  ctx.strokeStyle = "rgba(255,255,255,0.68)";
  ctx.lineWidth = 8;
  ctx.stroke();

  // Glass refraction diagonal streak
  ctx.save();
  roundRectPath(ctx, 258, 206, 508, 328, 88);
  ctx.clip();
  ctx.fillStyle = "rgba(255,255,255,0.14)";
  ctx.beginPath();
  ctx.moveTo(294, 534);
  ctx.lineTo(574, 206);
  ctx.lineTo(672, 206);
  ctx.lineTo(392, 534);
  ctx.closePath();
  ctx.fill();
  ctx.restore();

  // Floating GlassDock bar
  roundRectPath(ctx, 158, 592, 708, 222, 111);
  const dg = ctx.createLinearGradient(158, 592, 866, 814);
  dg.addColorStop(0, "rgba(248,250,252,0.34)");
  dg.addColorStop(1, "rgba(221,214,254,0.22)");
  ctx.fillStyle = dg;
  ctx.fill();
  ctx.strokeStyle = "rgba(255,255,255,0.85)";
  ctx.lineWidth = 10;
  ctx.stroke();

  const tiles = [
    [220, 118, pal.t1],
    [378, 118, pal.t2],
    [536, 118, pal.t3],
    [694, 110, pal.t4],
  ];
  for (const [tx, tw, col] of tiles) {
    roundRectPath(ctx, tx, 644, tw, 118, 34);
    ctx.fillStyle = col;
    ctx.fill();
    ctx.strokeStyle = "rgba(255,255,255,0.62)";
    ctx.lineWidth = 4;
    ctx.stroke();
  }
  roundRectPath(ctx, 468, 782, 88, 12, 6);
  ctx.fillStyle = "rgba(248,250,252,0.92)";
  ctx.fill();

  return c.toDataURL("image/png");
}

function drawCapsule(size, pal) {
  const c = document.createElement("canvas");
  c.width = size; c.height = size;
  const ctx = c.getContext("2d");
  const s = size / 256;
  ctx.scale(s, s);
  ctx.clearRect(0, 0, 256, 256);

  roundRectPath(ctx, 16, 78, 224, 100, 50);
  const bg = ctx.createLinearGradient(16, 78, 240, 178);
  bg.addColorStop(0, pal.bg0);
  bg.addColorStop(0.55, pal.bg1);
  bg.addColorStop(1, pal.bg2);
  ctx.fillStyle = bg;
  ctx.fill();
  ctx.strokeStyle = pal.rim;
  ctx.lineWidth = 4;
  ctx.stroke();

  roundRectPath(ctx, 32, 92, 192, 32, 16);
  ctx.fillStyle = "rgba(255,255,255,0.16)";
  ctx.fill();

  const cols = [pal.t1, pal.t2, pal.t3, pal.t4];
  cols.forEach((col, i) => {
    roundRectPath(ctx, 36 + i * 48, 114, 40, 40, 12);
    ctx.fillStyle = col;
    ctx.fill();
    ctx.strokeStyle = "rgba(255,255,255,0.55)";
    ctx.lineWidth = 1.5;
    ctx.stroke();
  });
  return c.toDataURL("image/png");
}

function svgToPng(svg, w, h) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      const c = document.createElement("canvas");
      c.width = w; c.height = h;
      const ctx = c.getContext("2d");
      ctx.clearRect(0, 0, w, h);
      ctx.drawImage(img, 0, 0, w, h);
      resolve(c.toDataURL("image/png"));
    };
    img.onerror = reject;
    img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
  });
}

(async () => {
  const out = { rootSizes: {}, msix: {}, appIcons: {}, themes: {}, marketing: {} };
  for (const sz of [16, 24, 30, 32, 44, 48, 50, 64, 71, 89, 107, 128, 142, 150, 256, 284, 310, 512, 1024]) {
    out.rootSizes[sz] = drawIcon(sz, palettes.beige);
  }
  for (const [id, pal] of Object.entries(palettes)) {
    out.appIcons[id] = drawIcon(256, pal);
    out.appIcons[id + "-capsule"] = drawCapsule(256, pal);
    out.themes[id] = {
      "32": drawIcon(32, pal),
      "128": drawIcon(128, pal),
      "256": drawIcon(256, pal),
      "512": drawIcon(512, pal),
    };
  }
  out.marketing.banner = await svgToPng(bannerSvg, 1280, 360);
  out.marketing.social = await svgToPng(socialSvg, 1280, 640);

  const pre = document.createElement("pre");
  pre.id = "gd-result";
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
</script>
</body></html>`;
}

function pngFromDataUrl(dataUrl) {
  return Buffer.from(dataUrl.replace(/^data:image\/png;base64,/, ""), "base64");
}

function packIco(pngBuffersWithSizes) {
  const count = pngBuffersWithSizes.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(count, 4);

  const entries = Buffer.alloc(16 * count);
  let offset = 6 + 16 * count;
  const chunks = [header, entries];
  pngBuffersWithSizes.forEach(({ size, buf }, idx) => {
    const dim = size >= 256 ? 0 : size;
    const pos = idx * 16;
    entries.writeUInt8(dim, pos + 0);
    entries.writeUInt8(dim, pos + 1);
    entries.writeUInt8(0, pos + 2);
    entries.writeUInt8(0, pos + 3);
    entries.writeUInt16LE(1, pos + 4);
    entries.writeUInt16LE(32, pos + 6);
    entries.writeUInt32LE(buf.length, pos + 8);
    entries.writeUInt32LE(offset, pos + 12);
    offset += buf.length;
    chunks.push(buf);
  });
  return Buffer.concat(chunks);
}

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "gd-brand-"));
try {
  const htmlPath = path.join(tmpDir, "render.html");
  fs.writeFileSync(htmlPath, buildHtml(), "utf8");
  const dom = execFileSync(
    BROWSER,
    ["--headless=new", "--disable-gpu", "--virtual-time-budget=4000", "--dump-dom", pathToFileURL(htmlPath).href],
    { maxBuffer: 64 * 1024 * 1024, encoding: "utf8" },
  );
  const m = dom.match(/<pre id="gd-result">([\s\S]*?)<\/pre>/);
  if (!m) throw new Error("Failed to extract rendered PNG data from headless Chromium DOM");
  const data = JSON.parse(m[1].replace(/&amp;/g, "&"));

  const writePng = (relPath, dataUrl) => {
    const outPath = path.join(ROOT, relPath);
    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    const buf = pngFromDataUrl(dataUrl);
    fs.writeFileSync(outPath, buf);
    return buf;
  };

  // Marketing assets
  writePng("assets/branding/glassdock-logo-512.png", data.rootSizes[512]);
  writePng("assets/branding/glassdock-logo-1024.png", data.rootSizes[1024]);
  writePng("assets/branding/glassdock-banner.png", data.marketing.banner);
  writePng("assets/branding/glassdock-social-preview.png", data.marketing.social);

  // Root Tauri icons & MSIX tiles
  writePng("src-tauri/icons/32x32.png", data.rootSizes[32]);
  writePng("src-tauri/icons/64x64.png", data.rootSizes[64]);
  writePng("src-tauri/icons/128x128.png", data.rootSizes[128]);
  writePng("src-tauri/icons/128x128@2x.png", data.rootSizes[256]);
  writePng("src-tauri/icons/icon.png", data.rootSizes[512]);
  writePng("src-tauri/icons/Square30x30Logo.png", data.rootSizes[30]);
  writePng("src-tauri/icons/Square44x44Logo.png", data.rootSizes[44]);
  writePng("src-tauri/icons/Square71x71Logo.png", data.rootSizes[71]);
  writePng("src-tauri/icons/Square89x89Logo.png", data.rootSizes[89]);
  writePng("src-tauri/icons/Square107x107Logo.png", data.rootSizes[107]);
  writePng("src-tauri/icons/Square142x142Logo.png", data.rootSizes[142]);
  writePng("src-tauri/icons/Square150x150Logo.png", data.rootSizes[150]);
  writePng("src-tauri/icons/Square284x284Logo.png", data.rootSizes[284]);
  writePng("src-tauri/icons/Square310x310Logo.png", data.rootSizes[310]);
  writePng("src-tauri/icons/StoreLogo.png", data.rootSizes[50]);

  const rootIco = packIco([16, 24, 32, 48, 64, 128, 256].map((sz) => ({ size: sz, buf: pngFromDataUrl(data.rootSizes[sz]) })));
  fs.writeFileSync(path.join(ROOT, "src-tauri/icons/icon.ico"), rootIco);

  // Public app-icons & theme icon packs
  for (const [id, t] of Object.entries(data.themes)) {
    writePng(`public/app-icons/${id}.png`, data.appIcons[id]);
    writePng(`public/app-icons/${id}-capsule.png`, data.appIcons[`${id}-capsule`]);
    const p32 = writePng(`src-tauri/icons/themes/${id}/32x32.png`, t["32"]);
    const p128 = writePng(`src-tauri/icons/themes/${id}/128x128.png`, t["128"]);
    const p256 = writePng(`src-tauri/icons/themes/${id}/256x256.png`, t["256"]);
    writePng(`src-tauri/icons/themes/${id}/512x512.png`, t["512"]);
    const ico = packIco([
      { size: 32, buf: p32 },
      { size: 128, buf: p128 },
      { size: 256, buf: p256 },
    ]);
    fs.writeFileSync(path.join(ROOT, `src-tauri/icons/themes/${id}/icon.ico`), ico);
  }
  console.log("Generated GlassDock branding PNGs and multi-resolution ICOs cleanly.");
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
