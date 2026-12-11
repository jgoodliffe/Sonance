# Hls2M4a

A small command-line tool that downloads an HLS stream and remuxes it to M4A (AAC) without re-encoding.

## Build

```sh
swift build -c release
# binary at .build/release/Hls2M4a
```

## Usage

```sh
hls2m4a <url> [-o output.m4a] [--max-bitrate Kbps]
```

- Accepts a master playlist (variants are resolved to the best one that fits `--max-bitrate`; default is highest) or a media playlist.
- MPEG-TS and fMP4 segment containers are both handled (fMP4 with its `#EXT-X-MAP` init segment); video tracks are dropped, audio is copied through untouched.
- Segments download 8-at-a-time in order.
- Encrypted streams (`#EXT-X-KEY`) are not supported; the tool stops with a message.

Example:

```sh
.build/release/Hls2M4a https://example.com/stream/master.m3u8 -o song.m4a
```