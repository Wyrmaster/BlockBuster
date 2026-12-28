//! The audio and subtitle tracks of the loaded file as plain data (read from mpv's `track-list`), and the text the
//! menu and the on-screen message show for them. No mpv or GTK types, so it runs without a player.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
  Video,
  Audio,
  Subtitle,
}

impl TrackKind {
  /// mpv's `type` field of a track.
  pub fn parse(text: &str) -> Option<Self> {
    match text {
      "video" => Some(Self::Video),
      "audio" => Some(Self::Audio),
      "sub" => Some(Self::Subtitle),
      _ => None,
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
  /// The number `aid` and `sid` take.
  pub id: i64,
  pub kind: TrackKind,
  pub language: Option<String>,
  pub title: Option<String>,
  pub codec: Option<String>,
  pub channels: Option<u32>,
  pub default: bool,
  pub forced: bool,
  pub external: bool,
  pub selected: bool,
}

impl Track {
  /// For example "English (AC3, 5.1)", "German - Kommentar (AAC, stereo)" or "Track 3 (SRT, external)".
  pub fn label(&self) -> String {
    let name = self.name();
    let details = self.details();
    if details.is_empty() {
      name
    } else {
      format!("{name} ({})", details.join(", "))
    }
  }

  /// Language and title without the technical details: "German - Kommentar", "Track 3".
  pub fn name(&self) -> String {
    let language = self.language.as_deref().map(language_name);
    let title = self.title.as_deref().filter(|title| !title.is_empty());
    match (language, title) {
      (Some(language), Some(title)) if language != title => format!("{language} - {title}"),
      (Some(language), _) => language,
      (None, Some(title)) => title.to_string(),
      (None, None) => format!("Track {}", self.id),
    }
  }

  fn details(&self) -> Vec<String> {
    let mut details = Vec::new();
    details.extend(self.codec.as_deref().map(codec_name));
    if self.kind == TrackKind::Audio {
      details.extend(self.channels.map(channel_layout));
    }
    if self.forced {
      details.push("forced".to_string());
    }
    if self.external {
      details.push("external".to_string());
    }
    details
  }
}

/// The text of the menu entry that turns subtitles off.
pub const OFF_LABEL: &str = "Off";

pub fn of_kind(tracks: &[Track], kind: TrackKind) -> Vec<&Track> {
  tracks.iter().filter(|track| track.kind == kind).collect()
}

/// The id of the selected track of this kind, `None` when none is (subtitles off).
pub fn selected_id(tracks: &[Track], kind: TrackKind) -> Option<i64> {
  tracks
    .iter()
    .find(|track| track.kind == kind && track.selected)
    .map(|track| track.id)
}

/// Marks `want` (`None` for none) as the selected track of `kind`, for a choice mpv has not reported yet.
pub fn select_in(tracks: &mut [Track], kind: TrackKind, want: Option<i64>) {
  for track in tracks.iter_mut().filter(|track| track.kind == kind) {
    track.selected = Some(track.id) == want;
  }
}

/// The text of the menu's radio state and of mpv's `sid`: the track id, or "no" for none.
pub fn state_text(id: Option<i64>) -> String {
  id.map_or_else(|| "no".to_string(), |id| id.to_string())
}

/// The id in a radio state; `None` for "no" or text that is not a number.
pub fn parse_state(text: &str) -> Option<i64> {
  text.parse().ok()
}

pub fn audio_message(label: &str) -> String {
  format!("Audio: {label}")
}

pub fn subtitle_message(label: &str) -> String {
  format!("Subtitles: {label}")
}

/// What a subtitle key does, decided from the track list alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleChoice {
  /// The file has no subtitle track.
  NoTracks,
  Off,
  On(i64),
}

/// The V key: off when a track shows, otherwise on again with `remembered` (the track that was showing before) or, when
/// that is gone, the first track.
pub fn toggle_subtitle(tracks: &[Track], remembered: Option<i64>) -> SubtitleChoice {
  let subtitles = of_kind(tracks, TrackKind::Subtitle);
  let Some(first) = subtitles.first() else {
    return SubtitleChoice::NoTracks;
  };
  if selected_id(tracks, TrackKind::Subtitle).is_some() {
    return SubtitleChoice::Off;
  }
  let known = remembered.filter(|id| subtitles.iter().any(|track| track.id == *id));
  SubtitleChoice::On(known.unwrap_or(first.id))
}

/// The Shift+S key: the next track, after the last one off, after off the first again.
pub fn next_subtitle(tracks: &[Track]) -> SubtitleChoice {
  let subtitles = of_kind(tracks, TrackKind::Subtitle);
  let Some(first) = subtitles.first() else {
    return SubtitleChoice::NoTracks;
  };
  let current = selected_id(tracks, TrackKind::Subtitle);
  let index = current.and_then(|id| subtitles.iter().position(|track| track.id == id));
  match index {
    None => SubtitleChoice::On(first.id),
    Some(index) => subtitles
      .get(index + 1)
      .map_or(SubtitleChoice::Off, |next| SubtitleChoice::On(next.id)),
  }
}

/// The audio track the Shift+A key switches to; `position` counts from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioPick {
  pub id: i64,
  pub position: usize,
  pub total: usize,
}

