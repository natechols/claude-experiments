<script>
  import { onMount, onDestroy, tick } from 'svelte';
  import init, { process_audio } from './pkg/tune_everything.js';

  // ── Fixed constants ───────────────────────────────────────────────────────
  const BIN_PX     = 2;    // pixels per frequency bin
  const PLT_MARGIN = 20;   // plot inset from each canvas edge (canvas = plot + 40)

  // Note names for the 12 pitch classes, starting at C.
  const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

  // ── Dynamic sizing (recomputed on mount / resize) ─────────────────────────
  let PLOT_W  = 0;
  let PLOT_H  = 0;
  let CANVAS_W = 0;
  let CANVAS_H = 0;
  let NUM_BINS = 0;

  function computeSizes() {
    const vpW = window.innerWidth  - 80;
    const vpH = window.innerHeight - 160;
    const maxPlotW = Math.max(vpW - 40, 40);
    const maxPlotH = Math.max(vpH - 40, 48);
    PLOT_H   = Math.floor(maxPlotH / 12) * 12;
    PLOT_W   = maxPlotW;
    CANVAS_W = PLOT_W + 40;
    CANVAS_H = PLOT_H + 40;
    NUM_BINS = PLOT_H / BIN_PX;
  }

  // ── Reactive state ───────────────────────────────────────────────────────
  let referenceA   = 440;    // A4 reference pitch in Hz       (integer)
  let windowMs     = 10;     // sampling window in ms          (integer)
  let filterCutoff = 0.001;  // filter threshold fraction      (float)
  let fittingWidth = 1;      // parabola neighbours N          (integer, 0 = off)
  let micActive    = false;
  let error        = null;
  let wasmReady    = false;
  let settingsOpen = false;

  // ── Canvas / pixel buffer ─────────────────────────────────────────────────
  let canvas;
  let ctx;
  let pixelBuf;
  let imageData;

  function initBuffer() {
    imageData = ctx.createImageData(PLOT_W, PLOT_H);
    pixelBuf  = imageData.data;
    pixelBuf.fill(0);
    for (let i = 3; i < pixelBuf.length; i += 4) pixelBuf[i] = 255;
    ctx.fillStyle = '#000';
    ctx.fillRect(0, 0, CANVAS_W, CANVAS_H);
    ctx.putImageData(imageData, PLT_MARGIN, PLT_MARGIN);
    drawOverlay();
  }

  // ── Second markers ────────────────────────────────────────────────────────
  let secondMarkers = [];
  let lastSecond    = -1;

  // ── Audio objects ─────────────────────────────────────────────────────────
  let breakPending     = 0;
  let hasStartedBefore = false;
  let audioCtx    = null;
  let analyser    = null;
  let stream      = null;
  let rafId       = null;
  let lastFrameMs = 0;

  // ── WASM init ─────────────────────────────────────────────────────────────
  init()
    .then(() => { wasmReady = true; })
    .catch(e  => { error = 'Failed to load WASM: ' + e.message; });

  onMount(() => {
    ctx = canvas.getContext('2d');
    computeSizes();
    initBuffer();
    window.addEventListener('resize', onResize);
  });

  onDestroy(() => {
    stopMic();
    window.removeEventListener('resize', onResize);
  });

  async function onResize() {
    computeSizes();
    await tick();
    secondMarkers = [];
    lastSecond    = -1;
    initBuffer();
  }

  // ── HSV → RGB ─────────────────────────────────────────────────────────────
  function hsvToRgb(h, s, v) {
    const c = v * s;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = v - c;
    let r, g, b;
    if      (h <  60) { r = c; g = x; b = 0; }
    else if (h < 120) { r = x; g = c; b = 0; }
    else if (h < 180) { r = 0; g = c; b = x; }
    else if (h < 240) { r = 0; g = x; b = c; }
    else if (h < 300) { r = x; g = 0; b = c; }
    else              { r = c; g = 0; b = x; }
    return [
      Math.round((r + m) * 255),
      Math.round((g + m) * 255),
      Math.round((b + m) * 255),
    ];
  }

  // ── Scroll + new column ───────────────────────────────────────────────────
  function addColumn(bins, nowMs) {
    secondMarkers = secondMarkers
      .map(m => ({ ...m, x: m.x - 1 }))
      .filter(m => m.x >= 0);

    const sec = Math.floor(nowMs / 5000);
    if (sec !== lastSecond) {
      lastSecond = sec;
      const d  = new Date();
      const mm = String(d.getMinutes()).padStart(2, '0');
      const ss = String(d.getSeconds()).padStart(2, '0');
      secondMarkers.push({ x: PLOT_W - 1, label: `${mm}:${ss}` });
    }

    const rowBytes = PLOT_W * 4;
    for (let y = 0; y < PLOT_H; y++) {
      const rowStart = y * rowBytes;
      pixelBuf.copyWithin(rowStart, rowStart + 4, rowStart + rowBytes);
    }

    const x = PLOT_W - 1;
    for (let bin = 0; bin < NUM_BINS; bin++) {
      const intensity = bins[bin] ?? 0;
      const hue = (bin / NUM_BINS) * 360;
      const [r, g, b] = hsvToRgb(hue, 1.0, intensity);
      for (let p = 0; p < BIN_PX; p++) {
        const py  = PLOT_H - 1 - (bin * BIN_PX + p);
        if (py < 0) continue;
        const idx = (py * PLOT_W + x) * 4;
        pixelBuf[idx]     = r;
        pixelBuf[idx + 1] = g;
        pixelBuf[idx + 2] = b;
      }
    }

    ctx.putImageData(imageData, PLT_MARGIN, PLT_MARGIN);
    drawOverlay();
  }

  // ── Overlay ───────────────────────────────────────────────────────────────
  function drawOverlay() {
    ctx.save();

    const px = PLT_MARGIN;
    const py = PLT_MARGIN;

    // Note reference lines.
    ctx.font         = '11px monospace';
    ctx.textBaseline = 'bottom';
    ctx.textAlign    = 'left';

    for (let i = 0; i < 12; i++) {
      const frac = i / 12;
      const y    = py + Math.round(PLOT_H - frac * PLOT_H) + 0.5;
      ctx.strokeStyle = 'rgba(255,255,255,0.55)';
      ctx.lineWidth   = 1;
      ctx.beginPath();
      ctx.moveTo(px, y);
      ctx.lineTo(px + PLOT_W, y);
      ctx.stroke();
      ctx.fillStyle = 'rgba(255,255,255,0.85)';
      ctx.fillText(NOTE_NAMES[i], px + 4, y - 1);
    }

    // Top boundary (C one octave up).
    ctx.strokeStyle = 'rgba(255,255,255,0.55)';
    ctx.lineWidth   = 1;
    ctx.beginPath();
    ctx.moveTo(px, py + 0.5);
    ctx.lineTo(px + PLOT_W, py + 0.5);
    ctx.stroke();
    ctx.fillStyle = 'rgba(255,255,255,0.85)';
    ctx.fillText('C', px + 4, py + 12);

    // Five-second markers + timestamps.
    ctx.fillStyle = '#000';
    ctx.fillRect(0, py + PLOT_H, CANVAS_W, PLT_MARGIN);

    ctx.font         = '10px monospace';
    ctx.textAlign    = 'center';
    ctx.textBaseline = 'top';

    for (const { x, label } of secondMarkers) {
      const cx = px + x;
      ctx.strokeStyle = 'rgba(160,160,160,0.3)';
      ctx.lineWidth   = 1;
      ctx.beginPath();
      ctx.moveTo(cx + 0.5, py);
      ctx.lineTo(cx + 0.5, py + PLOT_H);
      ctx.stroke();
      ctx.fillStyle = 'rgba(180,180,180,0.75)';
      ctx.fillText(label, cx, py + PLOT_H + 5);
    }

    ctx.restore();
  }

  // ── Mic control ───────────────────────────────────────────────────────────
  async function startMic() {
    if (!wasmReady) { error = 'WASM not ready yet.'; return; }
    error = null;
    try {
      stream   = await navigator.mediaDevices.getUserMedia({ audio: true, video: false });
      audioCtx = new AudioContext();

      const sampleRate    = audioCtx.sampleRate;
      const samplesNeeded = Math.ceil(sampleRate * windowMs / 1000);
      const fftSize       = Math.max(2048, 1 << Math.ceil(Math.log2(samplesNeeded)));

      analyser         = audioCtx.createAnalyser();
      analyser.fftSize = fftSize;
      audioCtx.createMediaStreamSource(stream).connect(analyser);

      micActive        = true;
      lastFrameMs      = 0;
      lastSecond       = -1;
      secondMarkers    = [];
      breakPending     = hasStartedBefore ? 40 : 0;
      hasStartedBefore = true;
      rafId            = requestAnimationFrame(onFrame);
    } catch (e) {
      error = e.message;
    }
  }

  function stopMic() {
    if (rafId !== null) { cancelAnimationFrame(rafId); rafId = null; }
    stream?.getTracks().forEach(t => t.stop());
    audioCtx?.close();
    stream = audioCtx = analyser = null;
    micActive = false;
  }

  function toggleMic() {
    micActive ? stopMic() : startMic();
  }

  // ── Animation / processing loop ───────────────────────────────────────────
  function onFrame(timestamp) {
    rafId = requestAnimationFrame(onFrame);

    if (timestamp - lastFrameMs < windowMs) return;
    lastFrameMs = timestamp;

    if (breakPending > 0) {
      breakPending--;
      addColumn(new Float32Array(NUM_BINS), timestamp);
      return;
    }

    const samples = new Float32Array(analyser.fftSize);
    analyser.getFloatTimeDomainData(samples);

    const bins = process_audio(
      samples,
      audioCtx.sampleRate,
      referenceA,
      NUM_BINS,
      filterCutoff,
      fittingWidth,
    );

    addColumn(bins, timestamp);
  }
