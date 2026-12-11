import CSonance
import Foundation

struct EngineError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

/// Thin Swift wrapper over the sonance-core C ABI.
final class Engine {
    private let ptr: OpaquePointer

    init() { ptr = sn_engine_new() }
    deinit { sn_engine_free(ptr) }

    @discardableResult
    func command(_ name: String, _ args: [String: Any] = [:]) throws -> Data? {
        try call(name, args, sn_command)
    }

    /// Run a command and return its JSON object result (empty if none).
    func commandObject(_ name: String, _ args: [String: Any] = [:]) throws -> [String: Any] {
        guard let d = try command(name, args) else { return [:] }
        return (try? JSONSerialization.jsonObject(with: d)) as? [String: Any] ?? [:]
    }

    func query(_ name: String, _ args: [String: Any] = [:]) throws -> Data? {
        try call(name, args, sn_query)
    }

    func query<T: Decodable>(_ name: String, _ args: [String: Any] = [:], as: T.Type) throws -> T {
        guard let data = try query(name, args) else { throw EngineError(message: "No result") }
        return try JSONDecoder.snake.decode(T.self, from: data)
    }

    private typealias Fn = (OpaquePointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?) -> Int32

    private func call(_ name: String, _ args: [String: Any], _ fn: Fn) throws -> Data? {
        let json = String(data: try JSONSerialization.data(withJSONObject: args), encoding: .utf8) ?? "{}"
        var out: UnsafeMutablePointer<CChar>?
        let rc = name.withCString { n in json.withCString { j in fn(ptr, n, j, &out) } }
        if rc != 0 {
            let e = sn_last_error(ptr)
            let msg = e.map { String(cString: $0) } ?? "Unknown error"
            sn_string_free(e)
            throw EngineError(message: msg)
        }
        guard let out else { return nil }
        defer { sn_string_free(out) }
        return Data(String(cString: out).utf8)
    }

    struct Columns {
        var min: [Float]
        var max: [Float]
        var rms: [Float]
    }

    func waveform(track: UInt64, channel: Int, t0: Double, secondsPerPixel: Double, width: Int) -> Columns {
        var c = Columns(min: .init(repeating: .nan, count: width), max: .init(repeating: .nan, count: width), rms: .init(repeating: .nan, count: width))
        guard width > 0 else { return c }
        c.min.withUnsafeMutableBufferPointer { mn in
            c.max.withUnsafeMutableBufferPointer { mx in
                c.rms.withUnsafeMutableBufferPointer { rm in
                    sn_waveform(ptr, track, Int32(channel), t0, secondsPerPixel, Int32(width), mn.baseAddress, mx.baseAddress, rm.baseAddress)
                }
            }
        }
        return c
    }

    func spectrogram(track: UInt64, channel: Int, t0: Double, secondsPerPixel: Double, width: Int, height: Int) -> [Float] {
        var out = [Float](repeating: -120, count: max(0, width * height))
        guard width > 0, height > 0 else { return out }
        out.withUnsafeMutableBufferPointer { o in
            sn_spectrogram(ptr, track, Int32(channel), t0, secondsPerPixel, Int32(width), Int32(height), o.baseAddress)
        }
        return out
    }

    struct Transport {
        var position = 0.0
        var playing = false
        var paused = false
        var recording = false
        var recordedSeconds = 0.0
        var meters: [Float] = [0, 0, 0, 0]
    }

    func transport() -> Transport {
        var o = [Double](repeating: 0, count: 6)
        var m = [Float](repeating: 0, count: 4)
        o.withUnsafeMutableBufferPointer { op in
            m.withUnsafeMutableBufferPointer { mp in sn_transport(ptr, op.baseAddress, mp.baseAddress) }
        }
        return Transport(position: o[0], playing: o[1] != 0, paused: o[2] != 0, recording: o[3] != 0, recordedSeconds: o[4], meters: m)
    }
}

extension JSONDecoder {
    static let snake: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()
}
