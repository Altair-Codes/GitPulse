import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { execFileSync } from "node:child_process";

const ICONS_DIR = path.resolve(process.cwd(), "src-tauri/icons");
fs.mkdirSync(ICONS_DIR, { recursive: true });

// CRC32 lookup table for PNG chunks
const CRC_TABLE = new Uint32Array(256);
for (let n = 0; n < 256; n += 1) {
  let c = n;
  for (let k = 0; k < 8; k += 1) {
    c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  CRC_TABLE[n] = c >>> 0;
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i += 1) {
    c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makeChunk(type, data) {
  const typeBytes = Buffer.from(type, "ascii");
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const crcBuf = Buffer.concat([typeBytes, data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(crcBuf), 0);
  return Buffer.concat([len, typeBytes, data, crc]);
}

function encodePng(width, height, rgba) {
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y += 1) {
    const rowStart = y * (stride + 1);
    raw[rowStart] = 0; // filter None
    rgba.copy(raw, rowStart + 1, y * stride, (y + 1) * stride);
  }
  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    signature,
    makeChunk("IHDR", ihdr),
    makeChunk("IDAT", compressed),
    makeChunk("IEND", Buffer.alloc(0)),
  ]);
}

function distToSegment(px, py, ax, ay, bx, by) {
  const vx = bx - ax;
  const vy = by - ay;
  const wx = px - ax;
  const wy = py - ay;
  const lenSq = vx * vx + vy * vy;
  if (lenSq === 0) return Math.hypot(px - ax, py - ay);
  const t = Math.max(0, Math.min(1, (wx * vx + wy * vy) / lenSq));
  return Math.hypot(px - (ax + t * vx), py - (ay + t * vy));
}

function roundedBoxSdf(px, py, cx, cy, halfW, halfH, r) {
  const dx = Math.abs(px - cx) - halfW + r;
  const dy = Math.abs(py - cy) - halfH + r;
  return Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) + Math.min(Math.max(dx, dy), 0) - r;
}

