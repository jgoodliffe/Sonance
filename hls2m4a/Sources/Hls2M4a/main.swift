// Hls2M4a — download an HLS stream and remux it to M4A (AAC) without re-encoding.
//
// Usage:
//   hls2m4a <master-or-media-playlist-url> [-o output.m4a] [--max-bitrate Kbps]
//
// Behaviour:
//   * Master playlists are resolved to the best variant that fits --max-bitrate
//     (default: highest available).
//   * Audio-only streams are copied straight into an .m4a container.
//   * Streams with video are remuxed, keeping only the audio track.

import AVFoundation
import Foundation

// MARK: - Playlist parsing

struct Variant {
    let url: URL
    let bitrate: Int
}

enum PlaylistKind {
    case master([Variant])
    /// `initSegment` is the fMP4 header (#EXT-X-MAP), which must precede the segments.
    case media(segments: [URL], initSegment: URL?, encrypted: Bool)
}

/// Parse an HLS playlist into either a master (with variants) or media playlist.
func parsePlaylist(_ text: String, baseURL: URL) -> PlaylistKind {
    let lines = text.split(separator: "\n").map { String($0).trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    guard lines.first == "#EXTM3U" else { return .media(segments: [], initSegment: nil, encrypted: false) }

    // Master playlists list #EXT-X-STREAM-INF before each URI.
    var variants: [Variant] = []
    for (idx, line) in lines.enumerated() where line.hasPrefix("#EXT-X-STREAM-INF:") {
        let attrs = parseAttributes(String(line.dropFirst("#EXT-X-STREAM-INF:".count)))
        let bw = Int(attrs["BANDWIDTH"] ?? "0") ?? 0
        // The next non-tag line is the variant URI.
        for uri in lines[(idx + 1)...] where !uri.hasPrefix("#") {
            variants.append(Variant(url: URL(string: uri, relativeTo: baseURL)!, bitrate: bw))
            break
        }
    }
    if !variants.isEmpty { return .master(variants) }

    // Media playlist: collect segment URIs.
    let segments = lines.filter { !$0.hasPrefix("#") }.map { URL(string: $0, relativeTo: baseURL)! }
    let initSegment = lines.first { $0.hasPrefix("#EXT-X-MAP:") }
        .flatMap { parseAttributes(String($0.dropFirst("#EXT-X-MAP:".count)))["URI"] }
        .flatMap { URL(string: $0, relativeTo: baseURL) }
    let encrypted = lines.contains { $0.hasPrefix("#EXT-X-KEY:") && !$0.contains("METHOD=NONE") }
    return .media(segments: segments, initSegment: initSegment, encrypted: encrypted)
}

/// Parse a comma-separated KEY=VALUE,"quoted,value" attribute list.
func parseAttributes(_ s: String) -> [String: String] {
    var out: [String: String] = [:]
    var i = s.startIndex
    while i < s.endIndex {
        guard let eq = s[i...].firstIndex(of: "=") else { break }
        let key = String(s[i..<eq])
        var j = s.index(after: eq)
        var value: String
        if j < s.endIndex, s[j] == "\"" {
            let end = s[s.index(after: j)...].firstIndex(of: "\"") ?? s.index(before: s.endIndex)
            value = String(s[(s.index(after: j))..<end])
            j = s.index(after: end)
        } else {
            let end = s[j...].firstIndex(of: ",") ?? s.endIndex
            value = String(s[j..<end])
            j = end
        }
        out[key] = value.trimmingCharacters(in: .whitespaces)
        if j < s.endIndex, s[j] == "," { j = s.index(after: j) }
        i = j
    }
    return out
}

// MARK: - Downloading

func download(_ url: URL) async throws -> Data {
    let (data, resp) = try await URLSession.shared.data(from: url)
    if let http = resp as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
        throw NSError(domain: "Hls2M4a", code: http.statusCode, userInfo: [NSLocalizedDescriptionKey: "HTTP \(http.statusCode) for \(url.path)"])
    }
    return data
}

/// Download segment URLs with bounded concurrency, preserving order.
func downloadSegments(_ urls: [URL], concurrency: Int = 8) async throws -> [Data] {
    try await withThrowingTaskGroup(of: (Int, Data).self) { group in
        var results = [(Int, Data)]()
        var next = 0
        for _ in 0..<min(concurrency, urls.count) {
            let i = next
            next += 1
            group.addTask { (i, try await download(urls[i])) }
        }
        while results.count < urls.count {
            let (i, data) = try await group.next()!
            results.append((i, data))
            if next < urls.count {
                let j = next
                next += 1
                group.addTask { (j, try await download(urls[j])) }
            }
        }
        group.cancelAll()
        return results.sorted { $0.0 < $1.0 }.map { $0.1 }
    }
}

