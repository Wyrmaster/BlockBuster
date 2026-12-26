//! Loudness normalization (preferences): how the on/off setting maps to mpv's audio filter chain.

/// Gentle dynamic normalization through ffmpeg's `dynaudnorm`: short frames (250 ms), a Gaussian window of 15 frames,
/// peaks at 0.7 of full scale and a gain of at most 8x (18 dB) so near-silence is not blown up. Volume is applied
/// after the filter, so the peak target leaves room for the 130 % volume ceiling (0.7 x 1.3 = 0.91). Measured peaks
/// of the output (40 s synthetic files, ffmpeg ebur128): speech-like noise bursts -3.4 dBFS (-31.6 to -20.8 LUFS),
/// chord music -4.0 dBFS (-27.3 to -14.0 LUFS), pink noise -5.1 dBFS; +2.3 dB at 130 % stays below 0 dBFS. With
/// 0.9 the speech-like file peaked at -1.5 dBFS, which clips at 130 %.
const NORMALIZE_FILTER: &str = "lavfi=[dynaudnorm=f=250:g=15:p=0.7:m=8]";

/// The value of mpv's `af` property: the normalization filter, or no filter. Pitch correction for speed changes is
/// not part of `af` (mpv appends its own `scaletempo2` after it), so this never touches it.
pub const fn filter_chain(normalize: bool) -> &'static str {
  if normalize {
    NORMALIZE_FILTER
  } else {
    ""
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn off_means_no_filter() {
    assert_eq!(filter_chain(false), "");
  }

  #[test]
  fn on_uses_dynaudnorm_below_full_scale() {
    let chain = filter_chain(true);
    assert!(chain.contains("dynaudnorm"));
    assert!(chain.contains("p=0.7"));
  }
}