function smoothstep(edge0, edge1, x) {
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

function blendOver(dst, idx, r, g, b, a) {
  if (a <= 0) return;
  const sa = a / 255;
  const da = dst[idx + 3] / 255;
  const outA = sa + da * (1 - sa);
  if (outA <= 0) return;
  dst[idx] = Math.round((r * sa + dst[idx] * da * (1 - sa)) / outA);
  dst[idx + 1] = Math.round((g * sa + dst[idx + 1] * da * (1 - sa)) / outA);
  dst[idx + 2] = Math.round((b * sa + dst[idx + 2] * da * (1 - sa)) / outA);
  dst[idx + 3] = Math.round(outA * 255);
}

/**
 * Render GitPulse app icon or monochrome tray icon using analytical SDF + 4x4 SSAA
 */
function renderIcon(size, { templateMode = false } = {}) {
  const buf = Buffer.alloc(size * size * 4);
  const aa = 4;
  const invAa = 1 / (aa * aa);

  const pulsePts = [
    [0.19, 0.54],
    [0.34, 0.54],
    [0.44, 0.28],
    [0.56, 0.72],
    [0.67, 0.43],
    [0.81, 0.43],
  ];

  const nodes = [
    [0.19, 0.54, 0.055],
    [0.81, 0.43, 0.055],
    [0.56, 0.72, 0.042],
  ];

  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      let accR = 0;
      let accG = 0;
      let accB = 0;
      let accA = 0;

      for (let sy = 0; sy < aa; sy += 1) {
        for (let sx = 0; sx < aa; sx += 1) {
          const u = (x + (sx + 0.5) / aa) / size;
          const v = (y + (sy + 0.5) / aa) / size;

          if (templateMode) {
            // Crisp monochrome tray template icon: rounded squircle frame + pulse stroke
            const outerSdf = roundedBoxSdf(u, v, 0.5, 0.5, 0.42, 0.42, 0.14);
            const innerSdf = roundedBoxSdf(u, v, 0.5, 0.5, 0.34, 0.34, 0.09);
            const frameAlpha =
              outerSdf < 0 && innerSdf > 0 ? 1 : 0;

            let minLineDist = 999;
            for (let i = 0; i < pulsePts.length - 1; i += 1) {
              const d = distToSegment(
                u,
                v,
                pulsePts[i][0],
                pulsePts[i][1],
                pulsePts[i + 1][0],
                pulsePts[i + 1][1]
              );
              if (d < minLineDist) minLineDist = d;
            }
            const strokeAlpha = minLineDist <= 0.045 ? 1 : 0;
            const alpha = Math.max(frameAlpha, strokeAlpha);
            accA += alpha * 255;
            // Pure black RGB for macOS template tinting
            accR += 0;
            accG += 0;
            accB += 0;
          } else {
            // Full color GitPulse icon: dark slate squircle + crisp 1px inner rim + teal pulse + commit nodes
            const boxDist = roundedBoxSdf(u, v, 0.5, 0.5, 0.44, 0.44, 0.125);
            if (boxDist <= 0.008) {
              const bgCover = 1 - smoothstep(-0.006, 0.006, boxDist);
              // Subtle vertical tone shift (clean, non-garish Linear-like slate)
              const t = Math.max(0, Math.min(1, v));
              let r = 24 - t * 8;
              let g = 29 - t * 8;
              let b = 38 - t * 8;

              // Subtle top-inner specular rim
              if (boxDist > -0.022 && boxDist <= 0) {
                const rim = (1 - t) * 0.22;
                r = r + (255 - r) * rim;
                g = g + (255 - g) * rim;
                b = b + (255 - b) * rim;
              }

              // Subtle grid crosshairs inside squircle
              const gridDist = Math.min(Math.abs(u - 0.5), Math.abs(v - 0.5));
              if (gridDist < 0.004 && boxDist < -0.04) {
                r += 10;
                g += 12;
                b += 16;
              }

              // Pulse line
              let minLineDist = 999;
              for (let i = 0; i < pulsePts.length - 1; i += 1) {
                const d = distToSegment(
                  u,
                  v,
                  pulsePts[i][0],
                  pulsePts[i][1],
                  pulsePts[i + 1][0],
                  pulsePts[i + 1][1]
                );
                if (d < minLineDist) minLineDist = d;
              }

              const strokeRadius = 0.036;
              if (minLineDist < strokeRadius + 0.04) {
                // Soft subtle glow under pulse
                const glow = Math.max(0, 1 - minLineDist / 0.09) * 0.26;
                r = r + (34 - r) * glow;
                g = g + (211 - g) * glow;
                b = b + (168 - b) * glow;
              }
              if (minLineDist <= strokeRadius) {
                // Emerald-Teal pulse line
                const mix = 1 - smoothstep(strokeRadius - 0.006, strokeRadius, minLineDist);
                r = r + (45 - r) * mix;
                g = g + (212 - g) * mix;
                b = b + (171 - b) * mix;
              }

              // Commit nodes (outer ring + bright center)
              for (const [nx, ny, nr] of nodes) {
                const nd = Math.hypot(u - nx, v - ny);
                if (nd <= nr) {
                  r = 236;
                  g = 253;
                  b = 247;
                } else if (nd <= nr + 0.022) {
                  r = 45;
                  g = 212;
                  b = 171;
                }
              }

              accR += r * bgCover;
              accG += g * bgCover;
              accB += b * bgCover;
              accA += 255 * bgCover;
            }
          }
        }
      }

      const idx = (y * size + x) * 4;
      const avgA = accA * invAa;
      if (avgA > 0.5) {
        if (templateMode) {
          buf[idx] = 0;
          buf[idx + 1] = 0;
          buf[idx + 2] = 0;
          buf[idx + 3] = Math.round(avgA);
        } else {
          const factor = 255 / avgA;
          buf[idx] = Math.min(255, Math.round(accR * invAa * factor));
          buf[idx + 1] = Math.min(255, Math.round(accG * invAa * factor));
          buf[idx + 2] = Math.min(255, Math.round(accB * invAa * factor));
          buf[idx + 3] = Math.min(255, Math.round(avgA));
        }
      }
    }
  }

  return encodePng(size, size, buf);
}

/**
 * Render macOS monochrome tray template icon (24x22 pt logical canvas)
 * Frameless GitPulse pulse + commit node silhouette using analytical SDF + 8x8 SSAA
 */
function renderTrayTemplateIcon(scale = 1) {
  const W = 24;
  const H = 22;
  const width = Math.round(W * scale);
  const height = Math.round(H * scale);
  const buf = Buffer.alloc(width * height * 4);
  const aa = 8;
  const invAa = 1 / (aa * aa);

  const pulsePts = [
    [6.45, 11.0],
    [7.8, 11.0],
    [10.35, 4.35],
    [13.65, 17.65],
    [16.2, 11.0],
    [17.7, 11.0],
  ];

  const leftNode = { x: 4.4, y: 11.0, rOuter: 2.25, rInner: 0.95 };
  const rightNode = { x: 19.6, y: 11.0, r: 2.15 };
  const halfStroke = 0.9;

  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      let accA = 0;

      for (let sy = 0; sy < aa; sy += 1) {
        for (let sx = 0; sx < aa; sx += 1) {
          const px = ((x + (sx + 0.5) / aa) / width) * W;
          const py = ((y + (sy + 0.5) / aa) / height) * H;

          const dLeft = Math.hypot(px - leftNode.x, py - leftNode.y);
          if (dLeft < leftNode.rInner) {
            continue;
          }

          let inside = dLeft <= leftNode.rOuter;
          if (!inside) {
            const dRight = Math.hypot(px - rightNode.x, py - rightNode.y);
            if (dRight <= rightNode.r) {
              inside = true;
            }
          }

          if (!inside) {
            let minLineDist = 999;
            for (let i = 0; i < pulsePts.length - 1; i += 1) {
              const d = distToSegment(
                px,
                py,
                pulsePts[i][0],
                pulsePts[i][1],
                pulsePts[i + 1][0],
                pulsePts[i + 1][1]
              );
              if (d < minLineDist) minLineDist = d;
            }
            if (minLineDist <= halfStroke) {
              inside = true;
            }
          }

          if (inside) {
            accA += 255;
          }
        }
      }

      const idx = (y * width + x) * 4;
      const avgA = accA * invAa;
      if (avgA > 0.5) {
        buf[idx] = 0;
        buf[idx + 1] = 0;
        buf[idx + 2] = 0;
        buf[idx + 3] = Math.min(255, Math.round(avgA));
      }
    }
  }

  return encodePng(width, height, buf);
}

