#!/usr/bin/env bash
# Generates seek/decode test media with ffmpeg into the directory given as argument 1 (default: testmedia/).
# Video is testsrc2 (built-in frame counter and timestamp). Audio is a 440 Hz sine with a 1 kHz beep
# (0.2 s) at the start of every 10 s, so audio gaps can be heard or detected.
set -euo pipefail

out="${1:-testmedia}"
duration=180
mkdir -p "$out"

# Subtitles for sidecar and embedded tests.
cat > "$out/sample.srt" <<'SRT'
1
00:00:01,000 --> 00:00:04,000
First subtitle line

2
00:00:10,000 --> 00:00:14,000
Second subtitle line
with two rows

3
00:01:00,000 --> 00:01:05,000
One minute in

4
00:02:50,000 --> 00:02:58,000
Last subtitle line
SRT

video_1080="testsrc2=size=1920x1080:rate=30:duration=$duration"
video_4k="testsrc2=size=3840x2160:rate=30:duration=$duration"
audio_main="aevalsrc=0.3*sin(2*PI*440*t)+if(lt(mod(t\,10)\,0.2)\,0.4*sin(2*PI*1000*t)\,0):s=48000:d=$duration"
audio_second="aevalsrc=0.3*sin(2*PI*220*t)+if(lt(mod(t\,10)\,0.2)\,0.4*sin(2*PI*660*t)\,0):s=48000:d=$duration"

ffmpeg_run() {
  ffmpeg -hide_banner -loglevel error -y "$@"
}

echo "hd-gop250.mp4"
ffmpeg_run -f lavfi -i "$video_1080" -f lavfi -i "$audio_main" \
  -c:v libx264 -preset veryfast -pix_fmt yuv420p -x264-params keyint=250:min-keyint=250 \
  -c:a aac -b:a 128k -movflags +faststart \
  "$out/hd-gop250.mp4"

echo "hd-sparse-10s.mkv"
ffmpeg_run -f lavfi -i "$video_1080" -f lavfi -i "$audio_main" -f lavfi -i "$audio_second" -i "$out/sample.srt" \
  -map 0:v -map 1:a -map 2:a -map 3:s \
  -c:v libx264 -preset veryfast -pix_fmt yuv420p -x264-params keyint=300:min-keyint=300:scenecut=0 \
  -c:a aac -b:a 128k -c:s srt \
  -metadata:s:a:0 language=eng -metadata:s:a:1 language=deu -metadata:s:s:0 language=eng \
  "$out/hd-sparse-10s.mkv"

echo "uhd-hevc.mkv"
ffmpeg_run -f lavfi -i "$video_4k" -f lavfi -i "$audio_main" \
  -c:v libx265 -preset ultrafast -pix_fmt yuv420p -x265-params keyint=120:min-keyint=120:scenecut=0:log-level=error \
  -c:a aac -b:a 128k \
  "$out/uhd-hevc.mkv"

echo "Done: $out"
