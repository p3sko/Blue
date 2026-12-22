// Shoots trailer.html without any window.  node render.mjs still 7.5,12 out.png   |   node render.mjs part <from> <to> <file.mp4> [fps] [subframes]
import { createRequire } from 'module'; import { spawn } from 'child_process'; import { execSync } from 'child_process'; import path from 'path'; import fs from 'fs'; import { pathToFileURL } from 'url'
const root = process.env.PLAYWRIGHT || path.join(process.env.APPDATA, 'npm/node_modules/@playwright/mcp/node_modules/')
const { chromium } = createRequire(path.join(root, 'x.js'))('playwright-core')
const here = path.dirname(decodeURI(new URL(import.meta.url).pathname).slice(1))
const shell = path.join(process.env.LOCALAPPDATA, 'ms-playwright'), dir = fs.readdirSync(shell).filter(d => d.startsWith('chromium_headless_shell')).sort().pop()
// The processor does the drawing: the graphics card stays free for the game being played.
const b = await chromium.launch({ executablePath: path.join(shell, dir, 'chrome-headless-shell-win64/chrome-headless-shell.exe'), args: ['--disable-gpu', '--allow-file-access-from-files', '--force-gpu-mem-available-mb=6000', '--disable-checker-imaging', '--disable-partial-raster', '--num-raster-threads=2',
  // One tile per layer: with the default 256 px ones, a turned layer can lose a piece.
  '--default-tile-width=4096', '--default-tile-height=4096', '--max-untiled-layer-width=4096', '--max-untiled-layer-height=4096'] })
const p = await b.newPage({ viewport: { width: 1920, height: 1080 } })
p.on('pageerror', e => { console.error(String(e)); process.exitCode = 1 })
const page = f => p.goto(pathToFileURL(path.join(here, f)).href)
if (process.argv[2] == 'readme') {
  // The README's pictures, one per section of readme.html, into the folder given.
  await page('readme.html'); await p.evaluate(() => document.fonts.ready)
  for (const s of await p.$$('section')) await s.screenshot({ path: path.join(process.argv[3], await s.getAttribute('id') + '.png'), omitBackground: true })
  await b.close(); process.exit()
}
await page('trailer.html'); await p.evaluate(() => window.ready)
const cdp = await p.context().newCDPSession(p)
const shot = async (t, format) => { 
  // Two frames later every tile of every layer is drawn; before that, big 3D layers can miss a piece.
  await p.evaluate(t => new Promise(r => { window.render(t); requestAnimationFrame(() => requestAnimationFrame(r)) }), t); return Buffer.from((await cdp.send('Page.captureScreenshot', { format, ...(format == 'jpeg' ? { quality: 97 } : {}), optimizeForSpeed: true })).data, 'base64') }
const [mode, a, c, d, e, f] = process.argv.slice(2)
if (mode == 'still') { let i = 0; for (const t of a.split(',')) { const s = Date.now(); fs.writeFileSync(`${c}-${String(i++).padStart(2, '0')}.jpg`, await shot(+t, 'jpeg')); console.log(t, Date.now() - s, 'ms') } }
else {
  const fps = +(e || 60), sub = +(f || 1), n0 = Math.round(+a * fps), n1 = Math.round(+c * fps)
  // Subframes over half a frame's time, averaged: the motion blur of a real camera (180 degree shutter).
  const blend = sub > 1 ? `tmix=frames=${sub},select='eq(mod(n\\,${sub})\\,${sub - 1})',setpts=N/${fps}/TB,` : ''
  const vf = ['-vf', blend + 'scale=in_color_matrix=bt601:in_range=pc:out_color_matrix=bt709:out_range=tv', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv']
  const ff = spawn('ffmpeg', ['-y', '-v', 'error', '-threads', '2', '-f', 'image2pipe', '-c:v', 'mjpeg', '-framerate', String(fps * sub), '-i', '-', ...vf, '-r', String(fps), '-c:v', 'libx264', '-crf', '12', '-preset', 'veryfast', '-threads', '2', '-pix_fmt', 'yuv420p', d], { stdio: ['pipe', 'inherit', 'inherit'], windowsHide: true })
  for (let n = n0; n < n1; n++) for (let s = 0; s < sub; s++) { const j = await shot((n + s / sub / 2) / fps, 'jpeg'); if (!ff.stdin.write(j)) await new Promise(r => ff.stdin.once('drain', r)) }
  ff.stdin.end(); await new Promise(r => ff.on('close', r))
}
await b.close()