/// `None` when the file has no audio track; with one track the pick is that track (and `total` is 1).
pub fn next_audio(tracks: &[Track]) -> Option<AudioPick> {
  let audio = of_kind(tracks, TrackKind::Audio);
  let current = selected_id(tracks, TrackKind::Audio);
  let after = current
    .and_then(|id| audio.iter().position(|track| track.id == id))
    .map_or(0, |index| (index + 1) % audio.len());
  audio.get(after).map(|track| AudioPick {
    id: track.id,
    position: after + 1,
    total: audio.len(),
  })
}

pub const NO_SUBTITLES: &str = "No subtitles";
pub const SUBTITLES_OFF: &str = "Subtitles off";
pub const NO_AUDIO: &str = "No audio tracks";

/// "Audio 2/3: German - Surround"; with a single track "Only one audio track: English".
pub fn audio_pick_message(pick: AudioPick, name: &str) -> String {
  if pick.total == 1 {
    format!("Only one audio track: {name}")
  } else {
    format!("Audio {}/{}: {name}", pick.position, pick.total)
  }
}

/// The name of an ISO 639 language code (both the 2-letter and the 3-letter forms), the code in capitals when it is
/// not in the short list of common languages.
pub fn language_name(code: &str) -> String {
  const NAMES: &[(&[&str], &str)] = &[
    (&["eng", "en"], "English"),
    (&["deu", "ger", "de"], "German"),
    (&["fra", "fre", "fr"], "French"),
    (&["spa", "es"], "Spanish"),
    (&["ita", "it"], "Italian"),
    (&["por", "pt"], "Portuguese"),
    (&["nld", "dut", "nl"], "Dutch"),
    (&["swe", "sv"], "Swedish"),
    (&["nor", "nob", "no", "nb"], "Norwegian"),
    (&["dan", "da"], "Danish"),
    (&["fin", "fi"], "Finnish"),
    (&["pol", "pl"], "Polish"),
    (&["ces", "cze", "cs"], "Czech"),
    (&["rus", "ru"], "Russian"),
    (&["jpn", "ja"], "Japanese"),
    (&["kor", "ko"], "Korean"),
    (&["zho", "chi", "zh"], "Chinese"),
    (&["ara", "ar"], "Arabic"),
    (&["tur", "tr"], "Turkish"),
    (&["hin", "hi"], "Hindi"),
  ];
  let lower = code.trim().to_lowercase();
  NAMES
    .iter()
    .find(|(codes, _)| codes.contains(&lower.as_str()))
    .map_or_else(
      || code.trim().to_uppercase(),
      |(_, name)| (*name).to_string(),
    )
}

/// A readable name for mpv's codec names (`ac3` is "AC3", `subrip` is "SRT"); unknown ones in capitals.
pub fn codec_name(codec: &str) -> String {
  match codec {
    "subrip" => "SRT".to_string(),
    "hdmv_pgs_subtitle" => "PGS".to_string(),
    "dvd_subtitle" => "VobSub".to_string(),
    "webvtt" => "WebVTT".to_string(),
    "mov_text" => "Text".to_string(),
    "eac3" => "E-AC3".to_string(),
    "truehd" => "TrueHD".to_string(),
    "dts" => "DTS".to_string(),
    other => other.to_uppercase(),
  }
}