</script>

<main>
  <div class="controls">
    <button on:click={toggleMic} class:active={micActive}>
      {micActive ? '■ Stop' : '● Start Mic'}
    </button>

    <button class="settings-toggle" on:click={() => settingsOpen = !settingsOpen}
            aria-expanded={settingsOpen}>
      {settingsOpen ? '✕' : '⚙'}
    </button>

    <div class="settings" class:open={settingsOpen}>
      <label>
        A4
        <div class="stepper">
          <button class="step" on:click={() => referenceA = Math.max(400, referenceA - 1)}>−</button>
          <span class="step-val">{referenceA}</span>
          <button class="step" on:click={() => referenceA = Math.min(480, referenceA + 1)}>+</button>
        </div>
        Hz
      </label>

      <label>
        Window
        <div class="stepper">
          <button class="step" on:click={() => windowMs = Math.max(10, windowMs - 10)}>−</button>
          <span class="step-val">{windowMs}</span>
          <button class="step" on:click={() => windowMs = Math.min(500, windowMs + 10)}>+</button>
        </div>
        ms
      </label>

      <label>
        Filter
        <input type="number" bind:value={filterCutoff} min="0" max="1" step="0.001" />
      </label>

      <label>
        Fit N
        <div class="stepper">
          <button class="step" on:click={() => fittingWidth = Math.max(0, fittingWidth - 1)}>−</button>
          <span class="step-val">{fittingWidth}</span>
          <button class="step" on:click={() => fittingWidth = Math.min(8, fittingWidth + 1)}>+</button>
        </div>
      </label>
    </div>
  </div>

  {#if error}
    <p class="error">{error}</p>
  {/if}

  <canvas bind:this={canvas} width={CANVAS_W} height={CANVAS_H}></canvas>
</main>

<style>
  :global(body) {
    background: #0a0a0a;
    margin: 0;
    padding: 0;
    overflow: hidden;
  }

  main {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 16px;
    gap: 12px;
    font-family: 'Courier New', Courier, monospace;
    height: 100vh;
    box-sizing: border-box;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 20px;
    color: #aaa;
    font-size: 0.85rem;
    flex-shrink: 0;
    flex-wrap: wrap;
    justify-content: center;
  }

  .settings {
    display: flex;
    align-items: center;
    gap: 20px;
    flex-wrap: wrap;
    justify-content: center;
  }

  .settings-toggle { display: none; }

  @media (max-width: 600px) {
    .settings-toggle {
      display: flex;
      align-items: center;
      justify-content: center;
      width: 32px;
      height: 32px;
      padding: 0;
      font-size: 1rem;
    }

    .settings       { display: none; width: 100%; }
    .settings.open  { display: flex; }
  }

  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  button {
    background: #111;
    color: #00ff88;
    border: 1px solid #00ff88;
    border-radius: 4px;
    padding: 6px 16px;
    font-family: inherit;
    font-size: 0.85rem;
    cursor: pointer;
    letter-spacing: 0.05em;
    transition: background 0.1s, color 0.1s;
  }

  button:hover  { background: #0a2a1a; }
  button.active { background: #00ff88; color: #000; border-color: #00ff88; }

  .stepper {
    display: flex;
    align-items: center;
    border: 1px solid #333;
    border-radius: 3px;
    overflow: hidden;
  }

  .step {
    background: #1a1a1a;
    color: #00ff88;
    border: none;
    border-radius: 0;
    padding: 3px 7px;
    font-size: 0.9rem;
    line-height: 1;
    cursor: pointer;
    transition: background 0.1s;
  }

  .step:hover  { background: #0a2a1a; }
  .step:active { background: #003a20; }

  .step-val {
    background: #111;
    color: #00ff88;
    min-width: 36px;
    text-align: center;
    padding: 3px 4px;
    font-size: 0.85rem;
  }

  input[type='number'] {
    background: #1a1a1a;
    color: #00ff88;
    border: 1px solid #333;
    border-radius: 3px;
    padding: 3px 6px;
    width: 64px;
    font-family: inherit;
    font-size: 0.85rem;
  }

  canvas {
    display: block;
    border: 1px solid #222;
    image-rendering: pixelated;
    flex-shrink: 0;
  }

  .error {
    color: #ff5555;
    background: #2a0000;
    border: 1px solid #550000;
    border-radius: 4px;
    padding: 6px 12px;
    font-size: 0.8rem;
    flex-shrink: 0;
  }
</style>
