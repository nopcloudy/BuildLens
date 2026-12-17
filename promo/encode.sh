#!/bin/sh
set -eu
cd "$(dirname "$0")"
test "$#" -eq 2 || { echo "Usage: $0 MASTER.mp4 OUTPUT.mp4" >&2; exit 2; }
tmp=$(mktemp -d)
trap 'rm -f "$tmp/sound.wav"; rmdir "$tmp"' EXIT
python3 sound.py "$tmp/sound.wav"
ffmpeg -nostdin -v error -i "$1" -i "$tmp/sound.wav" \
  -vf transpose=clock,setsar=1 -af loudnorm=I=-16:TP=-1.5:LRA=9 \
  -c:v libx264 -preset fast -crf 16 -pix_fmt yuv420p -r 30 -threads 6 \
  -c:a aac -ar 48000 -b:a 192k -t 30 -movflags +faststart "$2"