/// "mono", "stereo", "5.1" and "7.1" for the usual channel counts, "N ch" otherwise.
pub fn channel_layout(channels: u32) -> String {
  match channels {
    1 => "mono".to_string(),
    2 => "stereo".to_string(),
    6 => "5.1".to_string(),
    8 => "7.1".to_string(),
    other => format!("{other} ch"),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn track(id: i64, kind: TrackKind) -> Track {
    Track {
      id,
      kind,
      language: None,
      title: None,
      codec: None,
      channels: None,
      default: false,
      forced: false,
      external: false,
      selected: false,
    }
  }

  fn numbered(ids: &[i64], kind: TrackKind, selected: Option<i64>) -> Vec<Track> {
    ids
      .iter()
      .map(|id| Track {
        selected: Some(*id) == selected,
        ..track(*id, kind)
      })
      .collect()
  }

  #[test]
  fn select_in_moves_the_selection_of_one_kind_only() {
    let mut tracks = numbered(&[1, 2], TrackKind::Subtitle, Some(1));
    tracks.extend(numbered(&[1], TrackKind::Audio, Some(1)));
    select_in(&mut tracks, TrackKind::Subtitle, Some(2));
    assert_eq!(selected_id(&tracks, TrackKind::Subtitle), Some(2));
    assert_eq!(selected_id(&tracks, TrackKind::Audio), Some(1));
    select_in(&mut tracks, TrackKind::Subtitle, None);
    assert_eq!(selected_id(&tracks, TrackKind::Subtitle), None);
  }

  #[test]
  fn toggling_without_subtitle_tracks_says_so() {
    let audio_only = numbered(&[1], TrackKind::Audio, Some(1));
    assert_eq!(toggle_subtitle(&[], None), SubtitleChoice::NoTracks);
    assert_eq!(
      toggle_subtitle(&audio_only, Some(4)),
      SubtitleChoice::NoTracks
    );
    assert_eq!(next_subtitle(&audio_only), SubtitleChoice::NoTracks);
  }

  #[test]
  fn toggling_turns_off_and_back_on_with_the_chosen_track() {
    let showing = numbered(&[1, 2, 3], TrackKind::Subtitle, Some(2));
    assert_eq!(toggle_subtitle(&showing, None), SubtitleChoice::Off);
    let hidden = numbered(&[1, 2, 3], TrackKind::Subtitle, None);
    assert_eq!(toggle_subtitle(&hidden, Some(2)), SubtitleChoice::On(2));
    assert_eq!(toggle_subtitle(&hidden, None), SubtitleChoice::On(1));
    // A remembered track of another file is not offered.
    assert_eq!(toggle_subtitle(&hidden, Some(9)), SubtitleChoice::On(1));
  }

  #[test]
  fn one_subtitle_track_cycles_between_on_and_off() {
    let hidden = numbered(&[5], TrackKind::Subtitle, None);
    let showing = numbered(&[5], TrackKind::Subtitle, Some(5));
    assert_eq!(next_subtitle(&hidden), SubtitleChoice::On(5));
    assert_eq!(next_subtitle(&showing), SubtitleChoice::Off);
  }

  #[test]
  fn subtitles_cycle_through_the_tracks_then_off_then_the_first() {
    let at = |selected| numbered(&[1, 2, 3], TrackKind::Subtitle, selected);
    assert_eq!(next_subtitle(&at(None)), SubtitleChoice::On(1));
    assert_eq!(next_subtitle(&at(Some(1))), SubtitleChoice::On(2));
    assert_eq!(next_subtitle(&at(Some(2))), SubtitleChoice::On(3));
    assert_eq!(next_subtitle(&at(Some(3))), SubtitleChoice::Off);
  }

  #[test]
  fn external_subtitles_take_part_in_the_cycle() {
    let mut tracks = numbered(&[1, 2], TrackKind::Subtitle, Some(1));
    tracks[1].external = true;
    assert_eq!(next_subtitle(&tracks), SubtitleChoice::On(2));
  }

  #[test]
  fn audio_cycles_and_wraps_around() {
    let at = |selected| numbered(&[1, 2, 3], TrackKind::Audio, selected);
    let pick = |id, position| {
      Some(AudioPick {
        id,
        position,
        total: 3,
      })
    };
    assert_eq!(next_audio(&at(Some(1))), pick(2, 2));
    assert_eq!(next_audio(&at(Some(3))), pick(1, 1));
    assert_eq!(next_audio(&at(None)), pick(1, 1));
  }

  #[test]
  fn audio_with_no_or_one_track() {
    assert_eq!(next_audio(&[]), None);
    let one = numbered(&[4], TrackKind::Audio, Some(4));
    let pick = next_audio(&one).expect("the only track");
    assert_eq!((pick.id, pick.total), (4, 1));
    assert_eq!(
      audio_pick_message(pick, "English"),
      "Only one audio track: English"
    );
  }

  #[test]
  fn audio_message_counts_and_names_the_track() {
    let pick = AudioPick {
      id: 2,
      position: 2,
      total: 3,
    };
    assert_eq!(
      audio_pick_message(pick, "German - Surround"),
      "Audio 2/3: German - Surround"
    );
  }

  #[test]
  fn the_name_has_language_and_title_but_no_details() {
    let audio = Track {
      language: Some("ger".to_string()),
      title: Some("Surround".to_string()),
      codec: Some("ac3".to_string()),
      ..track(2, TrackKind::Audio)
    };
    assert_eq!(audio.name(), "German - Surround");
  }

  #[test]
  fn kinds_parse_from_mpv_names() {
    assert_eq!(TrackKind::parse("audio"), Some(TrackKind::Audio));
    assert_eq!(TrackKind::parse("sub"), Some(TrackKind::Subtitle));
    assert_eq!(TrackKind::parse("video"), Some(TrackKind::Video));
    assert_eq!(TrackKind::parse("data"), None);
  }

  #[test]
  fn an_audio_track_shows_language_codec_and_channels() {
    let audio = Track {
      language: Some("eng".to_string()),
      codec: Some("ac3".to_string()),
      channels: Some(6),
      ..track(1, TrackKind::Audio)
    };
    assert_eq!(audio.label(), "English (AC3, 5.1)");
  }

  #[test]
  fn a_title_follows_the_language() {
    let audio = Track {
      language: Some("ger".to_string()),
      title: Some("Kommentar".to_string()),
      codec: Some("aac".to_string()),
      channels: Some(2),
      ..track(2, TrackKind::Audio)
    };
    assert_eq!(audio.label(), "German - Kommentar (AAC, stereo)");
  }

  #[test]
  fn a_track_without_names_uses_its_number() {
    assert_eq!(track(3, TrackKind::Subtitle).label(), "Track 3");
    let external = Track {
      codec: Some("subrip".to_string()),
      external: true,
      ..track(3, TrackKind::Subtitle)
    };
    assert_eq!(external.label(), "Track 3 (SRT, external)");
  }

  #[test]
  fn subtitles_show_forced_and_never_channels() {
    let subtitle = Track {
      language: Some("fr".to_string()),
      codec: Some("hdmv_pgs_subtitle".to_string()),
      channels: Some(2),
      forced: true,
      ..track(4, TrackKind::Subtitle)
    };
    assert_eq!(subtitle.label(), "French (PGS, forced)");
  }

  #[test]
  fn a_title_equal_to_the_language_is_not_repeated() {
    let subtitle = Track {
      language: Some("eng".to_string()),
      title: Some("English".to_string()),
      ..track(1, TrackKind::Subtitle)
    };
    assert_eq!(subtitle.label(), "English");
  }

  #[test]
  fn unknown_languages_and_codecs_use_capitals() {
    assert_eq!(language_name("xyz"), "XYZ");
    assert_eq!(codec_name("opus"), "OPUS");
    assert_eq!(channel_layout(3), "3 ch");
    assert_eq!(channel_layout(1), "mono");
    assert_eq!(channel_layout(8), "7.1");
  }

  #[test]
  fn selection_helpers_pick_by_kind() {
    let tracks = vec![
      track(1, TrackKind::Video),
      Track {
        selected: true,
        ..track(1, TrackKind::Audio)
      },
      track(2, TrackKind::Audio),
      track(1, TrackKind::Subtitle),
    ];
    assert_eq!(of_kind(&tracks, TrackKind::Audio).len(), 2);
    assert_eq!(selected_id(&tracks, TrackKind::Audio), Some(1));
    assert_eq!(selected_id(&tracks, TrackKind::Subtitle), None);
  }

  #[test]
  fn radio_states_round_trip() {
    assert_eq!(state_text(Some(3)), "3");
    assert_eq!(state_text(None), "no");
    assert_eq!(parse_state("3"), Some(3));
    assert_eq!(parse_state("no"), None);
    assert_eq!(parse_state(""), None);
  }

  #[test]
  fn messages_name_the_kind() {
    assert_eq!(
      audio_message("English (AC3, 5.1)"),
      "Audio: English (AC3, 5.1)"
    );
    assert_eq!(subtitle_message("Off"), "Subtitles: Off");
  }
}