// MARK: - Remuxing

/// Remux concatenated segments (MPEG-TS or fMP4) into an M4A file, audio only.
func remuxToM4a(segments: [Data], output: URL) async throws {
    // Detect container from the first segment: MPEG-TS starts with 0x47,
    // fMP4 segments start with an ISO BMFF box ("ftyp" or "styp").
    let head = segments.first.map { Array($0.prefix(12)) } ?? []
    let isTS = head.count >= 4 && head[0] == 0x47
    let ext = isTS ? ".ts" : ".mp4"
    let joined = segments.reduce(Data()) { $0 + $1 }
    let tmpIn = FileManager.default.temporaryDirectory.appendingPathComponent("hls2m4a-input\(ext)")
    try joined.write(to: tmpIn)

    let asset = AVURLAsset(url: tmpIn)
    // Keep only audio; drop video tracks.
    let composition = AVMutableComposition()
    let audioTrack = composition.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)!
    for track in try await asset.loadTracks(withMediaType: .audio) {
        let dur = try await track.load(.timeRange).duration
        try audioTrack.insertTimeRange(CMTimeRange(start: .zero, duration: dur), of: track, at: .zero)
    }
    let source = composition.tracks.isEmpty ? asset : composition
    let session = AVAssetExportSession(asset: source, presetName: AVAssetExportPresetPassthrough)!
    let tmpOut = FileManager.default.temporaryDirectory.appendingPathComponent("hls2m4a-output.m4a")
    try? FileManager.default.removeItem(at: tmpOut)
    try await session.export(to: tmpOut, as: .m4a)
    _ = try? FileManager.default.replaceItemAt(output, withItemAt: tmpOut)
}

// MARK: - Main

func run() async throws {
    let args = Array(CommandLine.arguments.dropFirst())
    guard !args.isEmpty else {
        FileHandle.standardError.write(Data("usage: hls2m4a <url> [-o output.m4a] [--max-bitrate Kbps]\n".utf8))
        exit(2)
    }
    let urlStr = args[0]
    var outPath: String?
    var maxBitrate = Int.max
    var rest = Array(args.dropFirst())
    while !rest.isEmpty {
        switch rest[0] {
        case "-o", "--output":
            outPath = rest.count > 1 ? rest[1] : nil
            rest.removeFirst(min(2, rest.count))
        case "--max-bitrate":
            maxBitrate = Int(rest.count > 1 ? rest[1] : "0") ?? Int.max
            rest.removeFirst(min(2, rest.count))
        default:
            rest.removeFirst()
        }
    }
    guard var url = URL(string: urlStr) else {
        FileHandle.standardError.write(Data("Invalid URL.\n".utf8)); exit(2)
    }

    let output = URL(fileURLWithPath: outPath ?? url.deletingPathExtension().lastPathComponent + ".m4a")

    // Resolve master playlist to a media variant if needed.
    var text = String(data: try await download(url), encoding: .utf8)!
    if case let .master(variants) = parsePlaylist(text, baseURL: url) {
        let best = variants.filter { $0.bitrate <= maxBitrate }.max(by: { $0.bitrate < $1.bitrate }) ?? variants.max(by: { $0.bitrate < $1.bitrate })!
        print("Selected variant: \(best.url.lastPathComponent) (\(best.bitrate / 1000) kbps)")
        url = best.url
        text = String(data: try await download(url), encoding: .utf8)!
    }

    guard case let .media(segments, initSegment, encrypted) = parsePlaylist(text, baseURL: url), !segments.isEmpty else {
        FileHandle.standardError.write(Data("Could not read media playlist.\n".utf8)); exit(1)
    }
    guard !encrypted else {
        FileHandle.standardError.write(Data("This stream is encrypted (#EXT-X-KEY); Hls2M4a only handles unencrypted streams.\n".utf8)); exit(1)
    }
    print("Downloading \(segments.count) segments…")
    var data = try await downloadSegments(segments)
    if let initSegment { data.insert(try await download(initSegment), at: 0) }
    print("Remuxing to M4A…")
    try await remuxToM4a(segments: data, output: output)
    let size = (try? FileManager.default.attributesOfItem(atPath: output.path)[.size] as? Int) ?? 0
    print("Wrote \(output.lastPathComponent) (\(size / 1024) KB)")
}

try await run()