This specification describes a web application for visual analysis of sound
signals, using a combination of pitched notation and colors.

# General

- The system shall use Svelte for the frontend.

- The system shall use a Canvas widget to render the sound visualization.

- The audio analysis routines shall be written in Rust and compiled to
  WebAssembly.

- The system shall be runnable as a simple NodeJS application.

# Audio processing

- The system shall convert the input signal from the microphone into the
  frequency domain.

- The system shall convert frequencies to points along a continuous octave
  scale starting at middle C, based on an adjustable reference pitch for A,
  defaulting to 440Hz.

- The system shall filter the signal to remove frequency peaks below a
  specified cutoff, defaulting to 0.1% of signal.

- The system shall use equal temperament, where the reference pitch for any
  note in each octave is one-half the frequency of the note in the actove
  above.

- The system shall average the signal over an adjustable sampling window
  defaulting to 10 milliseconds.

- The system shall bin the pitch appropriately for the display widget,
  where each bin is two pixels wide.

- The system shall fit a parabola across each bin and its N neighbors on each
  side (where N defaults to 1) to estimate the true peak frequency, then write
  that single interpolated frequency into the pitch-class buffer.  If N is
  zero, the interpolation step should be skipped.

- The system shall output processed audio as a 1D array of intensity at each
  pitch, using binning appropriate to the display widget where each bin is
  two pixels wide.

# Interface

- The system shall provide a control to turn microphone input on and off.

- The system shall provide a control for adjusting the reference pitch,
  defaulting to A=440Hz.

- The system shall provide a control for adjusting the sampling rate.

- The system shall provide a control for adjusting the filtering cutoff.

- The system shall provide a control for adjusting the bin fitting width N.

- The system shall include up/down increment widgets for all integer settings.

- When viewed on an iPhone or similar mobile device, all adjustable controls
  other than microphone toggle should be hidden by default inside an expandable
  div.

# Visualization

- The visualization shall appear on a black background.

- The visualization shall be automatically sized to fit within the current
  viewable area with a margin of at least 40 pixels on each side of the
  canvas.

- The plot area shall be constrained to a pixel height divisible exactly by
  12, to facilitate smooth binning across the scale.

- The overall canvas size shall be constrained to the size of the plot area
  plus 40 pixels in each direction.

- The plot area shall be centered on the canvas.

- The sound signal shall be plotted on a vertical scale starting at C
  and ascending a full octave.

- Each half-step in the scale shall have a white horizontal line indicating
  the reference frequency for the note.

- Note names shall be displayed next to the reference lines.

- The plot shall continuously scroll from left to right while signal is
  collected, adding a new data series with each sampling increment.

- The right-hand edge of the plot shall be the current signal translated to
  HSV color space, where the pitch for a given pixel is the hue, and the
  strength of that pitch is the value.

- As the plot advances the previous sample is shifted to the left, and the
  plot is the cumulative series of sampling steps displayed from left to
  right.

- Once the a sampling time falls outside the useful range of the canvas it
  can be freed from memory.

- The visualization shall mark the passing of every five seconds with a faint
  grey vertical line.

- The timestamp at each five-second marker shall be displayed at the bottom of
  the canvas as MM:SS.

- The timestamps shall be cleared and redrawn with each sampling increment.

- When the microphone input is stopped and restarted, the system shall append
  40 empty sampling frames before resuming plotting to indicate a clean break.

# Examples

- A perfect reference pitch of C=261.63Hz played continuously with no other
  background should appear as a horizontal line with hue 0 at the bottom of
  the plot.

- A perfect reference pitch of A=44OHz with no other background should appear
  as a horizontal line with hue 270 exactly three quarters of the way up the
  plot.
