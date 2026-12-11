// HLS stream import: download an HLS (m3u8) stream and add it as a track.
// The stream is remuxed to M4A with AVFoundation passthrough (no re-encode),
// then imported like any other audio file.

import AppKit
import AVFoundation
import Foundation
import UniformTypeIdentifiers

// MARK: - Playlist parsing

struct HlsVariant {
    let url: URL
    let bitrate: Int
}

enum HlsPlaylist {
    case master([HlsVariant])
    case media(segments: [URL])
}

/// Parse an HLS playlist into either a master (with variants) or media playlist.
func parseHlsPlaylist(_ text: String, baseURL: URL) -> HlsPlaylist {
    let lines = text.split(separator: "\n").map { String($0).trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    guard lines.first == "#EXTM3U" else { return .media(segments: []) }

    // Master playlists list #EXT-X-STREAM-INF before each URI.
    var variants: [HlsVariant] = []
    for (idx, line) in lines.enumerated() where line.hasPrefix("#EXT-X-STREAM-INF:") {
        let attrs = parseHlsAttributes(String(line.dropFirst("#EXT-X-STREAM-INF:".count)))
        let bw = Int(attrs["BANDWIDTH"] ?? "0") ?? 0
        for uri in lines[(idx + 1)...] where !uri.hasPrefix("#") {
            variants.append(HlsVariant(url: URL(string: uri, relativeTo: baseURL)!, bitrate: bw))
            break
        }
    }
    if !variants.isEmpty { return .master(variants) }

    let segments = lines.filter { !$0.hasPrefix("#") }.map { URL(string: $0, relativeTo: baseURL)! }
    return .media(segments: segments)
}

/// Parse a comma-separated KEY=VALUE,"quoted,value" attribute list.
func parseHlsAttributes(_ s: String) -> [String: String] {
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

// MARK: - Download + remux

extension AppModel {
    /// File ▸ Import from HLS Stream…: fetch an m3u8 stream and import it.
    func importHlsDialog() {
        let p = NSOpenPanel()
        p.allowedContentTypes = [UTType(filenameExtension: "m3u8") ?? .plainText, UTType(filenameExtension: "m3u") ?? .plainText]
        p.message = "Choose an HLS playlist (.m3u8), or press Cancel to enter a URL"
        p.prompt = "Open"
        if p.runModal() == .OK, let url = p.url {
            Task { await importHls(url) }
            return
        }
        // No file chosen: ask for a URL.
        let a = NSAlert()
        a.messageText = "Import from HLS Stream"
        a.informativeText = "Enter the URL of an HLS stream (.m3u8):"
        let field = NSTextField(frame: NSRect(x: 0, y: 0, width: 420, height: 24))
        field.placeholderString = "https://example.com/stream/master.m3u8"
        a.accessoryView = field
        a.addButton(withTitle: "Import")
        a.addButton(withTitle: "Cancel")
        guard a.runModal() == .alertFirstButtonReturn else { return }
        let text = field.stringValue.trimmingCharacters(in: .whitespaces)
        guard let url = URL(string: text), url.scheme?.hasPrefix("http") == true else {
            alert = AlertInfo(title: "Import from HLS Stream", message: "“\(text)” is not a valid http(s) URL.")
            return
        }
        Task { await importHls(url) }
    }

    /// Downloads and remuxes the stream, then imports the result as audio.
    @MainActor
    func importHls(_ url: URL) async {
        alert = AlertInfo(title: "Import from HLS Stream", message: "Downloading \(url.lastPathComponent)…")
        do {
            let m4a = try await HlsDownloader.download(url)
            await MainActor.run {
                importAudio(m4a)
                NSDocumentController.shared.noteNewRecentDocumentURL(m4a)
            }
        } catch {
            await MainActor.run {
                alert = AlertInfo(title: "Import from HLS Stream", message: error.localizedDescription)
            }
        }
    }
}

enum HlsDownloader {
    /// Downloads an HLS stream and remuxes it to a temporary M4A file.
    static func download(_ url: URL) async throws -> URL {
        let fm = FileManager.default
        var text = String(data: try await fetch(url), encoding: .utf8) ?? ""
        // Resolve the master playlist to its best audio variant, if needed.
        if case let .master(variants) = parseHlsPlaylist(text, baseURL: url),
           let best = variants.max(by: { $0.bitrate < $1.bitrate }) {
            text = String(data: try await fetch(best.url), encoding: .utf8) ?? ""
        }
        guard case let .media(segments) = parseHlsPlaylist(text, baseURL: url), !segments.isEmpty else {
            throw NSError(domain: "HlsImport", code: 1, userInfo: [NSLocalizedDescriptionKey: "Could not read the media playlist."])
        }
        let data = try await fetchSegments(segments)
        // Detect container from the first segment: MPEG-TS starts with 0x47.
        let head = data.first.map { Array($0.prefix(12)) } ?? []
        let ext = head.count >= 4 && head[0] == 0x47 ? ".ts" : ".mp4"
        let tmpIn = fm.temporaryDirectory.appendingPathComponent("hls-import\(ext)")
        try data.reduce(into: Data()) { $0 += $1 }.write(to: tmpIn)

        // Remux to M4A, keeping only the audio track.
        let asset = AVURLAsset(url: tmpIn)
        let composition = AVMutableComposition()
        let audioTrack = composition.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)!
        for track in try await asset.loadTracks(withMediaType: .audio) {
            let dur = try await track.load(.timeRange).duration
            try audioTrack.insertTimeRange(CMTimeRange(start: .zero, duration: dur), of: track, at: .zero)
        }
        let source = composition.tracks.isEmpty ? asset : composition
        let session = AVAssetExportSession(asset: source, presetName: AVAssetExportPresetPassthrough)!
        let out = fm.temporaryDirectory.appendingPathComponent("hls-import.m4a")
        try? fm.removeItem(at: out)
        try await session.export(to: out, as: .m4a)
        return out
    }

    private static func fetch(_ url: URL) async throws -> Data {
        let (data, resp) = try await URLSession.shared.data(from: url)
        if let http = resp as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
            throw NSError(domain: "HlsImport", code: http.statusCode, userInfo: [NSLocalizedDescriptionKey: "HTTP \(http.statusCode) for \(url.path)"])
        }
        return data
    }

    /// Downloads segment URLs with bounded concurrency, preserving order.
    private static func fetchSegments(_ urls: [URL], concurrency: Int = 8) async throws -> [Data] {
        try await withThrowingTaskGroup(of: (Int, Data).self) { group in
            var results = [(Int, Data)]()
            var next = 0
            for _ in 0..<min(concurrency, urls.count) {
                let i = next
                next += 1
                group.addTask { (i, try await fetch(urls[i])) }
            }
            while results.count < urls.count {
                let (i, data) = try await group.next()!
                results.append((i, data))
                if next < urls.count {
                    let j = next
                    next += 1
                    group.addTask { (j, try await fetch(urls[j])) }
                }
            }
            group.cancelAll()
            return results.sorted { $0.0 < $1.0 }.map { $0.1 }
        }
    }
}