// Build Windows ICO containing 16, 32, 48, 256 PNG frames
function buildIco(frames) {
  const count = frames.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // ICO type
  header.writeUInt16LE(count, 4);

  const dirEntries = [];
  let offset = 6 + count * 16;
  for (const { size, png } of frames) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4); // planes
    entry.writeUInt16LE(32, 6); // bpp
    entry.writeUInt32LE(png.length, 8);
    entry.writeUInt32LE(offset, 12);
    dirEntries.push(entry);
    offset += png.length;
  }

  return Buffer.concat([header, ...dirEntries, ...frames.map((f) => f.png)]);
}

// Build macOS ICNS directly with PNG chunks (compatible everywhere + fallback if iconutil unavailable)
function buildIcnsFallback(entries) {
  const chunks = [];
  let totalLen = 8;
  for (const { type, png } of entries) {
    const chunkLen = 8 + png.length;
    const hdr = Buffer.alloc(8);
    hdr.write(type, 0, 4, "ascii");
    hdr.writeUInt32BE(chunkLen, 4);
    chunks.push(hdr, png);
    totalLen += chunkLen;
  }
  const fileHdr = Buffer.alloc(8);
  fileHdr.write("icns", 0, 4, "ascii");
  fileHdr.writeUInt32BE(totalLen, 4);
  return Buffer.concat([fileHdr, ...chunks]);
}

const p16 = renderIcon(16);
const p32 = renderIcon(32);
const p48 = renderIcon(48);
const p128 = renderIcon(128);
const p256 = renderIcon(256);
const p512 = renderIcon(512);

fs.writeFileSync(path.join(ICONS_DIR, "32x32.png"), p32);
fs.writeFileSync(path.join(ICONS_DIR, "128x128.png"), p128);
fs.writeFileSync(path.join(ICONS_DIR, "128x128@2x.png"), p256);
fs.writeFileSync(path.join(ICONS_DIR, "icon.png"), p512);

// Tray icons (monochrome template 24x22pt for macOS + colored 32x32 for Windows/fallback)
fs.writeFileSync(path.join(ICONS_DIR, "trayTemplate.png"), renderTrayTemplateIcon(1));
fs.writeFileSync(path.join(ICONS_DIR, "trayTemplate@2x.png"), renderTrayTemplateIcon(2));
fs.writeFileSync(path.join(ICONS_DIR, "tray-color.png"), p32);

// ICO
const icoBuf = buildIco([
  { size: 16, png: p16 },
  { size: 32, png: p32 },
  { size: 48, png: p48 },
  { size: 256, png: p256 },
]);
fs.writeFileSync(path.join(ICONS_DIR, "icon.ico"), icoBuf);

// ICNS
const icnsBuf = buildIcnsFallback([
  { type: "icp4", png: p16 },
  { type: "icp5", png: p32 },
  { type: "ic07", png: p128 },
  { type: "ic08", png: p256 },
  { type: "ic09", png: p512 },
]);
fs.writeFileSync(path.join(ICONS_DIR, "icon.icns"), icnsBuf);

// Try macOS iconutil if available for canonical Apple ICNS
try {
  if (process.platform === "darwin") {
    const iconsetDir = path.join(ICONS_DIR, "GitPulse.iconset");
    fs.mkdirSync(iconsetDir, { recursive: true });
    fs.writeFileSync(path.join(iconsetDir, "icon_16x16.png"), p16);
    fs.writeFileSync(path.join(iconsetDir, "icon_16x16@2x.png"), p32);
    fs.writeFileSync(path.join(iconsetDir, "icon_32x32.png"), p32);
    fs.writeFileSync(path.join(iconsetDir, "icon_32x32@2x.png"), renderIcon(64));
    fs.writeFileSync(path.join(iconsetDir, "icon_128x128.png"), p128);
    fs.writeFileSync(path.join(iconsetDir, "icon_128x128@2x.png"), p256);
    fs.writeFileSync(path.join(iconsetDir, "icon_256x256.png"), p256);
    fs.writeFileSync(path.join(iconsetDir, "icon_256x256@2x.png"), p512);
    fs.writeFileSync(path.join(iconsetDir, "icon_512x512.png"), p512);
    execFileSync("iconutil", ["-c", "icns", iconsetDir, "-o", path.join(ICONS_DIR, "icon.icns")]);
    fs.rmSync(iconsetDir, { recursive: true, force: true });
  }
} catch {
  // Fallback ICNS already written above
}

console.log("Generated GitPulse icons in", ICONS_DIR);
