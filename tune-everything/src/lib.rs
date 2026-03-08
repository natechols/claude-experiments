use wasm_bindgen::prelude::*;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f32::consts::PI;

/// Process audio samples and return per-bin intensity for a one-octave display.
///
/// Parameters
/// ----------
/// - `samples`         : mono PCM, normalised -1..1
/// - `sample_rate`     : Hz
/// - `reference_a`     : A4 reference frequency in Hz (default 440)
/// - `num_bins`        : output bins (canvas plot-height / 2)
/// - `filter_cutoff`   : fraction of peak below which bins are zeroed (0.001 = 0.1 %)
/// - `parabola_width`  : N neighbours on each side used for peak detection.
///                       N=0 → skip interpolation, map every FFT bin directly.
///                       N≥1 → a bin qualifies as a peak only when it exceeds
///                       all N neighbours on each side; the true peak frequency
///                       is then estimated by a 3-point parabolic fit through
///                       (k-1, k, k+1).
///
/// Returns `num_bins` floats in [0, 1].  Index 0 = C (bottom), n-1 = just
/// below C one octave higher (top).  All octaves are collapsed into one.
#[wasm_bindgen]
pub fn process_audio(
    samples: &[f32],
    sample_rate: f32,
    reference_a: f32,
    num_bins: usize,
    filter_cutoff: f32,
    parabola_width: usize,
) -> Vec<f32> {
    let n_input = samples.len();
    if n_input < 2 || num_bins == 0 {
        return vec![0.0; num_bins];
    }

    // Zero-pad to next power-of-two ≥ n_input, minimum 2048.
    let fft_size = n_input.max(2048).next_power_of_two();

    // Hann-windowed input + zero-padding.
    let mut buffer: Vec<Complex<f32>> = (0..fft_size)
        .map(|i| {
            if i < n_input {
                let w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (n_input - 1) as f32).cos());
                Complex { re: samples[i] * w, im: 0.0 }
            } else {
                Complex::default()
            }
        })
        .collect();

    FftPlanner::<f32>::new()
        .plan_fft_forward(fft_size)
        .process(&mut buffer);

    let half         = fft_size / 2;
    let norm         = 2.0 / n_input as f32;
    let freq_per_bin = sample_rate / fft_size as f32;
    let c4_freq      = reference_a / 2.0_f32.powf(9.0 / 12.0);

    // One-sided normalised magnitude spectrum.
    let mags: Vec<f32> = (0..half).map(|k| buffer[k].norm() * norm).collect();

    let mut bins = vec![0.0f32; num_bins];

    let map_freq = |freq: f32| -> Option<usize> {
        if freq <= 0.0 { return None; }
        let semitones   = 12.0 * (freq / c4_freq).log2();
        let pitch_class = semitones.rem_euclid(12.0);
        Some(((pitch_class / 12.0) * num_bins as f32) as usize)
    };

    if parabola_width == 0 {
        // ── No interpolation: accumulate every FFT bin at its centre freq ──
        for k in 1..half {
            let freq = k as f32 * freq_per_bin;
            if let Some(bin_idx) = map_freq(freq) {
                bins[bin_idx.min(num_bins - 1)] += mags[k];
            }
        }
    } else {
        // ── Parabolic interpolation with width N ──────────────────────────
        let n = parabola_width;
        let peak_start = n.max(1);
        let peak_end   = half.saturating_sub(n);

        for k in peak_start..peak_end {
            let beta    = mags[k];
            let is_peak = (1..=n).all(|d| beta > mags[k - d] && beta > mags[k + d]);
            if !is_peak { continue; }

            let alpha = mags[k - 1];
            let gamma = mags[k + 1];
            let denom = alpha - 2.0 * beta + gamma;
            let delta = if denom.abs() > 1e-10 {
                0.5 * (alpha - gamma) / denom
            } else {
                0.0
            };
            let peak_freq = (k as f32 + delta) * freq_per_bin;
            let peak_mag  = beta - 0.25 * (alpha - gamma) * delta;

            if let Some(bin_idx) = map_freq(peak_freq) {
                bins[bin_idx.min(num_bins - 1)] += peak_mag;
            }
        }
    }

    // Apply filter: zero bins below filter_cutoff × peak.
    let raw_max = bins.iter().cloned().fold(0.0f32, f32::max);
    if raw_max > 1e-9 {
        let threshold = raw_max * filter_cutoff.max(0.0);
        for b in &mut bins {
            if *b < threshold { *b = 0.0; }
        }
    }

    // Normalise to 0..1.
    let max = bins.iter().cloned().fold(0.0f32, f32::max);
    if max > 1e-9 {
        for b in &mut bins { *b /= max; }
    }

    bins
}
